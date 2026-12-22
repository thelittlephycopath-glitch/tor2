package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class AutomaticRecoveryPlannerTest {
    private val policy = RecoveryBackoffPolicy(
        baseDelayMillis = 1_000L,
        maximumDelayMillis = 60_000L,
        maximumAttempts = 3
    )

    @Test
    fun disabledNeverSchedules() {
        assertNull(
            AutomaticRecoveryPlanner.plan(
                enabled = false,
                attemptsSoFar = 0,
                backoffPolicy = policy
            )
        )
    }

    @Test
    fun attemptsAdvanceAndUseTheBackoffDelays() {
        assertEquals(
            AutomaticRecoveryPlan(nextAttempt = 1, delayMillis = 1_000L),
            AutomaticRecoveryPlanner.plan(enabled = true, attemptsSoFar = 0, backoffPolicy = policy)
        )
        assertEquals(
            AutomaticRecoveryPlan(nextAttempt = 3, delayMillis = 4_000L),
            AutomaticRecoveryPlanner.plan(enabled = true, attemptsSoFar = 2, backoffPolicy = policy)
        )
    }

    @Test
    fun exhaustedBudgetStopsScheduling() {
        assertNull(
            AutomaticRecoveryPlanner.plan(enabled = true, attemptsSoFar = 3, backoffPolicy = policy)
        )
    }

    @Test
    fun manualBridgeLinesAreRotatedWithoutLoss() {
        val lines = listOf("line-a", "line-b", "line-c")
        val plan = AutomaticRecoveryPlanner.plan(
            enabled = true,
            attemptsSoFar = 0,
            manualBridgeLines = lines,
            backoffPolicy = policy
        )

        assertEquals(listOf("line-b", "line-c", "line-a"), plan?.rotatedBridgeLines)
        assertEquals(lines.toSet(), plan?.rotatedBridgeLines?.toSet())
    }

    @Test
    fun singleOrEmptyBridgeListsAreNotRotated() {
        assertNull(
            AutomaticRecoveryPlanner.plan(
                enabled = true,
                attemptsSoFar = 0,
                manualBridgeLines = listOf("only-line"),
                backoffPolicy = policy
            )?.rotatedBridgeLines
        )
        assertNull(
            AutomaticRecoveryPlanner.plan(
                enabled = true,
                attemptsSoFar = 0,
                manualBridgeLines = emptyList(),
                backoffPolicy = policy
            )?.rotatedBridgeLines
        )
    }
}
