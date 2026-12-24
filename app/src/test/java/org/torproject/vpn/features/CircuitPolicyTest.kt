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
}
