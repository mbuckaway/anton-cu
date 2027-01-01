#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$repo_root"

app="${ANTON_CU_APP:-$repo_root/dist/AntonCU.app}"
if [[ ! -d "$app" ]]; then
  echo "visual-conformance: app bundle not found: $app" >&2
  echo "set ANTON_CU_APP to a built AntonCU.app" >&2
  exit 1
fi

out="${ANTON_CU_CAPTURE_DIR:-$repo_root/build/ui-captures}"

ANTON_CU_APP="$app" \
ANTON_CU_CAPTURE_DIR="$out" \
ANTON_CU_VISUAL_TOLERANCE="${ANTON_CU_VISUAL_TOLERANCE:-}" \
bash "$repo_root/scripts/capture-app.sh"

swift "$repo_root/scripts/compare-ui-captures.swift" \
  "$out" \
  "$repo_root/mockups/screenshots" \
  "$repo_root/docs/ui/ui-measurements.json" \
  "$out/report.md"
