#!/usr/bin/env bash
# fixtures-verify.sh — offline verifier for the committed fixture tree (RE1 RT07).
#
# Usage: scripts/fixtures-verify.sh [fixture-root]
#   Default root: fixtures/kimicu-0.7.10
#
# Re-hashes every file named in <root>/manifest.json, checks the pin block against
# the committed artifacts, fails on a missing or extra fixture file, and makes no
# network call. Bash 3.2 compatible (macOS /bin/bash).

set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
FX=${1:-"$ROOT/fixtures/kimicu-0.7.10"}
[ -d "$FX" ] || { echo "fixtures-verify: FAIL: fixture root not found: $FX" >&2; exit 1; }
MAN="$FX/manifest.json"
[ -f "$MAN" ] || { echo "fixtures-verify: FAIL: manifest missing: $MAN" >&2; exit 1; }

sha() { shasum -a 256 "$1" | cut -d' ' -f1; }

jqr() { printf '%s' "$1" | jq -r "$2"; }

PIN=$(cat "$MAN" | jq -c '.pin')
[ -n "$PIN" ] && [ "$PIN" != "null" ] || { echo "fixtures-verify: FAIL: no pin block" >&2; exit 1; }
COMMIT=$(jqr "$PIN" '.repo_commit'); BINSHA=$(jqr "$PIN" '.binary_sha256'); RUNTIME=$(jqr "$PIN" '.runtime_version')
printf '%s' "$COMMIT" | grep -Eq '^[0-9a-f]{40}$' || { echo "fixtures-verify: FAIL: repo_commit is not a 40-hex sha" >&2; exit 1; }
printf '%s' "$BINSHA" | grep -Eq '^[0-9a-f]{64}$' || { echo "fixtures-verify: FAIL: binary_sha256 is not a 64-hex sha" >&2; exit 1; }
[ -n "$RUNTIME" ] && [ "$RUNTIME" != "null" ] || { echo "fixtures-verify: FAIL: runtime_version missing" >&2; exit 1; }

# Artifact pin: each named artifact must exist and hash as recorded.
for name in $(jqr "$PIN" '.artifacts | keys[]'); do
  want=$(jqr "$PIN" ".artifacts[\"$name\"]")
  file="$ROOT/artifacts/$name"
  [ -f "$file" ] || { echo "fixtures-verify: FAIL: pinned artifact missing: $file" >&2; exit 1; }
  got=$(sha "$file")
  [ "$got" = "$want" ] || { echo "fixtures-verify: FAIL: $name hash $got != pinned $want" >&2; exit 1; }
done

# Fixtures: every listed file exists and hashes; no extra file is present.
LISTED=$(mktemp); ACTUAL=$(mktemp); trap 'rm -f "$LISTED" "$ACTUAL"' EXIT
jq -r '.fixtures[].path' "$MAN" | LC_ALL=C sort > "$LISTED"
( cd "$FX" && find . -type f -name '*.json' ! -name 'manifest.json' | sed 's|^\./||' | LC_ALL=C sort ) > "$ACTUAL"

if ! diff -u "$LISTED" "$ACTUAL" >/dev/null; then
  echo "fixtures-verify: FAIL: manifest/tree mismatch" >&2
  diff -u "$LISTED" "$ACTUAL" >&2 || true
  exit 1
fi
[ -s "$LISTED" ] || { echo "fixtures-verify: FAIL: empty fixture selection" >&2; exit 1; }

while IFS= read -r rel; do
  want=$(jq -r --arg rel "$rel" '.fixtures[] | select(.path == $rel) | .sha256' "$MAN")
  got=$(sha "$FX/$rel")
  [ "$got" = "$want" ] || { echo "fixtures-verify: FAIL: $rel hash $got != pinned $want" >&2; exit 1; }
  kind=$(jq -r --arg rel "$rel" '.fixtures[] | select(.path == $rel) | .kind' "$MAN")
  case "$kind" in runtime|static|mockup) ;; *) echo "fixtures-verify: FAIL: $rel has invalid kind '$kind'" >&2; exit 1 ;; esac
done < "$LISTED"

count=$(wc -l < "$LISTED" | tr -d ' ')
echo "fixtures-verify: OK ($count fixtures, runtime $RUNTIME, pin $COMMIT)"
