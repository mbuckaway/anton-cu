#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# uds-probe.sh — read-only UDS hello and list_apps probe.
# Usage: scripts/uds-probe.sh [--socket PATH] [--token PATH] [--protocol NAME]
# Connects to a same-user runtime UDS socket, reads the runtime token file,
# sends hello, then a read-only invoke of list_apps with request_id,
# session_id and deadline_ms, and prints both replies. No writes, no network.
# Env overrides: ANTON_CU_RUNTIME_SOCKET, ANTON_CU_RUNTIME_TOKEN,
# ANTON_CU_RUNTIME_PROTOCOL. Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

DEFAULT_SOCKET="${HOME}/Library/Application Support/KimiCU/runtime.sock"
DEFAULT_PROTOCOL="KimiCU-UDS-1"
readonly DEFAULT_SOCKET DEFAULT_PROTOCOL

usage() {
  echo "Usage: uds-probe.sh [--socket PATH] [--token PATH] [--protocol NAME]"
  echo "Defaults: ${DEFAULT_SOCKET}"
  echo "  token: sibling runtime.token; protocol: ${DEFAULT_PROTOCOL}"
}

err() { echo "uds-probe: $*" >&2; }

run_probe() {
  command -v python3 >/dev/null 2>&1 || { err "python3 is required"; return 1; }
  python3 - "$1" "$2" "$3" <<'PY'
import json, os, socket, sys
sp, tp, proto = sys.argv[1:4]
def send(s, m):
    b = json.dumps(m, separators=(",", ":")).encode("utf-8")
    s.sendall(len(b).to_bytes(4, "little") + b)
def readn(s, n):
    d = bytearray()
    while len(d) < n:
        c = s.recv(n - len(d))
        if not c:
            raise RuntimeError("connection closed before reply completed")
        d.extend(c)
    return bytes(d)
def recv(s):
    size = int.from_bytes(readn(s, 4), "little")
    return json.loads(readn(s, size).decode("utf-8"))
try:
    with open(tp, "rb") as handle:
        token = handle.read().decode("utf-8")
except OSError as error:
    print("uds-probe: cannot read token %s: %s" % (tp, error),
          file=sys.stderr)
    sys.exit(1)
try:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(10.0)
        s.connect(sp)
        send(s, {"type": "hello", "id": 1, "protocol": proto, "versions": [1],
                 "token": token, "client_name": "anton-cu-uds-probe"})
        hello = recv(s)
        print("hello reply:")
        print(json.dumps(hello, indent=2, sort_keys=True))
        if not hello.get("ok"):
            sys.exit(1)
        send(s, {"type": "invoke", "id": 2,
                 "request_id": "uds-probe-list-apps-%d" % os.getpid(),
                 "session_id": hello.get("session_id"),
                 "method": "list_apps", "arguments": {},
                 "deadline_ms": 5000})
        reply = recv(s)
        print("invoke list_apps reply:")
        print(json.dumps(reply, indent=2, sort_keys=True))
except (OSError, ValueError, RuntimeError) as error:
    print("uds-probe: probe failed: %s" % error, file=sys.stderr)
    sys.exit(1)
PY
}

main() {
  local socket_path="${ANTON_CU_RUNTIME_SOCKET:-${DEFAULT_SOCKET}}"
  local token_path="${ANTON_CU_RUNTIME_TOKEN:-}"
  local protocol="${ANTON_CU_RUNTIME_PROTOCOL:-${DEFAULT_PROTOCOL}}"
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --socket) [[ $# -ge 2 ]] || { err "--socket needs a path"; return 1; }
        socket_path="$2"; shift 2 ;;
      --token) [[ $# -ge 2 ]] || { err "--token needs a path"; return 1; }
        token_path="$2"; shift 2 ;;
      --protocol) [[ $# -ge 2 ]] || { err "--protocol needs a name"; return 1; }
        protocol="$2"; shift 2 ;;
      -h|--help) usage; return 0 ;;
      *) err "unknown option: $1"; usage >&2; return 1 ;;
    esac
  done
  if [[ -z "${token_path}" ]]; then
    token_path="$(dirname "${socket_path}")/runtime.token"
  fi
  run_probe "${socket_path}" "${token_path}" "${protocol}"
}

main "$@"
