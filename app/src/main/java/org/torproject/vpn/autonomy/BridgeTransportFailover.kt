package org.torproject.vpn.autonomy

/**
 * Chooses the next built-in bridge transport after a failed attempt.
 *
 * Only the two transports shipped as app assets can fail over between each other; manual,
 * mixed, unknown, and direct configurations keep their current setting. Callers own the opt-in,
 * persistence, and the retry itself.
 */
object BridgeTransportFailover {
    fun next(current: Transport): Transport? = when (current) {
        Transport.SNOWFLAKE -> Transport.OBFS4
        Transport.OBFS4 -> Transport.SNOWFLAKE
        else -> null
    }
}
