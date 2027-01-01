#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
#
# capture-app.sh — capture every Anton-CU route surface in light and dark
# themes from the built app bundle. Each capture launches the app with one
# verification hook and polls for the PNG the app writes in-process (no
# screencapture, no TCC), then terminates the app.
# Env overrides: ANTON_CU_APP (app bundle), ANTON_CU_CAPTURE_DIR (output dir).
# Output: <out>/<slug>-<theme>.png for routes 01,02,04,05,06,07,08,09 and
# 03-card-<theme>.png / 03-guide-<theme>.png for route 03.
# Bash 3.2 compatible (macOS /bin/bash).

set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
app="${ANTON_CU_APP:-$repo_root/dist/AntonCU.app}"
exe="$app/Contents/MacOS/AntonCU"
out="${ANTON_CU_CAPTURE_DIR:-$repo_root/build/ui-captures}"

if [[ ! -d "$app" ]]; then
  echo "capture-app: app bundle not found: $app" >&2
  echo "set ANTON_CU_APP to a built AntonCU.app" >&2
  exit 1
fi
if [[ ! -x "$exe" ]]; then
  echo "capture-app: app executable not found or not executable: $exe" >&2
  exit 1
fi

rm -rf "$out"
mkdir -p "$out"

log_dir="$(mktemp -d "${TMPDIR:-/tmp}/antoncu-capture.XXXXXX")"
app_pid=""

stop_app() {
  if [[ -z "$app_pid" ]]; then
    return 0
  fi
  local pid="$app_pid"
  app_pid=""
  kill "$pid" 2>/dev/null || true
  local tries=0
  while kill -0 "$pid" 2>/dev/null && [[ "$tries" -lt 20 ]]; do
    sleep 0.1
    tries=$((tries + 1))
  done
  if kill -0 "$pid" 2>/dev/null; then
    kill -9 "$pid" 2>/dev/null || true
  fi
  wait "$pid" 2>/dev/null || true
}

cleanup() {
  stop_app
  rm -rf "$log_dir" 2>/dev/null || true
}

on_signal() {
  cleanup
  exit 130
}

trap cleanup EXIT
trap on_signal INT TERM

# capture_surface <stem> <theme> <hook-var> <hook-value>
# Writes "$out/<stem>-<theme>.png".
capture_surface() {
  local stem="$1"
  local theme="$2"
  local hook_var="$3"
  local hook_value="$4"
  local target="$out/${stem}-${theme}.png"
  local log_file="${log_dir}/${stem}-${theme}.log"
  local attempt=0
  local max_attempts=80

  rm -f "$target"
  echo "capture-app: ${stem}-${theme}: launching (${hook_var}=${hook_value}, ANTON_CU_UI_APPEARANCE=${theme})"

  env \
    -u ANTON_CU_UI_PREVIEW \
    -u ANTON_CU_UI_ROUTE \
    -u ANTON_CU_UI_ONBOARDING \
    -u ANTON_CU_UI_GUIDE \
    -u ANTON_CU_UI_HUD \
    -u ANTON_CU_UI_FLASH_PREVIEW \
    -u ANTON_CU_CAPTURE_WINDOW \
    "ANTON_CU_UI_APPEARANCE=${theme}" \
    "${hook_var}=${hook_value}" \
    "ANTON_CU_CAPTURE_WINDOW=${target}" \
    "$exe" >"$log_file" 2>&1 &
  app_pid=$!

  while [[ ! -s "$target" ]]; do
    if ! kill -0 "$app_pid" 2>/dev/null; then
      break
    fi
    if [[ "$attempt" -ge "$max_attempts" ]]; then
      break
    fi
    sleep 0.25
    attempt=$((attempt + 1))
  done

  stop_app

  if [[ ! -s "$target" ]]; then
    echo "capture-app: missing expected capture: $target" >&2
    if [[ -f "$log_file" ]]; then
      echo "capture-app: app log for ${stem}-${theme}:" >&2
      tail -n 20 "$log_file" >&2 || true
    fi
    return 1
  fi
  echo "capture-app: captured $target"
  return 0
}

capture_theme() {
  local theme="$1"
  # Route 01: ANTON_CU_UI_PREVIEW opens the dashboard panel (App.swift .openPreview).
  capture_surface "01-panel-dashboard" "$theme" "ANTON_CU_UI_PREVIEW" "1"
  # Routes 02, 04, 05, 08, 09: panel routes via ANTON_CU_UI_ROUTE.
  capture_surface "02-computer-apps" "$theme" "ANTON_CU_UI_ROUTE" "02-computer-apps"
  # Route 03: onboarding card and permission guide are separate floating windows.
  capture_surface "03-card" "$theme" "ANTON_CU_UI_ONBOARDING" "1"
  capture_surface "03-guide" "$theme" "ANTON_CU_UI_GUIDE" "1"
  capture_surface "04-browser-bridge" "$theme" "ANTON_CU_UI_ROUTE" "04-browser-bridge"
  capture_surface "05-agent-connections" "$theme" "ANTON_CU_UI_ROUTE" "05-agent-connections"
  # Route 06: recording HUD window.
  capture_surface "06-recording-hud" "$theme" "ANTON_CU_UI_HUD" "1"
  # Route 07: operation preview window.
  capture_surface "07-operation-preview" "$theme" "ANTON_CU_UI_FLASH_PREVIEW" "1"
  capture_surface "08-settings-updates" "$theme" "ANTON_CU_UI_ROUTE" "08-settings-updates"
  capture_surface "09-security-local-only" "$theme" "ANTON_CU_UI_ROUTE" "09-security-local-only"
}

for theme in light dark; do
  capture_theme "$theme"
done

echo "capture-app: all route captures written to $out"
