package org.torproject.vpn.features

/**
 * A panic/lockdown action plan. Pure description: the caller performs the effects and must be
 * explicit about anything destructive.
 */
data class PanicPlan(
    val stopVpn: Boolean = true,
    val clearLogs: Boolean = true,
    val clearSealedBridgeLines: Boolean = false,
    val disableAutoReconnect: Boolean = false
) {
    companion object {
        /**
         * Safe default: stop the VPN and clear logs. Sealed bridge lines and auto-reconnect are
         * only cleared/disabled when the user explicitly opts in, because losing bridges can
         * make reconnecting in a censored network impossible.
         */
        fun safeDefault() = PanicPlan()
    }
}
