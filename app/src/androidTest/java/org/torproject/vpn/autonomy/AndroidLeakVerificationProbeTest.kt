package org.torproject.vpn.autonomy

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class AndroidLeakVerificationProbeTest {
    @Test
    fun diagnosticConfigurationNeverBecomesEnforcementEvidence() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val probe = AndroidLeakVerificationProbe(context)

        val report = probe.collectDiagnosticReport(
            checkedAtElapsedRealtimeMillis = 1_234L,
            sessionGeneration = 7L
        )

        assertEquals(1_234L, report.snapshot.observedAtElapsedRealtimeMillis)
        assertEquals(1_234L, report.evidence.checkedAtElapsedRealtimeMillis)
        assertEquals(7L, report.evidence.sessionGeneration)
        assertFalse(report.evidence.ipv4DefaultRouteProtected)
        assertFalse(report.evidence.ipv6ContainedOrBlocked)
        assertFalse(report.evidence.dnsProtectedByTunnel)
        assertFalse(report.evidence.systemLockdownVerified)
        assertFalse(report.evidence.appRoutingVerified)

        val result = LeakVerificationGate().evaluate(
            evidence = report.evidence,
            nowElapsedRealtimeMillis = 1_234L
        )

        assertFalse(result.passed)
        assertTrue(result.failures.contains(LeakVerificationFailure.IPV4_ROUTE_NOT_VERIFIED))
        assertTrue(result.failures.contains(LeakVerificationFailure.IPV6_NOT_CONTAINED))
        assertTrue(result.failures.contains(LeakVerificationFailure.DNS_NOT_PROTECTED))
        assertTrue(result.failures.contains(LeakVerificationFailure.SYSTEM_LOCKDOWN_NOT_VERIFIED))
        assertTrue(result.failures.contains(LeakVerificationFailure.APP_ROUTING_NOT_VERIFIED))
    }
}
