#!/bin/bash
#
# Build, assemble, verify, sign, notarize and package the arm64 release (CI-AND-RELEASE.md §5.2-§5.10).
#
# Usage:
#   scripts/release-macos.sh --assemble-only --version <v> [--bundle-version <n>]
#   scripts/release-macos.sh --verify-app <path> [--version <v>] [--bundle-version <n>]
#   scripts/release-macos.sh --sign --version <v> [--bundle-version <n>]
#
# --assemble-only builds with the XcodeGen archive path (pinned XcodeGen 2.49.1 on PATH) and performs
# the structural asserts; it touches no signing or secrets.
# --verify-app runs the same structural asserts against an existing app bundle; no build, no sign.
#   When --version / --bundle-version are omitted, the expected values come from the bundle's
#   Info.plist; the binary --version assert always compares against the workspace version.
# --sign runs the preflight, assembles, signs inside-out, notarizes and staples the app and DMG,
# builds, notarizes and staples the installer PKG, writes SHA256SUMS over the DMG and PKG,
# and signs it with minisign.
# Never imports a keychain, never uploads, never echoes a credential. Bash 3.2 compatible.
set -uo pipefail

err() {
  echo "[$(date +'%Y-%m-%dT%H:%M:%S%z')]: $*" >&2
}

die() {
  err "$*"
  exit 1
}

run() {
  local desc="$1"
  shift
  if ! "$@"; then
    die "$desc failed"
  fi
}

INVOCATION_DIR="$(pwd)" || die "cannot resolve invocation directory"
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" || die "cannot resolve repository root"
cd "$REPO_ROOT" || die "cannot enter repository root"

MODE=""
VERSION=""
BUNDLE_VERSION_ARG=""
VERIFY_APP_PATH=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --assemble-only)
      if [ -n "$MODE" ]; then
        die "--assemble-only, --sign and --verify-app are mutually exclusive"
      fi
      MODE="assemble"
      shift
      ;;
    --sign)
      if [ -n "$MODE" ]; then
        die "--assemble-only, --sign and --verify-app are mutually exclusive"
      fi
      MODE="sign"
      shift
      ;;
    --verify-app)
      if [ -n "$MODE" ]; then
        die "--assemble-only, --sign and --verify-app are mutually exclusive"
      fi
      if [ "$#" -lt 2 ]; then
        die "--verify-app requires a path"
      fi
      MODE="verify"
      VERIFY_APP_PATH="$2"
      shift 2
      ;;
    --version)
      if [ "$#" -lt 2 ]; then
        die "--version requires a value"
      fi
      VERSION="$2"
      shift 2
      ;;
    --bundle-version)
      if [ "$#" -lt 2 ]; then
        die "--bundle-version requires a value"
      fi
      BUNDLE_VERSION_ARG="$2"
      shift 2
      ;;
    *)
      die "unknown argument: $1"
      ;;
  esac
done

if [ -z "$MODE" ]; then
  die "missing mode: use --assemble-only, --sign or --verify-app <path>"
fi

if [ "$MODE" = "verify" ]; then
  case "$VERIFY_APP_PATH" in
    /*) ;;
    *) VERIFY_APP_PATH="$INVOCATION_DIR/$VERIFY_APP_PATH" ;;
  esac
  if [ ! -d "$VERIFY_APP_PATH" ]; then
    die "app bundle not found: $VERIFY_APP_PATH"
  fi
  if [ -z "$VERSION" ]; then
    if ! VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
      "$VERIFY_APP_PATH/Contents/Info.plist" 2>/dev/null)"; then
      die "cannot read CFBundleShortVersionString from $VERIFY_APP_PATH/Contents/Info.plist; pass --version"
    fi
  fi
  if [ -z "$BUNDLE_VERSION_ARG" ]; then
    if ! BUNDLE_VERSION_ARG="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' \
      "$VERIFY_APP_PATH/Contents/Info.plist" 2>/dev/null)"; then
      die "cannot read CFBundleVersion from $VERIFY_APP_PATH/Contents/Info.plist; pass --bundle-version"
    fi
  fi
  BUNDLE_VERSION="$BUNDLE_VERSION_ARG"
else
  if [ -z "$VERSION" ]; then
    die "missing required --version <v>"
  fi
  BUNDLE_VERSION="${BUNDLE_VERSION_ARG:-${BUNDLE_VERSION:-}}"
  if [ -z "$BUNDLE_VERSION" ]; then
    if ! BUNDLE_VERSION="$(git rev-list --count HEAD 2>/dev/null)"; then
      die "cannot determine bundle version from git history; pass --bundle-version"
    fi
  fi
fi
if [ -z "$BUNDLE_VERSION" ]; then
  die "bundle version is empty"
fi

# The binary reports the workspace version (CARGO_PKG_VERSION), not the plist --version:
# --assemble-only --version 0.0.0 is a smoke that must pass while the guard enforces
# plist version == workspace version on a release.
if [ ! -f "$REPO_ROOT/Cargo.toml" ]; then
  die "Cargo.toml missing: $REPO_ROOT/Cargo.toml"
fi
if ! WORKSPACE_VERSION="$(awk '
  /^\[workspace\.package\][[:space:]]*$/ { in_section = 1; next }
  /^\[/ { in_section = 0 }
  in_section && /^[[:space:]]*version[[:space:]]*=/ {
    line = $0
    sub(/^[^=]*=[[:space:]]*"/, "", line)
    sub(/".*$/, "", line)
    print line
    exit
  }
' "$REPO_ROOT/Cargo.toml")"; then
  die "cannot read [workspace.package] version from Cargo.toml"
fi
if [ -z "$WORKSPACE_VERSION" ]; then
  die "Cargo.toml has no [workspace.package] version"
fi

APP="$REPO_ROOT/dist/AntonCU.app"
ARCHIVE="$REPO_ROOT/build/AntonCU.xcarchive"
ARCHIVE_APP="$ARCHIVE/Products/Applications/AntonCU.app"
AGENT_PLIST_NAME="io.github.mbuckaway.anton-cu.service.plist"
APP_BUNDLE_ID="io.github.mbuckaway.anton-cu"
LOCALIZABLE_KEY="agents.agent-claude"

SCRATCH=""
cleanup() {
  if [ -n "$SCRATCH" ] && [ -d "$SCRATCH" ]; then
    rm -rf "$SCRATCH"
  fi
}

assert_arm64() {
  local bin="$1"
  local archs
  if ! archs="$(lipo -archs "$bin" 2>/dev/null)"; then
    die "lipo failed on $bin"
  fi
  if [ "$archs" != "arm64" ]; then
    die "binary is not arm64-only (got '$archs'): $bin"
  fi
}

assert_plist_string() {
  local plist="$1"
  local key="$2"
  local want="$3"
  local got
  if ! got="$(/usr/libexec/PlistBuddy -c "Print :$key" "$plist" 2>/dev/null)"; then
    die "plist missing key $key: $plist"
  fi
  if [ "$got" != "$want" ]; then
    die "plist key $key mismatch (got '$got', want '$want'): $plist"
  fi
}

assert_no_override() {
  local bin="$1"
  local out
  if ! out="$(strings -a "$bin" 2>/dev/null)"; then
    die "strings failed on $bin"
  fi
  if printf '%s\n' "$out" | grep -F -e 'ANTON_CU_ALLOW_UNSIGNED_PEERS' -e 'dev-allow-unsigned' >/dev/null; then
    die "release binary carries an unsigned-peer override string: $bin"
  fi
  if ! out="$(nm -a "$bin" 2>/dev/null)"; then
    die "nm failed on $bin"
  fi
  if printf '%s\n' "$out" | grep -F -e 'ANTON_CU_ALLOW_UNSIGNED_PEERS' -e 'dev-allow-unsigned' >/dev/null; then
    die "release binary carries an unsigned-peer override symbol: $bin"
  fi
}

# Structural asserts shared by assemble() and --verify-app.
verify_app() {
  local app="$1"
  local info_plist="$app/Contents/Info.plist"
  local anton_bin="$app/Contents/MacOS/anton-cu"
  local ui_bin="$app/Contents/MacOS/AntonCU"
  local agent_plist="$app/Contents/Library/LaunchAgents/$AGENT_PLIST_NAME"
  local strings_file="$app/Contents/Resources/en.lproj/Localizable.strings"
  local keep_alive

  if [ ! -d "$app" ]; then
    die "app bundle not found: $app"
  fi
  if [ ! -f "$info_plist" ]; then
    die "Info.plist missing: $info_plist"
  fi
  if [ ! -x "$anton_bin" ]; then
    die "bundle binary missing or not executable: $anton_bin"
  fi
  if [ ! -x "$ui_bin" ]; then
    die "bundle executable missing or not executable: $ui_bin"
  fi

  assert_arm64 "$anton_bin"
  assert_arm64 "$ui_bin"

  run "lint Info.plist" plutil -lint "$info_plist"

  # Required keys and values only: the Xcode archive also carries its own keys
  # (CFBundleDevelopmentRegion, CFBundleSupportedPlatforms, DT*, etc.), so an exact key count
  # would reject a valid archive. The required set below is what the app contract fixes.
  assert_plist_string "$info_plist" "CFBundleIdentifier" "$APP_BUNDLE_ID"
  assert_plist_string "$info_plist" "CFBundleExecutable" "AntonCU"
  assert_plist_string "$info_plist" "CFBundlePackageType" "APPL"
  assert_plist_string "$info_plist" "LSUIElement" "true"
  assert_plist_string "$info_plist" "CFBundleShortVersionString" "$VERSION"
  assert_plist_string "$info_plist" "CFBundleVersion" "$BUNDLE_VERSION"
  assert_plist_string "$info_plist" "LSMinimumSystemVersion" "14.0"

  if [ ! -f "$agent_plist" ]; then
    die "launch-agent plist missing: $agent_plist"
  fi
  run "lint launch-agent plist" plutil -lint "$agent_plist"
  assert_plist_string "$agent_plist" "ProgramArguments:0" "anton-cu"
  assert_plist_string "$agent_plist" "ProgramArguments:1" "service"
  if /usr/libexec/PlistBuddy -c 'Print :ProgramArguments:2' "$agent_plist" >/dev/null 2>&1; then
    die "launch-agent ProgramArguments must carry exactly two entries: $agent_plist"
  fi
  assert_plist_string "$agent_plist" "BundleProgram" "Contents/MacOS/anton-cu"
  # The agent is a plain RunAtLoad process, not an on-demand XPC endpoint: no MachServices.
  if /usr/libexec/PlistBuddy -c 'Print :MachServices' "$agent_plist" >/dev/null 2>&1; then
    die "launch-agent plist must not declare MachServices: $agent_plist"
  fi
  assert_plist_string "$agent_plist" "RunAtLoad" "true"
  assert_plist_string "$agent_plist" "KeepAlive:SuccessfulExit" "false"
  if ! keep_alive="$(/usr/bin/plutil -extract KeepAlive json -o - "$agent_plist" 2>/dev/null)"; then
    die "launch-agent plist missing key KeepAlive: $agent_plist"
  fi
  if [ "$keep_alive" != '{"SuccessfulExit":false}' ]; then
    die "launch-agent KeepAlive mismatch (got '$keep_alive', want '{\"SuccessfulExit\":false}'): $agent_plist"
  fi

  # R1: the compiled string catalog must ship en.lproj/Localizable.strings and resolve a key.
  if [ ! -f "$strings_file" ]; then
    die "localizable strings missing (R1): $strings_file"
  fi
  local localized
  if ! localized="$(/usr/bin/plutil -extract "agents\\.agent-claude" raw -o - \
    "$strings_file" 2>/dev/null)"; then
    die "localizable strings missing key $LOCALIZABLE_KEY: $strings_file"
  fi
  if [ -z "$localized" ]; then
    die "localizable strings key $LOCALIZABLE_KEY has an empty value: $strings_file"
  fi

  assert_no_override "$anton_bin"

  local reported
  if ! reported="$("$anton_bin" --version 2>/dev/null)"; then
    die "anton-cu --version failed: $anton_bin"
  fi
  if [ "$reported" != "$WORKSPACE_VERSION" ]; then
    die "anton-cu --version printed '$reported', expected workspace version '$WORKSPACE_VERSION'"
  fi
}

assemble() {
  if ! command -v xcodegen >/dev/null 2>&1; then
    die "xcodegen not found on PATH; install pinned XcodeGen 2.49.1 (digest in docs/runbooks/mockups-to-mac-app.md §3)"
  fi
  if [ ! -f "$REPO_ROOT/apps/AntonCU/project.yml" ]; then
    die "XcodeGen manifest missing: apps/AntonCU/project.yml"
  fi

  run "cargo release build" \
    cargo build --release --locked --target aarch64-apple-darwin --workspace
  run "generate Xcode project" \
    xcodegen generate --spec apps/AntonCU/project.yml
  if ! rm -rf "$ARCHIVE"; then
    die "cannot clear $ARCHIVE"
  fi
  run "Xcode archive" \
    xcodebuild -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU \
      -configuration Release \
      -destination 'platform=macOS,arch=arm64' \
      -archivePath "$ARCHIVE" archive \
      CODE_SIGNING_ALLOWED=NO \
      MARKETING_VERSION="$VERSION" \
      CURRENT_PROJECT_VERSION="$BUNDLE_VERSION"
  if [ ! -d "$ARCHIVE_APP" ]; then
    die "archived app missing: $ARCHIVE_APP"
  fi
  if ! rm -rf "$APP"; then
    die "cannot clear $APP"
  fi
  run "create dist directory" mkdir -p "$REPO_ROOT/dist"
  run "copy archived app to dist" ditto "$ARCHIVE_APP" "$APP"
  verify_app "$APP"
  echo "assembled $APP (version $VERSION, bundle $BUNDLE_VERSION)"
}

# Sign one nested Mach-O with the app's bundle identifier. The UDS peer gate
# compares the peer's code-signing identifier (kSecCodeInfoIdentifier) with the
# app bundle id; codesign defaults a nested helper to its filename, which makes
# the running `anton-cu mcp` front-end fail the gate as "rejected peer identity".
sign_macho() {
  local bin="$1"
  run "codesign $bin" \
    codesign --force --options runtime --timestamp \
      --identifier "$APP_BUNDLE_ID" \
      --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" "$bin"
}

# Assert a signed Mach-O carries the app identity the UDS peer gate requires.
assert_macho_identifier() {
  local bin="$1" got
  got="$(codesign -dv --verbose=2 "$bin" 2>&1 | awk -F= '/^Identifier=/{print $2; exit}')"
  if [ "$got" != "$APP_BUNDLE_ID" ]; then
    die "signed Identifier of $bin is '$got', expected '$APP_BUNDLE_ID'"
  fi
}

notarize_submit() {
  local path="$1"
  run "notarytool submit $path" \
    xcrun notarytool submit "$path" \
      --key "$APPSTORE_API_KEY_PATH" \
      --key-id "$APPSTORE_API_KEY_ID" \
      --issuer "$APPSTORE_API_ISSUER_ID" \
      --wait
}

# Static check of the installer receipt identifier: PackageInfo identifier is what `pkgutil`
# records on install, so the Homebrew cask uninstalls with pkgutil: "io.github.mbuckaway.anton-cu".
# PackageInfo is XML with a <pkg-info> root (not a plist), so plutil cannot read it; parse the
# identifier attribute from the <pkg-info ...> element with awk.
assert_pkg_identifier() {
  local pkg="$1"
  local expand_dir="$SCRATCH/pkg-expanded"
  local pkg_info got_id
  if ! rm -rf "$expand_dir"; then
    die "cannot clear $expand_dir"
  fi
  if ! pkgutil --expand "$pkg" "$expand_dir"; then
    die "cannot expand PKG to verify the installer receipt identifier: $pkg"
  fi
  pkg_info="$(find "$expand_dir" -type f -name PackageInfo 2>/dev/null | sed -n '1p')"
  if [ -z "$pkg_info" ]; then
    die "expanded PKG has no PackageInfo: $pkg"
  fi
  got_id="$(awk '
    /<pkg-info/ {
      line = $0
      if (match(line, /identifier="[^"]*"/)) {
        print substr(line, RSTART + 12, RLENGTH - 13)
        exit
      }
    }
  ' "$pkg_info")"
  if [ -z "$got_id" ]; then
    die "cannot read PackageInfo identifier: $pkg_info"
  fi
  if [ "$got_id" != "$APP_BUNDLE_ID" ]; then
    die "PKG PackageInfo identifier is '$got_id', expected '$APP_BUNDLE_ID'"
  fi
}

# The component package carries a postinstall script that links the bundled CLI into
# /usr/local/bin; verify the expanded component really holds it (§5.5.1).
assert_pkg_cli_link() {
  local expand_dir="$SCRATCH/pkg-expanded"
  local script="$expand_dir/$APP_BUNDLE_ID.pkg/Scripts/postinstall"
  if [ ! -f "$script" ]; then
    die "expanded PKG has no Scripts/postinstall: $script"
  fi
  if [ ! -x "$script" ]; then
    die "PKG postinstall script is not executable: $script"
  fi
  if ! grep -F -q "/usr/local/bin/anton-cu" "$script"; then
    die "PKG postinstall script does not install /usr/local/bin/anton-cu"
  fi
  if ! grep -F -q "/Applications/AntonCU.app/Contents/MacOS/anton-cu" "$script"; then
    die "PKG postinstall script does not link the bundled CLI"
  fi
  if ! grep -F -q "launchctl kickstart" "$script"; then
    die "PKG postinstall script does not restart the service"
  fi
}

# The component package carries a preinstall script that stops any running Anton-CU or
# legacy KimiCU processes so no pre-upgrade binary keeps running; verify it (§5.5.1).
assert_pkg_stop_running() {
  local expand_dir="$SCRATCH/pkg-expanded"
  local script="$expand_dir/$APP_BUNDLE_ID.pkg/Scripts/preinstall"
  if [ ! -f "$script" ]; then
    die "expanded PKG has no Scripts/preinstall: $script"
  fi
  if [ ! -x "$script" ]; then
    die "PKG preinstall script is not executable: $script"
  fi
  if ! grep -F -q "pgrep" "$script" || ! grep -F -q "/bin/kill" "$script"; then
    die "PKG preinstall script does not stop running processes"
  fi
  if ! grep -F -q "/AntonCU.app/Contents/MacOS/" "$script"; then
    die "PKG preinstall script does not stop running Anton-CU processes"
  fi
  if ! grep -F -q "KimiCU.app/Contents/MacOS/" "$script"; then
    die "PKG preinstall script does not stop running legacy KimiCU processes"
  fi
}

sign_release() {
  if [ ! -x "$REPO_ROOT/packaging/check-signing.sh" ]; then
    die "preflight script missing or not executable: packaging/check-signing.sh"
  fi
  if ! "$REPO_ROOT/packaging/check-signing.sh"; then
    die "signing preflight failed"
  fi

  assemble

  if ! SCRATCH="$(mktemp -d)"; then
    die "cannot create scratch directory"
  fi

  local identity="$DEVELOPER_ID_APPLICATION_IDENTITY"
  if [ -z "${DEVELOPER_ID_INSTALLER_IDENTITY:-}" ]; then
    die "DEVELOPER_ID_INSTALLER_IDENTITY is empty"
  fi
  local dmg="$REPO_ROOT/dist/anton-cu-$VERSION-arm64.dmg"
  local pkg="$REPO_ROOT/dist/anton-cu-$VERSION-arm64.pkg"

  # Sign every nested Mach-O inside-out, then the bundle (§5.3).
  sign_macho "$APP/Contents/MacOS/anton-cu"
  sign_macho "$APP/Contents/MacOS/AntonCU"
  assert_macho_identifier "$APP/Contents/MacOS/anton-cu"
  assert_macho_identifier "$APP/Contents/MacOS/AntonCU"

  local nested_list="$SCRATCH/nested.txt"
  if ! find "$APP/Contents" -type f -not -path "*/_CodeSignature/*" > "$nested_list"; then
    die "cannot enumerate bundle contents"
  fi
  local f
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    case "$f" in
      "$APP/Contents/MacOS/anton-cu"|"$APP/Contents/MacOS/AntonCU") continue ;;
    esac
    if file "$f" 2>/dev/null | grep -F 'Mach-O' >/dev/null; then
      sign_macho "$f"
    fi
  done < "$nested_list"

  run "codesign bundle" \
    codesign --force --options runtime --timestamp --sign "$identity" "$APP"
  run "verify bundle signature" \
    codesign --verify --deep --strict --verbose=2 "$APP"

  # Notarize and staple the app (§5.4).
  local notarize_zip="$SCRATCH/AntonCU-notarize.zip"
  run "zip app for notarization" ditto -c -k --keepParent "$APP" "$notarize_zip"
  notarize_submit "$notarize_zip"
  run "staple app" xcrun stapler staple "$APP"
  run "validate app staple" xcrun stapler validate "$APP"
  run "verify stapled app" \
    codesign --verify --deep --strict --verbose=2 "$APP"

  # Build, sign, notarize, staple the DMG (§5.5).
  local dmgroot="$REPO_ROOT/dist/dmgroot"
  if ! rm -rf "$dmgroot"; then
    die "cannot clear $dmgroot"
  fi
  run "create dmgroot" mkdir -p "$dmgroot"
  run "copy stapled app into dmgroot" ditto "$APP" "$dmgroot/AntonCU.app"
  run "create Applications symlink" ln -s /Applications "$dmgroot/Applications"
  run "create DMG" \
    hdiutil create -volname "AntonCU $VERSION" -srcfolder "$dmgroot" -ov -format UDZO "$dmg"
  run "sign DMG" codesign --force --timestamp --sign "$identity" "$dmg"
  notarize_submit "$dmg"
  run "staple DMG" xcrun stapler staple "$dmg"
  run "verify DMG" hdiutil verify "$dmg"
  run "verify DMG signature" codesign --verify --verbose=2 "$dmg"
  run "validate DMG staple" xcrun stapler validate "$dmg"
  run "assess DMG" \
    spctl --assess --type open --context context:primary-signature -vv "$dmg"

  # Build, sign, notarize, staple and verify the installer PKG (§5.5.1). The component package
  # embeds the postinstall script (macOS Installer runs package scripts from the component, not
  # from the product-level Scripts directory); productbuild wraps it with the distribution.
  local component_pkg="$SCRATCH/$APP_BUNDLE_ID.pkg"
  local dist_xml="$SCRATCH/Distribution.xml"
  run "build component PKG" \
    pkgbuild --component "$APP" \
      --install-location /Applications \
      --identifier "$APP_BUNDLE_ID" \
      --version "$VERSION" \
      --scripts "$REPO_ROOT/packaging/pkg-scripts" \
      "$component_pkg"
  if ! sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUNDLE_VERSION@/$BUNDLE_VERSION/g" \
      "$REPO_ROOT/packaging/pkg-distribution.xml" > "$dist_xml"; then
    die "cannot render the PKG distribution from packaging/pkg-distribution.xml"
  fi
  run "build PKG" \
    productbuild --distribution "$dist_xml" \
      --package-path "$SCRATCH" \
      --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp "$pkg"
  if [ ! -f "$pkg" ]; then
    die "PKG was not produced: $pkg"
  fi
  assert_pkg_identifier "$pkg"
  assert_pkg_cli_link
  assert_pkg_stop_running
  notarize_submit "$pkg"
  run "staple PKG" xcrun stapler staple "$pkg"
  run "validate PKG staple" xcrun stapler validate "$pkg"
  run "verify PKG signature" pkgutil --check-signature "$pkg"
  run "assess PKG" spctl --assess --type install -vv "$pkg"

  # Checksums and minisign signature over the DMG and PKG (§5.6).
  if ! (cd "$REPO_ROOT/dist" && shasum -a 256 "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" > SHA256SUMS); then
    die "shasum SHA256SUMS failed"
  fi
  if ! (cd "$REPO_ROOT/dist" && minisign -Sm SHA256SUMS -s "$MINISIGN_SECRET_KEY_PATH"); then
    die "minisign SHA256SUMS failed"
  fi
  if [ ! -f "$REPO_ROOT/dist/SHA256SUMS.minisig" ]; then
    die "SHA256SUMS.minisig was not produced"
  fi
  echo "signed release artifacts ready in dist/ (DMG + PKG)"
}

trap cleanup EXIT

case "$MODE" in
  assemble)
    assemble
    ;;
  verify)
    verify_app "$VERIFY_APP_PATH"
    echo "verified $VERIFY_APP_PATH (version $VERSION, bundle $BUNDLE_VERSION)"
    ;;
  sign)
    sign_release
    ;;
esac
