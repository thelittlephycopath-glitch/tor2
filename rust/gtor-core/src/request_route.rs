//! Per-request routing decision composed from the blocklist and the
//! split tunnel selection.
//!
//! This model cannot route traffic by itself: a host on the blocklist is
//! blocked, and otherwise the split tunnel selection decides whether the
//! request goes through the VPN or bypasses it. The embedder wires the
//! actual routing; this module only decides.

/// A request with an app identifier and a destination host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub app: String,
    pub host: String,
}

/// Where a request's traffic is routed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestRoute {
    /// The request is blocked (ad/tracker/malware list match).
    Blocked,
    /// The request bypasses the VPN.
    Direct,
    /// The request goes through the VPN.
    ThroughVpn,
}

/// A request route policy: a blocklist plus a split tunnel selection.
#[derive(Clone, Debug)]
pub struct RequestRoutePolicy {
    blocklist: crate::blocklist::Blocklist,
    split_tunnel: crate::split_tunnel::SplitTunnelSelection,
}

/// A DNS question host that survives filtering, with its route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilteredDnsHost {
    pub host: String,
    pub route: RequestRoute,
}

impl RequestRoutePolicy {
    /// Creates an empty policy: nothing is blocked and unmatched hosts go
    /// through the VPN.
    pub fn new() -> Self {
        Self {
            blocklist: crate::blocklist::Blocklist::new(),
            split_tunnel: crate::split_tunnel::SplitTunnelSelection::new(),
        }
    }

    /// Sets the blocklist.
    pub fn with_blocklist(mut self, blocklist: crate::blocklist::Blocklist) -> Self {
        self.blocklist = blocklist;
        self
    }

    /// Sets the split tunnel selection.
    pub fn with_split_tunnel(
        mut self,
        split_tunnel: crate::split_tunnel::SplitTunnelSelection,
    ) -> Self {
        self.split_tunnel = split_tunnel;
        self
    }

    /// Decides the route for `request`.
    pub fn decide(&self, request: &Request) -> RequestRoute {
        if let crate::blocklist::BlockDecision::Blocked = self.blocklist.decide(&request.host) {
            return RequestRoute::Blocked;
        }
        match self.split_tunnel.decide(&request.host) {
            crate::split_tunnel::SplitTarget::Vpn => RequestRoute::ThroughVpn,
            crate::split_tunnel::SplitTarget::Direct => RequestRoute::Direct,
        }
    }

    /// Filters a batch of DNS question hosts.
    ///
    /// Hosts whose route is [`RequestRoute::Blocked`] are removed; the
    /// surviving hosts keep their route and input order.
    pub fn filter_dns_hosts(&self, hosts: &[String]) -> Vec<FilteredDnsHost> {
        hosts
            .iter()
            .filter_map(|host| {
                let request = Request {
                    app: String::new(),
                    host: host.clone(),
                };
                match self.decide(&request) {
                    RequestRoute::Blocked => None,
                    route => Some(FilteredDnsHost {
                        host: host.clone(),
                        route,
                    }),
                }
            })
            .collect()
    }
}

impl Default for RequestRoutePolicy {
    fn default() -> Self {
        Self::new()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn request(host: &str) -> Request {
        Request {
            app: "org.example.app".to_string(),
            host: host.to_string(),
        }
    }

    #[test]
    fn nothing_blocked_and_no_split_rules_routes_through_the_vpn() {
        let policy = RequestRoutePolicy::new();
        assert_eq!(
            policy.decide(&request("example.com")),
            RequestRoute::ThroughVpn
        );
    }

    #[test]
    fn a_blocked_host_is_blocked() {
        let mut blocklist = crate::blocklist::Blocklist::new();
        blocklist.parse("0.0.0.0 ads.example.com\n");
        let policy = RequestRoutePolicy::new().with_blocklist(blocklist);
        assert_eq!(
            policy.decide(&request("ads.example.com")),
            RequestRoute::Blocked
        );
        assert_eq!(
            policy.decide(&request("other.example.com")),
            RequestRoute::ThroughVpn
        );
    }

    #[test]
    fn a_direct_split_rule_bypasses_the_vpn() {
        let split_tunnel = crate::split_tunnel::SplitTunnelSelection::new()
            .rule("ads.example.com", crate::split_tunnel::SplitTarget::Direct);
        let policy = RequestRoutePolicy::new().with_split_tunnel(split_tunnel);
        assert_eq!(
            policy.decide(&request("ads.example.com")),
            RequestRoute::Direct
        );
        assert_eq!(
            policy.decide(&request("sub.ads.example.com")),
            RequestRoute::Direct
        );
        assert_eq!(
            policy.decide(&request("other.example.com")),
            RequestRoute::ThroughVpn
        );
    }

    #[test]
    fn an_exception_wins_over_a_block_rule() {
        let mut blocklist = crate::blocklist::Blocklist::new();
        blocklist.parse("||example.com^\n@@||ads.example.com^\n");
        let split_tunnel = crate::split_tunnel::SplitTunnelSelection::new()
            .rule("ads.example.com", crate::split_tunnel::SplitTarget::Direct);
        let policy = RequestRoutePolicy::new()
            .with_blocklist(blocklist)
            .with_split_tunnel(split_tunnel);
        // ads.example.com is excepted, so the split rule decides: Direct.
        assert_eq!(
            policy.decide(&request("ads.example.com")),
            RequestRoute::Direct
        );
        assert_eq!(
            policy.decide(&request("bad.example.com")),
            RequestRoute::Blocked
        );
    }

    #[test]
    fn filter_dns_hosts_removes_blocked_hosts_and_keeps_routes() {
        let mut blocklist = crate::blocklist::Blocklist::new();
        blocklist.parse("0.0.0.0 ads.example.com\n");
        let policy = RequestRoutePolicy::new().with_blocklist(blocklist);
        let hosts = vec!["ads.example.com".to_string(), "example.com".to_string()];
        let filtered = policy.filter_dns_hosts(&hosts);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].host, "example.com");
        assert_eq!(filtered[0].route, RequestRoute::ThroughVpn);
    }

    #[test]
    fn filter_dns_hosts_keeps_direct_routed_hosts() {
        let split_tunnel = crate::split_tunnel::SplitTunnelSelection::new()
            .rule("ads.example.com", crate::split_tunnel::SplitTarget::Direct);
        let policy = RequestRoutePolicy::new().with_split_tunnel(split_tunnel);
        let hosts = vec!["ads.example.com".to_string(), "example.com".to_string()];
        let filtered = policy.filter_dns_hosts(&hosts);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].host, "ads.example.com");
        assert_eq!(filtered[0].route, RequestRoute::Direct);
        assert_eq!(filtered[1].host, "example.com");
        assert_eq!(filtered[1].route, RequestRoute::ThroughVpn);
    }
}
