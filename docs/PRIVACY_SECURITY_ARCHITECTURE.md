# Privacy and Security Architecture (gtor community build)

This document describes what the app controls, what it explicitly does not control, and which
risks remain. It is a map for contributors and auditors, not a security guarantee.

## Trust boundaries

| Layer | Trusted for | Not trusted for |
| --- | --- | --- |
| Android OS / VpnService | Routing, per-app allow/deny, always-on and lockdown | Proving that no packet leaks |
| Onionmasq native library | Tor connection, bridges, SOCKS/transparent proxy | Producing metadata-free diagnostics text |
| Tor network | Onion routing, exit traffic | Anonymity against a global adversary; speed |
| App UI layer | Preferences, notifications, session log | Enforcing packet policy on its own |

The app cannot verify packet enforcement by itself. `LeakVerificationGate` therefore only accepts
independently measured evidence, and `AutonomyActionGate` keeps traffic-release actions suppressed
until such evidence exists. Today the evidence producer deliberately reports unverified controls as
false, so traffic-release automation stays disabled.

## What the app controls

- **Logging.** The copyable in-app log contains only static or type-only lines: no endpoint
  addresses, relay identities, app identifiers, exception messages, or raw native logcat. Logcat
  lines likewise avoid app identities and exception messages.
- **Backups.** Backups and device transfer are disabled, and the opt-in network-learning file is
  additionally excluded by explicit rules.
- **Preferences.** Stored privately in the app sandbox (`bridge lines`, exit country, toggles).
- **Notifications.** The foreground status notification, a private-DNS error notice, a privacy
  posture reminder (generic, no network names), and an automatic-recovery notice.
- **Automatic recovery (opt-in, default off).** Bounded, unique WorkManager retries with a network
  constraint. Attempts reset on success or manual start; pending work is cancelled on stop, revoke,
  or when the toggle is turned off. A retry only restarts the normal VPN path; it never releases
  traffic outside the tunnel.
- **Lab overlay (not exposed in the UI).** A pure userspace switch restricted to RFC 2544
  (`198.18.0.0/15`) and `10.255.0.0/24`, with a port cap, per-port rate window, hop limit, and
  bounds-checked IPv4 parsing. It opens no sockets and is not wired to any `VpnService` mode.

## Rust core

`rust/gtor-core` mirrors the Android-free logic - overlay address plan, switch, IPv4 handling,
recovery planning, bridge-line classification and health learning, bridge ranking, circuit-refresh
planning, and the leak gate - in a dependency-free crate with adversarial-input tests. It is not
wired into the app: the Kotlin implementation remains the shipping one until a reviewed JNI
bridge exists. The Tor engine underneath is already Rust (Onionmasq/Arti). Android platform APIs
(Activities, `VpnService`, notifications, WorkManager, preferences) remain Kotlin regardless.

## CI guards

`scripts/verify_ci_security.sh` (fixtures in `scripts/test_ci_security.sh`) enforces:

- Actions pinned to full commit SHAs with version comments.
- APK build and release publication require explicit manual opt-ins.
- Upstream source import is restricted to non-main branches with a validated commit.
- Backup exclusions and the community privacy notice (both Markdown and bundled HTML).
- No sensitive-logging patterns in VPN sources.
- No `printStackTrace`/`stackTraceToString` anywhere in app sources.
- No `${}` interpolation inside `addLog(...)` calls (line-based best-effort).
- No socket or routing APIs in `overlay/` sources.

## Residual risks and limits

- **No complete anonymity.** Traffic analysis, a global adversary, compromised exit relays, and
  the Tor network's own limits are outside this app's control.
- **Native-provided text.** Bootstrap status text from Onionmasq is still shown in the session log;
  it is not verified to be metadata-free.
- **Preferences at rest** are protected by the app sandbox only, not additional encryption.
- **No independent audit.** The privacy notice says so explicitly, and nothing here replaces one.
- **APK signing.** CI APKs are debug-signed with an ephemeral key, so installs cannot upgrade in
  place. A stable release key would require a repository secret.
- **Emulator smoke test** is gated off because the arm64-only APK cannot run on x86_64 hosted
  runners.
- **Not implemented:** traffic-release automation, real leak-verification evidence, cross-transport
  bridge failover, overlay `VpnService` mode, and any speed claim. Tor throughput is bounded by the
  Tor network; the app only reduces its own overhead and recovery time.
