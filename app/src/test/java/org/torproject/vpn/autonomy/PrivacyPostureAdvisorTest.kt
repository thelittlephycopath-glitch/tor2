package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PrivacyPostureAdvisorTest {
    private fun snapshot(
        vpnTransportActive: Boolean = true,
        ipv4DefaultRoutePresent: Boolean = true,
        ipv6DefaultRoutePresent: Boolean = true,
        expectedTorDnsServersPresent: Boolean = true,
        alwaysOnVpnPackageMatches: Boolean = true,
        lockdownSettingEnabled: Boolean = true
    ) = AndroidVpnPathSnapshot(
        observedAtElapsedRealtimeMillis = 1000L,
        vpnTransportActive = vpnTransportActive,
        ipv4DefaultRoutePresent = ipv4DefaultRoutePresent,
        ipv6DefaultRoutePresent = ipv6DefaultRoutePresent,
        expectedTorDnsServersPresent = expectedTorDnsServersPresent,
        alwaysOnVpnPackageMatches = alwaysOnVpnPackageMatches,
        lockdownSettingEnabled = lockdownSettingEnabled
    )

    @Test
    fun fullyConfiguredPathReportsNoIssues() {
        assertTrue(PrivacyPostureAdvisor.assess(snapshot()).isEmpty())
    }

    @Test
    fun inactiveVpnTransportReportsOnlyTransportAndSettingsGaps() {
        assertEquals(
            listOf(
                PrivacyPostureIssue.VPN_TRANSPORT_INACTIVE,
                PrivacyPostureIssue.ALWAYS_ON_VPN_NOT_CONFIGURED,
                PrivacyPostureIssue.LOCKDOWN_NOT_ENABLED
            ),
            PrivacyPostureAdvisor.assess(
                snapshot(
                    vpnTransportActive = false,
                    alwaysOnVpnPackageMatches = false,
                    lockdownSettingEnabled = false
                )
            )
        )
    }

    @Test
    fun missingRoutesAndDnsAreReportedIndividually() {
        assertEquals(
            listOf(
                PrivacyPostureIssue.IPV6_DEFAULT_ROUTE_MISSING,
                PrivacyPostureIssue.TOR_DNS_SERVERS_NOT_VISIBLE
            ),
            PrivacyPostureAdvisor.assess(
                snapshot(
                    ipv6DefaultRoutePresent = false,
                    expectedTorDnsServersPresent = false
                )
            )
        )
    }

    @Test
    fun alwaysOnAndLockdownAreReportedIndependently() {
        assertEquals(
            listOf(PrivacyPostureIssue.LOCKDOWN_NOT_ENABLED),
            PrivacyPostureAdvisor.assess(snapshot(lockdownSettingEnabled = false))
        )
        assertEquals(
            listOf(PrivacyPostureIssue.ALWAYS_ON_VPN_NOT_CONFIGURED),
            PrivacyPostureAdvisor.assess(snapshot(alwaysOnVpnPackageMatches = false))
        )
    }
}
