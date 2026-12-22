//! Strict, side-effect-free gate for caller-supplied leak-check evidence.
//!
//! This module cannot prove that a report is truthful: a platform verifier must measure each
//! field independently. Missing or unsupported measurements must fail closed, never be guessed.
//! It performs no network probes and infers nothing from tunnel bootstrap.

/// Facts established by a separate verifier.
///
/// Timestamps are unsigned, so the Kotlin implementation's negative-value validation is
/// expressed here by the type. `session_generation` is carried for the caller that compares it
/// with the current tunnel/network generation; this gate does not check it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeakEvidence {
    pub checked_at_millis: u64,
    pub ipv4_default_route_protected: bool,
    pub ipv6_contained_or_blocked: bool,
    pub dns_protected_by_tunnel: bool,
    pub system_lockdown_verified: bool,
    pub app_routing_verified: bool,
    pub session_generation: Option<u64>,
}

/// Why a piece of evidence was rejected. Each variant maps to one required control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeakFailure {
    StaleReport,
    FutureReport,
    Ipv4RouteNotVerified,
    Ipv6NotContained,
    DnsNotProtected,
    SystemLockdownNotVerified,
    AppRoutingNotVerified,
}

/// Outcome of [`LeakGate::evaluate`]; passes only when no failure was recorded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeakResult {
    pub failures: Vec<LeakFailure>,
}

impl LeakResult {
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

/// Checks required controls plus monotonic timestamp freshness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeakGate {
    max_report_age_millis: u64,
}

impl Default for LeakGate {
    fn default() -> Self {
        Self {
            max_report_age_millis: Self::DEFAULT_MAX_REPORT_AGE_MILLIS,
        }
    }
}

impl LeakGate {
    pub const DEFAULT_MAX_REPORT_AGE_MILLIS: u64 = 15_000;

    /// Returns `None` when the maximum report age is zero.
    pub fn new(max_report_age_millis: u64) -> Option<Self> {
        if max_report_age_millis == 0 {
            return None;
        }
        Some(Self {
            max_report_age_millis,
        })
    }

    pub fn max_report_age_millis(&self) -> u64 {
        self.max_report_age_millis
    }

    /// Accepts evidence only when every required control is explicitly verified and the report
    /// is fresh (not stale, not from the future). Unknown controls are failures, never passes.
    pub fn evaluate(&self, evidence: &LeakEvidence, now_millis: u64) -> LeakResult {
        let mut failures = Vec::new();
        if evidence.checked_at_millis > now_millis {
            failures.push(LeakFailure::FutureReport);
        } else if now_millis - evidence.checked_at_millis > self.max_report_age_millis {
            failures.push(LeakFailure::StaleReport);
        }
        if !evidence.ipv4_default_route_protected {
            failures.push(LeakFailure::Ipv4RouteNotVerified);
        }
        if !evidence.ipv6_contained_or_blocked {
            failures.push(LeakFailure::Ipv6NotContained);
        }
        if !evidence.dns_protected_by_tunnel {
            failures.push(LeakFailure::DnsNotProtected);
        }
        if !evidence.system_lockdown_verified {
            failures.push(LeakFailure::SystemLockdownNotVerified);
        }
        if !evidence.app_routing_verified {
            failures.push(LeakFailure::AppRoutingNotVerified);
        }
        LeakResult { failures }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> u64 {
        LeakGate::DEFAULT_MAX_REPORT_AGE_MILLIS + 10_000
    }

    fn valid_evidence(timestamp: u64) -> LeakEvidence {
        LeakEvidence {
            checked_at_millis: timestamp,
            ipv4_default_route_protected: true,
            ipv6_contained_or_blocked: true,
            dns_protected_by_tunnel: true,
            system_lockdown_verified: true,
            app_routing_verified: true,
            session_generation: None,
        }
    }

    #[test]
    fn only_complete_fresh_evidence_passes() {
        let result = LeakGate::default().evaluate(&valid_evidence(now()), now());
        assert!(result.passed());
        assert!(result.failures.is_empty());
    }

    #[test]
    fn every_required_control_fails_closed_when_missing() {
        let evidence = LeakEvidence {
            ipv4_default_route_protected: false,
            ipv6_contained_or_blocked: false,
            dns_protected_by_tunnel: false,
            system_lockdown_verified: false,
            app_routing_verified: false,
            ..valid_evidence(now())
        };

        let result = LeakGate::default().evaluate(&evidence, now());
        assert!(!result.passed());
        for expected in [
            LeakFailure::Ipv4RouteNotVerified,
            LeakFailure::Ipv6NotContained,
            LeakFailure::DnsNotProtected,
            LeakFailure::SystemLockdownNotVerified,
            LeakFailure::AppRoutingNotVerified,
        ] {
            assert!(result.failures.contains(&expected), "missing {expected:?}");
        }
    }

    #[test]
    fn stale_and_future_reports_cannot_pass_even_if_every_check_is_true() {
        let gate = LeakGate::default();
        let stale_timestamp = now() - LeakGate::DEFAULT_MAX_REPORT_AGE_MILLIS - 1;
        let stale = gate.evaluate(&valid_evidence(stale_timestamp), now());
        assert!(!stale.passed());
        assert!(stale.failures.contains(&LeakFailure::StaleReport));

        let future = gate.evaluate(&valid_evidence(now() + 1), now());
        assert!(!future.passed());
        assert!(future.failures.contains(&LeakFailure::FutureReport));
    }

    #[test]
    fn exact_freshness_boundary_is_accepted() {
        let timestamp = now() - LeakGate::DEFAULT_MAX_REPORT_AGE_MILLIS;
        assert!(LeakGate::default()
            .evaluate(&valid_evidence(timestamp), now())
            .passed());
    }

    #[test]
    fn zero_age_configuration_is_rejected() {
        assert!(LeakGate::new(0).is_none());
        assert_eq!(LeakGate::default().max_report_age_millis(), 15_000);
    }
}
