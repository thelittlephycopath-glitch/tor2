package org.torproject.vpn.features

import android.content.Context
import org.torproject.onionmasq.logging.LogObservable
import org.torproject.vpn.utils.PreferenceHelper
import org.torproject.vpn.utils.SensitiveClipboard
import org.torproject.vpn.vpn.VpnServiceCommand

/**
 * Executes a user-confirmed [PanicPlan].
 *
 * The default plan is non-destructive: stop the VPN and clear the session log. Deleting sealed
 * bridge lines or disabling automatic recovery must be explicitly chosen by the user, because
 * losing bridges can make reconnecting in a censored network impossible.
 */
object PanicAction {
    fun execute(context: Context, plan: PanicPlan) {
        VpnServiceCommand.cancelPendingRecovery(context)
        // Panic always clears any app-copied clipboard residue, even when no VPN session is
        // running (so the stop-time PrivacyShield hook would not fire).
        SensitiveClipboard.clearNowIfOwned(context)
        if (plan.stopVpn) {
            VpnServiceCommand.stopVpn(context)
        }
        if (plan.clearLogs) {
            LogObservable.getInstance().clearLogs()
        }
        val preferenceHelper = PreferenceHelper(context)
        if (plan.clearSealedBridgeLines) {
            preferenceHelper.bridgeLines = emptyList()
        }
        if (plan.disableAutoReconnect) {
            preferenceHelper.automaticRecovery = false
        }
    }
}
