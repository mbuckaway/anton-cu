#!/bin/bash
# enable-safari-mcp.sh — enable Safari remote automation (the gate for Apple's Safari MCP server)
# and optionally add the safari-mcp entry to Kimi Code's MCP config.
#
# User-run helper, not part of Anton-CU. Safari automation is enabled in Safari itself:
#   1. Safari ▸ Settings ▸ Advanced ▸ Show features for web developers
#   2. Safari ▸ Settings ▸ Developer ▸ Allow remote automation and external agents
#      (older builds label it "Allow remote automation")
# and verified with a WebDriver session probe. No Full Disk Access is required: this script never
# reads or writes ~/Library/WebDriver/com.apple.Safari.plist and never uses sudo.
#
# `enable` prints the Safari Settings path and, in an interactive Terminal, offers to run
# `/usr/bin/safaridriver --enable` directly so the password prompt stays on your terminal; this
# script never sees, stores or echoes the password. With `--kimi` (or the `kimi` action) it also
# writes the safari-mcp stdio entry into ~/.kimi-code/mcp.json.
#
# Usage:
#   bash scripts/enable-safari-mcp.sh [enable|disable|status|test|all|kimi|kimi-remove] \
#        [--port N] [--no-test] [--kimi]
#
#   enable  (default)  show the Safari Settings path; in an interactive Terminal offer
#                      `/usr/bin/safaridriver --enable`; then probe Safari
#   test               probe only (no settings change)
#   status             show the Safari Settings path and how to probe (no probe, no disk read)
#   disable            explain how to turn the setting off; with --kimi remove Kimi's entry
#   all                enable + probe (explicit)
#   kimi               add safari-mcp to Kimi Code's ~/.kimi-code/mcp.json
#   kimi-remove        remove safari-mcp from Kimi Code's config
#   --kimi             with enable/all/disable, also update/remove Kimi's config
#   --no-test          with enable/all, skip the probe
#   --port N           driver port for the probe (default 4455; the next free port is used)
#
# The probe may briefly open a Safari automation window when automation is enabled.
# It takes the single WebDriver session slot, so do not run it while Selenium is active.
#
# Quit Safari (Cmd+Q) before enabling. A running Safari can time out the first automation
# session (reported as TIMED OUT / UNKNOWN, not "off"); quit and reopen Safari, then run test.
#
# Kimi Code reads ~/.kimi-code/mcp.json at startup; start a new session after updating it.
# Override the Kimi config path with KIMI_MCP_FILE=/path/to/mcp.json.

set -u

BACKUP_DIR="$HOME/Library/Application Support/AntonCU/backups"
PORT="${PORT:-4455}"
DO_TEST=1
ACTION=""
KIMI=0
KIMI_MCP_FILE="${KIMI_MCP_FILE:-$HOME/.kimi-code/mcp.json}"

usage() {
  sed -n '2,/^$/p' "$0" | sed 's/^# \{0,1\}//'
}

fail() {
  echo "error: $*" >&2
  exit 1
}

kimi_backup() {
  [ -f "$KIMI_MCP_FILE" ] || return 0
  mkdir -p "$BACKUP_DIR" 2>/dev/null || fail "cannot create $BACKUP_DIR"
  local dest
  dest="$BACKUP_DIR/mcp.json.$(date +%Y%m%d-%H%M%S).bak"
  cp -p "$KIMI_MCP_FILE" "$dest" || fail "cannot back up $KIMI_MCP_FILE"
  echo "kimi backup: $dest"
}

# kimi_config ensure|remove|status — edit only mcpServers["safari-mcp"] in Kimi's mcp.json.
kimi_config() {
  command -v python3 >/dev/null 2>&1 || fail "python3 is required for the Kimi config update"
  KIMI_MCP_FILE="$KIMI_MCP_FILE" python3 - "$1" <<'PY'
import json, os, stat, sys, tempfile

action = sys.argv[1]
path = os.environ["KIMI_MCP_FILE"]
command = "/usr/bin/safaridriver"
args = ["--mcp"]

def load():
    if not os.path.exists(path):
        return {"mcpServers": {}}
    with open(path, "r", encoding="utf-8") as handle:
        return json.load(handle)

def matches(entry):
    return (
        isinstance(entry, dict)
        and entry.get("command") == command
        and entry.get("args") == args
    )

def write(document):
    parent = os.path.dirname(path) or "."
    os.makedirs(parent, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=".mcp.", dir=parent)
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(document, handle, indent=2, ensure_ascii=False)
            handle.write("\n")
        mode = 0o600
        if os.path.exists(path):
            mode = stat.S_IMODE(os.stat(path).st_mode)
        os.chmod(tmp, mode)
        os.replace(tmp, path)
    except Exception:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise

try:
    document = load()
except Exception as exc:
    print(f"error: cannot parse {path}: {exc}", file=sys.stderr)
    sys.exit(1)

servers = document.get("mcpServers")
if servers is None:
    servers = {}
    document["mcpServers"] = servers
if not isinstance(servers, dict):
    print(f"error: {path}: mcpServers is not an object", file=sys.stderr)
    sys.exit(1)

entry = servers.get("safari-mcp")

if action == "status":
    if entry is None:
        print("kimi: absent")
    elif matches(entry):
        print("kimi: configured")
    else:
        print("kimi: conflict")
    sys.exit(0)

if action == "ensure":
    if entry is not None and matches(entry):
        print("kimi: already configured (no write)")
        sys.exit(0)
    if entry is not None:
        print("kimi: conflict — safari-mcp exists with different values:", file=sys.stderr)
        print(json.dumps(entry, indent=2), file=sys.stderr)
        sys.exit(1)
    servers["safari-mcp"] = {"command": command, "args": args}
    write(document)
    print(f"kimi: added safari-mcp to {path}")
    sys.exit(0)

if action == "remove":
    if entry is None:
        print("kimi: not configured (no write)")
        sys.exit(0)
    if not matches(entry):
        print("kimi: conflict — safari-mcp has different values; left in place", file=sys.stderr)
        print(json.dumps(entry, indent=2), file=sys.stderr)
        sys.exit(1)
    del servers["safari-mcp"]
    write(document)
    print(f"kimi: removed safari-mcp from {path}")
    sys.exit(0)

print("unknown action", file=sys.stderr)
sys.exit(2)
PY
}

kimi_enable() {
  kimi_backup
  kimi_config ensure || fail "Kimi config update failed; see the message above"
  echo "Kimi Code reads $KIMI_MCP_FILE at startup; start a new session to load safari-mcp."
}

kimi_disable() {
  kimi_config remove || fail "Kimi config removal failed; see the message above"
}

explain_settings() {
  echo "Safari automation is enabled in Safari, not by writing a file:"
  echo "  1. Safari ▸ Settings ▸ Advanced ▸ Show features for web developers"
  echo "  2. Safari ▸ Settings ▸ Developer ▸ Allow remote automation and external agents"
  echo "     (older builds label it \"Allow remote automation\")"
  echo "Then quit Safari fully (Cmd+Q) and reopen it."
  echo "No Full Disk Access is required; this script never reads or writes ~/Library/WebDriver."
}

# Offer the driver's own --enable path in an interactive terminal. The command inherits this
# terminal for its password prompt; the script never captures, stores or echoes the password.
maybe_enable_driver() {
  [ -x /usr/bin/safaridriver ] || return 0
  if [ -t 0 ] && [ -t 1 ]; then
    printf "Run '/usr/bin/safaridriver --enable' now? It asks for your password in this Terminal. [y/N] "
    local answer=""
    read -r answer || answer=""
    case "$answer" in
      y|Y|yes|YES|Yes)
        echo "running: /usr/bin/safaridriver --enable"
        if /usr/bin/safaridriver --enable; then
          echo "safaridriver --enable finished."
        else
          echo "safaridriver --enable did not finish; use Safari Settings above and verify with '$0 test'." >&2
        fi
        ;;
      *)
        echo "Skipped /usr/bin/safaridriver --enable; use Safari Settings above."
        ;;
    esac
  else
    echo "Optional: run '/usr/bin/safaridriver --enable' yourself in an interactive Terminal;"
    echo "it asks for your password there. This script never uses sudo or reads the password."
  fi
}

enable_safari() {
  if pgrep -x Safari >/dev/null 2>&1; then
    echo "note: Safari is running. Quit Safari (Cmd+Q) before enabling; a running Safari may time out the first automation session."
  fi
  explain_settings
  maybe_enable_driver
}

probe() {
  command -v curl >/dev/null 2>&1 || fail "curl is required"
  [ -x /usr/bin/safaridriver ] || fail "/usr/bin/safaridriver not found (Safari 27+ is required)"

  local port="$PORT" i=0
  while [ "$i" -lt 10 ]; do
    if ! lsof -nP -iTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1; then
      break
    fi
    port=$((port + 1))
    i=$((i + 1))
  done

  local log
  log=$(mktemp -t safaridriver-probe) || log="/tmp/safaridriver-probe.$$.log"
  /usr/bin/safaridriver -p "$port" >"$log" 2>&1 &
  local pid=$!
  local ready=0 n=0
  while [ "$n" -lt 40 ]; do
    if curl -s --max-time 2 -o /dev/null "http://127.0.0.1:$port/status"; then
      ready=1
      break
    fi
    sleep 0.2
    n=$((n + 1))
  done
  if [ "$ready" -ne 1 ]; then
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    if grep -qiE -e '--enable|not configured|authenticat|allow remote automation' "$log" 2>/dev/null; then
      echo "probe: NOT ENABLED"
      head -c 600 "$log"
      echo
      echo "Enable Safari automation in Safari Settings (see '$0 enable'), quit Safari (Cmd+Q), reopen it, and rerun."
      rm -f "$log"
      return 1
    fi
    echo "probe: safaridriver did not start (see $log)" >&2
    return 2
  fi

  local body_file http_code curl_exit body session_id
  body_file=$(mktemp -t safaridriver-session) || body_file="/tmp/safaridriver-session.$$.json"
  http_code=$(curl -s --max-time 40 -o "$body_file" -w '%{http_code}' \
    -X POST -H 'Content-Type: application/json' \
    -d '{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}' \
    "http://127.0.0.1:$port/session")
  curl_exit=$?
  body=$(cat "$body_file" 2>/dev/null)
  rm -f "$body_file"
  session_id=$(printf '%s' "$body" \
    | grep -o '"sessionId"[[:space:]]*:[[:space:]]*"[^"]*"' \
    | head -1 | sed 's/.*"\([^"]*\)"$/\1/')

  if [ -n "$session_id" ]; then
    curl -s --max-time 5 -X DELETE "http://127.0.0.1:$port/session/$session_id" >/dev/null 2>&1 || true
    kill "$pid" 2>/dev/null || true
    rm -f "$log"
    echo "probe: ENABLED (session $session_id)"
    return 0
  fi

  kill "$pid" 2>/dev/null || true

  if [ "$curl_exit" -eq 28 ] || [ -z "$body" ]; then
    echo "probe: TIMED OUT / UNKNOWN (HTTP ${http_code:-000}, curl exit $curl_exit)"
    echo "The driver accepted the request but Safari did not complete the session."
    echo "Try: quit Safari (Cmd+Q), reopen it, and rerun; or check Settings ▸ Developer ▸ Allow remote automation and external agents."
    echo "Driver log: $log"
    return 3
  fi

  if printf '%s' "$body" | grep -qi "Allow remote automation"; then
    echo "probe: NOT ENABLED"
    printf '%s\n' "$body" | head -c 600
    echo
    echo "Enable Safari automation in Safari Settings (see '$0 enable'), quit Safari (Cmd+Q), reopen it, and rerun."
    rm -f "$log"
    return 1
  fi

  echo "probe: UNKNOWN"
  printf '%s\n' "$body" | head -c 600
  echo
  echo "Driver log: $log"
  return 3
}

while [ $# -gt 0 ]; do
  case "$1" in
    enable|disable|status|test|all|kimi|kimi-remove)
      ACTION="$1"
      ;;
    --kimi)
      KIMI=1
      ;;
    --port)
      shift
      PORT="${1:-}"
      [ -n "$PORT" ] || fail "--port needs a value"
      ;;
    --no-test)
      DO_TEST=0
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage
      exit 2
      ;;
  esac
  shift
done

[ -n "$ACTION" ] || ACTION="enable"

case "$ACTION" in
  status)
    explain_settings
    echo "This script does not read Safari's WebDriver plist; the probe is the source of truth."
    echo "Probe with: bash $0 test"
    ;;
  enable)
    enable_safari
    if [ "$DO_TEST" -eq 1 ]; then
      echo "probing (this may briefly open a Safari automation window)..."
      if ! probe; then
        echo "The probe did not report ENABLED."
        echo "Turn the setting on in Safari Settings (see above), quit Safari (Cmd+Q), reopen it, and run: $0 test"
      fi
    fi
    if [ "$KIMI" -eq 1 ]; then
      kimi_enable
    fi
    ;;
  test)
    probe
    ;;
  all)
    enable_safari
    echo "probing (this may briefly open a Safari automation window)..."
    probe || true
    if [ "$KIMI" -eq 1 ]; then
      kimi_enable
    fi
    ;;
  disable)
    echo "Turn Safari automation off in Safari:"
    echo "  Safari ▸ Settings ▸ Developer ▸ turn off 'Allow remote automation and external agents'"
    echo "Then quit Safari (Cmd+Q) and reopen it."
    if [ "$KIMI" -eq 1 ]; then
      kimi_disable
    fi
    ;;
  kimi)
    kimi_enable
    ;;
  kimi-remove)
    kimi_disable
    ;;
  *)
    usage
    exit 2
    ;;
esac
