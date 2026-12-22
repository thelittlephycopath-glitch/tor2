package org.torproject.vpn.security

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * App-scoped AES-256-GCM key stored in the Android Keystore (hardware-backed when available).
 *
 * Key material never leaves the keystore. A missing or invalidated key means sealed values
 * cannot be recovered: callers must fail closed (refuse to store new plaintext) rather than
 * silently downgrade.
 */
class AndroidSecretKeyStore(private val alias: String = BRIDGE_LINES_ALIAS) {
    companion object {
        private const val PROVIDER = "AndroidKeyStore"
        const val BRIDGE_LINES_ALIAS = "gtor-bridge-lines-v1"

        @Volatile
        private var cachedKey: SecretKey? = null

        /**
         * Returns the shared key, creating it on first use. Null means the keystore is
         * unavailable and callers must not read or write sealed values.
         */
        fun sharedKey(alias: String = BRIDGE_LINES_ALIAS): SecretKey? {
            cachedKey?.let { return it }
            return synchronized(this) {
                cachedKey ?: AndroidSecretKeyStore(alias).getOrCreateKey()?.also {
                    cachedKey = it
                }
            }
        }
    }

    fun getOrCreateKey(): SecretKey? = try {
        val keyStore = KeyStore.getInstance(PROVIDER).apply { load(null) }
        (keyStore.getKey(alias, null) as? SecretKey) ?: createKey()
    } catch (_: Exception) {
        // Keystore failures (provider missing, key invalidated, locked device) are not fatal:
        // the caller treats a null key as "secrets unavailable".
        null
    }

    private fun createKey(): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            alias,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }
}
