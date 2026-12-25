//! Pure protocol service lifecycle model.
//!
//! This models when a protocol service is started or stopped for a selected
//! protocol. It performs no I/O: no Android APIs, no JNI, no sockets, no file
//! system. The embedder wires the actual startup for each protocol; this
//! module only tracks the model state. A service can only be started when its
//! protocol is enabled; extra protocols are opt-in, and Tor stays the only
//! default.

use crate::protocol::{ProtocolSelection, VpnProtocol};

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
}

impl ProtocolService {
    /// The default selection: Tor, not enabled, NotStarted.
    pub fn default_selection() -> Self {
        Self {
            protocol: VpnProtocol::Tor,
            enabled: false,
            lifecycle: ServiceLifecycle::NotStarted,
        }
    }

    /// Builds a service selection from a protocol selection.
    pub fn from_selection(selection: ProtocolSelection) -> Self {
        Self {
            protocol: selection.selected,
            enabled: selection.enabled,
            lifecycle: ServiceLifecycle::NotStarted,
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
}

/// The ProtocolService for a protocol, with that protocol enabled.
pub fn service_for(protocol: VpnProtocol) -> ProtocolService {
    ProtocolService::from_selection(ProtocolSelection {
        selected: protocol,
        enabled: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn stop_succeeds_once_after_start() {
        let mut service = ProtocolService {
            protocol: VpnProtocol::WireGuard,
            enabled: true,
            lifecycle: ServiceLifecycle::NotStarted,
        };
        assert_eq!(service.start(), Ok(()));
        assert_eq!(service.stop(), Ok(()));
        assert_eq!(service.status(), ServiceLifecycle::Stopped);
        assert_eq!(service.stop(), Err(ServiceError::NotStarted));
    }
}
