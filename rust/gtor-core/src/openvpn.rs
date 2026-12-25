//! Minimal OpenVPN config parser.
//!
//! This parses the common subset used by our in-repo service layer: `ca`, `cert`, `key`,
//! `port`, and `dev tun`. It fails closed unless at least one of `ca` or (`cert` and
//! `key`) is present.

use crate::protocol::VpnProtocol;
use crate::service::{service_for, ProtocolService};

/// A parsed OpenVPN configuration (minimal subset).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenVpnConfig {
    pub ca: Option<String>,
    pub cert: Option<String>,
    pub key: Option<String>,
    pub port: Option<u16>,
    pub dev_tun: bool,
}

/// Error returned when an OpenVPN config is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpenVpnParseError {
    MissingCredentials,
}

/// Parses an OpenVPN config from text.
pub fn parse_config(text: &str) -> Result<OpenVpnConfig, OpenVpnParseError> {
    let mut ca: Option<String> = None;
    let mut cert: Option<String> = None;
    let mut key: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut dev_tun = false;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with("dev ") && !line.contains('=') {
            if line.trim() == "dev tun" {
                dev_tun = true;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "ca" => ca = Some(v.trim().to_string()),
                "cert" => cert = Some(v.trim().to_string()),
                "key" => key = Some(v.trim().to_string()),
                "port" => {
                    port = v.trim().parse().ok();
                }
                _ => {}
            }
        }
    }

    let has_ca = ca.is_some();
    let has_cert_and_key = cert.is_some() && key.is_some();
    if !has_ca && !has_cert_and_key {
        return Err(OpenVpnParseError::MissingCredentials);
    }

    Ok(OpenVpnConfig {
        ca,
        cert,
        key,
        port,
        dev_tun,
    })
}

impl OpenVpnConfig {
    /// The protocol service for this config: the OpenVPN protocol is enabled.
    pub fn service(&self) -> ProtocolService {
        service_for(VpnProtocol::OpenVpn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
port = 1194
dev tun
ca = /path/ca.crt
";

    #[test]
    fn parses_a_sample_openvpn_config() {
        let config = parse_config(SAMPLE).expect("valid config");
        assert_eq!(config.port, Some(1194));
        assert!(config.dev_tun);
        assert_eq!(config.ca.as_deref(), Some("/path/ca.crt"));
        assert!(config.cert.is_none());
        assert!(config.key.is_none());
    }

    #[test]
    fn rejects_missing_credentials() {
        assert_eq!(
            parse_config("port = 1194\ndev tun\n"),
            Err(OpenVpnParseError::MissingCredentials)
        );
    }

    #[test]
    fn service_adapter_enables_the_protocol() {
        let config = parse_config(SAMPLE).expect("valid config");
        let service = config.service();
        assert_eq!(service.protocol, VpnProtocol::OpenVpn);
        assert!(service.enabled);
        assert_eq!(
            service.status(),
            crate::service::ServiceLifecycle::NotStarted
        );
    }
}
