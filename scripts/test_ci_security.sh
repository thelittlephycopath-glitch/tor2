#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE_PREFLIGHT="$ROOT/scripts/verify_ci_security.sh"
test -f "$SOURCE_PREFLIGHT"

fixture="$(mktemp -d)"
trap 'rm -rf "$fixture"' EXIT
mkdir -p "$fixture/scripts" "$fixture/.github/workflows" "$fixture/app/src/main/res/xml" "$fixture/doc" "$fixture/app/src/main/assets/help"
cp "$SOURCE_PREFLIGHT" "$fixture/scripts/verify_ci_security.sh"
cat > "$fixture/app/src/main/AndroidManifest.xml" <<'XML'
<manifest>
  <application
    android:allowBackup="false"
    android:fullBackupContent="@xml/backup_rules"
    android:dataExtractionRules="@xml/data_extraction_rules" />
</manifest>
XML
cat > "$fixture/app/src/main/res/xml/backup_rules.xml" <<'XML'
<full-backup-content>
  <exclude domain="sharedpref" path="autonomy_network_learning_v1.xml" />
</full-backup-content>
XML
cat > "$fixture/app/src/main/res/xml/data_extraction_rules.xml" <<'XML'
<data-extraction-rules>
  <cloud-backup>
    <exclude domain="sharedpref" path="autonomy_network_learning_v1.xml" />
  </cloud-backup>
  <device-transfer>
    <exclude domain="sharedpref" path="autonomy_network_learning_v1.xml" />
  </device-transfer>
</data-extraction-rules>
XML
printf '#!/usr/bin/env bash\nset -euo pipefail\necho build\n' > "$fixture/scripts/reproducible_build.sh"
printf '#!/usr/bin/env bash\nset -euo pipefail\necho dependencies\n' > "$fixture/scripts/reproducible_fetch_deps.sh"
mkdir -p "$fixture/app/src/main/java/org/torproject/vpn/vpn"
mkdir -p "$fixture/app/src/main/java/org/torproject/vpn/overlay"

write_valid_overlay() {
  cat > "$fixture/app/src/main/java/org/torproject/vpn/overlay/VirtualOverlaySwitch.kt" <<'KT'
package org.torproject.vpn.overlay
class VirtualOverlaySwitch {
  fun allowsLab(address: Long): Boolean = address in 0x0AFF0001L..0x0AFF00FEL
}
KT
}

write_valid_vpn_logging() {
  cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun log() { LogObservable.getInstance().addLog("New connection established (details redacted)") }
}
KT
  cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/VpnServiceLauncher.kt" <<'KT'
package org.torproject.vpn.vpn
class VpnServiceLauncher
KT
}
write_valid_vpn_logging
write_valid_overlay

write_valid_privacy_notice() {
  cat > "$fixture/doc/PRIVACY_POLICY.md" <<'MD'
# Privacy and Security Notice for the gtor Community Build
This community build may leak traffic or expose information.
This repository and its APKs are not official Tor Project products.
This project has not completed a comprehensive, independent runtime data-flow audit.
MD
  cat > "$fixture/app/src/main/assets/help/PRIVACY_POLICY.md.html" <<'HTML'
<!doctype html>
<html><body>
<h1>Privacy and Security Notice for the gtor Community Build</h1>
<p>This community build may leak traffic or expose information.</p>
<p>This repository and its APKs are <strong>not official Tor Project products</strong>.</p>
<p>This project has not completed a comprehensive, independent runtime data-flow audit.</p>
</body></html>
HTML
}

write_valid_workflows() {
  cat > "$fixture/.github/workflows/build-apk.yml" <<'YAML'
name: fixture build
on:
  workflow_dispatch:
    inputs:
      run_apk_build:
        default: false
      publish_release:
        default: false
jobs:
  build:
    if: ${{ inputs.run_apk_build }}
  publish:
    if: ${{ github.ref == 'refs/heads/main' && github.event_name == 'workflow_dispatch' && inputs.publish_release }}
YAML
  cat > "$fixture/.github/workflows/test.yml" <<'YAML'
name: fixture
jobs:
  check:
    steps:
      - name: checkout
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
YAML
  cat > "$fixture/.github/workflows/import-source.yml" <<'YAML'
on:
  workflow_dispatch:
    inputs:
      upstream_commit:
        required: true
jobs:
  import-source:
    if: ${{ startsWith(github.ref, 'refs/heads/') && github.ref != 'refs/heads/main' }}
    steps:
      - name: validate source revision
        env:
          UPSTREAM_COMMIT: ${{ inputs.upstream_commit }}
        run: |
          if [[ ! "$UPSTREAM_COMMIT" =~ ^[0-9a-f]{40}$ ]]; then exit 1; fi
          cp -a .github /tmp/tor-vpn-local-github
          cp -a /tmp/tor-vpn-local-github .github
YAML
}

expect_failure() {
  local label="$1"
  if (cd "$fixture" && bash scripts/verify_ci_security.sh) > "$fixture/output.log" 2>&1; then
    echo "FAIL: expected preflight to reject $label" >&2
    cat "$fixture/output.log" >&2
    exit 1
  fi
  echo "PASS: rejected $label"
}

write_valid_workflows
write_valid_privacy_notice
bash "$fixture/scripts/verify_ci_security.sh"
echo "PASS: accepts pinned action, guarded release, and transparent community privacy notice"

# Mutable major tags must be rejected.
cat > "$fixture/.github/workflows/test.yml" <<'YAML'
name: fixture
jobs:
  check:
    steps:
      - name: checkout
        uses: actions/checkout@v7 # v7.0.1
YAML
expect_failure "mutable action tags"

# Version comments are required so dependency updates remain reviewable.
write_valid_workflows
cat > "$fixture/.github/workflows/test.yml" <<'YAML'
name: fixture
jobs:
  check:
    steps:
      - name: checkout
        uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1
YAML
expect_failure "missing pinned-version comments"

# Release publication must stay behind a manual, default-off opt-in.
write_valid_workflows
cat > "$fixture/.github/workflows/build-apk.yml" <<'YAML'
name: fixture build
on:
  workflow_dispatch:
    inputs:
      publish_release:
        default: false
jobs:
  publish:
    if: false
YAML
expect_failure "missing release opt-in guard"

# APK work must remain explicitly disabled by default and gated at the build job.
write_valid_workflows
cat > "$fixture/.github/workflows/build-apk.yml" <<'YAML'
name: fixture build
on:
  workflow_dispatch:
    inputs:
      run_apk_build:
        default: false
      publish_release:
        default: false
jobs:
  build:
    if: false
  publish:
    if: ${{ github.ref == 'refs/heads/main' && github.event_name == 'workflow_dispatch' && inputs.publish_release }}
YAML
expect_failure "missing APK build opt-in gate"

# The same preflight must also reject shell syntax regressions.
write_valid_workflows
printf 'if then\n' > "$fixture/scripts/reproducible_build.sh"
expect_failure "invalid reproducible build-script syntax"

# Source import must stay branch-restricted and use a validated immutable revision.
write_valid_workflows
cat > "$fixture/.github/workflows/import-source.yml" <<'YAML'
on:
  workflow_dispatch:
jobs:
  import-source:
    steps:
      - run: echo "unsafe"
YAML
expect_failure "unrestricted or unpinned source import"

# Opt-in network-learning records must remain excluded from backup and device transfer.
write_valid_workflows
cat > "$fixture/app/src/main/res/xml/data_extraction_rules.xml" <<'XML'
<data-extraction-rules>
  <cloud-backup />
  <device-transfer />
</data-extraction-rules>
XML
expect_failure "network-learning backup exclusion"

# Community provenance and experimental warnings must be present in both privacy-notice formats.
write_valid_workflows
write_valid_privacy_notice
sed -i 's/not official Tor Project products/official Tor Project products/' "$fixture/doc/PRIVACY_POLICY.md"
expect_failure "missing community-build provenance"

write_valid_workflows
write_valid_privacy_notice
sed -i 's/may leak traffic or expose information/is safe for all sensitive activity/' "$fixture/app/src/main/assets/help/PRIVACY_POLICY.md.html"
expect_failure "missing experimental warning in bundled HTML"

# The inherited policy's false developer attribution must not return.
write_valid_workflows
write_valid_privacy_notice
printf '\n**Developer:** The Tor Project, Inc.\n' >> "$fixture/doc/PRIVACY_POLICY.md"
expect_failure "false upstream developer attribution"

# VPN service logging must not re-import raw native logcat or write endpoint metadata.
cat > "$fixture/app/src/main/res/xml/data_extraction_rules.xml" <<'XML'
<data-extraction-rules>
  <cloud-backup>
    <exclude domain="sharedpref" path="autonomy_network_learning_v1.xml" />
  </cloud-backup>
  <device-transfer>
    <exclude domain="sharedpref" path="autonomy_network_learning_v1.xml" />
  </device-transfer>
</data-extraction-rules>
XML
write_valid_workflows
write_valid_privacy_notice
write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
import org.torproject.onionmasq.logging.LogHelper
class TorVpnService
KT
expect_failure "raw native logcat ingestion in VPN service"

write_valid_workflows
write_valid_privacy_notice
write_valid_vpn_logging
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun log(event: Any) { addLog("${event.proxySrc} -> ${event.proxyDst}") }
}
KT
expect_failure "endpoint metadata in VPN session log"

write_valid_workflows
write_valid_privacy_notice
write_valid_vpn_logging
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/VpnServiceLauncher.kt" <<'KT'
package org.torproject.vpn.vpn
class VpnServiceLauncher {
  fun fail(e: Exception) { e.printStackTrace() }
}
KT
expect_failure "raw stack trace logging in VPN launcher"

write_valid_vpn_logging
write_valid_overlay
bash "$fixture/scripts/verify_ci_security.sh"
echo "PASS: accepts redacted VPN logging and contained overlay sources"

write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/overlay/VirtualOverlaySwitch.kt" <<'KT'
package org.torproject.vpn.overlay
import java.net.DatagramSocket
class VirtualOverlaySwitch {
  fun send() { DatagramSocket().close() }
}
KT
expect_failure "socket egress in lab overlay sources"

write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun fail(e: Exception) { e.printStackTrace() }
}
KT
expect_failure "raw stack-trace printing in app sources"

write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun log(e: Exception) { addLog("failed: ${e.message}") }
}
KT
expect_failure "runtime interpolation in the copyable session log"

write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun log(e: Exception) { addLog(prefix() + "${e.message}") }
}
KT
expect_failure "runtime interpolation after a nested call in the copyable session log"

write_valid_vpn_logging
write_valid_overlay
cat > "$fixture/app/src/main/java/org/torproject/vpn/vpn/TorVpnService.kt" <<'KT'
package org.torproject.vpn.vpn
class TorVpnService {
  fun fail(e: Exception): String = e.stackTraceToString()
}
KT
expect_failure "stack-trace string conversion in app sources"

write_valid_vpn_logging
write_valid_overlay
bash "$fixture/scripts/verify_ci_security.sh"

echo "All CI security preflight fixtures passed."
