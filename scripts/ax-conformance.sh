#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# ax-conformance.sh — build and run the RT157 golden-host real-AX conformance
# runner. With DEVELOPER_ID_APPLICATION_IDENTITY set (name only, never a
# secret) it signs a temporary bundle ca.buckaway.anton-cu.harness with the
# hardened runtime, builds and launches a synthetic AppKit target, and
# launches the bundle through LaunchServices to capture one live AX tree. It
# exits 0 only when every bound passed and the capture was non-empty. Never
# prompts TCC, never edits TCC.db, never uses sudo, never prints tree content.
# Usage: scripts/ax-conformance.sh [--release] [--output PATH]
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly BUNDLE_ID="ca.buckaway.anton-cu.harness"
readonly APP_NAME="AXConformance"
readonly TARGET_SRC="${ROOT_DIR}/scripts/ax-target.m"
RELEASE=0
OUT_PATH=""
TMP_DIR=""
TARGET_PID=""

err() { echo "ax-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--release] [--output PATH]
  --release      build the release example instead of debug
  --output PATH  write the JSON conformance result to PATH

DEVELOPER_ID_APPLICATION_IDENTITY must name the Developer ID Application
identity (never a secret) that holds the Accessibility grant for the signed
harness bundle ${BUNDLE_ID}.
EOF
}

cleanup() {
  if [[ -n "${TARGET_PID}" ]]; then
    kill "${TARGET_PID}" 2>/dev/null || true
  fi
}

build_example() {
  if [[ "${RELEASE}" -eq 1 ]]; then
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example ax_conformance --locked --release)
  else
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example ax_conformance --locked)
  fi
}

build_target() {
  local app="${TMP_DIR}/AXTarget.app"
  local exe="${app}/Contents/MacOS/AXTarget"
  local plist="${app}/Contents/Info.plist"
  local log="${TMP_DIR}/target.log"
  mkdir -p "${app}/Contents/MacOS" || { err "mkdir target failed"; return 1; }
  cat > "${plist}" <<EOF || { err "write target plist failed"; return 1; }
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>ca.buckaway.anton-cu.ax-target</string>
  <key>CFBundleExecutable</key>
  <string>AXTarget</string>
  <key>CFBundleName</key>
  <string>Anton-CU AX Target</string>
  <key>CFBundleDisplayName</key>
  <string>Anton-CU AX Target</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSUIElement</key>
  <false/>
  <key>LSEnvironment</key>
  <dict>
    <key>ANTON_CU_AX_TARGET_LOG</key>
    <string>${log}</string>
  </dict>
</dict>
</plist>
EOF
  [[ -f "${TARGET_SRC}" ]] || { err "missing ${TARGET_SRC}"; return 1; }
  clang -fobjc-arc -framework Cocoa "${TARGET_SRC}" -o "${exe}" ||
    { err "clang failed for AX target"; return 1; }
  chmod +x "${exe}" || { err "chmod target failed"; return 1; }
}

start_target() {
  local app="${TMP_DIR}/AXTarget.app"
  local log="${TMP_DIR}/target.log"
  : > "${log}"
  open -n "${app}" \
    >"${TMP_DIR}/target.stdout" 2>"${TMP_DIR}/target.stderr" ||
    { err "target launch failed"; return 1; }
  local i=0
  while [[ "${i}" -lt 100 ]]; do
    if grep -q '^target-ready ' "${log}" 2>/dev/null; then
      break
    fi
    sleep 0.1
    i=$((i + 1))
  done
  TARGET_PID="$(sed -n 's/.*target-ready pid=\([0-9][0-9]*\).*/\1/p' \
    "${log}" | head -1)"
  if [[ -z "${TARGET_PID}" ]]; then
    err "target app did not become ready; see ${TMP_DIR}/target.stderr"
    return 1
  fi
  echo "ax-conformance: target: pid=${TARGET_PID}"
}

identity_available() {
  local identity="$1"
  security find-identity -v -p codesigning 2>/dev/null |
    grep -F "${identity}" >/dev/null 2>&1
}

require_identity() {
  if [[ -z "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ]]; then
    err "DEVELOPER_ID_APPLICATION_IDENTITY is unset; refusing to run unsigned"
    cat >&2 <<EOF
The Accessibility grant is keyed to the signed bundle ${BUNDLE_ID}. Set the
Developer ID Application identity name (never a secret) and re-run:
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." \\
    $(basename "${BASH_SOURCE[0]}") --output /tmp/ax-conformance.json
EOF
    return 1
  fi
  if ! identity_available "${DEVELOPER_ID_APPLICATION_IDENTITY}"; then
    err "signing identity not available in the keychain search list: ${DEVELOPER_ID_APPLICATION_IDENTITY}"
    cat >&2 <<'EOF'
Unlock the signing keychain (it holds the Developer ID identity) and add it to
the search list before running again:
  security unlock-keychain "$HOME/traillens-signing/.work/build.keychain-db"
  security list-keychains -d user -s "$HOME/traillens-signing/.work/build.keychain-db" $(security list-keychains -d user | tr -d '"')
EOF
    return 1
  fi
}

make_signed_app() {
  local binary="$1"
  local app="${TMP_DIR}/${APP_NAME}.app"
  local exe="${app}/Contents/MacOS/${APP_NAME}"
  local plist="${app}/Contents/Info.plist"
  local identity="${DEVELOPER_ID_APPLICATION_IDENTITY}"
  mkdir -p "${app}/Contents/MacOS" || { err "mkdir app failed"; return 1; }
  cat > "${plist}" <<'EOF' || { err "write app plist failed"; return 1; }
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>ca.buckaway.anton-cu.harness</string>
  <key>CFBundleExecutable</key>
  <string>AXConformance</string>
  <key>CFBundleName</key>
  <string>Anton-CU Harness</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>0.1.0</string>
  <key>CFBundleVersion</key>
  <string>1</string>
  <key>LSUIElement</key>
  <true/>
  <key>NSAccessibilityUsageDescription</key>
  <string>Anton-CU Harness needs Accessibility to capture a live AX tree and verify desktop control for Anton-CU.</string>
</dict>
</plist>
EOF
  cp "${binary}" "${exe}" || { err "copy binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign failed"; return 1; }
  echo "${app}"
}

read_result() {
  local result="$1"
  python3 - "${result}" <<'PY'
import json
import sys

try:
    with open(sys.argv[1], "r", encoding="utf-8") as handle:
        document = json.load(handle)
except Exception as error:
    print("status=unreadable")
    print("node_count=0")
    print("failed_bounds=")
    print("error=%s" % error)
    raise SystemExit(0)
print("status=%s" % document.get("status", "unknown"))
print("node_count=%s" % document.get("node_count", 0))
failed = document.get("failed_bounds") or []
print("failed_bounds=%s" % ",".join(str(bound) for bound in failed))
error = document.get("error")
print("error=%s" % (error if error else ""))
PY
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --release) RELEASE=1; shift ;;
      --output)
        [[ $# -ge 2 ]] || { err "--output needs a path"; return 1; }
        OUT_PATH="$2"; shift 2 ;;
      -h|--help) usage; return 0 ;;
      *) err "unknown option: $1"; usage >&2; return 1 ;;
    esac
  done
  require_identity || return 1

  TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/anton-cu-ax-conformance.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  trap cleanup EXIT
  echo "ax-conformance: workdir: ${TMP_DIR}"

  local result
  if [[ -n "${OUT_PATH}" ]]; then
    result="${OUT_PATH}"
  else
    result="${TMP_DIR}/result.json"
  fi

  build_example || { err "build failed"; return 1; }
  local binary
  if [[ "${RELEASE}" -eq 1 ]]; then
    binary="${ROOT_DIR}/target/release/examples/ax_conformance"
  else
    binary="${ROOT_DIR}/target/debug/examples/ax_conformance"
  fi
  [[ -x "${binary}" ]] || {
    err "built example missing: ${binary}"; return 1; }

  build_target || return 1
  start_target || return 1

  local app_path=""
  app_path="$(make_signed_app "${binary}")" || return 1
  echo "ax-conformance: signed bundle: ${app_path}"
  open -n -W "${app_path}" --args \
    --target-pid "${TARGET_PID}" --output "${result}" ||
    { err "signed launch failed"; return 1; }
  if [[ ! -s "${result}" ]]; then
    err "no JSON result written: ${result}"
    return 1
  fi

  local fields status node_count failed error
  fields="$(read_result "${result}")"
  status="$(printf '%s\n' "${fields}" | sed -n 's/^status=//p')"
  node_count="$(printf '%s\n' "${fields}" | sed -n 's/^node_count=//p')"
  failed="$(printf '%s\n' "${fields}" | sed -n 's/^failed_bounds=//p')"
  error="$(printf '%s\n' "${fields}" | sed -n 's/^error=//p')"
  echo "ax-conformance: result: ${result}"
  echo "ax-conformance: status: ${status} node_count: ${node_count}"
  if [[ "${status}" == "ok" && "${node_count}" =~ ^[0-9]+$ ]] &&
    (( node_count > 0 )); then
    echo "ax-conformance: PASS (all bounds passed on a non-empty live AX capture)."
    return 0
  fi
  if [[ -n "${failed}" ]]; then
    err "failed bounds: ${failed}"
  fi
  if [[ -n "${error}" ]]; then
    err "capture error: ${error}"
  fi
  err "real-AX conformance failed: status=${status} node_count=${node_count}"
  return 1
}

main "$@"
