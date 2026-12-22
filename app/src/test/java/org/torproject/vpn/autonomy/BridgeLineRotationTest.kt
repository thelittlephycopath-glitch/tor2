package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class BridgeLineRotationTest {
    @Test
    fun emptyAndSingleLineListsAreUnchanged() {
        assertEquals(emptyList<String>(), BridgeLineRotation.rotate(emptyList()))
        val single = listOf("obfs4 192.0.2.1:443 AAAA")
        assertSame(single, BridgeLineRotation.rotate(single))
    }

    @Test
    fun firstLineMovesToTheEndWithoutLosingAnyLine() {
        val lines = listOf("line-a", "line-b", "line-c")
        val rotated = BridgeLineRotation.rotate(lines)

        assertEquals(listOf("line-b", "line-c", "line-a"), rotated)
        assertEquals(lines.toSet(), rotated.toSet())
        assertEquals(lines.size, rotated.size)
    }

    @Test
    fun sizeRotationsRestoreTheOriginalOrder() {
        val lines = listOf("line-a", "line-b", "line-c", "line-d")
        var current = lines
        repeat(lines.size) { current = BridgeLineRotation.rotate(current) }

        assertEquals(lines, current)
    }
}
