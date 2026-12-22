# Onionmasq logging and data-handling audit (initial)

> **Status update (2026-12-22, `main`):** This document is preserved as the initial upstream/app audit record. Several app-layer findings it motivated were since addressed on `main` (raw Onionmasq logcat ingestion removed; app log lines redacted/type-only; bridge lines sealed at rest; `FLAG_SECURE`/sensitive clipboard; CI log guards). Upstream Onionmasq/native behavior described here remains upstream scope and still requires upstream/device verification.
>

**Status:** Partial source audit; not a complete security review.  
**Repository issue:** [#23 — Audit Onionmasq and native logging, persistence, and export paths](https://github.com/thelittlephycopath-glitch/tor2/issues/23)  
**Repository scope:** `thelittlephycopath-glitch/tor2`, reviewed against `main` at `b7d258322f9c4607a1925c7e4e8ed53d64e6b398`.  
**Upstream scope:** Tor Project Onionmasq tag `vpn-1.9.1Beta`, resolved to commit `086d05145f5aa711ac300d04edc19c26360bac29` (2026-08-25).  
**Review method:** Read the repository Kotlin/Java call sites and the pinned upstream Android/Rust source. No device log capture, runtime tracing, or packet capture was performed.

## Executive findings

1. **PR #21 is only an app-layer reduction.** It redacts selected event details and exception messages in `TorVpnService.kt` and `VpnServiceLauncher.kt`. It does not change the separately packaged Onionmasq Android/Rust logging implementation.
2. **The upstream Android log reader ingests native logcat lines verbatim.** `LogHelper.readLog()` runs `logcat -v tag onionmasq:V *:S` and appends each returned line to `LogObservable`. Consequently, redacting the Kotlin event summaries does not redact the raw native log stream.
3. **A production-filtered Rust debug statement logs the supplied bridge lines.** The non-verbose filter is `info,onionmasq_mobile=debug`, while `run_proxy()` emits `debug!("bridge lines: {}")`. The source comment says detailed connection logging is avoided in production for privacy, but this configuration statement remains at an enabled level. Treat this as a confirmed sensitive-log concern in the pinned upstream source.
4. **The in-app log list is bounded and in-memory, but not cleared by the service stop path inspected.** `LogObservable` caps its list at 1,000 entries and holds it in a static singleton. `LogHelper.stopLog()` stops the reader; it does not clear the list. `clearLogs()` exists, but no call from the inspected VPN service stop path was found.
5. **The log screen has an explicit clipboard-copy action.** `LoggingFragment` copies the currently exposed log strings only when the user selects Copy. This is a user-triggered export path; the app source inspected did not show automatic upload of these log strings.
6. **Native panic and error paths can emit detailed diagnostics.** The Rust panic hook sends panic information and a backtrace to tracing at error level and includes the backtrace in the Java exception message. JNI error paths also format errors with debug output. These paths need a separate field-by-field review before claiming that native diagnostics are redacted.
7. **The native packet-capture capability is present, but activation was not evidenced in the app source inspected.** The pinned mobile crate enables the `pcap` feature and exposes `setPcapPath`; its path starts as `None`. No call to `setPcapPath` was found in the reviewed tor2 application source. This is not proof that no external caller or alternate build can enable it.

## Source-to-sink observations

| Producer / source | Sink or retention | Finding |
| --- | --- | --- |
| Kotlin VPN event handler | `LogObservable` | PR #21 replaces selected connection event details with fixed redacted summaries. |
| Upstream Rust tracing layer | Android logcat tag `onionmasq` | The native layer writes tracing output to Android logcat. |
| Upstream `LogHelper.readLog()` | `LogObservable` | Reads the `onionmasq` logcat tag and appends raw lines; no redaction is applied in this reader. |
| Upstream `LogObservable` | Process memory | Static singleton, 1,000-entry capacity, copied list access; no disk persistence is implemented in this class. |
| `LoggingFragment` Copy action | Android clipboard | Copies the currently visible log strings on explicit user action. |
| Rust panic hook / JNI errors | Android logcat and Java exception | Panic text, backtrace, or formatted error details may be emitted; content sensitivity is not fully characterized. |
| Optional Rust PCAP writer | Configured file path | Capability exists in the pinned native crate; no app-side activation call was found in the reviewed source. |

### Important implementation details

- Upstream `LogHelper.readLog()` starts with `Runtime.getRuntime().exec("logcat -c")`, then starts a reader for `onionmasq:V`. The clear command is not scoped to the Onionmasq tag; it may clear the device's shared logcat buffers. This is an upstream behavior and should be reviewed with maintainers rather than silently changed in tor2.
- The reader forwards every matching line to `LogObservable.addLog(line)`. The reader itself does not filter sensitive fields.
- `LogObservable` stores up to 1,000 `LogItem` values in a process-local singleton. It provides `clearLogs()`, but the inspected `TorVpnService.stop()` path calls `logHelper.stopLog()` and does not call `clearLogs()`.
- The Rust mobile crate's normal filter is `info,onionmasq_mobile=debug`; the `verbose` feature additionally enables trace/debug output for several network crates and explicitly warns against production use.
- The Rust mobile `run_proxy()` debug statement records the full bridge-lines string. Because the mobile crate's own debug level is enabled in its normal filter, this line is not limited to the `verbose` feature.
- The Rust panic hook writes panic information and a backtrace to tracing, stores a backtrace string, and attaches it to a Java exception. No evidence was found in this review that these diagnostics are persisted to disk by the mobile crate itself.
- The upstream Java `OnionMasq` wrapper contains additional raw exception logging and stack-trace calls in transport startup and connection-owner lookup paths. These are outside PR #21's two changed Kotlin files.

## What PR #21 does and does not cover

PR #21 changes only:
- `app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt`
- `app/src/main/java/org/torproject/vpn/vpn/VpnServiceLauncher.kt`

It reduces app-authored log content for selected connection events, startup exceptions, and launcher exceptions. It does **not**:
- change the upstream Onionmasq AAR or its Rust tracing filter;
- redact raw logcat lines ingested by `LogHelper`;
- change upstream Java transport callback or stack-trace logging;
- change the optional PCAP API or prove whether it is enabled in every build;
- establish device-wide logcat access controls or retention behavior;
- prove that logs are absent from Android crash reporting or other system-level diagnostics.

## Recommended follow-up work

1. **Upstream: remove or redact bridge-line logging at the source.** Do not log bridge configuration, credentials, fingerprints, broker parameters, or endpoint values at a level enabled in normal builds. Add a regression test using synthetic bridge data.
2. **Upstream: review raw exception and panic output.** Replace unbounded exception/debug formatting with stable error categories where detailed diagnostics are not essential. Keep sensitive values out of panic messages and backtraces where feasible.
3. **Upstream: stop importing raw logcat lines as if they were safe app logs.** Prefer a typed, explicitly redacted diagnostic event channel. If raw logcat ingestion remains, document its trust boundary and apply field-aware filtering before display or copy.
4. **Upstream: review the global `logcat -c` behavior.** Avoid clearing unrelated device log buffers as a side effect of starting the VPN log reader.
5. **App: define and test log-list clearing semantics.** Decide whether logs should clear on VPN stop, app process exit, or only by user action; make the behavior explicit and test it. Do not claim that stopping the tunnel currently clears the list.
6. **App/upstream: document the PCAP feature as a sensitive diagnostic capability.** Verify all call sites and build variants. Any capture must remain clearly opt-in, visibly disclosed, locally controlled, and excluded from normal production use unless a separate review approves it.
7. **Verification: add synthetic-data tests and device evidence.** Check the in-app log view, copied text, Android logcat, crash paths, and any enabled capture path using synthetic bridge lines, endpoint values, app identifiers, relay identities, and error strings. Do not collect real user traffic.

## Open questions / audit limits

- The review did not inspect every dependency used by Arti, Tor, Snowflake, or IPtProxy; their logging behavior remains outside this initial audit.
- No runtime capture was performed on a physical device or emulator. Source inspection cannot prove the exact log output of a packaged native binary.
- No independent Android system/crash-reporting audit was performed.
- The app source review found no `setPcapPath` call, but build variants and external integration paths should be checked before asserting that PCAP capture is impossible.
- The upstream tag is pinned in this report by commit SHA so the findings can be reproduced even if tag references change.

## Upstream source references

All links below refer to the immutable upstream commit `086d05145f5aa711ac300d04edc19c26360bac29`.

- [Android LogHelper.java](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/android/OnionmasqAndroid/onionmasq/src/main/java/org/torproject/onionmasq/logging/LogHelper.java)
- [Android LogObservable.java](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/android/OnionmasqAndroid/onionmasq/src/main/java/org/torproject/onionmasq/logging/LogObservable.java)
- [Android LogItem.java](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/android/OnionmasqAndroid/onionmasq/src/main/java/org/torproject/onionmasq/logging/LogItem.java)
- [Android OnionMasq.java](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/android/OnionmasqAndroid/onionmasq/src/main/java/org/torproject/onionmasq/OnionMasq.java)
- [Android OnionMasqJni.java](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/android/OnionmasqAndroid/onionmasq/src/main/java/org/torproject/onionmasq/OnionMasqJni.java)
- [Rust onionmasq-mobile lib.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onionmasq-mobile/src/lib.rs)
- [Rust onionmasq-mobile ffi.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onionmasq-mobile/src/ffi.rs)
- [Rust onionmasq-mobile panic_handling.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onionmasq-mobile/src/panic_handling.rs)
- [Rust onionmasq-mobile ffi_event.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onionmasq-mobile/src/ffi_event.rs)
- [Rust onion-tunnel lib.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onion-tunnel/src/lib.rs)
- [Rust onion-tunnel proxy.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onion-tunnel/src/proxy.rs)
- [Rust onion-tunnel runtime.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onion-tunnel/src/runtime.rs)
- [Rust onion-tunnel dns.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onion-tunnel/src/dns.rs)
- [Rust onion-tunnel parser.rs](https://gitlab.torproject.org/tpo/core/onionmasq/-/blob/086d05145f5aa711ac300d04edc19c26360bac29/crates/onion-tunnel/src/parser.rs)



## Additional Android app-layer retention and export review

This follow-up review checked the app manifest, backup-rule XML, logging screen, and log-list adapter at repository commit `b7d258322f9c4607a1925c7e4e8ed53d64e6b398`.

| App component | Observed behavior | Boundary / limitation |
| --- | --- | --- |
| Android application backup | The manifest sets `android:allowBackup="false"`. | This is the app's declared backup setting. Device/OEM behavior and actual backup/restore execution were not tested here. |
| Backup rule files | `backup_rules.xml` and `data_extraction_rules.xml` explicitly exclude `autonomy_network_learning_v1.xml` from the listed backup/transfer domains. | These rules concern that shared-preferences file; they are not a log-retention policy. The manifest's backup-disabled setting remains the primary declared control. |
| In-app log rendering | `LoggingListAdapter.update()` copies the supplied log-item list into adapter memory and binds each item's content to the log text view. | This is UI memory, not evidence of disk persistence. The adapter does not itself write logs to a file. |
| Clipboard export | The logging screen obtains `LogObservable.getLogStrings(true)` and calls `ClipboardManager.setPrimaryClip()` only from the toolbar Copy action. | This is a deliberate user-triggered export. No app-side clipboard-clear action was found in the inspected screen. Clipboard retention and access are controlled partly by Android and were not runtime-tested. |

### Consequences

- The app manifest currently declares Android backup disabled. Do not describe the two XML exclusions as proof that log data is excluded from backups; they explicitly name the network-learning preferences file, not the log list.
- The inspected log list is sourced from the upstream process-memory singleton and rendered through an in-memory adapter. No app-side log-file writer was identified in these inspected classes.
- Copying logs moves their contents to the Android clipboard. Users should be warned that copied diagnostics may contain raw native logcat lines, because the upstream reader described above does not redact them.
- The absence of a clipboard-clear call in `LoggingFragment` does not establish how long Android retains clipboard contents. That requires device/API-level testing.

### App source references

All links below are pinned to the reviewed tor2 commit:

- [LoggingFragment.kt — explicit clipboard copy action](https://github.com/thelittlephycopath-glitch/tor2/blob/b7d258322f9c4607a1925c7e4e8ed53d64e6b398/app/src/main/java/org/torproject/vpn/ui/logging/LoggingFragment.kt#L55-L70)
- [AndroidManifest.xml — backup disabled and backup-rule declarations](https://github.com/thelittlephycopath-glitch/tor2/blob/b7d258322f9c4607a1925c7e4e8ed53d64e6b398/app/src/main/AndroidManifest.xml#L35-L49)
- [backup_rules.xml — network-learning preference exclusion](https://github.com/thelittlephycopath-glitch/tor2/blob/b7d258322f9c4607a1925c7e4e8ed53d64e6b398/app/src/main/res/xml/backup_rules.xml)
- [data_extraction_rules.xml — cloud-backup and device-transfer exclusions](https://github.com/thelittlephycopath-glitch/tor2/blob/b7d258322f9c4607a1925c7e4e8ed53d64e6b398/app/src/main/res/xml/data_extraction_rules.xml)
- [LoggingListAdapter.kt — in-memory list update and UI binding](https://github.com/thelittlephycopath-glitch/tor2/blob/b7d258322f9c4607a1925c7e4e8ed53d64e6b398/app/src/main/java/org/torproject/vpn/ui/logging/data/LoggingListAdapter.kt#L45-L90)
