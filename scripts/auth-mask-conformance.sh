#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# auth-mask-conformance.sh — build and run the RT158 golden-host live
# masked-auth-dialog conformance runner. With DEVELOPER_ID_APPLICATION_IDENTITY
# set (name only, never a secret) it signs a temporary bundle
# ca.buckaway.anton-cu.harness with the hardened runtime and launches it
# through LaunchServices. The runner triggers a real System authorization
# dialog with osascript, captures the SecurityAgent window and the control
# display through cu_macos::capture, decodes the window capture and evaluates
# the masking evidence. It exits 0 only on JSON {"auth_dialog_masked": true}:
# the masked region is a constant blank block (pixel variance 0), the control
# capture of the same screen is non-blank and the dialog-only window capture
# reports is_blank true. Never prompts TCC, never edits TCC.db, never uses
# sudo, never prints or stores image bytes (counts/flags/fnv1a64 only).
#
# Usage: scripts/auth-mask-conformance.sh [--release] [--output PATH]
#          [--timeout-ms N]
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly BUNDLE_ID="ca.buckaway.anton-cu.harness"
readonly APP_NAME="AuthMaskConformance"
RELEASE=0
OUT_PATH=""
TIMEOUT_MS=""
TMP_DIR=""

err() { echo "auth-mask-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--release] [--output PATH]
         [--timeout-ms N]
  --release       build the release example instead of debug
  --output PATH   write the JSON conformance result to PATH
  --timeout-ms N  wait up to N ms for the authorization dialog (default 10000)

DEVELOPER_ID_APPLICATION_IDENTITY must name the Developer ID Application
identity (never a secret) that holds the Screen Recording grant for the
signed harness bundle ${BUNDLE_ID}.
EOF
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
The Screen Recording grant is keyed to the signed harness bundle ${BUNDLE_ID}.
Set the Developer ID Application identity name (never a secret) and re-run:
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." \\
    $(basename "${BASH_SOURCE[0]}") --output /tmp/auth-mask-conformance.json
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

build_example() {
  if [[ "${RELEASE}" -eq 1 ]]; then
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example auth_mask_conformance --locked --release)
  else
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example auth_mask_conformance --locked)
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
  <string>AuthMaskConformance</string>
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
</dict>
</plist>
EOF
  cp "${binary}" "${exe}" || { err "copy binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign failed"; return 1; }
  echo "${app}"
}

classify_result() {
  local result="$1" combined="$2" timeout_ms="$3"
  python3 - "${result}" "${combined}" "${timeout_ms}" <<'PY'
import json
import sys


def load(path):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


try:
    document = load(sys.argv[1])
except Exception as error:
    sys.stderr.write("auth-mask-conformance: ERROR: unreadable result: %s\n" % error)
    raise SystemExit(2)

masked = document.get("auth_dialog_masked") is True
dialog = document.get("dialog") or {}
dialog_capture = document.get("dialog_capture") or {}
control_capture = document.get("control_capture") or {}
status = "ok" if masked else (document.get("status") or "error")
summary = {
    "tool": "auth_mask_conformance",
    "status": status,
    "auth_dialog_masked": masked,
    "dialog_found": bool(dialog.get("found")),
    "dialog_bundle_id": dialog.get("bundle_id"),
    "dialog_window_layer": dialog.get("layer"),
    "dialog_is_blank": dialog_capture.get("is_blank"),
    "dialog_masked_region_variance": dialog_capture.get("masked_region_variance"),
    "dialog_pixel_width": dialog_capture.get("pixel_width"),
    "dialog_pixel_height": dialog_capture.get("pixel_height"),
    "dialog_byte_length": dialog_capture.get("byte_length"),
    "dialog_fnv1a64": dialog_capture.get("fnv1a64"),
    "control_is_blank": control_capture.get("is_blank"),
    "control_pixel_width": control_capture.get("pixel_width"),
    "control_pixel_height": control_capture.get("pixel_height"),
    "control_byte_length": control_capture.get("byte_length"),
    "control_fnv1a64": control_capture.get("fnv1a64"),
    "error": document.get("error"),
}
with open(sys.argv[2], "w", encoding="utf-8") as handle:
    json.dump(summary, handle, indent=2)
    handle.write("\n")
print("auth_dialog_masked=%s" % ("true" if masked else "false"))
print("status=%s" % status)
if dialog_capture:
    print(
        "dialog is_blank=%s variance=%s size=%sx%s"
        % (
            dialog_capture.get("is_blank"),
            dialog_capture.get("masked_region_variance"),
            dialog_capture.get("pixel_width"),
            dialog_capture.get("pixel_height"),
        )
    )
if control_capture:
    print(
        "control is_blank=%s size=%sx%s"
        % (
            control_capture.get("is_blank"),
            control_capture.get("pixel_width"),
            control_capture.get("pixel_height"),
        )
    )
if not masked:
    if document.get("error"):
        print("error=%s" % document.get("error"))
    elif int(sys.argv[3] or "0") > 0 and not dialog.get("found"):
        print("the authorization dialog did not appear within the timeout")
PY
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --release) RELEASE=1; shift ;;
      --output)
        [[ $# -ge 2 ]] || { err "--output needs a path"; return 1; }
        OUT_PATH="$2"; shift 2 ;;
      --timeout-ms)
        [[ $# -ge 2 ]] || { err "--timeout-ms needs a value"; return 1; }
        TIMEOUT_MS="$2"; shift 2 ;;
      -h|--help) usage; return 0 ;;
      *) err "unknown option: $1"; usage >&2; return 1 ;;
    esac
  done
  require_identity || return 1

  TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/anton-cu-auth-mask.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  echo "auth-mask-conformance: workdir: ${TMP_DIR}"

  build_example || { err "build failed"; return 1; }
  local binary
  if [[ "${RELEASE}" -eq 1 ]]; then
    binary="${ROOT_DIR}/target/release/examples/auth_mask_conformance"
  else
    binary="${ROOT_DIR}/target/debug/examples/auth_mask_conformance"
  fi
  [[ -x "${binary}" ]] || {
    err "built example missing: ${binary}"; return 1; }

  local app
  app="$(make_signed_app "${binary}")" || return 1
  echo "auth-mask-conformance: signed harness bundle: ${app}"

  local result combined
  if [[ -n "${OUT_PATH}" ]]; then
    combined="${OUT_PATH}"
  else
    combined="${TMP_DIR}/result.json"
  fi
  result="${TMP_DIR}/raw.json"
  rm -f "${result}"
  set -- -n -W "${app}" --args --output "${result}"
  if [[ -n "${TIMEOUT_MS}" ]]; then set -- "$@" --timeout-ms "${TIMEOUT_MS}"; fi
  open "$@" || { err "launch failed"; return 1; }
  if [[ ! -s "${result}" ]]; then
    err "no JSON result written: ${result}"
    return 1
  fi

  local summary
  summary="$(classify_result "${result}" "${combined}" "${TIMEOUT_MS}")" ||
    { err "classification failed"; return 1; }
  printf '%s\n' "${summary}" | sed -n 's/^/auth-mask-conformance: /p'
  echo "auth-mask-conformance: combined JSON: ${combined}"
  if grep -q '^auth_dialog_masked=true$' <<< "${summary}"; then
    echo "auth-mask-conformance: PASS (the live auth dialog was masked)."
    return 0
  fi
  err "FAIL: the live auth dialog masking criteria were not met."
  return 1
}

main "$@"
