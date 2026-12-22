# Privacy and Security Notice for the gtor Community Build

**Last reviewed:** December 20, 2026  
**Project:** [thelittlephycopath-glitch/tor2](https://github.com/thelittlephycopath-glitch/tor2)

> **Experimental software:** This community build may leak traffic or expose information. Do not rely on it for sensitive activity, personal safety, or guaranteed anonymity. This notice is a transparent project disclosure, not a claim of independent security certification or legal advice.

## 1. Who develops this build

This repository is maintained as a community project. It is based on software and components from the Tor Project and other upstream projects, but this repository and its APKs are **not official Tor Project products**. The Tor Project, Inc. is not the developer or support provider for this community build.

Project questions and corrections: [GitHub repository](https://github.com/thelittlephycopath-glitch/tor2). Do not assume that upstream Tor Project privacy statements describe this build.

## 2. Scope

This notice covers only the Android application and build artifacts produced from this repository. It does not describe Tor Browser for Android, Tor Browser for Desktop, the Tor network as a whole, or the privacy practices of app stores, relay operators, bridge operators, hosting providers, or other third parties.

## 3. What the app can access

The Android manifest currently requests permissions and capabilities including:

- `INTERNET`, for network connectivity.
- `ACCESS_NETWORK_STATE` and `ACCESS_WIFI_STATE`, to observe network state.
- `QUERY_ALL_PACKAGES`, to support the installed-app list and per-app routing interface.
- `RECEIVE_BOOT_COMPLETED`, for the optional start-on-boot behavior.
- `WAKE_LOCK`, foreground-service and notification permissions, and vibration support for service operation and user feedback.
- Android's VPN service binding, which is granted by the operating system when the user approves the VPN connection.

The presence of a permission describes technical access, not proof of exactly when or how every code path uses it. Review the manifest and implementation when evaluating a particular build.

## 4. Local information and settings

The app includes per-app routing and configuration features. Depending on the selected settings and code path, the app may access the installed-app list and retain configuration, network-learning records, connection state, or diagnostic information on the device.

This project has **not completed a comprehensive, independent runtime data-flow audit** covering every stored value, log path, backup path, and network request. Therefore this notice does not claim that no data is stored, that all logs are temporary, or that no data ever leaves the device.

Android app data can generally be cleared through the device's app settings or by uninstalling the app. This does not delete information that may already have been observed or retained by network operators or distribution services.

## 5. Network connections and third parties

The app is designed to establish a VPN connection using Tor-related components. Depending on the build, configuration, bootstrap state, and distribution channel, network connections can involve Tor relays, bridges or transport services, update and dependency hosts, and app-distribution infrastructure.

Those independent services may receive connection metadata as part of operating their services. Tor does not make every network participant unable to observe metadata, and traffic leaving the Tor network can reach destination services. HTTPS remains important for protecting content in transit to websites.

This project has not yet completed packet-capture-based verification of all network destinations and all connection states. Do not interpret this notice as a guarantee that every packet from every app is routed through Tor.

## 6. Security and routing limitations

The repository's source-level audit records that independent verification of IPv4 handling, IPv6 containment, DNS behavior, per-app routing enforcement, and fail-closed behavior remains incomplete.

A configured VPN route, a successful connection indicator, or a source-code assertion is not by itself proof that traffic cannot bypass the tunnel. Network changes, service restarts, unsupported device behavior, and implementation defects may affect routing.

Until independent runtime tests and documented release gates are complete:

- Treat the application as experimental.
- Do not use it for sensitive activity or rely on it for anonymity.
- Do not interpret the app name, Tor-related components, or an active VPN indicator as a security certification.

## 7. Analytics, telemetry, and accounts

The project has not completed a comprehensive audit sufficient to make a blanket statement that every build and every dependency has no analytics, telemetry, or external requests. We therefore make no absolute "zero telemetry" or "no data sharing" guarantee in this notice.

The exact behavior can change between commits and build configurations. Consult the source at the exact commit used to produce an APK.

## 8. Reporting corrections and security concerns

For ordinary questions or documentation corrections, use the repository's GitHub issue tracker. For a suspected security issue, use GitHub's private vulnerability reporting feature if it is enabled for this repository; otherwise contact the maintainers privately before publishing technical details.

Please include the affected commit or APK version where possible. Do not include passwords, private keys, or personal data in reports.

## 9. Changes to this notice

This notice should be updated when permissions, data storage, network destinations, dependencies, or release practices materially change. Changes should be reviewed alongside the corresponding source changes.

---

**Important:** This notice intentionally avoids claims that have not yet been demonstrated by code review and runtime testing. It is not a substitute for a completed legal privacy review or independent security assessment.
