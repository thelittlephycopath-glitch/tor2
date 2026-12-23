package org.torproject.vpn.autonomy

/**
 * Chooses the next built-in bridge transport after a failed attempt, using the session's
 * measured transport outcomes instead of blindly flipping.
 *
 * This only shortens the path back to a working Tor connection; it never bypasses Tor or changes
 * how traffic is routed, and it makes no claim about Tor throughput.
 */
object BridgeTransportSelector {
    /** Built-in transports the app can actually switch between. */
    val BUILT_IN: Set<Transport> = setOf(Transport.SNOWFLAKE, Transport.OBFS4)

    /**
     * Picks the best eligible candidate.
     *
     * @param current the transport that just failed; never returned.
     * @param rankedCandidates best-first candidates from the policy engine.
     * @param available transports that can be selected in this build.
     * @return the best transport, or null when no measured candidate is eligible (the caller
     *   should then fall back to a simple flip).
     */
    fun next(
        current: Transport,
        rankedCandidates: List<BridgeCandidate>,
        available: Set<Transport> = BUILT_IN
    ): Transport? = rankedCandidates
        .asSequence()
        .filter { it.transport in available }
        .filter { it.transport != current }
        .filterNot { it.knownBlocked }
        .map { it.transport }
        .firstOrNull()
}
