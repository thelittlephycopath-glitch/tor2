//! Conservative, platform-independent classification of network trust.
//!
//! Mirrors the Kotlin `NetworkTrustClassifier`: a network is `Trusted` only when the evidence
//! is fresh, internet validation succeeded, and the user explicitly trusted it. `Hostile` means
//! a fresh security-interference indicator was supplied; it is a warning classification, not
//! proof of malicious intent. Stale or future-dated evidence is `Unknown`.
//!
//! This module consumes caller-supplied evidence only. It does not inspect networks, probe
//! endpoints, change routes, or authorize traffic release.

/// Coarse network trust classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkTrust {
    Trusted,
    Unknown,
    Public,
    Hostile,
}

/// Caller-supplied network observations.
///
/// Timestamps are unsigned, so negative values are not representable; the Kotlin validation is
/// enforced by the type. Use [`NetworkTrustEvidence::new`] to construct a value with all fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkTrustEvidence {
    pub observed_at_elapsed_realtime_millis: u64,
    pub internet_validated: bool,
    pub explicitly_trusted_by_user: bool,
    pub known_public_network: bool,
    pub captive_portal_detected: bool,
    pub dns_hijack_suspected: bool,
    pub tls_interception_suspected: bool,
    /// Generation of the observed network path; `None` is not authoritative to the coordinator.
    pub session_generation: Option<u64>,
}

impl NetworkTrustEvidence {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        observed_at_elapsed_realtime_millis: u64,
        internet_validated: bool,
        explicitly_trusted_by_user: bool,
        known_public_network: bool,
        captive_portal_detected: bool,
        dns_hijack_suspected: bool,
        tls_interception_suspected: bool,
        session_generation: Option<u64>,
    ) -> Self {
        Self {
            observed_at_elapsed_realtime_millis,
            internet_validated,
            explicitly_trusted_by_user,
            known_public_network,
            captive_portal_detected,
            dns_hijack_suspected,
            tls_interception_suspected,
            session_generation,
        }
    }
}

/// Conservatively classifies fresh evidence; stale or future-dated evidence is `Unknown`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkTrustClassifier {
    max_evidence_age_millis: u64,
}

impl Default for NetworkTrustClassifier {
    fn default() -> Self {
        Self {
            max_evidence_age_millis: Self::DEFAULT_MAX_EVIDENCE_AGE_MILLIS,
        }
    }
}

impl NetworkTrustClassifier {
    pub const DEFAULT_MAX_EVIDENCE_AGE_MILLIS: u64 = 30_000;

    /// Returns `None` when the maximum evidence age is zero.
    pub fn new(max_evidence_age_millis: u64) -> Option<Self> {
        if max_evidence_age_millis == 0 {
            return None;
        }
        Some(Self {
            max_evidence_age_millis,
        })
    }

    pub fn max_evidence_age_millis(&self) -> u64 {
        self.max_evidence_age_millis
    }

    pub fn classify(&self, evidence: &NetworkTrustEvidence, now_millis: u64) -> NetworkTrust {
        let observed_at = evidence.observed_at_elapsed_realtime_millis;
        if observed_at > now_millis || now_millis - observed_at > self.max_evidence_age_millis {
            return NetworkTrust::Unknown;
        }

        if evidence.dns_hijack_suspected || evidence.tls_interception_suspected {
            NetworkTrust::Hostile
        } else if evidence.captive_portal_detected || !evidence.internet_validated {
            NetworkTrust::Unknown
        } else if evidence.known_public_network {
            NetworkTrust::Public
        } else if evidence.explicitly_trusted_by_user {
            NetworkTrust::Trusted
        } else {
            NetworkTrust::Unknown
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000;

    fn evidence(
        internet_validated: bool,
        explicitly_trusted_by_user: bool,
        known_public_network: bool,
        captive_portal_detected: bool,
        dns_hijack_suspected: bool,
        tls_interception_suspected: bool,
        observed_at: u64,
    ) -> NetworkTrustEvidence {
        NetworkTrustEvidence::new(
            observed_at,
            internet_validated,
            explicitly_trusted_by_user,
            known_public_network,
            captive_portal_detected,
            dns_hijack_suspected,
            tls_interception_suspected,
            None,
        )
    }

    fn classify(evidence: NetworkTrustEvidence) -> NetworkTrust {
        NetworkTrustClassifier::default().classify(&evidence, NOW)
    }

    #[test]
    fn requires_explicit_trust_and_validated_internet_for_trusted_classification() {
        assert_eq!(
            classify(evidence(true, true, false, false, false, false, NOW)),
            NetworkTrust::Trusted
        );
        assert_eq!(
            classify(evidence(true, false, false, false, false, false, NOW)),
            NetworkTrust::Unknown
        );
        assert_eq!(
            classify(evidence(false, true, false, false, false, false, NOW)),
            NetworkTrust::Unknown
        );
    }

    #[test]
    fn known_public_network_uses_stricter_classification_even_when_user_trusts_it() {
        assert_eq!(
            classify(evidence(true, true, true, false, false, false, NOW)),
            NetworkTrust::Public
        );
    }

    #[test]
    fn captive_portal_does_not_qualify_as_trusted_or_public_evidence() {
        assert_eq!(
            classify(evidence(true, true, false, true, false, false, NOW)),
            NetworkTrust::Unknown
        );
    }

    #[test]
    fn fresh_security_interference_indicators_take_priority() {
        assert_eq!(
            classify(evidence(true, true, false, false, true, false, NOW)),
            NetworkTrust::Hostile
        );
        assert_eq!(
            classify(evidence(true, true, false, true, false, true, NOW)),
            NetworkTrust::Hostile
        );
    }

    #[test]
    fn stale_evidence_is_unknown_rather_than_trusted_or_hostile() {
        let evidence = evidence(true, true, false, false, true, false, NOW);
        assert_eq!(
            NetworkTrustClassifier::default().classify(
                &evidence,
                NOW + NetworkTrustClassifier::DEFAULT_MAX_EVIDENCE_AGE_MILLIS + 1
            ),
            NetworkTrust::Unknown
        );
    }

    #[test]
    fn future_dated_evidence_is_unknown() {
        assert_eq!(
            classify(evidence(true, true, false, false, false, false, NOW + 1)),
            NetworkTrust::Unknown
        );
    }

    #[test]
    fn evidence_at_maximum_age_boundary_is_accepted() {
        let max_age = 100;
        let boundary_classifier = NetworkTrustClassifier::new(max_age).expect("positive max age");
        let evidence = evidence(true, true, false, false, false, false, NOW - max_age);
        assert_eq!(
            boundary_classifier.classify(&evidence, NOW),
            NetworkTrust::Trusted
        );
    }

    #[test]
    fn rejects_zero_age_configuration() {
        assert!(NetworkTrustClassifier::new(0).is_none());
    }

    #[test]
    fn pinned_to_kotlin_classifier_vectors() {
        // Pinned cross-language vectors: NetworkTrustClassifierTest uses the same inputs and
        // expected outcomes.
        let classifier = NetworkTrustClassifier::default();
        assert_eq!(
            classifier.classify(&evidence(true, true, true, false, false, false, NOW), NOW),
            NetworkTrust::Public
        );
        assert_eq!(
            classifier.classify(&evidence(true, true, false, true, false, true, NOW), NOW),
            NetworkTrust::Hostile
        );
        assert_eq!(
            classifier.classify(&evidence(true, true, false, false, false, false, NOW), NOW),
            NetworkTrust::Trusted
        );
    }
}
