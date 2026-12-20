//! Platform-independent policy primitives for the gtor community build.
//!
//! This crate is an isolated Rust reference implementation. It is not yet called by the Android
//! application and does not inspect devices, probe networks, change routes, or release traffic.
//! Android/Kotlin remains the integration layer until cross-language parity and rollback are proven.

/// Conservative classification of caller-supplied network evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum NetworkTrust {
    Trusted = 0,
    Unknown = 1,
    Public = 2,
    Hostile = 3,
}

/// Evidence supplied by a platform adapter. This type deliberately contains no SSID, BSSID,
/// hostname, IP address, package name, or free-form diagnostic field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkTrustEvidence {
    pub observed_at_elapsed_realtime_ms: u64,
    pub internet_validated: bool,
    pub explicitly_trusted_by_user: bool,
    pub known_public_network: bool,
    pub captive_portal_detected: bool,
    pub dns_hijack_suspected: bool,
    pub tls_interception_suspected: bool,
}

/// Invalid classifier configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassifierError {
    ZeroMaximumEvidenceAge,
}

/// Freshness-bounded network evidence classifier.
///
/// A network is trusted only if internet validation succeeded and the user explicitly trusted it.
/// Security-interference indicators take priority. Stale and future-dated evidence is Unknown.
/// This classifier is advisory only; it cannot verify or enforce VPN routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkTrustClassifier {
    max_evidence_age_ms: u64,
}

impl Default for NetworkTrustClassifier {
    fn default() -> Self {
        Self {
            max_evidence_age_ms: DEFAULT_MAX_EVIDENCE_AGE_MILLIS,
        }
    }
}

impl NetworkTrustClassifier {
    pub const fn new(max_evidence_age_ms: u64) -> Result<Self, ClassifierError> {
        if max_evidence_age_ms == 0 {
            return Err(ClassifierError::ZeroMaximumEvidenceAge);
        }
        Ok(Self { max_evidence_age_ms })
    }

    pub const fn max_evidence_age_ms(&self) -> u64 {
        self.max_evidence_age_ms
    }

    pub fn classify(
        &self,
        evidence: &NetworkTrustEvidence,
        now_elapsed_realtime_ms: u64,
    ) -> NetworkTrust {
        let observed = evidence.observed_at_elapsed_realtime_ms;
        if observed > now_elapsed_realtime_ms
            || now_elapsed_realtime_ms - observed > self.max_evidence_age_ms
        {
            return NetworkTrust::Unknown;
        }

        if evidence.dns_hijack_suspected || evidence.tls_interception_suspected {
            return NetworkTrust::Hostile;
        }
        if evidence.captive_portal_detected || !evidence.internet_validated {
            return NetworkTrust::Unknown;
        }
        if evidence.known_public_network {
            return NetworkTrust::Public;
        }
        if evidence.explicitly_trusted_by_user {
            return NetworkTrust::Trusted;
        }
        NetworkTrust::Unknown
    }
}

pub const DEFAULT_MAX_EVIDENCE_AGE_MILLIS: u64 = 30_000;

#[cfg(test)]
mod tests {
    use super::*;

    fn evidence(
        observed_at_elapsed_realtime_ms: u64,
        internet_validated: bool,
        explicitly_trusted_by_user: bool,
        known_public_network: bool,
        captive_portal_detected: bool,
        dns_hijack_suspected: bool,
        tls_interception_suspected: bool,
    ) -> NetworkTrustEvidence {
        NetworkTrustEvidence {
            observed_at_elapsed_realtime_ms,
            internet_validated,
            explicitly_trusted_by_user,
            known_public_network,
            captive_portal_detected,
            dns_hijack_suspected,
            tls_interception_suspected,
        }
    }

    #[test]
    fn requires_validated_internet_and_explicit_user_trust() {
        let classifier = NetworkTrustClassifier::default();
        assert_eq!(
            classifier.classify(&evidence(1_000, true, true, false, false, false, false), 1_000),
            NetworkTrust::Trusted
        );
        assert_eq!(
            classifier.classify(&evidence(1_000, true, false, false, false, false, false), 1_000),
            NetworkTrust::Unknown
        );
        assert_eq!(
            classifier.classify(&evidence(1_000, false, true, false, false, false, false), 1_000),
            NetworkTrust::Unknown
        );
    }

    #[test]
    fn known_public_network_overrides_explicit_trust() {
        let classifier = NetworkTrustClassifier::default();
        assert_eq!(
            classifier.classify(&evidence(1_000, true, true, true, false, false, false), 1_000),
            NetworkTrust::Public
        );
    }

    #[test]
    fn captive_portal_is_unknown_unless_interference_indicator_is_present() {
        let classifier = NetworkTrustClassifier::default();
        assert_eq!(
            classifier.classify(&evidence(1_000, true, true, false, true, false, false), 1_000),
            NetworkTrust::Unknown
        );
        assert_eq!(
            classifier.classify(&evidence(1_000, true, true, false, true, true, false), 1_000),
            NetworkTrust::Hostile
        );
    }

    #[test]
    fn fresh_dns_or_tls_interference_is_hostile() {
        let classifier = NetworkTrustClassifier::default();
        assert_eq!(
            classifier.classify(&evidence(1_000, true, true, false, false, true, false), 1_000),
            NetworkTrust::Hostile
        );
        assert_eq!(
            classifier.classify(&evidence(1_000, true, false, false, false, false, true), 1_000),
            NetworkTrust::Hostile
        );
    }

    #[test]
    fn stale_and_future_evidence_are_unknown() {
        let classifier = NetworkTrustClassifier::new(100).unwrap();
        let trusted = evidence(1_000, true, true, false, false, false, false);
        assert_eq!(classifier.classify(&trusted, 1_101), NetworkTrust::Unknown);
        assert_eq!(classifier.classify(&trusted, 999), NetworkTrust::Unknown);
    }

    #[test]
    fn exact_freshness_boundary_is_accepted() {
        let classifier = NetworkTrustClassifier::new(100).unwrap();
        let trusted = evidence(900, true, true, false, false, false, false);
        assert_eq!(classifier.classify(&trusted, 1_000), NetworkTrust::Trusted);
    }

    #[test]
    fn zero_freshness_window_is_rejected() {
        assert_eq!(
            NetworkTrustClassifier::new(0),
            Err(ClassifierError::ZeroMaximumEvidenceAge)
        );
    }
}
