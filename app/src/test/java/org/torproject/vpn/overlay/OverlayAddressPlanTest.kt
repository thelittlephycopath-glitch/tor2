package org.torproject.vpn.overlay

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class OverlayAddressPlanTest {
    private fun ip(a: Int, b: Int, c: Int, d: Int): Long =
        (a.toLong() shl 24) or (b.toLong() shl 16) or (c.toLong() shl 8) or d.toLong()

    @Test
    fun onlyLabAndRfc2544HostsAreAllowed() {
        assertTrue(OverlayAddressPlan.isAllowedHost(ip(10, 255, 0, 1)))
        assertTrue(OverlayAddressPlan.isAllowedHost(ip(10, 255, 0, 254)))
        assertTrue(OverlayAddressPlan.isAllowedHost(ip(198, 18, 0, 0)))
        assertTrue(OverlayAddressPlan.isAllowedHost(ip(198, 19, 255, 255)))

        assertFalse(OverlayAddressPlan.isAllowedHost(ip(10, 255, 0, 0)))
        assertFalse(OverlayAddressPlan.isAllowedHost(ip(10, 255, 0, 255)))
        assertFalse(OverlayAddressPlan.isAllowedHost(ip(198, 17, 255, 255)))
        assertFalse(OverlayAddressPlan.isAllowedHost(ip(198, 20, 0, 0)))
        assertFalse(OverlayAddressPlan.isAllowedHost(ip(1, 1, 1, 1)))
        assertFalse(OverlayAddressPlan.isAllowedHost(-1L))
        assertFalse(OverlayAddressPlan.isAllowedHost(0x1_0000_0000L))
    }

    @Test
    fun broadcastsAreEmulatedOnlyInsideTheSwitch() {
        assertTrue(OverlayAddressPlan.isOverlayBroadcast(ip(255, 255, 255, 255)))
        assertTrue(OverlayAddressPlan.isOverlayBroadcast(ip(10, 255, 0, 255)))
        assertFalse(OverlayAddressPlan.isOverlayBroadcast(ip(10, 255, 0, 1)))
        assertFalse(OverlayAddressPlan.isOverlayBroadcast(ip(198, 18, 0, 1)))

        assertTrue(OverlayAddressPlan.isForbiddenEgress(ip(255, 255, 255, 255)))
        assertTrue(OverlayAddressPlan.isForbiddenEgress(ip(10, 255, 0, 255)))
        assertTrue(OverlayAddressPlan.isForbiddenEgress(ip(8, 8, 8, 8)))
        assertTrue(OverlayAddressPlan.isForbiddenEgress(ip(240, 0, 0, 1)))
        assertFalse(OverlayAddressPlan.isForbiddenEgress(ip(198, 18, 0, 1)))
    }

    @Test
    fun overlayTargetsAcceptAllowedHostsAndBroadcastsOnly() {
        assertTrue(OverlayAddressPlan.isAllowedOverlayTarget(ip(10, 255, 0, 2)))
        assertTrue(OverlayAddressPlan.isAllowedOverlayTarget(ip(198, 18, 1, 2)))
        assertTrue(OverlayAddressPlan.isAllowedOverlayTarget(ip(255, 255, 255, 255)))
        assertFalse(OverlayAddressPlan.isAllowedOverlayTarget(ip(192, 168, 1, 1)))
        assertFalse(OverlayAddressPlan.isAllowedOverlayTarget(ip(198, 17, 0, 1)))
    }
}
