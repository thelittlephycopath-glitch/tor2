# Privacy features and their honest limits

This page describes the premium privacy controls added to gtor and, just as important,
what each one cannot do. Every claim here is app-side and testable; nothing on this page
claims invisibility, a guaranteed separate circuit, or leak-proof routing.

## Circuit isolation

Settings: **Per-app circuits** and **Per-request isolation**.

- **What the app does:** records the requested isolation scope, derives a stable,
  non-identifying isolation bucket per app (and per request class when the stronger mode is
  chosen), and shows the request state in the session log.
- **What the app cannot do:** create Tor circuits. Isolation is enforced (or not) by the
  Tor/Onionmasq backend. The UI and log deliberately say "backend-permitting" because this
  build cannot verify that separate circuits exist.
- **Bucket keys contain no destinations, content, or raw app identity.** They are
  `shared`, `app:<fnv1a-tag>`, or `app:<fnv1a-tag>:<request-class>`, where the tag is a
  stable 64-bit hash of the package name (matching Rust and Kotlin implementations).

Per-request isolation is the strongest request and may reduce speed; it implies per-app
isolation.

## Stealth transport profile

Setting: **Prefer stealth transports**.

- **What the app does:** ranks the transports the bundled Tor stack exposes
  (WebTunnel > Snowflake > obfs4 > direct for stealth; the reverse for stability) and uses
  that ranking when it chooses between available options.
- **What the app cannot do:** make a blocked transport work. Availability depends on the
  bundled Tor stack, bridge availability, and the network. "Stealth" means
  censorship-resistant preference, not invisibility.
- **Reconnect acceleration:** when an automatic retry happens, the next transport is chosen
  from the session's measured outcomes (success rate, latency, blocked state) instead of
  blindly flipping; the blind flip is only a fallback before anything is learned. This
  shortens time-to-reconnect. It does not accelerate Tor throughput - nothing here bypasses
  Tor.

## Health timeline

The VPN lifecycle publishes a redacted health snapshot: `starting`, `bootstrapping`,
`ready`, `recovering`, `degraded`, or `blocked`, plus an attempt count and a coarse error
class (`timeout`, `dns`, `bridge`, `permission`, `network`, `bootstrap`, `error`,
`unknown`).

Raw exception text, endpoints, and secrets are never part of the snapshot.

## Emergency stop

**Advanced → Emergency stop** stops the VPN and clears the session log immediately.
Two extras are off by default and only applied when explicitly checked:

- delete saved bridge lines (can make reconnecting in a censored network impossible),
- disable automatic recovery.

## Disconnect hygiene

When the VPN stops, the app resets the redacted health state and clears the clipboard if it
still holds diagnostics copied through the app (a clip replaced by the user or another app
is never touched). **Clear log on disconnect** (off by default) additionally wipes the
session log; it stays off so a failed session remains diagnosable.

The launcher icon is original artwork: a vector onion mark for the adaptive icon plus
pure-stdlib rendered PNG fallbacks (`scripts/render_launcher_icons.py`).

## Leak check (diagnostic)

**Advanced → Leak check** runs the existing read-only probe and gate and reports what the
current VPN path snapshot shows: VPN transport active, IPv4/IPv6 default routes, expected
Tor DNS servers, and always-on + lockdown configuration.

This is diagnostic only. A route table describes configuration, not packet enforcement,
so the gate never authorizes traffic release and always reports `FAIL` until an
independent verifier supplies real enforcement evidence.

## Diagnostics export

**Logs → Copy redacted diagnostics** copies a small JSON summary: app version, health
state, isolation scope, stealth profile, and the coarse error class.

**Logs → Copy encrypted diagnostics** seals the same summary with AES-256-GCM under a
passphrase-derived key (PBKDF2-HMAC-SHA1, 210k iterations; SHA256 needs API 26) and copies
`GTORDX1:<salt>:<iv>:<ciphertext>`. A wrong passphrase, a tampered envelope, or malformed
input fails closed and returns nothing.

Neither export contains addresses, bridge lines, relay identities, or log text.

## Battery-saver pause

Setting: **Pause retries in battery saver**.

- **What the app does:** skips scheduling automatic recovery while Android battery saver
  is active.
- **What it does not do:** keep a broken tunnel running. The VPN still stops on failure;
  only retry aggressiveness changes.

## Domain blocklist engine

`gtor-core` and the app carry a pure, bounded blocklist engine (`blocklist.rs` /
`Blocklist.kt`) with identical semantics:

- Hosts-file lines (`0.0.0.0 ads.example.com`), plain exact-host domains, ABP-style
  anchors (`||ads.example.com^`, domain and subdomains), exceptions (`@@...`, always win),
  and a leading `*.` wildcard.
- Regex, cosmetic, scriptlet, and path rules are **rejected**, not half-supported.
- Memory is bounded (`MAX_RULES` = 1,000,000) and hosts are normalized and validated
  before any match.

**Honest status:** this is the decision engine, not an ad blocker yet. The VPN's DNS is
handled inside the Tor/Onionmasq stack, so the app has no DNS hook to act on a decision. It
is not wired to block traffic, and it will not be wired until the backend exposes a hook
that can be reviewed and tested. It also cannot "block everything": blocklists always have
false positives and false negatives, and blocking is only as good as the list you load.

Local experiments (release build, this host):

- Parsing 100,000 synthetic rules: ~30 ms.
- 1,000,000 lookups against that list: ~151 ms median (~6.6M lookups/s) in a paired,
  interleaved 12-round comparison.
- A reversed-label trie variant was implemented and measured ~20% slower (190 ms median),
  so the flat suffix map is kept.

It cannot remove ads that an app stitches into its own content stream (for example
embedded YouTube ads served from the same domains as the video).

## Non-goals

- No custom DNS resolver: sending DNS outside the Tor tunnel would weaken anonymity.
- No "speed booster" or third-party proxy: traffic must not leave Tor.
- No claim that any of these controls make a user anonymous by themselves.
