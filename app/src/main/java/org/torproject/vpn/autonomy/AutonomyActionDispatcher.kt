package org.torproject.vpn.autonomy

/**
 * Platform hooks that can actually be enforced by the VPN service today.
 *
 * Every callback must either be a no-op or strictly reduce exposure; none of these callbacks may
 * establish routes, release traffic, or start/stop the tunnel. The default implementation is a
 * safe no-op so tests and callers without an executor cannot accidentally perform side effects.
 */
interface AutonomyActionExecutor {
    /** Keep the tunnel from carrying traffic while the session is unverified. */
    fun keepTrafficBlocked() {}

    /** Ensure no cover traffic is generated while verification is missing or failed. */
    fun suppressCoverTraffic() {}

    /** Show a metadata-free user notice for an approved action. */
    fun notifyUser(action: AutonomyAction) {}
}

data class AutonomyDispatchResult(
    val plan: AutonomyExecutionPlan,
    val executed: List<AutonomyAction>
)

/**
 * Single entry point that turns an advisory gate plan into calls on an executor.
 *
 * Only actions that the gate approves are dispatched. Suppressed actions are never executed.
 * Actions without an executor implementation remain suppressed by [AutonomyActionGate] and are
 * therefore not dispatched even if a future config enables their feature flag.
 */
class AutonomyActionDispatcher(
    private val gate: AutonomyActionGate = AutonomyActionGate()
) {
    fun dispatch(
        config: AutonomyConfig,
        decision: AutonomyDecision,
        leakVerificationResult: LeakVerificationResult?,
        executor: AutonomyActionExecutor
    ): AutonomyDispatchResult {
        val plan = gate.plan(config, decision, leakVerificationResult)
        val executed = ArrayList<AutonomyAction>()
        for (action in plan.approvedActions) {
            when (action) {
                AutonomyAction.KEEP_TRAFFIC_BLOCKED -> {
                    executor.keepTrafficBlocked()
                    executed += action
                }
                AutonomyAction.SUPPRESS_COVER_TRAFFIC -> {
                    executor.suppressCoverTraffic()
                    executed += action
                }
                else -> Unit
            }
        }
        return AutonomyDispatchResult(plan = plan, executed = executed)
    }
}
