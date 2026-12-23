package org.torproject.vpn.features

/**
 * Circuit isolation *intent* model.
 *
 * This app can only request isolation. Whether a separate Tor circuit is actually created is
 * decided by the Tor/Onionmasq backend. Never claim per-app or per-request circuits unless the
 * backend confirms them; the UI must say "requested".
 */
enum class IsolationScope {
    /** Backend default (usually a shared circuit). */
    SHARED,

    /** Prefer one circuit per app package. */
    PER_APP,

    /** Prefer one circuit per app package per request class (strongest). */
    PER_APP_REQUEST_CLASS
}

/** Coarse request class. Never keyed on destinations or content. */
enum class RequestClass {
    GENERAL,
    DNS,
    INTERACTIVE;

    val tag: String
        get() = name.lowercase()
}

private const val FNV_OFFSET_BASIS = -3750763034362895579L // 0xcbf29ce484222325 as signed
private const val FNV_PRIME = 0x100000001b3L

/**
 * Stable, non-reversible 64-bit FNV-1a tag of an app identifier, as 16 hex digits.
 *
 * Must match `gtor_core::isolation::app_tag` exactly. Bucket labels use this tag instead of the
 * raw package name, so the app identity never appears in a log, notification, or exported
 * diagnostic.
 */
fun appTag(appId: String): String {
    var hash = FNV_OFFSET_BASIS
    for (b in appId.toByteArray(Charsets.UTF_8)) {
        hash = hash xor (b.toLong() and 0xFF)
        hash *= FNV_PRIME
    }
    return java.lang.Long.toHexString(hash).padStart(16, '0')
}

/**
 * A stable, non-identifying isolation bucket.
 *
 * [appId] must be a non-sensitive identifier (package name or UID), never user data, a
 * destination host, or content. It is hashed before it is ever displayed.
 */
data class IsolationKey(
    val scope: IsolationScope,
    val appId: String,
    val requestClass: RequestClass
) {
    /** Label safe to display or log: no destination, no content, and no raw app id. */
    val bucketLabel: String
        get() = when (scope) {
            IsolationScope.SHARED -> "shared"
            IsolationScope.PER_APP -> "app:${appTag(appId)}"
            IsolationScope.PER_APP_REQUEST_CLASS -> "app:${appTag(appId)}:${requestClass.tag}"
        }

    companion object {
        fun forRequest(scope: IsolationScope, appId: String, requestClass: RequestClass) =
            when (scope) {
                IsolationScope.SHARED -> IsolationKey(scope, "", RequestClass.GENERAL)
                IsolationScope.PER_APP -> IsolationKey(scope, appId, RequestClass.GENERAL)
                IsolationScope.PER_APP_REQUEST_CLASS -> IsolationKey(scope, appId, requestClass)
            }
    }
}
