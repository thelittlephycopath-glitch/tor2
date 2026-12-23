package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DiagnosticsEnvelopeTest {
    private val summary = DiagnosticsSummary(
        appVersion = "1.0",
        state = HealthState.READY,
        isolation = IsolationScope.PER_APP,
        profile = StealthProfile.AUTO,
        lastErrorClass = "timeout"
    ).toRedactedJson()

    @Test
    fun roundTripRestoresTheSummary() {
        val sealed = DiagnosticsEnvelope.seal(summary, "correct horse".toCharArray())
        assertEquals(summary, DiagnosticsEnvelope.open(sealed, "correct horse".toCharArray()))
    }

    @Test
    fun envelopesArePrefixedAndRandomized() {
        val first = DiagnosticsEnvelope.seal(summary, "pass".toCharArray())
        val second = DiagnosticsEnvelope.seal(summary, "pass".toCharArray())
        assertTrue(first.startsWith(DiagnosticsEnvelope.PREFIX + ":"))
        assertNotEquals(first, second)
    }

    @Test
    fun wrongPassphraseFailsClosed() {
        val sealed = DiagnosticsEnvelope.seal(summary, "right".toCharArray())
        assertNull(DiagnosticsEnvelope.open(sealed, "wrong".toCharArray()))
    }

    @Test
    fun tamperedOrMalformedEnvelopesFailClosed() {
        val sealed = DiagnosticsEnvelope.seal(summary, "pass".toCharArray())
        val tampered = sealed.dropLast(4) + "ffff"
        assertNull(DiagnosticsEnvelope.open(tampered, "pass".toCharArray()))
        assertNull(DiagnosticsEnvelope.open("", "pass".toCharArray()))
        assertNull(DiagnosticsEnvelope.open("GTORDX1:x:y", "pass".toCharArray()))
        assertNull(DiagnosticsEnvelope.open("OTHER:00:11:22", "pass".toCharArray()))
        assertNull(DiagnosticsEnvelope.open("GTORDX1:zz:00:11", "pass".toCharArray()))
    }

    @Test
    fun emptyPassphraseIsRejected() {
        var rejected = false
        try {
            DiagnosticsEnvelope.seal(summary, CharArray(0))
        } catch (_: IllegalArgumentException) {
            rejected = true
        }
        assertTrue(rejected)
        assertNull(DiagnosticsEnvelope.open("GTORDX1:00:11:22", CharArray(0)))
    }
}
