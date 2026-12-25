//! Minimal IPsec config parser.
//!
//! This parses a small subset: `AuthenticName` and optionally `SecretSize`.
//! It fails closed unless `AuthenticName` is present.

use crate::protocol::VpnProtocol;
use crate::service::{service_for, ProtocolService};

/// A parsed IPsec configuration (minimal subset).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IpsecConfig {
    pub authentic_name: Option<String>,
    pub secret_size: Option<u32>,
}

/// Error returned when an IPsec config is invalid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IpsecParseError {
    MissingAuthenticName,
}

/// Parses an IPsec config from text.
pub fn parse_config(text: &str) -> Result<IpsecConfig, IpsecParseError> {
    let mut authentic_name: Option<String> = None;
    let mut secret_size: Option<u32> = None;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "AuthenticName" => authentic_name = Some(v.trim().to_string()),
                "SecretSize" => secret_size = v.trim().parse().ok(),
                _ => {}
            }
        }
    }

    let authentic_name = authentic_name.ok_or(IpsecParseError::MissingAuthenticName)?;

    Ok(IpsecConfig {
        authentic_name: Some(authentic_name),
        secret_size,
    })
}

impl IpsecConfig {
    /// The protocol service for this config: the IPsec protocol is enabled.
    pub fn service(&self) -> ProtocolService {
        service_for(VpnProtocol::Ipcp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_sample_ipcp_config() {
        let text = "AuthenticName = my-ipsec\nSecretSize = 256\n";
        let config = parse_config(text).expect("valid config");
        assert_eq!(config.authentic_name.as_deref(), Some("my-ipsec"));
        assert_eq!(config.secret_size, Some(256));
    }

    #[test]
    fn rejects_missing_authentic_name() {
        assert_eq!(
            parse_config("SecretSize = 256\n"),
            Err(IpsecParseError::MissingAuthenticName)
        );
    }

    #[test]
    fn service_adapter_enables_the_protocol() {
        let config = parse_config("AuthenticName = my-ipsec\n").expect("valid config");
        let service = config.service();
        assert_eq!(service.protocol, VpnProtocol::Ipcp);
        assert!(service.enabled);
        assert_eq!(
            service.status(),
            crate::service::ServiceLifecycle::NotStarted
        );
    }
}
