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

if [ "$FAILURES" -ne 0 ]; then
  err "negative harness failed: $FAILURES case(s) failed"
  exit 1
fi
echo "negative harness passed"
