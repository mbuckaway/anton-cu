#!/bin/bash
# SPDX-License-Identifier: LicenseRef-Proprietary
#
# fixtures-verify-selftest.sh — negative checks for fixtures-verify.sh.
#
# Usage: scripts/fixtures-verify-selftest.sh
#
# Copies fixtures/kimicu-0.7.10 into a temp directory, tampers with one fixture
# byte, and checks that the verifier fails non-zero; then creates an empty
# fixtures list with the same pin and checks that it fails non-zero. Cleans up
# its temp directory. Makes no network call. Bash 3.2 compatible.

set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
readonly ROOT
VERIFY="${ROOT}/scripts/fixtures-verify.sh"
readonly VERIFY
FX="${ROOT}/fixtures/kimicu-0.7.10"
readonly FX
TMP=""

cleanup() {
  if [[ -n "${TMP}" ]]; then
    rm -rf "${TMP}"
  fi
}
trap cleanup EXIT

err() {
  echo "fixtures-verify-selftest: FAIL: $*" >&2
}

main() {
  if [[ ! -x "${VERIFY}" ]]; then
    err "verifier is missing or not executable: ${VERIFY}"
    return 1
  fi
  if [[ ! -d "${FX}" ]]; then
    err "fixture root not found: ${FX}"
    return 1
  fi

  TMP="$(mktemp -d)" || { err "mktemp failed"; return 1; }
  local copy="${TMP}/fixture-root"
  local empty="${TMP}/empty-root"

  mkdir -p "${copy}" "${empty}" || { err "mkdir failed"; return 1; }
  cp -R "${FX}/." "${copy}/" || { err "copy failed"; return 1; }

  if ! "${VERIFY}" "${copy}" >/dev/null 2>&1; then
    err "clean fixture copy did not verify"
    return 1
  fi

  printf 'x' >> "${copy}/ax/depth-bound.json" \
    || { err "tamper failed"; return 1; }
  if "${VERIFY}" "${copy}" >/dev/null 2>&1; then
    err "one-byte tampered fixture passed"
    return 1
  fi

  if ! jq '.fixtures = []' "${FX}/manifest.json" \
      > "${empty}/manifest.json"; then
    err "could not write the empty manifest"
    return 1
  fi
  if "${VERIFY}" "${empty}" >/dev/null 2>&1; then
    err "empty fixture selection passed"
    return 1
  fi

  echo "fixtures-verify-selftest: OK (tampered and empty cases rejected)"
}

main "$@"
