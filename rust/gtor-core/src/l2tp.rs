//! Minimal L2TP config parser.
//!
//! This parses a small subset: `ip range`, `ppp network`, and `subnet mask`.
//! It fails closed unless `ip range` is present.

use crate::protocol::VpnProtocol;
use crate::service::{service_for, ProtocolService};

/// A parsed L2TP configuration (minimal subset).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct L2tpConfig {
    pub ip_range: Option<String>,
    pub ppp_network: Option<String>,
    pub subnet_mask: Option<String>,
}

/// Error returned when an L2TP config is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum L2tpParseError {
    MissingIpRange,
}

/// Parses an L2TP config from text.
pub fn parse_config(text: &str) -> Result<L2tpConfig, L2tpParseError> {
    let mut ip_range: Option<String> = None;
    let mut ppp_network: Option<String> = None;
    let mut subnet_mask: Option<String> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "ip range" => ip_range = Some(v.trim().to_string()),
                "ppp network" => ppp_network = Some(v.trim().to_string()),
                "subnet mask" => subnet_mask = Some(v.trim().to_string()),
                _ => {}
            }
        }
    }

    let ip_range = ip_range.ok_or(L2tpParseError::MissingIpRange)?;

    Ok(L2tpConfig {
        ip_range: Some(ip_range),
        ppp_network,
        subnet_mask,
    })
}

impl L2tpConfig {
    /// The protocol service for this config: the L2TP protocol is enabled.
    pub fn service(&self) -> ProtocolService {
        service_for(VpnProtocol::L2tp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_sample_l2tp_config() {
        let text = "ip range = 10.0.0.0/24\nppp network = 10.0.0.0\nsubnet mask = 255.255.255.0\n";
        let config = parse_config(text).expect("valid config");
        assert_eq!(config.ip_range.as_deref(), Some("10.0.0.0/24"));
        assert_eq!(config.ppp_network.as_deref(), Some("10.0.0.0"));
        assert_eq!(config.subnet_mask.as_deref(), Some("255.255.255.0"));
    }

    #[test]
    fn rejects_missing_ip_range() {
        assert_eq!(
            parse_config("ppp network = 10.0.0.0\n"),
            Err(L2tpParseError::MissingIpRange)
        );
    }

    #[test]
    fn service_adapter_enables_the_protocol() {
        let config = parse_config("ip range = 10.0.0.0/24\n").expect("valid config");
        let service = config.service();
        assert_eq!(service.protocol, VpnProtocol::L2tp);
        assert!(service.enabled);
        assert_eq!(
            service.status(),
            crate::service::ServiceLifecycle::NotStarted
        );
    }
}
