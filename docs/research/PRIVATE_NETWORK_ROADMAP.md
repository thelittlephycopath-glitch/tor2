# Private Network, Privacy, and Speed Roadmap (gtor)

Status: draft plan. Nothing here is promoted or claimed working until the linked gates pass.

## Implementation status (2026-12-22)

Landed in `main` via PR #29:

- Phase 0 privacy hardening: log redaction, no raw logcat ingestion, honest community privacy
  notice, README/install fixes, CI logging guard with fixtures, and the
  `AutonomyActionDispatcher` fail-closed seam.

Landed in `main` via PR #30:

- Privacy posture notification: after `TUNNEL_READY`, a read-only path snapshot produces a generic
  notification when Always-on VPN or lockdown is missing. No routing changes and no metadata.
- Lab overlay core: `OverlayAddressPlan`, `VirtualOverlaySwitch`, `OverlayEgressGuard`, unit tests,
  and a CI guard forbidding sockets/routing APIs in `overlay/` sources. Not yet wired to a
  `VpnService` mode.
- Opt-in automatic recovery: Configure toggle (default off) schedules bounded WorkManager retries
  with network constraint, single pending work, and attempt reset on success/manual start.

Landed in `main` via PRs #32-#34:

- Copyable-log hardening: exception messages and stack traces replaced by type-only logcat lines,
  plus CI rules forbidding `printStackTrace`/`stackTraceToString` and `${}` interpolation inside
  `addLog(...)`.
- Recovery refinements: the retry decision is a pure `AutomaticRecoveryPlanner`, manual bridge
  lines rotate per retry (order only), a notification explains the scheduled retry, stale pending
  retries are cancelled on success, and the posture notice is deduplicated per session.
- Overlay refinements: bounds-checked IPv4 header parse/forward with checksum verification, and a
  port cap that bounds broadcast fan-out.

Landed in `main` via PRs #37, #39, #40:

- `rust/gtor-core`: a dependency-free Rust mirror of the pure logic (overlay, recovery, autonomy
  core, leak gate) with adversarial-input tests, plus `rust/gtor-jni` and an optional JNI bridge:
  `BridgeLineRotation` uses the Rust implementation when the library loads and falls back to
  Kotlin otherwise.
- Trace hygiene: `FLAG_SECURE` on both activities, sensitive auto-expiring clipboard for copied
  logs.
- Sealed storage: bridge lines are AES-256-GCM sealed with an Android Keystore key (legacy values
  migrate on read; no plaintext downgrade).
- Cross-transport bridge failover (opt-in) between the built-in Snowflake and obfs4 transports.
- Overlay lab VPN mode (opt-in): captures only `10.255.0.0/24`, answers ICMP echo for one virtual
  host in-process, and never emits packets. The overlay package itself remains socket-free.
- `docs/PRIVACY_SECURITY_ARCHITECTURE.md`: trust boundaries, guards, and residual risks.

In review (feature branch):

- Premium privacy controls: per-app/per-request isolation *requests*, stealth transport
  profiles, a redacted health timeline, emergency stop, a diagnostic leak check, plain and
  passphrase-encrypted diagnostics export, and a battery-saver retry pause. See
  `docs/PRIVACY_FEATURES.md` for what each control can and cannot do.

Still open: real leak-verification evidence, traffic-release gating, paired speed measurements,
a stable release signing key, and APK release publication.

## Honest constraints

- **No VPN makes traffic "unseeable".** The ceiling for anonymity here is Tor's threat model.
  gtor cannot beat the Tor network, hide traffic patterns from a global adversary, or accelerate
  Tor relays. What the app controls is what it leaks *before* and *around* Tor: logs, backups,
  metadata, bridge selection, and reconnect behavior.
- **Speed:** the bulk of latency/throughput is Tor circuits and bridges. App-side wins are
  faster recovery, working-bridge reuse, and removing app overhead. Any speed claim needs a
  paired measurement in the same run; none is made yet.
- **"Our own network":** practical and buildable as a private overlay over Tor (onion services
  plus self-hosted bridges and an opt-in lab overlay). It is not a new anonymity network.

## Phase 0 — Privacy hardening (landing now)

- PR #17: lint fix (merged).
- PR #21: redact endpoint/relay/app metadata from the session log and startup diagnostics.
- PR #27: stop ingesting raw Onionmasq logcat into the copyable in-app log.
- PR #18: replace the inherited Tor Project privacy policy with a community-build notice and
  CI guards that forbid the false attribution.
- Follow-up: enforce the redaction rules in `scripts/verify_ci_security.sh` with fixtures so the
  raw-logcat/endpoint-metadata patterns cannot return.

## Phase 1 — Experimental autonomy becomes fail-closed execution

Current state: `AutonomyActionGate` suppresses almost every action (`ACTION_NOT_IMPLEMENTED`).
`AndroidLeakVerificationProbe` deliberately returns all-false enforcement evidence.

1. Add an `AutonomyActionDispatcher` owned by the VPN service, serialized on the service handler.
2. Implement the two always-approved fail-closed actions for real:
   - `KEEP_TRAFFIC_BLOCKED`: build the TUN without a route until the leak gate passes.
   - `SUPPRESS_COVER_TRAFFIC`: no cover traffic while unverified.
3. Implement `NOTIFY_USER` and `ALLOW_CAPTIVE_PORTAL_ONLY` behind explicit config flags.
4. Keep `RESTORE_VERIFIED_TUNNELED_TRAFFIC` blocked until the probe produces real evidence; do
   not fake the evidence booleans.
5. Unit tests: dispatcher serialization, gate-to-executor mapping, default-off behavior, and
   fail-closed regression tests (no traffic released on missing/stale/failed evidence).

## Phase 2 — Recovery and bridge failover executors

1. Wire `AutonomyRecoveryPlanner` / `RecoveryBackoffPolicy` into a real restart path that
   respects the backoff and single-pending-attempt guarantees.
2. Wire `BridgeHealthLedger` into bridge selection: remember only locally which bridge line
   last succeeded (no logging of bridge contents, no persistence beyond app-private prefs) and
   fail over to the next healthy line on repeated bootstrap failure.
3. Add tests for the planner/dispatcher and an offline CI check that bridge strings are never
   written to logs.

## Phase 3 — Speed (honest, measured)

1. Instrument bootstrap duration and recovery duration in the in-memory journal only.
2. Reduce reconnect latency: reuse the last working bridge line and skip redundant stops;
   keep the backoff bounded.
3. Remove app-side overhead on the connection path (no verbose log formatting when disabled,
   no per-event allocations in hot handlers).
4. Gate any change with a paired measurement on the emulator smoke harness; do not claim
   "accelerated internet" from unpaired single runs.

## Phase 4 — Private network of our own (lab-only overlay)

1. Userspace virtual L2 switch inside the app: virtual ports, ARP, strict per-port rate/TTL
   caps, broadcast emulation contained to the switch.
2. Address plan limited to RFC 2544 (`198.18.0.0/15`) or `10.255.0.0/24`; `255.255.255.255`
   never forwarded outside the switch.
3. Route only the overlay subnet in a separate experimental `VpnService` mode (default off);
   encapsulate overlay frames inside the Onionmasq tunnel.
4. Static CI guard: overlay routes must stay in the benchmark ranges; sockets must not escape
   to real interfaces.
5. Later: private services over Tor onion services plus self-hosted bridges, so testers get a
   private reachable space without exposing anything to the public internet.

## Phase 5 — Distribution

1. Re-enable the manual `build-apk` workflow on `main` after the privacy PRs land.
2. Produce debug-signed staging APKs from `main` and verify them on the emulator smoke job.
3. Publish a new release only with `publish_release=true`; keep the ephemeral-key warning.
