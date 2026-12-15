#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# capture-re2-fixtures.sh — regenerate the RE2 observation-plane fixtures.
#
# Usage: scripts/capture-re2-fixtures.sh [--check] [--binary PATH]
#
# Reads the pinned KimiCU 0.7.10 binary, committed artifacts and the running
# local service over its Unix socket. Read-only: never modifies the installed
# app, never uses sudo, never makes an external network call, and never prints
# the runtime token. Bash 3.2 compatible (macOS /bin/bash).

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly SCRIPT_DIR
readonly PYTHON_HELPER="${SCRIPT_DIR}/capture_re2_fixtures.py"
readonly REQUIRED_TOOLS="python3 shasum nm objdump strings jq"

# Print an error message to stderr.
err() {
  echo "capture-re2-fixtures: ERROR: $*" >&2
}

# Print usage information to stdout.
usage() {
  cat <<EOF
Usage: $(basename "${BASH_SOURCE[0]}") [--check] [--binary PATH]

Regenerate the RE2 observation-plane fixtures under fixtures/kimicu-0.7.10/
from the pinned KimiCU 0.7.10 binary, the committed artifact catalog and a
sanitized read-only UDS probe of the running service.

Options:
  --check         verify current fixtures/manifest match a fresh capture
  --binary PATH   pinned kimi-cu binary (default: \$KIMICU_BIN or
                  /Applications/KimiCU.app/Contents/MacOS/kimi-cu)
  -h, --help      show this help
EOF
}

# Verify the required read-only tools exist.
check_tools() {
  local tool
  for tool in ${REQUIRED_TOOLS}; do
    if ! command -v "${tool}" >/dev/null 2>&1; then
      err "required tool not found: ${tool}"
      return 1
    fi
  done
  return 0
}

# Main entry point.
main() {
  if [[ ! -f "${PYTHON_HELPER}" ]]; then
    err "capture helper missing: ${PYTHON_HELPER}"
    return 1
  fi
  if ! check_tools; then
    return 1
  fi

  local arg
  for arg in "$@"; do
    case "${arg}" in
      -h|--help)
        usage
        return 0
        ;;
    esac
  done

  if ! python3 "${PYTHON_HELPER}" "$@"; then
    err "capture failed"
    return 1
  fi
  return 0
}

main "$@"
