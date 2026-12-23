package org.torproject.vpn.utils

import android.content.Context
import android.content.SharedPreferences
import android.util.Log
import androidx.annotation.VisibleForTesting
import androidx.core.content.edit
import org.torproject.vpn.security.AndroidSecretKeyStore
import org.torproject.vpn.security.SecretBox
import org.torproject.vpn.ui.iconsetting.model.LauncherDefault

private const val TOR_VPN_SP: String = "tor-vpn"

class PreferenceHelper(context: Context) {

    companion object {
        const val PROTECTED_APPS: String = "protected_apps"
        const val PROTECT_ALL_APPS: String = "protect_all_apps"
        const val SHOULD_SHOW_GUIDE: String = "should_show_guide"
        const val START_ON_BOOT: String = "start_on_boot"
        const val EXIT_NODE_COUNTRY: String = "exit_node_country"
        const val BRIDGE_TYPE = "bridge_type"
        const val BRIDGE_LINES = "bridge_lines"
        const val LAUNCHER_CLASS = "launcher_class"
        const val EXIT_NODE_COUNTRIES = "exit_node_countries"
        const val VERBOSE_LOGGING = "verbose_logging"
        const val RECENT_SEARCHES = "recent_searches"
        const val AUTOMATIC_RECOVERY = "automatic_recovery"
        const val AUTOMATIC_BRIDGE_FAILOVER = "automatic_bridge_failover"
        const val RECOVERY_ATTEMPTS = "recovery_attempts"
        const val ISOLATE_PER_APP = "isolate_per_app"
        const val ISOLATE_PER_REQUEST = "isolate_per_request"
        const val PREFER_STEALTH_TRANSPORTS = "prefer_stealth_transports"
        const val PAUSE_RECOVERY_ON_BATTERY_SAVER = "pause_recovery_on_battery_saver"
        const val CLEAR_LOG_ON_VPN_STOP = "clear_log_on_vpn_stop"

        private const val PREF_VERSION = 1 // BUMP THIS MANUALLY ON ADDING NEW MIGRATION STEP
        private const val MIGRATION_VERSION = "migration_version"
        private const val USE_BRIDGE = "use_bridge"
        private const val SHOULD_MIGRATE_PROTECTED_APPS = "migrate_protected_apps"

        enum class BridgeType {
            Obfs4,
            Snowflake,
            Manual,
            None
        }
    }

    private val TAG = PreferenceHelper::class.java.simpleName

    private val sharedPreference =
        context.applicationContext.getSharedPreferences(TOR_VPN_SP, Context.MODE_PRIVATE)

    /**
     * Whether guide in the connect screen need to be shown.
     *
     * */
    var shouldShowGuide
        get() = sharedPreference.getBoolean(SHOULD_SHOW_GUIDE, true)
        set(value) = sharedPreference.edit { putBoolean(SHOULD_SHOW_GUIDE, value) }

    var launcherClass: String
        get() = sharedPreference.getString(LAUNCHER_CLASS, LauncherDefault.id)!!
        set(value) = sharedPreference.edit { putString(LAUNCHER_CLASS, value) }

    var protectAllApps
        get() = sharedPreference.getBoolean(PROTECT_ALL_APPS, true)
        set(value) = sharedPreference.edit { putBoolean(PROTECT_ALL_APPS, value) }

    var protectedApps: MutableSet<String>
        get() = sharedPreference.getStringSet(PROTECTED_APPS, mutableSetOf<String>())
            .orEmpty()
            .toMutableSet()

        // setter used in tests
        set(value) = sharedPreference.edit(commit = !isRunningOnMainThread()) {
            putStringSet(PROTECTED_APPS, value)
        }

    var startOnBoot
        get() = sharedPreference.getBoolean(START_ON_BOOT, false)
        set(value) = sharedPreference.edit { putBoolean(START_ON_BOOT, value) }

    var exitNodeCountry
        get() = Country.fromCode(
            sharedPreference.getString(EXIT_NODE_COUNTRY, Country.RANDOM.code)
        ) ?: Country.RANDOM
        set(value) = sharedPreference.edit { putString(EXIT_NODE_COUNTRY, value.code) }

    var bridgeType: BridgeType
        get() = try {
            BridgeType.valueOf(
                sharedPreference.getString(BRIDGE_TYPE, BridgeType.None.name)
                    ?: BridgeType.None.name
            )
        } catch (_: IllegalArgumentException) {
            BridgeType.None
        }
        set(bridgeType) = sharedPreference.edit { putString(BRIDGE_TYPE, bridgeType.name) }

    /**
     * Bridge lines are sealed with a Keystore key before they are written, because they are the
     * most sensitive persisted configuration. Legacy plaintext and StringSet values are migrated
     * on first read. A missing key yields an empty list: sealed data is never guessed.
     */
    var bridgeLines: List<String>
        get() {
            val stored = try {
                sharedPreference.getString(BRIDGE_LINES, null)
            } catch (_: ClassCastException) {
                null
            }
            if (stored == null) {
                // Legacy StringSet stored under this key.
                val legacySet = try {
                    sharedPreference.getStringSet(BRIDGE_LINES, null)
                } catch (_: ClassCastException) {
                    null
                } ?: return emptyList()
                val legacyList = legacySet.toList()
                writeBridgeLines(legacyList)
                return legacyList
            }
            if (!SecretBox.isSealed(stored)) {
                // Legacy plaintext JSON: re-seal in place and keep the value usable.
                val legacyList = runCatching {
                    Json.decodeFromString<List<String>>(stored)
                }.getOrDefault(emptyList())
                writeBridgeLines(legacyList)
                return legacyList
            }
            val key = AndroidSecretKeyStore.sharedKey() ?: return emptyList()
            val json = SecretBox.open(stored, key) ?: return emptyList()
            return runCatching { Json.decodeFromString<List<String>>(json) }
                .getOrDefault(emptyList())
        }
        set(value) = writeBridgeLines(value)

    private fun writeBridgeLines(lines: List<String>) {
        val key = AndroidSecretKeyStore.sharedKey()
        if (key == null) {
            // Never downgrade to plaintext storage when the keystore is unavailable.
            Log.w(TAG, "Bridge line storage unavailable (keystore)")
            return
        }
        sharedPreference.edit {
            putString(BRIDGE_LINES, SecretBox.seal(Json.encodeToString(lines), key))
        }
    }

    var relayCountries
        get() = sharedPreference.getStringSet(EXIT_NODE_COUNTRIES, emptySet()) as Set<String>
        set(value) = sharedPreference.edit { putStringSet(EXIT_NODE_COUNTRIES, value) }

    var verboseLogging
        get() = sharedPreference.getBoolean(VERBOSE_LOGGING, false)
        set(value) = sharedPreference.edit { putBoolean(VERBOSE_LOGGING, value) }

    var automaticRecovery
        get() = sharedPreference.getBoolean(AUTOMATIC_RECOVERY, false)
        set(value) = sharedPreference.edit { putBoolean(AUTOMATIC_RECOVERY, value) }

    var automaticBridgeFailover
        get() = sharedPreference.getBoolean(AUTOMATIC_BRIDGE_FAILOVER, false)
        set(value) = sharedPreference.edit { putBoolean(AUTOMATIC_BRIDGE_FAILOVER, value) }

    var recoveryAttempts: Int
        get() = sharedPreference.getInt(RECOVERY_ATTEMPTS, 0)
        set(value) = sharedPreference.edit { putInt(RECOVERY_ATTEMPTS, value) }

    /**
     * Requests one Tor circuit per app. This is an isolation *request*: the Tor backend decides
     * whether it can honor it.
     */
    var isolatePerApp
        get() = sharedPreference.getBoolean(ISOLATE_PER_APP, false)
        set(value) = sharedPreference.edit { putBoolean(ISOLATE_PER_APP, value) }

    /** Requests one circuit per app and request class (strongest). Implies [isolatePerApp]. */
    var isolatePerRequest
        get() = sharedPreference.getBoolean(ISOLATE_PER_REQUEST, false)
        set(value) = sharedPreference.edit { putBoolean(ISOLATE_PER_REQUEST, value) }

    /** Prefers censorship-resistant transports when choosing between available ones. */
    var preferStealthTransports
        get() = sharedPreference.getBoolean(PREFER_STEALTH_TRANSPORTS, false)
        set(value) = sharedPreference.edit { putBoolean(PREFER_STEALTH_TRANSPORTS, value) }

    /** Skips automatic recovery retries while Android battery saver is active. */
    var pauseRecoveryOnBatterySaver
        get() = sharedPreference.getBoolean(PAUSE_RECOVERY_ON_BATTERY_SAVER, false)
        set(value) =
            sharedPreference.edit { putBoolean(PAUSE_RECOVERY_ON_BATTERY_SAVER, value) }

    /** Clears the session log when the VPN stops. Off by default so failures stay diagnosable. */
    var clearLogOnVpnStop
        get() = sharedPreference.getBoolean(CLEAR_LOG_ON_VPN_STOP, false)
        set(value) = sharedPreference.edit { putBoolean(CLEAR_LOG_ON_VPN_STOP, value) }

    var shouldMigrateProtectedApps
        get() = sharedPreference.getBoolean(SHOULD_MIGRATE_PROTECTED_APPS, true)
        set(value) = sharedPreference.edit { putBoolean(SHOULD_MIGRATE_PROTECTED_APPS, value) }

    var recentSearches: List<String>
        get() {
            val jsonString = sharedPreference.getString(RECENT_SEARCHES, null) ?: return emptyList()
            return Json.decodeFromString(jsonString)
        }
        set(value) = sharedPreference.edit {
            putString(RECENT_SEARCHES, Json.encodeToString(value))
        }

    fun registerListener(listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        sharedPreference.registerOnSharedPreferenceChangeListener(listener)
    }

    fun unregisterListener(listener: SharedPreferences.OnSharedPreferenceChangeListener) {
        sharedPreference.unregisterOnSharedPreferenceChangeListener(listener)
    }

    @VisibleForTesting
    fun clear() {
        sharedPreference.edit(commit = true) { clear() }
    }

    fun runMigrationsIfRequired() {
        val oldVersion = sharedPreference.getInt(MIGRATION_VERSION, 0)

        // Run required migrations on version upgrade for existing installs
        if (oldVersion != PREF_VERSION) {
            val newVersion = upgradeIfNeeded(oldVersion)
            sharedPreference.edit { putInt(MIGRATION_VERSION, newVersion) }
        } else {
            Log.i(TAG, "No need to run migrations")
        }
    }

    private fun upgradeIfNeeded(oldVersion: Int): Int {
        Log.i(TAG, "Upgrading from version $oldVersion to version $PREF_VERSION")
        var currentVersion = oldVersion

        // Add new migrations / defaults below this point
        // Always bump currentVersion at the end of migration for next release

        // 21 (1.7.0Beta) -> 22 (1.8.0Beta)
        if (currentVersion == 0) {
            // If user selected a bridge but turned off global switch, migrate it to none
            if (!sharedPreference.getBoolean(USE_BRIDGE, false) && bridgeType != BridgeType.None) {
                bridgeType = BridgeType.None
            }
            currentVersion++
        }

        // Add new migrations / defaults above this point.
        if (currentVersion != PREF_VERSION) {
            Log.e(TAG, "Upgrading to version $PREF_VERSION left it at $currentVersion instead")
        } else {
            Log.i(TAG, "Finished running required migrations!")
        }

        return currentVersion
    }
}
