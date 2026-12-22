package org.torproject.vpn.overlay

/**
 * A single frame inside the lab-only overlay network.
 *
 * [hopLimit] is an overlay-local budget, not the IPv4 TTL of a real socket. The switch decrements
 * it on every delivery and never forwards a frame with a non-positive budget.
 */
data class OverlayFrame(
    val sourceAddress: Long,
    val destinationAddress: Long,
    val hopLimit: Int,
    val payload: ByteArray
) {
    init {
        require(hopLimit >= 0) { "Hop limit cannot be negative" }
    }
}

/**
 * Userspace virtual switch for the "network inside a network" experiment.
 *
 * The switch is pure bookkeeping: it binds no sockets, opens no file descriptors, and never emits
 * anything toward a real interface. It delivers frames only between attached virtual ports inside
 * the allowed lab address ranges and enforces a per-port frame-rate budget. An opt-in Android
 * experiment must explicitly feed and drain the switch.
 */
class VirtualOverlaySwitch(
    private val clockMillis: () -> Long = { 0L },
    private val maxFramesPerWindow: Int = DEFAULT_MAX_FRAMES_PER_WINDOW,
    private val rateWindowMillis: Long = DEFAULT_RATE_WINDOW_MILLIS,
    private val maxPorts: Int = DEFAULT_MAX_PORTS
) {
    init {
        require(maxFramesPerWindow > 0) { "Frame budget must be positive" }
        require(rateWindowMillis > 0L) { "Rate window must be positive" }
        require(maxPorts > 0) { "Port limit must be positive" }
    }

    data class Delivery(val portId: String, val frame: OverlayFrame)

    private data class Port(val id: String, val address: Long)

    private val ports = LinkedHashMap<String, Port>()
    private val addressToPort = HashMap<Long, String>()
    private val windowStartMillis = HashMap<String, Long>()
    private val windowFrames = HashMap<String, Int>()

    var framesDelivered: Long = 0L
        private set
    var droppedRateLimited: Long = 0L
        private set
    var droppedInvalidSource: Long = 0L
        private set
    var droppedInvalidTarget: Long = 0L
        private set
    var droppedHopLimit: Long = 0L
        private set
    var droppedUnknownUnicast: Long = 0L
        private set

    /**
     * Attaches a port only for an allowed unicast host address. Duplicate ids or addresses and
     * anything beyond the port limit are rejected, which also bounds broadcast fan-out.
     */
    fun attachPort(portId: String, address: Long): Boolean {
        require(portId.isNotBlank()) { "Port id cannot be blank" }
        if (!OverlayAddressPlan.isAllowedHost(address)) return false
        if (ports.size >= maxPorts) return false
        if (ports.containsKey(portId) || addressToPort.containsKey(address)) return false
        ports[portId] = Port(portId, address)
        addressToPort[address] = portId
        return true
    }

    fun detachPort(portId: String): Boolean {
        val port = ports.remove(portId) ?: return false
        addressToPort.remove(port.address)
        windowStartMillis.remove(portId)
        windowFrames.remove(portId)
        return true
    }

    fun portCount(): Int = ports.size

    /**
     * Submits a frame from [sourcePortId]. Returns the deliveries made to other ports; the sender
     * never receives its own frame. Invalid, out-of-range, rate-limited, or unknown-unicast frames
     * produce no deliveries and increment the matching drop counter.
     */
    fun submit(sourcePortId: String, frame: OverlayFrame): List<Delivery> {
        val source = ports[sourcePortId]
        if (source == null || source.address != frame.sourceAddress) {
            droppedInvalidSource++
            return emptyList()
        }
        if (!OverlayAddressPlan.isAllowedOverlayTarget(frame.destinationAddress)) {
            droppedInvalidTarget++
            return emptyList()
        }
        if (frame.hopLimit <= 0) {
            droppedHopLimit++
            return emptyList()
        }
        if (!consumeWindowToken(sourcePortId)) {
            droppedRateLimited++
            return emptyList()
        }

        val nextFrame = frame.copy(hopLimit = frame.hopLimit - 1)
        val broadcast = OverlayAddressPlan.isOverlayBroadcast(frame.destinationAddress)
        val targets: List<Port> = if (broadcast) {
            ports.values.filter { it.id != sourcePortId }
        } else {
            val targetId = addressToPort[frame.destinationAddress]
            val target = targetId?.let { ports[it] }
            if (target == null || target.id == sourcePortId) {
                droppedUnknownUnicast++
                return emptyList()
            }
            listOf(target)
        }

        val deliveries = targets.map { Delivery(it.id, nextFrame) }
        framesDelivered += deliveries.size
        return deliveries
    }

    private fun consumeWindowToken(portId: String): Boolean {
        val now = clockMillis()
        val start = windowStartMillis[portId]
        if (start == null || now < start || now - start >= rateWindowMillis) {
            windowStartMillis[portId] = now
            windowFrames[portId] = 1
            return true
        }
        val count = (windowFrames[portId] ?: 0) + 1
        windowFrames[portId] = count
        return count <= maxFramesPerWindow
    }

    companion object {
        const val DEFAULT_MAX_FRAMES_PER_WINDOW = 64
        const val DEFAULT_RATE_WINDOW_MILLIS = 1_000L
        const val DEFAULT_MAX_PORTS = 32
    }
}

/** Final gate an opt-in experiment must consult before a frame could leave the switch. */
object OverlayEgressGuard {
    fun mayEgress(frame: OverlayFrame): Boolean =
        OverlayAddressPlan.isAllowedHost(frame.sourceAddress) &&
            frame.hopLimit > 0 &&
            !OverlayAddressPlan.isForbiddenEgress(frame.destinationAddress)
}
