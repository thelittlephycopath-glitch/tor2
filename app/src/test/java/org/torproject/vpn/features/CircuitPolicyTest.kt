package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CircuitPolicyTest {
    @Test
    fun defaultSelectionIsReuseAndNotForced() {
        val selection = CircuitPolicySelection.defaultSelection()
        assertEquals(CircuitPolicy.Reuse, selection.policy)
        assertFalse(selection.force)
    }

    @Test
    fun newCircuitCanBeExplicitlyForced() {
        val selection = CircuitPolicySelection(CircuitPolicy.NewCircuit, true)
        assertEquals(CircuitPolicy.NewCircuit, selection.policy)
        assertTrue(selection.force)
    }

    @Test
    fun refreshCanBeExplicitlyForced() {
        val selection = CircuitPolicySelection(CircuitPolicy.Refresh, true)
        assertEquals(CircuitPolicy.Refresh, selection.policy)
        assertTrue(selection.force)
    }

    @Test
    fun featurePreferencesDefaultCircuitPolicyIsReuse() {
        val prefs = FeaturePreferences(FeaturePreferenceValues())
        assertEquals(CircuitPolicy.Reuse, prefs.circuitPolicy.policy)
    }

    @Test
    fun featurePreferencesHonorsAnExplicitCircuitPolicy() {
        val selection = CircuitPolicySelection(CircuitPolicy.NewCircuit, true)
        val prefs = FeaturePreferences(FeaturePreferenceValues(circuitPolicy = selection))
        assertEquals(CircuitPolicy.NewCircuit, prefs.circuitPolicy.policy)
        assertTrue(prefs.circuitPolicy.force)
    }

    @Test
    fun featurePreferencesDefaultProtocolSelectionIsTor() {
        val prefs = FeaturePreferences(FeaturePreferenceValues())
        assertEquals(VpnProtocol.Tor, prefs.protocolSelection.selected)
    }
}
