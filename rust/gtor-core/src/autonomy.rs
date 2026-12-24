//! Pure autonomy decision logic mirrored from the Kotlin layer.
//!
//! This module contains no Android, Onionmasq, or Tor control access: it classifies bridge
//! lines, learns transport health from recorded outcomes, ranks bridge candidates, picks
//! the next transport after a failed built-in attempt, and plans advisory circuit
//! refreshes. A real executor must still serialize with VPN lifecycle operations and
//! verify that nothing creates a direct-network fallback.

use std::collections::VecDeque;

/// Known bridge transports. Declaration order matches the Kotlin enum and is the deterministic
/// tie-breaker when ranking candidates.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Transport {
    Webtunnel,
    Snowflake,
    Obfs4,
    DirectBridge,
}

impl Transport {
    const COUNT: usize = 4;

    fn index(self) -> usize {
        self as usize
    }
}

/// Conservative parser used only to attribute measured outcomes to known bridge transports.
///
/// Recognizes only explicit obfs4/Snowflake tokens; mixed, missing, and unknown transport types
/// return `None` rather than contaminating learned data. It never changes bridge configuration.
pub fn classify_manual_bridge_transport(lines: &[String]) -> Option<Transport> {
    let mut transports = Vec::new();
    for raw in lines {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let first = *tokens.first()?;
        let transport_token = if first.eq_ignore_ascii_case("Bridge") {
            *tokens.get(1)?
        } else {
            first
        };
        transports.push(match transport_token.to_ascii_lowercase().as_str() {
            "obfs4" => Transport::Obfs4,
            "snowflake" => Transport::Snowflake,
            _ => return None,
        });
    }
    transports.sort_unstable();
    transports.dedup();
    if transports.len() == 1 {
        Some(transports[0])
    } else {
        None
    }
}

/// A bridge candidate with validated summary statistics.
#[derive(Clone, Debug, PartialEq)]
pub struct BridgeCandidate {
    transport: Transport,
    recent_success_rate: f64,
    latency_millis: u64,
    recent_failures: u32,
    known_blocked: bool,
}

impl BridgeCandidate {
    /// Returns `None` unless the success rate is finite and within `0.0..=1.0`.
    pub fn new(
        transport: Transport,
        recent_success_rate: f64,
        latency_millis: u64,
        recent_failures: u32,
        known_blocked: bool,
    ) -> Option<Self> {
        if !recent_success_rate.is_finite() || !(0.0..=1.0).contains(&recent_success_rate) {
            return None;
        }
        Some(Self {
            transport,
            recent_success_rate,
            latency_millis,
            recent_failures,
            known_blocked,
        })
    }

    pub fn transport(&self) -> Transport {
        self.transport
    }

    pub fn recent_success_rate(&self) -> f64 {
        self.recent_success_rate
    }

    pub fn latency_millis(&self) -> u64 {
        self.latency_millis
    }

    pub fn recent_failures(&self) -> u32 {
        self.recent_failures
    }

    pub fn known_blocked(&self) -> bool {
        self.known_blocked
    }

    /// Composite score balancing success rate against failures and latency.
    pub fn score(&self) -> f64 {
        let failure_penalty = (f64::from(self.recent_failures) * 0.06).min(0.30);
        let latency_penalty = (self.latency_millis as f64 / 10_000.0).clamp(0.0, 1.0) * 0.20;
        self.recent_success_rate * 0.80 - failure_penalty - latency_penalty
    }
}

/// Ranks observed candidates without probing or switching routes.
///
/// Known-blocked candidates are excluded. Ties are broken deterministically by success rate,
/// failure count, latency, and transport order, which keeps decisions testable.
pub fn rank_bridges(candidates: &[BridgeCandidate]) -> Vec<BridgeCandidate> {
    let mut ranked: Vec<BridgeCandidate> = candidates
        .iter()
        .filter(|candidate| !candidate.known_blocked)
        .cloned()
        .collect();
    ranked.sort_by(|a, b| {
        b.score()
            .total_cmp(&a.score())
            .then_with(|| b.recent_success_rate.total_cmp(&a.recent_success_rate))
            .then_with(|| a.recent_failures.cmp(&b.recent_failures))
            .then_with(|| a.latency_millis.cmp(&b.latency_millis))
            .then_with(|| a.transport.cmp(&b.transport))
    });
    ranked
}

/// Transports this build can switch between for built-in failover.
///
/// Mirrors the Kotlin `BridgeTransportSelector.BUILT_IN`.
pub fn built_in_transports() -> [Transport; 2] {
    [Transport::Snowflake, Transport::Obfs4]
}

/// Picks the next built-in bridge transport after a failed attempt.
///
/// Mirrors `BridgeTransportSelector.next`: walk `candidates` in their given (best-first)
/// order and return the first transport that is available, is not the transport that just
/// failed, and is not known blocked.
pub fn select_next_transport(
    candidates: &[BridgeCandidate],
    current: Transport,
    available: &[Transport],
) -> Option<Transport> {
    candidates
        .iter()
        .filter(|candidate| !candidate.known_blocked())
        .map(|candidate| candidate.transport())
        .find(|transport| available.contains(transport) && *transport != current)
}

/// Default availability: the built-in transports this build can switch between.
pub fn select_next_builtin_transport(
    candidates: &[BridgeCandidate],
    current: Transport,
) -> Option<Transport> {
    select_next_transport(candidates, current, &built_in_transports())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LedgerError {
    /// Samples must be recorded in monotonic time order.
    NonMonotonicTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BridgeHealth {
    pub transport: Transport,
    pub sample_count: usize,
    pub success_rate: f64,
    pub mean_latency_millis: u64,
    pub consecutive_failures: u32,
    pub known_blocked: bool,
    pub last_observed_millis: Option<u64>,
}

#[derive(Clone, Copy)]
struct Sample {
    succeeded: bool,
    latency_millis: u64,
    elapsed_millis: u64,
}

/// Session-scoped bridge/transport outcome learning.
///
/// Stores only transport-level outcomes and elapsed durations: no SSIDs, addresses, hostnames,
/// app identifiers, or destination metadata. It is in-memory and bounded, informs selection, and
/// never probes a transport or changes the active Tor route.
pub struct BridgeHealthLedger {
    max_samples_per_transport: usize,
    blocked_failure_streak: u32,
    default_latency_millis: u64,
    samples: [VecDeque<Sample>; Transport::COUNT],
}

impl Default for BridgeHealthLedger {
    fn default() -> Self {
        Self::new(48, 4, 2_500).expect("default ledger configuration is valid")
    }
}

impl BridgeHealthLedger {
    /// Returns `None` unless the sample bound is `1..=512`, the failure streak is at least 1, and
    /// the default latency is positive.
    pub fn new(
        max_samples_per_transport: usize,
        blocked_failure_streak: u32,
        default_latency_millis: u64,
    ) -> Option<Self> {
        if !(1..=512).contains(&max_samples_per_transport)
            || blocked_failure_streak == 0
            || default_latency_millis == 0
        {
            return None;
        }
        Some(Self {
            max_samples_per_transport,
            blocked_failure_streak,
            default_latency_millis,
            samples: std::array::from_fn(|_| VecDeque::new()),
        })
    }

    /// Records one outcome. Fails without storing anything when time goes backwards.
    pub fn record(
        &mut self,
        transport: Transport,
        succeeded: bool,
        latency_millis: u64,
        elapsed_millis: u64,
    ) -> Result<(), LedgerError> {
        let queue = &mut self.samples[transport.index()];
        if let Some(last) = queue.back() {
            if elapsed_millis < last.elapsed_millis {
                return Err(LedgerError::NonMonotonicTime);
            }
        }
        queue.push_back(Sample {
            succeeded,
            latency_millis,
            elapsed_millis,
        });
        while queue.len() > self.max_samples_per_transport {
            queue.pop_front();
        }
        Ok(())
    }

    pub fn snapshot(&self, transport: Transport) -> BridgeHealth {
        let queue = &self.samples[transport.index()];
        if queue.is_empty() {
            return BridgeHealth {
                transport,
                sample_count: 0,
                success_rate: 0.5,
                mean_latency_millis: self.default_latency_millis,
                consecutive_failures: 0,
                known_blocked: false,
                last_observed_millis: None,
            };
        }

        // Beta(1,1) smoothing avoids treating one success/failure as absolute certainty.
        let successes = queue.iter().filter(|sample| sample.succeeded).count();
        let rate = (successes as f64 + 1.0) / (queue.len() as f64 + 2.0);
        let measured: Vec<u64> = queue
            .iter()
            .filter(|sample| sample.succeeded)
            .map(|sample| sample.latency_millis)
            .collect();
        let mean_latency = if measured.is_empty() {
            self.default_latency_millis
        } else {
            let average = measured.iter().sum::<u64>() as f64 / measured.len() as f64;
            (average as u64).max(1)
        };
        let mut failure_streak = 0u32;
        for sample in queue.iter().rev() {
            if sample.succeeded {
                break;
            }
            failure_streak += 1;
        }
        BridgeHealth {
            transport,
            sample_count: queue.len(),
            success_rate: rate,
            mean_latency_millis: mean_latency,
            consecutive_failures: failure_streak,
            known_blocked: failure_streak >= self.blocked_failure_streak,
            last_observed_millis: queue.back().map(|sample| sample.elapsed_millis),
        }
    }

    pub fn snapshots(&self) -> Vec<BridgeHealth> {
        [
            Transport::Webtunnel,
            Transport::Snowflake,
            Transport::Obfs4,
            Transport::DirectBridge,
        ]
        .into_iter()
        .map(|transport| self.snapshot(transport))
        .collect()
    }

    /// Converts learned health into policy candidates. Unobserved transports receive a neutral
    /// prior, never a fabricated success.
    pub fn candidates(&self) -> Vec<BridgeCandidate> {
        self.snapshots()
            .into_iter()
            .filter_map(|health| {
                BridgeCandidate::new(
                    health.transport,
                    health.success_rate,
                    health.mean_latency_millis,
                    health.consecutive_failures,
                    health.known_blocked,
                )
            })
            .collect()
    }

    pub fn clear(&mut self) {
        for queue in &mut self.samples {
            queue.clear();
        }
    }
}

/// Snapshot of already-measured circuit health. Timestamps are monotonic elapsed milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CircuitTelemetry {
    pub observed_at_millis: u64,
    pub circuit_age_millis: u64,
    pub latency_millis: Option<u64>,
    pub recent_stream_failures: u32,
    pub last_refresh_at_millis: Option<u64>,
    pub network_changed: bool,
    pub circuit_failed: bool,
    pub high_risk_session_started: bool,
}

/// Why a circuit refresh was or was not recommended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CircuitRefreshReason {
    Healthy,
    StaleObservation,
    FutureObservation,
    FutureRefreshTimestamp,
    NetworkChanged,
    CircuitFailed,
    HighRiskSessionStarted,
    CircuitTooOld,
    LatencyHigh,
    RepeatedStreamFailures,
    Cooldown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CircuitRefreshDecision {
    pub should_refresh: bool,
    pub reason: CircuitRefreshReason,
    pub estimated_circuit_age_millis: Option<u64>,
}

/// Makes an advisory circuit-refresh recommendation from caller-supplied telemetry.
///
/// It never opens a Tor control connection or refreshes the active circuit. Stale or future
/// evidence produces no refresh recommendation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TorCircuitRefreshPlanner {
    maximum_circuit_age_millis: u64,
    maximum_latency_millis: u64,
    repeated_failure_threshold: u32,
    refresh_cooldown_millis: u64,
    maximum_observation_age_millis: u64,
}

impl Default for TorCircuitRefreshPlanner {
    fn default() -> Self {
        Self {
            maximum_circuit_age_millis: Self::DEFAULT_MAXIMUM_CIRCUIT_AGE_MILLIS,
            maximum_latency_millis: Self::DEFAULT_MAXIMUM_LATENCY_MILLIS,
            repeated_failure_threshold: Self::DEFAULT_REPEATED_FAILURE_THRESHOLD,
            refresh_cooldown_millis: Self::DEFAULT_REFRESH_COOLDOWN_MILLIS,
            maximum_observation_age_millis: Self::DEFAULT_MAXIMUM_OBSERVATION_AGE_MILLIS,
        }
    }
}

impl TorCircuitRefreshPlanner {
    pub const DEFAULT_MAXIMUM_CIRCUIT_AGE_MILLIS: u64 = 10 * 60 * 1_000;
    pub const DEFAULT_MAXIMUM_LATENCY_MILLIS: u64 = 5_000;
    pub const DEFAULT_REPEATED_FAILURE_THRESHOLD: u32 = 3;
    pub const DEFAULT_REFRESH_COOLDOWN_MILLIS: u64 = 60_000;
    pub const DEFAULT_MAXIMUM_OBSERVATION_AGE_MILLIS: u64 = 10_000;

    /// Returns `None` when an age/latency/observation bound is zero, the failure threshold is
    /// zero, or nothing else is invalid. A zero cooldown is allowed.
    pub fn new(
        maximum_circuit_age_millis: u64,
        maximum_latency_millis: u64,
        repeated_failure_threshold: u32,
        refresh_cooldown_millis: u64,
        maximum_observation_age_millis: u64,
    ) -> Option<Self> {
        if maximum_circuit_age_millis == 0
            || maximum_latency_millis == 0
            || repeated_failure_threshold == 0
            || maximum_observation_age_millis == 0
        {
            return None;
        }
        Some(Self {
            maximum_circuit_age_millis,
            maximum_latency_millis,
            repeated_failure_threshold,
            refresh_cooldown_millis,
            maximum_observation_age_millis,
        })
    }

    pub fn assess(&self, telemetry: &CircuitTelemetry, now_millis: u64) -> CircuitRefreshDecision {
        let observed_at = telemetry.observed_at_millis;
        if observed_at > now_millis {
            return CircuitRefreshDecision {
                should_refresh: false,
                reason: CircuitRefreshReason::FutureObservation,
                estimated_circuit_age_millis: None,
            };
        }
        let observation_age = now_millis - observed_at;
        if observation_age > self.maximum_observation_age_millis {
            return CircuitRefreshDecision {
                should_refresh: false,
                reason: CircuitRefreshReason::StaleObservation,
                estimated_circuit_age_millis: None,
            };
        }

        let last_refresh = telemetry.last_refresh_at_millis;
        if last_refresh.is_some_and(|refresh| refresh > now_millis) {
            return CircuitRefreshDecision {
                should_refresh: false,
                reason: CircuitRefreshReason::FutureRefreshTimestamp,
                estimated_circuit_age_millis: None,
            };
        }

        let estimated_age = telemetry.circuit_age_millis.saturating_add(observation_age);

        // Broken or changed paths indicate a real problem and bypass the cooldown.
        if telemetry.network_changed {
            return CircuitRefreshDecision {
                should_refresh: true,
                reason: CircuitRefreshReason::NetworkChanged,
                estimated_circuit_age_millis: Some(estimated_age),
            };
        }
        if telemetry.circuit_failed {
            return CircuitRefreshDecision {
                should_refresh: true,
                reason: CircuitRefreshReason::CircuitFailed,
                estimated_circuit_age_millis: Some(estimated_age),
            };
        }

        let trigger = if telemetry.high_risk_session_started {
            CircuitRefreshReason::HighRiskSessionStarted
        } else if estimated_age >= self.maximum_circuit_age_millis {
            CircuitRefreshReason::CircuitTooOld
        } else if telemetry
            .latency_millis
            .is_some_and(|latency| latency >= self.maximum_latency_millis)
        {
            CircuitRefreshReason::LatencyHigh
        } else if telemetry.recent_stream_failures >= self.repeated_failure_threshold {
            CircuitRefreshReason::RepeatedStreamFailures
        } else {
            CircuitRefreshReason::Healthy
        };
        if trigger == CircuitRefreshReason::Healthy {
            return CircuitRefreshDecision {
                should_refresh: false,
                reason: trigger,
                estimated_circuit_age_millis: Some(estimated_age),
            };
        }

        if last_refresh.is_some_and(|refresh| now_millis - refresh < self.refresh_cooldown_millis) {
            return CircuitRefreshDecision {
                should_refresh: false,
                reason: CircuitRefreshReason::Cooldown,
                estimated_circuit_age_millis: Some(estimated_age),
            };
        }
        CircuitRefreshDecision {
            should_refresh: true,
            reason: trigger,
            estimated_circuit_age_millis: Some(estimated_age),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| (*entry).to_owned()).collect()
    }

    // Bridge-line classification ------------------------------------------

    #[test]
    fn classifies_explicit_obfs4_and_snowflake_lines() {
        assert_eq!(
            classify_manual_bridge_transport(&lines(&[
                "# preferred bridges",
                "",
                "Bridge obfs4 192.0.2.1:443 ABCDEF cert=example",
                "obfs4 192.0.2.2:443 FEDCBA cert=example",
            ])),
            Some(Transport::Obfs4)
        );
        assert_eq!(
            classify_manual_bridge_transport(&lines(&[
                "snowflake 192.0.2.3:80 ABCDEF fingerprint=example",
            ])),
            Some(Transport::Snowflake)
        );
    }

    #[test]
    fn rejects_mixed_unknown_and_unspecified_transports() {
        assert_eq!(
            classify_manual_bridge_transport(&lines(&[
                "obfs4 192.0.2.1:443 ABCDEF",
                "snowflake 192.0.2.2:80 FEDCBA",
            ])),
            None
        );
        assert_eq!(
            classify_manual_bridge_transport(&lines(&["webtunnel 192.0.2.1:443 ABCDEF"])),
            None
        );
        assert_eq!(
            classify_manual_bridge_transport(&lines(&["192.0.2.1:443 ABCDEF"])),
            None
        );
        assert_eq!(
            classify_manual_bridge_transport(&lines(&["", "# comment only"])),
            None
        );
    }

    // Bridge health ledger -------------------------------------------------

    #[test]
    fn empty_transport_uses_neutral_prior_without_claiming_success() {
        let health = BridgeHealthLedger::default().snapshot(Transport::Snowflake);
        assert_eq!(health.sample_count, 0);
        assert_eq!(health.success_rate, 0.5);
        assert!(!health.known_blocked);
        assert_eq!(health.last_observed_millis, None);
    }

    #[test]
    fn recent_outcomes_are_bounded_and_smoothed() {
        let mut ledger = BridgeHealthLedger::new(3, 4, 2_500).unwrap();
        ledger.record(Transport::Obfs4, true, 100, 1).unwrap();
        ledger.record(Transport::Obfs4, false, 900, 2).unwrap();
        ledger.record(Transport::Obfs4, true, 200, 3).unwrap();
        ledger.record(Transport::Obfs4, true, 300, 4).unwrap();

        let health = ledger.snapshot(Transport::Obfs4);
        assert_eq!(health.sample_count, 3);
        // The oldest success was evicted; Beta(1,1) smoothing yields (2 + 1) / (3 + 2).
        assert!((health.success_rate - 0.6).abs() < 0.0001);
        assert_eq!(health.mean_latency_millis, 250);
        assert_eq!(health.last_observed_millis, Some(4));
    }

    #[test]
    fn repeated_failures_mark_transport_blocked_until_success_resets_streak() {
        let mut ledger = BridgeHealthLedger::new(48, 3, 2_500).unwrap();
        for index in 0..3u64 {
            ledger
                .record(Transport::Webtunnel, false, 0, index)
                .unwrap();
        }
        assert!(ledger.snapshot(Transport::Webtunnel).known_blocked);
        ledger.record(Transport::Webtunnel, true, 400, 3).unwrap();
        let recovered = ledger.snapshot(Transport::Webtunnel);
        assert!(!recovered.known_blocked);
        assert_eq!(recovered.consecutive_failures, 0);
    }

    #[test]
    fn samples_must_use_monotonic_time() {
        let mut ledger = BridgeHealthLedger::default();
        ledger
            .record(Transport::DirectBridge, true, 500, 20)
            .unwrap();
        assert_eq!(
            ledger.record(Transport::DirectBridge, false, 500, 19),
            Err(LedgerError::NonMonotonicTime)
        );
    }

    #[test]
    fn clear_removes_all_session_learning() {
        let mut ledger = BridgeHealthLedger::default();
        ledger.record(Transport::Snowflake, true, 100, 1).unwrap();
        ledger.clear();
        assert_eq!(ledger.snapshot(Transport::Snowflake).sample_count, 0);
    }

    #[test]
    fn randomized_outcome_stream_preserves_bounds_and_valid_statistics() {
        let mut ledger = BridgeHealthLedger::new(32, 4, 2_500).unwrap();
        for transport in [
            Transport::Webtunnel,
            Transport::Snowflake,
            Transport::Obfs4,
            Transport::DirectBridge,
        ] {
            for index in 0..200u64 {
                ledger
                    .record(transport, index % 5 != 0, (index * 7) % 4_000, index)
                    .unwrap();
            }
            let health = ledger.snapshot(transport);
            assert_eq!(health.sample_count, 32);
            assert!((0.0..=1.0).contains(&health.success_rate));
            assert!(health.mean_latency_millis > 0);
            assert!(health.consecutive_failures <= 32);
            assert_eq!(health.last_observed_millis, Some(199));
        }
    }

    // Bridge ranking -------------------------------------------------------

    #[test]
    fn ranking_balances_reliability_against_latency_and_excludes_blocked() {
        let candidates = [
            BridgeCandidate::new(Transport::Webtunnel, 0.95, 8_000, 2, false).unwrap(),
            BridgeCandidate::new(Transport::Snowflake, 0.80, 100, 0, false).unwrap(),
            BridgeCandidate::new(Transport::Obfs4, 1.0, 10, 0, true).unwrap(),
        ];
        let ranked = rank_bridges(&candidates);
        let transports: Vec<Transport> = ranked.iter().map(BridgeCandidate::transport).collect();
        assert_eq!(transports, [Transport::Snowflake, Transport::Webtunnel]);
        assert!(ranked.iter().all(|candidate| !candidate.known_blocked()));
    }

    #[test]
    fn candidates_reject_invalid_success_rates() {
        assert!(BridgeCandidate::new(Transport::Obfs4, f64::NAN, 10, 0, false).is_none());
        assert!(BridgeCandidate::new(Transport::Obfs4, 1.5, 10, 0, false).is_none());
        assert!(BridgeCandidate::new(Transport::Obfs4, -0.1, 10, 0, false).is_none());
    }

    // Bridge transport selection -----------------------------------------

    fn candidate(
        transport: Transport,
        recent_success_rate: f64,
        latency_millis: u64,
        recent_failures: u32,
        known_blocked: bool,
    ) -> BridgeCandidate {
        BridgeCandidate::new(
            transport,
            recent_success_rate,
            latency_millis,
            recent_failures,
            known_blocked,
        )
        .expect("valid candidate")
    }

    #[test]
    fn select_next_transport_skips_current_blocked_and_unavailable_transports() {
        let candidates = [
            candidate(Transport::Snowflake, 0.9, 100, 0, false),
            candidate(Transport::Obfs4, 0.5, 900, 2, true),
            candidate(Transport::Webtunnel, 1.0, 50, 0, false),
        ];
        // Obfs4 is known blocked and Webtunnel is outside the built-in availability.
        assert_eq!(
            select_next_transport(&candidates, Transport::Snowflake, &built_in_transports()),
            None
        );
        // With Webtunnel available, the first eligible transport is Webtunnel
        // (Snowflake is the current transport and Obfs4 is known blocked).
        assert_eq!(
            select_next_transport(
                &candidates,
                Transport::Snowflake,
                &[Transport::Snowflake, Transport::Obfs4, Transport::Webtunnel]
            ),
            Some(Transport::Webtunnel)
        );
    }

    #[test]
    fn select_next_transport_never_returns_the_failed_transport() {
        let candidates = [
            candidate(Transport::Obfs4, 0.4, 900, 1, false),
            candidate(Transport::Webtunnel, 0.9, 50, 0, false),
        ];
        // With built-in availability only, Webtunnel is not switchable, so nothing is eligible.
        assert_eq!(
            select_next_transport(&candidates, Transport::Obfs4, &built_in_transports()),
            None
        );
        assert_eq!(
            select_next_transport(
                &candidates,
                Transport::Obfs4,
                &[Transport::Obfs4, Transport::Webtunnel]
            ),
            Some(Transport::Webtunnel)
        );
    }

    #[test]
    fn select_next_transport_returns_the_first_ranked_eligible_transport() {
        let candidates = [
            candidate(Transport::Snowflake, 0.9, 100, 0, false),
            candidate(Transport::Obfs4, 0.5, 900, 0, false),
        ];
        assert_eq!(
            select_next_transport(&candidates, Transport::Obfs4, &built_in_transports()),
            Some(Transport::Snowflake)
        );
    }

    #[test]
    fn select_next_builtin_transport_uses_built_in_availability() {
        let unbuildable = [candidate(Transport::Webtunnel, 1.0, 50, 0, false)];
        assert_eq!(
            select_next_builtin_transport(&unbuildable, Transport::Snowflake),
            None
        );
        let mixed = [
            candidate(Transport::Webtunnel, 1.0, 50, 0, false),
            candidate(Transport::Obfs4, 0.4, 900, 3, false),
        ];
        assert_eq!(
            select_next_builtin_transport(&mixed, Transport::Snowflake),
            Some(Transport::Obfs4)
        );
    }

    // Circuit refresh planner ---------------------------------------------

    const NOW: u64 = 100_000;

    fn telemetry() -> CircuitTelemetry {
        CircuitTelemetry {
            observed_at_millis: NOW,
            circuit_age_millis: 60_000,
            latency_millis: Some(100),
            recent_stream_failures: 0,
            last_refresh_at_millis: None,
            network_changed: false,
            circuit_failed: false,
            high_risk_session_started: false,
        }
    }

    #[test]
    fn healthy_circuit_does_not_refresh() {
        let decision = TorCircuitRefreshPlanner::default().assess(&telemetry(), NOW);
        assert!(!decision.should_refresh);
        assert_eq!(decision.reason, CircuitRefreshReason::Healthy);
    }

    #[test]
    fn aged_circuit_uses_observation_elapsed_time() {
        let decision = TorCircuitRefreshPlanner::default().assess(
            &CircuitTelemetry {
                observed_at_millis: NOW - 2_000,
                circuit_age_millis: 599_000,
                ..telemetry()
            },
            NOW,
        );
        assert!(decision.should_refresh);
        assert_eq!(decision.reason, CircuitRefreshReason::CircuitTooOld);
        assert_eq!(decision.estimated_circuit_age_millis, Some(601_000));
    }

    #[test]
    fn latency_and_repeated_failures_can_trigger_refresh() {
        let slow = TorCircuitRefreshPlanner::default().assess(
            &CircuitTelemetry {
                latency_millis: Some(5_000),
                ..telemetry()
            },
            NOW,
        );
        assert_eq!(slow.reason, CircuitRefreshReason::LatencyHigh);
        assert!(slow.should_refresh);

        let failures = TorCircuitRefreshPlanner::default().assess(
            &CircuitTelemetry {
                recent_stream_failures: 3,
                ..telemetry()
            },
            NOW,
        );
        assert_eq!(
            failures.reason,
            CircuitRefreshReason::RepeatedStreamFailures
        );
        assert!(failures.should_refresh);
    }

    #[test]
    fn network_change_and_circuit_failure_bypass_cooldown() {
        let planner = TorCircuitRefreshPlanner::default();
        let network = planner.assess(
            &CircuitTelemetry {
                last_refresh_at_millis: Some(NOW - 1_000),
                network_changed: true,
                ..telemetry()
            },
            NOW,
        );
        assert!(network.should_refresh);
        assert_eq!(network.reason, CircuitRefreshReason::NetworkChanged);

        let failed = planner.assess(
            &CircuitTelemetry {
                last_refresh_at_millis: Some(NOW - 1_000),
                circuit_failed: true,
                ..telemetry()
            },
            NOW,
        );
        assert!(failed.should_refresh);
        assert_eq!(failed.reason, CircuitRefreshReason::CircuitFailed);
    }

    #[test]
    fn ordinary_triggers_respect_cooldown() {
        let decision = TorCircuitRefreshPlanner::default().assess(
            &CircuitTelemetry {
                circuit_age_millis: 600_000,
                last_refresh_at_millis: Some(NOW - 1_000),
                ..telemetry()
            },
            NOW,
        );
        assert!(!decision.should_refresh);
        assert_eq!(decision.reason, CircuitRefreshReason::Cooldown);
    }

    #[test]
    fn risk_session_requests_refresh_but_cannot_cause_a_storm() {
        let decision = TorCircuitRefreshPlanner::default().assess(
            &CircuitTelemetry {
                last_refresh_at_millis: Some(NOW - 1_000),
                high_risk_session_started: true,
                ..telemetry()
            },
            NOW,
        );
        assert!(!decision.should_refresh);
        assert_eq!(decision.reason, CircuitRefreshReason::Cooldown);
    }

    #[test]
    fn stale_or_future_observations_are_not_used() {
        let planner = TorCircuitRefreshPlanner::default();
        let stale = planner.assess(
            &CircuitTelemetry {
                observed_at_millis: NOW
                    - TorCircuitRefreshPlanner::DEFAULT_MAXIMUM_OBSERVATION_AGE_MILLIS
                    - 1,
                ..telemetry()
            },
            NOW,
        );
        assert!(!stale.should_refresh);
        assert_eq!(stale.reason, CircuitRefreshReason::StaleObservation);

        let future = planner.assess(
            &CircuitTelemetry {
                observed_at_millis: NOW + 1,
                ..telemetry()
            },
            NOW,
        );
        assert!(!future.should_refresh);
        assert_eq!(future.reason, CircuitRefreshReason::FutureObservation);

        let future_refresh = planner.assess(
            &CircuitTelemetry {
                last_refresh_at_millis: Some(NOW + 1),
                ..telemetry()
            },
            NOW,
        );
        assert!(!future_refresh.should_refresh);
        assert_eq!(
            future_refresh.reason,
            CircuitRefreshReason::FutureRefreshTimestamp
        );
    }

    #[test]
    fn invalid_configuration_is_rejected() {
        assert!(TorCircuitRefreshPlanner::new(0, 5_000, 3, 60_000, 10_000).is_none());
        assert!(TorCircuitRefreshPlanner::new(600_000, 0, 3, 60_000, 10_000).is_none());
        assert!(TorCircuitRefreshPlanner::new(600_000, 5_000, 0, 60_000, 10_000).is_none());
        assert!(TorCircuitRefreshPlanner::new(600_000, 5_000, 3, 0, 10_000).is_some());
        assert!(TorCircuitRefreshPlanner::new(600_000, 5_000, 3, 60_000, 0).is_none());
    }
}
