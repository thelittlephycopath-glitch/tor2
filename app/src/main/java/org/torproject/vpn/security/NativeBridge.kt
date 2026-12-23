package org.torproject.vpn.security

/**
 * Optional JNI access to the Rust core in `rust/gtor-core`.
 *
 * The native library is loaded once. Any load or call failure returns null so callers keep using
 * the Kotlin implementation: the app must never depend on the native library being present.
 */
object NativeBridge {
    private val loaded: Boolean = try {
        System.loadLibrary("gtor_jni")
        true
    } catch (_: UnsatisfiedLinkError) {
        false
    } catch (_: SecurityException) {
        false
    }

    fun isAvailable(): Boolean = loaded

    /** Rotates the first bridge line to the end, or null when the native core is unavailable. */
    fun rotateBridgeLines(lines: List<String>): List<String>? = if (loaded) {
        nativeRotateBridgeLines(lines.toTypedArray())?.toList()
    } else {
        null
    }

    /** Builds an ICMP echo reply, or null when unavailable or the packet is not an echo request. */
    fun buildEchoReply(packet: ByteArray): ByteArray? = if (loaded) {
        nativeBuildEchoReply(packet)
    } else {
        null
    }

    /** Coarsens a raw error string to a redacted class, or null when the native core is absent. */
    fun redactErrorClass(raw: String): String? = if (loaded) {
        nativeRedactErrorClass(raw)
    } else {
        null
    }
}
