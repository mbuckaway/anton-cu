#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# signed-peer-conformance.sh -- build and run the RT159 real signed-peer
# positive proof. With DEVELOPER_ID_APPLICATION_IDENTITY set (name only, never
# a secret) it builds the release `anton-cu` service binary, signs a temporary
# copy with the Developer ID identity and hardened runtime, runs it against a
# temporary ANTON_CU_DATA_DIR, and launches a signed client bundle
# (CFBundleIdentifier io.github.mbuckaway.anton-cu) through LaunchServices so
# its audit-token identity satisfies the default app-identity peer policy.
# An unsigned copy of the same client must be rejected by the accept gate.
# Exits 0 only on JSON {"signedPeer":"accepted","unsignedPeer":"rejected"}.
# Never prints the runtime token or key material; cleans up the temporary
# service process, bundles and data directory on exit.
#
# Usage: scripts/signed-peer-conformance.sh [--output PATH] [--timeout-ms N]
# Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
readonly SCRIPT_DIR ROOT_DIR
readonly CLIENT_APP_NAME="SignedPeerClient"
readonly CLIENT_BUNDLE_ID="io.github.mbuckaway.anton-cu"
readonly EXPECTED_TEAM_ID="XYXZZT45G4"
OUT_PATH=""
TIMEOUT_MS="5000"
TMP_DIR=""
SERVER_PID=""

err() { echo "signed-peer-conformance: ERROR: $*" >&2; }

usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--output PATH] [--timeout-ms N]
  --output PATH   write the combined JSON conformance result to PATH
  --timeout-ms N  client read timeout in ms (default 5000)

DEVELOPER_ID_APPLICATION_IDENTITY must name the Developer ID Application
identity (never a secret) whose team is ${EXPECTED_TEAM_ID}, so the signed
client bundle ${CLIENT_BUNDLE_ID} satisfies the default app-identity peer
policy.
EOF
}

cleanup() {
  if [[ -n "${SERVER_PID}" ]]; then
    kill "${SERVER_PID}" 2>/dev/null || true
    wait "${SERVER_PID}" 2>/dev/null || true
  fi
  if [[ -n "${TMP_DIR}" && -d "${TMP_DIR}" ]]; then
    rm -rf -- "${TMP_DIR}/data" "${TMP_DIR}/${CLIENT_APP_NAME}.app" \
      "${TMP_DIR}/unsigned_client" "${TMP_DIR}/anton-cu" \
      "${TMP_DIR}/server.out" "${TMP_DIR}/server.err" \
      "${TMP_DIR}/signed.json" "${TMP_DIR}/unsigned.json" \
      "${TMP_DIR}/unsigned.err"
    if [[ -n "${OUT_PATH}" || ! -s "${TMP_DIR}/result.json" ]]; then
      rm -rf -- "${TMP_DIR}"
    fi
  fi
}

identity_available() {
  local identity="$1"
  security find-identity -v -p codesigning 2>/dev/null |
    grep -F "${identity}" >/dev/null 2>&1
}

require_identity() {
  if [[ -z "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ]]; then
    err "DEVELOPER_ID_APPLICATION_IDENTITY is unset; refusing to sign"
    cat >&2 <<EOF
Set the Developer ID Application identity name (never a secret) and re-run:
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." \\
    $(basename "${BASH_SOURCE[0]}") --output /tmp/signed-peer-conformance.json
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

build_binaries() {
  (cd "${ROOT_DIR}" && cargo build --locked --release -p cu-service --bin anton-cu) ||
    { err "build service failed"; return 1; }
  (cd "${ROOT_DIR}" && cargo build --locked --release -p cu-macos --example signed_peer_client) ||
    { err "build client example failed"; return 1; }
}

make_signed_client_app() {
  local binary="$1"
  local app="${TMP_DIR}/${CLIENT_APP_NAME}.app"
  local exe="${app}/Contents/MacOS/${CLIENT_APP_NAME}"
  local plist="${app}/Contents/Info.plist"
  local identity="${DEVELOPER_ID_APPLICATION_IDENTITY}"
  mkdir -p "${app}/Contents/MacOS" || { err "mkdir client app failed"; return 1; }
  cat > "${plist}" <<EOF || { err "write client plist failed"; return 1; }
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN"
  "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>${CLIENT_BUNDLE_ID}</string>
  <key>CFBundleExecutable</key>
  <string>${CLIENT_APP_NAME}</string>
  <key>CFBundleName</key>
  <string>Anton-CU Signed Peer Client</string>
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
  cp "${binary}" "${exe}" || { err "copy client binary failed"; return 1; }
  chmod +x "${exe}" || { err "chmod client failed"; return 1; }
  codesign --force --options runtime --sign "${identity}" "${app}" ||
    { err "codesign client failed"; return 1; }
  echo "${app}"
}

sign_server_binary() {
  local source="$1" destination="$2"
  cp "${source}" "${destination}" || { err "copy service binary failed"; return 1; }
  chmod +x "${destination}" || { err "chmod service failed"; return 1; }
  codesign --force --options runtime --sign "${DEVELOPER_ID_APPLICATION_IDENTITY}" "${destination}" ||
    { err "codesign service failed"; return 1; }
}

signature_field() {
  local path="$1" field="$2"
  codesign --display --verbose=3 -- "${path}" 2>&1 |
    sed -n "s/^${field}=//p" | head -1
}

wait_for_server() {
  local data_dir="$1" deadline attempt
  deadline=$(( $(date +%s) + 10 ))
  while [[ $(date +%s) -le ${deadline} ]]; do
    if ! kill -0 "${SERVER_PID}" 2>/dev/null; then
      err "service process exited before listening"
      return 1
    fi
    if [[ -S "${data_dir}/runtime.sock" && -s "${data_dir}/runtime.token" ]]; then
      if grep -q 'anton-cu runtime: listening on UDS' "${TMP_DIR}/server.err" 2>/dev/null; then
        return 0
      fi
    fi
    sleep 0.1
  done
  err "service did not write the socket, token and start line within 10s"
  return 1
}

classify_results() {
  local signed_doc="$1" unsigned_doc="$2" combined="$3" reject_logs="$4"
  local timeout_ms="$5"
  python3 - "${signed_doc}" "${unsigned_doc}" "${combined}" "${reject_logs}" "${timeout_ms}" <<'PY'
import json
import sys


def load(path):
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)


try:
    signed = load(sys.argv[1])
    unsigned = load(sys.argv[2])
except Exception as error:
    sys.stderr.write("signed-peer-conformance: ERROR: unreadable client result: %s\n" % error)
    raise SystemExit(2)

signed_accepted = (
    signed.get("status") == "accepted"
    and signed.get("hello_ok") is True
    and signed.get("peer_tier") == "admin"
)
if signed_accepted:
    signed_peer = "accepted"
elif signed.get("status") == "error":
    signed_peer = "error"
else:
    signed_peer = "rejected"

unsigned_rejected = (
    unsigned.get("status") == "rejected"
    and unsigned.get("hello_ok") is False
    and unsigned.get("reply_received") is False
)
try:
    reject_log_count = int(sys.argv[4])
except ValueError:
    reject_log_count = 0
if unsigned_rejected and reject_log_count >= 1:
    unsigned_peer = "rejected"
elif unsigned.get("hello_ok") is True:
    unsigned_peer = "accepted"
else:
    unsigned_peer = "error"

passed = (
    signed_peer == "accepted"
    and unsigned_peer == "rejected"
    and reject_log_count >= 1
)
document = {
    "tool": "signed_peer_conformance",
    "signedPeer": signed_peer,
    "unsignedPeer": unsigned_peer,
    "signedPeerTier": signed.get("peer_tier"),
    "signedPeerHelloOk": bool(signed.get("hello_ok")),
    "signedPeerBundleId": signed.get("bundle_id"),
    "signedPeerCdhash": signed.get("cdhash"),
    "unsignedPeerHelloOk": bool(unsigned.get("hello_ok")),
    "unsignedPeerReplyReceived": bool(unsigned.get("reply_received")),
    "unsignedPeerError": unsigned.get("error"),
    "unsignedRejectLogCount": reject_log_count,
    "status": "ok" if passed else "error",
}
with open(sys.argv[3], "w", encoding="utf-8") as handle:
    json.dump(document, handle, indent=2)
    handle.write("\n")
print("signedPeer=%s" % signed_peer)
print("unsignedPeer=%s" % unsigned_peer)
print("signedPeerTier=%s" % (signed.get("peer_tier") or ""))
print("unsignedRejectLogCount=%s" % reject_log_count)
print("status=%s" % document["status"])
PY
}

main() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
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

  TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/anton-cu-signed-peer.XXXXXX")" ||
    { err "mktemp failed"; return 1; }
  trap cleanup EXIT
  echo "signed-peer-conformance: workdir: ${TMP_DIR}"

  build_binaries || return 1
  local service_binary client_binary
  service_binary="${ROOT_DIR}/target/release/anton-cu"
  client_binary="${ROOT_DIR}/target/release/examples/signed_peer_client"
  [[ -x "${service_binary}" ]] || {
    err "built service binary missing: ${service_binary}"; return 1; }
  [[ -x "${client_binary}" ]] || {
    err "built client example missing: ${client_binary}"; return 1; }

  local signed_service
  signed_service="${TMP_DIR}/anton-cu"
  sign_server_binary "${service_binary}" "${signed_service}" || return 1
  local service_team
  service_team="$(signature_field "${signed_service}" TeamIdentifier)"
  if [[ "${service_team}" != "${EXPECTED_TEAM_ID}" ]]; then
    err "signed service team '${service_team}' does not match expected ${EXPECTED_TEAM_ID}"
    return 1
  fi

  local client_app
  client_app="$(make_signed_client_app "${client_binary}")" || return 1
  local client_identifier client_team
  client_identifier="$(signature_field "${client_app}" Identifier)"
  client_team="$(signature_field "${client_app}" TeamIdentifier)"
  if [[ "${client_identifier}" != "${CLIENT_BUNDLE_ID}" ]]; then
    err "signed client identifier '${client_identifier}' does not match ${CLIENT_BUNDLE_ID}"
    return 1
  fi
  if [[ "${client_team}" != "${EXPECTED_TEAM_ID}" ]]; then
    err "signed client team '${client_team}' does not match expected ${EXPECTED_TEAM_ID}"
    return 1
  fi

  local data_dir socket_path token_path
  data_dir="${TMP_DIR}/data"
  socket_path="${data_dir}/runtime.sock"
  token_path="${data_dir}/runtime.token"
  mkdir -p "${data_dir}" || { err "mkdir data dir failed"; return 1; }
  (
    unset ANTON_CU_ALLOW_UNSIGNED_PEERS \
      ANTON_CU_RUNTIME_ALLOWED_TEAM_IDS \
      ANTON_CU_RUNTIME_ALLOWED_BUNDLE_IDS \
      ANTON_CU_RUNTIME_DESIGNATED_REQUIREMENT \
      ANTON_CU_RUNTIME_REQUIRE_PEER_TOKEN
    ANTON_CU_DATA_DIR="${data_dir}" exec "${signed_service}" service
  ) >"${TMP_DIR}/server.out" 2>"${TMP_DIR}/server.err" &
  SERVER_PID=$!
  wait_for_server "${data_dir}" || return 1

  local signed_result unsigned_result unsigned_binary
  signed_result="${TMP_DIR}/signed.json"
  unsigned_result="${TMP_DIR}/unsigned.json"
  open -n -W "${client_app}" --args \
    --socket "${socket_path}" --token "${token_path}" \
    --output "${signed_result}" --timeout-ms "${TIMEOUT_MS}" ||
    { err "signed client launch failed"; return 1; }
  if [[ ! -s "${signed_result}" ]]; then
    err "signed client wrote no JSON result"
    return 1
  fi

  unsigned_binary="${TMP_DIR}/unsigned_client"
  cp "${client_binary}" "${unsigned_binary}" ||
    { err "copy unsigned client failed"; return 1; }
  chmod +x "${unsigned_binary}" || { err "chmod unsigned client failed"; return 1; }
  # arm64 refuses to execute a completely unsigned Mach-O, so the unsigned
  # client is ad hoc signed with no Developer ID team or bundle identity; the
  # peer gate treats it as an unsigned same-user peer.
  codesign --force --sign - "${unsigned_binary}" >/dev/null 2>&1 ||
    { err "ad-hoc sign unsigned client failed"; return 1; }
  "${unsigned_binary}" --socket "${socket_path}" --token "${token_path}" \
    --output "${unsigned_result}" --timeout-ms "${TIMEOUT_MS}" \
    >/dev/null 2>"${TMP_DIR}/unsigned.err" ||
    true
  if [[ ! -s "${unsigned_result}" ]]; then
    err "unsigned client wrote no JSON result"
    return 1
  fi

  local reject_logs attempt
  reject_logs=0
  attempt=0
  while [[ ${attempt} -lt 20 ]]; do
    reject_logs="$(grep -c 'anton-cu runtime: rejected peer identity' "${TMP_DIR}/server.err" 2>/dev/null || true)"
    [[ -n "${reject_logs}" ]] || reject_logs=0
    if [[ "${reject_logs}" -ge 1 ]]; then break; fi
    sleep 0.1
    attempt=$(( attempt + 1 ))
  done

  local combined
  if [[ -n "${OUT_PATH}" ]]; then
    combined="${OUT_PATH}"
  else
    combined="${TMP_DIR}/result.json"
  fi
  local summary
  summary="$(classify_results "${signed_result}" "${unsigned_result}" "${combined}" "${reject_logs}" "${TIMEOUT_MS}")" ||
    { err "classification failed"; return 1; }
  printf '%s\n' "${summary}" | sed -n 's/^/signed-peer-conformance: /p'
  echo "signed-peer-conformance: combined JSON: ${combined}"
  if grep -q '^status=ok$' <<< "${summary}"; then
    echo "signed-peer-conformance: PASS (signed peer accepted at admin tier; unsigned peer rejected)."
    return 0
  fi
  err "FAIL: the signed-peer positive proof did not pass."
  return 1
}

main "$@"
