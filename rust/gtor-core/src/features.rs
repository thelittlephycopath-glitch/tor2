//! Premium feature policy models (pure, no I/O).
//!
//! These models describe *decisions* and *redacted/reportable state* for premium VPN features.
//! They do not open sockets, change routes, or touch Android APIs. Callers (Kotlin/JNI) own
//! enforcement and any platform effects.

/// Censorship / connection preset. "Stealth" means prefer transports that resist blocking;
/// it does not claim invisibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StealthProfile {
    /// Try the most compatible path first; fall back safely.
    Auto,
    /// Prefer the most censorship-resistant path available.
    MaxStealth,
    /// Prefer stable/bootstrap-friendly path over aggressive obfuscation.
    Stable,
}

impl StealthProfile {
    /// Lowercase wire label matching Kotlin `StealthProfile.name.lowercase()`.
    pub fn label(self) -> &'static str {
        match self {
            StealthProfile::Auto => "auto",
            StealthProfile::MaxStealth => "max_stealth",
            StealthProfile::Stable => "stable",
        }
    }
}

/// Preferred transport order for a profile. Actual availability is enforced by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportKind {
    Direct,
    Snowflake,
    Obfs4,
    WebTunnel,
}

impl StealthProfile {
    pub fn transport_order(self) -> &'static [TransportKind] {
        match self {
            StealthProfile::Auto => &[
                TransportKind::Direct,
                TransportKind::Snowflake,
                TransportKind::Obfs4,
                TransportKind::WebTunnel,
            ],
            StealthProfile::MaxStealth => &[
                TransportKind::WebTunnel,
                TransportKind::Snowflake,
                TransportKind::Obfs4,
                TransportKind::Direct,
            ],
            StealthProfile::Stable => &[
                TransportKind::Direct,
                TransportKind::Obfs4,
                TransportKind::Snowflake,
                TransportKind::WebTunnel,
            ],
        }
    }
}

/// Circuit isolation preference requested by the user.
///
/// NOTE: actual per-app/per-request circuit creation depends on the Tor/Onionmasq backend.
/// This model records intent; callers must not claim enforcement unless the backend confirms it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsolationPreference {
    /// Default backend behavior.
    Default,
    /// Prefer a distinct circuit per app (stream isolation by app identity).
    PerApp,
    /// Prefer aggressive isolation for new requests/streams where backend supports it.
    /// This is the strongest requested mode and may hurt performance.
    PerRequestPreferred,
}

impl IsolationPreference {
    pub fn label(self) -> &'static str {
        match self {
            IsolationPreference::Default => "default",
            IsolationPreference::PerApp => "per-app",
            IsolationPreference::PerRequestPreferred => "per-request-preferred",
        }
    }
    pub fn is_aggressive(self) -> bool {
        matches!(self, IsolationPreference::PerRequestPreferred)
    }
}

/// Bootstrap/health timeline state (redacted, safe to display).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthState {
    Idle,
    Starting,
    Bootstrapping,
    Ready,
    Degraded,
    Recovering,
    Blocked,
}

impl HealthState {
    /// Lowercase wire label matching Kotlin `HealthState.name.lowercase()`.
    pub fn label(self) -> &'static str {
        match self {
            HealthState::Idle => "idle",
            HealthState::Starting => "starting",
            HealthState::Bootstrapping => "bootstrapping",
            HealthState::Ready => "ready",
            HealthState::Degraded => "degraded",
            HealthState::Recovering => "recovering",
            HealthState::Blocked => "blocked",
        }
    }
}

/// Lowercase wire label for an isolation scope, matching Kotlin
/// `IsolationScope.name.lowercase()`.
pub fn isolation_scope_label(scope: crate::isolation::IsolationScope) -> &'static str {
    match scope {
        crate::isolation::IsolationScope::Shared => "shared",
        crate::isolation::IsolationScope::PerApp => "per_app",
        crate::isolation::IsolationScope::PerAppRequestClass => "per_app_request_class",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub state: HealthState,
    pub attempt: u32,
    pub last_error_class: Option<String>,
}

impl HealthSnapshot {
    pub fn new(state: HealthState, attempt: u32, last_error_class: Option<String>) -> Self {
        Self {
            state,
            attempt,
            last_error_class: last_error_class.map(|s| redact_error_class(&s)),
        }
    }
}

/// Redact an error string to a coarse class (no raw endpoints/paths/secrets).
pub fn redact_error_class(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    let class = if lower.contains("timeout") {
        "timeout"
    } else if lower.contains("dns") {
        "dns"
    } else if lower.contains("bridge") {
        "bridge"
    } else if lower.contains("permission") || lower.contains("denied") {
        "permission"
    } else if lower.contains("network") || lower.contains("unreachable") {
        "network"
    } else if lower.contains("bootstrap") {
        "bootstrap"
    } else if lower.is_empty() {
        "unknown"
    } else {
        "error"
    };
    class.to_string()
}

/// Panic/lockdown action plan. Pure description; caller performs effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanicPlan {
    pub stop_vpn: bool,
    pub clear_logs: bool,
    pub clear_sealed_bridge_lines: bool,
    pub disable_auto_reconnect: bool,
}

impl PanicPlan {
    pub fn safe_default() -> Self {
        Self {
            stop_vpn: true,
            clear_logs: true,
            clear_sealed_bridge_lines: false,
            disable_auto_reconnect: false,
        }
    }
}

/// Recovery v2 decision: what to do after a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryDecision {
    RetrySame { delay_ms: u64 },
    RotateTransport { delay_ms: u64 },
    GiveUp,
}

pub fn decide_recovery_v2(attempt: u32, max_attempts: u32, can_rotate: bool) -> RecoveryDecision {
    if attempt >= max_attempts {
        return RecoveryDecision::GiveUp;
    }
    let delay_ms = (1000u64.saturating_mul(2u64.saturating_pow(attempt.min(6)))).min(30_000);
    if can_rotate && attempt > 0 && attempt.is_multiple_of(2) {
        RecoveryDecision::RotateTransport { delay_ms }
    } else {
        RecoveryDecision::RetrySame { delay_ms }
    }
}

/// Redacted diagnostics summary (safe to export).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticsSummary {
    pub app_version: String,
    pub state: HealthState,
    pub isolation: crate::isolation::IsolationScope,
    pub profile: StealthProfile,
    pub last_error_class: Option<String>,
}

impl DiagnosticsSummary {
    pub fn to_redacted_json(&self) -> String {
        // Hand-rolled minimal JSON to avoid adding deps.
        let err = match &self.last_error_class {
            Some(e) => format!("\"{}\"", escape_json(e)),
            None => "null".to_string(),
        };
        format!(
            "{{\"app_version\":\"{}\",\"state\":\"{}\",\"isolation\":\"{}\",\"profile\":\"{}\",\"last_error_class\":{}}}",
            escape_json(&self.app_version),
            self.state.label(),
            isolation_scope_label(self.isolation),
            self.profile.label(),
            err
        )
    }
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stealth_profiles_are_permutations_of_every_transport() {
        let all = [
            TransportKind::Direct,
            TransportKind::Snowflake,
            TransportKind::Obfs4,
            TransportKind::WebTunnel,
        ];
        for p in [
            StealthProfile::Auto,
            StealthProfile::MaxStealth,
            StealthProfile::Stable,
        ] {
            let order = p.transport_order();
            assert_eq!(order.len(), all.len());
            for transport in all {
                assert_eq!(order.iter().filter(|t| **t == transport).count(), 1);
            }
        }
        assert_eq!(
            StealthProfile::MaxStealth.transport_order()[0],
            TransportKind::WebTunnel
        );
    }

    #[test]
    fn isolation_labels_are_stable() {
        assert_eq!(IsolationPreference::Default.label(), "default");
        assert_eq!(IsolationPreference::PerApp.label(), "per-app");
        assert_eq!(
            IsolationPreference::PerRequestPreferred.label(),
            "per-request-preferred"
        );
        assert!(IsolationPreference::PerRequestPreferred.is_aggressive());
    }

    #[test]
    fn redact_error_class_hides_raw() {
        assert_eq!(redact_error_class("Timeout at 1.2.3.4"), "timeout");
        assert_eq!(redact_error_class("BRIDGE failed"), "bridge");
        assert_eq!(redact_error_class("something else"), "error");
        assert_eq!(redact_error_class(""), "unknown");
    }

    #[test]
    fn recovery_v2_gives_up_at_limit() {
        assert_eq!(decide_recovery_v2(3, 3, true), RecoveryDecision::GiveUp);
    }

    #[test]
    fn recovery_v2_rotates_on_even_attempts() {
        assert!(matches!(
            decide_recovery_v2(2, 5, true),
            RecoveryDecision::RotateTransport { .. }
        ));
        assert!(matches!(
            decide_recovery_v2(1, 5, true),
            RecoveryDecision::RetrySame { .. }
        ));
    }

    #[test]
    fn diagnostics_json_is_redacted_and_valid_shape() {
        let s = DiagnosticsSummary {
            app_version: "1.0".into(),
            state: HealthState::Ready,
            isolation: crate::isolation::IsolationScope::PerApp,
            profile: StealthProfile::Auto,
            last_error_class: Some("timeout".into()),
        };
        let j = s.to_redacted_json();
        assert!(j.contains("\"last_error_class\":\"timeout\""));
        assert!(!j.contains("1.2.3.4"));
        // Pinned cross-language vector: DiagnosticsSummaryTest in Kotlin serializes the same
        // summary to this exact JSON string.
        assert_eq!(
            j,
            "{\"app_version\":\"1.0\",\"state\":\"ready\",\"isolation\":\"per_app\",\"profile\":\"auto\",\"last_error_class\":\"timeout\"}"
        );
    }

    #[test]
    fn diagnostics_json_uses_lowercase_wire_labels() {
        let s = DiagnosticsSummary {
            app_version: "2.0".into(),
            state: HealthState::Recovering,
            isolation: crate::isolation::IsolationScope::PerAppRequestClass,
            profile: StealthProfile::MaxStealth,
            last_error_class: None,
        };
        assert_eq!(
            s.to_redacted_json(),
            "{\"app_version\":\"2.0\",\"state\":\"recovering\",\"isolation\":\"per_app_request_class\",\"profile\":\"max_stealth\",\"last_error_class\":null}"
        );
    }

    #[test]
    fn panic_plan_default_is_safe() {
        let p = PanicPlan::safe_default();
        assert!(p.stop_vpn);
        assert!(p.clear_logs);
        assert!(!p.clear_sealed_bridge_lines);
    }
}
