package org.torproject.vpn.features

/**
 * The VPN protocols supported by the in-repo service layer.
 */
enum class VpnProtocol {
    Tor,
    WireGuard,
    OpenVpn,
    Ipcp,
    L2tp,
    Mesh,
    Commercial
}

/**
 * A protocol selection: which protocol is selected and whether it is enabled.
 *
 * Only [VpnProtocol.Tor] is the default; every other protocol is opt-in.
 */
data class ProtocolSelection(
    val selected: VpnProtocol,
    val enabled: Boolean
) {
    companion object {
        fun defaultSelection(): ProtocolSelection = ProtocolSelection(VpnProtocol.Tor, false)
    }
}
