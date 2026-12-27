package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Test

class SplitTunnelTest {
    @Test
    fun defaultRoutesUnmatchedHostsThroughTheVpn() {
        val selection = SplitTunnelSelection.new()
        assertEquals(SplitTarget.Vpn, selection.decide("example.com"))
    }

    @Test
    fun aRuleDomainMatchesTheExactHost() {
        val selection = SplitTunnelSelection.new().rule("ads.example.com", SplitTarget.Direct)
        assertEquals(SplitTarget.Direct, selection.decide("ads.example.com"))
    }

    @Test
    fun aRuleDomainMatchesSubdomains() {
        val selection = SplitTunnelSelection.new().rule("ads.example.com", SplitTarget.Direct)
        assertEquals(SplitTarget.Direct, selection.decide("sub.ads.example.com"))
        assertEquals(SplitTarget.Vpn, selection.decide("other.example.com"))
    }

    @Test
    fun theLongestMatchingDomainWins() {
        val selection = SplitTunnelSelection.new()
            .rule("example.com", SplitTarget.Vpn)
            .rule("ads.example.com", SplitTarget.Direct)
        assertEquals(SplitTarget.Direct, selection.decide("x.ads.example.com"))
        assertEquals(SplitTarget.Vpn, selection.decide("other.example.com"))
    }
}
