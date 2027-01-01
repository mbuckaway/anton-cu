#!/bin/bash
#
# Release artifact assertions shared by .github/workflows/release.yml and
# scripts/release-negative.sh (RE10 RT139; CI-AND-RELEASE.md §5.9).
#
# Usage:
#   scripts/verify-release-artifacts.sh entitlements <path> [<path> ...]
#   scripts/verify-release-artifacts.sh entitlements-app <app>
#   scripts/verify-release-artifacts.sh sha256sums <file> <name> [<name> ...]
#   scripts/verify-release-artifacts.sh pkg <expanded-dir> <bundle-id> <install-location>
#
# entitlements / entitlements-app: the target(s) must carry no entitlements — `codesign -d
#   --entitlements :-` prints nothing or an empty <dict/>. entitlements-app also checks every
#   Mach-O under Contents.
# sha256sums: the checksum file must have exactly one line per named artifact, each a 64-hex
#   digest naming that artifact, and no other lines.
# pkg: the expanded product archive must carry the bundle id as the exact PackageInfo
#   `identifier="…"` attribute and the Distribution `id="…"` attribute, install to the
#   given location (`install-location="…"` on PackageInfo, `customLocation="…"` in Distribution),
#   and its component package must embed executable `Scripts/preinstall` (stops running
#   Anton-CU/KimiCU processes) and `Scripts/postinstall` (links `/usr/local/bin/anton-cu` to the
#   bundled CLI and restarts the service), both declared in the component PackageInfo.
# Never echoes secrets. Bash 3.2 compatible.
set -uo pipefail

err() {
  echo "[$(date +'%Y-%m-%dT%H:%M:%S%z')]: $*" >&2
}

die() {
  err "$*"
  exit 1
}

TMP_LIST=""
cleanup_tmp() {
  if [ -n "$TMP_LIST" ] && [ -f "$TMP_LIST" ]; then
    rm -f "$TMP_LIST"
  fi
}
trap cleanup_tmp EXIT

check_empty_entitlements() {
  local target="$1"
  local xml json
  if ! xml="$(codesign -d --entitlements :- "$target" 2>/dev/null)"; then
    die "cannot read entitlements: $target"
  fi
  if [ -z "$xml" ]; then
    return 0
  fi
  if ! json="$(printf '%s' "$xml" | /usr/bin/plutil -convert json -o - - 2>/dev/null)"; then
    die "cannot parse entitlements: $target"
  fi
  if [ "$json" != "{}" ]; then
    die "entitlements are not empty ($json): $target"
  fi
}

cmd_entitlements() {
  if [ "$#" -lt 1 ]; then
    die "entitlements requires <path> [<path> ...]"
  fi
  local target
  for target in "$@"; do
    check_empty_entitlements "$target"
  done
}

cmd_entitlements_app() {
  if [ "$#" -ne 1 ]; then
    die "entitlements-app requires <app>"
  fi
  local app="$1"
  local f
  if [ ! -d "$app" ]; then
    die "app bundle not found: $app"
  fi
  check_empty_entitlements "$app"
  if ! TMP_LIST="$(mktemp)"; then
    die "cannot create temp file"
  fi
  if ! find "$app/Contents" -type f -not -path "*/_CodeSignature/*" > "$TMP_LIST"; then
    die "cannot enumerate bundle contents: $app"
  fi
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    if file "$f" 2>/dev/null | grep -F 'Mach-O' >/dev/null; then
      check_empty_entitlements "$f"
    fi
  done < "$TMP_LIST"
  rm -f "$TMP_LIST"
  TMP_LIST=""
}

cmd_sha256sums() {
  if [ "$#" -lt 2 ]; then
    die "sha256sums requires <file> <name> [<name> ...]"
  fi
  local file="$1"
  shift
  if [ ! -f "$file" ]; then
    die "checksum file not found: $file"
  fi
  local expected="$*"
  if ! awk -v expected="$expected" '
    BEGIN {
      n = split(expected, names, " ")
      for (i = 1; i <= n; i++) want[names[i]] = 1
      count = 0
      got = 0
      bad = 0
    }
    {
      count++
      if (NF != 2 || length($1) != 64 || $1 ~ /[^0-9a-f]/) {
        printf "FAIL: malformed SHA256SUMS line %d: %s\n", NR, $0 > "/dev/stderr"
        bad = 1
        next
      }
      if (!($2 in want)) {
        printf "FAIL: unexpected SHA256SUMS entry: %s\n", $2 > "/dev/stderr"
        bad = 1
        next
      }
      if (seen[$2]++) {
        printf "FAIL: duplicate SHA256SUMS entry: %s\n", $2 > "/dev/stderr"
        bad = 1
        next
      }
      got++
    }
    END {
      if (count != n) {
        printf "FAIL: SHA256SUMS has %d line(s), expected %d\n", count, n > "/dev/stderr"
        bad = 1
      }
      if (got != n) {
        printf "FAIL: SHA256SUMS entries (%d) do not match the expected %d: %s\n", got, n, expected > "/dev/stderr"
        bad = 1
      }
      exit bad
    }
  ' "$file"; then
    die "SHA256SUMS does not name exactly: $expected"
  fi
}

cmd_pkg() {
  if [ "$#" -ne 3 ]; then
    die "pkg requires <expanded-dir> <bundle-id> <install-location>"
  fi
  local dir="$1"
  local bundle_id="$2"
  local location="$3"
  local dist="$dir/Distribution"
  local info
  if [ ! -f "$dist" ]; then
    die "expanded PKG has no Distribution: $dir"
  fi
  if [ ! -d "$dir/$bundle_id.pkg" ]; then
    die "expanded PKG has no $bundle_id.pkg component: $dir"
  fi
  info="$(find "$dir" -type f -name PackageInfo 2>/dev/null | sed -n '1p')"
  if [ -z "$info" ]; then
    die "expanded PKG has no PackageInfo: $dir"
  fi

  # Exact attributes on the <pkg-info> element, not a substring anywhere in the file.
  if ! awk -v id="$bundle_id" -v loc="$location" '
    function re_escape(s,   out, i, c) {
      out = ""
      for (i = 1; i <= length(s); i++) {
        c = substr(s, i, 1)
        if (index("^$.[]{}()*+?|\\", c) > 0) {
          out = out "\\" c
        } else {
          out = out c
        }
      }
      return out
    }
    function has_attr(line, name, value,   re) {
      re = "(^|[[:space:]])" name "=\"" re_escape(value) "\"([[:space:]>]|$)"
      return match(line, re)
    }
    /<pkg-info/ {
      if (!has_attr($0, "identifier", id)) {
        printf "FAIL: PackageInfo identifier attribute is not %s\n", id > "/dev/stderr"
        bad = 1
      }
      if (!has_attr($0, "install-location", loc)) {
        printf "FAIL: PackageInfo install-location attribute is not %s\n", loc > "/dev/stderr"
        bad = 1
      }
      found = 1
    }
    END {
      if (!found) {
        printf "FAIL: PackageInfo has no <pkg-info> element: %s\n", FILENAME > "/dev/stderr"
        bad = 1
      }
      exit bad
    }
  ' "$info"; then
    die "PackageInfo failed the identifier/install-location check: $info"
  fi

  # Distribution: every pkg-ref/product id attribute must be the bundle id, and every
  # customLocation must be the install location. A bare occurrence of the id elsewhere
  # in the file does not satisfy this.
  if ! awk -v id="$bundle_id" -v loc="$location" '
    function check_tags(text,   start, len, seg, v) {
      while (match(text, /<(pkg-ref|product)[^>]*/)) {
        start = RSTART
        len = RLENGTH
        if (len <= 0) {
          break
        }
        seg = substr(text, start, len)
        if (match(seg, / id="[^"]*"/)) {
          v = substr(seg, RSTART + 5, RLENGTH - 6)
          if (v != id) {
            printf "FAIL: Distribution id attribute is \"%s\", expected \"%s\"\n", v, id > "/dev/stderr"
            bad = 1
          } else {
            refs++
          }
        } else {
          printf "FAIL: Distribution pkg-ref/product element has no id attribute: %s\n", seg > "/dev/stderr"
          bad = 1
        }
        text = substr(text, start + len)
      }
    }
    function check_locations(text,   start, len, v) {
      while (match(text, /customLocation="[^"]*"/)) {
        start = RSTART
        len = RLENGTH
        if (len <= 0) {
          break
        }
        if (start == 1 || substr(text, start - 1, 1) ~ /[[:space:]]/) {
          v = substr(text, start + 16, len - 17)
          if (v != loc) {
            printf "FAIL: Distribution customLocation is \"%s\", expected \"%s\"\n", v, loc > "/dev/stderr"
            bad = 1
          } else {
            locations++
          }
        } else {
          printf "FAIL: Distribution customLocation must be a standalone attribute: %s\n", substr(text, start, len) > "/dev/stderr"
          bad = 1
        }
        text = substr(text, start + len)
      }
    }
    {
      check_tags($0)
      check_locations($0)
    }
    END {
      if (refs == 0) {
        printf "FAIL: Distribution has no pkg-ref/product id=\"%s\" attribute\n", id > "/dev/stderr"
        bad = 1
      }
      if (locations == 0) {
        printf "FAIL: Distribution has no customLocation=\"%s\" attribute\n", loc > "/dev/stderr"
        bad = 1
      }
      exit bad
    }
  ' "$dist"; then
    die "Distribution failed the identifier/install-location check: $dist"
  fi

  # The component package must embed preinstall (stops any running Anton-CU or legacy KimiCU
  # processes before the payload is replaced) and postinstall (links the bundled CLI onto
  # /usr/local/bin and restarts the service). macOS Installer runs package scripts from the
  # component, not from the product-level Scripts directory.
  local preinstall="$dir/$bundle_id.pkg/Scripts/preinstall"
  if [ ! -f "$preinstall" ]; then
    die "component PKG has no Scripts/preinstall: $dir"
  fi
  if [ ! -x "$preinstall" ]; then
    die "PKG preinstall script is not executable: $preinstall"
  fi
  if ! grep -F -q "<preinstall" "$info"; then
    die "component PackageInfo does not declare a preinstall script: $info"
  fi
  if ! grep -F -q "pgrep" "$preinstall" ||
    ! grep -F -q "/bin/kill" "$preinstall" ||
    ! grep -F -q "/AntonCU.app/Contents/MacOS/" "$preinstall" ||
    ! grep -F -q "KimiCU.app/Contents/MacOS/" "$preinstall"; then
    die "PKG preinstall script does not stop running Anton-CU/KimiCU processes"
  fi
  local postinstall="$dir/$bundle_id.pkg/Scripts/postinstall"
  if [ ! -f "$postinstall" ]; then
    die "component PKG has no Scripts/postinstall: $dir"
  fi
  if [ ! -x "$postinstall" ]; then
    die "PKG postinstall script is not executable: $postinstall"
  fi
  if ! grep -F -q "<postinstall" "$info"; then
    die "component PackageInfo does not declare a postinstall script: $info"
  fi
  if ! grep -F -q "/usr/local/bin/anton-cu" "$postinstall"; then
    die "PKG postinstall script does not install /usr/local/bin/anton-cu"
  fi
  if ! grep -F -q "/Applications/AntonCU.app/Contents/MacOS/anton-cu" "$postinstall"; then
    die "PKG postinstall script does not link the bundled CLI"
  fi
  if ! grep -F -q "launchctl kickstart" "$postinstall"; then
    die "PKG postinstall script does not restart the service"
  fi
}

if [ "$#" -lt 1 ]; then
  die "missing subcommand: entitlements, entitlements-app, sha256sums or pkg"
fi
COMMAND="$1"
shift
case "$COMMAND" in
  entitlements)
    cmd_entitlements "$@"
    ;;
  entitlements-app)
    cmd_entitlements_app "$@"
    ;;
  sha256sums)
    cmd_sha256sums "$@"
    ;;
  pkg)
    cmd_pkg "$@"
    ;;
  *)
    die "unknown subcommand: $COMMAND"
    ;;
esac
