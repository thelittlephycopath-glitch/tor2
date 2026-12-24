package org.torproject.vpn.features

/**
 * The circuit policies supported by the in-repo service layer.
 */
enum class CircuitPolicy {
    Reuse,
    NewCircuit,
    Refresh
}

/**
 * A circuit policy selection: the policy and whether it is explicitly enforced.
 *
 * Only [CircuitPolicy.Reuse] is the default; the others are opt-in.
 */
data class CircuitPolicySelection(
    val policy: CircuitPolicy,
    val force: Boolean
) {
    companion object {
        fun defaultSelection(): CircuitPolicySelection =
            CircuitPolicySelection(CircuitPolicy.Reuse, false)
    }
}
