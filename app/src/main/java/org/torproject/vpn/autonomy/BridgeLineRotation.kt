package org.torproject.vpn.autonomy

import org.torproject.vpn.security.NativeBridge

/**
 * Deterministic rotation for user-supplied bridge lines after a failed tunnel attempt.
 *
 * A rotation is a permutation: it never drops, truncates, rewrites, or logs a line. It only moves
 * the first entry to the end so the next attempt starts with a different line. Callers own the
 * persistence and must not rotate when the user has not opted into automatic recovery.
 *
 * The Rust core performs the rotation when its native library is available; the Kotlin
 * implementation below is the fallback and stays behaviorally identical.
 */
object BridgeLineRotation {
    fun rotate(lines: List<String>): List<String> {
        NativeBridge.rotateBridgeLines(lines)?.let { return it }
        if (lines.size < 2) return lines
        return lines.drop(1) + lines.first()
    }
}
