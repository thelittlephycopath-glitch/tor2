package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.torproject.vpn.autonomy.Transport

class FeaturesTest {
    @Test
    fun stealthProfilesRankEveryTransportExactlyOnce() {
        for (profile in StealthProfile.entries) {
            assertEquals(Transport.entries.toSet(), profile.transportOrder.toSet())
            assertEquals(Transport.entries.size, profile.transportOrder.size)
        }
    }

    @Test
    fun maxStealthPrefersObfuscatedTransports() {
        assertEquals(Transport.WEBTUNNEL, StealthProfile.MAX_STEALTH.transportOrder.first())
        assertEquals(Transport.DIRECT_BRIDGE, StealthProfile.AUTO.transportOrder.first())
    }

    @Test
    fun redactionKeepsOnlyCoarseClasses() {
        assertEquals("timeout", redactErrorClass("Timeout at 1.2.3.4"))
        assertEquals("bridge", redactErrorClass("BRIDGE failed"))
        assertEquals("error", redactErrorClass("something else"))
        assertEquals("unknown", redactErrorClass(""))
    }

    @Test
    fun healthLabelHasNoRawDetails() {
        val snapshot =
            HealthSnapshot(HealthState.RECOVERING, attempt = 2, lastErrorClass = "timeout")
        assertEquals("recovering (attempt 2): timeout", snapshot.label)
    }

    @Test
    fun diagnosticsJsonIsRedacted() {
        val summary = DiagnosticsSummary(
            appVersion = "1.0",
            state = HealthState.READY,
            isolation = IsolationScope.PER_APP,
            profile = StealthProfile.AUTO,
            lastErrorClass = "timeout"
        )
        val json = summary.toRedactedJson()
        assertTrue(json.contains("\"last_error_class\":\"timeout\""))
        assertFalse(json.contains("1.2.3.4"))
        assertFalse(json.contains("bridge"))
        // Pinned cross-language vector: gtor_core::features::DiagnosticsSummary emits this
        // exact JSON string for the same summary.
        assertEquals(
            "{\"app_version\":\"1.0\",\"state\":\"ready\",\"isolation\":\"per_app\"," +
                "\"profile\":\"auto\",\"last_error_class\":\"timeout\"}",
            json
        )
    }

    @Test
    fun recoveryV2GivesUpAtTheLimit() {
        assertEquals(RecoveryDecision.GiveUp, RecoveryPolicyV2.decide(3, 3, true))
    }

    @Test
    fun recoveryV2RotatesOnlyOnEvenRetries() {
        assertTrue(RecoveryPolicyV2.decide(2, 5, true) is RecoveryDecision.RotateTransport)
        assertTrue(RecoveryPolicyV2.decide(1, 5, true) is RecoveryDecision.RetrySame)
        assertTrue(RecoveryPolicyV2.decide(2, 5, false) is RecoveryDecision.RetrySame)
    }

    @Test
    fun recoveryV2DelayIsCapped() {
        val decision = RecoveryPolicyV2.decide(6, 10, false) as RecoveryDecision.RetrySame
        assertEquals(RecoveryPolicyV2.MAX_DELAY_MILLIS, decision.delayMillis)
    }

    @Test
    fun panicDefaultKeepsBridgesAndReconnect() {
        val plan = PanicPlan.safeDefault()
        assertTrue(plan.stopVpn)
        assertTrue(plan.clearLogs)
        assertFalse(plan.clearSealedBridgeLines)
        assertFalse(plan.disableAutoReconnect)
    }
}
