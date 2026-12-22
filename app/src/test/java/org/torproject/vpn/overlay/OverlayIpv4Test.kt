package org.torproject.vpn.overlay

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class OverlayIpv4Test {
    private val source = 0x0AFF0001L
    private val destination = 0xC6120002L

    /** Independent checksum implementation used only to build and verify fixtures. */
    private fun checksum(bytes: ByteArray, length: Int): Int {
        var sum = 0
        var index = 0
        while (index + 1 < length) {
            sum += ((bytes[index].toInt() and 0xFF) shl 8) or (bytes[index + 1].toInt() and 0xFF)
            index += 2
        }
        if (index < length) sum += (bytes[index].toInt() and 0xFF) shl 8
        while (sum > 0xFFFF) sum = (sum and 0xFFFF) + (sum shr 16)
        return sum.inv() and 0xFFFF
    }

    private fun writeU32(bytes: ByteArray, offset: Int, value: Long) {
        for (shift in 0 until 4) {
            bytes[offset + shift] = ((value shr (24 - shift * 8)) and 0xFF).toByte()
        }
    }

    private fun packet(
        ttl: Int = 64,
        protocol: Int = 17,
        payloadSize: Int = 4,
        headerOptionsSize: Int = 0
    ): ByteArray {
        val headerLength = 20 + headerOptionsSize
        val totalLength = headerLength + payloadSize
        val bytes = ByteArray(totalLength)
        bytes[0] = (0x40 or (headerLength / 4)).toByte()
        bytes[2] = ((totalLength shr 8) and 0xFF).toByte()
        bytes[3] = (totalLength and 0xFF).toByte()
        bytes[8] = ttl.toByte()
        bytes[9] = protocol.toByte()
        writeU32(bytes, 12, source)
        writeU32(bytes, 16, destination)
        for (index in 0 until payloadSize) {
            bytes[headerLength + index] = (0x40 + index).toByte()
        }
        val sum = checksum(bytes, headerLength)
        bytes[10] = ((sum shr 8) and 0xFF).toByte()
        bytes[11] = (sum and 0xFF).toByte()
        return bytes
    }

    @Test
    fun parsesAValidHeader() {
        val header = OverlayIpv4.parse(packet())

        assertNotNull(header)
        header!!
        assertEquals(source, header.sourceAddress)
        assertEquals(destination, header.destinationAddress)
        assertEquals(17, header.protocol)
        assertEquals(64, header.ttl)
        assertEquals(20, header.payloadOffset)
        assertEquals(24, header.totalLength)
    }

    @Test
    fun rejectsMalformedHeaders() {
        assertNull(OverlayIpv4.parse(ByteArray(19)))

        val wrongVersion = packet()
        wrongVersion[0] = 0x55
        assertNull(OverlayIpv4.parse(wrongVersion))

        val shortHeader = packet()
        shortHeader[0] = 0x44
        assertNull(OverlayIpv4.parse(shortHeader))

        val headerLongerThanPacket = packet()
        headerLongerThanPacket[0] = 0x4F
        assertNull(OverlayIpv4.parse(headerLongerThanPacket))

        val totalTooSmall = packet()
        totalTooSmall[2] = 0
        totalTooSmall[3] = 10
        assertNull(OverlayIpv4.parse(totalTooSmall))

        val totalTooLarge = packet()
        totalTooLarge[3] = 120
        assertNull(OverlayIpv4.parse(totalTooLarge))

        assertNull(OverlayIpv4.parse(packet(ttl = 0)))
    }

    @Test
    fun forwardDecrementsTtlAndRecomputesAValidChecksum() {
        val original = packet(ttl = 9)
        val forwarded = OverlayIpv4.forward(original)

        assertNotNull(forwarded)
        forwarded!!
        assertEquals(8, forwarded[8].toInt())
        assertEquals(original.size, forwarded.size)
        // The independent checksum over the forwarded header must verify.
        var sum = 0
        for (index in 0 until 20 step 2) {
            sum += ((forwarded[index].toInt() and 0xFF) shl 8) or
                (forwarded[index + 1].toInt() and 0xFF)
        }
        while (sum > 0xFFFF) sum = (sum and 0xFFFF) + (sum shr 16)
        assertEquals(0xFFFF, sum)
        // Payload is preserved.
        assertArrayEquals(original.copyOfRange(20, original.size), forwarded.copyOfRange(20, 24))
        // Original array is untouched.
        assertEquals(9, original[8].toInt())
    }

    @Test
    fun forwardKeepsHeaderOptionsAndChecksumsOnlyTheHeader() {
        val original = packet(payloadSize = 6, headerOptionsSize = 4)
        val forwarded = OverlayIpv4.forward(original)

        assertNotNull(forwarded)
        forwarded!!
        assertEquals(24, OverlayIpv4.parse(forwarded)?.payloadOffset)
        assertEquals(30, forwarded.size)
        var sum = 0
        for (index in 0 until 24 step 2) {
            sum += ((forwarded[index].toInt() and 0xFF) shl 8) or
                (forwarded[index + 1].toInt() and 0xFF)
        }
        while (sum > 0xFFFF) sum = (sum and 0xFFFF) + (sum shr 16)
        assertEquals(0xFFFF, sum)
    }

    @Test
    fun forwardRejectsExhaustedTtlAndBadChecksum() {
        assertNull(OverlayIpv4.forward(packet(ttl = 1)))

        val corrupted = packet()
        corrupted[10] = (corrupted[10] + 1).toByte()
        assertNull(OverlayIpv4.forward(corrupted))

        assertNull(OverlayIpv4.forward(ByteArray(0)))
    }
}
