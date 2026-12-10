#!/usr/bin/env bash
# Source me: source scripts/env.sh
export GHIDRA_INSTALL_DIR="${GHIDRA_INSTALL_DIR:-/opt/homebrew/opt/ghidra/libexec}"
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@25}"
export KIMICU_BIN="${KIMICU_BIN:-/Applications/KimiCU.app/Contents/MacOS/kimi-cu}"

rea() {
  npx -y -p node@24 -p rea-agents@7.0.0 rea "$@"
}
