package org.torproject.vpn.features

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MeshConfigTest {
    @Test
    fun parsesASampleConfig() {
        val text = "NodeID = node1\nSubnet = 10.0.0.0/24\nRelay = relay1\n"
        val config = parseMeshConfig(text)
        assertEquals("node1", config?.nodeId)
        assertEquals("10.0.0.0/24", config?.subnet)
        assertEquals("relay1", config?.relay)
    }

    @Test
    fun rejectsMissingNodeId() {
        assertNull(parseMeshConfig("Subnet = 10.0.0.0/24\n"))
    }
}
