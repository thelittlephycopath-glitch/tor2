//! Protocol selection model for the in-repo VPN service layer.
//!
//! This module records which VPN protocol is selected and whether it is explicitly enabled.
//! Only `Tor` is the default; every other protocol is opt-in.

/// The VPN protocols supported by the in-repo service layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VpnProtocol {
    Tor,
    WireGuard,
    OpenVpn,
    Ipcp,
    L2tp,
    Mesh,
    Commercial,
}

impl VpnProtocol {
    /// Lowercase wire label, matching a future Kotlin mirror.
    pub fn label(self) -> &'static str {
        match self {
            VpnProtocol::Tor => "tor",
            VpnProtocol::WireGuard => "wireguard",
            VpnProtocol::OpenVpn => "openvpn",
            VpnProtocol::Ipcp => "ipcp",
            VpnProtocol::L2tp => "l2tp",
            VpnProtocol::Mesh => "mesh",
            VpnProtocol::Commercial => "commercial",
        }
    }
}

/// A protocol selection: which protocol is selected and whether it is enabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProtocolSelection {
    pub selected: VpnProtocol,
    pub enabled: bool,
}

impl ProtocolSelection {
    /// The default selection: Tor, not explicitly enabled.
    pub fn default_selection() -> Self {
        Self {
            selected: VpnProtocol::Tor,
            enabled: false,
        }
    }

    /// Whether the selected protocol is Tor (the only default).
    pub fn is_default_protocol(&self) -> bool {
        self.selected == VpnProtocol::Tor
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_selection_is_tor_and_not_enabled() {
        let selection = ProtocolSelection::default_selection();
        assert_eq!(selection.selected, VpnProtocol::Tor);
        assert!(!selection.enabled);
        assert!(selection.is_default_protocol());
    }

    #[test]
    fn explicit_selection_can_enable_a_non_default_protocol() {
        let selection = ProtocolSelection {
            selected: VpnProtocol::WireGuard,
            enabled: true,
        };
        assert_eq!(selection.selected, VpnProtocol::WireGuard);
        assert!(selection.enabled);
        assert!(!selection.is_default_protocol());
    }
}
