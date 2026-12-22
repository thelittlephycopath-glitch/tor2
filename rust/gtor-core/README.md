# gtor-core (Rust)

Pure decision and packet-handling logic for the gtor privacy lab, written in Rust with no
Android, JNI, network, or file-system access. Every function is deterministic and side-effect
free.

This crate mirrors the Android-free logic that also exists in Kotlin under
`app/src/main/java/org/torproject/vpn/{overlay,autonomy}`:

| Module | Mirrors | Contents |
| --- | --- | --- |
| `overlay` | `overlay/OverlayAddressPlan.kt`, `overlay/VirtualOverlaySwitch.kt`, `overlay/OverlayIpv4.kt` | address containment (`10.255.0.0/24`, RFC 2544 `198.18.0.0/15`), userspace switch with port cap and rate window, bounds-checked IPv4 parsing/forwarding with checksum |
| `recovery` | `autonomy/RecoveryBackoffPolicy.kt`, `autonomy/AutomaticRecoveryPlanner.kt`, `autonomy/BridgeLineRotation.kt` | bounded exponential backoff, retry planning, bridge-line permutation |
| `leak` | `autonomy/LeakVerificationGate.kt` | freshness and fail-closed control checks for caller-supplied leak evidence |
| `autonomy` | `autonomy/ManualBridgeTransportClassifier.kt`, `autonomy/BridgeHealthLedger.kt`, `autonomy/AutonomousPolicyEngine.kt` (ranking only), `autonomy/TorCircuitRefreshPlanner.kt` | bridge-line classification, bounded transport health learning, deterministic bridge ranking, advisory circuit-refresh planning |

## Why Rust, and why not the whole app

The Android shell (Activities, `VpnService`, notifications, WorkManager, preferences) is only
reachable through Java/Kotlin framework APIs, so it stays Kotlin. The Tor engine underneath is
already Rust (Onionmasq/Arti). This crate covers the remaining pure logic, where Rust's
compile-time guarantees matter most for code that parses untrusted bytes.

## Status

Not wired into the app yet. The Kotlin implementation remains the shipping one until a reviewed
JNI bridge replaces it; this crate is the auditable, testable Rust source of truth for that
future bridge. It opens no sockets and is not exposed to users.

## Tests

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The suite includes adversarial-input tests (random and mutated packets, random switch traffic)
that require no external fuzzing dependencies.
