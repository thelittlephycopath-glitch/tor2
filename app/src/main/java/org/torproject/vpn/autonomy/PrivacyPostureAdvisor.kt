package org.torproject.vpn.autonomy

/**
 * Actionable configuration gaps visible from a read-only VPN path snapshot.
 *
 * These findings are advisory and describe only Android routing/settings configuration; they do
 * not prove packet enforcement, DNS behavior, or leak resistance.
 */
enum class PrivacyPostureIssue {
    VPN_TRANSPORT_INACTIVE,
    IPV4_DEFAULT_ROUTE_MISSING,
    IPV6_DEFAULT_ROUTE_MISSING,
    TOR_DNS_SERVERS_NOT_VISIBLE,
    ALWAYS_ON_VPN_NOT_CONFIGURED,
    LOCKDOWN_NOT_ENABLED
}

/**
 * Turns a diagnostic path snapshot into a small, deterministic list of hardening suggestions.
 *
 * This class is side-effect free and performs no probes. It never upgrades configuration facts
 * into leak-verification evidence; [LeakVerificationGate] remains the only authority for that.
 */
object PrivacyPostureAdvisor {
    fun assess(snapshot: AndroidVpnPathSnapshot): List<PrivacyPostureIssue> {
        val issues = ArrayList<PrivacyPostureIssue>()
        if (!snapshot.vpnTransportActive) {
            issues += PrivacyPostureIssue.VPN_TRANSPORT_INACTIVE
        } else {
            if (!snapshot.ipv4DefaultRoutePresent) {
                issues += PrivacyPostureIssue.IPV4_DEFAULT_ROUTE_MISSING
            }
            if (!snapshot.ipv6DefaultRoutePresent) {
                issues += PrivacyPostureIssue.IPV6_DEFAULT_ROUTE_MISSING
            }
            if (!snapshot.expectedTorDnsServersPresent) {
                issues += PrivacyPostureIssue.TOR_DNS_SERVERS_NOT_VISIBLE
            }
        }
        if (!snapshot.alwaysOnVpnPackageMatches) {
            issues += PrivacyPostureIssue.ALWAYS_ON_VPN_NOT_CONFIGURED
        }
        if (!snapshot.lockdownSettingEnabled) {
            issues += PrivacyPostureIssue.LOCKDOWN_NOT_ENABLED
        }
        return issues
    }
}
