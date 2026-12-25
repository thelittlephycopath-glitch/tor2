//! Minimal mesh config parser.
//!
//! This parses a small subset: `NodeID`, optionally `Subnet` and `Relay`.

use crate::protocol::VpnProtocol;
use crate::service::{service_for, ProtocolService};

/// A parsed mesh configuration (minimal subset).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshConfig {
    pub node_id: String,
    pub subnet: Option<String>,
    pub relay: Option<String>,
}

/// Error returned when a mesh config is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshParseError {
    MissingNodeId,
}

/// Parses a mesh config from text.
pub fn parse_config(text: &str) -> Result<MeshConfig, MeshParseError> {
    let mut node_id: Option<String> = None;
    let mut subnet: Option<String> = None;
    let mut relay: Option<String> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "NodeID" => node_id = Some(v.trim().to_string()),
                "Subnet" => subnet = Some(v.trim().to_string()),
                "Relay" => relay = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }

    let node_id = node_id.ok_or(MeshParseError::MissingNodeId)?;

    Ok(MeshConfig {
        node_id,
        subnet,
        relay,
    })
}

impl MeshConfig {
    /// The protocol service for this config: the Mesh protocol is enabled.
    pub fn service(&self) -> ProtocolService {
        service_for(VpnProtocol::Mesh)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_sample_mesh_config() {
        let text = "NodeID = node1\nSubnet = 10.0.0.0/24\nRelay = relay1\n";
        let config = parse_config(text).expect("valid config");
        assert_eq!(config.node_id, "node1");
        assert_eq!(config.subnet.as_deref(), Some("10.0.0.0/24"));
        assert_eq!(config.relay.as_deref(), Some("relay1"));
    }

    #[test]
    fn rejects_missing_node_id() {
        assert_eq!(
            parse_config("Subnet = 10.0.0.0/24\n"),
            Err(MeshParseError::MissingNodeId)
        );
    }

    #[test]
    fn service_adapter_enables_the_protocol() {
        let config = parse_config("NodeID = node1\n").expect("valid config");
        let service = config.service();
        assert_eq!(service.protocol, VpnProtocol::Mesh);
        assert!(service.enabled);
        assert_eq!(
            service.status(),
            crate::service::ServiceLifecycle::NotStarted
        );
    }
}
