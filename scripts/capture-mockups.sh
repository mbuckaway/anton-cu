#!/usr/bin/env bash
# Capture every Anton-cu mockup screen in light and dark themes and gate on
# a clean browser console. Run after `npm run build` in mockups/.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MOCKUPS="$REPO_ROOT/mockups"
SHOTS="$MOCKUPS/screenshots"
PORT="${MOCKUPS_PORT:-8766}"
BASE="http://127.0.0.1:${PORT}"
TMP="$(mktemp -d)"
SERVER_PID=""
STARTED_SERVER=0

cleanup() {
  playwright-cli close >/dev/null 2>&1 || true
  if [ "$STARTED_SERVER" = "1" ] && [ -n "$SERVER_PID" ]; then
    kill "$SERVER_PID" 2>/dev/null || true
  fi
  rm -rf "$TMP"
}
trap cleanup EXIT

if [ ! -d "$MOCKUPS/node_modules" ]; then
  echo "ERROR: mockups/node_modules missing. Run: (cd mockups && npm install)" >&2
  exit 1
fi

if [ ! -d "$MOCKUPS/dist" ]; then
  echo "ERROR: mockups/dist missing. Run: (cd mockups && npm run build)" >&2
  exit 1
fi

mkdir -p "$SHOTS"

if curl -fsS -o /dev/null "$BASE/" 2>/dev/null; then
  echo "Using existing preview server on $BASE"
else
  (cd "$MOCKUPS" && exec ./node_modules/.bin/vite preview --host 127.0.0.1 --port "$PORT" --strictPort) \
    >"$TMP/preview.log" 2>&1 &
  SERVER_PID=$!
  STARTED_SERVER=1
  for _ in $(seq 1 40); do
    if curl -fsS -o /dev/null "$BASE/" 2>/dev/null; then
      break
    fi
    sleep 0.25
  done
  if ! curl -fsS -o /dev/null "$BASE/" 2>/dev/null; then
    echo "ERROR: preview server failed to start on $BASE" >&2
    cat "$TMP/preview.log" >&2
    exit 1
  fi
fi

cd "$TMP"

SCREEN_FILES=()
while IFS= read -r path; do
  SCREEN_FILES+=("$(basename "$path" .tsx)")
done < <(find "$MOCKUPS/src/screens" -maxdepth 1 -name '[0-9][0-9]-*.tsx' | sort)

if [ "${#SCREEN_FILES[@]}" -eq 0 ]; then
  echo "ERROR: no screens found in mockups/src/screens" >&2
  exit 1
fi

FIRST="${SCREEN_FILES[0]}"
playwright-cli open "$BASE/#/$FIRST?theme=light" >/dev/null 2>&1
playwright-cli resize 1280 800 >/dev/null 2>&1

FAIL=0
for slug in "${SCREEN_FILES[@]}"; do
  for theme in light dark; do
    playwright-cli goto "$BASE/#/$slug?theme=$theme" >/dev/null 2>&1
    OUT="$(playwright-cli console 2>&1 || true)"
    if ! printf '%s' "$OUT" | grep -q 'Errors: 0'; then
      echo "FAIL console: $slug/$theme"
      printf '%s\n' "$OUT" | sed -n '1,20p'
      FAIL=1
    fi
    playwright-cli screenshot --filename "$SHOTS/${slug}-${theme}.png" >/dev/null 2>&1
    echo "captured ${slug}-${theme}.png"
  done
done

if [ "$FAIL" != "0" ]; then
  echo "Capture gate failed: fix the console errors above and re-run." >&2
  exit 1
fi

echo "All ${#SCREEN_FILES[@]} screens captured in both themes with Errors: 0."
