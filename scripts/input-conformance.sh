#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# input-conformance.sh — build and run the RE4 golden-host input conformance
# harness. With DEVELOPER_ID_APPLICATION_IDENTITY set (name only, never a
# secret) it signs a temporary bundle ca.buckaway.anton-cu.harness with the
# hardened runtime and launches it through LaunchServices so the existing
# per-app grant for that bundle id and Developer ID identity applies.
# Otherwise it runs the example directly with an unsigned-shell warning.
# Never prompts TCC, never edits TCC.db, never uses sudo, never prints or
# stores secrets or user data.
#
# Usage: scripts/input-conformance.sh [--release] [--output PATH]
#          [--observer-log PATH] [--timeout-ms N]
#          [--capture-fixtures] [--write-fixtures]
#          [--draft-dir DIR] [--electron-pid PID] [--electron-index N]
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly BUNDLE_ID="ca.buckaway.anton-cu.harness"
readonly OBSERVER_SRC="${ROOT_DIR}/scripts/input-observer.m"
readonly FIXTURE_CAPTURE="${ROOT_DIR}/scripts/capture-re4-fixtures.py"

RELEASE=0
OUT_PATH=""
OBSERVER_LOG=""
TIMEOUT_MS="3000"
CAPTURE_FIXTURES=0
WRITE_FIXTURES=0
DRAFT_DIR=""
ELECTRON_PID=""
ELECTRON_INDEX="1"
TMP_DIR=""
OBSERVER_PID=""
OBSERVER_PROC=""

err() { echo "input-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--release] [--output PATH]
         [--observer-log PATH] [--timeout-ms N]
         [--capture-fixtures] [--write-fixtures]
         [--draft-dir DIR] [--electron-pid PID] [--electron-index N]

  --release            build the release example instead of debug
  --output PATH        write the JSON conformance result to PATH
  --observer-log PATH  keep the synthetic observer event log at PATH
  --timeout-ms N       wait per posted case (default 3000)
  --capture-fixtures   also drive the pinned KimiCU 0.7.10 service over UDS
                       and capture the runtime input fixtures into a draft dir
  --write-fixtures     with --capture-fixtures, write into
                       fixtures/kimicu-0.7.10/input and update manifest.json
  --draft-dir DIR      draft fixture directory (default TMPDIR)
  --electron-pid PID   Electron target pid for the U-31 set_value trace
  --electron-index N   AX index for the U-31 set_value trace (default 1)

Grant steps are printed when the signed bundle is not yet trusted.
EOF
}

cleanup() {
  if [[ -n "${OBSERVER_PID}" ]]; then
    kill "${OBSERVER_PID}" 2>/dev/null || true
  fi
}

build_example() {
  if [[ "${RELEASE}" -eq 1 ]]; then
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example input_conformance --locked --release)
  else
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example input_conformance --locked)
  fi
}

build_observer() {
  local app="${TMP_DIR}/InputObserver.app"
  local exe="${app}/Contents/MacOS/InputObserver"
  local plist="${app}/Contents/Info.plist"
  mkdir -p "${app}/Contents/MacOS" || { err "mkdir observer failed"; return 1; }
  cat > "${plist}" <<EOF || { err "write observer plist failed"; return 1; }
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>ca.buckaway.anton-cu.observer</string>
  <key>CFBundleExecutable</key>
  <string>InputObserver</string>
  <key>CFBundleName</key>
  <string>Anton-CU Observer</string>
  <key>CFBundleDisplayName</key>
  <string>Anton-CU Observer</string>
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
    <key>ANTON_CU_OBSERVER_LOG</key>
    <string>${OBSERVER_LOG}</string>
  </dict>
</dict>
</plist>
EOF
  [[ -f "${OBSERVER_SRC}" ]] || { err "missing ${OBSERVER_SRC}"; return 1; }
  clang -fobjc-arc -framework Cocoa "${OBSERVER_SRC}" -o "${exe}" ||
    { err "clang failed for input observer"; return 1; }
  chmod +x "${exe}" || { err "chmod observer failed"; return 1; }
}

start_observer() {
  local app="${TMP_DIR}/InputObserver.app"
  : > "${OBSERVER_LOG}"
  open -n "${app}" \
    >"${TMP_DIR}/observer.stdout" 2>"${TMP_DIR}/observer.stderr" ||
    { err "observer launch failed"; return 1; }
  local i=0
  while [[ "${i}" -lt 100 ]]; do
    if grep -q '^observer-ready ' "${OBSERVER_LOG}" 2>/dev/null; then
      break
    fi
    sleep 0.1
    i=$((i + 1))
  done
  OBSERVER_PID="$(sed -n 's/.*observer-ready pid=\([0-9][0-9]*\).*/\1/p' \
    "${OBSERVER_LOG}" | head -1)"
  if [[ -z "${OBSERVER_PID}" ]]; then
    err "observer did not become ready; see ${TMP_DIR}/observer.stderr"
    return 1
  fi
  return 0
}

make_signed_app() {
  local binary="$1"
  local app="${TMP_DIR}/InputConformance.app"
  local exe="${app}/Contents/MacOS/InputConformance"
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
  <string>InputConformance</string>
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
  <string>Anton-CU Harness needs Accessibility to post pid-scoped input events to verify desktop control for Anton-CU.</string>
</dict>
</plist>
EOF
  cp "${binary}" "${exe}" || { err "copy binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign failed"; return 1; }
  echo "${app}"
}

identity_available() {
  local identity="$1"
  security find-identity -v -p codesigning 2>/dev/null |
    grep -F "${identity}" >/dev/null 2>&1
}

print_grant_steps() {
  local app="${1:-<signed bundle>}"
  cat >&2 <<EOF
input-conformance: ENTRY effect not observed — the signed harness needs the
app-control grant once (TCC keys it to bundle id ${BUNDLE_ID} plus the
Developer ID identity).

  1. Launch the signed bundle via LaunchServices (not from a shell):
       open -n "${app}"
     The existing ~/Applications/Anton-CU Harness.app has the same bundle id
     and Developer ID identity, so the same grant applies to it.
  2. System Settings → Privacy & Security → System & App Protection Override
     (macOS 27.3+) → "+" → Choose App → select the signed bundle → enable it.
     Below macOS 27.3: Privacy & Security → Accessibility.
  3. Quit and relaunch the bundle, then re-run this script.

Do not use Bypass System Protections, do not edit TCC.db, and do not use
sudo; there is no tccutil grant command (reset only).
EOF
}

run_fixture_capture() {
  local args=(
    --observer-pid "${OBSERVER_PID}"
    --observer-log "${OBSERVER_LOG}"
    --timeout-ms "${TIMEOUT_MS}"
  )
  if [[ "${WRITE_FIXTURES}" -eq 1 ]]; then args+=(--write-fixtures); fi
  if [[ -n "${DRAFT_DIR}" ]]; then args+=(--draft-dir "${DRAFT_DIR}"); fi
  if [[ -n "${ELECTRON_PID}" ]]; then args+=(--electron-pid "${ELECTRON_PID}"); fi
  if [[ -n "${ELECTRON_INDEX}" ]]; then args+=(--electron-index "${ELECTRON_INDEX}"); fi
  python3 "${FIXTURE_CAPTURE}" "${args[@]}"
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --release) RELEASE=1; shift ;;
      --output)
        [[ $# -ge 2 ]] || { err "--output needs a path"; return 1; }
        OUT_PATH="$2"; shift 2 ;;
      --observer-log)
        [[ $# -ge 2 ]] || { err "--observer-log needs a path"; return 1; }
        OBSERVER_LOG="$2"; shift 2 ;;
      --timeout-ms)
        [[ $# -ge 2 ]] || { err "--timeout-ms needs a value"; return 1; }
        TIMEOUT_MS="$2"; shift 2 ;;
      --capture-fixtures) CAPTURE_FIXTURES=1; shift ;;
      --write-fixtures) WRITE_FIXTURES=1; shift ;;
      --draft-dir)
        [[ $# -ge 2 ]] || { err "--draft-dir needs a path"; return 1; }
        DRAFT_DIR="$2"; shift 2 ;;
      --electron-pid)
        [[ $# -ge 2 ]] || { err "--electron-pid needs a pid"; return 1; }
        ELECTRON_PID="$2"; shift 2 ;;
      --electron-index)
        [[ $# -ge 2 ]] || { err "--electron-index needs a value"; return 1; }
        ELECTRON_INDEX="$2"; shift 2 ;;
      -h|--help) usage; return 0 ;;
      *) err "unknown option: $1"; usage >&2; return 1 ;;
    esac
  done

  TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/anton-cu-input-conformance.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  trap cleanup EXIT
  echo "input-conformance: workdir: ${TMP_DIR}"

  local result
  if [[ -n "${OUT_PATH}" ]]; then
    result="${OUT_PATH}"
  else
    result="${TMP_DIR}/result.json"
  fi
  if [[ -z "${OBSERVER_LOG}" ]]; then
    OBSERVER_LOG="${TMP_DIR}/observer.log"
  fi

  (cd "${ROOT_DIR}" && build_example) || { err "build failed"; return 1; }
  local binary
  if [[ "${RELEASE}" -eq 1 ]]; then
    binary="${ROOT_DIR}/target/release/examples/input_conformance"
  else
    binary="${ROOT_DIR}/target/debug/examples/input_conformance"
  fi
  [[ -x "${binary}" ]] || { err "built example missing: ${binary}"; return 1; }

  build_observer || return 1
  start_observer || return 1
  echo "input-conformance: observer: pid=${OBSERVER_PID} log=${OBSERVER_LOG}"

  local args
  args=(
    --observer-pid "${OBSERVER_PID}"
    --observer-log "${OBSERVER_LOG}"
    --output "${result}"
    --captured "$(date -u +%F)"
    --timeout-ms "${TIMEOUT_MS}"
  )

  local app_path=""
  if [[ -n "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ]]; then
    if ! identity_available "${DEVELOPER_ID_APPLICATION_IDENTITY}"; then
      err "signing identity not available in the keychain search list: ${DEVELOPER_ID_APPLICATION_IDENTITY}"
      cat >&2 <<'EOF'
Unlock the signing keychain (it holds the Developer ID identity) and add it to
the search list before running again:
  security unlock-keychain "$HOME/traillens-signing/.work/build.keychain-db"
  security list-keychains -d user -s "$HOME/traillens-signing/.work/build.keychain-db" $(security list-keychains -d user | tr -d '"')
Then sign this bundle or use the existing signed ~/Applications/Anton-CU Harness.app.
EOF
      return 1
    fi
    app_path="$(make_signed_app "${binary}")" || return 1
    echo "input-conformance: signed bundle: ${app_path}"
    open -n -W "${app_path}" --args "${args[@]}" ||
      { err "signed launch failed"; return 1; }
  else
    echo "WARNING: DEVELOPER_ID_APPLICATION_IDENTITY is unset; running" >&2
    echo "unsigned from the shell. An unsigned shell process reports a" >&2
    echo "refused/no-grant ENTRY result until the signed bundle is granted." >&2
    "${binary}" "${args[@]}" || true
  fi
  if [[ ! -s "${result}" ]]; then
    err "no JSON result written: ${result}"
    print_grant_steps "${app_path}"
    return 1
  fi

  local overall="unknown"
  overall="$(python3 - "${result}" <<'PY'
import json, sys
try:
    with open(sys.argv[1], "r", encoding="utf-8") as handle:
        print(json.load(handle).get("overall", "unknown"))
except Exception:
    print("unknown")
PY
)"
  echo "input-conformance: result: ${result}"
  echo "input-conformance: overall: ${overall}"

  local status=0
  if [[ "${overall}" = "ok" ]]; then
    echo "input-conformance: ENTRY observed (pid-scoped event received by the synthetic observer)."
  else
    print_grant_steps "${app_path}"
    status=1
  fi

  if [[ "${CAPTURE_FIXTURES}" -eq 1 ]]; then
    if ! command -v python3 >/dev/null 2>&1; then
      err "python3 is required for fixture capture"
      return 1
    fi
    if run_fixture_capture; then
      echo "input-conformance: fixture capture finished"
    else
      err "fixture capture reported an error or blocked oracle; see above"
      status=1
    fi
  fi
  return "${status}"
}

main "$@"
