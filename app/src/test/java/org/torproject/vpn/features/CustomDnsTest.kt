package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class CustomDnsTest {
    @Test
    fun parseReadsADnsLine() {
        val dns = CustomDnsSelection.parse("dns = 1.2.3.4")
        assertEquals("1.2.3.4", dns?.server)
    }

    @Test
    fun parseReturnsNullForOtherLines() {
        assertNull(CustomDnsSelection.parse("protocol = wireguard"))
    }

    @Test
    fun defaultHasNoServer() {
        assertNull(CustomDnsSelection.new().server)
    }
}
