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
}
