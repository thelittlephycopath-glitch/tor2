package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BridgeTransportFailoverTest {
    @Test
    fun alternatesBetweenTheBuiltInTransports() {
        assertEquals(Transport.OBFS4, BridgeTransportFailover.next(Transport.SNOWFLAKE))
        assertEquals(Transport.SNOWFLAKE, BridgeTransportFailover.next(Transport.OBFS4))
    }

    @Test
    fun leavesOtherTransportsUnchanged() {
        assertNull(BridgeTransportFailover.next(Transport.WEBTUNNEL))
        assertNull(BridgeTransportFailover.next(Transport.DIRECT_BRIDGE))
    }

    @Test
    fun twoFailoversReturnToTheOriginalTransport() {
        val start = Transport.SNOWFLAKE
        val once = BridgeTransportFailover.next(start)!!
        assertEquals(start, BridgeTransportFailover.next(once))
    }
}
