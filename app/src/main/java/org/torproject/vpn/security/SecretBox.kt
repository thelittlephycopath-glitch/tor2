package org.torproject.vpn.security

import java.security.GeneralSecurityException
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Versioned AES-GCM envelope for local secrets.
 *
 * Format: `sealed:v1:<hex iv>:<hex ciphertext+tag>`. Sealing is authenticated: any tampering, a
 * truncated value, or a wrong key makes [open] return null instead of partial plaintext. The
 * envelope is pure JVM code so it can be tested without Android; the key itself belongs in the
 * Android Keystore (see [AndroidSecretKeyStore]).
 */
object SecretBox {
    private const val PREFIX = "sealed:v1:"
    private const val IV_BYTES = 12
    private const val TAG_BITS = 128
    private const val TAG_BYTES = TAG_BITS / 8
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private val random = SecureRandom()

    fun isSealed(stored: String?): Boolean = stored?.startsWith(PREFIX) == true

    /** Encrypts [plaintext] with a fresh random IV. */
    fun seal(plaintext: String, key: SecretKey): String {
        val iv = ByteArray(IV_BYTES).also(random::nextBytes)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
        val sealed = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        return PREFIX + iv.toHex() + ":" + sealed.toHex()
    }

    /** Decrypts a sealed value, or returns null for legacy, malformed, tampered, or foreign data. */
    fun open(stored: String, key: SecretKey): String? {
        if (!isSealed(stored)) return null
        val parts = stored.removePrefix(PREFIX).split(":")
        if (parts.size != 2) return null
        val iv = parts[0].hexToBytesOrNull() ?: return null
        val sealed = parts[1].hexToBytesOrNull() ?: return null
        // A sealed empty string is exactly the authentication tag, so reject only shorter data.
        if (iv.size != IV_BYTES || sealed.size < TAG_BYTES) return null
        return try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
            String(cipher.doFinal(sealed), Charsets.UTF_8)
        } catch (_: GeneralSecurityException) {
            // AEADBadTagException and friends: authenticated decryption failed, expose nothing.
            null
        }
    }

    private fun ByteArray.toHex(): String =
        joinToString(separator = "") { byte -> "%02x".format(byte.toInt() and 0xFF) }

    private fun String.hexToBytesOrNull(): ByteArray? {
        if (length % 2 != 0) return null
        val bytes = ByteArray(length / 2)
        for (index in bytes.indices) {
            val high = this[index * 2].digitToIntOrNull(16) ?: return null
            val low = this[index * 2 + 1].digitToIntOrNull(16) ?: return null
            bytes[index] = ((high shl 4) or low).toByte()
        }
        return bytes
    }
}
