//! Ordered chain model: tunnel layers and transport steps.

/// A tunnel layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TunnelLayer {
    /// The Tor tunnel.
    Tor,
    /// A second VPN tunnel layer.
    Vpn,
}

/// A transport step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportStep {
    /// Direct, no transport layer.
    Direct,
    /// A bridge hop.
    Bridge,
    /// An obfuscation layer.
    Obfs4,
    /// A web-tunnel hop.
    WebTunnel,
}

/// One chain step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChainStep {
    /// Add a tunnel layer.
    Tunnel(TunnelLayer),
    /// Add a transport step.
    Transport(TransportStep),
}

/// An ordered chain selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainSelection {
    steps: Vec<ChainStep>,
}

impl ChainSelection {
    /// Creates a selection whose only step is `Transport(Direct)`.
    pub fn new() -> Self {
        Self {
            steps: vec![ChainStep::Transport(TransportStep::Direct)],
        }
    }

    /// Creates a selection whose steps are the given tunnel layers, in
    /// order (a double-VPN chain for example).
    pub fn with_layers(layers: Vec<TunnelLayer>) -> Self {
        Self {
            steps: layers.into_iter().map(ChainStep::Tunnel).collect(),
        }
    }

    /// Adds a step and returns the selection for chaining.
    pub fn step(mut self, step: ChainStep) -> Self {
        self.steps.push(step);
        self
    }

    /// Adds a tunnel layer and returns the selection for chaining.
    pub fn tunnel(self, layer: TunnelLayer) -> Self {
        self.step(ChainStep::Tunnel(layer))
    }

    /// Adds a transport step and returns the selection for chaining.
    pub fn transport(self, step: TransportStep) -> Self {
        self.step(ChainStep::Transport(step))
    }

    /// The ordered steps.
    pub fn steps(&self) -> &[ChainStep] {
        &self.steps
    }
}

impl Default for ChainSelection {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_steps_are_a_single_direct_transport() {
        let selection = ChainSelection::new();
        assert_eq!(
            selection.steps(),
            &[ChainStep::Transport(TransportStep::Direct)]
        );
    }

    #[test]
    fn with_layers_builds_a_double_vpn_chain_in_order() {
        let selection = ChainSelection::with_layers(vec![TunnelLayer::Tor, TunnelLayer::Vpn]);
        assert_eq!(
            selection.steps(),
            &[
                ChainStep::Tunnel(TunnelLayer::Tor),
                ChainStep::Tunnel(TunnelLayer::Vpn),
            ]
        );
    }

    #[test]
    fn builders_append_steps_in_order() {
        let selection = ChainSelection::new()
            .transport(TransportStep::Bridge)
            .tunnel(TunnelLayer::Tor)
            .step(ChainStep::Transport(TransportStep::Obfs4))
            .transport(TransportStep::WebTunnel);
        assert_eq!(
            selection.steps(),
            &[
                ChainStep::Transport(TransportStep::Direct),
                ChainStep::Transport(TransportStep::Bridge),
                ChainStep::Tunnel(TunnelLayer::Tor),
                ChainStep::Transport(TransportStep::Obfs4),
                ChainStep::Transport(TransportStep::WebTunnel),
            ]
        );
    }

    #[test]
    fn steps_returns_the_stored_steps() {
        let selection = ChainSelection::with_layers(vec![TunnelLayer::Vpn]);
        let stored: &[ChainStep] = selection.steps();
        assert_eq!(stored, &[ChainStep::Tunnel(TunnelLayer::Vpn)]);
    }
}
