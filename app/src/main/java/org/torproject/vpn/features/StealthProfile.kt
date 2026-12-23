package org.torproject.vpn.features

import org.torproject.vpn.autonomy.Transport

/**
 * Connection preset. "Stealth" prefers censorship-resistant transports; it is not invisibility.
 *
 * The ranking is advisory: which transports actually work depends on the bundled Tor stack,
 * bridge availability, and the network.
 */
enum class StealthProfile {
    AUTO,
    MAX_STEALTH,
    STABLE;

    /** Preferred transport order; actual availability is enforced by the caller. */
    val transportOrder: List<Transport>
        get() = when (this) {
            AUTO -> listOf(
                Transport.DIRECT_BRIDGE,
                Transport.SNOWFLAKE,
                Transport.OBFS4,
                Transport.WEBTUNNEL
            )
            MAX_STEALTH -> listOf(
                Transport.WEBTUNNEL,
                Transport.SNOWFLAKE,
                Transport.OBFS4,
                Transport.DIRECT_BRIDGE
            )
            STABLE -> listOf(
                Transport.DIRECT_BRIDGE,
                Transport.OBFS4,
                Transport.SNOWFLAKE,
                Transport.WEBTUNNEL
            )
        }
}
