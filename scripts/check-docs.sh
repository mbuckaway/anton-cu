#!/usr/bin/env bash
# check-docs.sh — docs integrity gate (CI-AND-RELEASE.md §4.1 step 10).
#
# Six deterministic checks; the script stops at the first failure:
#   1. every relative Markdown link in README.md, mockups/README.md and docs/**/*.md resolves
#   2. docs/ui-control-registry.json and docs/ui/UI-INVENTORY.md match control-spec.json
#   3. the product name and target env prefixes are consistent (no `Anton-cu` in Markdown,
#      Mermaid sources or helper scripts; no KIMI_CU_* target keys)
#   4. the ten UI design docs exist and are referenced from the plan and the UI epics
#   5. every cited RD/RFR/RE/RT id is defined exactly once in its owner document
#   6. every defined id is cited somewhere outside its definition (no orphan ids)
#
# Runs from anywhere; the repository root is resolved from this script's path.
# Bash 3.2 compatible (macOS /bin/bash).

set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"

fail() {
  printf 'check-docs: FAIL: %s\n' "$*" >&2
  exit 1
}

# Ids the plan names only as future/example names in change-control prose, never as
# defined rows (an epic that does not exist yet, a task letter-suffix that was never
# allocated). Every other RD/RFR/RE/RT citation must resolve to a definition.
ALLOWED_IDS="RT16A RT35A RT42A RT47A RT57A RT96A"

# --- 1. relative Markdown links -------------------------------------------------
# Recursive over the documentation tree. `docs/re/` is excluded: it is the local-only,
# gitignored evidence dump (raw Ghidra/reverse-engineering notes), not documentation,
# and a clean CI checkout does not contain it.
doc_files=$(
  {
    printf '%s\n' README.md mockups/README.md
    find docs -name '*.md' -not -path 'docs/re/*'
  } | LC_ALL=C sort -u
)

link_files=0
link_count=0
while IFS= read -r file; do
  [ -f "$file" ] || continue
  link_files=$((link_files + 1))
  base=$(dirname "$file")
  while IFS= read -r match; do
    target=${match#](}
    target=${target%)}
    # Trim surrounding whitespace.
    target=$(printf '%s' "$target" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//')
    # Drop an optional Markdown title: [text](path "title").
    case "$target" in
      *' "'*) target=${target%%' "'*} ;;
      *" '"*) target=${target%%" '"*} ;;
    esac
    # Drop angle brackets around the destination: [text](<path>).
    case "$target" in
      '<'*'>') target=${target#<}; target=${target%>} ;;
    esac
    # Skip external, mail and anchor-only links.
    case "$target" in
      ''|'#'*|'http://'*|'https://'*|'mailto:'*|'tel:'*|'//'*) continue ;;
    esac
    path=${target%%#*}
    [ -n "$path" ] || continue
    if [ "${path#/}" != "$path" ]; then
      resolved=".$path"
    else
      resolved="$base/$path"
    fi
    [ -e "$resolved" ] || fail "broken relative link in $file: '$target' (resolved to '$resolved')"
    link_count=$((link_count + 1))
  done < <(grep -oE '\]\([^)]*\)' "$file" || true)
done <<EOF
$doc_files
EOF
# An empty selection is a broken scan, not a pass.
[ "$link_count" -gt 0 ] || fail "no relative Markdown links found (empty input set)"
printf 'check-docs: links OK (%d files, %d relative links)\n' "$link_files" "$link_count"

# --- 2. generated UI registry ---------------------------------------------------
if ! node scripts/gen-ui-registry.mjs --check; then
  fail "UI registry check failed (see node output above)"
fi
printf 'check-docs: UI registry OK\n'

# --- 3. naming consistency ------------------------------------------------------
# The product is Anton-CU in prose. `anton-cu` identifiers and `AntonCU` paths are legitimate.
# Markdown, the Mermaid diagram sources and the helper scripts are all scanned: diagrams and
# script comments are prose surfaces that drift just like docs. This gate file is excluded from
# the scripts scan because it names the forbidden form by construction. `docs/re/` stays out: it
# is the local-only provenance dump and keeps the source spellings.
naming_bad=$(
  {
    grep -RIn 'Anton-cu' README.md STATUS.md TODO.md mockups/README.md docs \
      --include='*.md' --include='*.mmd' --exclude-dir=re || true
    grep -RIn 'Anton-cu' scripts --exclude='check-docs.sh' || true
  }
)
if [ -n "$naming_bad" ]; then
  printf '%s\n' "$naming_bad" >&2
  fail "product name must be 'Anton-CU' in prose (see matches above)"
fi
# Target requirements/tasks must use the ANTON_CU_ prefix (RD-11). Provenance docs keep the source names.
env_bad=$(grep -RIn 'KIMI_CU_SIGNED_KEYBOARD\|KIMI_CU_TAP_MOUSE_ONLY' \
  docs/REQUIREMENTS.md docs/PARITY.md docs/PROJECTPLAN.md \
  docs/epic-task-sheets docs/execution-prompts || true)
if [ -n "$env_bad" ]; then
  printf '%s\n' "$env_bad" >&2
  fail "target env keys must use the ANTON_CU_ prefix (see matches above)"
fi
printf 'check-docs: naming OK (Anton-CU prose in docs, diagrams and scripts; ANTON_CU_* target keys)\n'

# --- 4. UI design-doc references -------------------------------------------------
# The ten UI documents are the frozen build contract (R-92). Each must exist and be referenced
# from the architecture, design, plan, RE6, RE11 and the UI README; every epic sheet and prompt
# must carry a docs/ui/ reference block; no epic may name a non-canonical UI doc.
UI_DOC_FILES=(README.md UI-INVENTORY.md UI-DATA-MAP.md UI-BEHAVIOUR.md UI-DESIGN-SYSTEM.md \
              UI-COPY-DECK.md UI-GEOMETRY.md UI-LOCALISATION.md UI-GAP-REGISTER.md UI-PLATFORM-SEAM.md)
[ "${#UI_DOC_FILES[@]}" -eq 10 ] || fail "UI doc list must be exactly ten files"

ui_doc_missing=""
for file in "${UI_DOC_FILES[@]}"; do
  [ -f "docs/ui/${file}" ] || { ui_doc_missing="${ui_doc_missing}missing:${file} "; continue; }
  if [ "$file" = "README.md" ]; then needle="ui/README.md"; else needle="${file}"; fi
  for g in docs/ARCHITECTURE.md docs/DESIGN.md docs/PROJECTPLAN.md \
           docs/epic-task-sheets/RE6-menu-bar-app.md \
           docs/epic-task-sheets/RE11-ui-contract-conformance.md docs/ui/README.md; do
    # README is the index; it is not required to cite itself, but the nine others are.
    [ "$file" = "README.md" ] && [ "$g" = "docs/ui/README.md" ] && continue
    grep -Fq "${needle}" "$g" || ui_doc_missing="${ui_doc_missing}${file}@${g} "
  done
  if ! grep -lF "${needle}" docs/epic-task-sheets/RE[0-9]*.md docs/execution-prompts/RE[0-9]*.md >/dev/null 2>&1; then
    ui_doc_missing="${ui_doc_missing}${file}@epics "
  fi
done

# Every epic sheet and prompt carries a docs/ui/ reference block.
for f in docs/epic-task-sheets/RE[0-9]*.md docs/execution-prompts/RE[0-9]*.md; do
  grep -Fq 'docs/ui/' "$f" || ui_doc_missing="${ui_doc_missing}${f}@no-block "
done

# No epic names a UI doc outside the canonical ten.
unknown_tmp="$(mktemp)"
for f in docs/epic-task-sheets/RE[0-9]*.md docs/execution-prompts/RE[0-9]*.md; do
  while IFS= read -r name; do
    ok=0
    for canonical in "${UI_DOC_FILES[@]}"; do [ "$name" = "$canonical" ] && ok=1; done
    [ "$ok" -eq 1 ] || printf '%s: unknown:%s\n' "$f" "$name" >> "$unknown_tmp"
  done < <(grep -hoE 'docs/ui/[A-Za-z0-9._-]+\.md' "$f" 2>/dev/null | sed 's#docs/ui/##' | sort -u)
done
if [ -s "$unknown_tmp" ]; then
  cat "$unknown_tmp" >&2
  rm -f "$unknown_tmp"
  fail "an epic names a non-canonical UI doc (see matches above)"
fi
rm -f "$unknown_tmp"

if [ -n "$ui_doc_missing" ]; then
  printf '%s\n' "$ui_doc_missing" >&2
  fail "UI design docs are missing or unreferenced (see matches above)"
fi
printf 'check-docs: UI doc references OK (%d docs wired into the plan and epics)\n' "${#UI_DOC_FILES[@]}"

# --- 5. frozen id integrity -----------------------------------------------------
# Definitions (exactly one row each):
#   RD-n   table row in ARCHITECTURE.md or PROJECTPLAN.md
#   RFR-n  table row in PARITY.md
#   REn    epic register row in PROJECTPLAN.md (id, outcome, size, phase)
#   RTnn   task bullet in PROJECTPLAN.md or ARCHITECTURE.md
# Checks: every cited id resolves to a definition; no id is defined twice in its
# owner; no defined id is left uncited (an orphan).
id_counts=$(
  while IFS= read -r file; do
    [ -f "$file" ] || continue
    grep -hoE '\b(RD-[0-9]+[A-Z]?|RFR-[0-9]+|RE[0-9]+|RT[0-9]{2,3}[A-Z]?)\b' "$file" || true
  done <<EOF
$doc_files
EOF
)

tokens=$(printf '%s\n' "$id_counts" | LC_ALL=C sort -u)
id_count=0
for token in $tokens; do
  case "$token" in
    RD-*)
      id=${token#RD-}
      def_count=0
      for owner in docs/ARCHITECTURE.md docs/PROJECTPLAN.md; do
        n=$(grep -Ec "^\| RD-${id} \|" "$owner" || true)
        def_count=$((def_count + n))
      done
      ;;
    RFR-*)
      id=${token#RFR-}
      def_count=$(grep -Ec "^\| RFR-${id} \|" docs/PARITY.md || true)
      ;;
    RE*)
      id=${token#RE}
      def_count=$( { grep -E '^\| `RE'"${id}"'` \| .* \| (XL|L|M|S|XS) \| [0-9]' \
        docs/PROJECTPLAN.md docs/ARCHITECTURE.md || true; } | wc -l | tr -d ' ')
      ;;
    RT*)
      id=${token#RT}
      def_count=0
      for owner in docs/PROJECTPLAN.md docs/ARCHITECTURE.md; do
        n=$(grep -Ec "\*\*RT${id} \[" "$owner" || true)
        def_count=$((def_count + n))
      done
      ;;
    *)
      fail "unexpected id token '$token'"
      ;;
  esac

  def_count=${def_count:-0}
  if [ "$def_count" -eq 0 ]; then
    case " $ALLOWED_IDS " in
      *" $token "*) continue ;;
    esac
    fail "id '$token' is cited in docs/ but has no definition in its owner document"
  fi
  if [ "$def_count" -gt 1 ]; then
    fail "id '$token' is defined ${def_count} times in its owner document(s); ids are defined once"
  fi
  occurrences=$(printf '%s\n' "$id_counts" | awk -v t="$token" '$0 == t {n++} END {print n + 0}')
  if [ "$occurrences" -le "$def_count" ]; then
    fail "id '$token' is defined in its owner document but never cited elsewhere (orphan)"
  fi
  id_count=$((id_count + 1))
done
# An empty selection is a broken scan, not a pass.
[ "$id_count" -gt 0 ] || fail "no cited ids found (empty input set)"
printf 'check-docs: ids OK (%d cited ids defined once and cited)\n' "$id_count"
