# gtor — community-maintained Android VPN build

> **Experimental software:** this community build may leak traffic or expose information. Do not use it for sensitive activity, personal safety, or as a guarantee of anonymity.

This repository contains a community-maintained Android VPN build based on upstream Tor Project software and other dependencies. It is **not an official Tor Project product**, and the Tor Project is not responsible for support or releases from this repository.

## Project status

The project is in active stabilization and security-validation work.

- Android VPN lifecycle and Tor/Onionmasq integration remain central to the application.
- CI checks cover source validation, unit tests, lint, and a staging build.
- Some experimental policy and network-observation code is advisory and does not enforce packet routing.
- Independent device-level verification of IPv4, IPv6, DNS, per-app routing, network handover, reconnect, and Android lockdown behavior is still required.
- A passing build or unit test suite does **not** prove that traffic cannot leak.

See the [engineering roadmap](ROADMAP.md), [autonomy capability roadmap](AUTONOMY_ROADMAP.md), and [contributor guide](CONTRIBUTING.md) for current scope and evidence requirements.

## Build from source

The supported reproducible build path is intended for Linux and uses the pinned Android/Rust toolchain defined in `Containerfile`.

```sh
git clone https://github.com/thelittlephycopath-glitch/tor2.git
cd tor2
./scripts/reproducible_build.sh
```

The script fetches the pinned Onionmasq source revision recorded in `scripts/onionmasq.hash`, builds its Android library, and then builds the app. It downloads toolchain components and dependencies, so the first build requires network access and can take substantial time.

To run the app's local unit tests and static checks after the build environment and Onionmasq dependency are available:

```sh
./gradlew :app:testDebugUnitTest :app:ktlintCheck :app:lintDebug
```

For Android instrumentation tests, start a compatible emulator or connect a test device, then run:

```sh
./gradlew :app:connectedDebugAndroidTest
```

These instrumentation tests are not a substitute for independent packet-level leak testing. Do not interpret a successful UI smoke test as proof of VPN routing or DNS containment.

## CI artifacts and releases

Pull-request validation produces a staging APK artifact for inspection. It is not a production release and should not be distributed as one.

The separate [APK build workflow](.github/workflows/build-apk.yml) is manually dispatched and its build and publish inputs default to disabled. When explicitly run, it uses an ephemeral debug signing key; those APKs are not signed with an official Tor Project release key and are not suitable for seamless upgrades or production distribution.

There is currently no supported official Tor Project release channel for this community build. Do not install a community debug-signed APK over an official Tor-signed installation.

## Security and privacy

- Assume the app may leak until the relevant behavior has been independently tested on supported Android versions and network types.
- Do not submit browsing histories, real IP addresses, bridge lines, credentials, private keys, account identifiers, or unredacted packet captures in public issues.
- Report suspected security problems privately rather than publishing exploit details in a public issue.
- Do not claim anonymity, leak-proof operation, or resistance to a particular adversary without reproducible evidence and appropriate independent review.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull request. Keep changes focused, preserve upstream attribution and third-party notices, and state exactly which tests ran. Device-level behavior must be labelled unverified when it has not been tested on a device.

## License

This repository's code is licensed under the [BSD 3-Clause License](https://opensource.org/license/bsd-3-clause/). See [doc/OPEN_SOURCE_LICENSES.md](doc/OPEN_SOURCE_LICENSES.md) for third-party license notices.
