package org.torproject.vpn.security

import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SecretBoxTest {
    private fun key(): SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()

    @Test
    fun roundTripPreservesEmptyUnicodeAndMultilineValues() {
        val key = key()
        for (value in listOf(
            "",
            "obfs4 192.0.2.1:443 AAAA cert=example",
            "snowflake \u2603 line-one\nline-two\tend"
        )) {
            val sealed = SecretBox.seal(value, key)
            assertTrue(SecretBox.isSealed(sealed))
            assertEquals(value, SecretBox.open(sealed, key))
        }
    }

    @Test
    fun freshIvProducesDifferentCiphertexts() {
        val key = key()
        assertNotEquals(SecretBox.seal("same", key), SecretBox.seal("same", key))
    }

    @Test
    fun tamperingIsDetected() {
        val key = key()
        val sealed = SecretBox.seal("bridge line", key)
        val last = sealed.last()
        val flipped = sealed.dropLast(1) + if (last == '0') '1' else '0'
        assertNull(SecretBox.open(flipped, key))
    }

    @Test
    fun wrongKeyCannotOpen() {
        val sealed = SecretBox.seal("bridge line", key())
        assertNull(SecretBox.open(sealed, key()))
    }

    @Test
    fun malformedAndLegacyValuesAreRejected() {
        val key = key()
        assertFalse(SecretBox.isSealed("plain json"))
        assertNull(SecretBox.open("plain json", key))
        assertNull(SecretBox.open("sealed:v1:", key))
        assertNull(SecretBox.open("sealed:v1:zz:00", key))
        // One-byte IV and a too-short tag.
        assertNull(SecretBox.open("sealed:v1:00:00", key))
        // Odd-length hex in either part.
        val sealed = SecretBox.seal("x", key)
        assertNull(SecretBox.open(sealed.dropLast(1), key))
        assertNull(SecretBox.open("$sealed" + "0", key))
        // Valid-IV but truncated ciphertext (no authentication tag).
        assertNull(SecretBox.open("sealed:v1:000000000000000000000000:00", key))
    }
}
