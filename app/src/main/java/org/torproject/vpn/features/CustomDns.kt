package org.torproject.vpn.features

/**
 * Kotlin mirror of the custom DNS selection: an optional DNS server.
 * `null` means "no custom DNS" (use the default).
 */
class CustomDnsSelection private constructor(
    val server: String?,
) {
    companion object {
        fun new(): CustomDnsSelection = CustomDnsSelection(null)

        fun parse(text: String): CustomDnsSelection? {
            val line = text.trim()
            if (line.startsWith("dns = ")) {
                return CustomDnsSelection(line.removePrefix("dns = ").trim())
            }
            return null
        }
    }
}
