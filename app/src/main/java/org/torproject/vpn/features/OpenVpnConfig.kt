package org.torproject.vpn.features

/**
 * A parsed OpenVPN configuration (minimal subset).
 *
 * The parser accepts `ca`, `cert`, `key`, `port`, and the `dev tun` line. It fails closed
 * unless at least one of `ca` or (`cert` and `key`) is present.
 */
data class OpenVpnConfig(
    val ca: String?,
    val cert: String?,
    val key: String?,
    val port: Int?,
    val devTun: Boolean
)

fun parseOpenVpnConfig(text: String): OpenVpnConfig? {
    var ca: String? = null
    var cert: String? = null
    var key: String? = null
    var port: Int? = null
    var devTun = false
    for (raw in text.lineSequence()) {
        val line = raw.trim()
        if (line.isEmpty() || line.startsWith("#")) continue
        if (line.startsWith("dev ") && !line.contains("=")) {
            if (line == "dev tun") devTun = true
            continue
        }
        val eq = line.indexOf('=')
        if (eq > 0) {
            val k = line.substring(0, eq).trim()
            val v = line.substring(eq + 1).trim()
            when (k) {
                "ca" -> ca = v
                "cert" -> cert = v
                "key" -> key = v
                "port" -> port = v.toIntOrNull()
            }
        }
    }
    return if (ca != null || (cert != null && key != null)) {
        OpenVpnConfig(ca, cert, key, port, devTun)
    } else {
        null
    }
}
