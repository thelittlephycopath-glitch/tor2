package org.torproject.vpn.features

/**
 * Redacted diagnostics summary, safe to export or copy.
 *
 * Deliberately excludes bridge lines, endpoints, relay identities, addresses, log text, and
 * anything that could identify the user. Only a coarse error class is included.
 */
data class DiagnosticsSummary(
    val appVersion: String,
    val state: HealthState,
    val isolation: IsolationScope,
    val profile: StealthProfile,
    val lastErrorClass: String? = null
) {
    fun toRedactedJson(): String {
        val error = lastErrorClass?.let { "\"${escapeJson(it)}\"" } ?: "null"
        return buildString {
            append("{\"app_version\":\"").append(escapeJson(appVersion)).append("\",")
            append("\"state\":\"").append(state.name.lowercase()).append("\",")
            append("\"isolation\":\"").append(isolation.name.lowercase()).append("\",")
            append("\"profile\":\"").append(profile.name.lowercase()).append("\",")
            append("\"last_error_class\":").append(error).append('}')
        }
    }

    private fun escapeJson(s: String): String = buildString {
        for (c in s) {
            when {
                c == '"' -> append("\\\"")
                c == '\\' -> append("\\\\")
                c == '\n' -> append("\\n")
                c == '\r' -> append("\\r")
                c == '\t' -> append("\\t")
                c.isISOControl() -> append(' ')
                else -> append(c)
            }
        }
    }
}
