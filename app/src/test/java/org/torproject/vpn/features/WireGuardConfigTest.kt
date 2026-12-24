package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WireGuardConfigTest {
    @Test
    fun parsesASampleConfig() {
        val text = """
            [Interface]
            PrivateKey = abc
            ListenPort = 51820
            Address = 10.0.0.1/24

            [Peer]
            PublicKey = def
            AllowedIPs = 10.0.0.2/32
            Endpoint = 1.2.3.4:1234
        """.trimIndent()
        val config = parseWireGuardConfig(text)
        assertEquals("abc", config?.privateKey)
        assertEquals(51820, config?.listenPort)
        assertEquals("10.0.0.1/24", config?.address)
        assertEquals(1, config?.peers?.size)
        assertEquals("def", config?.peers?.first()?.publicKey)
    }

    @Test
    fun rejectsMissingPrivateKey() {
        val text = "[Interface]\nListenPort = 51820\n"
        assertNull(parseWireGuardConfig(text))
    }

    @Test
    fun rejectsPeerWithoutPublicKey() {
        val text = "[Interface]\nPrivateKey = abc\n\n[Peer]\nAllowedIPs = 10.0.0.2/32\n"
        assertNull(parseWireGuardConfig(text))
    }
}
