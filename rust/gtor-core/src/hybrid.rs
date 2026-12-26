//! Hybrid Tor + mesh service selection and composition.
//!
//! Tor remains the only default mode. The hybrid mode (`TorWithMesh`) is opt-in: it
//! models a setup where the mesh provides device-to-device transport while Tor still
//! creates circuits over the internet paths. This module selects that mode and
//! composes the Tor service with the mesh service; no mesh service exists yet.

use crate::circuit_policy::CircuitPolicySelection;
use crate::protocol::{ProtocolSelection, VpnProtocol};
use crate::service::{ProtocolService, ServiceError, ServiceLifecycle};

/// The hybrid modes supported by the in-repo service layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HybridMode {
    /// Tor only: Tor is the default and only default mode.
    TorOnly,
    /// Tor plus Mesh: the mesh provides device-to-device transport while Tor
    /// still handles internet circuits. Opt-in.
    TorWithMesh,
}

/// A hybrid selection: which hybrid mode is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HybridSelection {
    pub mode: HybridMode,
}

impl HybridSelection {
    /// The default selection: `TorOnly` (Tor remains the only default).
    pub fn default_selection() -> Self {
        Self {
            mode: HybridMode::TorOnly,
        }
    }
}

/// A hybrid service: the Tor service plus, in the `TorWithMesh` mode, the mesh service.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HybridService {
    /// The hybrid mode this service was built for.
    pub mode: HybridMode,
    /// The Tor service.
    pub tor: ProtocolService,
    /// The mesh service; present only in the `TorWithMesh` mode.
    pub mesh: Option<ProtocolService>,
}

impl HybridService {
    /// The default: `TorOnly`, with the default Tor service selection.
    pub fn default_selection() -> Self {
        Self {
            mode: HybridMode::TorOnly,
            tor: ProtocolService::default_selection(),
            mesh: None,
        }
    }

    /// The `TorWithMesh` mode: the Tor service plus the mesh service.
    pub fn tor_with_mesh() -> Self {
        Self {
            mode: HybridMode::TorWithMesh,
            tor: ProtocolService::default_selection(),
            mesh: Some(ProtocolService::from_selection(ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: false,
            })),
        }
    }

    /// Builds a hybrid service from a hybrid selection.
    pub fn from_selection(selection: HybridSelection) -> Self {
        match selection.mode {
            HybridMode::TorOnly => Self {
                mode: HybridMode::TorOnly,
                tor: ProtocolService::from_selection(ProtocolSelection::default_selection()),
                mesh: None,
            },
            HybridMode::TorWithMesh => Self {
                mode: HybridMode::TorWithMesh,
                tor: ProtocolService::from_selection(ProtocolSelection::default_selection()),
                mesh: Some(ProtocolService::from_selection(ProtocolSelection {
                    selected: VpnProtocol::Mesh,
                    enabled: false,
                })),
            },
        }
    }

    /// Builds a hybrid service from a hybrid selection and protocol
    /// selections. The Tor service comes from the protocol selection for
    /// Tor (defaulting to the default Tor selection); in the `TorWithMesh`
    /// mode the mesh service comes from the protocol selection for Mesh
    /// (defaulting to a disabled mesh service).
    pub fn from_selections(
        hybrid: HybridSelection,
        protocols: impl IntoIterator<Item = ProtocolSelection>,
        circuit_policy: CircuitPolicySelection,
    ) -> Self {
        let mut tor_selection = ProtocolSelection::default_selection();
        let mut mesh_selection = ProtocolSelection {
            selected: VpnProtocol::Mesh,
            enabled: false,
        };
        for selection in protocols {
            match selection.selected {
                VpnProtocol::Tor => tor_selection = selection,
                VpnProtocol::Mesh => mesh_selection = selection,
                _ => {}
            }
        }
        let mode = hybrid.mode;
        let tor =
            ProtocolService::from_selection(tor_selection).apply_circuit_policy(circuit_policy);
        let mesh = if mode == HybridMode::TorWithMesh {
            Some(
                ProtocolService::from_selection(mesh_selection)
                    .apply_circuit_policy(circuit_policy),
            )
        } else {
            None
        };
        Self { mode, tor, mesh }
    }

    /// The hybrid mode.
    pub fn mode(&self) -> HybridMode {
        self.mode
    }

    /// The Tor service.
    pub fn tor(&self) -> &ProtocolService {
        &self.tor
    }

    /// The mesh service, if present in the `TorWithMesh` mode.
    pub fn mesh(&self) -> Option<&ProtocolService> {
        self.mesh.as_ref()
    }

    /// Applies a circuit policy to the Tor service and the mesh service
    /// (if present).
    pub fn with_circuit_policy(self, circuit_policy: CircuitPolicySelection) -> Self {
        Self {
            mode: self.mode,
            tor: self.tor.apply_circuit_policy(circuit_policy),
            mesh: self.mesh.map(|m| m.apply_circuit_policy(circuit_policy)),
        }
    }

    /// Start the Tor service and, in the `TorWithMesh` mode, the mesh service.
    /// Fails closed: the Tor service must be enabled, and the mesh service
    /// must be enabled when present.
    pub fn start(&mut self) -> Result<(), ServiceError> {
        self.tor.start()?;
        if let Some(mesh) = &mut self.mesh {
            mesh.start()?;
        }
        Ok(())
    }

    /// Stop the mesh service (if present) and then the Tor service.
    /// Fails closed unless the service being stopped is started.
    pub fn stop(&mut self) -> Result<(), ServiceError> {
        if let Some(mesh) = &mut self.mesh {
            mesh.stop()?;
        }
        self.tor.stop()
    }

    /// Whether the Tor service is started and the mesh service, when
    /// present, is started too.
    pub fn is_started(&self) -> bool {
        self.tor.status() == ServiceLifecycle::Started
            && match &self.mesh {
                Some(mesh) => mesh.status() == ServiceLifecycle::Started,
                None => true,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_selection_is_tor_only() {
        let selection = HybridSelection::default_selection();
        assert_eq!(selection.mode, HybridMode::TorOnly);
    }

    #[test]
    fn tor_with_mesh_can_be_selected_explicitly() {
        let selection = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        assert_eq!(selection.mode, HybridMode::TorWithMesh);
    }

    #[test]
    fn default_service_is_tor_only_with_no_mesh() {
        let service = HybridService::default_selection();
        assert_eq!(service.mode(), HybridMode::TorOnly);
        assert!(service.mesh().is_none());
        assert_eq!(service.tor().protocol, VpnProtocol::Tor);
        assert!(!service.tor().enabled);
    }

    #[test]
    fn tor_with_mesh_service_has_a_mesh_service() {
        let service = HybridService::tor_with_mesh();
        assert_eq!(service.mode(), HybridMode::TorWithMesh);
        let mesh = service.mesh().expect("mesh service in TorWithMesh mode");
        assert_eq!(mesh.protocol, VpnProtocol::Mesh);
        assert!(!mesh.enabled);
    }

    #[test]
    fn with_circuit_policy_applies_to_tor_and_mesh_services() {
        let mut service = HybridService::tor_with_mesh();
        service.tor.enabled = true;
        service.mesh.as_mut().expect("mesh service").enabled = true;
        let selection = CircuitPolicySelection {
            policy: crate::circuit_policy::CircuitPolicy::Refresh,
            force: true,
        };
        let service = service.with_circuit_policy(selection);
        assert_eq!(
            service.tor().circuit_policy.policy,
            crate::circuit_policy::CircuitPolicy::Refresh
        );
        assert_eq!(
            service.mesh().expect("mesh service").circuit_policy.policy,
            crate::circuit_policy::CircuitPolicy::Refresh
        );
        assert!(service.tor().enabled);
        assert!(service.mesh().expect("mesh service").enabled);
    }

    #[test]
    fn default_circuit_policy_stays_reuse_without_applying() {
        let service = HybridService::tor_with_mesh();
        let default = CircuitPolicySelection::default_selection();
        assert_eq!(service.tor().circuit_policy, default);
        assert_eq!(
            service.mesh().expect("mesh service").circuit_policy,
            default
        );
    }

    #[test]
    fn from_selection_builds_a_service_from_a_selection() {
        let service = HybridService::from_selection(HybridSelection {
            mode: HybridMode::TorWithMesh,
        });
        assert_eq!(service.mode(), HybridMode::TorWithMesh);
        assert!(service.mesh().is_some());
    }

    #[test]
    fn start_fails_closed_when_the_tor_service_is_not_enabled() {
        let mut service = HybridService::default_selection();
        assert_eq!(service.start(), Err(ServiceError::ProtocolNotEnabled));
    }

    #[test]
    fn start_and_stop_with_enabled_services() {
        let mut service = HybridService::tor_with_mesh();
        service.tor.enabled = true;
        service.mesh.as_mut().expect("mesh service").enabled = true;
        assert_eq!(service.start(), Ok(()));
        assert_eq!(
            service.tor().status(),
            crate::service::ServiceLifecycle::Started
        );
        let mesh = service.mesh().expect("mesh service");
        assert_eq!(mesh.status(), crate::service::ServiceLifecycle::Started);
        assert_eq!(service.stop(), Ok(()));
        assert_eq!(
            service.tor().status(),
            crate::service::ServiceLifecycle::Stopped
        );
        let mesh = service.mesh().expect("mesh service");
        assert_eq!(mesh.status(), crate::service::ServiceLifecycle::Stopped);
        assert_eq!(service.stop(), Err(ServiceError::NotStarted));
    }

    #[test]
    fn is_started_tracks_tor_and_mesh_services() {
        let mut service = HybridService::tor_with_mesh();
        assert!(!service.is_started());
        service.tor.enabled = true;
        let mesh = service.mesh.as_mut().expect("mesh service");
        mesh.enabled = true;
        assert!(!service.is_started());
        assert_eq!(service.start(), Ok(()));
        assert!(service.is_started());
        assert_eq!(service.stop(), Ok(()));
        assert!(!service.is_started());

        let mut tor_only = HybridService::from_selection(HybridSelection {
            mode: HybridMode::TorOnly,
        });
        tor_only.tor.enabled = true;
        assert_eq!(tor_only.start(), Ok(()));
        assert!(tor_only.is_started());

        service.tor.enabled = true;
        let mesh = service.mesh.as_mut().expect("mesh service");
        mesh.enabled = true;
        assert_eq!(service.start(), Ok(()));
        assert!(service.is_started());
        assert_eq!(service.mesh.as_mut().expect("mesh service").stop(), Ok(()));
        assert!(!service.is_started());
    }

    #[test]
    fn from_selections_reflects_the_protocol_selections() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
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
        let service = HybridService::from_selections(
            hybrid,
            protocols,
            CircuitPolicySelection::default_selection(),
        );
        assert_eq!(service.mode(), HybridMode::TorWithMesh);
        assert!(service.tor().enabled);
        assert!(service.mesh().expect("mesh service").enabled);
    }

    #[test]
    fn from_selections_applies_the_circuit_policy_to_tor_and_mesh_services() {
        let hybrid = HybridSelection {
            mode: HybridMode::TorWithMesh,
        };
        let policy = CircuitPolicySelection {
            policy: crate::circuit_policy::CircuitPolicy::NewCircuit,
            force: true,
        };
        let service = HybridService::from_selections(hybrid, Vec::new(), policy);
        assert_eq!(
            service.tor().circuit_policy.policy,
            crate::circuit_policy::CircuitPolicy::NewCircuit
        );
        assert_eq!(
            service.mesh().expect("mesh service").circuit_policy.policy,
            crate::circuit_policy::CircuitPolicy::NewCircuit
        );
    }
}
