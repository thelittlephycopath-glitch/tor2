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

/**
 * A stable, non-identifying isolation bucket.
 *
 * [appId] must be a non-sensitive identifier (package name or UID), never user data, a
 * destination host, or content.
 */
data class IsolationKey(
    val scope: IsolationScope,
    val appId: String,
    val requestClass: RequestClass
) {
    /** Label safe to display or log: no destination and no content. */
    val bucketLabel: String
        get() = when (scope) {
            IsolationScope.SHARED -> "shared"
            IsolationScope.PER_APP -> "app:$appId"
            IsolationScope.PER_APP_REQUEST_CLASS -> "app:$appId:${requestClass.tag}"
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
