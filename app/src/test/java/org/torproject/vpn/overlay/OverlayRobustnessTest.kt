package org.torproject.vpn.overlay

import kotlin.random.Random
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Adversarial-input tests: hostile or truncated packets must be rejected, never throw.
 */
class OverlayRobustnessTest {
    @Test
    fun ipv4ParsingAndForwardingNeverThrowOnRandomInput() {
        val random = Random(20261222)
        repeat(5_000) {
            val bytes = ByteArray(random.nextInt(0, 80))
            random.nextBytes(bytes)
            val header = OverlayIpv4.parse(bytes)
            if (header == null) {
                assertNull(OverlayIpv4.forward(bytes))
            } else {
                // forward may still reject (checksum, TTL), but must never throw.
                OverlayIpv4.forward(bytes)
            }
        }
    }

    @Test
    fun structuredPacketsWithMutatedFieldsAreHandledSafely() {
        val random = Random(424242)
        val base = buildPacket()
        repeat(2_000) {
            val mutated = base.copyOf()
            repeat(random.nextInt(1, 6)) {
                mutated[random.nextInt(mutated.size)] = random.nextInt(256).toByte()
            }
            val header = OverlayIpv4.parse(mutated)
            if (header != null) {
                assertTrue(header.totalLength <= mutated.size)
                assertTrue(header.payloadOffset >= OverlayIpv4.MIN_HEADER_BYTES)
            }
            OverlayIpv4.forward(mutated)
        }
    }

    @Test
    fun switchNeverThrowsOnRandomSourcesTargetsAndPayloads() {
        val random = Random(7)
        val switch = VirtualOverlaySwitch(maxFramesPerWindow = 8, maxPorts = 4)
        val addresses = listOf(
            0x0AFF0001L,
            0x0AFF00FEL,
            0xC6120000L,
            0xC613FFFFL,
            0x08080808L,
            0xFFFFFFFFL,
            0x0L,
            -1L
        )
        addresses.forEachIndexed { index, address -> switch.attachPort("port-$index", address) }

        repeat(5_000) {
            val source = addresses.random(random)
            val target = if (random.nextBoolean()) {
                addresses.random(random)
            } else {
                random.nextLong(0L, 0x1_0000_0000L)
            }
            val frame = OverlayFrame(
                sourceAddress = source,
                destinationAddress = target,
                hopLimit = random.nextInt(0, 5),
                payload = ByteArray(random.nextInt(0, 12)).also { random.nextBytes(it) }
            )
            val portId = "port-${random.nextInt(0, 6)}"
            val deliveries = switch.submit(portId, frame)
            deliveries.forEach { delivery ->
                assertTrue(delivery.frame.hopLimit < frame.hopLimit)
                assertTrue(delivery.portId != portId)
            }
        }
    }

    @Test
    fun egressGuardNeverAllowsBroadcastOrForeignTargets() {
        val random = Random(99)
        repeat(5_000) {
            val frame = OverlayFrame(
                sourceAddress = random.nextLong(0L, 0x1_0000_0000L),
                destinationAddress = random.nextLong(0L, 0x1_0000_0000L),
                hopLimit = random.nextInt(0, 4),
                payload = ByteArray(0)
            )
            if (OverlayEgressGuard.mayEgress(frame)) {
                assertTrue(OverlayAddressPlan.isAllowedHost(frame.destinationAddress))
                assertTrue(OverlayAddressPlan.isAllowedHost(frame.sourceAddress))
                assertTrue(frame.hopLimit > 0)
            }
        }
    }

    private fun buildPacket(): ByteArray {
        val total = 28
        val bytes = ByteArray(total)
        bytes[0] = 0x45
        bytes[2] = 0
        bytes[3] = total.toByte()
        bytes[8] = 64
        bytes[9] = 17
        for (index in 12 until 20) {
            bytes[index] = (0x10 + index).toByte()
        }
        var sum = 0
        for (index in 0 until 20 step 2) {
            sum += ((bytes[index].toInt() and 0xFF) shl 8) or (bytes[index + 1].toInt() and 0xFF)
        }
        while (sum > 0xFFFF) sum = (sum and 0xFFFF) + (sum shr 16)
        val checksum = sum.inv() and 0xFFFF
        bytes[10] = ((checksum shr 8) and 0xFF).toByte()
        bytes[11] = (checksum and 0xFF).toByte()
        return bytes
    }
}
