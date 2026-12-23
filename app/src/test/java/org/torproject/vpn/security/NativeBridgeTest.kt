package org.torproject.vpn.security

import org.junit.Assert.assertEquals
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.torproject.vpn.autonomy.BridgeLineRotation

class NativeBridgeTest {
    @Test
    fun nativeRotationMatchesTheKotlinFallbackWhenLoaded() {
        assumeTrue("Native library not on java.library.path", NativeBridge.isAvailable())
        val lines = listOf("line-a", "line-b", "line-c")
        assertEquals(listOf("line-b", "line-c", "line-a"), NativeBridge.rotateBridgeLines(lines))
    }

    @Test
    fun rotationRemainsALosslessPermutationWithOrWithoutTheNativeCore() {
        val lines = listOf("line-a", "line-b", "line-c")
        val rotated = BridgeLineRotation.rotate(lines)
        assertEquals(lines.toSet(), rotated.toSet())
        assertEquals(lines.size, rotated.size)
        assertEquals(emptyList<String>(), BridgeLineRotation.rotate(emptyList()))
        assertEquals(listOf("only"), BridgeLineRotation.rotate(listOf("only")))
    }

    @Test
    fun nativeEchoReplyMatchesKotlinWhenLoaded() {
        assumeTrue("Native library not on java.library.path", NativeBridge.isAvailable())
        val request = buildEchoRequest()
        val native = NativeBridge.buildEchoReply(request)
        val kotlin = org.torproject.vpn.overlay.OverlayIpv4.buildEchoReply(request)
        assertEquals(kotlin?.toList(), native?.toList())
    }

    @Test
    fun nativeErrorClassMatchesTheDocumentedClassesWhenLoaded() {
        assumeTrue("Native library not on java.library.path", NativeBridge.isAvailable())
        // Same vectors as gtor_core::features::redact_error_class and FeaturesTest.
        assertEquals("timeout", NativeBridge.redactErrorClass("Timeout at 1.2.3.4"))
        assertEquals("bridge", NativeBridge.redactErrorClass("BRIDGE failed"))
        assertEquals("unknown", NativeBridge.redactErrorClass(""))
        assertEquals("error", NativeBridge.redactErrorClass("something else"))
    }

    private fun buildEchoRequest(): ByteArray {
        // IPv4 header (20) + ICMP echo request (8)
        val p = ByteArray(28)
        p[0] = 0x45
        p[2] = 0
        p[3] = 28
        p[8] = 64
        p[9] = 1 // ttl, icmp
        // src 10.255.0.2 dst 10.255.0.1
        p[12] = 10
        p[13] = 255.toByte()
        p[14] = 0
        p[15] = 2
        p[16] = 10
        p[17] = 255.toByte()
        p[18] = 0
        p[19] = 1
        // ip checksum
        var sum = 0
        for (i in 0 until 20 step 2) {
            sum +=
                ((p[i].toInt() and 0xff) shl 8) or (p[i + 1].toInt() and 0xff)
        }
        while ((sum ushr 16) != 0) sum = (sum and 0xffff) + (sum ushr 16)
        val csum = (sum.inv() and 0xffff)
        p[10] = ((csum ushr 8) and 0xff).toByte()
        p[11] = (csum and 0xff).toByte()
        // icmp echo request type=8 code=0 id=1 seq=2
        p[20] = 8
        p[21] = 0
        p[22] = 0
        p[23] = 0
        p[24] = 0
        p[25] = 1
        p[26] = 0
        p[27] = 2
        var isum = 0
        for (i in 20 until 28 step 2) {
            isum +=
                ((p[i].toInt() and 0xff) shl 8) or (p[i + 1].toInt() and 0xff)
        }
        while ((isum ushr 16) != 0) isum = (isum and 0xffff) + (isum ushr 16)
        val ic = (isum.inv() and 0xffff)
        p[22] = ((ic ushr 8) and 0xff).toByte()
        p[23] = (ic and 0xff).toByte()
        return p
    }
}
