//! Circuit selection policy model.
//!
//! This records which circuit policy is selected and whether it is explicitly enforced.
//! Only `Reuse` is the default; the others are opt-in.

/// The circuit policies supported by the in-repo service layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CircuitPolicy {
    Reuse,
    NewCircuit,
    Refresh,
}

/// A circuit policy selection: the policy and whether it is explicitly enforced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CircuitPolicySelection {
    pub policy: CircuitPolicy,
    pub force: bool,
}

impl CircuitPolicySelection {
    /// The default selection: `Reuse`, not explicitly forced.
    pub fn default_selection() -> Self {
        Self {
            policy: CircuitPolicy::Reuse,
            force: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_selection_is_reuse_and_not_forced() {
        let selection = CircuitPolicySelection::default_selection();
        assert_eq!(selection.policy, CircuitPolicy::Reuse);
        assert!(!selection.force);
    }

    #[test]
    fn new_circuit_can_be_explicitly_forced() {
        let selection = CircuitPolicySelection {
            policy: CircuitPolicy::NewCircuit,
            force: true,
        };
        assert_eq!(selection.policy, CircuitPolicy::NewCircuit);
        assert!(selection.force);
    }

    #[test]
    fn refresh_can_be_explicitly_forced() {
        let selection = CircuitPolicySelection {
            policy: CircuitPolicy::Refresh,
            force: true,
        };
        assert_eq!(selection.policy, CircuitPolicy::Refresh);
        assert!(selection.force);
    }
}
