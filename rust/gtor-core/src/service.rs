//! Pure protocol service lifecycle model.
//!
//! This models when a protocol service is started or stopped for a selected
//! protocol. It performs no I/O: no Android APIs, no JNI, no sockets, no file
//! system. The embedder wires the actual startup for each protocol; this
//! module only tracks the model state. A service can only be started when its
//! protocol is enabled; extra protocols are opt-in, and Tor stays the only
//! default.

use crate::chain::{ChainSelection, TunnelLayer};
use crate::circuit_policy::{CircuitPolicy, CircuitPolicySelection};
use crate::hybrid::{HybridMode, HybridSelection, HybridService};
use crate::protocol::{ProtocolSelection, VpnProtocol};
use crate::split_tunnel::{SplitTarget, SplitTunnelSelection};

/// A source of protocol configuration that identifies its VPN protocol.
pub trait ProtocolConfigSource {
    /// The VPN protocol this config belongs to.
    fn protocol(&self) -> VpnProtocol;
}

impl ProtocolConfigSource for crate::wire_guard::WireGuardConfig {
    fn protocol(&self) -> VpnProtocol {
        VpnProtocol::WireGuard
    }
}

impl ProtocolConfigSource for crate::openvpn::OpenVpnConfig {
    fn protocol(&self) -> VpnProtocol {
        VpnProtocol::OpenVpn
    }
}

impl ProtocolConfigSource for crate::mesh::MeshConfig {
    fn protocol(&self) -> VpnProtocol {
        VpnProtocol::Mesh
    }
}

impl ProtocolConfigSource for crate::ipcp::IpsecConfig {
    fn protocol(&self) -> VpnProtocol {
        VpnProtocol::Ipcp
    }
}

impl ProtocolConfigSource for crate::l2tp::L2tpConfig {
    fn protocol(&self) -> VpnProtocol {
        VpnProtocol::L2tp
    }
}

/// Lifecycle state of a protocol service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceLifecycle {
    /// The service has no lifecycle state.
    NotStarted,
    /// The service was started.
    Started,
    /// The service was stopped.
    Stopped,
}

/// Why a service transition was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ServiceError {
    /// The protocol is not enabled.
    ProtocolNotEnabled,
    /// The service is already started.
    AlreadyStarted,
    /// The service is not started.
    NotStarted,
}

/// A protocol service selection with a lifecycle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolService {
    pub protocol: VpnProtocol,
    pub enabled: bool,
    pub lifecycle: ServiceLifecycle,
    pub circuit_policy: CircuitPolicySelection,
}

impl ProtocolService {
    /// The default selection: Tor, not enabled, NotStarted.
    pub fn default_selection() -> Self {
        Self {
            protocol: VpnProtocol::Tor,
            enabled: false,
            lifecycle: ServiceLifecycle::NotStarted,
            circuit_policy: CircuitPolicySelection::default_selection(),
        }
    }

    /// Builds a service selection from a protocol selection.
    pub fn from_selection(selection: ProtocolSelection) -> Self {
        Self {
            protocol: selection.selected,
            enabled: selection.enabled,
            lifecycle: ServiceLifecycle::NotStarted,
            circuit_policy: CircuitPolicySelection::default_selection(),
        }
    }

    /// Builds a service for a protocol with an explicit circuit policy.
    pub fn with_circuit_policy(
        protocol: VpnProtocol,
        circuit_policy: CircuitPolicySelection,
    ) -> Self {
        Self {
            protocol,
            enabled: true,
            lifecycle: ServiceLifecycle::NotStarted,
            circuit_policy,
        }
    }

    /// Start the service. Fails closed unless the protocol is enabled and the
    /// service is not already started.
    pub fn start(&mut self) -> Result<(), ServiceError> {
        if !self.enabled {
            return Err(ServiceError::ProtocolNotEnabled);
        }
        if self.lifecycle == ServiceLifecycle::Started {
            return Err(ServiceError::AlreadyStarted);
        }
        self.lifecycle = ServiceLifecycle::Started;
        Ok(())
    }

    /// Stop the service. Fails closed unless the service is started.
    pub fn stop(&mut self) -> Result<(), ServiceError> {
        if self.lifecycle != ServiceLifecycle::Started {
            return Err(ServiceError::NotStarted);
        }
        self.lifecycle = ServiceLifecycle::Stopped;
        Ok(())
    }

    /// The current lifecycle state.
    pub fn status(&self) -> ServiceLifecycle {
        self.lifecycle
    }

    /// Applies a circuit policy to this service, returning a copy with
    /// the new policy.
    pub fn apply_circuit_policy(self, circuit_policy: CircuitPolicySelection) -> Self {
        Self {
            circuit_policy,
            ..self
        }
    }
}

/// The ProtocolService for a protocol, with that protocol enabled.
pub fn service_for(protocol: VpnProtocol) -> ProtocolService {
    ProtocolService::from_selection(ProtocolSelection {
        selected: protocol,
        enabled: true,
    })
}

/// A set of protocol services built from protocol selections.
///
/// Only selections with `enabled` set are included.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolServiceSet {
    services: Vec<ProtocolService>,
    jitter_seed: Option<u64>,
}

impl ProtocolServiceSet {
    /// Builds a set from an iterable of protocol selections. Disabled
    /// selections are dropped.
    pub fn from_selections(selections: impl IntoIterator<Item = ProtocolSelection>) -> Self {
        let mut services = Vec::new();
        for selection in selections {
            if selection.enabled {
                services.push(ProtocolService::from_selection(selection));
            }
        }
        Self {
            services,
            jitter_seed: None,
        }
    }

    /// Enables deterministic jitter with the given seed for start/stop
    /// ordering.
    pub fn with_jitter(mut self, seed: u64) -> Self {
        self.jitter_seed = Some(seed);
        self
    }

    /// The jitter seed, if any.
    pub fn jitter_seed(&self) -> Option<u64> {
        self.jitter_seed
    }

    /// The order in which services are started/stopped.
    fn service_order(&self) -> Vec<usize> {
        let len = self.services.len();
        match self.jitter_seed {
            None => (0..len).collect(),
            Some(seed) => crate::jitter::shuffled_order(len, seed),
        }
    }

    /// The number of services in the set.
    pub fn len(&self) -> usize {
        self.services.len()
    }

    /// Whether the set contains no services.
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// Iterates over the services in the set.
    pub fn iter(&self) -> std::slice::Iter<'_, ProtocolService> {
        self.services.iter()
    }

    /// The service for a protocol, if present.
    pub fn get(&self, protocol: VpnProtocol) -> Option<&ProtocolService> {
        self.services.iter().find(|s| s.protocol == protocol)
    }

    /// Start every service in the set, in the configured order.
    pub fn start(&mut self) -> Result<(), ServiceError> {
        for index in self.service_order() {
            self.services[index].start()?;
        }
        Ok(())
    }

    /// Stop every service in the set, in the configured order.
    pub fn stop(&mut self) -> Result<(), ServiceError> {
        for index in self.service_order() {
            self.services[index].stop()?;
        }
        Ok(())
    }

    /// Applies a circuit policy to every service in the set.
    pub fn with_circuit_policy(self, circuit_policy: CircuitPolicySelection) -> Self {
        Self {
            services: self
                .services
                .into_iter()
                .map(|s| s.apply_circuit_policy(circuit_policy))
                .collect(),
            jitter_seed: self.jitter_seed,
        }
    }
}

/// A service plan: the set of protocol services plus the hybrid service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServicePlan {
    /// The set of protocol services (enabled selections only).
    pub set: ProtocolServiceSet,
    /// The hybrid service, present only in the `TorWithMesh` mode.
    pub hybrid: Option<HybridService>,
    /// The split tunnel selection.
    pub split_tunnel: SplitTunnelSelection,
    /// The chain selection.
    pub chain: ChainSelection,
    /// The deterministic jitter seed for service transition ordering, if any.
    jitter_seed: Option<u64>,
    /// Whether the jitter seed rotates after every transition.
    rotate_jitter_seed: bool,
}

impl ServicePlan {
    /// Builds a plan from protocol selections and a hybrid selection.
    pub fn from_selections(
        protocols: impl IntoIterator<Item = ProtocolSelection>,
        hybrid: HybridSelection,
    ) -> Self {
        let selections: Vec<ProtocolSelection> = protocols.into_iter().collect();
        let set = ProtocolServiceSet::from_selections(selections.iter().cloned());
        let hybrid_service = match hybrid.mode {
            HybridMode::TorOnly => None,
            HybridMode::TorWithMesh => Some(HybridService::from_selections(
                hybrid,
                selections.iter().cloned(),
                CircuitPolicySelection::default_selection(),
            )),
        };
        Self {
            set,
            hybrid: hybrid_service,
            split_tunnel: SplitTunnelSelection::new(),
            chain: ChainSelection::new(),
            jitter_seed: None,
            rotate_jitter_seed: false,
        }
    }

    /// Enables deterministic jitter with the given seed and propagates it to
    /// the service set.
    pub fn with_jitter(mut self, seed: u64) -> Self {
        self.jitter_seed = Some(seed);
        self.set = self.set.with_jitter(seed);
        self
    }

    /// The jitter seed, if any.
    pub fn jitter_seed(&self) -> Option<u64> {
        self.jitter_seed
    }

    /// Enables rotation of the jitter seed after every transition.
    ///
    /// The seed advances deterministically on the next transition; a
    /// rotation without a seed has no effect.
    pub fn with_jitter_rotation(mut self) -> Self {
        self.rotate_jitter_seed = true;
        self
    }

    /// Whether the jitter seed rotates after every transition.
    pub fn jitter_rotation_enabled(&self) -> bool {
        self.rotate_jitter_seed
    }

    /// Builds a plan from protocol config sources using the default
    /// (`TorOnly`) hybrid selection. Each config selects and enables its
    /// protocol.
    pub fn from_configs(configs: impl IntoIterator<Item = Box<dyn ProtocolConfigSource>>) -> Self {
        let selections: Vec<ProtocolSelection> = configs
            .into_iter()
            .map(|config| ProtocolSelection {
                selected: config.protocol(),
                enabled: true,
            })
            .collect();
        Self::from_selections(selections, HybridSelection::default_selection())
    }

    /// Applies a circuit policy to the set services and to the hybrid
    /// service's tor/mesh services.
    pub fn with_circuit_policy(self, circuit_policy: CircuitPolicySelection) -> Self {
        Self {
            set: self.set.with_circuit_policy(circuit_policy),
            hybrid: self.hybrid.map(|h| h.with_circuit_policy(circuit_policy)),
            split_tunnel: self.split_tunnel,
            chain: self.chain,
            jitter_seed: self.jitter_seed,
            rotate_jitter_seed: self.rotate_jitter_seed,
        }
    }

    /// Applies a split tunnel selection to the plan.
    pub fn with_split_tunnel(self, split_tunnel: SplitTunnelSelection) -> Self {
        Self {
            split_tunnel,
            ..self
        }
    }

    /// Applies a chain selection to the plan.
    pub fn with_chain(self, chain: ChainSelection) -> Self {
        Self { chain, ..self }
    }

    /// Start every service in the set and then the hybrid service, if
    /// present. Fails closed and propagates the first error.
    pub fn start(&mut self) -> Result<(), ServiceError> {
        self.set.start()?;
        if let Some(hybrid) = &mut self.hybrid {
            hybrid.start()?;
        }
        Ok(())
    }

    /// Stop the hybrid service, if present, and then every service in the
    /// set. Fails closed and propagates the first error.
    pub fn stop(&mut self) -> Result<(), ServiceError> {
        if let Some(hybrid) = &mut self.hybrid {
            hybrid.stop()?;
        }
        self.set.stop()
    }

    /// Whether every service in the set is started and the hybrid service,
    /// when present, is started too.
    pub fn is_started(&self) -> bool {
        let hybrid_started = match &self.hybrid {
            Some(hybrid) => hybrid.is_started(),
            None => true,
        };
        self.set
            .iter()
            .all(|s| s.status() == ServiceLifecycle::Started)
            && hybrid_started
    }
}

/// A parse error for [`ServiceConfig`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceConfigParseError {
    /// The line is not `key = value`.
    MalformedLine(String),
    /// The key is not recognized.
    UnknownKey(String),
    /// The protocol name is not recognized.
    InvalidProtocol(String),
    /// The hybrid mode name is not recognized.
    InvalidHybrid(String),
    /// The circuit policy name is not recognized.
    InvalidCircuitPolicy(String),
    /// The split tunnel target is not recognized.
    InvalidSplitTarget(String),
    /// A chain layer is not recognized.
    InvalidChainLayer(String),
    /// A jitter seed is not a valid unsigned integer.
    InvalidJitterSeed(String),
    /// A jitter rotation flag is not a boolean literal.
    InvalidJitterRotation(String),
}

/// A declarative service configuration: protocol selections, a hybrid
/// selection, a circuit policy, a split tunnel selection and a chain
/// selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceConfig {
    pub protocols: Vec<ProtocolSelection>,
    pub hybrid: HybridSelection,
    pub circuit_policy: CircuitPolicySelection,
    pub split_tunnel: SplitTunnelSelection,
    pub chain: ChainSelection,
    pub jitter_seed: Option<u64>,
    pub rotate_jitter: bool,
}

/// Parses a protocol wire label into a [`VpnProtocol`].
fn parse_protocol_name(name: &str) -> Result<VpnProtocol, ServiceConfigParseError> {
    match name {
        "tor" => Ok(VpnProtocol::Tor),
        "wireguard" => Ok(VpnProtocol::WireGuard),
        "openvpn" => Ok(VpnProtocol::OpenVpn),
        "ipcp" => Ok(VpnProtocol::Ipcp),
        "l2tp" => Ok(VpnProtocol::L2tp),
        "mesh" => Ok(VpnProtocol::Mesh),
        other => Err(ServiceConfigParseError::InvalidProtocol(other.to_string())),
    }
}

impl ServiceConfig {
    /// Parses a service config from text. Lines are `key = value`; blank
    /// lines and `#` comments are ignored; unknown keys fail closed.
    pub fn parse(text: &str) -> Result<Self, ServiceConfigParseError> {
        let mut config = Self {
            protocols: Vec::new(),
            hybrid: HybridSelection::default_selection(),
            circuit_policy: CircuitPolicySelection::default_selection(),
            split_tunnel: SplitTunnelSelection::new(),
            chain: ChainSelection::new(),
            jitter_seed: None,
            rotate_jitter: false,
        };
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = match line.split_once('=') {
                Some(pair) => pair,
                None => return Err(ServiceConfigParseError::MalformedLine(line.to_string())),
            };
            match key.trim() {
                "protocol" => {
                    let selected = parse_protocol_name(value.trim())?;
                    config.protocols.push(ProtocolSelection {
                        selected,
                        enabled: true,
                    });
                }
                "hybrid" => {
                    let mode = match value.trim() {
                        "tor_only" => HybridMode::TorOnly,
                        "tor_with_mesh" => HybridMode::TorWithMesh,
                        other => {
                            return Err(ServiceConfigParseError::InvalidHybrid(other.to_string()))
                        }
                    };
                    config.hybrid = HybridSelection { mode };
                }
                "circuit_policy" => {
                    let circuit_policy = match value.trim() {
                        "reuse" => CircuitPolicy::Reuse,
                        "new_circuit" => CircuitPolicy::NewCircuit,
                        "refresh" => CircuitPolicy::Refresh,
                        other => {
                            return Err(ServiceConfigParseError::InvalidCircuitPolicy(
                                other.to_string(),
                            ))
                        }
                    };
                    config.circuit_policy = CircuitPolicySelection {
                        policy: circuit_policy,
                        force: false,
                    };
                }
                "split_tunnel" => {
                    let parts: Vec<&str> = value.split_whitespace().collect();
                    if parts.len() != 2 {
                        return Err(ServiceConfigParseError::MalformedLine(
                            value.trim().to_string(),
                        ));
                    }
                    let target = match parts[1] {
                        "vpn" => SplitTarget::Vpn,
                        "direct" => SplitTarget::Direct,
                        other => {
                            return Err(ServiceConfigParseError::InvalidSplitTarget(
                                other.to_string(),
                            ))
                        }
                    };
                    config.split_tunnel = config.split_tunnel.rule(parts[0], target);
                }
                "chain" => {
                    let mut layers = Vec::new();
                    for part in value.split_whitespace() {
                        layers.push(match part {
                            "tor" => TunnelLayer::Tor,
                            "vpn" => TunnelLayer::Vpn,
                            other => {
                                return Err(ServiceConfigParseError::InvalidChainLayer(
                                    other.to_string(),
                                ))
                            }
                        });
                    }
                    if !layers.is_empty() {
                        config.chain = ChainSelection::with_layers(layers);
                    }
                }
                "jitter" => {
                    let raw = value.trim();
                    let parsed = if let Some(hex) =
                        raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))
                    {
                        u64::from_str_radix(hex, 16)
                    } else {
                        raw.parse::<u64>()
                    };
                    match parsed {
                        Ok(seed) => config.jitter_seed = Some(seed),
                        Err(_) => {
                            return Err(ServiceConfigParseError::InvalidJitterSeed(raw.to_string()))
                        }
                    }
                }
                "rotate_jitter" => match value.trim() {
                    "true" => config.rotate_jitter = true,
                    "false" => config.rotate_jitter = false,
                    other => {
                        return Err(ServiceConfigParseError::InvalidJitterRotation(
                            other.to_string(),
                        ))
                    }
                },
                _ => return Err(ServiceConfigParseError::UnknownKey(key.trim().to_string())),
            }
        }
        Ok(config)
    }

    /// Builds a ServicePlan from the config. When `jitter_seed` is set the
    /// plan enables deterministic transition ordering with that seed.
    pub fn into_plan(self) -> ServicePlan {
        let mut plan = ServicePlan::from_selections(self.protocols, self.hybrid)
            .with_circuit_policy(self.circuit_policy)
            .with_split_tunnel(self.split_tunnel)
            .with_chain(self.chain);
        if let Some(seed) = self.jitter_seed {
            plan = plan.with_jitter(seed);
        }
        if self.rotate_jitter {
            plan = plan.with_jitter_rotation();
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::circuit_policy::CircuitPolicy;

    #[test]
    fn default_selection_is_tor_not_enabled_not_started() {
        let service = ProtocolService::default_selection();
        assert_eq!(service.protocol, VpnProtocol::Tor);
        assert!(!service.enabled);
        assert_eq!(service.status(), ServiceLifecycle::NotStarted);
    }

    #[test]
    fn from_selection_builds_a_service_from_a_protocol_selection() {
        let selection = ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        };
        let service = ProtocolService::from_selection(selection);
        assert_eq!(service.protocol, VpnProtocol::WireGuard);
        assert!(service.enabled);
        assert_eq!(service.status(), ServiceLifecycle::NotStarted);
    }

    #[test]
    fn start_fails_closed_when_the_protocol_is_not_enabled() {
        let mut service = ProtocolService::default_selection();
        assert_eq!(service.start(), Err(ServiceError::ProtocolNotEnabled));
        assert_eq!(service.status(), ServiceLifecycle::NotStarted);
    }

    #[test]
    fn start_succeeds_once_for_an_enabled_protocol() {
        let mut service = ProtocolService {
            protocol: VpnProtocol::WireGuard,
            enabled: true,
            lifecycle: ServiceLifecycle::NotStarted,
            circuit_policy: CircuitPolicySelection::default_selection(),
        };
        assert_eq!(service.start(), Ok(()));
        assert_eq!(service.status(), ServiceLifecycle::Started);
        assert_eq!(service.start(), Err(ServiceError::AlreadyStarted));
    }

    #[test]
    fn stop_fails_closed_when_not_started() {
        let mut service = ProtocolService::default_selection();
        assert_eq!(service.stop(), Err(ServiceError::NotStarted));
        assert_eq!(service.status(), ServiceLifecycle::NotStarted);
    }

    #[test]
    fn from_selections_drops_disabled_selections() {
        let selections = vec![
            ProtocolSelection::default_selection(),
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
        ];
        let set = ProtocolServiceSet::from_selections(selections);
        assert_eq!(set.get(VpnProtocol::Tor), None);
        assert_eq!(
            set.get(VpnProtocol::WireGuard).map(|s| s.enabled),
            Some(true)
        );
    }

    #[test]
    fn from_selections_keeps_every_enabled_selection() {
        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let set = ProtocolServiceSet::from_selections(selections);
        assert!(set.get(VpnProtocol::WireGuard).is_some());
        assert!(set.get(VpnProtocol::Mesh).is_some());
    }

    #[test]
    fn get_returns_none_for_an_unknown_protocol() {
        let set = ProtocolServiceSet::from_selections(Vec::<ProtocolSelection>::new());
        assert_eq!(set.get(VpnProtocol::Tor), None);
    }

    #[test]
    fn start_starts_every_service_in_the_set() {
        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let mut set = ProtocolServiceSet::from_selections(selections);
        assert_eq!(set.start(), Ok(()));
        assert_eq!(
            set.get(VpnProtocol::WireGuard).map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert_eq!(
            set.get(VpnProtocol::Mesh).map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert_eq!(set.start(), Err(ServiceError::AlreadyStarted));
    }

    #[test]
    fn stop_stops_every_service_in_the_set() {
        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let mut set = ProtocolServiceSet::from_selections(selections);
        assert_eq!(set.start(), Ok(()));
        assert_eq!(set.stop(), Ok(()));
        assert_eq!(
            set.get(VpnProtocol::WireGuard).map(|s| s.status()),
            Some(ServiceLifecycle::Stopped)
        );
        assert_eq!(
            set.get(VpnProtocol::Mesh).map(|s| s.status()),
            Some(ServiceLifecycle::Stopped)
        );
        assert_eq!(set.stop(), Err(ServiceError::NotStarted));
    }

    #[test]
    fn stop_fails_closed_when_a_service_is_not_started() {
        let selections = vec![ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        }];
        let mut set = ProtocolServiceSet::from_selections(selections);
        assert_eq!(set.stop(), Err(ServiceError::NotStarted));
    }

    #[test]
    fn default_circuit_policy_is_reuse() {
        let service = ProtocolService::default_selection();
        assert_eq!(
            service.circuit_policy,
            CircuitPolicySelection::default_selection()
        );
    }

    #[test]
    fn with_circuit_policy_sets_the_policy() {
        let selection = CircuitPolicySelection {
            policy: CircuitPolicy::NewCircuit,
            force: true,
        };
        let service = ProtocolService::with_circuit_policy(VpnProtocol::WireGuard, selection);
        assert_eq!(service.circuit_policy.policy, CircuitPolicy::NewCircuit);
        assert!(service.circuit_policy.force);
    }

    #[test]
    fn stop_succeeds_once_after_start() {
        let mut service = ProtocolService {
            protocol: VpnProtocol::WireGuard,
            enabled: true,
            lifecycle: ServiceLifecycle::NotStarted,
            circuit_policy: CircuitPolicySelection::default_selection(),
        };
        assert_eq!(service.start(), Ok(()));
        assert_eq!(service.stop(), Ok(()));
        assert_eq!(service.status(), ServiceLifecycle::Stopped);
        assert_eq!(service.stop(), Err(ServiceError::NotStarted));
    }

    #[test]
    fn with_circuit_policy_applies_to_every_service_in_the_set() {
        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let set = ProtocolServiceSet::from_selections(selections);
        let selection = CircuitPolicySelection {
            policy: CircuitPolicy::NewCircuit,
            force: true,
        };
        let set = set.with_circuit_policy(selection);
        let wireguard = set.get(VpnProtocol::WireGuard).expect("wireguard service");
        assert_eq!(wireguard.circuit_policy.policy, CircuitPolicy::NewCircuit);
        assert!(wireguard.circuit_policy.force);
        let mesh = set.get(VpnProtocol::Mesh).expect("mesh service");
        assert_eq!(mesh.circuit_policy.policy, CircuitPolicy::NewCircuit);
        assert!(mesh.circuit_policy.force);
    }

    #[test]
    fn default_circuit_policy_stays_reuse_without_applying() {
        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let set = ProtocolServiceSet::from_selections(selections);
        for protocol in [VpnProtocol::WireGuard, VpnProtocol::Mesh] {
            let service = set.get(protocol).expect("service");
            assert_eq!(
                service.circuit_policy,
                CircuitPolicySelection::default_selection()
            );
            assert_eq!(service.circuit_policy.policy, CircuitPolicy::Reuse);
            assert!(!service.circuit_policy.force);
        }
    }

    #[test]
    fn service_plan_with_circuit_policy_propagates_to_set_and_hybrid() {
        let protocols = vec![
            ProtocolSelection {
                selected: VpnProtocol::Tor,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let plan = ServicePlan::from_selections(protocols, hybrid);
        let selection = CircuitPolicySelection {
            policy: CircuitPolicy::Refresh,
            force: true,
        };
        let plan = plan.with_circuit_policy(selection);
        let tor = plan.set.get(VpnProtocol::Tor).expect("tor service");
        assert_eq!(tor.circuit_policy, selection);
        let mesh = plan.set.get(VpnProtocol::Mesh).expect("mesh service");
        assert_eq!(mesh.circuit_policy, selection);
        let hybrid = plan.hybrid.expect("hybrid service");
        assert_eq!(hybrid.tor().circuit_policy, selection);
        assert_eq!(
            hybrid.mesh().expect("mesh service").circuit_policy,
            selection
        );
    }

    #[test]
    fn service_plan_builds_a_set_and_no_hybrid_for_tor_only() {
        let protocols = vec![ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        }];
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let plan = ServicePlan::from_selections(protocols, hybrid);
        assert!(plan.hybrid.is_none());
        assert!(plan.set.get(VpnProtocol::WireGuard).is_some());
    }

    #[test]
    fn service_set_reports_len_is_empty_and_iterates_enabled_services() {
        let empty = ProtocolServiceSet::from_selections(Vec::<ProtocolSelection>::new());
        assert_eq!(empty.len(), 0);
        assert!(empty.is_empty());
        assert_eq!(empty.iter().count(), 0);

        let selections = vec![
            ProtocolSelection {
                selected: VpnProtocol::Tor,
                enabled: false,
            },
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let set = ProtocolServiceSet::from_selections(selections);
        assert_eq!(set.len(), 2);
        assert!(!set.is_empty());
        let protocols: Vec<VpnProtocol> = set.iter().map(|s| s.protocol).collect();
        assert_eq!(protocols, vec![VpnProtocol::WireGuard, VpnProtocol::Mesh]);
    }

    #[test]
    fn service_plan_start_and_stop_without_hybrid() {
        let protocols = vec![ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        }];
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut plan = ServicePlan::from_selections(protocols, hybrid);
        assert!(!plan.is_started());
        assert_eq!(plan.start(), Ok(()));
        assert!(plan.is_started());
        assert_eq!(
            plan.set.get(VpnProtocol::WireGuard).map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert_eq!(plan.start(), Err(ServiceError::AlreadyStarted));
        assert_eq!(plan.stop(), Ok(()));
        assert!(!plan.is_started());
        assert_eq!(
            plan.set.get(VpnProtocol::WireGuard).map(|s| s.status()),
            Some(ServiceLifecycle::Stopped)
        );
    }

    #[test]
    fn service_plan_start_and_stop_with_hybrid() {
        let protocols = vec![
            ProtocolSelection {
                selected: VpnProtocol::Tor,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let mut plan = ServicePlan::from_selections(protocols, hybrid);
        assert!(!plan.is_started());
        assert_eq!(plan.start(), Ok(()));
        assert!(plan.is_started());
        assert_eq!(
            plan.set.get(VpnProtocol::Tor).map(|s| s.status()),
            Some(ServiceLifecycle::Started)
        );
        assert!(plan.hybrid.as_ref().expect("hybrid service").is_started());
        assert_eq!(plan.stop(), Ok(()));
        assert!(!plan.is_started());
        assert_eq!(
            plan.set.get(VpnProtocol::Tor).map(|s| s.status()),
            Some(ServiceLifecycle::Stopped)
        );
        assert!(!plan.hybrid.as_ref().expect("hybrid service").is_started());
    }

    #[test]
    fn service_plan_stop_fails_closed_when_not_started() {
        let protocols = vec![ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        }];
        let hybrid = HybridSelection {
            mode: HybridMode::TorOnly,
        };
        let mut plan = ServicePlan::from_selections(protocols, hybrid);
        assert_eq!(plan.stop(), Err(ServiceError::NotStarted));
        assert!(!plan.is_started());
    }

    #[test]
    fn service_plan_start_fails_closed_when_hybrid_tor_is_not_enabled() {
        let protocols = vec![ProtocolSelection {
            selected: VpnProtocol::Mesh,
            enabled: true,
        }];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let mut plan = ServicePlan::from_selections(protocols, hybrid);
        assert_eq!(plan.start(), Err(ServiceError::ProtocolNotEnabled));
    }

    #[test]
    fn service_plan_with_tor_with_mesh_has_a_hybrid() {
        let protocols = vec![
            ProtocolSelection {
                selected: VpnProtocol::Tor,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ];
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let plan = ServicePlan::from_selections(protocols, hybrid);
        let hybrid = plan.hybrid.expect("hybrid service");
        assert_eq!(hybrid.mode(), HybridMode::TorWithMesh);
        assert!(hybrid.tor().enabled);
        assert!(hybrid.mesh().expect("mesh service").enabled);
    }

    #[test]
    fn from_configs_builds_a_plan_for_wireguard() {
        let config =
            crate::wire_guard::parse_config("[Interface]\nPrivateKey = abc\nListenPort = 51820\n")
                .expect("valid config");
        let configs: Vec<Box<dyn ProtocolConfigSource>> = vec![Box::new(config)];
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(
            plan.set.get(VpnProtocol::WireGuard).map(|s| s.enabled),
            Some(true)
        );
        assert!(plan.hybrid.is_none());
    }

    #[test]
    fn from_configs_builds_a_plan_for_openvpn() {
        let config = crate::openvpn::parse_config("port = 1194\ndev tun\nca = /path/ca.crt\n")
            .expect("valid config");
        let configs: Vec<Box<dyn ProtocolConfigSource>> = vec![Box::new(config)];
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(
            plan.set.get(VpnProtocol::OpenVpn).map(|s| s.enabled),
            Some(true)
        );
        assert!(plan.hybrid.is_none());
    }

    #[test]
    fn from_configs_builds_a_plan_for_mesh() {
        let config = crate::mesh::parse_config("NodeID = node1\n").expect("valid config");
        let configs: Vec<Box<dyn ProtocolConfigSource>> = vec![Box::new(config)];
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(
            plan.set.get(VpnProtocol::Mesh).map(|s| s.enabled),
            Some(true)
        );
        assert!(plan.hybrid.is_none());
    }

    #[test]
    fn from_configs_builds_a_plan_for_ipcp() {
        let config = crate::ipcp::parse_config("AuthenticName = my-ipsec\n").expect("valid config");
        let configs: Vec<Box<dyn ProtocolConfigSource>> = vec![Box::new(config)];
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(
            plan.set.get(VpnProtocol::Ipcp).map(|s| s.enabled),
            Some(true)
        );
        assert!(plan.hybrid.is_none());
    }

    #[test]
    fn from_configs_builds_a_plan_for_l2tp() {
        let config = crate::l2tp::parse_config("ip range = 10.0.0.0/24\n").expect("valid config");
        let configs: Vec<Box<dyn ProtocolConfigSource>> = vec![Box::new(config)];
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(
            plan.set.get(VpnProtocol::L2tp).map(|s| s.enabled),
            Some(true)
        );
        assert!(plan.hybrid.is_none());
    }

    #[test]
    fn from_configs_with_no_configs_yields_an_empty_set() {
        let configs: Vec<Box<dyn ProtocolConfigSource>> = Vec::new();
        let plan = ServicePlan::from_configs(configs);
        assert_eq!(plan.set.get(VpnProtocol::Tor), None);
        assert!(plan.hybrid.is_none());
    }

    fn three_enabled_selections() -> Vec<ProtocolSelection> {
        vec![
            ProtocolSelection {
                selected: VpnProtocol::Tor,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            },
            ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            },
        ]
    }

    #[test]
    fn service_set_natural_order_without_jitter() {
        let set = ProtocolServiceSet::from_selections(three_enabled_selections());
        assert_eq!(set.service_order(), vec![0, 1, 2]);
        assert_eq!(set.jitter_seed(), None);
    }

    #[test]
    fn service_set_jitter_order_matches_shuffled_order() {
        let set = ProtocolServiceSet::from_selections(three_enabled_selections()).with_jitter(1);
        assert_eq!(set.jitter_seed(), Some(1));
        assert_eq!(set.service_order(), crate::jitter::shuffled_order(3, 1));
    }

    #[test]
    fn service_set_start_and_stop_with_jitter_touch_every_service() {
        let mut set =
            ProtocolServiceSet::from_selections(three_enabled_selections()).with_jitter(1);
        assert_eq!(set.start(), Ok(()));
        for service in set.iter() {
            assert_eq!(service.status(), ServiceLifecycle::Started);
        }
        assert_eq!(set.stop(), Ok(()));
        for service in set.iter() {
            assert_eq!(service.status(), ServiceLifecycle::Stopped);
        }
    }

    #[test]
    fn service_plan_with_jitter_propagates_to_set() {
        let plan = ServicePlan::from_selections(
            three_enabled_selections(),
            HybridSelection::default_selection(),
        )
        .with_jitter(9);
        assert_eq!(plan.jitter_seed(), Some(9));
        assert_eq!(plan.set.jitter_seed(), Some(9));
    }

    #[test]
    fn service_config_parse_builds_a_plan() {
        let text = "protocol = wireguard
protocol = mesh
hybrid = tor_with_mesh
circuit_policy = refresh
split_tunnel = ads.example.com direct
chain = tor vpn
";
        let config = ServiceConfig::parse(text).expect("valid config");
        assert_eq!(config.protocols.len(), 2);
        assert!(config.protocols.iter().all(|s| s.enabled));
        assert_eq!(config.hybrid.mode, HybridMode::TorWithMesh);
        assert_eq!(config.circuit_policy.policy, CircuitPolicy::Refresh);
        assert_eq!(config.split_tunnel.rules().len(), 1);
        assert_eq!(config.split_tunnel.rules()[0].target, SplitTarget::Direct);
        assert_eq!(config.chain.steps().len(), 2);
        let plan = config.into_plan();
        assert!(plan.set.get(VpnProtocol::WireGuard).is_some());
        assert!(plan.set.get(VpnProtocol::Mesh).is_some());
        let hybrid = plan.hybrid.expect("hybrid service");
        assert_eq!(hybrid.mode(), HybridMode::TorWithMesh);
        assert_eq!(plan.split_tunnel.rules().len(), 1);
        assert_eq!(plan.chain.steps().len(), 2);
    }

    #[test]
    fn service_config_parse_rejects_unknown_keys() {
        assert_eq!(
            ServiceConfig::parse("bogus = 1"),
            Err(ServiceConfigParseError::UnknownKey("bogus".to_string()))
        );
    }

    #[test]
    fn service_config_parse_rejects_malformed_lines() {
        assert_eq!(
            ServiceConfig::parse("protocol wireguard"),
            Err(ServiceConfigParseError::MalformedLine(
                "protocol wireguard".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_rejects_unknown_protocols() {
        assert_eq!(
            ServiceConfig::parse("protocol = commercial"),
            Err(ServiceConfigParseError::InvalidProtocol(
                "commercial".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_rejects_unknown_hybrid_modes() {
        assert_eq!(
            ServiceConfig::parse("hybrid = mesh_with_tor"),
            Err(ServiceConfigParseError::InvalidHybrid(
                "mesh_with_tor".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_rejects_unknown_circuit_policies() {
        assert_eq!(
            ServiceConfig::parse("circuit_policy = sometimes"),
            Err(ServiceConfigParseError::InvalidCircuitPolicy(
                "sometimes".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_rejects_unknown_split_targets() {
        assert_eq!(
            ServiceConfig::parse("split_tunnel = ads.example.com sometimes"),
            Err(ServiceConfigParseError::InvalidSplitTarget(
                "sometimes".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_rejects_unknown_chain_layers() {
        assert_eq!(
            ServiceConfig::parse("chain = tor satellite"),
            Err(ServiceConfigParseError::InvalidChainLayer(
                "satellite".to_string()
            ))
        );
    }

    #[test]
    fn service_config_parse_keeps_the_default_chain_when_no_layers_are_given() {
        let config = ServiceConfig::parse("chain =\n").expect("valid config");
        assert_eq!(config.chain.steps().len(), 1);
    }

    #[test]
    fn service_config_parse_reads_and_propagates_jitter_seeds() {
        let decimal = ServiceConfig::parse("jitter = 42\n").expect("valid config");
        assert_eq!(decimal.jitter_seed, Some(42));
        let plan = decimal.into_plan();
        assert_eq!(plan.jitter_seed(), Some(42));
        assert_eq!(plan.set.jitter_seed(), Some(42));

        let hex = ServiceConfig::parse("jitter = 0x1f\n").expect("valid config");
        assert_eq!(hex.jitter_seed, Some(0x1f));

        let default = ServiceConfig::parse("protocol = tor\n").expect("valid config");
        assert_eq!(default.jitter_seed, None);
        assert_eq!(default.into_plan().jitter_seed(), None);
    }

    #[test]
    fn service_config_parse_rejects_an_invalid_jitter_seed() {
        assert_eq!(
            ServiceConfig::parse("jitter = nope\n"),
            Err(ServiceConfigParseError::InvalidJitterSeed(
                "nope".to_string()
            ))
        );
        assert_eq!(
            ServiceConfig::parse("jitter = -1\n"),
            Err(ServiceConfigParseError::InvalidJitterSeed("-1".to_string()))
        );
        assert_eq!(
            ServiceConfig::parse("jitter = 0x\n"),
            Err(ServiceConfigParseError::InvalidJitterSeed("0x".to_string()))
        );
    }

    #[test]
    fn service_config_parse_reads_and_applies_jitter_rotation() {
        let config = ServiceConfig::parse("rotate_jitter = true\n").expect("valid config");
        assert!(config.rotate_jitter);
        let plan = config.into_plan();
        assert!(plan.jitter_rotation_enabled());

        let off = ServiceConfig::parse("rotate_jitter = false\n").expect("valid config");
        assert!(!off.rotate_jitter);
        assert!(!off.into_plan().jitter_rotation_enabled());

        let default = ServiceConfig::parse("protocol = tor\n").expect("valid config");
        assert!(!default.rotate_jitter);

        let both =
            ServiceConfig::parse("jitter = 5\nrotate_jitter = true\n").expect("valid config");
        assert!(both.rotate_jitter);
        let plan = both.into_plan();
        assert_eq!(plan.jitter_seed(), Some(5));
        assert!(plan.jitter_rotation_enabled());

        assert_eq!(
            ServiceConfig::parse("rotate_jitter = yes\n"),
            Err(ServiceConfigParseError::InvalidJitterRotation(
                "yes".to_string()
            ))
        );
    }

    #[test]
    fn plan_with_jitter_rotation_enables_rotation() {
        let plan = ServicePlan::from_selections(Vec::new(), HybridSelection::default_selection());
        assert!(!plan.jitter_rotation_enabled());
        let rotated = plan.with_jitter_rotation();
        assert!(rotated.jitter_rotation_enabled());
    }
}
