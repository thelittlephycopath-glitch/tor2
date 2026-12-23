package org.torproject.vpn.features

/** Bootstrap/health timeline states. Redacted and safe to display. */
enum class HealthState {
    IDLE,
    STARTING,
    BOOTSTRAPPING,
    READY,
    DEGRADED,
    RECOVERING,
    BLOCKED
}

/**
 * A redacted health snapshot.
 *
 * [lastErrorClass] is a coarse class (see [redactErrorClass]), never a raw endpoint, path,
 * exception message, or secret.
 */
data class HealthSnapshot(
    val state: HealthState,
    val attempt: Int = 0,
    val lastErrorClass: String? = null
) {
    init {
        require(attempt >= 0) { "Attempt cannot be negative" }
    }

    /** One-line label safe for a notification or the log screen. */
    val label: String
        get() = buildString {
            append(state.name.lowercase())
            if (attempt > 0) append(" (attempt ").append(attempt).append(')')
            lastErrorClass?.let { append(": ").append(it) }
        }
}

/** Coarse error class. No raw text is kept. */
fun redactErrorClass(raw: String): String {
    val lower = raw.lowercase()
    return when {
        lower.contains("timeout") -> "timeout"
        lower.contains("dns") -> "dns"
        lower.contains("bridge") -> "bridge"
        lower.contains("permission") || lower.contains("denied") -> "permission"
        lower.contains("network") || lower.contains("unreachable") -> "network"
        lower.contains("bootstrap") -> "bootstrap"
        lower.isEmpty() -> "unknown"
        else -> "error"
    }
}
