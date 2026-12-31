package org.torproject.vpn.features

/**
 * Kotlin mirror of the Rust `request_route` model: a per-request routing
 * decision composed from the blocklist and the split tunnel selection.
 */
data class Request(val app: String, val host: String)

enum class RequestRoute {
    BLOCKED,
    DIRECT,
    THROUGH_VPN
}

data class FilteredHost(
    val host: String,
    val route: RequestRoute
)

class RequestRoutePolicy private constructor(
    private val blocklist: Blocklist,
    private val splitTunnel: SplitTunnelSelection
) {
    companion object {
        fun new(): RequestRoutePolicy = RequestRoutePolicy(Blocklist(), SplitTunnelSelection.new())
    }

    fun withBlocklist(blocklist: Blocklist): RequestRoutePolicy {
        return RequestRoutePolicy(blocklist, splitTunnel)
    }

    fun withSplitTunnel(splitTunnel: SplitTunnelSelection): RequestRoutePolicy {
        return RequestRoutePolicy(blocklist, splitTunnel)
    }

    fun decide(request: Request): RequestRoute {
        if (blocklist.decide(request.host) == Blocklist.Decision.BLOCKED) {
            return RequestRoute.BLOCKED
        }
        return when (splitTunnel.decide(request.host)) {
            SplitTarget.Vpn -> RequestRoute.THROUGH_VPN
            SplitTarget.Direct -> RequestRoute.DIRECT
        }
    }

    fun filterDnsHosts(hosts: List<String>): List<FilteredHost> {
        val kept = mutableListOf<FilteredHost>()
        for (host in hosts) {
            val route = decide(Request("org.example.app", host))
            if (route != RequestRoute.BLOCKED) {
                kept.add(FilteredHost(host, route))
            }
        }
        return kept
    }
}
