package org.torproject.vpn.features

/**
 * Bounded, pure domain blocklist engine (ad/tracker/malware style lists).
 *
 * This class only decides whether a host name is on a list. It performs no DNS and opens no
 * sockets: the VPN must have a hook in its DNS or routing path to act on [decide].
 *
 * Supported rule syntax (a conservative subset, identical to `gtor_core::blocklist`):
 * - Hosts-file lines: `0.0.0.0 ads.example.com`, `127.0.0.1 tracker.example.net`
 * - Plain domains: `ads.example.com` (exact host)
 * - ABP-style anchors: `||ads.example.com^` (domain and subdomains; also covers the domain)
 * - Exceptions: `@@||good.example.com^` or `@@good.example.com` (always win)
 * - Leading wildcard: `*.ads.example.com` behaves like `||ads.example.com^`
 *
 * Regex, cosmetic, scriptlet, and path rules are rejected rather than half-supported.
 */
class Blocklist {
    private data class Flags(
        var blockExact: Boolean = false,
        var blockSubdomains: Boolean = false,
        var allowExact: Boolean = false,
        var allowSubdomains: Boolean = false
    )

    data class ParseStats(
        val accepted: Int = 0,
        val duplicates: Int = 0,
        val rejected: Int = 0,
        val truncated: Boolean = false
    )

    enum class Decision { NOT_LISTED, BLOCKED, EXCEPTED }

    private val rules = HashMap<String, Flags>()

    val size: Int
        get() = rules.size

    /** Parses a list. Invalid lines are counted and skipped, never stored. */
    fun parse(text: String): ParseStats {
        var accepted = 0
        var duplicates = 0
        var rejected = 0
        var truncated = false
        for (raw in text.lineSequence()) {
            if (rules.size >= MAX_RULES) {
                truncated = true
                break
            }
            val parsed = parseLine(raw) ?: continue
            val pair = parsed.getOrNull()
            if (pair == null) {
                rejected++
                continue
            }
            val (domain, flags) = pair
            val entry = rules.getOrPut(domain) { Flags() }
            if (entry == flags) {
                duplicates++
            } else {
                entry.blockExact = entry.blockExact || flags.blockExact
                entry.blockSubdomains = entry.blockSubdomains || flags.blockSubdomains
                entry.allowExact = entry.allowExact || flags.allowExact
                entry.allowSubdomains = entry.allowSubdomains || flags.allowSubdomains
                accepted++
            }
        }
        return ParseStats(accepted, duplicates, rejected, truncated)
    }

    /**
     * Decides a host. The host is normalized first; invalid hosts are never blocked.
     * Exceptions always win over block rules.
     */
    fun decide(host: String): Decision {
        val normalized = normalizeHost(host) ?: return Decision.NOT_LISTED
        var blocked = false
        var excepted = false
        var candidate: String = normalized
        while (true) {
            val flags = rules[candidate]
            if (flags != null) {
                if (candidate == normalized) {
                    excepted = excepted || flags.allowExact || flags.allowSubdomains
                    blocked = blocked || flags.blockExact || flags.blockSubdomains
                } else {
                    excepted = excepted || flags.allowSubdomains
                    blocked = blocked || flags.blockSubdomains
                }
            }
            val dot = candidate.indexOf('.')
            if (dot < 0) break
            candidate = candidate.substring(dot + 1)
        }
        return when {
            excepted -> Decision.EXCEPTED
            blocked -> Decision.BLOCKED
            else -> Decision.NOT_LISTED
        }
    }

    private fun parseLine(raw: String): Result<Pair<String, Flags>>? {
        val line = raw.trim()
        if (line.isEmpty() || line.startsWith('#') || line.startsWith('!')) return null

        for (ip in HOSTS_PREFIXES) {
            if (line.startsWith(ip)) {
                val rest = line.substring(ip.length)
                if (rest.startsWith(' ') || rest.startsWith('\t')) {
                    val host = rest.trim().substringBefore(' ').substringBefore('\t')
                    if (host.isEmpty()) return Result.failure(IllegalArgumentException())
                    return addRule(host, subdomains = false, allow = false)
                }
            }
        }

        if (
            line.contains("##") ||
            line.contains("#@#") ||
            line.contains("#?#") ||
            line.startsWith('/')
        ) {
            return Result.failure(IllegalArgumentException())
        }

        var rest = line.trim().substringBefore(' ').substringBefore('\t')
        var allow = false
        if (rest.startsWith("@@")) {
            allow = true
            rest = rest.removePrefix("@@")
        }
        if (rest.startsWith("||")) {
            val domain = rest.removePrefix("||").removeSuffix("^")
            if (domain.any { it in UNSUPPORTED }) return Result.failure(IllegalArgumentException())
            return addRule(domain, subdomains = true, allow = allow)
        }
        if (rest.startsWith("*.")) {
            return addRule(rest.removePrefix("*."), subdomains = true, allow = allow)
        }
        if (rest.any { it in UNSUPPORTED }) return Result.failure(IllegalArgumentException())
        return addRule(rest, subdomains = false, allow = allow)
    }

    private fun addRule(
        domain: String,
        subdomains: Boolean,
        allow: Boolean
    ): Result<Pair<String, Flags>> {
        val normalized = normalizeHost(domain) ?: return Result.failure(IllegalArgumentException())
        if ('.' !in normalized) return Result.failure(IllegalArgumentException())
        val flags = Flags()
        if (allow) {
            if (subdomains) flags.allowSubdomains = true else flags.allowExact = true
        } else {
            if (subdomains) flags.blockSubdomains = true else flags.blockExact = true
        }
        return Result.success(normalized to flags)
    }

    companion object {
        const val MAX_RULES: Int = 1_000_000
        const val MAX_HOST_LEN: Int = 253
        private val HOSTS_PREFIXES = listOf("0.0.0.0", "127.0.0.1", "::1")
        private val UNSUPPORTED = charArrayOf('$', '/', '*', '|', '^', '#', '=', '?', '&')

        /** Normalizes a host to lowercase without a trailing dot, or returns null when invalid. */
        fun normalizeHost(raw: String): String? {
            val host = raw.trim().trimEnd('.').lowercase()
            if (host.isEmpty() || host.length > MAX_HOST_LEN) return null
            if (!host.all {
                    it in 'a'..'z' || it in '0'..'9' || it == '.' || it == '-' || it == '_'
                }
            ) {
                return null
            }
            if (host.split('.').any { it.isEmpty() || it.length > 63 }) return null
            if (host.startsWith('.') || host.endsWith('.')) return null
            return host
        }
    }
}
