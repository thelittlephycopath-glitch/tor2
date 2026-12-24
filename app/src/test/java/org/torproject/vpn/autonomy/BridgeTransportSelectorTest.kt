package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class BridgeTransportSelectorTest {
    private fun candidate(
        transport: Transport,
        successRate: Double = 0.5,
        latencyMillis: Long = 2_500L,
        failures: Int = 0,
        blocked: Boolean = false
    ) = BridgeCandidate(transport, successRate, latencyMillis, failures, blocked)

    @Test
    fun picksTheBestRankedEligibleTransport() {
        val ranked = listOf(
            candidate(Transport.OBFS4, successRate = 0.9),
            candidate(Transport.SNOWFLAKE, successRate = 0.4)
        )
        assertEquals(Transport.OBFS4, BridgeTransportSelector.next(Transport.SNOWFLAKE, ranked))
    }

    @Test
    fun neverReturnsTheCurrentTransport() {
        val ranked = listOf(
            candidate(Transport.SNOWFLAKE, successRate = 0.9),
            candidate(Transport.OBFS4, successRate = 0.4)
        )
        assertEquals(Transport.OBFS4, BridgeTransportSelector.next(Transport.SNOWFLAKE, ranked))
    }

    @Test
    fun skipsKnownBlockedTransports() {
        val ranked = listOf(
            candidate(Transport.OBFS4, successRate = 0.9, blocked = true),
            candidate(Transport.SNOWFLAKE, successRate = 0.3)
        )
        // OBFS4 is blocked and SNOWFLAKE is current: nothing eligible.
        assertNull(BridgeTransportSelector.next(Transport.SNOWFLAKE, ranked))
        // From OBFS4, the blocked transport is skipped but SNOWFLAKE remains.
        assertEquals(Transport.SNOWFLAKE, BridgeTransportSelector.next(Transport.OBFS4, ranked))
    }

    @Test
    fun ignoresTransportsThatAreNotAvailable() {
        val ranked = listOf(candidate(Transport.WEBTUNNEL, successRate = 0.99))
        assertNull(BridgeTransportSelector.next(Transport.SNOWFLAKE, ranked))
    }

    @Test
    fun returnsNullWhenNothingIsEligible() {
        assertNull(BridgeTransportSelector.next(Transport.SNOWFLAKE, emptyList()))
    }

    @Test
    fun pinnedToRustCoreSelectorVectors() {
        // Pinned cross-language vectors: gtor_core::autonomy::select_next_transport uses the
        // same best-first order and skips the failed transport, known-blocked transports,
        // and transports outside the available set.
        val ranked = listOf(
            candidate(Transport.SNOWFLAKE, successRate = 0.9),
            candidate(Transport.OBFS4, successRate = 0.5, blocked = true),
            candidate(Transport.WEBTUNNEL, successRate = 1.0)
        )
        // OBFS4 is known blocked and WEBTUNNEL is outside the built-in availability.
        assertNull(BridgeTransportSelector.next(Transport.SNOWFLAKE, ranked))
        // With WEBTUNNEL available, the first eligible transport is WEBTUNNEL
        // (SNOWFLAKE is the current transport and OBFS4 is known blocked).
        assertEquals(
            Transport.WEBTUNNEL,
            BridgeTransportSelector.next(
                Transport.SNOWFLAKE,
                ranked,
                setOf(Transport.SNOWFLAKE, Transport.OBFS4, Transport.WEBTUNNEL)
            )
        )
    }
}
