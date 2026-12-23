# Design provenance and verifiability

This record documents where the design comes from and how its claims can be checked. It is
not a license statement (see `LICENSE` and the About → open source licenses screen for the
upstream components).

## What this project is

`tor2` (gtor) is a community Android build of the Tor VPN, based on the Tor Project's Tor VPN
app, Onionmasq, and the Tor/Arti network stack. Upstream behavior is inherited; this
repository adds app-side hardening, tooling, and experiments on top.

## Original work in this repository

Everything below was designed and implemented in this repository (see the git history and the
listed pull requests on GitHub):

- Privacy hardening of the copyable session log (redaction, type-only exception lines, CI
  guards with fixtures) - #29, #32, #33, #34.
- Sealed bridge-line storage (Android Keystore AES-GCM, migration, no plaintext downgrade)
  and opt-in cross-transport bridge failover - #39.
- `rust/gtor-core`: a dependency-free Rust mirror of the pure logic (overlay, recovery,
  autonomy core, leak gate, feature and isolation policy models) with adversarial and chaos
  property tests - #37, #46, #48.
- `rust/gtor-jni`: an optional JNI bridge (bridge-line rotation, echo reply, error-class
  redaction) with a strict "native is optional, Kotlin is the fallback" contract - #40, #47.
- The overlay lab (address plan, userspace switch, IPv4 parse/forward/echo, opt-in
  `VpnService` mode contained to `10.255.0.0/24`) - #30, #32, #40.
- Privacy posture advisor, opt-in bounded automatic recovery with planner, and the
  circuit-refresh / leak-verification advisory planners - #30, #32.
- Premium privacy controls (isolation requests, stealth profiles, health timeline,
  emergency stop, diagnostic leak check, redacted and encrypted diagnostics) - #48.
- Connect-screen polish (#45), Onionmasq logging audit record (#43), and the roadmap
  documents under `docs/research/`.

## Upstream components

- Tor Project VPN app and Onionmasq (pinned in `scripts/onionmasq.hash`), Tor/Arti,
  Snowflake, IPtProxy, AndroidX, and Kotlin.
- Each upstream keeps its own license and its own logging behavior. This repository's
  guards apply to this repository's code.

## Design principles used here

- **Request, never claim**: the app may ask the backend for isolation, but it never asserts
  that separate circuits exist.
- **Fail closed**: malformed, tampered, stale, or unverifiable input produces no action and
  no traffic-release authorization.
- **Redact by construction**: logs, labels, and exports are built from coarse classes and
  hashed tags, not from raw addresses, package names, or exception text.
- **Evidence over adjectives**: every claim points at a test, a CI run, or a decision record.

## Where the evidence lives

- GitHub Actions runs on the pull requests and on `main` (build, unit tests, ktlint, Android
  lint, staging APK, Rust core tests, security guards).
- Verified debug-signed APK artifacts with `SHA256SUMS` and `BUILD-METADATA.txt`.
- Mirror of cards, decisions, and APKs in the `ax-cpu-datacenter` Google Drive remote.
- In-repo documents: `docs/PRIVACY_FEATURES.md`,
  `docs/PRIVACY_SECURITY_ARCHITECTURE.md`, `docs/audits/`, and `docs/research/`.

## What is not claimed

- No proof of anonymity, invisibility, or leak-proof routing.
- No claim that upstream components are redacted or audited by this project.
- No speed claim without a paired measurement; no GPU benchmark numbers are part of this
  project's claims.
