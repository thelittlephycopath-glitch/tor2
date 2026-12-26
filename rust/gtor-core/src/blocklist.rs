//! Bounded, pure domain blocklist engine (ad/tracker/malware style lists).
//!
//! This module only decides whether a host name is on a list. It performs no DNS, opens no
//! sockets, and cannot block traffic by itself: a VPN must have a hook in its DNS or routing
//! path to act on [`Blocklist::decide`].
//!
//! Supported rule syntax (a conservative subset):
//!
//! - Hosts-file lines: `0.0.0.0 ads.example.com`, `127.0.0.1 tracker.example.net`
//! - Plain domains: `ads.example.com` (exact host)
//! - ABP-style domain anchors: `||ads.example.com^` (domain and all subdomains)
//! - Exceptions: `@@||good.example.com^` or `@@good.example.com` (always win)
//! - Leading wildcard: `*.ads.example.com` is treated as `||ads.example.com^`
//!
//! Everything else (regex rules, cosmetic filters, path rules) is rejected rather than
//! half-supported. The list is bounded by [`MAX_RULES`].
//!
//! Structure: rules live in one flat map keyed by the full domain, and a lookup checks the host
//! plus each parent suffix. A reversed-label trie was implemented and measured ~20% slower on
//! this host (paired, interleaved 12-round medians: 151 ms vs 190 ms per 1M lookups), so the
//! flat map stays.
//!
//! It cannot remove ads that an application stitches into its own content stream (for example
//! embedded YouTube ads served from the same domains as the video). Domain blocking only
//! removes requests to listed ad/tracker hosts, and a VPN must have a DNS or routing hook to
//! apply it at all.

use std::collections::HashMap;

/// Upper bound on stored rules; the engine refuses to grow past this.
pub const MAX_RULES: usize = 1_000_000;
/// Longest accepted host name.
pub const MAX_HOST_LEN: usize = 253;

/// Why a host was blocked or allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockDecision {
    /// No rule matched.
    NotListed,
    /// A block rule matched (exact host or an ancestor domain).
    Blocked,
    /// An exception rule matched and wins over any block rule.
    Excepted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Flags {
    block_exact: bool,
    block_subdomains: bool,
    allow_exact: bool,
    allow_subdomains: bool,
}

/// Counters from parsing a list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParseStats {
    pub accepted: usize,
    pub duplicates: usize,
    pub rejected: usize,
    pub truncated: bool,
}

/// A bounded blocklist.
#[derive(Clone, Debug, Default)]
pub struct Blocklist {
    rules: HashMap<String, Flags>,
}

impl Blocklist {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// Parses a list. Invalid lines are counted and skipped, never stored.
    pub fn parse(&mut self, text: &str) -> ParseStats {
        let mut stats = ParseStats::default();
        for raw in text.lines() {
            if self.rules.len() >= MAX_RULES {
                stats.truncated = true;
                break;
            }
            match parse_line(raw) {
                None => {}
                Some(Ok((domain, flags))) => {
                    let entry = self.rules.entry(domain).or_default();
                    if entry.block_exact == flags.block_exact
                        && entry.block_subdomains == flags.block_subdomains
                        && entry.allow_exact == flags.allow_exact
                        && entry.allow_subdomains == flags.allow_subdomains
                    {
                        stats.duplicates += 1;
                    } else {
                        entry.block_exact |= flags.block_exact;
                        entry.block_subdomains |= flags.block_subdomains;
                        entry.allow_exact |= flags.allow_exact;
                        entry.allow_subdomains |= flags.allow_subdomains;
                        stats.accepted += 1;
                    }
                }
                Some(Err(())) => stats.rejected += 1,
            }
        }
        stats
    }

    /// Decides a host. The host is normalized first; invalid hosts are never blocked.
    ///
    /// A rule anchored at a domain also covers that domain itself, like ABP `||domain^`.
    /// Exceptions always win over block rules.
    pub fn decide(&self, host: &str) -> BlockDecision {
        if is_normalized_host(host) {
            return self.decide_normalized(host);
        }
        let Some(host) = normalize_host(host) else {
            return BlockDecision::NotListed;
        };
        self.decide_normalized(&host)
    }

    /// Decides a host that is already normalized (lowercase, no trailing dot, valid labels).
    ///
    /// This path allocates nothing; invalid preconditions simply match no rule.
    pub fn decide_normalized(&self, host: &str) -> BlockDecision {
        if host.is_empty() {
            return BlockDecision::NotListed;
        }
        let mut blocked = false;
        let mut excepted = false;
        let mut candidate: &str = host;
        loop {
            if let Some(flags) = self.rules.get(candidate) {
                if candidate == host {
                    excepted |= flags.allow_exact || flags.allow_subdomains;
                    blocked |= flags.block_exact || flags.block_subdomains;
                } else {
                    excepted |= flags.allow_subdomains;
                    blocked |= flags.block_subdomains;
                }
            }
            match candidate.split_once('.') {
                Some((_, parent)) => candidate = parent,
                None => break,
            }
        }
        if excepted {
            BlockDecision::Excepted
        } else if blocked {
            BlockDecision::Blocked
        } else {
            BlockDecision::NotListed
        }
    }
}

/// True when `host` is already in the normalized form accepted by [`normalize_host`].
fn is_normalized_host(host: &str) -> bool {
    if host.is_empty() || host.len() > MAX_HOST_LEN {
        return false;
    }
    if host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    if !host.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'_'
    }) {
        return false;
    }
    !host
        .split('.')
        .any(|label| label.is_empty() || label.len() > 63)
}

/// Normalizes a host to lowercase without a trailing dot, or returns None when invalid.
pub fn normalize_host(raw: &str) -> Option<String> {
    let host = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.len() > MAX_HOST_LEN {
        return None;
    }
    if !host.bytes().all(|b| {
        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'_'
    }) {
        return None;
    }
    if host
        .split('.')
        .any(|label| label.is_empty() || label.len() > 63)
    {
        return None;
    }
    if host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    Some(host)
}

/// Parses one line. `None` means blank/comment; `Some(Err(()))` means unsupported or invalid.
fn parse_line(raw: &str) -> Option<Result<(String, Flags), ()>> {
    let line = raw.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
        return None;
    }

    // Hosts-file form is checked against the whole line: "<ip> <host> [comment]".
    for ip in ["0.0.0.0", "127.0.0.1", "::1"] {
        if let Some(rest) = line.strip_prefix(ip) {
            if rest.starts_with([' ', '\t']) {
                let Some(host) = rest.split_whitespace().next() else {
                    return Some(Err(()));
                };
                return Some(add_rule(host, false, false));
            }
        }
    }

    // Cosmetic and scriptlet filters are not host rules.
    if line.contains("##") || line.contains("#@#") || line.contains("#?#") || line.starts_with('/')
    {
        return Some(Err(()));
    }

    let token = line.split_whitespace().next().unwrap_or("");
    let mut rest = token;
    let mut allow = false;
    if let Some(after) = rest.strip_prefix("@@") {
        allow = true;
        rest = after;
    }
    if let Some(after) = rest.strip_prefix("||") {
        let domain = after.strip_suffix('^').unwrap_or(after);
        if domain.contains(['$', '/', '*', '|', '^', '#', '=', '?', '&']) {
            return Some(Err(()));
        }
        return Some(add_rule(domain, true, allow));
    }
    if let Some(after) = rest.strip_prefix("*.") {
        return Some(add_rule(after, true, allow));
    }
    if rest.contains(['$', '/', '*', '|', '^', '#', '=', '?', '&']) {
        return Some(Err(()));
    }
    Some(add_rule(rest, false, allow))
}

fn add_rule(domain: &str, subdomains: bool, allow: bool) -> Result<(String, Flags), ()> {
    let Some(domain) = normalize_host(domain) else {
        return Err(());
    };
    if !domain.contains('.') {
        // Bare names like "localhost" are not useful for blocking and would be over-broad.
        return Err(());
    }
    let mut flags = Flags::default();
    if allow {
        if subdomains {
            flags.allow_subdomains = true;
        } else {
            flags.allow_exact = true;
        }
    } else if subdomains {
        flags.block_subdomains = true;
    } else {
        flags.block_exact = true;
    }
    Ok((domain, flags))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_file_lines_block_exact_hosts() {
        let mut list = Blocklist::new();
        let stats = list.parse("0.0.0.0 ads.example.com\n127.0.0.1 tracker.example.net\n");
        assert_eq!(stats.accepted, 2);
        assert_eq!(list.decide("ads.example.com"), BlockDecision::Blocked);
        assert_eq!(list.decide("ADS.example.com."), BlockDecision::Blocked);
        assert_eq!(list.decide("sub.ads.example.com"), BlockDecision::NotListed);
    }

    #[test]
    fn abp_domain_anchor_blocks_subdomains() {
        let mut list = Blocklist::new();
        list.parse("||ads.example.com^\n");
        assert_eq!(list.decide("ads.example.com"), BlockDecision::Blocked);
        assert_eq!(list.decide("x.y.ads.example.com"), BlockDecision::Blocked);
        assert_eq!(list.decide("noteads.example.com"), BlockDecision::NotListed);
    }

    #[test]
    fn exceptions_always_win() {
        let mut list = Blocklist::new();
        list.parse("||example.com^\n@@||good.example.com^\n");
        assert_eq!(list.decide("bad.example.com"), BlockDecision::Blocked);
        assert_eq!(list.decide("good.example.com"), BlockDecision::Excepted);
        assert_eq!(list.decide("api.good.example.com"), BlockDecision::Excepted);
    }

    #[test]
    fn exact_exception_only_matches_the_exact_host() {
        let mut list = Blocklist::new();
        list.parse("||example.com^\n@@good.example.com\n");
        assert_eq!(list.decide("good.example.com"), BlockDecision::Excepted);
        assert_eq!(list.decide("sub.good.example.com"), BlockDecision::Blocked);
    }

    #[test]
    fn unsupported_rules_are_rejected_not_half_supported() {
        let mut list = Blocklist::new();
        let stats = list.parse(
            "||example.com^$third-party\n/regex/\nexample.com##.ad\nexample.com/path\n||bad host^\n",
        );
        assert_eq!(stats.accepted, 0);
        assert!(stats.rejected >= 4);
        assert!(list.is_empty());
    }

    #[test]
    fn comments_and_blanks_are_ignored() {
        let mut list = Blocklist::new();
        let stats = list.parse("# comment\n! adblock comment\n\n   \n");
        assert_eq!(stats, ParseStats::default());
    }

    #[test]
    fn duplicates_are_counted() {
        let mut list = Blocklist::new();
        let stats = list.parse("||a.example.com^\n||a.example.com^\n");
        assert_eq!(stats.accepted, 1);
        assert_eq!(stats.duplicates, 1);
    }

    #[test]
    fn leading_wildcard_is_a_subdomain_rule() {
        let mut list = Blocklist::new();
        list.parse("*.ads.example.com\n");
        assert_eq!(list.decide("x.ads.example.com"), BlockDecision::Blocked);
        // Like ||ads.example.com^, the anchor also covers the domain itself.
        assert_eq!(list.decide("ads.example.com"), BlockDecision::Blocked);
    }

    #[test]
    fn invalid_hosts_are_never_blocked() {
        let mut list = Blocklist::new();
        list.parse("||example.com^\n");
        assert_eq!(list.decide(""), BlockDecision::NotListed);
        assert_eq!(list.decide("exa mple.com"), BlockDecision::NotListed);
        assert_eq!(list.decide("https://example.com"), BlockDecision::NotListed);
        assert_eq!(list.decide(&"a".repeat(300)), BlockDecision::NotListed);
    }

    #[test]
    #[ignore = "scale benchmark; run explicitly with --nocapture"]
    fn blocklist_scale_benchmark() {
        use std::time::Instant;
        let mut text = String::new();
        for i in 0..100_000u32 {
            text.push_str(&format!("||d{i}.example{}^\n", i % 1000));
        }
        let mut list = Blocklist::new();
        let started = Instant::now();
        let stats = list.parse(&text);
        let parse = started.elapsed();
        assert_eq!(stats.accepted, 100_000);
        let started = Instant::now();
        let mut blocked = 0u32;
        for i in 0..1_000_000u32 {
            let host = format!("x.d{}.example{}", i % 100_000, (i % 100_000) % 1000);
            if list.decide(&host) == BlockDecision::Blocked {
                blocked += 1;
            }
        }
        let lookups = started.elapsed();
        println!(
            "blocklist: 100k rules parsed in {parse:?}; 1M lookups in {lookups:?} ({blocked} blocked)"
        );
    }

    #[test]
    fn parse_and_match_are_pinned_to_the_kotlin_mirror() {
        // Pinned cross-language vectors: BlocklistTest uses the same list and hosts.
        let mut list = Blocklist::new();
        list.parse("||track.example.com^\n0.0.0.0 ads.example.net\n@@||safe.track.example.com^\n");
        assert_eq!(list.decide("a.track.example.com"), BlockDecision::Blocked);
        assert_eq!(list.decide("ads.example.net"), BlockDecision::Blocked);
        assert_eq!(
            list.decide("safe.track.example.com"),
            BlockDecision::Excepted
        );
        assert_eq!(list.decide("track.example.org"), BlockDecision::NotListed);
    }
}
