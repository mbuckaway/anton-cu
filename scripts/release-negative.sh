#!/bin/bash
#
# Negative harness for scripts/release-macos.sh (RE9 RT123).
#
# Usage:
#   scripts/release-negative.sh [--app <path>] [--signed]
#
# Baseline bundle:
#   --app <path>   use that existing app bundle (no build);
#   otherwise      use an existing dist/AntonCU.app if --verify-app accepts it (so a signed release
#                  build in dist/ is left untouched), and otherwise build once with
#                  `scripts/release-macos.sh --assemble-only --version 0.0.0` (requires pinned
#                  XcodeGen 2.49.1 on PATH).
#
# Cases (each mutation is made on a temp copy; the baseline must pass --verify-app first):
#   a) Contents/MacOS/anton-cu replaced with an x86_64 Mach-O built by `clang -arch x86_64`
#      -> --verify-app fails the arm64-only assert. Dies clearly if clang is unavailable.
#   b) Info.plist LSUIElement key deleted -> --verify-app fails.
#   c) bundled LaunchAgent plist deleted -> --verify-app fails.
#   d) a signed bundle with Contents/MacOS/anton-cu replaced by the unsigned cargo build output
#      -> `codesign --verify --deep --strict` fails. Runs when the base bundle is signed,
#      DEVELOPER_ID_APPLICATION_IDENTITY is set, or --signed is passed (--signed fails if neither
#      a signed bundle nor an identity is available). Without any of these it is skipped; the
#      unsigned-nested negative also runs in .github/workflows/release.yml with the release
#      credentials, and this script never needs a secret for (a)-(c) and (e).
#   e) a sample `pkgutil --check-signature` output from a Developer ID Application signer must
#      not satisfy the release workflow's `grep -q 'Developer ID Installer:'` check.
#   f) (RT139) a Mach-O signed with a non-empty entitlements plist must fail
#      scripts/verify-release-artifacts.sh entitlements ("entitlements are not empty"); an
#      empty-entitlements signing passes. entitlements-app must reject a bundle whose nested
#      Mach-O carries entitlements, and accept a bundle whose Mach-O files have none.
#   g) (RT139) SHA256SUMS with an extra line or an unexpected artifact name must fail
#      scripts/verify-release-artifacts.sh sha256sums; the exact DMG+PKG pair passes.
#   h) (RT139) an expanded PKG whose Distribution only mentions the bundle id outside an id
#      attribute, whose PackageInfo identifier is wrong/spoofed or split across lines, whose
#      Distribution pkg-ref/product tag is split across lines, or whose install-location /
#      customLocation is not /Applications, must fail scripts/verify-release-artifacts.sh pkg;
#      a well-formed expanded PKG passes.
#   i) (RT147) a bundled LaunchAgent plist declaring MachServices must fail --verify-app.
#   j) (RT147) RunAtLoad false must fail --verify-app.
#   k) (RT147) KeepAlive SuccessfulExit true must fail --verify-app.
#
# Temp copies live under one mktemp -d directory removed by the EXIT trap. Exits non-zero on any
# unexpected result (a negative that passes, or fails for the wrong reason). Bash 3.2 compatible.
set -uo pipefail

err() {
  echo "[$(date +'%Y-%m-%dT%H:%M:%S%z')]: $*" >&2
}

die() {
  err "$*"
  exit 1
}

INVOCATION_DIR="$(pwd)" || die "cannot resolve invocation directory"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" || die "cannot resolve repository root"
cd "$REPO_ROOT" || die "cannot enter repository root"

RELEASE_SCRIPT="$REPO_ROOT/scripts/release-macos.sh"
ARTIFACTS_HELPER="$REPO_ROOT/scripts/verify-release-artifacts.sh"
DEFAULT_APP="$REPO_ROOT/dist/AntonCU.app"
AGENT_PLIST_REL="Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist"
UNSIGNED_BIN="$REPO_ROOT/target/aarch64-apple-darwin/release/anton-cu"

APP_ARG=""
SIGNED_REQUESTED=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --app)
      if [ "$#" -lt 2 ]; then
        die "--app requires a path"
      fi
      APP_ARG="$2"
      shift 2
      ;;
    --signed)
      SIGNED_REQUESTED=1
      shift
      ;;
    *)
      die "unknown argument: $1 (usage: scripts/release-negative.sh [--app <path>] [--signed])"
      ;;
  esac
done

if [ ! -x "$RELEASE_SCRIPT" ]; then
  die "release script missing or not executable: $RELEASE_SCRIPT"
fi
if [ ! -x "$ARTIFACTS_HELPER" ]; then
  die "artifact helper missing or not executable: $ARTIFACTS_HELPER"
fi

TMP_ROOT=""
cleanup() {
  if [ -n "$TMP_ROOT" ] && [ -d "$TMP_ROOT" ]; then
    rm -rf "$TMP_ROOT"
  fi
}
trap cleanup EXIT

if ! TMP_ROOT="$(mktemp -d)"; then
  die "cannot create temp directory"
fi

FAILURES=0
fail() {
  err "FAIL: $*"
  FAILURES=$((FAILURES + 1))
}

# Run --verify-app on a mutated copy; it must fail and name the expected assert.
verify_expect_failure() {
  local label="$1"
  local app="$2"
  local pattern="$3"
  local out status
  status=0
  out="$("$RELEASE_SCRIPT" --verify-app "$app" 2>&1)" || status=$?
  if [ "$status" -eq 0 ]; then
    fail "$label: --verify-app accepted the mutated bundle"
    return 0
  fi
  if ! printf '%s\n' "$out" | grep -F -e "$pattern" >/dev/null; then
    fail "$label: --verify-app failed for an unexpected reason (expected '$pattern'): $out"
    return 0
  fi
  echo "PASS [$label]: --verify-app rejected the mutated bundle ($pattern)"
  return 0
}

# Run the artifact helper; it must fail and name the expected assert.
helper_expect_failure() {
  local label="$1"
  local pattern="$2"
  shift 2
  local out status
  status=0
  out="$("$ARTIFACTS_HELPER" "$@" 2>&1)" || status=$?
  if [ "$status" -eq 0 ]; then
    fail "$label: artifact helper accepted the invalid input"
    return 0
  fi
  if ! printf '%s\n' "$out" | grep -F -e "$pattern" >/dev/null; then
    fail "$label: artifact helper failed for an unexpected reason (expected '$pattern'): $out"
    return 0
  fi
  echo "PASS [$label]: artifact helper rejected the invalid input ($pattern)"
  return 0
}

# Run the artifact helper; it must succeed.
helper_expect_success() {
  local label="$1"
  shift
  local out status
  status=0
  out="$("$ARTIFACTS_HELPER" "$@" 2>&1)" || status=$?
  if [ "$status" -ne 0 ]; then
    fail "$label: artifact helper rejected valid input: $out"
    return 0
  fi
  echo "PASS [$label]: artifact helper accepted valid input"
  return 0
}

# Resolve the baseline bundle.
if [ -n "$APP_ARG" ]; then
  case "$APP_ARG" in
    /*) BASE_APP="$APP_ARG" ;;
    *) BASE_APP="$INVOCATION_DIR/$APP_ARG" ;;
  esac
  if [ ! -d "$BASE_APP" ]; then
    die "app bundle not found: $BASE_APP"
  fi
else
  BASE_APP="$DEFAULT_APP"
  existing_status=0
  "$RELEASE_SCRIPT" --verify-app "$BASE_APP" >/dev/null 2>&1 || existing_status=$?
  if [ "$existing_status" -eq 0 ] && [ -d "$BASE_APP" ]; then
    echo "using existing $BASE_APP (accepted by --verify-app)"
  else
    echo "building baseline app: scripts/release-macos.sh --assemble-only --version 0.0.0"
    if ! "$RELEASE_SCRIPT" --assemble-only --version 0.0.0; then
      die "baseline assembly failed; install pinned XcodeGen 2.49.1 on PATH or pass --app <path>"
    fi
    if [ ! -d "$BASE_APP" ]; then
      die "baseline app missing after assembly: $BASE_APP"
    fi
  fi
fi

baseline_status=0
BASELINE_OUT="$("$RELEASE_SCRIPT" --verify-app "$BASE_APP" 2>&1)" || baseline_status=$?
if [ "$baseline_status" -ne 0 ]; then
  die "baseline --verify-app failed on $BASE_APP: $BASELINE_OUT"
fi
echo "PASS [baseline]: $BASE_APP is accepted by --verify-app"

# Case (a): non-arm64 Mach-O in Contents/MacOS/anton-cu.
if ! command -v clang >/dev/null 2>&1; then
  die "clang not found on PATH: case (a) needs clang -arch x86_64 to build the non-arm64 stub"
fi
CASE_A="$TMP_ROOT/case-a"
if ! mkdir -p "$CASE_A"; then
  die "cannot create $CASE_A"
fi
if ! ditto "$BASE_APP" "$CASE_A/AntonCU.app"; then
  die "cannot copy the baseline app for case (a)"
fi
if ! cat > "$CASE_A/x86_64-stub.c" <<'EOF'
int main(void) { return 0; }
EOF
then
  die "cannot write the x86_64 stub source"
fi
if ! clang -arch x86_64 -o "$CASE_A/x86_64-stub" "$CASE_A/x86_64-stub.c"; then
  die "clang failed to build the x86_64 stub"
fi
stub_arch="$(lipo -archs "$CASE_A/x86_64-stub" 2>/dev/null)" || die "lipo failed on the x86_64 stub"
if [ "$stub_arch" != "x86_64" ]; then
  die "x86_64 stub has arch '$stub_arch', expected x86_64"
fi
if ! cp "$CASE_A/x86_64-stub" "$CASE_A/AntonCU.app/Contents/MacOS/anton-cu"; then
  die "cannot replace anton-cu in the case (a) copy"
fi
if ! chmod 755 "$CASE_A/AntonCU.app/Contents/MacOS/anton-cu"; then
  die "cannot chmod the case (a) binary"
fi
verify_expect_failure "a-non-arm64" "$CASE_A/AntonCU.app" "not arm64-only"

# Case (b): delete Info.plist LSUIElement.
CASE_B="$TMP_ROOT/case-b"
if ! mkdir -p "$CASE_B"; then
  die "cannot create $CASE_B"
fi
if ! ditto "$BASE_APP" "$CASE_B/AntonCU.app"; then
  die "cannot copy the baseline app for case (b)"
fi
if ! /usr/libexec/PlistBuddy -c 'Delete :LSUIElement' \
  "$CASE_B/AntonCU.app/Contents/Info.plist" >/dev/null 2>&1; then
  die "cannot delete LSUIElement in the case (b) Info.plist"
fi
verify_expect_failure "b-missing-lsui" "$CASE_B/AntonCU.app" "LSUIElement"

# Case (c): delete the bundled LaunchAgent plist.
CASE_C="$TMP_ROOT/case-c"
if ! mkdir -p "$CASE_C"; then
  die "cannot create $CASE_C"
fi
if ! ditto "$BASE_APP" "$CASE_C/AntonCU.app"; then
  die "cannot copy the baseline app for case (c)"
fi
if ! rm -f "$CASE_C/AntonCU.app/$AGENT_PLIST_REL"; then
  die "cannot delete the bundled launch-agent plist in the case (c) copy"
fi
verify_expect_failure "c-missing-agent-plist" "$CASE_C/AntonCU.app" "launch-agent plist missing"

# Case (d): signed bundle tampered with the unsigned cargo build output.
run_signed_negative() {
  local identity="${DEVELOPER_ID_APPLICATION_IDENTITY:-}"
  local case_dir="$TMP_ROOT/case-d"
  local app_copy="$case_dir/AntonCU.app"
  local signed_status status out

  if ! mkdir -p "$case_dir"; then
    die "cannot create $case_dir"
  fi
  if ! ditto "$BASE_APP" "$app_copy"; then
    die "cannot copy the baseline app for case (d)"
  fi

  signed_status=0
  codesign --verify --deep --strict "$app_copy" >/dev/null 2>&1 || signed_status=$?
  if [ "$signed_status" -ne 0 ]; then
    if [ -z "$identity" ]; then
      if [ "$SIGNED_REQUESTED" -eq 1 ]; then
        die "--signed requires a signed app bundle or DEVELOPER_ID_APPLICATION_IDENTITY"
      fi
      echo "SKIP [d-unsigned-nested]: baseline is unsigned and DEVELOPER_ID_APPLICATION_IDENTITY is empty; .github/workflows/release.yml runs this negative with release credentials"
      return 0
    fi
    # Sign the copy inside-out (no timestamp: local verification does not need one) so the
    # tamper case has a valid signature to break.
    if ! codesign --force --options runtime --sign "$identity" \
      "$app_copy/Contents/MacOS/anton-cu"; then
      die "cannot sign the case (d) copy binary anton-cu"
    fi
    if ! codesign --force --options runtime --sign "$identity" \
      "$app_copy/Contents/MacOS/AntonCU"; then
      die "cannot sign the case (d) copy executable AntonCU"
    fi
    if ! codesign --force --options runtime --sign "$identity" "$app_copy"; then
      die "cannot sign the case (d) bundle copy"
    fi
    if ! codesign --verify --deep --strict "$app_copy" >/dev/null 2>&1; then
      die "case (d) copy did not verify after signing"
    fi
  fi

  if [ ! -f "$UNSIGNED_BIN" ]; then
    if ! cargo build --release --locked --target aarch64-apple-darwin --workspace; then
      die "cannot build the unsigned cargo binary for case (d): $UNSIGNED_BIN"
    fi
  fi
  if [ ! -f "$UNSIGNED_BIN" ]; then
    die "unsigned cargo binary missing for case (d): $UNSIGNED_BIN"
  fi
  if ! cp "$UNSIGNED_BIN" "$app_copy/Contents/MacOS/anton-cu"; then
    die "cannot replace anton-cu with the unsigned cargo binary in case (d)"
  fi
  if ! chmod 755 "$app_copy/Contents/MacOS/anton-cu"; then
    die "cannot chmod the case (d) binary"
  fi

  status=0
  out="$(codesign --verify --deep --strict --verbose=2 "$app_copy" 2>&1)" || status=$?
  if [ "$status" -eq 0 ]; then
    fail "d-unsigned-nested: codesign --verify --deep --strict accepted a bundle with an unsigned nested Mach-O"
    return 0
  fi
  echo "PASS [d-unsigned-nested]: codesign --verify --deep --strict rejected the unsigned nested Mach-O"
  return 0
}

base_signed=0
if codesign --verify --deep --strict "$BASE_APP" >/dev/null 2>&1; then
  base_signed=1
fi
if [ "$SIGNED_REQUESTED" -eq 1 ] || [ -n "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ] || [ "$base_signed" -eq 1 ]; then
  run_signed_negative
else
  echo "SKIP [d-unsigned-nested]: baseline is unsigned and DEVELOPER_ID_APPLICATION_IDENTITY is empty; .github/workflows/release.yml runs this negative with release credentials"
fi

# Case (e): the release workflow's `Developer ID Installer:` grep must reject a non-Installer signer.
SAMPLE_NON_INSTALLER='Package "anton-cu-0.1.0-arm64.pkg":
   Status: signed by a certificate trusted by macOS
   Certificate Chain:
    1. Developer ID Application: Example Org (ABCDE12345)
       SHA256 Fingerprint=0000000000000000000000000000000000000000000000000000000000000000
    2. Developer ID Certification Authority
'
if grep -q 'Developer ID Installer:' <<< "$SAMPLE_NON_INSTALLER"; then
  fail "e-installer-grep: Developer ID Installer: grep accepted a Developer ID Application signer sample"
else
  echo "PASS [e-installer-grep]: Developer ID Installer: grep rejects a non-Installer signer sample"
fi

# Case (f) RT139: non-empty entitlements are rejected, empty entitlements are accepted.
CASE_F="$TMP_ROOT/case-f"
if ! mkdir -p "$CASE_F"; then
  die "cannot create $CASE_F"
fi
if ! cat > "$CASE_F/real.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.cs.allow-unsigned-executable-memory</key>
  <true/>
</dict>
</plist>
EOF
then
  die "cannot write the non-empty entitlements plist"
fi
if ! cat > "$CASE_F/empty.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict/>
</plist>
EOF
then
  die "cannot write the empty entitlements plist"
fi
if ! cp "$BASE_APP/Contents/MacOS/anton-cu" "$CASE_F/anton-cu-real"; then
  die "cannot copy anton-cu for case (f)"
fi
if ! cp "$BASE_APP/Contents/MacOS/anton-cu" "$CASE_F/anton-cu-empty"; then
  die "cannot copy anton-cu for case (f)"
fi
if ! codesign --force --sign - --entitlements "$CASE_F/real.plist" "$CASE_F/anton-cu-real" >/dev/null 2>&1; then
  die "cannot ad-hoc sign the non-empty entitlements binary for case (f)"
fi
if ! codesign --force --sign - --entitlements "$CASE_F/empty.plist" "$CASE_F/anton-cu-empty" >/dev/null 2>&1; then
  die "cannot ad-hoc sign the empty entitlements binary for case (f)"
fi
helper_expect_failure "f-entitlements-nonempty" "entitlements are not empty" \
  entitlements "$CASE_F/anton-cu-real"
helper_expect_success "f-entitlements-empty" entitlements "$CASE_F/anton-cu-empty"

# entitlements-app: a nested Mach-O with entitlements must fail; an empty bundle must pass.
if ! cat > "$CASE_F/stub.c" <<'EOF'
int main(void) { return 0; }
EOF
then
  die "cannot write the case (f) bundle stub source"
fi
if ! clang -o "$CASE_F/stub" "$CASE_F/stub.c"; then
  die "clang failed to build the case (f) bundle stub"
fi
make_case_f_bundle() {
  local bundle="$1"
  local nested_plist="$2"
  if ! mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Helpers"; then
    die "cannot create the case (f) bundle $bundle"
  fi
  if ! cp "$CASE_F/stub" "$bundle/Contents/MacOS/main" || \
    ! cp "$CASE_F/stub" "$bundle/Contents/Helpers/helper"; then
    die "cannot copy the case (f) bundle stubs into $bundle"
  fi
  if ! cat > "$bundle/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>com.example.anton-cu-test</string>
  <key>CFBundleExecutable</key>
  <string>main</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
</dict>
</plist>
EOF
  then
    die "cannot write the case (f) bundle Info.plist at $bundle"
  fi
  if ! codesign --force --sign - --entitlements "$CASE_F/empty.plist" \
    "$bundle/Contents/MacOS/main" >/dev/null 2>&1; then
    die "cannot sign the case (f) bundle main executable"
  fi
  if ! codesign --force --sign - --entitlements "$nested_plist" \
    "$bundle/Contents/Helpers/helper" >/dev/null 2>&1; then
    die "cannot sign the case (f) bundle nested Mach-O"
  fi
}
make_case_f_bundle "$CASE_F/NestedEntitlements.app" "$CASE_F/real.plist"
helper_expect_failure "f-entitlements-app-nonempty-nested" "entitlements are not empty" \
  entitlements-app "$CASE_F/NestedEntitlements.app"
make_case_f_bundle "$CASE_F/Empty.app" "$CASE_F/empty.plist"
helper_expect_success "f-entitlements-app-empty" entitlements-app "$CASE_F/Empty.app"

# Case (g) RT139: SHA256SUMS must have exactly the expected DMG+PKG lines.
CASE_G="$TMP_ROOT/case-g"
if ! mkdir -p "$CASE_G"; then
  die "cannot create $CASE_G"
fi
HASH_ZERO="$(printf '%064d' 0)"
if ! printf '%s  anton-cu-0.0.0-arm64.dmg\n%s  anton-cu-0.0.0-arm64.pkg\n' \
  "$HASH_ZERO" "$HASH_ZERO" > "$CASE_G/valid.sha256"; then
  die "cannot write the valid SHA256SUMS sample for case (g)"
fi
helper_expect_success "g-sha256sums-valid" \
  sha256sums "$CASE_G/valid.sha256" "anton-cu-0.0.0-arm64.dmg" "anton-cu-0.0.0-arm64.pkg"
if ! printf '%s  anton-cu-0.0.0-arm64.dmg\n%s  anton-cu-0.0.0-arm64.pkg\n%s  extra.txt\n' \
  "$HASH_ZERO" "$HASH_ZERO" "$HASH_ZERO" > "$CASE_G/extra.sha256"; then
  die "cannot write the extra-line SHA256SUMS sample for case (g)"
fi
helper_expect_failure "g-sha256sums-extra-line" "unexpected SHA256SUMS entry" \
  sha256sums "$CASE_G/extra.sha256" "anton-cu-0.0.0-arm64.dmg" "anton-cu-0.0.0-arm64.pkg"
if ! printf '%s  anton-cu-0.0.0-arm64.dmg\n%s  anton-cu-0.0.0-arm64.zip\n' \
  "$HASH_ZERO" "$HASH_ZERO" > "$CASE_G/wrong-name.sha256"; then
  die "cannot write the wrong-name SHA256SUMS sample for case (g)"
fi
helper_expect_failure "g-sha256sums-wrong-name" "unexpected SHA256SUMS entry" \
  sha256sums "$CASE_G/wrong-name.sha256" "anton-cu-0.0.0-arm64.dmg" "anton-cu-0.0.0-arm64.pkg"

# Case (h) RT139: the PKG identifier must be an exact attribute and the install location /Applications.
CASE_H="$TMP_ROOT/case-h"
write_pkg_fixture() {
  local dir="$1"
  local pkg_info_identifier="$2"
  local pkg_info_location="$3"
  local dist_id="$4"
  local dist_location="$5"
  local dist_comment="$6"
  local pkg_info_attrs
  if [ -n "${7:-}" ]; then
    pkg_info_attrs="$7"
  else
    pkg_info_attrs="overwrite-permissions=\"true\" identifier=\"$pkg_info_identifier\" version=\"0.0.0\" install-location=\"$pkg_info_location\""
  fi
  if ! mkdir -p "$dir/io.github.mbuckaway.anton-cu.pkg"; then
    die "cannot create the case (h) fixture directory $dir"
  fi
  if ! cat > "$dir/Distribution" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <!-- $dist_comment -->
    <pkg-ref id="$dist_id">
        <bundle-version><bundle id="io.github.mbuckaway.anton-cu"/></bundle-version>
    </pkg-ref>
    <product id="$dist_id" version="0.0.0"/>
    <choice id="$dist_id" visible="false" customLocation="$dist_location">
        <pkg-ref id="$dist_id"/>
    </choice>
</installer-gui-script>
EOF
  then
    die "cannot write the case (h) Distribution at $dir/Distribution"
  fi
  if ! cat > "$dir/io.github.mbuckaway.anton-cu.pkg/PackageInfo" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<pkg-info $pkg_info_attrs>
    <scripts>
        <preinstall file="./preinstall" timeout="600"/>
        <postinstall file="./postinstall" timeout="600"/>
    </scripts>
</pkg-info>
EOF
  then
    die "cannot write the case (h) PackageInfo at $dir/io.github.mbuckaway.anton-cu.pkg/PackageInfo"
  fi
  if ! mkdir -p "$dir/io.github.mbuckaway.anton-cu.pkg/Scripts"; then
    die "cannot create the case (h) Scripts directory at $dir/io.github.mbuckaway.anton-cu.pkg/Scripts"
  fi
  if ! cat > "$dir/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall" <<'EOF'
#!/bin/bash
for pid in $(/usr/bin/pgrep -f "/AntonCU.app/Contents/MacOS/" 2>/dev/null); do
  /bin/kill -TERM "$pid" || true
done
for pid in $(/usr/bin/pgrep -f "KimiCU.app/Contents/MacOS/" 2>/dev/null); do
  /bin/kill -TERM "$pid" || true
done
EOF
  then
    die "cannot write the case (h) preinstall at $dir/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall"
  fi
  if ! chmod +x "$dir/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall"; then
    die "cannot make the case (h) preinstall executable"
  fi
  if ! cat > "$dir/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall" <<'EOF'
#!/bin/bash
TARGET="/Applications/AntonCU.app/Contents/MacOS/anton-cu"
LINK="/usr/local/bin/anton-cu"
/bin/ln -sfn "$TARGET" "$LINK"
/bin/launchctl kickstart -k "gui/501/io.github.mbuckaway.anton-cu.service" || true
EOF
  then
    die "cannot write the case (h) postinstall at $dir/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
  fi
  if ! chmod +x "$dir/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"; then
    die "cannot make the case (h) postinstall executable"
  fi
}
write_pkg_fixture "$CASE_H/valid" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "valid"
helper_expect_success "h-pkg-valid" \
  pkg "$CASE_H/valid" io.github.mbuckaway.anton-cu /Applications
# Substring-only: the bundle id appears in a comment and the bundle element, but the id
# attributes name another identifier.
write_pkg_fixture "$CASE_H/substring" io.github.mbuckaway.anton-cu /Applications \
  com.example.other /Applications "io.github.mbuckaway.anton-cu"
helper_expect_failure "h-pkg-substring-id" "Distribution id attribute is" \
  pkg "$CASE_H/substring" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/location" io.github.mbuckaway.anton-cu /usr/local \
  io.github.mbuckaway.anton-cu /Applications "wrong install-location"
helper_expect_failure "h-pkg-install-location" "install-location attribute is not /Applications" \
  pkg "$CASE_H/location" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/custom-location" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /usr/local "wrong customLocation"
helper_expect_failure "h-pkg-custom-location" "customLocation is" \
  pkg "$CASE_H/custom-location" io.github.mbuckaway.anton-cu /Applications
# PackageInfo identifier names another bundle.
write_pkg_fixture "$CASE_H/wrong-pkg-id" com.example.other /Applications \
  io.github.mbuckaway.anton-cu /Applications "wrong PackageInfo identifier"
helper_expect_failure "h-pkg-wrong-identifier" "PackageInfo identifier attribute is not" \
  pkg "$CASE_H/wrong-pkg-id" io.github.mbuckaway.anton-cu /Applications
# PackageInfo spoof: the bundle id appears inside x-identifier but the real identifier is wrong.
write_pkg_fixture "$CASE_H/spoof-pkg-id" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "spoofed PackageInfo identifier" \
  'overwrite-permissions="true" x-identifier="io.github.mbuckaway.anton-cu" identifier="com.example.other" install-location="/Applications"'
helper_expect_failure "h-pkg-spoof-identifier" "PackageInfo identifier attribute is not" \
  pkg "$CASE_H/spoof-pkg-id" io.github.mbuckaway.anton-cu /Applications
# Multiline PackageInfo: the attributes are not on the <pkg-info> line.
write_pkg_fixture "$CASE_H/multiline-pkg-info" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "multiline PackageInfo"
if ! cat > "$CASE_H/multiline-pkg-info/io.github.mbuckaway.anton-cu.pkg/PackageInfo" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<pkg-info
    overwrite-permissions="true"
    identifier="io.github.mbuckaway.anton-cu"
    version="0.0.0"
    install-location="/Applications">
</pkg-info>
EOF
then
  die "cannot write the multiline case (h) PackageInfo"
fi
helper_expect_failure "h-pkg-multiline-packageinfo" "PackageInfo identifier attribute is not" \
  pkg "$CASE_H/multiline-pkg-info" io.github.mbuckaway.anton-cu /Applications
# Multiline Distribution tag: the pkg-ref attributes are on a following line. This used to
# hang the awk attribute loop; it must be rejected.
write_pkg_fixture "$CASE_H/multiline-dist-tag" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "multiline Distribution tag"
if ! cat > "$CASE_H/multiline-dist-tag/Distribution" <<'EOF'
<?xml version="1.0" encoding="utf-8"?>
<installer-gui-script minSpecVersion="2">
    <pkg-ref
        id="io.github.mbuckaway.anton-cu">
    </pkg-ref>
    <product id="io.github.mbuckaway.anton-cu" version="0.0.0"/>
    <choice id="io.github.mbuckaway.anton-cu" visible="false" customLocation="/Applications">
        <pkg-ref id="io.github.mbuckaway.anton-cu"/>
    </choice>
</installer-gui-script>
EOF
then
  die "cannot write the multiline case (h) Distribution"
fi
helper_expect_failure "h-pkg-multiline-distribution" "has no id attribute" \
  pkg "$CASE_H/multiline-dist-tag" io.github.mbuckaway.anton-cu /Applications
# The component package must carry the postinstall CLI symlink script.
write_pkg_fixture "$CASE_H/no-postinstall" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "missing postinstall"
rm -f "$CASE_H/no-postinstall/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
helper_expect_failure "h-pkg-missing-postinstall" "has no Scripts/postinstall" \
  pkg "$CASE_H/no-postinstall" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/wrong-cli-link" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "wrong CLI link target"
printf '#!/bin/bash\n/bin/ln -sfn "/Applications/AntonCU.app/Contents/MacOS/anton-cu" "/opt/anton-cu"\n' \
  > "$CASE_H/wrong-cli-link/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
chmod +x "$CASE_H/wrong-cli-link/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
helper_expect_failure "h-pkg-wrong-cli-link" "does not install /usr/local/bin/anton-cu" \
  pkg "$CASE_H/wrong-cli-link" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/no-bundled-cli" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "wrong bundled CLI path"
printf '#!/bin/bash\n/bin/ln -sfn "/opt/anton-cu" "/usr/local/bin/anton-cu"\n' \
  > "$CASE_H/no-bundled-cli/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
chmod +x "$CASE_H/no-bundled-cli/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
helper_expect_failure "h-pkg-no-bundled-cli" "does not link the bundled CLI" \
  pkg "$CASE_H/no-bundled-cli" io.github.mbuckaway.anton-cu /Applications
# The installer must stop running Anton-CU/legacy KimiCU processes and restart the service.
write_pkg_fixture "$CASE_H/no-preinstall" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "missing preinstall"
rm -f "$CASE_H/no-preinstall/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall"
helper_expect_failure "h-pkg-missing-preinstall" "has no Scripts/preinstall" \
  pkg "$CASE_H/no-preinstall" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/preinstall-no-stop" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "preinstall without process stop"
printf '#!/bin/bash\nexit 0\n' \
  > "$CASE_H/preinstall-no-stop/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall"
chmod +x "$CASE_H/preinstall-no-stop/io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall"
helper_expect_failure "h-pkg-preinstall-no-stop" "does not stop running Anton-CU/KimiCU processes" \
  pkg "$CASE_H/preinstall-no-stop" io.github.mbuckaway.anton-cu /Applications
write_pkg_fixture "$CASE_H/postinstall-no-restart" io.github.mbuckaway.anton-cu /Applications \
  io.github.mbuckaway.anton-cu /Applications "postinstall without service restart"
printf '#!/bin/bash\n/bin/ln -sfn "/Applications/AntonCU.app/Contents/MacOS/anton-cu" "/usr/local/bin/anton-cu"\n' \
  > "$CASE_H/postinstall-no-restart/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
chmod +x "$CASE_H/postinstall-no-restart/io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall"
helper_expect_failure "h-pkg-postinstall-no-restart" "does not restart the service" \
  pkg "$CASE_H/postinstall-no-restart" io.github.mbuckaway.anton-cu /Applications

# Case (i)-(k) RT147: the bundled LaunchAgent plist contract.
mutate_agent_plist() {
  local label="$1"
  local pattern="$2"
  local command="$3"
  local case_dir="$TMP_ROOT/case-$label"
  if ! mkdir -p "$case_dir"; then
    die "cannot create $case_dir"
  fi
  if ! ditto "$BASE_APP" "$case_dir/AntonCU.app"; then
    die "cannot copy the baseline app for case ($label)"
  fi
  if ! /usr/libexec/PlistBuddy -c "$command" \
    "$case_dir/AntonCU.app/$AGENT_PLIST_REL" >/dev/null 2>&1; then
    die "cannot apply '$command' to the case ($label) launch-agent plist"
  fi
  verify_expect_failure "$label" "$case_dir/AntonCU.app" "$pattern"
}
mutate_agent_plist "i-machservices" "MachServices" "Add :MachServices dict"
mutate_agent_plist "j-runatload" "RunAtLoad" "Set :RunAtLoad false"
mutate_agent_plist "k-keepalive" "KeepAlive" "Set :KeepAlive:SuccessfulExit true"

if [ "$FAILURES" -ne 0 ]; then
  err "negative harness failed: $FAILURES case(s) failed"
  exit 1
fi
echo "negative harness passed"
