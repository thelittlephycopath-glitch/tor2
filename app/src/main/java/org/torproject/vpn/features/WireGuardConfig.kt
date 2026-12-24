package org.torproject.vpn.features

/**
 * A parsed WireGuard configuration (minimal subset).
 *
 * The parser accepts an `[Interface]` section with a `PrivateKey`, an optional `ListenPort`,
 * and zero or more `[Peer]` sections each with at least a `PublicKey`.
 */
data class WireGuardConfig(
    val privateKey: String,
    val listenPort: Int,
    val address: String?,
    val peers: List<WireGuardPeer>
)

data class WireGuardPeer(
    val publicKey: String,
    val allowedIps: String?,
    val endpoint: String?
)

fun parseWireGuardConfig(text: String): WireGuardConfig? {
    var privateKey: String? = null
    var listenPort: Int = 0
    var address: String? = null
    val peers = mutableListOf<WireGuardPeer>()
    var section: String? = null
    var currentPeer: WireGuardPeer? = null

    for (raw in text.lineSequence()) {
        val line = raw.trim()
        if (line.isEmpty() || line.startsWith("#")) continue
        if (line.startsWith("[") && line.endsWith("]")) {
            if (currentPeer != null && currentPeer.publicKey.isNotEmpty()) {
                peers.add(currentPeer)
            }
            section = line.substring(1, line.length - 1)
            if (section == "Peer") {
                currentPeer = WireGuardPeer("", null, null)
            } else {
                currentPeer = null
            }
            continue
        }
        val eq = line.indexOf('=')
        if (eq > 0) {
            val key = line.substring(0, eq).trim()
            val value = line.substring(eq + 1).trim()
            when (section) {
                "Interface" -> when (key) {
                    "PrivateKey" -> privateKey = value
                    "ListenPort" -> listenPort = value.toIntOrNull() ?: 0
                    "Address" -> address = value
                }
                "Peer" -> when (key) {
                    "PublicKey" -> if (currentPeer !=
                        null
                    ) {
                        currentPeer = currentPeer.copy(publicKey = value)
                    }
                    "AllowedIPs" -> if (currentPeer !=
                        null
                    ) {
                        currentPeer = currentPeer.copy(allowedIps = value)
                    }
                    "Endpoint" -> if (currentPeer !=
                        null
                    ) {
                        currentPeer = currentPeer.copy(endpoint = value)
                    }
                }
            }
        }
    }
    if (currentPeer != null && currentPeer.publicKey.isNotEmpty()) {
        peers.add(currentPeer)
    }
    val pk = privateKey ?: return null
    if (peers.none { it.publicKey.isNotEmpty() }) return null
    return WireGuardConfig(
        privateKey = pk,
        listenPort = listenPort,
        address = address,
        peers = peers.filter { it.publicKey.isNotEmpty() }
    )
}
