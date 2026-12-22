package org.torproject.vpn.autonomy

/**
 * A single bounded reconnect decision for the opt-in automatic recovery path.
 *
 * [rotatedBridgeLines] is non-null only when manual bridge lines should be reordered so the next
 * attempt starts with a different line. Rotation is a permutation: no line is dropped or altered.
 */
data class AutomaticRecoveryPlan(
    val nextAttempt: Int,
    val delayMillis: Long,
    val rotatedBridgeLines: List<String>? = null
) {
    init {
        require(nextAttempt > 0) { "Attempt must be positive" }
        require(delayMillis > 0L) { "Delay must be positive" }
    }
}

/**
 * Pure decision logic for the opt-in automatic recovery path.
 *
 * This planner never schedules work, touches preferences, or starts the VPN. The service owns
 * persistence and execution; this object only decides whether a retry is allowed and what it
 * should change. It defers to [RecoveryBackoffPolicy] for the bounded delay.
 */
object AutomaticRecoveryPlanner {
    fun plan(
        enabled: Boolean,
        attemptsSoFar: Int,
        manualBridgeLines: List<String> = emptyList(),
        backoffPolicy: RecoveryBackoffPolicy = RecoveryBackoffPolicy()
    ): AutomaticRecoveryPlan? {
        require(attemptsSoFar >= 0) { "Attempt count cannot be negative" }
        if (!enabled) return null

        val nextAttempt = attemptsSoFar + 1
        val delayMillis = backoffPolicy.delayBeforeAttempt(nextAttempt) ?: return null
        val rotated = if (manualBridgeLines.size > 1) {
            BridgeLineRotation.rotate(manualBridgeLines)
        } else {
            null
        }
        return AutomaticRecoveryPlan(
            nextAttempt = nextAttempt,
            delayMillis = delayMillis,
            rotatedBridgeLines = rotated
        )
    }
}
