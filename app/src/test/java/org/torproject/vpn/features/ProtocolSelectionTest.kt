package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ProtocolSelectionTest {
    @Test
    fun defaultSelectionIsTorAndNotEnabled() {
        val selection = ProtocolSelection.defaultSelection()
        assertEquals(VpnProtocol.Tor, selection.selected)
        assertFalse(selection.enabled)
    }

    @Test
    fun explicitSelectionCanEnableANonDefaultProtocol() {
        val selection = ProtocolSelection(VpnProtocol.WireGuard, true)
        assertEquals(VpnProtocol.WireGuard, selection.selected)
        assertTrue(selection.enabled)
    }
}
