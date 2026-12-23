package org.torproject.vpn.ui.configure.model

import android.app.Application
import android.content.SharedPreferences
import android.widget.CompoundButton
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.application
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import org.torproject.vpn.R
import org.torproject.vpn.ui.approuting.data.AppManager
import org.torproject.vpn.utils.PreferenceHelper
import org.torproject.vpn.utils.getDisplayLabel
import org.torproject.vpn.vpn.ConnectionState.CONNECTED
import org.torproject.vpn.vpn.VpnServiceCommand
import org.torproject.vpn.vpn.VpnStatusObservable

class ConfigureFragmentViewModel(application: Application) : AndroidViewModel(application) {
    companion object {
        val TAG = ConfigureFragmentViewModel::class.java.simpleName
    }
    private val appManager = AppManager(application)
    private val preferenceHelper = PreferenceHelper(application)

    val startOnBoot: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.START_ON_BOOT == changedKey) {
                trySend(preferenceHelper.startOnBoot)
            }
        }
        trySend(preferenceHelper.startOnBoot)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.startOnBoot
    )

    val automaticRecovery: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.AUTOMATIC_RECOVERY == changedKey) {
                trySend(preferenceHelper.automaticRecovery)
            }
        }
        trySend(preferenceHelper.automaticRecovery)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.automaticRecovery
    )

    val automaticBridgeFailover: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.AUTOMATIC_BRIDGE_FAILOVER == changedKey) {
                trySend(preferenceHelper.automaticBridgeFailover)
            }
        }
        trySend(preferenceHelper.automaticBridgeFailover)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.automaticBridgeFailover
    )

    val isolatePerApp: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.ISOLATE_PER_APP == changedKey) {
                trySend(preferenceHelper.isolatePerApp)
            }
        }
        trySend(preferenceHelper.isolatePerApp)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.isolatePerApp
    )

    val isolatePerRequest: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.ISOLATE_PER_REQUEST == changedKey) {
                trySend(preferenceHelper.isolatePerRequest)
            }
        }
        trySend(preferenceHelper.isolatePerRequest)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.isolatePerRequest
    )

    val preferStealthTransports: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.PREFER_STEALTH_TRANSPORTS == changedKey) {
                trySend(preferenceHelper.preferStealthTransports)
            }
        }
        trySend(preferenceHelper.preferStealthTransports)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.preferStealthTransports
    )

    val pauseRecoveryOnBatterySaver: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.PAUSE_RECOVERY_ON_BATTERY_SAVER == changedKey) {
                trySend(preferenceHelper.pauseRecoveryOnBatterySaver)
            }
        }
        trySend(preferenceHelper.pauseRecoveryOnBatterySaver)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.pauseRecoveryOnBatterySaver
    )

    val clearLogOnVpnStop: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.CLEAR_LOG_ON_VPN_STOP == changedKey) {
                trySend(preferenceHelper.clearLogOnVpnStop)
            }
        }
        trySend(preferenceHelper.clearLogOnVpnStop)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.clearLogOnVpnStop
    )

    val verboseLogs: StateFlow<Boolean> = callbackFlow {
        val listener = SharedPreferences.OnSharedPreferenceChangeListener { _, changedKey ->
            if (PreferenceHelper.VERBOSE_LOGGING == changedKey) {
                trySend(preferenceHelper.verboseLogging)
            }
        }
        trySend(preferenceHelper.verboseLogging)
        preferenceHelper.registerListener(listener)
        awaitClose { preferenceHelper.unregisterListener(listener) }
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        preferenceHelper.verboseLogging
    )

    val exitNodeCountry: String
        get() = preferenceHelper.exitNodeCountry.locale()?.displayCountry
            ?: application.getString(R.string.exit_location_automatic)

    val selectedBridgeType: String
        get() = preferenceHelper.bridgeType.getDisplayLabel(
            application,
            preferenceHelper.bridgeLines
        )

    val connectionState = VpnStatusObservable.statusLiveData
        .stateIn(
            scope = viewModelScope,
            started = SharingStarted.Lazily,
            initialValue = VpnStatusObservable.statusLiveData.value
        )

    val exitNodeSelectionEnabled = connectionState.map { state ->
        return@map state == CONNECTED
    }.stateIn(
        viewModelScope,
        SharingStarted.Lazily,
        false
    )

    fun onStartOnBootChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.startOnBoot = isChecked
        }
    }

    fun onAutomaticRecoveryChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.automaticRecovery = isChecked
            if (!isChecked) {
                VpnServiceCommand.cancelPendingRecovery(application)
            }
        }
    }

    fun onAutomaticBridgeFailoverChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.automaticBridgeFailover = isChecked
        }
    }

    fun onIsolatePerAppChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.isolatePerApp = isChecked
            if (!isChecked) {
                // Per-request isolation is meaningless without per-app isolation.
                preferenceHelper.isolatePerRequest = false
            }
        }
    }

    fun onIsolatePerRequestChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.isolatePerRequest = isChecked
            if (isChecked) {
                preferenceHelper.isolatePerApp = true
            }
        }
    }

    fun onPreferStealthTransportsChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.preferStealthTransports = isChecked
        }
    }

    fun onPauseRecoveryOnBatterySaverChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.pauseRecoveryOnBatterySaver = isChecked
        }
    }

    fun onClearLogOnVpnStopChanged(compoundButton: CompoundButton, isChecked: Boolean) {
        if (compoundButton.isPressed) {
            preferenceHelper.clearLogOnVpnStop = isChecked
        }
    }

    private val allProtectedLabel = application.getString(R.string.apps_description_all_protected)
    val appProtectionLabel = appManager.globalRouting.map { routing ->
        application.getString(routing.localizedTitle)
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(), allProtectedLabel)
}
