package org.torproject.vpn.features

/**
 * A parsed mesh configuration (minimal subset).
 */
data class MeshConfig(
    val nodeId: String,
    val subnet: String?,
    val relay: String?
)

fun parseMeshConfig(text: String): MeshConfig? {
    var nodeId: String? = null
    var subnet: String? = null
    var relay: String? = null
    for (raw in text.lineSequence()) {
        val line = raw.trim()
        if (line.isEmpty() || line.startsWith("#")) continue
        val eq = line.indexOf('=')
        if (eq > 0) {
            val k = line.substring(0, eq).trim()
            val v = line.substring(eq + 1).trim()
            when (k) {
                "NodeID" -> nodeId = v
                "Subnet" -> subnet = v
                "Relay" -> relay = v
            }
        }
    }
    val id = nodeId ?: return null
    return MeshConfig(id, subnet, relay)
}
