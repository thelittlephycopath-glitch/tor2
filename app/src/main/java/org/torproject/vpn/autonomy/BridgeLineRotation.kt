package org.torproject.vpn.autonomy

/**
 * Deterministic rotation for user-supplied bridge lines after a failed tunnel attempt.
 *
 * A rotation is a permutation: it never drops, truncates, rewrites, or logs a line. It only moves
 * the first entry to the end so the next attempt starts with a different line. Callers own the
 * persistence and must not rotate when the user has not opted into automatic recovery.
 */
object BridgeLineRotation {
    fun rotate(lines: List<String>): List<String> {
        if (lines.size < 2) return lines
        return lines.drop(1) + lines.first()
    }
}
