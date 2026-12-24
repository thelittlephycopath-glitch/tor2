package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class OpenVpnConfigTest {
    @Test
    fun parsesASampleConfig() {
        val text = "port = 1194\ndev tun\nca = /path/ca.crt\n"
        val config = parseOpenVpnConfig(text)
        assertEquals("/path/ca.crt", config?.ca)
        assertEquals(1194, config?.port)
        assertTrue(config?.devTun == true)
    }

    @Test
    fun rejectsMissingCredentials() {
        val text = "port = 1194\ndev tun\n"
        assertNull(parseOpenVpnConfig(text))
    }
}
