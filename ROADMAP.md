# gtor Community Build — Engineering Roadmap

**Status date:** December 20, 2026  
**Repository:** [thelittlephycopath-glitch/tor2](https://github.com/thelittlephycopath-glitch/tor2)

This roadmap is a prioritized engineering plan, not a claim that the listed capabilities already exist. The project is a community-maintained Android VPN build based on upstream Tor Project software and other dependencies. It is not an official Tor Project product.

## Project objective

Build a maintainable Android VPN application whose routing behavior, privacy disclosures, and release artifacts can be independently tested. The priority is trustworthy behavior and evidence—not feature count or unverified anonymity claims.

## Current known baseline

- The application is Android/Kotlin-based and uses upstream Tor-related components, including Onionmasq.
- The current main tree has no first-party Rust source crate yet.
- The README correctly labels community APKs as experimental and warns that traffic may leak.
- The source-level privacy audit does not establish runtime IPv4, IPv6, DNS, per-app routing, or fail-closed protection.
- The inherited privacy policy is being replaced with a community-build notice; see the related pull request.
- Android validation has had failures. A green workflow must be observed before describing the baseline as verified.

These facts must be rechecked against the exact commit before each release or external project assessment.

## Engineering principles

1. **Never claim protection without a reproducible test.** Configuration state and a connected indicator are not packet-level proof.
2. **Fail honestly.** If a safety property cannot be verified, expose the limitation instead of reporting success.
3. **Keep upstream provenance clear.** Identify upstream components, licenses, and modifications.
4. **Keep changes reviewable.** Prefer small pull requests with a single purpose and recorded test evidence.
5. **Protect user privacy during testing.** Do not request real browsing histories, private bridge details, account tokens, or unredacted network captures in public issues.
6. **Do not make releases from an unverified baseline.** Experimental artifacts must remain clearly marked.
7. **Migrate incrementally.** Preserve Android platform integration while extracting independently testable logic.

## Milestones

### M0 — Trust, provenance, and documentation

- [ ] Replace inherited or misleading developer attribution.
- [ ] Scope privacy documentation to this community build only.
- [ ] Keep the source Markdown notice and bundled Android HTML in sync.
- [ ] Inventory manifest permissions and explain their purpose without implying that permission presence proves runtime behavior.
- [ ] Publish an upstream component and license inventory.
- [ ] Keep the experimental/leak warning visible in download instructions and app-facing help.

**Exit gate:** documentation matches the repository, does not imply official Tor Project affiliation, and contains no unsupported zero-telemetry, no-data-sharing, or leak-proof guarantees.

### M1 — Reproducible CI baseline

- [ ] Get the pinned Android/Rust toolchain build working from a clean GitHub Actions runner.
- [ ] Run unit tests, ktlint, Android lint, and staging APK build.
- [ ] Verify the expected APK architecture and package metadata.
- [ ] Make the actual successful validation checks required on `main`.
- [ ] Resolve or close stale dependency PRs only after reviewing their complete diffs and checks.
- [ ] Record toolchain versions, upstream source revisions, and build inputs.

**Exit gate:** repeated clean CI runs pass; required branch checks match the actual workflow contexts; no release is produced from a failed or unverified run.

### M2 — VPN routing verification

Build a test harness before changing routing behavior.

- [ ] Define observable expected behavior for IPv4, IPv6, DNS, and per-app routing.
- [ ] Test tunnel establishment, disconnection, process restart, device reboot, network handoff, and airplane-mode transitions.
- [ ] Add emulator and physical-device coverage where platform behavior differs.
- [ ] Use controlled test endpoints and packet-level evidence to verify which traffic traverses the tunnel.
- [ ] Test failure paths and whether traffic is blocked or escapes when the tunnel is unavailable.
- [ ] Store test results with app commit, device/API version, configuration, and test harness revision.
- [ ] Ensure tests do not collect real user browsing activity or publish identifying network data.

**Exit gate:** each advertised routing property has repeatable tests and documented limitations. Until then, keep the app experimental and do not claim leak protection.

### M3 — Privacy and supply-chain audit

- [ ] Inventory outbound network destinations for the app and bundled components.
- [ ] Review local persistence, logs, crash reporting, backup behavior, and deletion behavior.
- [ ] Verify analytics/telemetry behavior from source and runtime observation before making claims.
- [ ] Generate and review a software bill of materials for release candidates.
- [ ] Review licenses and preserve upstream notices.
- [ ] Pin build inputs and assess mutable container/base-image references.
- [ ] Document signing-key ownership, debug versus release signing, and update compatibility.

**Exit gate:** a reviewer can trace the shipped artifact to source revisions and build inputs, and the privacy notice describes observed behavior rather than assumptions.

### M4 — Rust core, incremental migration

The objective is not to rewrite Android framework code in Rust. Android's `VpnService`, permissions, lifecycle, notifications, and UI remain in Kotlin.

- [ ] Identify platform-independent policy/state logic with clear inputs and outputs.
- [ ] Create a small Rust crate for one bounded component only after its behavior is specified.
- [ ] Add deterministic Rust unit tests and matching Kotlin/Rust test vectors.
- [ ] Define a narrow, versioned Kotlin-to-Rust boundary; compare JNI and maintained binding options before choosing.
- [ ] Add fuzz/property tests for parsers and state transitions where appropriate.
- [ ] Measure startup, memory, and latency before and after migration.
- [ ] Keep the Kotlin implementation available until parity and rollback are demonstrated.

**Exit gate:** the first Rust component has behavioral parity tests, integration tests, measured impact, and a documented rollback path. Do not migrate the VPN service lifecycle merely to increase the Rust percentage.

### M5 — External testing and contributor growth

- [ ] Publish a test plan and known-limitations page.
- [ ] Recruit a small number of voluntary testers for non-sensitive test scenarios.
- [ ] Provide privacy-safe bug and feature request forms.
- [ ] Label issues by reproducibility, platform, and severity.
- [ ] Review external contributions with CI and a documented checklist.
- [ ] Publish release notes and known issues for each experimental build.
- [ ] Track public adoption signals honestly; do not manufacture stars, downloads, reviews, or contributors.

**Exit gate:** independent testers can reproduce documented scenarios, and external reports lead to traceable fixes.

### M6 — Release readiness

A stable release is out of scope until all required gates below pass.

- [ ] Runtime routing verification completed on supported Android versions/devices.
- [ ] No unresolved critical/high security findings.
- [ ] CI required checks are green and enforced on the release commit.
- [ ] Privacy notice and permissions inventory reviewed.
- [ ] Upstream source and license notices complete.
- [ ] Release signing and upgrade path tested.
- [ ] Reproducible build or documented build attestation available.
- [ ] Rollback and incident response procedure documented.
- [ ] Independent review completed for security-critical behavior.

**Exit gate:** maintainer signs off against the evidence, not merely a checklist count.

## Maintainer evidence

For every milestone, preserve:

- Pull request and commit links.
- Exact workflow run links and conclusions.
- Test environment and toolchain versions.
- Reproduction steps and redacted outputs.
- Known limitations and unresolved issues.
- Release artifact checksum and source revision, if an artifact is published.

This evidence is also the basis for accurately describing the project's importance, maintenance work, and use of developer tooling in external applications or sponsorship requests.
