//! Automatic service orchestration: reconciles desired selections with running services.

use crate::chain::ChainSelection;
use crate::circuit_policy::CircuitPolicySelection;
use crate::hybrid::HybridSelection;
use crate::protocol::ProtocolSelection;
use crate::service::{ServiceError, ServicePlan};
use crate::split_tunnel::SplitTunnelSelection;

/// An automatic restart policy: at most `max_attempts` automatic starts
/// of an inactive plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoRestart {
    max_attempts: u32,
}

impl AutoRestart {
    /// Creates a policy that allows no automatic starts.
    pub fn new() -> Self {
        Self { max_attempts: 0 }
    }

    /// Creates a policy that allows at most `max_attempts` automatic
    /// starts.
    pub fn with_max_attempts(max_attempts: u32) -> Self {
        Self { max_attempts }
    }

    /// The maximum number of automatic starts.
    pub fn max_attempts(&self) -> u32 {
        self.max_attempts
    }
}

impl Default for AutoRestart {
    fn default() -> Self {
        Self::new()
    }
}

/// Operation counters for a [`ServiceAutomation`].
///
/// Counters are incremented once per call to the corresponding public
/// transition method; setters also trigger a reconfigure, so
/// `reconfigures` counts every `reconfigure` call (including the ones
/// issued by setters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ServiceOperationStats {
    pub reconfigures: u64,
    pub set_protocol: u64,
    pub set_hybrid: u64,
    pub set_circuit_policy: u64,
    pub set_split_tunnel: u64,
    pub set_chain: u64,
    pub set_jitter: u64,
    pub start: u64,
    pub stop: u64,
    pub auto_start: u64,
}

/// An automatic service controller that owns a desired selection and a
/// ServicePlan, and starts/stops/reconfigures the plan automatically when the
/// desired selections change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceAutomation {
    protocols: Vec<ProtocolSelection>,
    hybrid: HybridSelection,
    circuit_policy: CircuitPolicySelection,
    split_tunnel: SplitTunnelSelection,
    chain: ChainSelection,
    jitter_seed: Option<u64>,
    rotate_jitter_seed: bool,
    plan: ServicePlan,
    active: bool,
    auto_restart: AutoRestart,
    auto_restart_attempts: u32,
    stats: ServiceOperationStats,
}

impl ServiceAutomation {
    /// Builds an inactive automation controller from the desired protocol and
    /// hybrid selections, using the default circuit policy.
    pub fn new(
        protocols: impl IntoIterator<Item = ProtocolSelection>,
        hybrid: HybridSelection,
    ) -> Self {
        let protocols: Vec<ProtocolSelection> = protocols.into_iter().collect();
        let circuit_policy = CircuitPolicySelection::default_selection();
        let plan = ServicePlan::from_selections(protocols.iter().cloned(), hybrid);
        Self {
            protocols,
            hybrid,
            circuit_policy,
            split_tunnel: SplitTunnelSelection::new(),
            chain: ChainSelection::new(),
            jitter_seed: None,
            rotate_jitter_seed: false,
            plan,
            active: false,
            auto_restart: AutoRestart::new(),
            auto_restart_attempts: 0,
            stats: ServiceOperationStats::default(),
        }
    }

    /// Builds an inactive automation controller with an explicit circuit
    /// policy applied to the plan.
    pub fn with_circuit_policy(
        protocols: impl IntoIterator<Item = ProtocolSelection>,
        hybrid: HybridSelection,
        circuit_policy: CircuitPolicySelection,
    ) -> Self {
        let protocols: Vec<ProtocolSelection> = protocols.into_iter().collect();
        let plan = ServicePlan::from_selections(protocols.iter().cloned(), hybrid)
            .with_circuit_policy(circuit_policy);
        Self {
            protocols,
            hybrid,
            circuit_policy,
            split_tunnel: SplitTunnelSelection::new(),
            chain: ChainSelection::new(),
            jitter_seed: None,
            rotate_jitter_seed: false,
            plan,
            active: false,
            auto_restart: AutoRestart::new(),
            auto_restart_attempts: 0,
            stats: ServiceOperationStats::default(),
        }
    }

    /// The current service plan.
    pub fn plan(&self) -> &ServicePlan {
        &self.plan
    }

    /// The desired protocol selections.
    pub fn protocols(&self) -> &[ProtocolSelection] {
        &self.protocols
    }

    /// The desired hybrid selection.
    pub fn hybrid_selection(&self) -> HybridSelection {
        self.hybrid
    }

    /// The circuit policy applied to the services.
    pub fn circuit_policy(&self) -> CircuitPolicySelection {
        self.circuit_policy
    }

    /// Whether the controller has started its plan.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Sets the automatic restart policy.
    pub fn with_auto_restart(mut self, auto_restart: AutoRestart) -> Self {
        self.auto_restart = auto_restart;
        self
    }

    /// The automatic restart policy.
    pub fn auto_restart(&self) -> &AutoRestart {
        &self.auto_restart
    }

    /// The number of automatic starts performed so far.
    pub fn auto_restart_attempts(&self) -> u32 {
        self.auto_restart_attempts
    }

    /// Automatically starts the plan if the auto restart policy allows
    /// it. Returns `Ok(true)` if the plan was started, `Ok(false)` if
    /// the controller is already active or the policy allows no more
    /// automatic starts.
    pub fn maybe_auto_start(&mut self) -> Result<bool, ServiceError> {
        if self.active {
            return Ok(false);
        }
        if self.auto_restart_attempts >= self.auto_restart.max_attempts() {
            return Ok(false);
        }
        match self.plan.start() {
            Ok(()) => {
                self.active = true;
                self.auto_restart_attempts += 1;
                self.stats.auto_start += 1;
                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    /// Starts the plan and marks the controller active.
    pub fn start(&mut self) -> Result<(), ServiceError> {
        self.stats.start += 1;
        self.plan.start()?;
        self.active = true;
        Ok(())
    }

    /// Stops the plan and clears the active flag.
    pub fn stop(&mut self) -> Result<(), ServiceError> {
        self.stats.stop += 1;
        self.plan.stop()?;
        self.active = false;
        Ok(())
    }

    /// Replaces the desired selections and automatically transitions the
    /// plan: if active, the old plan is stopped before rebuilding and the new
    /// plan is started; if inactive, only the NotStarted plan is rebuilt.
    pub fn reconfigure(
        &mut self,
        protocols: impl IntoIterator<Item = ProtocolSelection>,
        hybrid: HybridSelection,
    ) -> Result<(), ServiceError> {
        self.stats.reconfigures += 1;
        let was_active = self.active;
        if was_active {
            self.plan.stop()?;
            self.active = false;
        }
        self.protocols = protocols.into_iter().collect();
        self.hybrid = hybrid;
        let mut plan = ServicePlan::from_selections(self.protocols.iter().cloned(), self.hybrid)
            .with_circuit_policy(self.circuit_policy)
            .with_split_tunnel(self.split_tunnel.clone())
            .with_chain(self.chain.clone());
        if let Some(seed) = self.jitter_seed {
            plan = plan.with_jitter(seed);
            if self.rotate_jitter_seed {
                self.jitter_seed = Some(crate::jitter::Rng::new(seed).next_u64());
            }
        }
        self.plan = plan;
        if was_active {
            self.plan.start()?;
            self.active = true;
        }
        Ok(())
    }

    /// Replaces the stored selection for the same protocol (or appends it)
    /// and reconfigures the plan automatically.
    pub fn set_protocol(&mut self, selection: ProtocolSelection) -> Result<(), ServiceError> {
        self.stats.set_protocol += 1;
        if let Some(existing) = self
            .protocols
            .iter_mut()
            .find(|p| p.selected == selection.selected)
        {
            *existing = selection;
        } else {
            self.protocols.push(selection);
        }
        let protocols = self.protocols.clone();
        self.reconfigure(protocols, self.hybrid)
    }

    /// Updates the stored hybrid selection and reconfigures the plan.
    pub fn set_hybrid(&mut self, hybrid: HybridSelection) -> Result<(), ServiceError> {
        self.stats.set_hybrid += 1;
        self.hybrid = hybrid;
        let protocols = self.protocols.clone();
        self.reconfigure(protocols, hybrid)
    }

    /// Updates the circuit policy and reconfigures the plan so the policy
    /// propagates to all services.
    pub fn set_circuit_policy(
        &mut self,
        circuit_policy: CircuitPolicySelection,
    ) -> Result<(), ServiceError> {
        self.stats.set_circuit_policy += 1;
        self.circuit_policy = circuit_policy;
        let protocols = self.protocols.clone();
        self.reconfigure(protocols, self.hybrid)
    }

    /// Updates the split tunnel selection and reconfigures the plan
    /// automatically.
    pub fn set_split_tunnel(
        &mut self,
        split_tunnel: SplitTunnelSelection,
    ) -> Result<(), ServiceError> {
        self.stats.set_split_tunnel += 1;
        self.split_tunnel = split_tunnel;
        let protocols = self.protocols.clone();
        let hybrid = self.hybrid;
        self.reconfigure(protocols, hybrid)
    }

    /// The split tunnel selection.
    pub fn split_tunnel(&self) -> &SplitTunnelSelection {
        &self.split_tunnel
    }

    /// Updates the chain selection and reconfigures the plan
    /// automatically.
    pub fn set_chain(&mut self, chain: ChainSelection) -> Result<(), ServiceError> {
        self.stats.set_chain += 1;
        self.chain = chain;
        let protocols = self.protocols.clone();
        let hybrid = self.hybrid;
        self.reconfigure(protocols, hybrid)
    }

    /// The chain selection.
    pub fn chain(&self) -> &ChainSelection {
        &self.chain
    }

    /// Sets the jitter seed for start/stop ordering and reconfigures
    /// automatically.
    pub fn set_jitter(&mut self, seed: u64) -> Result<(), ServiceError> {
        self.stats.set_jitter += 1;
        self.jitter_seed = Some(seed);
        let protocols = self.protocols.clone();
        let hybrid = self.hybrid;
        self.reconfigure(protocols, hybrid)
    }

    /// The jitter seed, if any.
    pub fn jitter_seed(&self) -> Option<u64> {
        self.jitter_seed
    }

    /// The operation counters for this automation controller.
    pub fn operation_stats(&self) -> ServiceOperationStats {
        self.stats
    }

    /// Enables rotating the jitter seed after every reconfigure.
    ///
    /// The next reconfigure derives a fresh seed from the current one, so
    /// repeated reconfigures do not reuse the same service transition order.
    /// The rotation is deterministic: the same initial seed yields the same
    /// sequence of seeds.
    pub fn with_jitter_rotation(mut self) -> Self {
        self.rotate_jitter_seed = true;
        self
    }

    /// Whether the jitter seed rotates on every reconfigure.
    pub fn jitter_rotation_enabled(&self) -> bool {
        self.rotate_jitter_seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuit_policy::CircuitPolicy;
    use crate::hybrid::{HybridMode, HybridService};
    use crate::protocol::VpnProtocol;
    use crate::service::ServiceLifecycle;
    use crate::split_tunnel::{SplitTarget, SplitTunnelSelection};

    fn enabled(protocol: VpnProtocol) -> ProtocolSelection {
        ProtocolSelection {
            selected: protocol,
            enabled: true,
        }
    }

    #[test]
    fn new_is_inactive_with_plan_reflecting_selections() {
        let protocols = vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let automation = ServiceAutomation::new(protocols.clone(), hybrid);
        assert!(!automation.is_active());
        assert_eq!(automation.protocols(), protocols.as_slice());
        assert_eq!(automation.hybrid_selection(), hybrid);
        assert_eq!(
            automation.circuit_policy(),
            CircuitPolicySelection::default_selection()
        );
        assert!(automation.plan().set.get(VpnProtocol::Tor).is_some());
        assert!(automation.plan().set.get(VpnProtocol::Mesh).is_some());
        let hybrid_service = automation.plan().hybrid.as_ref().expect("hybrid service");
        assert_eq!(hybrid_service.mode(), HybridMode::TorWithMesh);
    }

    #[test]
    fn start_and_stop_manage_services_and_active_flag() {
        let protocols = vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let mut automation = ServiceAutomation::new(protocols, hybrid);
        assert_eq!(automation.start(), Ok(()));
        assert!(automation.is_active());
        assert!(automation.plan().is_started());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Tor)
                .map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        let hybrid_service: &HybridService =
            automation.plan().hybrid.as_ref().expect("hybrid service");
        assert!(hybrid_service.is_started());

        assert_eq!(automation.stop(), Ok(()));
        assert!(!automation.is_active());
        assert!(!automation.plan().is_started());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Tor)
                .map(|s| s.status()),
            Some(ServiceLifecycle::Stopped)
        );
        let hybrid_service = automation.plan().hybrid.as_ref().expect("hybrid service");
        assert!(!hybrid_service.is_started());
    }

    #[test]
    fn reconfigure_while_active_replaces_services() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut automation = ServiceAutomation::new(vec![enabled(VpnProtocol::WireGuard)], hybrid);
        assert_eq!(automation.start(), Ok(()));
        assert!(automation.plan().set.get(VpnProtocol::WireGuard).is_some());

        assert_eq!(
            automation.reconfigure(vec![enabled(VpnProtocol::Mesh)], hybrid),
            Ok(())
        );
        assert!(automation.is_active());
        assert!(automation.plan().set.get(VpnProtocol::WireGuard).is_none());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Mesh)
                .map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert!(automation.plan().is_started());
    }

    #[test]
    fn reconfigure_while_inactive_rebuilds_not_started_plan() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut automation = ServiceAutomation::new(vec![enabled(VpnProtocol::WireGuard)], hybrid);
        assert_eq!(
            automation.reconfigure(vec![enabled(VpnProtocol::Mesh)], hybrid),
            Ok(())
        );
        assert!(!automation.is_active());
        assert!(automation.plan().set.get(VpnProtocol::WireGuard).is_none());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Mesh)
                .map(|s| s.status()),
            Some(ServiceLifecycle::NotStarted)
        );
    }

    #[test]
    fn set_protocol_automatically_enables_and_starts_new_protocol_while_active() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut automation = ServiceAutomation::new(vec![enabled(VpnProtocol::Tor)], hybrid);
        assert_eq!(automation.start(), Ok(()));
        assert_eq!(automation.set_protocol(enabled(VpnProtocol::Mesh)), Ok(()));
        assert!(automation.is_active());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Tor)
                .map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Mesh)
                .map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert_eq!(automation.protocols().len(), 2);
    }

    #[test]
    fn set_hybrid_switches_to_tor_with_mesh_while_active() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        assert_eq!(automation.start(), Ok(()));
        assert!(automation.plan().hybrid.is_none());
        assert_eq!(
            automation.set_hybrid(HybridSelection {
                mode: HybridMode::TorWithMesh,
            }),
            Ok(())
        );
        assert_eq!(automation.hybrid_selection().mode, HybridMode::TorWithMesh);
        assert!(automation.is_active());
        let hybrid = automation.plan().hybrid.as_ref().expect("hybrid service");
        assert!(hybrid.is_started());
        assert_eq!(hybrid.tor().status(), ServiceLifecycle::Started);
        assert_eq!(
            hybrid.mesh().expect("mesh service").status(),
            ServiceLifecycle::Started
        );
    }

    #[test]
    fn set_circuit_policy_propagates_to_set_and_hybrid_services() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
            HybridSelection {
                mode: HybridMode::TorWithMesh,
            },
        );
        assert_eq!(automation.start(), Ok(()));
        let policy = CircuitPolicySelection {
            policy: CircuitPolicy::NewCircuit,
            force: true,
        };
        assert_eq!(automation.set_circuit_policy(policy), Ok(()));
        assert_eq!(automation.circuit_policy(), policy);
        assert!(automation.is_active());
        assert!(automation.plan().is_started());
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Tor)
                .map(|s| s.circuit_policy),
            Some(policy)
        );
        assert_eq!(
            automation
                .plan()
                .set
                .get(VpnProtocol::Mesh)
                .map(|s| s.circuit_policy),
            Some(policy)
        );
        let hybrid = automation.plan().hybrid.as_ref().expect("hybrid service");
        assert_eq!(hybrid.tor().circuit_policy, policy);
        assert_eq!(hybrid.mesh().expect("mesh service").circuit_policy, policy);
        assert!(hybrid.is_started());
        assert_eq!(hybrid.tor().status(), ServiceLifecycle::Started);
        assert_eq!(
            hybrid.mesh().expect("mesh service").status(),
            ServiceLifecycle::Started
        );
    }

    #[test]
    fn set_split_tunnel_stores_selection_and_updates_plan() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        let selection = SplitTunnelSelection::new().rule("ads.example.com", SplitTarget::Direct);
        assert_eq!(automation.set_split_tunnel(selection.clone()), Ok(()));
        assert_eq!(automation.split_tunnel(), &selection);
        assert_eq!(automation.plan().split_tunnel, selection);
    }

    #[test]
    fn split_tunnel_is_preserved_across_reconfigure() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut automation = ServiceAutomation::new(vec![enabled(VpnProtocol::Tor)], hybrid);
        let selection = SplitTunnelSelection::with_default(SplitTarget::Direct)
            .rule("vpn.example", SplitTarget::Vpn);
        assert_eq!(automation.set_split_tunnel(selection.clone()), Ok(()));
        assert_eq!(
            automation.reconfigure(vec![enabled(VpnProtocol::WireGuard)], hybrid),
            Ok(())
        );
        assert_eq!(automation.plan().split_tunnel, selection);
    }

    #[test]
    fn set_chain_stores_selection_and_updates_plan() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        let chain = ChainSelection::with_layers(vec![
            crate::chain::TunnelLayer::Tor,
            crate::chain::TunnelLayer::Vpn,
        ]);
        assert_eq!(automation.set_chain(chain.clone()), Ok(()));
        assert_eq!(automation.chain(), &chain);
        assert_eq!(automation.plan().chain, chain);
    }

    #[test]
    fn chain_is_preserved_across_reconfigure() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut automation = ServiceAutomation::new(vec![enabled(VpnProtocol::Tor)], hybrid);
        let chain = ChainSelection::new().transport(crate::chain::TransportStep::Bridge);
        assert_eq!(automation.set_chain(chain.clone()), Ok(()));
        assert_eq!(
            automation.reconfigure(vec![enabled(VpnProtocol::WireGuard)], hybrid),
            Ok(())
        );
        assert_eq!(automation.chain(), &chain);
        assert_eq!(automation.plan().chain, chain);
    }

    #[test]
    fn stop_on_already_stopped_plan_fails_closed() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::WireGuard)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        assert_eq!(automation.stop(), Err(ServiceError::NotStarted));
        assert!(!automation.is_active());
    }

    #[test]
    fn set_jitter_stores_seed_and_updates_plan() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        assert_eq!(automation.jitter_seed(), None);
        assert_eq!(automation.set_jitter(0x1234), Ok(()));
        assert_eq!(automation.jitter_seed(), Some(0x1234));
        assert_eq!(automation.plan().jitter_seed(), Some(0x1234));
        assert_eq!(automation.plan().set.jitter_seed(), Some(0x1234));
    }

    #[test]
    fn set_jitter_while_active_keeps_plan_started() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
            HybridSelection {
                mode: HybridMode::TorOnly,
            },
        );
        assert_eq!(automation.start(), Ok(()));
        assert!(automation.is_active());
        assert_eq!(automation.set_jitter(0x1234), Ok(()));
        assert!(automation.is_active());
        assert!(automation.plan().is_started());
        assert_eq!(automation.plan().jitter_seed(), Some(0x1234));
        assert_eq!(automation.plan().set.jitter_seed(), Some(0x1234));
    }

    #[test]
    fn auto_restart_defaults_to_no_automatic_starts() {
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::WireGuard)],
            HybridSelection::default_selection(),
        );
        assert_eq!(automation.maybe_auto_start(), Ok(false));
        assert!(!automation.is_active());
        assert_eq!(automation.auto_restart_attempts(), 0);
    }

    #[test]
    fn maybe_auto_start_starts_once_up_to_the_policy_limit() {
        let auto = AutoRestart::with_max_attempts(1);
        let mut automation = ServiceAutomation::new(
            vec![enabled(VpnProtocol::WireGuard)],
            HybridSelection::default_selection(),
        )
        .with_auto_restart(auto);
        assert_eq!(automation.maybe_auto_start(), Ok(true));
        assert!(automation.is_active());
        assert_eq!(automation.maybe_auto_start(), Ok(false));
        assert_eq!(automation.stop(), Ok(()));
        assert!(!automation.is_active());
        // The policy allowed only one automatic start.
        assert_eq!(automation.maybe_auto_start(), Ok(false));
        assert!(!automation.is_active());
    }

    #[test]
    fn jitter_rotation_advances_the_seed_on_each_reconfigure() {
        let protocols = vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)];
        let mut automation =
            ServiceAutomation::new(protocols, HybridSelection::default_selection())
                .with_jitter_rotation();
        assert!(automation.jitter_rotation_enabled());
        automation
            .reconfigure(
                vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
                HybridSelection::default_selection(),
            )
            .expect("reconfigure without seed keeps no seed");
        assert_eq!(automation.jitter_seed(), None);
        automation.set_jitter(123).expect("set_jitter");
        let first = automation
            .jitter_seed()
            .expect("rotated seed after set_jitter");
        assert_eq!(first, crate::jitter::Rng::new(123).next_u64());
        assert_eq!(
            automation.plan().set.jitter_seed(),
            Some(123),
            "plan uses the seed that was just set"
        );
        automation
            .reconfigure(
                vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
                HybridSelection::default_selection(),
            )
            .expect("reconfigure");
        let second = automation.jitter_seed().expect("rotated seed");
        assert_ne!(first, second);
        assert_eq!(second, crate::jitter::Rng::new(first).next_u64());
        assert_eq!(automation.plan().set.jitter_seed(), Some(first));
    }

    #[test]
    fn jitter_rotation_is_off_by_default_and_does_not_change_seed() {
        let protocols = vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)];
        let mut automation =
            ServiceAutomation::new(protocols, HybridSelection::default_selection());
        assert!(!automation.jitter_rotation_enabled());
        automation.set_jitter(55).expect("set_jitter");
        automation
            .reconfigure(
                vec![enabled(VpnProtocol::Tor), enabled(VpnProtocol::Mesh)],
                HybridSelection::default_selection(),
            )
            .expect("reconfigure");
        assert_eq!(automation.jitter_seed(), Some(55));
        assert_eq!(automation.plan().set.jitter_seed(), Some(55));
    }

    #[test]
    fn operation_stats_count_every_transition() {
        let protocols = vec![enabled(VpnProtocol::Tor)];
        let mut automation =
            ServiceAutomation::new(protocols, HybridSelection::default_selection());
        let initial = automation.operation_stats();
        assert_eq!(initial.reconfigures, 0);
        automation
            .set_protocol(ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            })
            .expect("set_protocol");
        automation
            .set_hybrid(HybridSelection::default_selection())
            .expect("set_hybrid");
        automation
            .set_circuit_policy(crate::circuit_policy::CircuitPolicySelection::default_selection())
            .expect("set_circuit_policy");
        automation
            .set_split_tunnel(SplitTunnelSelection::new())
            .expect("set_split_tunnel");
        automation
            .set_chain(crate::chain::ChainSelection::new())
            .expect("set_chain");
        automation.set_jitter(7).expect("set_jitter");
        let stats = automation.operation_stats();
        assert_eq!(stats.set_protocol, 1);
        assert_eq!(stats.set_hybrid, 1);
        assert_eq!(stats.set_circuit_policy, 1);
        assert_eq!(stats.set_split_tunnel, 1);
        assert_eq!(stats.set_chain, 1);
        assert_eq!(stats.set_jitter, 1);
        // each setter triggers one reconfigure
        assert_eq!(stats.reconfigures, 6);
        automation.start().expect("start");
        automation.stop().expect("stop");
        let stats = automation.operation_stats();
        assert_eq!(stats.start, 1);
        assert_eq!(stats.stop, 1);
        assert_eq!(stats.auto_start, 0);
    }

    #[test]
    fn operation_stats_count_auto_start() {
        let protocols = vec![enabled(VpnProtocol::Tor)];
        let mut automation =
            ServiceAutomation::new(protocols, HybridSelection::default_selection())
                .with_auto_restart(AutoRestart::with_max_attempts(1));
        assert!(!automation.is_active());
        assert!(automation.maybe_auto_start().expect("maybe_auto_start"));
        assert!(automation.is_active());
        let stats = automation.operation_stats();
        assert_eq!(stats.auto_start, 1);
        assert_eq!(stats.start, 0);
    }
}
