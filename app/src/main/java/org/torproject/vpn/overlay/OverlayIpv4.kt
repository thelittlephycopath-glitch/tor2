package org.torproject.vpn.overlay

/**
 * A structurally validated IPv4 header for the lab overlay.
 *
 * Addresses use the same unsigned-32-bit-in-[Long] representation as [OverlayAddressPlan].
 * This type says nothing about whether the addresses are permitted; consult the address plan.
 */
data class OverlayIpv4Header(
    val sourceAddress: Long,
    val destinationAddress: Long,
    val protocol: Int,
    val ttl: Int,
    val payloadOffset: Int,
    val totalLength: Int
)

/**
 * Minimal IPv4 header parsing and forwarding for the lab overlay.
 *
 * Every function is pure and bounds-checked: malformed input returns null instead of throwing.
 * No sockets, descriptors, or Android networking APIs are touched.
 */
object OverlayIpv4 {
    const val MIN_HEADER_BYTES = 20
    private const val VERSION = 4
    private const val CHECKSUM_OFFSET = 10
    private const val VALID_HEADER_SUM = 0xFFFF

    /**
     * Parses a packet without modifying it. Rejects a wrong version, a header shorter than the
     * minimum or longer than the packet, an inconsistent total length, and an exhausted TTL.
     */
    fun parse(packet: ByteArray): OverlayIpv4Header? {
        if (packet.size < MIN_HEADER_BYTES) return null
        val version = (packet[0].toInt() shr 4) and 0xF
        if (version != VERSION) return null
        val headerLength = (packet[0].toInt() and 0xF) * 4
        if (headerLength < MIN_HEADER_BYTES || packet.size < headerLength) return null
        val totalLength = readU16(packet, 2)
        if (totalLength < headerLength || totalLength > packet.size) return null
        val ttl = packet[8].toInt() and 0xFF
        if (ttl == 0) return null
        return OverlayIpv4Header(
            sourceAddress = readU32(packet, 12),
            destinationAddress = readU32(packet, 16),
            protocol = packet[9].toInt() and 0xFF,
            ttl = ttl,
            payloadOffset = headerLength,
            totalLength = totalLength
        )
    }

    /**
     * Returns a copy truncated to the declared length with the TTL decremented and the header
     * checksum recomputed, or null for malformed input, a bad incoming checksum, or TTL <= 1.
     * The caller's array is never modified.
     */
    fun forward(packet: ByteArray): ByteArray? {
        val header = parse(packet) ?: return null
        if (header.ttl <= 1) return null
        if (onesComplementSum(packet, header.payloadOffset) != VALID_HEADER_SUM) return null

        val forwarded = packet.copyOf(header.totalLength)
        forwarded[8] = (header.ttl - 1).toByte()
        forwarded[CHECKSUM_OFFSET] = 0.toByte()
        forwarded[CHECKSUM_OFFSET + 1] = 0.toByte()
        val checksum = onesComplementSum(forwarded, header.payloadOffset).inv() and 0xFFFF
        forwarded[CHECKSUM_OFFSET] = ((checksum shr 8) and 0xFF).toByte()
        forwarded[CHECKSUM_OFFSET + 1] = (checksum and 0xFF).toByte()
        return forwarded
    }

    /** One's complement 16-bit sum over [length] bytes; a valid header sums to 0xFFFF. */
    private fun onesComplementSum(bytes: ByteArray, length: Int): Int {
        var sum = 0
        var index = 0
        while (index + 1 < length) {
            sum += readU16(bytes, index)
            index += 2
        }
        if (index < length) sum += (bytes[index].toInt() and 0xFF) shl 8
        while (sum shr 16 != 0) sum = (sum and 0xFFFF) + (sum shr 16)
        return sum
    }

    private fun readU16(bytes: ByteArray, offset: Int): Int =
        ((bytes[offset].toInt() and 0xFF) shl 8) or (bytes[offset + 1].toInt() and 0xFF)

    private fun readU32(bytes: ByteArray, offset: Int): Long {
        var value = 0L
        for (index in offset until offset + 4) {
            value = (value shl 8) or (bytes[index].toLong() and 0xFF)
        }
        return value
    }
}
