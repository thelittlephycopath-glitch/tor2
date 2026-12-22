package org.torproject.vpn.vpn

import android.content.Context
import android.content.Intent
import android.net.VpnService
import androidx.work.Constraints
import androidx.work.Data
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import java.util.concurrent.TimeUnit
import org.torproject.vpn.vpn.TorVpnService.Companion.ACTION_START_VPN
import org.torproject.vpn.vpn.TorVpnService.Companion.ACTION_STOP_VPN
import org.torproject.vpn.vpn.TorVpnService.Companion.EXTRA_AUTOMATIC_RECOVERY

object VpnServiceCommand {
    private const val RECOVERY_WORK_NAME = "automatic-vpn-recovery"

    fun prepareVpn(context: Context?): Intent? {
        try {
            // stops the VPN connection created by another application.
            return VpnService.prepare(context?.applicationContext)
        } catch (npe: NullPointerException) {
            VpnStatusObservable.update(ConnectionState.CONNECTION_ERROR)
        } catch (ise: IllegalStateException) {
            VpnStatusObservable.update(ConnectionState.CONNECTION_ERROR)
        }
        return null
    }

    /**
     * Starts the Tor VPN service.
     *
     * @param context Android context used to schedule the service work.
     * @param onlyIfActive If `true`, work will only be scheduled if the VPN is currently active.
     */
    fun startVpn(context: Context?, onlyIfActive: Boolean = false) {
        if (onlyIfActive && !VpnStatusObservable.isVPNActive()) {
            return
        }
        launchTorVpnServiceWithAction(context, ACTION_START_VPN)
    }

    fun stopVpn(context: Context?) {
        launchTorVpnServiceWithAction(context, ACTION_STOP_VPN)
    }

    /**
     * Schedules one bounded automatic recovery attempt after [delayMillis]. WorkManager waits for
     * connectivity and replaces any older pending recovery, so retries cannot pile up.
     */
    fun startVpnDelayed(context: Context?, delayMillis: Long, automaticRecovery: Boolean) {
        if (context == null || delayMillis <= 0L) {
            return
        }
        val data = Data.Builder()
            .putString(VpnServiceLauncher.COMMAND, ACTION_START_VPN)
            .putBoolean(EXTRA_AUTOMATIC_RECOVERY, automaticRecovery)
            .build()
        val constraints = Constraints.Builder()
            .setRequiredNetworkType(NetworkType.CONNECTED)
            .build()
        val work = OneTimeWorkRequestBuilder<VpnServiceLauncher>()
            .setInputData(data)
            .setInitialDelay(delayMillis, TimeUnit.MILLISECONDS)
            .setConstraints(constraints)
            .build()
        WorkManager.getInstance(context.applicationContext).enqueueUniqueWork(
            RECOVERY_WORK_NAME,
            ExistingWorkPolicy.REPLACE,
            work
        )
    }

    fun cancelPendingRecovery(context: Context?) {
        if (context == null) {
            return
        }
        WorkManager.getInstance(context.applicationContext)
            .cancelUniqueWork(RECOVERY_WORK_NAME)
    }

    private fun launchTorVpnServiceWithAction(context: Context?, action: String) {
        if (context == null) {
            return
        }

        val data = Data.Builder()
            .putString(VpnServiceLauncher.COMMAND, action)
            .build()

        val work = OneTimeWorkRequestBuilder<VpnServiceLauncher>()
            .setInputData(data)
            .build()

        WorkManager.getInstance(context.applicationContext).enqueue(work)
    }
}
