//! Per-domain split tunneling model.

/// Where a request's traffic is routed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitTarget {
    /// Route through the VPN (Tor) path.
    Vpn,
    /// Route directly, bypassing the VPN.
    Direct,
}

/// One domain rule: the domain (and, by longest-suffix matching, its
/// subdomains) routes to `target`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainRule {
    pub domain: String,
    pub target: SplitTarget,
}

/// A split tunnel selection: a default target plus domain rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitTunnelSelection {
    default: SplitTarget,
    rules: Vec<DomainRule>,
}

impl Default for SplitTunnelSelection {
    fn default() -> Self {
        Self::new()
    }
}

impl SplitTunnelSelection {
    /// Creates a selection whose default routes unmatched hosts through
    /// the VPN path.
    pub fn new() -> Self {
        Self {
            default: SplitTarget::Vpn,
            rules: Vec::new(),
        }
    }

    /// Creates a selection with an explicit default target.
    pub fn with_default(target: SplitTarget) -> Self {
        Self {
            default: target,
            rules: Vec::new(),
        }
    }

    /// Adds a rule and returns the selection for chaining.
    pub fn rule(mut self, domain: impl Into<String>, target: SplitTarget) -> Self {
        self.rules.push(DomainRule {
            domain: domain.into(),
            target,
        });
        self
    }

    /// The default target for hosts with no matching rule.
    pub fn default_target(&self) -> SplitTarget {
        self.default
    }

    /// The rules.
    pub fn rules(&self) -> &[DomainRule] {
        &self.rules
    }

    /// Decides the target for `host`.
    pub fn decide(&self, host: &str) -> SplitTarget {
        let host = host.trim().to_ascii_lowercase();
        // Exact match on the full host first.
        for rule in &self.rules {
            if rule.domain.to_ascii_lowercase() == host {
                return rule.target;
            }
        }
        // Longest domain that is a label-boundary suffix of the host.
        let mut best: Option<&DomainRule> = None;
        for rule in &self.rules {
            let domain = rule.domain.to_ascii_lowercase();
            if host.ends_with(&format!(".{domain}"))
                && best.is_none_or(|b| domain.chars().count() > b.domain.chars().count())
            {
                best = Some(rule);
            }
        }
        best.map(|r| r.target).unwrap_or(self.default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_target_is_vpn_for_unmatched_hosts() {
        let selection = SplitTunnelSelection::new();
        assert_eq!(selection.default_target(), SplitTarget::Vpn);
        assert_eq!(selection.decide("example.org"), SplitTarget::Vpn);
    }

    #[test]
    fn rule_matches_the_exact_host() {
        let selection = SplitTunnelSelection::new().rule("ads.example.com", SplitTarget::Direct);
        assert_eq!(selection.decide("ads.example.com"), SplitTarget::Direct);
    }

    #[test]
    fn rule_matches_subdomains() {
        let selection = SplitTunnelSelection::new().rule("ads.example.com", SplitTarget::Direct);
        assert_eq!(selection.decide("sub.ads.example.com"), SplitTarget::Direct);
    }

    #[test]
    fn longer_domain_wins_over_shorter_domain() {
        let selection = SplitTunnelSelection::new()
            .rule("example.com", SplitTarget::Vpn)
            .rule("ads.example.com", SplitTarget::Direct);
        assert_eq!(selection.decide("x.ads.example.com"), SplitTarget::Direct);
        assert_eq!(selection.decide("www.example.com"), SplitTarget::Vpn);
    }

    #[test]
    fn matching_is_case_insensitive() {
        let selection = SplitTunnelSelection::new().rule("ads.example.com", SplitTarget::Direct);
        assert_eq!(selection.decide("ADS.Example.COM"), SplitTarget::Direct);
        assert_eq!(
            SplitTunnelSelection::new()
                .rule("ADS.Example.COM", SplitTarget::Direct)
                .decide("ads.example.com"),
            SplitTarget::Direct
        );
    }

    #[test]
    fn with_default_direct_makes_unmatched_hosts_direct() {
        let selection = SplitTunnelSelection::with_default(SplitTarget::Direct);
        assert_eq!(selection.default_target(), SplitTarget::Direct);
        assert_eq!(selection.decide("example.org"), SplitTarget::Direct);
    }
}
