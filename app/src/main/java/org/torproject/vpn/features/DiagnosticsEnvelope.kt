package org.torproject.vpn.features

import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

/**
 * Passphrase-encrypted envelope for a redacted diagnostics summary.
 *
 * The payload is AES-256-GCM encrypted with a PBKDF2-HMAC-SHA256-derived key, so the bundle can
 * be shared off-device without the device Keystore and cannot be read without the passphrase.
 * Only a short, redacted summary should ever be sealed with this helper.
 */
object DiagnosticsEnvelope {
    const val PREFIX = "GTORDX1"
    private const val ITERATIONS = 210_000
    private const val KEY_BITS = 256
    private const val SALT_BYTES = 16
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128
    private const val SCHEME = "PBKDF2WithHmacSHA256"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"

    /** Seals [plaintext] into `GTORDX1:salt:iv:ciphertext` (all Base64, no padding variants). */
    fun seal(plaintext: String, passphrase: CharArray): String {
        require(passphrase.isNotEmpty()) { "Passphrase cannot be empty" }
        val random = SecureRandom()
        val salt = ByteArray(SALT_BYTES).also(random::nextBytes)
        val iv = ByteArray(IV_BYTES).also(random::nextBytes)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(
            Cipher.ENCRYPT_MODE,
            deriveKey(passphrase, salt),
            GCMParameterSpec(TAG_BITS, iv)
        )
        val sealed = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val encoder = Base64.getEncoder()
        return listOf(
            PREFIX,
            encoder.encodeToString(salt),
            encoder.encodeToString(iv),
            encoder.encodeToString(sealed)
        ).joinToString(":")
    }

    /** Opens an envelope, or returns null for a malformed, tampered, or wrong-passphrase input. */
    fun open(envelope: String, passphrase: CharArray): String? {
        if (passphrase.isEmpty()) return null
        val parts = envelope.trim().split(':')
        if (parts.size != 4 || parts[0] != PREFIX) return null
        return try {
            val decoder = Base64.getDecoder()
            val salt = decoder.decode(parts[1])
            val iv = decoder.decode(parts[2])
            val sealed = decoder.decode(parts[3])
            if (salt.size != SALT_BYTES || iv.size != IV_BYTES) return null
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(
                Cipher.DECRYPT_MODE,
                deriveKey(passphrase, salt),
                GCMParameterSpec(TAG_BITS, iv)
            )
            String(cipher.doFinal(sealed), Charsets.UTF_8)
        } catch (_: IllegalArgumentException) {
            null
        } catch (_: java.security.GeneralSecurityException) {
            null
        }
    }

    private fun deriveKey(passphrase: CharArray, salt: ByteArray): SecretKeySpec {
        val spec = PBEKeySpec(passphrase, salt, ITERATIONS, KEY_BITS)
        try {
            val factory = SecretKeyFactory.getInstance(SCHEME)
            return SecretKeySpec(factory.generateSecret(spec).encoded, "AES")
        } finally {
            spec.clearPassword()
        }
    }
}
