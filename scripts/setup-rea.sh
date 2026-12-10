#!/usr/bin/env bash
# Clone REA into vendor/rea (pinned to the default branch) and verify Ghidra.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ ! -d "$ROOT/vendor/rea/.git" ]; then
  mkdir -p "$ROOT/vendor"
  git clone --depth 1 https://github.com/morluto/rea.git "$ROOT/vendor/rea"
fi

# shellcheck disable=SC1091
source "$ROOT/scripts/env.sh"
echo "REA: $ROOT/vendor/rea"
echo "GHIDRA_INSTALL_DIR=$GHIDRA_INSTALL_DIR"
rea doctor 2>&1 | grep -iE 'healthy|ghidra|available|configured' | head -12 || true
