//! Hybrid Tor + mesh service selection.
//!
//! Tor remains the only default mode. The hybrid mode (`TorWithMesh`) is opt-in: it
//! models a setup where the mesh provides device-to-device transport while Tor still
//! creates circuits over the internet paths. This is a selection model only; no
//! mesh service is implemented yet.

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
}
