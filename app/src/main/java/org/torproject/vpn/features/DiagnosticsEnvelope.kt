package org.torproject.vpn.features

import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec

/**
 * Passphrase-encrypted envelope for a redacted diagnostics summary.
 *
 * The payload is AES-256-GCM encrypted with a PBKDF2-HMAC-SHA1-derived key, so the bundle can
 * be shared off-device without the device Keystore and cannot be read without the passphrase.
 * Only a short, redacted summary should ever be sealed with this helper.
 *
 * The envelope uses plain hex encoding (`GTORDX1:salt:iv:ciphertext`) instead of
 * `java.util.Base64`, which is unavailable below Android API 26.
 */
object DiagnosticsEnvelope {
    const val PREFIX = "GTORDX1"
    private const val ITERATIONS = 210_000
    private const val KEY_BITS = 256
    private const val SALT_BYTES = 16
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128

    // PBKDF2WithHmacSHA256 is only available from Android API 26 and minSdk is 24.
    // HMAC-SHA1 is available everywhere, and using exactly one KDF keeps envelopes
    // decryptable across devices.
    private const val SCHEME = "PBKDF2WithHmacSHA1"
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val HEX = "0123456789abcdef"

    /** Seals [plaintext] into `GTORDX1:salt:iv:ciphertext` (hex fields). */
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
        return listOf(PREFIX, toHex(salt), toHex(iv), toHex(sealed)).joinToString(":")
    }

    /** Opens an envelope, or returns null for a malformed, tampered, or wrong-passphrase input. */
    fun open(envelope: String, passphrase: CharArray): String? {
        if (passphrase.isEmpty()) return null
        val parts = envelope.trim().split(':')
        if (parts.size != 4 || parts[0] != PREFIX) return null
        return try {
            val salt = fromHex(parts[1]) ?: return null
            val iv = fromHex(parts[2]) ?: return null
            val sealed = fromHex(parts[3]) ?: return null
            if (salt.size != SALT_BYTES || iv.size != IV_BYTES) return null
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(
                Cipher.DECRYPT_MODE,
                deriveKey(passphrase, salt),
                GCMParameterSpec(TAG_BITS, iv)
            )
            String(cipher.doFinal(sealed), Charsets.UTF_8)
        } catch (_: java.security.GeneralSecurityException) {
            null
        }
    }

    internal fun toHex(bytes: ByteArray): String = buildString(bytes.size * 2) {
        for (b in bytes) {
            val v = b.toInt() and 0xFF
            append(HEX[v ushr 4])
            append(HEX[v and 0x0F])
        }
    }

    internal fun fromHex(text: String): ByteArray? {
        if (text.length % 2 != 0) return null
        val out = ByteArray(text.length / 2)
        for (i in out.indices) {
            val hi = HEX.indexOf(text[i * 2].lowercaseChar())
            val lo = HEX.indexOf(text[i * 2 + 1].lowercaseChar())
            if (hi < 0 || lo < 0) return null
            out[i] = ((hi shl 4) or lo).toByte()
        }
        return out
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
