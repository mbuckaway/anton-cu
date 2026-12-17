#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# capture-conformance.sh — build and run the RE3 golden-host capture
# conformance runner. With DEVELOPER_ID_APPLICATION_IDENTITY set (name only,
# never a secret) it signs a temporary bundle ca.buckaway.anton-cu.harness
# with the hardened runtime and launches it through LaunchServices; otherwise
# it runs the example directly with an unsigned-shell warning. Never prompts
# TCC, never edits TCC.db, never uses sudo, never prints or stores image bytes.
# Usage: scripts/capture-conformance.sh [--release] [--window-id ID]
#          [--output PATH]
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly BUNDLE_ID="ca.buckaway.anton-cu.harness"
readonly APP_NAME="CaptureConformance"
RELEASE=0
WINDOW_ID=""
OUT_PATH=""

err() { echo "capture-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--release] [--window-id ID]
         [--output PATH]
  --release        build the release example instead of debug
  --window-id ID   also run the window capture for window id ID
  --output PATH    also write the JSON metadata file to PATH
EOF
}

build_example() {
  if [[ "${RELEASE}" -eq 1 ]]; then
    cargo build -p cu-macos --example capture_conformance --locked \
      --release
  else
    cargo build -p cu-macos --example capture_conformance --locked
  fi
}

run_direct() {
  local binary="$1" out="$2" wid="$3"
  local status_code=0
  echo "WARNING: DEVELOPER_ID_APPLICATION_IDENTITY is unset; running" >&2
  echo "unsigned from the shell. An unsigned shell process reports" >&2
  echo "permission_denied until Screen Recording is granted to the" >&2
  echo "signed bundle ${BUNDLE_ID}." >&2
  echo "Set DEVELOPER_ID_APPLICATION_IDENTITY to sign and launch it." >&2
  if [[ -n "${out}" ]]; then set -- --output "${out}"; else set --; fi
  if [[ -n "${wid}" ]]; then set -- "$@" --window-id "${wid}"; fi
  "${binary}" "$@" || status_code=$?
  if [[ "${status_code}" -ne 0 ]]; then
    err "capture conformance exited with status ${status_code}"
    return 1
  fi
  if [[ -n "${out}" ]]; then
    echo "capture-conformance: JSON result: ${out}"
  fi
  return 0
}

run_signed() {
  local binary="$1" out="$2" wid="$3"
  local tmp_dir app exe plist result identity
  identity="${DEVELOPER_ID_APPLICATION_IDENTITY}"
  tmp_dir="$(mktemp -d \
    "${TMPDIR:-/tmp}/anton-cu-capture-conformance.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  app="${tmp_dir}/${APP_NAME}.app"
  exe="${app}/Contents/MacOS/${APP_NAME}"
  plist="${app}/Contents/Info.plist"
  if [[ -n "${out}" ]]; then result="${out}"; else
    result="${tmp_dir}/result.json"; fi
  mkdir -p "${app}/Contents/MacOS" || { err "mkdir failed"; return 1; }
  cat > "${plist}" <<'EOF' || { err "write Info.plist failed"; return 1; }
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>ca.buckaway.anton-cu.harness</string>
  <key>CFBundleExecutable</key>
  <string>CaptureConformance</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
EOF
  cp "${binary}" "${exe}" || { err "copy binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign failed"; return 1; }
  set -- -n -W "${app}" --args --output "${result}"
  if [[ -n "${wid}" ]]; then set -- "$@" --window-id "${wid}"; fi
  open "$@" || { err "launch failed"; return 1; }
  if [[ ! -s "${result}" ]]; then
    err "no JSON result written: ${result}"
    return 1
  fi
  echo "capture-conformance: signed bundle: ${app}"
  echo "capture-conformance: JSON result: ${result}"
  return 0
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --release) RELEASE=1; shift ;;
      --window-id)
        [[ $# -ge 2 ]] || { err "--window-id needs an id"; return 1; }
        WINDOW_ID="$2"; shift 2 ;;
      --output)
        [[ $# -ge 2 ]] || { err "--output needs a path"; return 1; }
        OUT_PATH="$2"; shift 2 ;;
      -h|--help) usage; return 0 ;;
      *) err "unknown option: $1"; usage >&2; return 1 ;;
    esac
  done
  (cd "${ROOT_DIR}" && build_example) || { err "build failed"; return 1; }
  local binary
  if [[ "${RELEASE}" -eq 1 ]]; then
    binary="${ROOT_DIR}/target/release/examples/capture_conformance"
  else
    binary="${ROOT_DIR}/target/debug/examples/capture_conformance"
  fi
  [[ -x "${binary}" ]] || {
    err "built example missing: ${binary}"; return 1; }
  if [[ -n "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ]]; then
    run_signed "${binary}" "${OUT_PATH}" "${WINDOW_ID}"
  else
    run_direct "${binary}" "${OUT_PATH}" "${WINDOW_ID}"
  fi
}

main "$@"
