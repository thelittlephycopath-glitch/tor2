//! Minimal WireGuard config parser.
//!
//! This parses the common subset used by our in-repo service layer: an `[Interface]` section
//! with a `PrivateKey`, an optional `ListenPort`, and zero or more `[Peer]` sections each with
//! at least a `PublicKey`. Unknown lines are ignored; malformed input fails closed.

use crate::protocol::VpnProtocol;
use crate::service::{service_for, ProtocolService};

/// A parsed WireGuard configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireGuardConfig {
    pub private_key: String,
    pub listen_port: u16,
    pub address: Option<String>,
    pub peers: Vec<WireGuardPeer>,
}

/// One WireGuard peer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireGuardPeer {
    pub public_key: String,
    pub allowed_ips: Option<String>,
    pub endpoint: Option<String>,
}

/// Error returned when a WireGuard config is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireGuardParseError {
    MissingPrivateKey,
    MissingPublicKey,
    InvalidListenPort,
}

/// Parses a WireGuard config from text.
pub fn parse_config(text: &str) -> Result<WireGuardConfig, WireGuardParseError> {
    let mut private_key: Option<String> = None;
    let mut listen_port: u16 = 0;
    let mut address: Option<String> = None;
    let mut peers: Vec<WireGuardPeer> = Vec::new();
    let mut current_peer: Option<WireGuardPeer> = None;
    let mut section = String::new();

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            if let Some(peer) = current_peer.take() {
                if peer.public_key.is_empty() {
                    return Err(WireGuardParseError::MissingPublicKey);
                }
                peers.push(peer);
            }
            section = line[1..line.len() - 1].to_string();
            if section == "Peer" {
                current_peer = Some(WireGuardPeer {
                    public_key: String::new(),
                    allowed_ips: None,
                    endpoint: None,
                });
            }
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            let value = value.trim();
            match (section.as_str(), key) {
                ("Interface", "PrivateKey") => private_key = Some(value.to_string()),
                ("Interface", "ListenPort") => {
                    listen_port = value
                        .parse()
                        .map_err(|_| WireGuardParseError::InvalidListenPort)?;
                }
                ("Interface", "Address") => address = Some(value.to_string()),
                ("Peer", "PublicKey") => {
                    if let Some(peer) = current_peer.as_mut() {
                        peer.public_key = value.to_string();
                    }
                }
                ("Peer", "AllowedIPs") => {
                    if let Some(peer) = current_peer.as_mut() {
                        peer.allowed_ips = Some(value.to_string());
                    }
                }
                ("Peer", "Endpoint") => {
                    if let Some(peer) = current_peer.as_mut() {
                        peer.endpoint = Some(value.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    if let Some(peer) = current_peer.take() {
        if peer.public_key.is_empty() {
            return Err(WireGuardParseError::MissingPublicKey);
        }
        peers.push(peer);
    }

    let private_key = private_key.ok_or(WireGuardParseError::MissingPrivateKey)?;

    Ok(WireGuardConfig {
        private_key,
        listen_port,
        address,
        peers,
    })
}

impl WireGuardConfig {
    /// The protocol service for this config: the WireGuard protocol is enabled.
    pub fn service(&self) -> ProtocolService {
        service_for(VpnProtocol::WireGuard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
[Interface]
PrivateKey = abc
ListenPort = 51820
Address = 10.0.0.1/24

[Peer]
PublicKey = def
AllowedIPs = 10.0.0.2/32
Endpoint = 1.2.3.4:1234
";

    #[test]
    fn parses_a_sample_wireguard_config() {
        let config = parse_config(SAMPLE).expect("valid config");
        assert_eq!(config.private_key, "abc");
        assert_eq!(config.listen_port, 51820);
        assert_eq!(config.address.as_deref(), Some("10.0.0.1/24"));
        assert_eq!(config.peers.len(), 1);
        assert_eq!(config.peers[0].public_key, "def");
        assert_eq!(config.peers[0].allowed_ips.as_deref(), Some("10.0.0.2/32"));
        assert_eq!(config.peers[0].endpoint.as_deref(), Some("1.2.3.4:1234"));
    }

    #[test]
    fn rejects_missing_private_key() {
        assert_eq!(
            parse_config("[Interface]\nListenPort = 51820\n"),
            Err(WireGuardParseError::MissingPrivateKey)
        );
    }

    #[test]
    fn rejects_peer_without_public_key() {
        let text = "[Interface]\nPrivateKey = abc\n\n[Peer]\nAllowedIPs = 10.0.0.2/32\n";
        assert_eq!(
            parse_config(text),
            Err(WireGuardParseError::MissingPublicKey)
        );
    }

    #[test]
    fn service_adapter_enables_the_protocol() {
        let config = parse_config(SAMPLE).expect("valid config");
        let service = config.service();
        assert_eq!(service.protocol, VpnProtocol::WireGuard);
        assert!(service.enabled);
        assert_eq!(
            service.status(),
            crate::service::ServiceLifecycle::NotStarted
        );
    }
}
