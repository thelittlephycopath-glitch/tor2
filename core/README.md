# Rust policy core prototype

This crate contains a first, deliberately small Rust port of the platform-independent
`NetworkTrustClassifier` policy from the Android/Kotlin autonomy package.

## Current boundary

- No Android, JNI, network, filesystem, or VPN-service dependencies.
- No external Cargo dependencies.
- Consumes only caller-supplied booleans and monotonic timestamps.
- Does not inspect Wi-Fi identifiers, probe endpoints, change routes, or authorize traffic release.
- Not yet linked into the Android application; Kotlin remains the runtime implementation.

## Test

Run from the repository root:

```sh
cargo test --manifest-path core/Cargo.toml --locked --offline
```

The Rust tests mirror the existing Kotlin classifier's precedence and freshness rules. This is a
reference prototype, not evidence of VPN leak protection. Before runtime integration, add shared
cross-language test vectors, verify enum/value mapping, define the FFI boundary, and preserve a
tested Kotlin rollback path.
