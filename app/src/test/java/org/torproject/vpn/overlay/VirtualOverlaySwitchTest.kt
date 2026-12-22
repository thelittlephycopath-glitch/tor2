package org.torproject.vpn.overlay

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class VirtualOverlaySwitchTest {
    private fun ip(a: Int, b: Int, c: Int, d: Int): Long =
        (a.toLong() shl 24) or (b.toLong() shl 16) or (c.toLong() shl 8) or d.toLong()

    private val hostA = ip(10, 255, 0, 1)
    private val hostB = ip(198, 18, 0, 2)
    private val hostC = ip(198, 18, 0, 3)

    private fun frame(source: Long, destination: Long, hopLimit: Int = 4, body: Byte = 7) =
        OverlayFrame(source, destination, hopLimit, byteArrayOf(body))

    @Test
    fun attachesOnlyValidUniqueHosts() {
        val switch = VirtualOverlaySwitch()
        assertTrue(switch.attachPort("a", hostA))
        assertTrue(switch.attachPort("b", hostB))
        assertFalse(switch.attachPort("a", hostC))
        assertFalse(switch.attachPort("c", hostA))
        assertFalse(switch.attachPort("d", ip(8, 8, 8, 8)))
        assertFalse(switch.attachPort("e", ip(255, 255, 255, 255)))
        assertEquals(2, switch.portCount())
    }

    @Test
    fun unicastIsDeliveredOnlyToTheTargetPortWithDecrementedHopLimit() {
        val switch = VirtualOverlaySwitch()
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)
        switch.attachPort("c", hostC)

        val deliveries = switch.submit("a", frame(hostA, hostB, hopLimit = 3, body = 9))

        assertEquals(1, deliveries.size)
        assertEquals("b", deliveries[0].portId)
        assertEquals(2, deliveries[0].frame.hopLimit)
        assertEquals(hostA, deliveries[0].frame.sourceAddress)
        assertEquals(9.toByte(), deliveries[0].frame.payload[0])
        assertEquals(1L, switch.framesDelivered)
    }

    @Test
    fun broadcastsReachEveryOtherPortAndNeverTheSender() {
        val switch = VirtualOverlaySwitch()
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)
        switch.attachPort("c", hostC)

        val limited = switch.submit("a", frame(hostA, OverlayAddressPlan.LIMITED_BROADCAST))
        assertEquals(setOf("b", "c"), limited.map { it.portId }.toSet())
        assertEquals(2L, switch.framesDelivered)

        val directed = switch.submit("a", frame(hostA, OverlayAddressPlan.LAB_SUBNET_BROADCAST))
        assertEquals(setOf("b", "c"), directed.map { it.portId }.toSet())
    }

    @Test
    fun invalidSourceTargetAndHopLimitAreDroppedWithSeparateCounters() {
        val switch = VirtualOverlaySwitch()
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)

        assertTrue(switch.submit("missing", frame(hostA, hostB)).isEmpty())
        assertTrue(switch.submit("a", frame(hostB, hostB)).isEmpty())
        assertTrue(switch.submit("a", frame(hostA, ip(8, 8, 8, 8))).isEmpty())
        assertTrue(switch.submit("a", frame(hostA, ip(240, 0, 0, 1))).isEmpty())
        assertTrue(switch.submit("a", frame(hostA, hostB, hopLimit = 0)).isEmpty())

        // Two submits had a bad source: an unknown port id, then a mismatched source address.
        assertEquals(2L, switch.droppedInvalidSource)
        assertEquals(2L, switch.droppedInvalidTarget)
        assertEquals(1L, switch.droppedHopLimit)
        assertEquals(0L, switch.framesDelivered)
    }

    @Test
    fun unknownUnicastAndSelfUnicastAreDropped() {
        val switch = VirtualOverlaySwitch()
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)

        assertTrue(switch.submit("a", frame(hostA, hostC)).isEmpty())
        assertTrue(switch.submit("a", frame(hostA, hostA)).isEmpty())
        assertEquals(2L, switch.droppedUnknownUnicast)
    }

    @Test
    fun perPortWindowBudgetIsEnforcedAndRecoversAfterTheWindow() {
        var now = 0L
        val switch = VirtualOverlaySwitch(
            clockMillis = { now },
            maxFramesPerWindow = 2,
            rateWindowMillis = 1_000L
        )
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)

        assertEquals(1, switch.submit("a", frame(hostA, hostB)).size)
        assertEquals(1, switch.submit("a", frame(hostA, hostB)).size)
        assertTrue(switch.submit("a", frame(hostA, hostB)).isEmpty())
        assertEquals(1L, switch.droppedRateLimited)

        // Port b has its own budget.
        assertEquals(1, switch.submit("b", frame(hostB, hostA)).size)

        now = 1_000L
        assertEquals(1, switch.submit("a", frame(hostA, hostB)).size)
        assertEquals(1L, switch.droppedRateLimited)
    }

    @Test
    fun clockGoingBackwardsStartsAFreshWindow() {
        var now = 500L
        val switch = VirtualOverlaySwitch(
            clockMillis = { now },
            maxFramesPerWindow = 1,
            rateWindowMillis = 1_000L
        )
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)

        assertEquals(1, switch.submit("a", frame(hostA, hostB)).size)
        assertTrue(switch.submit("a", frame(hostA, hostB)).isEmpty())
        now = 100L
        assertEquals(1, switch.submit("a", frame(hostA, hostB)).size)
    }

    @Test
    fun detachingAPortRemovesItFromDeliveryAndFreesItsAddress() {
        val switch = VirtualOverlaySwitch()
        switch.attachPort("a", hostA)
        switch.attachPort("b", hostB)
        assertTrue(switch.detachPort("b"))
        assertFalse(switch.detachPort("b"))
        assertTrue(switch.submit("a", frame(hostA, hostB)).isEmpty())
        assertTrue(switch.submit("a", frame(hostA, OverlayAddressPlan.LIMITED_BROADCAST)).isEmpty())
        assertTrue(switch.attachPort("c", hostB))
    }

    @Test
    fun portLimitBoundsBroadcastFanOut() {
        val switch = VirtualOverlaySwitch(maxPorts = 2)
        assertTrue(switch.attachPort("a", hostA))
        assertTrue(switch.attachPort("b", hostB))
        assertFalse(switch.attachPort("c", hostC))
        assertEquals(2, switch.portCount())

        val deliveries = switch.submit("a", frame(hostA, OverlayAddressPlan.LIMITED_BROADCAST))
        assertEquals(1, deliveries.size)
        assertEquals("b", deliveries[0].portId)
    }

    @Test
    fun egressGuardRejectsBroadcastsAndOutOfRangeDestinations() {
        assertTrue(OverlayEgressGuard.mayEgress(frame(hostA, hostB)))
        assertFalse(
            OverlayEgressGuard.mayEgress(
                frame(hostA, OverlayAddressPlan.LIMITED_BROADCAST)
            )
        )
        assertFalse(
            OverlayEgressGuard.mayEgress(
                frame(hostA, OverlayAddressPlan.LAB_SUBNET_BROADCAST)
            )
        )
        assertFalse(OverlayEgressGuard.mayEgress(frame(hostA, ip(8, 8, 8, 8))))
        assertFalse(OverlayEgressGuard.mayEgress(frame(hostA, hostB, hopLimit = 0)))
    }
}
