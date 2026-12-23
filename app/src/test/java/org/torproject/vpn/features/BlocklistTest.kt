package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Test

class BlocklistTest {
    private fun list(text: String): Blocklist = Blocklist().also { it.parse(text) }

    @Test
    fun hostsFileLinesBlockExactHosts() {
        val list = list("0.0.0.0 ads.example.com\n127.0.0.1 tracker.example.net\n")
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("ads.example.com"))
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("ADS.example.com."))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("sub.ads.example.com"))
    }

    @Test
    fun abpDomainAnchorBlocksSubdomainsAndTheDomain() {
        val list = list("||ads.example.com^\n")
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("ads.example.com"))
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("x.y.ads.example.com"))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("noteads.example.com"))
    }

    @Test
    fun exceptionsAlwaysWin() {
        val list = list("||example.com^\n@@||good.example.com^\n")
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("bad.example.com"))
        assertEquals(Blocklist.Decision.EXCEPTED, list.decide("good.example.com"))
        assertEquals(Blocklist.Decision.EXCEPTED, list.decide("api.good.example.com"))
    }

    @Test
    fun exactExceptionOnlyMatchesTheExactHost() {
        val list = list("||example.com^\n@@good.example.com\n")
        assertEquals(Blocklist.Decision.EXCEPTED, list.decide("good.example.com"))
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("sub.good.example.com"))
    }

    @Test
    fun unsupportedRulesAreRejectedNotHalfSupported() {
        val stats = Blocklist().parse(
            "||example.com^\$third-party\n/regex/\nexample.com##.ad\nexample.com/path\n||bad host^\n"
        )
        assertEquals(0, stats.accepted)
        assertEquals(5, stats.rejected)
    }

    @Test
    fun commentsAndBlanksAreIgnored() {
        val stats = Blocklist().parse("# comment\n! adblock comment\n\n   \n")
        assertEquals(Blocklist.ParseStats(), stats)
    }

    @Test
    fun duplicatesAreCounted() {
        val stats = Blocklist().parse("||a.example.com^\n||a.example.com^\n")
        assertEquals(1, stats.accepted)
        assertEquals(1, stats.duplicates)
    }

    @Test
    fun leadingWildcardIsASubdomainRule() {
        val list = list("*.ads.example.com\n")
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("x.ads.example.com"))
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("ads.example.com"))
    }

    @Test
    fun invalidHostsAreNeverBlocked() {
        val list = list("||example.com^\n")
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide(""))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("exa mple.com"))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("https://example.com"))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("a".repeat(300)))
    }

    @Test
    fun parseAndMatchArePinnedToTheRustCore() {
        // Pinned cross-language vectors: gtor_core::blocklist uses the same list and hosts.
        val list = list(
            "||track.example.com^\n0.0.0.0 ads.example.net\n@@||safe.track.example.com^\n"
        )
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("a.track.example.com"))
        assertEquals(Blocklist.Decision.BLOCKED, list.decide("ads.example.net"))
        assertEquals(Blocklist.Decision.EXCEPTED, list.decide("safe.track.example.com"))
        assertEquals(Blocklist.Decision.NOT_LISTED, list.decide("track.example.org"))
    }

    @Test
    fun normalizationIsSharedWithTheIsolationModel() {
        assertEquals("example.com", Blocklist.normalizeHost(" Example.COM. "))
        assertEquals(null, Blocklist.normalizeHost("exa mple.com"))
    }
}
