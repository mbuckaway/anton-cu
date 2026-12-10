#!/usr/bin/env bash
# Decompile one function with r2ghidra.
# usage: scripts/decompile.sh <address> [outfile]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck disable=SC1091
source "$ROOT/scripts/env.sh"

addr="${1:?usage: decompile.sh <address> [outfile]}"
out="${2:-$ROOT/docs/re/pdg/pdg-$addr.c}"

r2 -q -e scr.color=0 -e bin.relocs.apply=true \
  -c "s $addr; af; pdg" "$KIMICU_BIN" > "$out" 2>&1
echo "$out"
