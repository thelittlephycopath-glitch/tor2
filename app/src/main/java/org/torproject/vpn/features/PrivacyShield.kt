package org.torproject.vpn.features

import android.content.Context
import org.torproject.onionmasq.logging.LogObservable
import org.torproject.vpn.utils.SensitiveClipboard
import org.torproject.vpn.vpn.VpnStatusObservable

/**
 * Background privacy hygiene run when the VPN stops.
 *
 * This cannot make the user more anonymous than Tor already does. It only removes app-side
 * residue that would otherwise outlive a session: the redacted health state, a copied
 * diagnostic still sitting on the clipboard, and (only when the user opts in) the session log.
 *
 * Every action is local, best effort, and never touches network state.
 */
object PrivacyShield {
    /**
     * @param clearSessionLog opt-in; the log is kept by default so a failed session stays
     *   diagnosable.
     */
    fun onVpnStopped(context: Context, clearSessionLog: Boolean) {
        VpnStatusObservable.updateHealth(HealthState.IDLE, attempt = 0, lastErrorClass = null)
        SensitiveClipboard.clearNowIfOwned(context)
        if (clearSessionLog) {
            LogObservable.getInstance().clearLogs()
        }
    }
}
