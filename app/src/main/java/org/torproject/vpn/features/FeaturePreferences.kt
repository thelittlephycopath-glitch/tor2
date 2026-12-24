package org.torproject.vpn.features

/**
 * Snapshot of the premium-feature preferences.
 *
 * Plain data so the policy models stay Android-free and unit-testable; the app fills it from
 * `PreferenceHelper`.
 */
data class FeaturePreferenceValues(
    val isolatePerApp: Boolean = false,
    val isolatePerRequest: Boolean = false,
    val preferStealthTransports: Boolean = false,
    val circuitPolicy: CircuitPolicySelection? = null,
    val protocolSelection: ProtocolSelection? = null
)

/**
 * Maps preferences to the pure policy models.
 *
 * Nothing here enforces isolation or transport choice by itself: the VPN service and the Tor
 * backend decide what can actually be honored.
 */
class FeaturePreferences(private val values: FeaturePreferenceValues) {
    /** Requested isolation scope; per-request implies per-app. */
    val isolationScope: IsolationScope
        get() = when {
            values.isolatePerRequest -> IsolationScope.PER_APP_REQUEST_CLASS
            values.isolatePerApp -> IsolationScope.PER_APP
            else -> IsolationScope.SHARED
        }

    val stealthProfile: StealthProfile
        get() = if (values.preferStealthTransports) {
            StealthProfile.MAX_STEALTH
        } else {
            StealthProfile.AUTO
        }

    /** Isolation bucket requested for one request of [appId]. */
    fun isolationKey(appId: String, requestClass: RequestClass): IsolationKey =
        IsolationKey.forRequest(isolationScope, appId, requestClass)

    /** Circuit policy selection; defaults to Reuse when not set. */
    val circuitPolicy: CircuitPolicySelection
        get() = values.circuitPolicy ?: CircuitPolicySelection.defaultSelection()

    /** Protocol selection; defaults to Tor when not set. */
    val protocolSelection: ProtocolSelection
        get() = values.protocolSelection ?: ProtocolSelection.defaultSelection()
}
