package org.torproject.vpn.features

/** What to do after a failed connection attempt. */
sealed class RecoveryDecision {
    data class RetrySame(val delayMillis: Long) : RecoveryDecision()
    data class RotateTransport(val delayMillis: Long) : RecoveryDecision()
    object GiveUp : RecoveryDecision()
}

/**
 * Signal-based recovery policy v2.
 *
 * Unlike a blind retry loop, this rotates transports only on even attempts (after the first
 * retry) and always gives up at [maxAttempts]. The delay is capped so a hostile network cannot
 * stretch the backoff indefinitely.
 */
object RecoveryPolicyV2 {
    const val MAX_DELAY_MILLIS = 30_000L

    fun decide(attempt: Int, maxAttempts: Int, canRotateTransport: Boolean): RecoveryDecision {
        require(attempt >= 0) { "Attempt cannot be negative" }
        require(maxAttempts > 0) { "Max attempts must be positive" }
        if (attempt >= maxAttempts) return RecoveryDecision.GiveUp
        val delay = (1_000L shl attempt.coerceAtMost(6)).coerceAtMost(MAX_DELAY_MILLIS)
        return if (canRotateTransport && attempt > 0 && attempt % 2 == 0) {
            RecoveryDecision.RotateTransport(delay)
        } else {
            RecoveryDecision.RetrySame(delay)
        }
    }
}
