package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class IsolationPolicyTest {
    @Test
    fun sharedScopeCollapsesToSingleBucket() {
        val a = IsolationKey.forRequest(IsolationScope.SHARED, "com.a", RequestClass.DNS)
        val b = IsolationKey.forRequest(IsolationScope.SHARED, "com.b", RequestClass.INTERACTIVE)
        assertEquals(a.bucketLabel, b.bucketLabel)
        assertEquals("shared", a.bucketLabel)
    }

    @Test
    fun perAppSeparatesAppsButNotRequestClasses() {
        val dns = IsolationKey.forRequest(IsolationScope.PER_APP, "com.a", RequestClass.DNS)
        val general = IsolationKey.forRequest(IsolationScope.PER_APP, "com.a", RequestClass.GENERAL)
        val other = IsolationKey.forRequest(IsolationScope.PER_APP, "com.b", RequestClass.GENERAL)
        assertEquals(dns.bucketLabel, general.bucketLabel)
        assertNotEquals(dns.bucketLabel, other.bucketLabel)
        assertEquals("app:" + appTag("com.a"), dns.bucketLabel)
    }

    @Test
    fun perAppRequestClassSeparatesBoth() {
        val dns = IsolationKey.forRequest(
            IsolationScope.PER_APP_REQUEST_CLASS,
            "com.a",
            RequestClass.DNS
        )
        val general =
            IsolationKey.forRequest(
                IsolationScope.PER_APP_REQUEST_CLASS,
                "com.a",
                RequestClass.GENERAL
            )
        val dnsOther =
            IsolationKey.forRequest(IsolationScope.PER_APP_REQUEST_CLASS, "com.b", RequestClass.DNS)
        assertNotEquals(dns.bucketLabel, general.bucketLabel)
        assertNotEquals(dns.bucketLabel, dnsOther.bucketLabel)
        assertEquals("app:" + appTag("com.a") + ":dns", dns.bucketLabel)
    }

    @Test
    fun appTagMatchesTheRustCore() {
        // Pinned cross-language vectors: gtor_core::isolation::app_tag asserts the same values.
        assertEquals("6e16978e1e7ceec3", appTag("com.a"))
        assertEquals("6e16988e1e7cf076", appTag("com.b"))
        assertEquals("cbf29ce484222325", appTag(""))
    }

    @Test
    fun bucketLabelsNeverIncludeDestinationsOrContent() {
        val key =
            IsolationKey.forRequest(
                IsolationScope.PER_APP_REQUEST_CLASS,
                "com.a",
                RequestClass.INTERACTIVE
            )
        assertFalse(key.bucketLabel.contains("://"))
        assertFalse(key.bucketLabel.contains("com."))
        assertTrue(key.bucketLabel.startsWith("app:"))
    }
}

class FeaturePreferencesTest {
    @Test
    fun perRequestImpliesPerAppScope() {
        val prefs = FeaturePreferences(
            FeaturePreferenceValues(isolatePerApp = false, isolatePerRequest = true)
        )
        assertEquals(IsolationScope.PER_APP_REQUEST_CLASS, prefs.isolationScope)
    }

    @Test
    fun perAppScopeWhenOnlyPerAppIsSet() {
        val prefs = FeaturePreferences(FeaturePreferenceValues(isolatePerApp = true))
        assertEquals(IsolationScope.PER_APP, prefs.isolationScope)
    }

    @Test
    fun sharedScopeWhenNothingIsSet() {
        val prefs = FeaturePreferences(FeaturePreferenceValues())
        assertEquals(IsolationScope.SHARED, prefs.isolationScope)
        assertEquals(StealthProfile.AUTO, prefs.stealthProfile)
    }

    @Test
    fun stealthPreferenceSelectsMaxStealth() {
        val prefs = FeaturePreferences(FeaturePreferenceValues(preferStealthTransports = true))
        assertEquals(StealthProfile.MAX_STEALTH, prefs.stealthProfile)
    }
}
