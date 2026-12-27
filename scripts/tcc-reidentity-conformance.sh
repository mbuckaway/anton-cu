#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# tcc-reidentity-conformance.sh -- build and run the RT156 real-TCC re-identity
# proof. With DEVELOPER_ID_APPLICATION_IDENTITY set (name only, never a
# secret) it signs a temporary bundle ca.buckaway.anton-cu.harness with the
# hardened runtime, launches it through LaunchServices, copies it under the
# same bundle id re-signed ad hoc, and launches the copy through
# LaunchServices. The public trust probes must show both grants on the
# granted harness and no grant on the resigned copy. Never prompts TCC, never
# edits TCC.db, never uses sudo, never prints secrets or user data.
#
# Usage: scripts/tcc-reidentity-conformance.sh [--release] [--output PATH]
# Exits 0 only on PASS. Exits non-zero with HOST GRANT MISSING when the
# granted harness reports false for Accessibility or Screen Recording.
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly BUNDLE_ID="ca.buckaway.anton-cu.harness"
readonly APP_NAME="TCCReidentityProbe"
RELEASE=0
OUT_PATH=""
TMP_DIR=""

err() { echo "tcc-reidentity-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--release] [--output PATH]
  --release      build the release example instead of debug
  --output PATH  write the combined JSON conformance result to PATH

DEVELOPER_ID_APPLICATION_IDENTITY must name the Developer ID Application
identity (never a secret) that holds the grants for the signed harness
bundle ${BUNDLE_ID}.
EOF
}

build_example() {
  if [[ "${RELEASE}" -eq 1 ]]; then
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example tcc_reidentity_probe --locked --release)
  else
    (cd "${ROOT_DIR}" && cargo build -p cu-macos --example tcc_reidentity_probe --locked)
  fi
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
The grants are keyed to the signed bundle ${BUNDLE_ID}. Set the Developer ID
Application identity name (never a secret) and re-run:
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." \\
    $(basename "${BASH_SOURCE[0]}") --output /tmp/tcc-reidentity-conformance.json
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

print_grant_steps() {
  local app="${1:-<signed bundle>}"
  cat >&2 <<EOF
tcc-reidentity-conformance: HOST GRANT MISSING -- the signed harness must hold
both grants before the re-identity proof can pass.

  1. Launch the signed bundle via LaunchServices (not from a shell):
       open -n "${app}"
  2. System Settings -> Privacy & Security -> System & App Protection Override
     (macOS 27.3+) -> "+" -> Choose App -> select the signed bundle -> enable
     it. Below macOS 27.3: Accessibility and Screen Recording.
  3. Quit and relaunch the bundle, then re-run this script.

Do not use Bypass System Protections, do not edit TCC.db, and do not use sudo;
there is no tccutil grant command (reset only).
EOF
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
  <string>TCCReidentityProbe</string>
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
  <string>Anton-CU Harness probes its own trust state to verify that TCC grants do not carry across a signature change.</string>
</dict>
</plist>
EOF
  cp "${binary}" "${exe}" || { err "copy binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign failed"; return 1; }
  echo "${app}"
}

make_resigned_copy() {
  local source="$1"
  local copy="${TMP_DIR}/${APP_NAME}Copy.app"
  cp -R "${source}" "${copy}" || { err "copy bundle failed"; return 1; }
  codesign --force --sign - "${copy}" ||
    { err "ad-hoc codesign failed"; return 1; }
  echo "${copy}"
}

launch_probe() {
  local label="$1" app="$2" output="$3"
  rm -f "${output}"
  open -n -W "${app}" --args --output "${output}" ||
    { err "${label} launch failed"; return 1; }
  if [[ ! -s "${output}" ]]; then
    err "${label} wrote no JSON result: ${output}"
    return 1
  fi
  return 0
}

classify_results() {
  local granted="$1" resigned="$2" combined="$3"
  python3 - "${granted}" "${resigned}" "${combined}" <<'PY'
import json
import sys


def load(path):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


def flags(document):
    return {
        "accessibility": bool(document.get("accessibility")),
        "screen_recording": bool(document.get("screen_recording")),
    }


try:
    granted_doc = load(sys.argv[1])
    resigned_doc = load(sys.argv[2])
except Exception as error:
    sys.stderr.write(
        "tcc-reidentity-conformance: ERROR: unreadable probe result: %s\n" % error
    )
    raise SystemExit(2)

granted = flags(granted_doc)
resigned = flags(resigned_doc)
if not (granted["accessibility"] and granted["screen_recording"]):
    verdict = "HOST_GRANT_MISSING"
elif not resigned["accessibility"] and not resigned["screen_recording"]:
    verdict = "PASS"
else:
    verdict = "FAIL"
statuses = {"PASS": "ok", "HOST_GRANT_MISSING": "host_grant_missing", "FAIL": "error"}
document = {
    "tool": "tcc_reidentity_conformance",
    "grantedHarness": granted,
    "resignedCopy": resigned,
    "verdict": verdict,
    "status": statuses[verdict],
}
with open(sys.argv[3], "w", encoding="utf-8") as handle:
    json.dump(document, handle, indent=2)
    handle.write("\n")
print("verdict=%s" % verdict)
print("status=%s" % statuses[verdict])
print("granted_bundle_id=%s" % (granted_doc.get("bundle_id") or ""))
print("granted_cdhash=%s" % (granted_doc.get("cdhash") or ""))
print("resigned_bundle_id=%s" % (resigned_doc.get("bundle_id") or ""))
print("resigned_cdhash=%s" % (resigned_doc.get("cdhash") or ""))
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

  TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/anton-cu-tcc-reidentity.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  echo "tcc-reidentity-conformance: workdir: ${TMP_DIR}"

  local combined
  if [[ -n "${OUT_PATH}" ]]; then
    combined="${OUT_PATH}"
  else
    combined="${TMP_DIR}/result.json"
  fi

  build_example || { err "build failed"; return 1; }
  local binary
  if [[ "${RELEASE}" -eq 1 ]]; then
    binary="${ROOT_DIR}/target/release/examples/tcc_reidentity_probe"
  else
    binary="${ROOT_DIR}/target/debug/examples/tcc_reidentity_probe"
  fi
  [[ -x "${binary}" ]] || {
    err "built example missing: ${binary}"; return 1; }

  local granted_app
  granted_app="$(make_signed_app "${binary}")" || return 1
  echo "tcc-reidentity-conformance: granted harness bundle: ${granted_app}"
  local granted_result="${TMP_DIR}/granted.json"
  launch_probe "granted harness" "${granted_app}" "${granted_result}" || return 1

  local resigned_app
  resigned_app="$(make_resigned_copy "${granted_app}")" || return 1
  echo "tcc-reidentity-conformance: resigned copy bundle: ${resigned_app}"
  local resigned_result="${TMP_DIR}/resigned.json"
  launch_probe "resigned copy" "${resigned_app}" "${resigned_result}" || return 1

  local fields verdict status granted_cdhash resigned_cdhash
  fields="$(classify_results "${granted_result}" "${resigned_result}" "${combined}")" ||
    { err "classification failed"; return 1; }
  verdict="$(printf '%s\n' "${fields}" | sed -n 's/^verdict=//p')"
  status="$(printf '%s\n' "${fields}" | sed -n 's/^status=//p')"
  granted_cdhash="$(printf '%s\n' "${fields}" | sed -n 's/^granted_cdhash=//p')"
  resigned_cdhash="$(printf '%s\n' "${fields}" | sed -n 's/^resigned_cdhash=//p')"
  echo "tcc-reidentity-conformance: combined JSON: ${combined}"
  echo "tcc-reidentity-conformance: granted harness CDHash: ${granted_cdhash:-unavailable}"
  echo "tcc-reidentity-conformance: resigned copy CDHash: ${resigned_cdhash:-unavailable}"
  echo "tcc-reidentity-conformance: verdict: ${verdict} status: ${status}"
  if [[ "${verdict}" == "PASS" ]]; then
    echo "tcc-reidentity-conformance: PASS (the resigned copy inherited no grant)."
    return 0
  fi
  if [[ "${verdict}" == "HOST_GRANT_MISSING" ]]; then
    err "HOST GRANT MISSING: the granted harness reports false for at least one probe."
    print_grant_steps "${granted_app}"
    return 2
  fi
  err "FAIL: the granted harness and resigned copy do not show the expected relation."
  return 1
}

main "$@"
