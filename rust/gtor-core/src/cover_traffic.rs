//! Pure cover-traffic budget policy mirrored from the Kotlin layer.
//!
//! This module emits decisions only: it never generates packets, selects destinations, or
//! enables itself. Traffic can only be recommended when an upstream caller supplies explicit
//! opt-in and confirms a user-controlled target. Actual generation and routing remain a
//! separate, reviewed integration and must not send unsolicited noise to third parties.

/// Assessed threat level supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverTrafficThreatLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Network transport type supplied by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverTrafficTransport {
    Wifi,
    Cellular,
    Ethernet,
    Unknown,
}

/// Recommended cover-traffic rate. `Off` always means no cover traffic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverTrafficRate {
    Off,
    Low,
    Standard,
}

/// Reason attached to every policy decision (including `Off`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoverTrafficDecisionReason {
    UserDisabled,
    TargetNotUserControlled,
    NetworkUnsupported,
    WifiOnlyPolicy,
    BatteryUnknown,
    LowBattery,
    RiskTooLow,
    CellularRequiresCriticalRisk,
    BudgetExhausted,
    StandardWifiBudget,
    LowWifiBudget,
    CriticalCellularBudget,
}

/// Inputs for one cover-traffic policy assessment.
///
/// Use [`CoverTrafficPolicyInputs::new`] to enforce the same `0..=100` battery bound as the
/// Kotlin `init` block. Budgets are unsigned, so negative values are not representable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverTrafficPolicyInputs {
    pub enabled: bool,
    pub target_is_user_controlled: bool,
    pub threat_level: CoverTrafficThreatLevel,
    pub transport: CoverTrafficTransport,
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub wifi_only: bool,
    pub cover_traffic_used_today_mb: u64,
    pub daily_cover_traffic_budget_mb: u64,
    pub charging_reading_available: bool,
}

impl CoverTrafficPolicyInputs {
    /// Returns `None` when `battery_percent` is outside `0..=100`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        enabled: bool,
        target_is_user_controlled: bool,
        threat_level: CoverTrafficThreatLevel,
        transport: CoverTrafficTransport,
        battery_percent: Option<u8>,
        charging: bool,
        wifi_only: bool,
        cover_traffic_used_today_mb: u64,
        daily_cover_traffic_budget_mb: u64,
        charging_reading_available: bool,
    ) -> Option<Self> {
        if let Some(battery) = battery_percent {
            if battery > 100 {
                return None;
            }
        }
        Some(Self {
            enabled,
            target_is_user_controlled,
            threat_level,
            transport,
            battery_percent,
            charging,
            wifi_only,
            cover_traffic_used_today_mb,
            daily_cover_traffic_budget_mb,
            charging_reading_available,
        })
    }
}

/// Policy decision returned by the planner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverTrafficPolicyDecision {
    pub rate: CoverTrafficRate,
    pub reason: CoverTrafficDecisionReason,
    pub remaining_budget_mb: u64,
    pub maximum_session_budget_mb: u64,
    pub only_user_controlled_targets: bool,
}

impl CoverTrafficPolicyDecision {
    pub fn enabled(&self) -> bool {
        self.rate != CoverTrafficRate::Off
    }
}

/// Conservative cover-traffic budget decision.
///
/// Mirrors the Kotlin `CoverTrafficPolicyPlanner` decision table exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoverTrafficPolicyPlanner {
    standard_wifi_session_cap_mb: u64,
    low_wifi_session_cap_mb: u64,
    critical_cellular_session_cap_mb: u64,
    standard_battery_threshold_percent: u8,
    low_battery_threshold_percent: u8,
    critical_cellular_battery_threshold_percent: u8,
}

impl Default for CoverTrafficPolicyPlanner {
    fn default() -> Self {
        Self {
            standard_wifi_session_cap_mb: DEFAULT_STANDARD_WIFI_SESSION_CAP_MB,
            low_wifi_session_cap_mb: DEFAULT_LOW_WIFI_SESSION_CAP_MB,
            critical_cellular_session_cap_mb: DEFAULT_CRITICAL_CELLULAR_SESSION_CAP_MB,
            standard_battery_threshold_percent: DEFAULT_STANDARD_BATTERY_THRESHOLD_PERCENT,
            low_battery_threshold_percent: DEFAULT_LOW_BATTERY_THRESHOLD_PERCENT,
            critical_cellular_battery_threshold_percent:
                DEFAULT_CRITICAL_CELLULAR_BATTERY_THRESHOLD_PERCENT,
        }
    }
}

pub const DEFAULT_STANDARD_WIFI_SESSION_CAP_MB: u64 = 20;
pub const DEFAULT_LOW_WIFI_SESSION_CAP_MB: u64 = 3;
pub const DEFAULT_CRITICAL_CELLULAR_SESSION_CAP_MB: u64 = 2;
pub const DEFAULT_LOW_BATTERY_THRESHOLD_PERCENT: u8 = 20;
pub const DEFAULT_STANDARD_BATTERY_THRESHOLD_PERCENT: u8 = 40;
pub const DEFAULT_CRITICAL_CELLULAR_BATTERY_THRESHOLD_PERCENT: u8 = 50;

impl CoverTrafficPolicyPlanner {
    /// Builds a planner with custom caps and thresholds.
    ///
    /// Returns `None` when a cap is zero or thresholds are out of range, matching the Kotlin
    /// constructor's `require` checks.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        standard_wifi_session_cap_mb: u64,
        low_wifi_session_cap_mb: u64,
        critical_cellular_session_cap_mb: u64,
        standard_battery_threshold_percent: u8,
        low_battery_threshold_percent: u8,
        critical_cellular_battery_threshold_percent: u8,
    ) -> Option<Self> {
        if standard_wifi_session_cap_mb == 0
            || low_wifi_session_cap_mb == 0
            || critical_cellular_session_cap_mb == 0
        {
            return None;
        }
        if low_battery_threshold_percent > 100
            || standard_battery_threshold_percent > 100
            || critical_cellular_battery_threshold_percent > 100
        {
            return None;
        }
        if standard_battery_threshold_percent < low_battery_threshold_percent
            || critical_cellular_battery_threshold_percent < low_battery_threshold_percent
        {
            return None;
        }
        Some(Self {
            standard_wifi_session_cap_mb,
            low_wifi_session_cap_mb,
            critical_cellular_session_cap_mb,
            standard_battery_threshold_percent,
            low_battery_threshold_percent,
            critical_cellular_battery_threshold_percent,
        })
    }

    pub fn assess(&self, inputs: &CoverTrafficPolicyInputs) -> CoverTrafficPolicyDecision {
        let remaining = inputs
            .daily_cover_traffic_budget_mb
            .saturating_sub(inputs.cover_traffic_used_today_mb);
        let off = |reason: CoverTrafficDecisionReason| CoverTrafficPolicyDecision {
            rate: CoverTrafficRate::Off,
            reason,
            remaining_budget_mb: remaining,
            maximum_session_budget_mb: 0,
            only_user_controlled_targets: true,
        };

        if !inputs.enabled {
            return off(CoverTrafficDecisionReason::UserDisabled);
        }
        if !inputs.target_is_user_controlled {
            return off(CoverTrafficDecisionReason::TargetNotUserControlled);
        }
        if matches!(
            inputs.transport,
            CoverTrafficTransport::Unknown | CoverTrafficTransport::Ethernet
        ) {
            return off(CoverTrafficDecisionReason::NetworkUnsupported);
        }
        if inputs.wifi_only && inputs.transport != CoverTrafficTransport::Wifi {
            return off(CoverTrafficDecisionReason::WifiOnlyPolicy);
        }
        if remaining == 0 {
            return off(CoverTrafficDecisionReason::BudgetExhausted);
        }
        let battery = match inputs.battery_percent {
            Some(battery) => battery,
            None => return off(CoverTrafficDecisionReason::BatteryUnknown),
        };
        let charging_boost_available = inputs.charging_reading_available && inputs.charging;
        if !charging_boost_available && battery < self.low_battery_threshold_percent {
            return off(CoverTrafficDecisionReason::LowBattery);
        }
        if matches!(
            inputs.threat_level,
            CoverTrafficThreatLevel::Low | CoverTrafficThreatLevel::Medium
        ) {
            return off(CoverTrafficDecisionReason::RiskTooLow);
        }

        if inputs.transport == CoverTrafficTransport::Wifi {
            let standard =
                charging_boost_available || battery >= self.standard_battery_threshold_percent;
            let cap = if standard {
                self.standard_wifi_session_cap_mb
            } else {
                self.low_wifi_session_cap_mb
            };
            return CoverTrafficPolicyDecision {
                rate: if standard {
                    CoverTrafficRate::Standard
                } else {
                    CoverTrafficRate::Low
                },
                reason: if standard {
                    CoverTrafficDecisionReason::StandardWifiBudget
                } else {
                    CoverTrafficDecisionReason::LowWifiBudget
                },
                remaining_budget_mb: remaining,
                maximum_session_budget_mb: cap.min(remaining),
                only_user_controlled_targets: true,
            };
        }

        // Cellular use is only eligible when the caller explicitly disables Wi-Fi-only mode,
        // threat is critical, and the power budget is healthy. It remains tightly capped.
        if inputs.threat_level != CoverTrafficThreatLevel::Critical {
            return off(CoverTrafficDecisionReason::CellularRequiresCriticalRisk);
        }
        if !charging_boost_available && battery < self.critical_cellular_battery_threshold_percent {
            return off(CoverTrafficDecisionReason::LowBattery);
        }
        CoverTrafficPolicyDecision {
            rate: CoverTrafficRate::Low,
            reason: CoverTrafficDecisionReason::CriticalCellularBudget,
            remaining_budget_mb: remaining,
            maximum_session_budget_mb: self.critical_cellular_session_cap_mb.min(remaining),
            only_user_controlled_targets: true,
        }
    }
}

/// Deterministic seeded interval schedule for opt-in cover traffic.
///
/// The schedule only emits recommended gaps between cover-traffic
/// opportunities; it never sends traffic and has no default-on path. A
/// caller must still apply [`CoverTrafficPolicyPlanner`] and explicit user
/// opt-in. Intervals are uniformly sampled in `min_interval_millis..
/// =max_interval_millis` from a splitmix64 stream seeded by the caller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverTrafficIntervalSchedule {
    min_interval_millis: u64,
    max_interval_millis: u64,
    rng: crate::jitter::Rng,
    emitted: u64,
}

impl CoverTrafficIntervalSchedule {
    /// Builds a schedule. Returns `None` when `min_interval_millis` is zero
    /// or `max_interval_millis` is below `min_interval_millis`.
    pub fn new(min_interval_millis: u64, max_interval_millis: u64, seed: u64) -> Option<Self> {
        if min_interval_millis == 0 || max_interval_millis < min_interval_millis {
            return None;
        }
        Some(Self {
            min_interval_millis,
            max_interval_millis,
            rng: crate::jitter::Rng::new(seed),
            emitted: 0,
        })
    }

    /// The inclusive interval bounds in milliseconds.
    pub fn bounds(&self) -> (u64, u64) {
        (self.min_interval_millis, self.max_interval_millis)
    }

    /// The number of intervals emitted so far.
    pub fn emitted(&self) -> u64 {
        self.emitted
    }

    /// Emits the next interval in milliseconds, always within the bounds.
    pub fn next_interval_millis(&mut self) -> u64 {
        self.emitted += 1;
        self.rng
            .next_in_range(self.min_interval_millis, self.max_interval_millis)
    }

    /// Resets the schedule to a new seed and zero emitted intervals.
    pub fn reset(&mut self, seed: u64) {
        self.rng = crate::jitter::Rng::new(seed);
        self.emitted = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct InputOverrides {
        enabled: bool,
        owned_target: bool,
        threat: CoverTrafficThreatLevel,
        transport: CoverTrafficTransport,
        battery: Option<u8>,
        charging: bool,
        charging_known: bool,
        wifi_only: bool,
        used: u64,
        budget: u64,
    }

    impl Default for InputOverrides {
        fn default() -> Self {
            Self {
                enabled: true,
                owned_target: true,
                threat: CoverTrafficThreatLevel::High,
                transport: CoverTrafficTransport::Wifi,
                battery: Some(80),
                charging: false,
                charging_known: false,
                wifi_only: true,
                used: 0,
                budget: 300,
            }
        }
    }

    fn input(overrides: InputOverrides) -> CoverTrafficPolicyInputs {
        CoverTrafficPolicyInputs::new(
            overrides.enabled,
            overrides.owned_target,
            overrides.threat,
            overrides.transport,
            overrides.battery,
            overrides.charging,
            overrides.wifi_only,
            overrides.used,
            overrides.budget,
            overrides.charging_known,
        )
        .expect("valid inputs")
    }

    fn assess(overrides: InputOverrides) -> CoverTrafficPolicyDecision {
        CoverTrafficPolicyPlanner::default().assess(&input(overrides))
    }

    #[test]
    fn requires_explicit_enable_and_user_controlled_target() {
        assert_eq!(
            assess(InputOverrides {
                enabled: false,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::UserDisabled
        );
        let external = assess(InputOverrides {
            owned_target: false,
            ..Default::default()
        });
        assert!(!external.enabled());
        assert_eq!(
            external.reason,
            CoverTrafficDecisionReason::TargetNotUserControlled
        );
        assert!(external.only_user_controlled_targets);
    }

    #[test]
    fn only_high_risk_or_critical_scenarios_may_use_cover_traffic() {
        assert_eq!(
            assess(InputOverrides {
                threat: CoverTrafficThreatLevel::Low,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::RiskTooLow
        );
        assert_eq!(
            assess(InputOverrides {
                threat: CoverTrafficThreatLevel::Medium,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::RiskTooLow
        );
    }

    #[test]
    fn healthy_wifi_uses_bounded_standard_budget() {
        let decision = assess(InputOverrides {
            used: 295,
            budget: 300,
            ..Default::default()
        });
        assert!(decision.enabled());
        assert_eq!(decision.rate, CoverTrafficRate::Standard);
        assert_eq!(decision.remaining_budget_mb, 5);
        assert_eq!(decision.maximum_session_budget_mb, 5);
    }

    #[test]
    fn intermediate_battery_uses_small_wifi_budget() {
        let decision = assess(InputOverrides {
            battery: Some(25),
            ..Default::default()
        });
        assert_eq!(decision.rate, CoverTrafficRate::Low);
        assert_eq!(decision.reason, CoverTrafficDecisionReason::LowWifiBudget);
        assert_eq!(decision.maximum_session_budget_mb, 3);
    }

    #[test]
    fn low_or_unknown_battery_fails_closed_unless_charging() {
        assert_eq!(
            assess(InputOverrides {
                battery: Some(10),
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::LowBattery
        );
        assert_eq!(
            assess(InputOverrides {
                battery: None,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::BatteryUnknown
        );
        assert_eq!(
            assess(InputOverrides {
                battery: Some(10),
                charging: true,
                charging_known: true,
                ..Default::default()
            })
            .rate,
            CoverTrafficRate::Standard
        );
    }

    #[test]
    fn unknown_charging_state_cannot_elevate_the_budget() {
        let wifi = assess(InputOverrides {
            battery: Some(25),
            charging: true,
            charging_known: false,
            ..Default::default()
        });
        assert_eq!(wifi.rate, CoverTrafficRate::Low);
        assert_eq!(wifi.reason, CoverTrafficDecisionReason::LowWifiBudget);

        let critically_low = assess(InputOverrides {
            battery: Some(10),
            charging: true,
            charging_known: false,
            ..Default::default()
        });
        assert_eq!(critically_low.rate, CoverTrafficRate::Off);
        assert_eq!(
            critically_low.reason,
            CoverTrafficDecisionReason::LowBattery
        );

        let cellular = assess(InputOverrides {
            threat: CoverTrafficThreatLevel::Critical,
            transport: CoverTrafficTransport::Cellular,
            wifi_only: false,
            battery: Some(45),
            charging: true,
            charging_known: false,
            ..Default::default()
        });
        assert_eq!(cellular.rate, CoverTrafficRate::Off);
        assert_eq!(cellular.reason, CoverTrafficDecisionReason::LowBattery);
    }

    #[test]
    fn cellular_use_requires_explicit_policy_critical_risk_and_power_budget() {
        assert_eq!(
            assess(InputOverrides {
                transport: CoverTrafficTransport::Cellular,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::WifiOnlyPolicy
        );
        assert_eq!(
            assess(InputOverrides {
                threat: CoverTrafficThreatLevel::High,
                transport: CoverTrafficTransport::Cellular,
                wifi_only: false,
                battery: Some(75),
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::CellularRequiresCriticalRisk
        );
        let decision = assess(InputOverrides {
            threat: CoverTrafficThreatLevel::Critical,
            transport: CoverTrafficTransport::Cellular,
            wifi_only: false,
            battery: Some(75),
            ..Default::default()
        });
        assert_eq!(decision.rate, CoverTrafficRate::Low);
        assert_eq!(
            decision.reason,
            CoverTrafficDecisionReason::CriticalCellularBudget
        );
        assert_eq!(decision.maximum_session_budget_mb, 2);
    }

    #[test]
    fn unsupported_network_and_exhausted_budget_stay_off() {
        assert_eq!(
            assess(InputOverrides {
                transport: CoverTrafficTransport::Unknown,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::NetworkUnsupported
        );
        assert_eq!(
            assess(InputOverrides {
                used: 300,
                budget: 300,
                ..Default::default()
            })
            .reason,
            CoverTrafficDecisionReason::BudgetExhausted
        );
    }

    #[test]
    fn invalid_inputs_and_thresholds_are_rejected() {
        assert!(CoverTrafficPolicyInputs::new(
            true,
            true,
            CoverTrafficThreatLevel::High,
            CoverTrafficTransport::Wifi,
            Some(101),
            false,
            true,
            0,
            10,
            false
        )
        .is_none());
        assert!(CoverTrafficPolicyPlanner::new(20, 0, 2, 40, 20, 50).is_none());
        assert!(CoverTrafficPolicyPlanner::new(20, 3, 2, 10, 20, 50).is_none());
        assert!(CoverTrafficPolicyPlanner::new(20, 3, 2, 40, 20, 10).is_none());
    }

    #[test]
    fn pinned_to_kotlin_planner_vectors() {
        // Pinned cross-language vectors: CoverTrafficPolicyPlannerTest uses the same inputs
        // and expected outcomes.
        let planner = CoverTrafficPolicyPlanner::default();
        let standard = planner.assess(&input(InputOverrides {
            used: 295,
            budget: 300,
            ..Default::default()
        }));
        assert_eq!(standard.rate, CoverTrafficRate::Standard);
        assert_eq!(
            standard.reason,
            CoverTrafficDecisionReason::StandardWifiBudget
        );
        assert_eq!(standard.maximum_session_budget_mb, 5);

        let critical_cellular = planner.assess(&input(InputOverrides {
            threat: CoverTrafficThreatLevel::Critical,
            transport: CoverTrafficTransport::Cellular,
            wifi_only: false,
            battery: Some(75),
            ..Default::default()
        }));
        assert_eq!(critical_cellular.rate, CoverTrafficRate::Low);
        assert_eq!(
            critical_cellular.reason,
            CoverTrafficDecisionReason::CriticalCellularBudget
        );
        assert_eq!(critical_cellular.maximum_session_budget_mb, 2);

        let exhausted = planner.assess(&input(InputOverrides {
            used: 300,
            budget: 300,
            ..Default::default()
        }));
        assert_eq!(exhausted.rate, CoverTrafficRate::Off);
        assert_eq!(
            exhausted.reason,
            CoverTrafficDecisionReason::BudgetExhausted
        );
        assert_eq!(exhausted.remaining_budget_mb, 0);
    }

    #[test]
    fn interval_schedule_rejects_invalid_bounds() {
        assert!(CoverTrafficIntervalSchedule::new(0, 10, 1).is_none());
        assert!(CoverTrafficIntervalSchedule::new(10, 9, 1).is_none());
        assert!(CoverTrafficIntervalSchedule::new(10, 10, 1).is_some());
    }

    #[test]
    fn interval_schedule_emits_bounded_deterministic_intervals() {
        let mut a = CoverTrafficIntervalSchedule::new(50, 250, 99).expect("schedule");
        let mut b = CoverTrafficIntervalSchedule::new(50, 250, 99).expect("schedule");
        assert_eq!(a.bounds(), (50, 250));
        let mut saw_non_min = false;
        for index in 1..=64 {
            let value = a.next_interval_millis();
            assert!((50..=250).contains(&value));
            assert_eq!(value, b.next_interval_millis());
            assert_eq!(a.emitted(), index);
            saw_non_min |= value > 50;
        }
        assert!(saw_non_min);
        assert_eq!(a, b);
    }

    #[test]
    fn interval_schedule_reset_replays_the_seeded_stream() {
        let mut schedule = CoverTrafficIntervalSchedule::new(10, 100, 5).expect("schedule");
        let first: Vec<u64> = (0..8).map(|_| schedule.next_interval_millis()).collect();
        schedule.reset(5);
        let replayed: Vec<u64> = (0..8).map(|_| schedule.next_interval_millis()).collect();
        assert_eq!(first, replayed);
        schedule.reset(6);
        let other: Vec<u64> = (0..8).map(|_| schedule.next_interval_millis()).collect();
        assert_ne!(first, other);
    }
}
