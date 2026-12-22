package org.torproject.vpn.autonomy

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class AutonomyActionDispatcherTest {
    private val dispatcher = AutonomyActionDispatcher()

    private class RecordingExecutor : AutonomyActionExecutor {
        val calls = ArrayList<String>()

        override fun keepTrafficBlocked() {
            calls += "keepTrafficBlocked"
        }

        override fun suppressCoverTraffic() {
            calls += "suppressCoverTraffic"
        }

        override fun notifyUser(action: AutonomyAction) {
            calls += "notifyUser:$action"
        }
    }

    private fun decision(vararg actions: AutonomyAction) = AutonomyDecision(
        profile = ProtectionProfile.HIGH,
        blockTrafficUntilTunnelVerified = true,
        allowCaptivePortalOnly = false,
        recommendBridgeFailover = false,
        recommendCircuitRefresh = false,
        coverTrafficAllowedByBudget = false,
        reasons = emptyList(),
        trafficReleaseEligible = false,
        recommendedActions = actions.toList()
    )

    @Test
    fun defaultConfigExecutesOnlyTheFailClosedSafetyActions() {
        val executor = RecordingExecutor()
        val result = dispatcher.dispatch(
            config = AutonomyConfig(),
            decision = decision(
                AutonomyAction.KEEP_TRAFFIC_BLOCKED,
                AutonomyAction.SUPPRESS_COVER_TRAFFIC,
                AutonomyAction.REQUEST_TUNNEL_RECONNECT,
                AutonomyAction.NOTIFY_USER
            ),
            leakVerificationResult = null,
            executor = executor
        )

        assertEquals(
            listOf(
                AutonomyAction.KEEP_TRAFFIC_BLOCKED,
                AutonomyAction.SUPPRESS_COVER_TRAFFIC
            ),
            result.executed
        )
        assertEquals(
            listOf("keepTrafficBlocked", "suppressCoverTraffic"),
            executor.calls
        )
        assertTrue(result.plan.approvedActions.contains(AutonomyAction.KEEP_TRAFFIC_BLOCKED))
        assertEquals(
            ActionSuppressionReason.AUTOMATION_DISABLED,
            result.plan.suppressedActions[AutonomyAction.REQUEST_TUNNEL_RECONNECT]
        )
    }

    @Test
    fun observeOnlyModeExecutesNoActions() {
        val executor = RecordingExecutor()
        val result = dispatcher.dispatch(
            config = AutonomyConfig(
                enabled = true,
                mode = AutonomyMode.OBSERVE_ONLY,
                automaticReconnect = true,
                coverTraffic = true
            ),
            decision = decision(
                AutonomyAction.REQUEST_TUNNEL_RECONNECT,
                AutonomyAction.NOTIFY_USER
            ),
            leakVerificationResult = null,
            executor = executor
        )

        assertTrue(result.executed.isEmpty())
        assertTrue(executor.calls.isEmpty())
        assertEquals(
            ActionSuppressionReason.OBSERVE_ONLY_MODE,
            result.plan.suppressedActions[AutonomyAction.REQUEST_TUNNEL_RECONNECT]
        )
    }

    @Test
    fun restoreWithoutVerifiedLeakEvidenceIsNeverDispatched() {
        val executor = RecordingExecutor()
        val failedEvidence = LeakVerificationEvidence(
            checkedAtElapsedRealtimeMillis = 1000L,
            ipv4DefaultRouteProtected = false,
            ipv6ContainedOrBlocked = false,
            dnsProtectedByTunnel = false,
            systemLockdownVerified = false,
            appRoutingVerified = false,
            sessionGeneration = 1L
        )
        val failedResult = LeakVerificationGate().evaluate(
            evidence = failedEvidence,
            nowElapsedRealtimeMillis = 1000L
        )
        val result = dispatcher.dispatch(
            config = AutonomyConfig(
                enabled = true,
                mode = AutonomyMode.GUARDED_AUTOMATION
            ),
            decision = decision(AutonomyAction.RESTORE_VERIFIED_TUNNELED_TRAFFIC),
            leakVerificationResult = failedResult,
            executor = executor
        )

        assertTrue(result.executed.isEmpty())
        assertTrue(executor.calls.isEmpty())
        assertEquals(
            ActionSuppressionReason.SAFETY_VERIFICATION_REQUIRED,
            result.plan.suppressedActions[AutonomyAction.RESTORE_VERIFIED_TUNNELED_TRAFFIC]
        )
    }
}
