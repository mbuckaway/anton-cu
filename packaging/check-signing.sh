#!/bin/bash
#
# Signing preflight for scripts/release-macos.sh --sign (CI-AND-RELEASE.md §5.10).
# Fails before any build when a required item is missing; names the item, never a value.
# Never echoes env values, never enables xtrace. Bash 3.2 compatible.
set -uo pipefail

err() {
  echo "[$(date +'%Y-%m-%dT%H:%M:%S%z')]: $*" >&2
}

MISSING=0
missing_item() {
  err "missing signing item: $1"
  MISSING=1
}

# Identity variable (not a secret, but never echoed either).
if [ -z "${DEVELOPER_ID_APPLICATION_IDENTITY:-}" ]; then
  missing_item "DEVELOPER_ID_APPLICATION_IDENTITY is empty"
else
  case "$DEVELOPER_ID_APPLICATION_IDENTITY" in
    "Developer ID Application: "*) ;;
    *) missing_item "DEVELOPER_ID_APPLICATION_IDENTITY is not a Developer ID Application identity (Developer ID Application: prefix required)" ;;
  esac
  if ! IDENTITIES="$(security find-identity -v -p codesigning 2>/dev/null)"; then
    missing_item "security find-identity failed"
  elif ! printf '%s\n' "$IDENTITIES" | grep -F "\"$DEVELOPER_ID_APPLICATION_IDENTITY\"" \
    | grep -F '"Developer ID Application: ' >/dev/null; then
    missing_item "Developer ID Application identity not found in keychain (security find-identity -v -p codesigning)"
  fi
fi

# Installer identity variable (not a secret, but never echoed either).
if [ -z "${DEVELOPER_ID_INSTALLER_IDENTITY:-}" ]; then
  missing_item "DEVELOPER_ID_INSTALLER_IDENTITY is empty"
else
  case "$DEVELOPER_ID_INSTALLER_IDENTITY" in
    "Developer ID Installer: "*) ;;
    *) missing_item "DEVELOPER_ID_INSTALLER_IDENTITY is not a Developer ID Installer identity (Developer ID Installer: prefix required)" ;;
  esac
  if ! INSTALLER_IDENTITIES="$(security find-identity -v -p basic 2>/dev/null)"; then
    missing_item "security find-identity failed"
  elif ! printf '%s\n' "$INSTALLER_IDENTITIES" | grep -F "\"$DEVELOPER_ID_INSTALLER_IDENTITY\"" \
    | grep -F '"Developer ID Installer: ' >/dev/null; then
    missing_item "Developer ID Installer identity not found in keychain (security find-identity -v -p basic)"
  fi
fi

# Notarization credentials.
if [ -z "${APPSTORE_API_KEY_PATH:-}" ] || [ ! -r "$APPSTORE_API_KEY_PATH" ]; then
  missing_item "APPSTORE_API_KEY_PATH is empty or unreadable"
fi
if [ -z "${APPSTORE_API_KEY_ID:-}" ]; then
  missing_item "APPSTORE_API_KEY_ID is empty"
fi
if [ -z "${APPSTORE_API_ISSUER_ID:-}" ]; then
  missing_item "APPSTORE_API_ISSUER_ID is empty"
fi

# minisign secret key.
if [ -z "${MINISIGN_SECRET_KEY_PATH:-}" ] || [ ! -r "$MINISIGN_SECRET_KEY_PATH" ]; then
  missing_item "MINISIGN_SECRET_KEY_PATH is empty or unreadable"
fi

# Required tools.
if ! command -v xcodegen >/dev/null 2>&1; then
  missing_item "xcodegen not found on PATH (pinned XcodeGen 2.49.1)"
fi
if ! command -v minisign >/dev/null 2>&1; then
  missing_item "minisign not found on PATH"
fi
if ! xcrun --find notarytool >/dev/null 2>&1; then
  missing_item "xcrun notarytool unavailable"
fi
if ! xcrun --find productbuild >/dev/null 2>&1; then
  missing_item "xcrun productbuild unavailable"
fi

if [ "$MISSING" -ne 0 ]; then
  err "signing preflight failed"
  exit 1
fi

echo "signing preflight OK"
