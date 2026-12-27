package org.torproject.vpn.features

/**
 * Kotlin mirror of the Rust `split_tunnel` model: a default target plus
 * domain rules. A rule domain matches the exact host and, by longest
 * label-boundary suffix match, its subdomains.
 */
enum class SplitTarget {
    Vpn,
    Direct
}

class SplitTunnelSelection private constructor(
    val defaultTarget: SplitTarget,
    val rules: List<Pair<String, SplitTarget>>
) {
    companion object {
        fun new(): SplitTunnelSelection = SplitTunnelSelection(SplitTarget.Vpn, emptyList())
    }

    fun rule(domain: String, target: SplitTarget): SplitTunnelSelection {
        return SplitTunnelSelection(defaultTarget, rules + (domain to target))
    }

    fun decide(host: String): SplitTarget {
        val normalized = host.trim().lowercase()
        for ((domain, target) in rules) {
            if (domain.lowercase() == normalized) {
                return target
            }
        }
        var best: Pair<String, SplitTarget>? = null
        for ((domain, target) in rules) {
            val lower = domain.lowercase()
            if (normalized.endsWith(".$lower")) {
                val bestLength = best?.first?.length ?: 0
                if (best == null || lower.length > bestLength) {
                    best = Pair(domain, target)
                }
            }
        }
        return best?.second ?: defaultTarget
    }
}
