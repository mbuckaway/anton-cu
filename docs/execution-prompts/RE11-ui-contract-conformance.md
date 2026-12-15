> Paste everything below the rule into the executing agent.

---

# RE11 — UI contract conformance (Phase 6–10, continuous)

You own **RE11** as a `docs-writer` (RT117, the RT119 fix pass, RT120, RT121) with a
`shell-code-writer` (RT118); the RT119 review swarm — `adversarial-reviewer` (finder), `refuter`,
`judge`, `completeness-critic` — is dispatched by the main session and is read-only. RE11 keeps the
ten-document UI build contract wired to the plan instead of drifting beside it: every canonical UI doc
is referenced from the plan, the architecture, the design, the UI epics and `docs/ui/README.md`; every
epic sheet and prompt carries a relevance-scoped UI-reference block; `scripts/check-docs.sh` check 4
proves it on every PR and goes red on a removed reference or an empty input; a cross-doc audit closes
with zero surviving findings; and the 1.0 tag is cut against a dated trace matrix whose control count
matches the generated registry. It matters because the UI contract is the shell's build contract: if
the references are prose, the contract can be silently orphaned on the day someone renames a document.

This prompt and `docs/epic-task-sheets/RE11-ui-contract-conformance.md` are a 1:1 pair: same epic, same
tasks `RT117`–`RT121`, same trace id `RFR-11`, same gate. If they ever differ, the sheet is the
authority for scope and this prompt for execution order.

**Writer and coverage mandates.** Strict TDD, tests first: this epic is docs-and-gate work, so the
"test" is the check 4 assertion or the failing reference walk, and it is written before the document
that makes it pass. Every artifact lands through its named writer: `docs-writer` for Markdown,
`shell-code-writer` for `scripts/check-docs.sh`; there is no `pr-fix-*` writer for Markdown or shell,
so PR fixes land through the same owner role and none is invented. Rust coverage stays **90% line and
90% branch**, non-zero raw counts, never excluded beyond `src/main.rs`, never lowered, never satisfied
by a filtered or feature-off suite. RE11 adds no `.rs` or `.swift` file and changes no exclusion. The
oracle is the frozen UI contract (`mockups/src/screens/control-spec.json`, schema 2, 120 controls),
generated into `docs/ui-control-registry.json` and `docs/ui/UI-INVENTORY.md`, with
`docs/ui/ui-measurements.json` for geometry; the runtime is the local-only macOS app: no telemetry, no
TCP listener, and only the user-initiated GitHub Releases download (RD-7).

**Owner split.** `.md` → `docs-writer`; `scripts/check-docs.sh` → `shell-code-writer`; the RT119 review
swarm is read-only and the fixes land through `docs-writer`. One writer per file at a time.

## Read first (in order)

1. `README.md` — repository orientation and the planning-documents index. **`AGENTS.md` does not exist
   at this revision (verified 2026-12-13);** if it lands before execution it is read first and wins
   over this list.
2. `docs/PROJECTPLAN.md` — §2.1 (epic register, the `RE11` row), §2.2 (deliverables and the `RE6`,
   `RE10` dependency), §2.3 (the UI contract reference matrix you keep true), §4 "RE11 — UI contract
   conformance" (`RT117`–`RT121`), §5.1 (testing and coverage), §5.2 (the merge gate), §5.6
   (engineering standards), §5.7 (WBS-100%), §6 (`PR-16`), §7.1, §7.3, §7.4.
3. `docs/ARCHITECTURE.md` — §4.3 (the presentation shell and its concern table; line 210 states the
   RE11 obligation), and §1.1 for `RD-1`, `RD-3`, `RD-10`, `RD-15`, `RD-16`, `RD-20`, `RD-21`, `RD-22`
   (the golden host and macOS 27.3 permission flow).
4. `docs/DESIGN.md` — §6.8 (the UI presentation contract table; line 560 states the RE11 obligation),
   and §11 for `Q7`, `Q11`, `Q12`, and `Q15` (`Q15` is the implementation-time macOS 27.3 deep-link
   and grant-scope `OPEN` owned by `cu-macos`, resolved in RE7 `RT71`).
5. `CODE_STRUCTURE.md` — **not present at this revision.** This epic adds no source file, so
   `docs/DESIGN.md` §3.2 remains the placement authority if a subsequent task needs it.
6. `docs/REQUIREMENTS.md` — `R-81`, `R-82`, `R-83`, `R-89`, `R-92`, with `R-80` and `R-84`–`R-91` for
   context, plus the `Register integrity` table. `R-92` is the requirement this epic proves.
7. `docs/ui/README.md` — the authority order, the document map, the `Referenced by` table, the naming
   rules and the security posture.
8. The nine companion UI documents: `docs/ui/UI-INVENTORY.md`, `docs/ui/UI-DATA-MAP.md`,
   `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-DESIGN-SYSTEM.md`, `docs/ui/UI-COPY-DECK.md`,
   `docs/ui/UI-GEOMETRY.md`, `docs/ui/UI-LOCALISATION.md`, `docs/ui/UI-GAP-REGISTER.md`,
   `docs/ui/UI-PLATFORM-SEAM.md`.
9. `docs/runbooks/mockups-to-mac-app.md` — the process from a frozen mockup set to a signed Mac app;
   cited by `docs/ui/README.md`, outside the frozen ten.
10. `docs/CI-AND-RELEASE.md` — §1 (invariants), §4.1 **step 10** (`bash scripts/check-docs.sh`) and
    step 11 (`node scripts/gen-ui-registry.mjs --check`), §4.2 (what each step proves), §4.4 (what a PR
    carries), §4.5 (branch protection), §5.1 (tag ordering).
11. The gate you edit and the gates you run: `scripts/check-docs.sh` (six checks — links, generated
    registry, naming, the UI-reference check at check 4, id definitions, orphan ids),
    `scripts/gen-ui-registry.mjs`, `scripts/measure-mockups.mjs`, `mockups/package.json`.
12. `docs/REVIEW-FINDINGS.md` — the round structure you append to at RT119.
13. **Review runbooks (the Phase 5 loop):** `~/.agents/agents/plan-create/adversarial-reviewer.md`
    (finder), `~/.agents/agents/plan-create/refuter.md`, `~/.agents/agents/plan-create/judge.md`,
    `~/.agents/agents/plan-create/completeness-critic.md`; and
    `~/.agents/skills/plan-create/references/epic-prompt-contract.md` for the 12-section sheet and
    prompt shapes RT117 and RT120 must preserve.
14. **Source-oracle files (exact paths):** `mockups/src/screens/control-spec.json` (schema
    `version: 2`, 120 controls — 26/11/9/19/16/7/8/11/13 by route), `docs/ui-control-registry.json`
    (generated; schema 2), `docs/ui/UI-INVENTORY.md` (generated), `docs/ui/ui-measurements.json`
    (generated by `scripts/measure-mockups.mjs`), `mockups/README.md`, and
    `docs/source-inventory.md:482-497,698` for the recovered UI facts (route names, heights and case
    names were not recovered; `U-46`).
15. **Source-oracle tests: none exist.** `docs/source-inventory.md` Gap 2 records that the source has
    no test, spec or fixture. The gates are check 4, the registry drift check and the geometry check; a
    check that asserts its own output is not evidence, and a green gate with an empty scan is a
    failure.
16. **Standards:** `~/.agents/standards/CODINGSTANDARDS-SHELL.md` (Bash 3.x),
    `CODINGSTANDARDS-SIMPLELANG.md`, `CODINGSTANDARDS-COPYRIGHT.md`.
17. **Rules:** `~/.agents/rules/global-hard-rules.md` (no hallucination, never defer work) and
    `~/.agents/rules/coding-guidelines.md` (lean TDD, one 90% gate, the four test categories).
18. This pair: `docs/epic-task-sheets/RE11-ui-contract-conformance.md` (scope authority) and this
    prompt.

### UI contract (read first)

The ten documents below are the frozen UI build contract (`R-92`). This epic cites all ten; every other
epic cites the subset defined by the `Referenced from` column in `docs/PROJECTPLAN.md` §2.3.

| Document | What it governs |
|---|---|
| `docs/ui/README.md` | index, authority order, document map, naming, security posture, change process |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, owner, origin, default, states, visibility, enablement, action, copy key (generated) |
| `docs/ui/UI-DATA-MAP.md` | service op / shell-state bindings, what the shell never writes, typed error to copy |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints, announcements |
| `docs/ui/UI-DESIGN-SYSTEM.md` | colour, typography, spacing, radii, materials, the 34-icon SF Symbols map, motion |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with a stable key, context and plural rules |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy, clamping |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting, extensible localisation (English ships; the language picker appears when more than one localization is present) |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed gaps, the §4 residuals and residual control gaps |
| `docs/ui/UI-PLATFORM-SEAM.md` | portable versus macOS-only surface, row by row |

`docs/runbooks/mockups-to-mac-app.md` is the process companion, not an eleventh canonical document;
check 4 asserts exactly the ten.

## Mission

**Outcome.** The UI reference graph is machine-checked through 1.0. All ten canonical documents are
referenced from `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3 and
`docs/DESIGN.md` §6.8; every epic sheet and prompt carries a non-empty UI-reference block naming only
canonical documents; `scripts/check-docs.sh` check 4 exits 0 on the tree and 1 on a removed reference or
empty input; the Phase 5 audit round records zero surviving findings and every disposition, including
the updated macOS 27.3 permission-flow content in `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md`
and `docs/ui/UI-DATA-MAP.md` with the 120 control ids and generated registry unchanged; the pair
and both indexes are 1:1; and the 1.0 matrix is dated with counts that match the generated registry.

**Ordered deliverables.**

1. **RT117 — UI-contract trace matrix [DOC]** (`RFR-11`; `R-81`, `R-82`, `R-83`, `R-89`, `R-92`). Verify
   that `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md` (document map and `Referenced by`),
   `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8 are present and current against the canonical
   ten, and that the `### 2.1 UI contract references` block in every RE1–RE10 sheet and the matching
   `### UI contract references` block under `## Read first` in every RE1–RE10 prompt are present and
   current. Each subset is the §2.3 union for that epic and is non-empty. Accept when all ten appear in
   the four required tables, every epic block exists and names only canonical docs, and any UI-doc or
   control change updates the matrix in the same PR. Writer `docs-writer`.
2. **RT118 — UI-doc reference check (maintenance) [INFRA]** (`RFR-11`; `R-92`). Maintain and
   characterize check 4 in `scripts/check-docs.sh`; it already ships at header line 9. It asserts: the
   ten files exist; each basename appears in ARCHITECTURE, DESIGN, PROJECTPLAN, `docs/ui/README.md`, the
   RE6 sheet and the RE11 sheet; every epic sheet and prompt carries its block with only canonical
   names; an empty canonical, block or file set fails. Accept when check 4 exits 0 on the tree and 1 on
   each Validation gate fixture, with the diagnostic naming the file and the missing or unknown document
   asserted, and the six-check header still current. Writer `shell-code-writer`.
3. **RT119 — Cross-doc conformance audit [TEST]** (`RFR-11`; `R-81`, `R-82`, `R-83`, `R-89`, `R-92`).
   Run the Phase 5 finder/refuter/judge/completeness loop over the architecture, design, plan, epics and
   UI docs; fix every survivor in the same PR. The audit covers the reference graph, the `R-81`–`R-89`
   and `R-92` claims, the frozen route slugs and titles (route 04 is **"Browser bridge"**, `F-1`), the
   control counts (120; 26/11/9/19/16/7/8/11/13), the updated macOS 27.3 permission-flow content in
   `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md` and `docs/ui/UI-DATA-MAP.md` (OS-aware
   onboarding copy, the service-selected guide variant and the service-returned pane, `RD-21`/`RD-22`)
   with the 120 control ids and `docs/ui-control-registry.json` unchanged, the `UI-GAP-REGISTER.md` §4
   residuals and this pair's
   1:1 shape. Accept when zero findings survive, every candidate has a recorded disposition, the
   audit confirms those UI-doc updates with the 120 control ids and registry unchanged, and the
   round is appended to `docs/REVIEW-FINDINGS.md`. Writer `docs-writer` for fixes; review swarm
   dispatched by the main session.
4. **RT120 — Epic/index upkeep [DOC]** (`RFR-11`; `R-92`). Verify that the RE11 row in
   `docs/epic-task-sheets/00-README.md` (sheet index and status board) and in
   `docs/execution-prompts/00-README.md` (prompt index and sequencing) is present and current — phase
   `6–10 (continuous)`, tasks `RT117`–`RT121`, dependency `RE6`, `RE10`, the sheet's status and the topic
   branch — and correct only what has drifted. Accept when the pair is 1:1, both rows exist and are
   current, and no index row is orphaned or artifact unindexed. Writer `docs-writer`.
5. **RT121 — 1.0 UI-contract lock (at RE10 exit) [DOC]** (`RFR-11`; `R-92`). Before the 1.0 cutover,
   re-run check 4, the registry check, the mockups typecheck/build and the geometry check; freeze the
   dated matrix in `docs/PROJECTPLAN.md` §2.3 (and the matching note in `docs/ui/README.md`) quoting the
   registry's printed control count; update `README.md`, `STATUS.md` and `TODO.md`. Accept when the four
   gates are green, the matrix is dated and committed with the freeze commit/tag named, no current-state
   count is stale, the lock commit is on `main` before `v1.0.0`, and no tag is moved. Writer
   `docs-writer`.

**Epic exit.** All five tasks done; check 4 green on the tree and red on both fixtures; the ten
referenced from all four required tables; every epic block present, canonical and non-empty; the audit
round records zero survivors and every disposition; the pair and both indexes 1:1; the 1.0 matrix dated
with counts matching the registry; no `BLOCKING:` and no new workflow or job.

**Entry condition.** RE6 has exited and the ten UI docs, the generated registry and the geometry
measurements are committed and green; `scripts/check-docs.sh` exists with its six checks;
`docs/epic-task-sheets/` and `docs/execution-prompts/` hold RE1–RE10; no other PR is editing the shared
tables. RT121 additionally requires RE10's exit and the 1.0 version-bump PR. If any condition is false,
stop with a `BLOCKING:` line — do not fabricate a pass.

## Rules of engagement

**Plan mode first.** Before editing, produce a plan that contains: (a) the read set above, confirmed
line by line; (b) the task order `RT117` → `RT118` → `RT119` → `RT120` → `RT121`; (c) for each task the
exact files it will touch and the check or reference walk that starts it red; (d) the §2.3 rows and the
per-epic subsets it will write; (e) the four check-4 assertions and the two fixture mutations; (f) the
review surfaces and the disposition record shape; (g) every `OPEN:` below with the chosen option and its
evidence; (h) the gate commands from the Validation gate. Do not write a document or a check before the
plan is recorded.

- **Branch:** `topic/re11-ui-contract-conformance`, cut from `origin/main`. One PR for `RT117`–`RT120`;
  RT121's lock is a second small PR cut from `main` at RE10 exit (OPEN-4). Never commit to `main`;
  squash-merge and delete the branch after each PR. The 1.0 version bump and the `v1.0.0` tag are
  separate and belong to RE10.
- **Per-task agent tag and serial writes.** `docs-writer` owns every Markdown file; `shell-code-writer`
  owns `scripts/check-docs.sh` exclusively. One writer per file at a time. RT117 lands before RT118 (the
  check asserts the blocks), RT118 before RT119 (the audit reads a gated tree), RT119 before RT120 (the
  indexes cite the final task list), RT121 at RE10 exit. No two tasks write the same file in parallel.
- **`OPEN:` handling.** Each `OPEN` below is a decision the repo does not settle. Choose the option the
  repo's constraints imply, record the choice and its evidence in the PR body, and update any changed
  contract in the same PR. An `OPEN` is never closed by silence.
  - **OPEN: does the epic start at RE6 exit or after RE10 exit (OPEN-1)?** — Options: RT117–RT120 start
    at RE6 exit and RT121 waits for RE10 exit, or the whole epic waits for RE10. — Evidence:
    `docs/PROJECTPLAN.md` §2.1 ("6–10 (continuous)"), §2.2 (`Depends on: RE6, RE10`). — Fallback: the
    first option; it honours the dependency at the task that needs it.
  - **OPEN: how does `docs/ui/README.md` satisfy its own "appears in docs/ui/README.md" assertion
    (OPEN-2)?** — Options: add a `README.md` row to the document map, or exempt README from the
    self-reference clause. — Evidence: `docs/ui/README.md` lines 38–49 and 56–63; `R-92`. — Fallback:
    add the row, so check 4 needs no exception list.
  - **OPEN: where does the check-4 negative fixture live (OPEN-3)?** — Options: derive tree copies in
    `mktemp -d` with the the Validation gate mutations, or commit two fixture trees under `scripts/`. —
    Evidence: RT118 acceptance; `scripts/check-docs.sh`'s existing empty-input rule; there is no
    `scripts/fixtures/` directory. — Fallback: the derived copy; no duplicate tree is committed.
  - **OPEN: how does RT121 land under the one-PR-per-epic default when its entry is RE10 exit
    (OPEN-4)?** — Options: hold one long-lived epic PR open until RE10 exit, or land RT117–RT120 in the
    epic PR and RT121 as a second small PR cut from `main` at RE10 exit. — Evidence:
    `docs/PROJECTPLAN.md` §4 RT121 ("at RE10 exit"); `docs/CI-AND-RELEASE.md` §4.5 (PR-only `main`). —
    Fallback: the second option; keep `main` PR-only and record the exception in both PR bodies.
- **`BLOCKING:` handling.** No `BLOCKING:` is open at plan time. If an entry condition is false at
  execution, stop at the last completed task, leave the branch green, and report the exact missing repo
  state. Never guess, stub, park the work, or convert it to prose.
- **Do not invent UI docs, ids or control names.** The canonical set is exactly the ten in the
  UI contract references block. Do not rename a document, route slug or title, test id, copy key or
  control id; do not alias a source id; do not renumber an id; a new id is not minted by this epic. Do
  not invent a check flag, a fixture path or a workflow job: the check uses the commands
  `scripts/check-docs.sh` already uses, and the fixtures are the two mutations in the Validation gate.
- **Do not reopen the residuals.** `docs/ui/UI-GAP-REGISTER.md` §4 owns `D-13`, `OPEN-1`, `PR-16`,
  `RE6-O4` and `RC-01`…`RC-08`; RE11 keeps their cross-links true and decides none of them. The macOS
  27.3 permission-flow follow-up in §4 is closed by `RD-21`/`RD-22` with the 120 control ids and the
  registry unchanged; RE11 audits the updated UI copy, behaviour and data-map docs and the recorded
  `Q15` host-verification result from RE7 `RT71`, and re-decides neither.
- **Change control.** A scope change updates `docs/PROJECTPLAN.md` and the design decision list in the
  same PR. A discovered split is a letter suffix with the next free trace number, recorded as
  "letter-suffixed addendum — no existing id was renumbered"; it is not a re-scope of `RT117`–`RT121`.

## Development standards

- **Shell (RT118).** Bash 3.2-compatible (`/bin/bash` on macOS): no `mapfile`, no `${var,,}`, no
  associative arrays, no `grep -P`. `set -euo pipefail`; quote every expansion; `mktemp -d` with
  cleanup; a one-line diagnostic to stderr naming the file and the missing or unknown document; exit 1.
  `bash -n scripts/check-docs.sh` must pass. Keep checks 1–3 and 5–6 and their messages unchanged;
  keep the header and progress line at six checks with check 4 named.
- **Docs.** Relative links resolve (check 1); every cited id is defined once (check 5) and cited
  elsewhere (check 6); tables are in ascending order; a purpose, count or date lives once — in
  `docs/PROJECTPLAN.md` §2.3 or the owning UI doc — and is cited, not copied. No new document file.
- **Toolchain.** Rust stable `1.100.0`, edition 2024, MSRV `[workspace.package] rust-version`, nightly
  `nightly-2026-12-01`; Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2; Node at the exact major/minor
  pinned in `ci.yml` (currently `OPEN: RE1` — do not invent a version). Never a floating channel.
- **Unsafe and panics.** No Rust or Swift file changes; `#![forbid(unsafe_code)]`, the no
  `unwrap`/`expect` rule and the workspace lints are untouched.
- **Dependencies.** None added — no crate, no npm package, no new Node module. The mockups build uses
  the committed pins. Rejected crates, repeated in full: any HTTP server crate, any
  telemetry/analytics/event-upload crate, any crate that opens a TCP or UDP listener, any async runtime,
  and any crate that would resolve to a browser-bridge relay or a playback engine (`RD-7`, `RD-10`).
- **Coverage.** This epic produces no coverage number: it adds no `.rs`/`.swift` file. The floor stays
  90% line and 90% branch with non-zero counts, `src/main.rs` the only exclusion, measured at
  `docs/CI-AND-RELEASE.md` §4.1 step 5. Never cite a docs gate as coverage evidence.
- **Oracle and fixtures.** The UI oracle is the frozen control spec, the generated registry and the
  measured geometry; never `main`, a branch, a date or "latest". The check-4 fixtures are copies of the
  committed tree with one exact mutation each — an appended non-canonical reference, or every `docs/ui/`
  line removed from one epic prompt — and an assertion on the check-4 diagnostic text. A mutation that
  matches nothing fails the fixture rather than passing it.
- **Security.** No new listener, no telemetry, no network call, no secret in a doc or a log. The UI
  security posture in `docs/ui/README.md` is a requirement, not a slogan; a UI change that violates it
  is rejected.
- **Copyright.** Every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`; the RE11
  pair carries the copyright comment.
- **Deferral.** Not allowed. A defect found in the audit is fixed in the same PR; if it cannot be, it is
  a `BLOCKING:` line, never a deferred note.

## Validation gate

Run from the repository root. Every command must exit 0.

```sh
#!/bin/sh
set -eu

# 1-2: merge-gate steps 10-11 (docs/CI-AND-RELEASE.md §4.1)
bash scripts/check-docs.sh
node scripts/gen-ui-registry.mjs --check

# 3-4: local/epic gates (R-92 keeps the geometry check out of the merge gate)
(cd mockups && npm run typecheck && npm run build)
node scripts/measure-mockups.mjs --check

# 5: shell syntax for the edited gate
bash -n scripts/check-docs.sh
```

Then the two check-4 fixtures, run after the phase commit so `HEAD` contains the phase's work. The
preflight `bash scripts/check-docs.sh` must be green first; each fixture then builds a copy with
`git archive HEAD | tar -x -C "$tmp"`, applies one exact mutation to one epic prompt, and asserts the
check-4 diagnostic text — a non-zero exit alone is not the proof. The fixture shell itself must exit 0.

```sh
set -euo pipefail

# Preflight: the committed tree is green before any fixture mutates a copy of it.
bash scripts/check-docs.sh

tmp=""
cleanup() { [ -z "$tmp" ] || rm -rf "$tmp"; }
trap cleanup EXIT

# Fixture A — one epic prompt names a non-canonical UI doc.
tmp=$(mktemp -d)
git archive HEAD | tar -x -C "$tmp"
printf '\nUI contract: `docs/ui/UI-%s.md`.\n' BOGUS >> "$tmp/docs/execution-prompts/RE6-menu-bar-app.md"
if out=$(cd "$tmp" && bash scripts/check-docs.sh 2>&1); then
  printf 'FAIL: check 4 accepted a non-canonical UI doc\n' >&2; exit 1
fi
printf '%s\n' "$out" | grep -q 'an epic names a non-canonical UI doc' || {
  printf 'FAIL: fixture A diagnostic missing:\n%s\n' "$out" >&2; exit 1; }
rm -rf "$tmp"; tmp=""

# Fixture B — one epic prompt with every docs/ui/ reference removed.
tmp=$(mktemp -d)
git archive HEAD | tar -x -C "$tmp"
grep -v 'docs/ui/' "$tmp/docs/execution-prompts/RE6-menu-bar-app.md" > "$tmp/P" && \
  mv "$tmp/P" "$tmp/docs/execution-prompts/RE6-menu-bar-app.md"
if out=$(cd "$tmp" && bash scripts/check-docs.sh 2>&1); then
  printf 'FAIL: check 4 accepted an unreferenced epic prompt\n' >&2; exit 1
fi
printf '%s\n' "$out" | grep -q 'UI design docs are missing or unreferenced' || {
  printf 'FAIL: fixture B diagnostic missing:\n%s\n' "$out" >&2; exit 1; }
rm -rf "$tmp"; tmp=""
```

`node scripts/measure-mockups.mjs --check` requires the built mockups and the host `playwright-cli`
tool (`scripts/measure-mockups.mjs` header; the same harness `scripts/capture-mockups.sh` uses). If the
tool is absent, record `OPEN: geometry-check-unavailable` in the PR body and do not claim the geometry
check as green. Do not invent measurements.

All five commands and both fixture blocks must exit 0.

## Definition of done

- `RT117`–`RT121` are all done, each through its named writer. RT117, RT119, RT120 and RT121 show
  their reference walk or check; RT118 characterizes the existing check 4 with both fixtures and makes
  no fabricated Red claim.
- All ten canonical UI documents appear in `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`,
  `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8, in the frozen order.
- Every epic RE1–RE11 has a non-empty UI-reference block in its sheet and its prompt; every block names
  only canonical documents; each subset matches the §2.3 union for that epic (reviewed, recorded in the
  PR body).
- Check 4 exits 0 on the tree and 1 on both fixtures, with the asserted diagnostic naming the file and
  the missing or unknown document; the header and progress line say six checks; checks 1–3 and 5–6 are
  unchanged.
- The RT119 round is committed in `docs/REVIEW-FINDINGS.md` with zero surviving findings and a
  disposition for every candidate, including the commands and surfaces it ran, and confirms the
  updated macOS 27.3 permission-flow content in `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md`
  and `docs/ui/UI-DATA-MAP.md` (`RD-21`/`RD-22`) with the 120 control ids and
  `docs/ui-control-registry.json` unchanged.
- This sheet and this prompt are 1:1, and both index files carry the RE11 row with the `RE6`, `RE10`
  dependency.
- The RE11 PR has its own `Gate success` run, green on the PR head, with its URL recorded.
- At the 1.0 lock: the four gates are green, the matrix is dated and committed with the freeze
  commit/tag named, the stated control count matches the registry's printed count, no current-state
  count in `README.md`, `STATUS.md`, `TODO.md`, §2.3 or `docs/ui/README.md` is stale, the lock commit is
  on `main` before `v1.0.0`, and no tag is moved.
- No new workflow, job, required context, trigger filter or `continue-on-error` exists; `Gate success`
  is still the only required context.
- No `BLOCKING:` line is open, and no `todo!()`/`unimplemented!()` or placeholder marker was introduced.

## Finish

Hand back:

1. The branch `topic/re11-ui-contract-conformance` and the PR link (plus, when RT121 has run, the lock
   PR link), with the PR body carrying the task checklist (`RT117`–`RT121`) and `RFR-11`, the §2.3 diff
   and the list of epic blocks verified with each epic's subset and the §2.3 rows it comes from, the
   check-4 assertions and both fixture runs with their diagnostics and exit codes, the RT119 round and
   every disposition, the index rows verified, the dated 1.0 matrix and the registry count, the `Gate
   success` run URL for this PR, and every `OPEN` decision with its evidence.
2. The pinned toolchain, stated once: Rust `1.100.0` (edition 2024), MSRV `[workspace.package]
   rust-version`, nightly `nightly-2026-12-01`, the Swift/Xcode pin from `docs/CI-AND-RELEASE.md` §2.2,
   and Node at the `ci.yml` pin (currently `OPEN: RE1` — no invented version).
3. The stable seams subsequent work depends on: check 4 and the other five checks, the
   `### 2.1 UI contract references` block shape in every sheet and the matching block in every prompt,
   §2.3 as the single reference matrix, and the dated 1.0 freeze line.
4. The evidence: the check 4 output on the tree and on both fixtures, the registry's printed count, the
   geometry check result, the audit round in `docs/REVIEW-FINDINGS.md`, and the 1:1 index rows.
5. The open decisions that remain `OPEN` with the option chosen and its evidence — never an unrecorded
   choice.

There is no `BLOCKING:` at plan time. If one is hit, hand back instead: the exact prerequisite that is
false (the Entry condition in Mission), the last green commit SHA, the branch left green at the last
completed task, and the precise repo state needed to continue. Do not continue past it, do not stub it,
and do not describe unfinished work as done.
