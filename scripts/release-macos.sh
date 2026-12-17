#!/bin/bash
#
# Build, assemble, sign, notarize and package the arm64 release (CI-AND-RELEASE.md §5.2-§5.10).
#
# Usage:
#   scripts/release-macos.sh --assemble-only --version <v> [--bundle-version <n>]
#   scripts/release-macos.sh --sign --version <v> [--bundle-version <n>]
#
# --assemble-only builds and performs the structural asserts; it touches no signing or secrets.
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

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" || die "cannot resolve repository root"
cd "$REPO_ROOT" || die "cannot enter repository root"

MODE=""
VERSION=""
BUNDLE_VERSION_ARG=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --assemble-only)
      if [ -n "$MODE" ]; then
        die "--assemble-only and --sign are mutually exclusive"
      fi
      MODE="assemble"
      shift
      ;;
    --sign)
      if [ -n "$MODE" ]; then
        die "--assemble-only and --sign are mutually exclusive"
      fi
      MODE="sign"
      shift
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
  die "missing mode: use --assemble-only or --sign"
fi
if [ -z "$VERSION" ]; then
  die "missing required --version <v>"
fi

BUNDLE_VERSION="${BUNDLE_VERSION_ARG:-${BUNDLE_VERSION:-}}"
if [ -z "$BUNDLE_VERSION" ]; then
  if ! BUNDLE_VERSION="$(git rev-list --count HEAD 2>/dev/null)"; then
    die "cannot determine bundle version from git history; pass --bundle-version"
  fi
fi
if [ -z "$BUNDLE_VERSION" ]; then
  die "bundle version is empty"
fi

APP="$REPO_ROOT/dist/AntonCU.app"
AGENT_PLIST_SRC="$REPO_ROOT/apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist"
AGENT_PLIST_NAME="io.github.mbuckaway.anton-cu.service.plist"
APP_BUNDLE_ID="io.github.mbuckaway.anton-cu"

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
    die "Info.plist missing key: $key"
  fi
  if [ "$got" != "$want" ]; then
    die "Info.plist key $key mismatch (got '$got')"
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

assemble() {
  run "cargo release build" \
    cargo build --release --locked --target aarch64-apple-darwin --workspace
  run "swift release build" \
    swift build -c release --package-path apps/AntonCU --arch arm64

  local swift_bin_path swift_bin rust_bin
  if ! swift_bin_path="$(swift build --show-bin-path -c release --package-path apps/AntonCU --arch arm64 2>/dev/null)"; then
    die "cannot resolve swift build bin path"
  fi
  swift_bin="$swift_bin_path/AntonCU"
  rust_bin="$REPO_ROOT/target/aarch64-apple-darwin/release/anton-cu"
  if [ ! -x "$swift_bin" ]; then
    die "swift build output missing: $swift_bin"
  fi
  if [ ! -x "$rust_bin" ]; then
    die "cargo build output missing: $rust_bin"
  fi
  if [ ! -f "$AGENT_PLIST_SRC" ]; then
    die "launch-agent plist missing: $AGENT_PLIST_SRC"
  fi

  if ! rm -rf "$APP"; then
    die "cannot clear $APP"
  fi
  run "create bundle directories" \
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Library/LaunchAgents"
  run "copy anton-cu binary" cp "$rust_bin" "$APP/Contents/MacOS/anton-cu"
  run "copy AntonCU binary" cp "$swift_bin" "$APP/Contents/MacOS/AntonCU"
  run "copy launch-agent plist" \
    cp "$AGENT_PLIST_SRC" "$APP/Contents/Library/LaunchAgents/$AGENT_PLIST_NAME"

  if ! cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key>
	<string>$APP_BUNDLE_ID</string>
	<key>CFBundleExecutable</key>
	<string>AntonCU</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>LSUIElement</key>
	<true/>
	<key>CFBundleShortVersionString</key>
	<string>$VERSION</string>
	<key>CFBundleVersion</key>
	<string>$BUNDLE_VERSION</string>
	<key>LSMinimumSystemVersion</key>
	<string>14.0</string>
</dict>
</plist>
EOF
  then
    die "cannot write Info.plist"
  fi

  # Structural asserts (§5.2).
  assert_arm64 "$APP/Contents/MacOS/anton-cu"
  assert_arm64 "$APP/Contents/MacOS/AntonCU"

  run "lint Info.plist" plutil -lint "$APP/Contents/Info.plist"
  run "lint launch-agent plist" \
    plutil -lint "$APP/Contents/Library/LaunchAgents/$AGENT_PLIST_NAME"

  assert_plist_string "$APP/Contents/Info.plist" "CFBundleIdentifier" "$APP_BUNDLE_ID"
  assert_plist_string "$APP/Contents/Info.plist" "CFBundleExecutable" "AntonCU"
  assert_plist_string "$APP/Contents/Info.plist" "CFBundlePackageType" "APPL"
  assert_plist_string "$APP/Contents/Info.plist" "LSUIElement" "true"
  assert_plist_string "$APP/Contents/Info.plist" "CFBundleShortVersionString" "$VERSION"
  assert_plist_string "$APP/Contents/Info.plist" "CFBundleVersion" "$BUNDLE_VERSION"
  assert_plist_string "$APP/Contents/Info.plist" "LSMinimumSystemVersion" "14.0"

  local info_xml key_count
  if ! info_xml="$(plutil -convert xml1 -o - "$APP/Contents/Info.plist" 2>/dev/null)"; then
    die "cannot convert Info.plist to xml1"
  fi
  key_count="$(printf '%s\n' "$info_xml" | grep -c '<key>')"
  if [ "$key_count" != "7" ]; then
    die "Info.plist must carry exactly 7 keys (got $key_count)"
  fi

  local agent_plist="$APP/Contents/Library/LaunchAgents/$AGENT_PLIST_NAME"
  if [ ! -f "$agent_plist" ]; then
    die "bundled launch-agent plist missing"
  fi
  local arg0 arg1
  if ! arg0="$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$agent_plist" 2>/dev/null)"; then
    die "launch-agent plist missing ProgramArguments:0"
  fi
  if ! arg1="$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:1' "$agent_plist" 2>/dev/null)"; then
    die "launch-agent plist missing ProgramArguments:1"
  fi
  if [ "$arg0" != "anton-cu" ]; then
    die "launch-agent ProgramArguments:0 must be anton-cu"
  fi
  if [ "$arg1" != "service" ]; then
    die "launch-agent ProgramArguments:1 must be service"
  fi
  if /usr/libexec/PlistBuddy -c 'Print :ProgramArguments:2' "$agent_plist" >/dev/null 2>&1; then
    die "launch-agent ProgramArguments must carry exactly two entries"
  fi
  if [ ! -x "$APP/Contents/MacOS/anton-cu" ]; then
    die "bundle binary missing: $APP/Contents/MacOS/anton-cu"
  fi

  assert_no_override "$APP/Contents/MacOS/anton-cu"

  local reported
  if ! reported="$("$APP/Contents/MacOS/anton-cu" --version 2>/dev/null)"; then
    die "anton-cu --version failed"
  fi
  if [ "$reported" != "$VERSION" ]; then
    die "anton-cu --version printed '$reported', expected '$VERSION'"
  fi
  echo "assembled $APP (version $VERSION, bundle $BUNDLE_VERSION)"
}

sign_macho() {
  local bin="$1"
  run "codesign $bin" \
    codesign --force --options runtime --timestamp \
      --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" "$bin"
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

  # Build, sign, notarize, staple and verify the installer PKG (§5.5).
  run "build PKG" \
    productbuild --component "$APP" /Applications \
      --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp "$pkg"
  if [ ! -f "$pkg" ]; then
    die "PKG was not produced: $pkg"
  fi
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

if [ "$MODE" = "assemble" ]; then
  assemble
else
  sign_release
fi
