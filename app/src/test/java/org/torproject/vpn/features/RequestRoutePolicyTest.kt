package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Test

class RequestRoutePolicyTest {
    private fun blockedPolicy(): RequestRoutePolicy {
        val list = Blocklist()
        list.parse("0.0.0.0 ads.example.com\n")
        return RequestRoutePolicy.new().withBlocklist(list)
    }

    @Test
    fun defaultRoutesThroughTheVpn() {
        val policy = RequestRoutePolicy.new()
        assertEquals(
            RequestRoute.THROUGH_VPN,
            policy.decide(Request("org.example.app", "example.com"))
        )
    }

    @Test
    fun aBlockedHostIsBlocked() {
        val policy = blockedPolicy()
        assertEquals(
            RequestRoute.BLOCKED,
            policy.decide(Request("org.example.app", "ads.example.com"))
        )
    }

    @Test
    fun aDirectSplitRuleBypassesTheVpn() {
        val selection = SplitTunnelSelection.new().rule("ads.example.com", SplitTarget.Direct)
        val policy = RequestRoutePolicy.new().withSplitTunnel(selection)
        assertEquals(
            RequestRoute.DIRECT,
            policy.decide(Request("org.example.app", "ads.example.com"))
        )
        assertEquals(
            RequestRoute.THROUGH_VPN,
            policy.decide(Request("org.example.app", "other.example.com"))
        )
    }

    @Test
    fun filterDnsHostsRemovesBlockedHostsAndKeepsRoutes() {
        val list = Blocklist()
        list.parse("0.0.0.0 ads.example.com\n")
        val policy = RequestRoutePolicy.new().withBlocklist(list)
        val filtered = policy.filterDnsHosts(listOf("ads.example.com", "example.com"))
        assertEquals(1, filtered.size)
        assertEquals("example.com", filtered[0].host)
        assertEquals(RequestRoute.THROUGH_VPN, filtered[0].route)
    }
}
