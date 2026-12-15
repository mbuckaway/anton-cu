# RE11 — UI contract conformance (Phase 6–10, continuous)

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE11` — UI contract conformance | 6–10 (continuous; no dedicated phase — dispatched alongside RE6–RE10, `docs/PROJECTPLAN.md` §2.1, §3) | No milestone of its own; runs beside `M6`–`M10`, and the 1.0 lock lands on `M10` (`docs/PROJECTPLAN.md` §7.1) | S (5 tasks, `RT117`–`RT121`) | `docs-writer` (RT117, the RT119 fix pass, RT120, RT121); `shell-code-writer` (RT118); the RT119 review swarm (`adversarial-reviewer` / `refuter` / `judge` / `completeness-critic`) is dispatched by the main session, not a writer | Not started | `topic/re11-ui-contract-conformance` | `docs/PROJECTPLAN.md` §2.1–§2.3, §4 RE11 (`RT117`–`RT121`), §5.1–§5.2, §5.6–§5.7, §6 (`PR-16`), §7.1, §7.3–§7.4; `docs/ARCHITECTURE.md` §4.3 (and RD-1, RD-3, RD-10, RD-15, RD-16, RD-20, RD-21, RD-22 in §1.1); `docs/DESIGN.md` §6.8, §11 (`Q7`, `Q11`, `Q12`, `Q15`); `docs/REQUIREMENTS.md` register integrity + `R-81`, `R-82`, `R-83`, `R-89`, `R-92`; `docs/CI-AND-RELEASE.md` §4.1 step 10, §4.2, §4.4–§4.5; `docs/PARITY.md` `RFR-11`; `docs/ui/README.md`; `docs/REVIEW-FINDINGS.md` |

**Shared defaults (restated in full; the executing agent applies these without reading the plan).**

- **Method:** strict TDD, tests first. This epic is docs-and-gate work: the "test" is the check 4
  assertion and the docs gate, committed (or run) before the reference or document that makes it pass.
  No source test is invented for a document edit.
- **Writer:** `docs-writer` for every Markdown artifact; `shell-code-writer` for
  `scripts/check-docs.sh`. There is no `pr-fix-*` writer for Markdown or shell; PR review fixes land
  through the same owner role and no new writer is invented. `.rs` → `tdd-rust-writer`,
  `.swift` → `tdd-swift-writer`, Pulumi → `python-pulumi-code-writer` remain the routing for any
  incidental code, but this epic adds none.
- **Coverage:** 90% line **and** 90% branch for the Rust workspace, with non-zero raw counts, never
  excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite.
  This epic adds no `.rs` or `.swift` file and changes no exclusion; the floors apply to the tree
  unchanged.
- **Oracle:** the pinned UI contract — `mockups/src/screens/control-spec.json` (schema `version: 2`,
  120 controls — 26/11/9/19/16/7/8/11/13 by route) generated into `docs/ui-control-registry.json` and
  `docs/ui/UI-INVENTORY.md`, with `docs/ui/ui-measurements.json` for geometry; UI facts recovered from
  the pin are cited at `docs/source-inventory.md:482-497,698`. Never `main`, a branch, a date, or
  "latest".
- **Fixtures:** the check-4 negative fixtures are copies of the committed tree (`git archive HEAD`) with
  one exact mutation each — an appended non-canonical UI-doc reference, or every `docs/ui/` line removed
  from one epic prompt — and an assertion on the check-4 diagnostic text (§4). No parity fixture is
  authored or changed by this epic.
- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV = `[workspace.package] rust-version`;
  branch coverage on the pinned dated nightly `nightly-2026-12-01`; Swift/Xcode per
  `docs/CI-AND-RELEASE.md` §2.2. The docs gate runs on macOS `/bin/bash` 3.2-compatible syntax (the
  `scripts/check-docs.sh` header) and Node at the exact major/minor pinned in `ci.yml`
  (`docs/CI-AND-RELEASE.md` §2.2 — currently `OPEN: RE1`; do not invent a version). A floating channel
  is not a pin.
- **Panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic` in
  library code. Unchanged here.
- **Dependencies:** library first, exact pins, promote on first use. This epic adds no crate and no npm
  package. Rejected crates, repeated in full: any HTTP server crate, any telemetry/analytics/
  event-upload crate, any crate that opens a TCP or UDP listener, any async runtime, and any crate that
  would resolve to a browser-bridge relay or a playback engine (`RD-7`, `RD-10`).
- **Branch / PR / merge:** `topic/re11-ui-contract-conformance`; one PR per epic for RT117–RT120,
  with the RT121 lock as the documented OPEN-4 exception (it must land after RE10 exits, and `main` is
  PR-only); squash-merge; delete the branch after each PR; the only required context is exactly
  `Gate success`; no commit to `main`.
- **Deferral:** not allowed; `BLOCKING:` instead.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in the
  same PR; ids append at the next free number and are never renumbered.

---

## 1 Objective & outcome

**Outcome.** The ten-document UI build contract stays wired to the plan instead of drifting beside it.
When RE11 exits, every canonical UI doc is referenced from the plan, the architecture, the design, the
UI epics and `docs/ui/README.md`; every epic sheet and execution prompt carries a relevance-scoped
UI-reference block that names only canonical documents; `scripts/check-docs.sh` check 4 proves all of
this on every PR, and goes red on a removed reference or an empty input; a cross-doc conformance audit
closes with zero surviving findings and every disposition recorded, and confirms the updated macOS
27.3 permission-flow content in `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md` and
`docs/ui/UI-DATA-MAP.md` with the 120 control ids and generated registry unchanged; and the 1.0 tag
is cut against a dated trace matrix whose control count matches the generated registry.

**What this epic owns (exact paths).**

| Path | What RE11 changes | Owner |
|---|---|---|
| `docs/PROJECTPLAN.md` §2.3 | the trace matrix rows and, at RT121, the dated freeze line | `docs-writer` |
| `docs/ui/README.md` | the document map and the `Referenced by` table | `docs-writer` |
| `docs/ARCHITECTURE.md` §4.3 | the concern table (one row per canonical doc) | `docs-writer` |
| `docs/DESIGN.md` §6.8 | the concern table (one row per canonical doc) | `docs-writer` |
| `docs/epic-task-sheets/RE1-…` … `RE10-…` | a `### 2.1 UI contract references` block in each sheet | `docs-writer` |
| `docs/execution-prompts/RE1-…` … `RE10-…` | a `### UI contract references` block under `## Read first (in order)` | `docs-writer` |
| `docs/epic-task-sheets/RE11-ui-contract-conformance.md`, `docs/execution-prompts/RE11-ui-contract-conformance.md` | this pair, kept 1:1 | `docs-writer` |
| `scripts/check-docs.sh` | check 4 and its header (maintained, not added) | `shell-code-writer` |
| `docs/REVIEW-FINDINGS.md` | the appended RT119 round | `docs-writer` |
| `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md` | the RE11 rows and dependency | `docs-writer` |
| `README.md`, `STATUS.md`, `TODO.md` | only the current-state UI counts at RT121 | `docs-writer` |

**Verified starting state (2026-12-13).** The ten UI documents exist at the paths named in §2.1.
`scripts/check-docs.sh` implements all **six** checks (its header, lines 4–11: links, generated registry,
naming, the UI-reference check at check 4, id definitions, orphan ids), and check 4 already enforces the
UI reference graph. Every epic sheet and prompt already carries its UI-reference block (added with the
wiring change). RT117 verifies the graph is present and current; RT118 maintains and characterizes check
4. Every acceptance below is an obligation to verify, not a present result.

**Non-goals.**

- Do not rewrite the normative content of the ten UI docs: a control, copy key, state, geometry value
  or gap decision changes in the task that owns it (RE6/RE8/RE10), and RE11 updates the references in
  the same PR.
- Do not change `mockups/src/screens/control-spec.json`, `docs/ui-control-registry.json`,
  `docs/ui/UI-INVENTORY.md` or `docs/ui/ui-measurements.json`; they are generated or frozen.
- Do not add a workflow, a job, a required context, a trigger-level `paths:` filter, or a
  `continue-on-error`.
- Do not alter the semantics of checks 1–5 or relax any of them.
- Do not rename a UI document, a route slug or title, a test id, a copy key, or a control id; no source
  id is aliased.
- Do not reopen the residual decisions in `docs/ui/UI-GAP-REGISTER.md` §4 (`D-13`, `OPEN-1`, `PR-16`,
  `RE6-O4`, `RC-01`…`RC-08`); RE11 keeps their cross-links true and leaves the decision where it lives.
- No `BLOCKING:` is expected: every prerequisite in §2 is a repo state this epic can verify.

**Addendum.** None. `RT117`–`RT121` are the plan's original RE11 task set
(`docs/PROJECTPLAN.md` §4); no letter-suffixed task was added and no existing id was renumbered.

---

## 2 Prerequisites & entry criteria

**Entry conditions (all must be true before RT117 starts).**

1. **RE6 has exited** (`docs/PROJECTPLAN.md` §3 Phase 6): the nine routes and 120 registered controls
   exist as a generated registry, `docs/ui/UI-INVENTORY.md` is generated from
   `mockups/src/screens/control-spec.json`, and `docs/ui/README.md` is current. `RE11` declares
   `RE6` as a dependency (`docs/PROJECTPLAN.md` §2.2).
2. The ten UI documents exist at the paths in §2.1 and `node scripts/gen-ui-registry.mjs --check`
   exits 0 on the tree.
3. `node scripts/measure-mockups.mjs --check` exits 0 on the tree; the mockups build
   (`cd mockups && npm run typecheck && npm run build`) is green and `playwright-cli` is installed for
   the measuring harness (`scripts/measure-mockups.mjs` header).
4. `scripts/check-docs.sh` exists and exits 0 on the tree with its six checks; RT118 maintains and
   characterizes check 4 and does not rewrite it, and checks 1–3 and 5–6 are not surfaces it edits.
5. `docs/epic-task-sheets/` holds `RE1`–`RE10` and `docs/execution-prompts/` holds `RE1`–`RE10`; every
   file is on `main` and no other PR is editing the shared tables (`§2.3`, `§4.3`, `§6.8`,
   `docs/ui/README.md`).
6. **RT121 only:** `RE10` has exited (`docs/PROJECTPLAN.md` §3 Phase 10) and the 1.0 version-bump PR is
   merged or about to be. RT121 does not run before RE10's exit.
7. No unresolved UI-doc change is in flight: a document added, renamed or removed would invalidate the
   canonical ten and must land, with its reference updates, before RT117 starts.

**Scope guards (what this epic must not touch).**

- Do not edit the normative body of any file under `docs/ui/`; this epic edits index rows, concern
  tables and reference blocks.
- Do not edit `docs/source-inventory.md`, `docs/REQUIREMENTS.md`, `docs/PARITY.md`, `docs/UI-CONTRACT.md`,
  the source binary, or any artifact under `artifacts/`.
- Do not change `deny.toml`, the coverage floor, the `src/main.rs` exclusion, branch protection, or the
  required-context list.
- Do not add a check that duplicates an existing one; check 4 asserts references only.
- Do not invent an eleventh canonical document: R-92 freezes exactly the ten below.

### 2.1 UI contract references

The ten documents below are the frozen UI build contract (`R-92`; `docs/PROJECTPLAN.md` §2.3). Each
epic cites the subset it consumes; RE6 and RE11 cite all ten. The per-epic subset is the
`Referenced from` column in §2.3 and is not re-derived here. `docs/runbooks/mockups-to-mac-app.md` is
the process companion, cited by `docs/ui/README.md`, but it is **not** one of the ten frozen documents
and check 4 does not count it.

| Document | What it governs |
|---|---|
| `docs/ui/README.md` | the index and authority order, the document map, naming rules, the non-negotiable security posture, evidence labels, and the change process for the contract |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, owner, origin, default, states, visibility, enablement, action and copy key. Generated from the control spec; never hand-edited |
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores, what it must never write, and how a typed service error becomes copy |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints and announcements |
| `docs/ui/UI-DESIGN-SYSTEM.md` | colour, typography, spacing, radii, materials, the 34-icon SF Symbols map and motion |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with a stable key, its context and its plural rules |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy and display clamping; backed by `docs/ui/ui-measurements.json` |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting, and extensible localisation (English ships; the language picker appears when more than one localization is present) |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed gaps, their decisions, and the residual open items and residual control gaps in §4 |
| `docs/ui/UI-PLATFORM-SEAM.md` | the portable-versus-macOS-only seam row by row: what a Windows/Linux shell copies verbatim and what only the macOS shell implements |
| `docs/runbooks/mockups-to-mac-app.md` | the process for taking a frozen mockup set to a signed Mac app — process companion, outside the frozen ten |

---

## 3 Task breakdown

### RT117 — UI-contract trace matrix [DOC]

**Verify.** Confirm the whole UI reference graph is present and current against the canonical ten, and
correct only what has drifted:

- `docs/PROJECTPLAN.md` §2.3 — one row per canonical doc, with its purpose and its `Referenced from`
  set.
- `docs/ui/README.md` — the document map and the `Referenced by` table.
- `docs/ARCHITECTURE.md` §4.3 — the concern table (one row per canonical doc).
- `docs/DESIGN.md` §6.8 — the concern table (one row per canonical doc).
- Every epic: a `### 2.1 UI contract references` block in
  `docs/epic-task-sheets/RE<n>-*.md`, and a `### UI contract references` block under
  `## Read first (in order)` in `docs/execution-prompts/RE<n>-*.md`. The block is one table
  (`Document | Governs | Used for`) naming only canonical files; RE11's own pair already carries the
  full ten. The subset for each epic is the union of §2.3 rows whose `Referenced from` names that epic;
  every epic's subset is non-empty (README is referenced from RE1–RE11).

No new document, no new section number outside the `2.1` slot (no sheet has a `### 2.1` today), and no
restatement of purposes that already live in §2.3 — the blocks cite, they do not fork.

**Dev-steps.**

- **Red.** Run check 4 and walk every sheet and prompt against §2.3; record each dropped reference, stale
  row or non-canonical name found. The wiring change already landed the blocks, so a clean result is
  possible — but the walk is still run and recorded, because a pass with no walk is not evidence.
- **Green.** Correct only the drifted rows and blocks; rerun until check 4 is clean.
- **Refactor.** Re-read §2.3 as the single source: every other table lists the ten in the frozen order;
  every block lists only its subset; no duplicated count, date or purpose beyond what §2.3 owns.
- **Validate.** Run the §7 gate and record the check-4 output in the PR body.

**Acceptance.**

1. All ten canonical docs appear in `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`,
   `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8, in the frozen order.
2. Every epic RE1–RE11 has a non-empty UI-reference block in both its sheet and its prompt, and each
   block's subset equals the §2.3 union for that epic.
3. No block names a document outside the canonical ten, and no required table omits one of them.
4. The matrix is updated in the same PR as any UI-doc or control change; a UI change that leaves a
   block or table stale is a defect fixed before merge, not a separate change.
5. No new document file, no new id, and no change to the normative content of `docs/ui/`.

**RFR-trace.** `RFR-11` (primary); requirements `R-81`, `R-82`, `R-83`, `R-89`, `R-92`; matrix
`docs/PROJECTPLAN.md` §2.3.

**Agent.** `docs-writer`.

---

### RT118 — UI-doc reference check (maintenance) [INFRA]

**Verify and maintain.** Check 4 already ships in `scripts/check-docs.sh` (header line 9, the
`--- 4. UI design-doc references` block); this task keeps it correct and characterizes it rather than
adding it. It asserts, in this order:

1. **Existence** — each of the ten canonical files exists at its exact path under `docs/ui/`.
2. **Required references** — each canonical basename appears in `docs/ARCHITECTURE.md`,
   `docs/DESIGN.md`, `docs/PROJECTPLAN.md`, `docs/ui/README.md`, the RE6 sheet and the RE11 sheet.
3. **Epic blocks** — every `docs/epic-task-sheets/RE<n>-*.md` and
   `docs/execution-prompts/RE<n>-*.md` (excluding `00-README.md`) carries its UI-reference block, and
   every file name inside a block is one of the ten.
4. **Non-empty** — an empty canonical set, an empty block set, or an empty epic-file set is a failure
   (same rule as check 1's `link_count > 0`; a scan that saw nothing is not a pass).

The check emits a one-line diagnostic naming the file and the missing or unknown document, and exits 1.
It does not parse §2.3's prose ranges (`RE2–RE9`) — subset equality is verified in RT117, and no range
parser is invented. The header already carries six checks and the printed progress line names check 4;
both stay current.

**Dev-steps.**

- **Red.** Build fixture A and fixture B (§4) from a `git archive HEAD` copy and run them against the
  current script. Check 4 already exits 1 on each with its diagnostic — `an epic names a non-canonical
  UI doc` for A, `UI design docs are missing or unreferenced` for B — so the fixture `if (…) then`
  branches do not fire. Record both diagnostics; the characterization, not a fabricated red, is the
  evidence.
- **Green.** No behavioural change is expected. If the characterization exposes a gap against the four
  assertions above, fix it in `scripts/check-docs.sh`; both fixtures must then end with their asserted
  diagnostic and the conformant tree must still exit 0.
- **Refactor.** Confirm the canonical list is defined once — a Bash 3.2 array used by every assertion —
  so a rename is a one-line change; no duplicated list.
- **Validate.** `bash -n scripts/check-docs.sh`; the §7 gate; both fixtures with their asserted
  diagnostics.

**Acceptance.**

1. Check 4 exits 0 on the conformant tree and exits 1 on each of the two fixtures in §4 (an epic prompt
   naming a non-canonical UI doc; an epic prompt with every `docs/ui/` reference removed), and each
   diagnostic text is asserted.
2. Each failure names the offending file and the missing or unknown document; no failure is a bare
   `exit 1`.
3. Checks 1–3 and 5–6 keep their current semantics and messages; the header and progress output still
   say six checks and name check 4.
4. The check runs inside `bash scripts/check-docs.sh` with no new flag, workflow, job or required
   context.

**RFR-trace.** `RFR-11` (primary); requirement `R-92`; gate `docs/CI-AND-RELEASE.md` §4.1 step 10.

**Agent.** `shell-code-writer`.

---

### RT119 — Cross-doc conformance audit [TEST]

**Build.** Run the `plan-create` Phase 5 review loop over the architecture, design, plan, epics and UI
docs, then fix every survivor:

- **Finder:** `adversarial-reviewer` over disjoint surfaces — `docs/ARCHITECTURE.md`,
  `docs/DESIGN.md`, `docs/PROJECTPLAN.md`, the epic sheets/prompts, and the `docs/ui/` set.
- **Refuter:** `refuter` on every candidate, with the evidence that confirms or drops it.
- **Judge:** `judge` dispositions each survivor (edited / refuted / blocking / no-change with reason).
- **Completeness:** `completeness-critic` checks the reference graph, the id registers, the route and
  control counts, and that no doc claim is unproven.

Scope includes: the ten-doc reference graph and §2.3 versus the four tables; `R-81`–`R-89` and `R-92`
claims against the docs; the frozen route slugs and titles (route 04 is **"Browser bridge"**, `F-1`);
the 120-control count (26/11/9/19/16/7/8/11/13); the updated macOS 27.3 permission-flow content in
`docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md` and `docs/ui/UI-DATA-MAP.md` (OS-aware onboarding
copy, the service-selected guide variant and the service-returned pane, `RD-21`/`RD-22`), with the 120
control ids and `docs/ui-control-registry.json` unchanged; the `docs/ui/UI-GAP-REGISTER.md` §4
residual wording; and this sheet/prompt pair's 1:1 consistency. Append the round to
`docs/REVIEW-FINDINGS.md` with the surfaces, the commands run, every candidate and its disposition.

**Dev-steps.**

- **Red.** The first confirmed survivor is the red state; reproduce it with the command or reference
  walk that shows it.
- **Green.** Fix it in the owning document, in the same PR, through `docs-writer`.
- **Refactor.** Re-run the loop over the changed files; a new finding from a fix is fixed in the same
  PR, never parked.
- **Validate.** The loop ends with zero surviving findings; the record names every candidate and its
  disposition; the §7 gate is green.

**Acceptance.**

1. Zero surviving findings after the final loop; the record states the surfaces and commands run, not
   only a verdict.
2. Every candidate — survived, refuted or fixed — has a recorded disposition; no candidate is dropped
   without a reason.
3. Every fix lands in the same PR; no id is renumbered and no source id is aliased.
4. The record is committed in `docs/REVIEW-FINDINGS.md` as a dated round.
5. The audit confirms the updated macOS 27.3 permission-flow content in `docs/ui/UI-COPY-DECK.md`,
   `docs/ui/UI-BEHAVIOUR.md` and `docs/ui/UI-DATA-MAP.md` (`RD-21`/`RD-22`) and that the 120 control ids
   and `docs/ui-control-registry.json` remain unchanged.

**RFR-trace.** `RFR-11` (primary); requirements `R-81`, `R-82`, `R-83`, `R-89`, `R-92`.

**Agent.** `docs-writer` (fix pass). The review swarm is dispatched by the main session and is
read-only; it is not a writer.

---

### RT120 — Epic/index upkeep [DOC]

**Verify.** Confirm the pair and both indexes are present and current: the RE11 row in
`docs/epic-task-sheets/00-README.md` (sheet index and status board) and in
`docs/execution-prompts/00-README.md` (prompt index and sequencing), with phase `6–10 (continuous)`,
tasks `RT117`–`RT121`, dependency `RE6`, `RE10`, the status that matches this sheet, and the branch
`topic/re11-ui-contract-conformance`. Correct only what has drifted. Keep this sheet and its prompt 1:1 —
same tasks, same trace ids, same gate commands.

**Dev-steps.**

- **Red.** List every index row and every artifact file; find the pair with no row, the row with no
  file, and any row whose dependency, status or task range is stale.
- **Green.** Correct the two RE11 rows and the dependency line; correct the status board.
- **Refactor.** Re-read both tables in ascending order; confirm no row points at a missing file and no
  file lacks a row.
- **Validate.** Open the pair side by side; diff the task ids, trace ids and gate blocks.

**Acceptance.**

1. Sheet and prompt are 1:1: same five tasks, same trace ids, same validation gate.
2. The RE11 row exists in both indexes with the dependency and the task range.
3. No orphan index row and no unindexed artifact file.

**RFR-trace.** `RFR-11` (primary); requirement `R-92`; index shape
`~/.agents/skills/plan-create/references/epic-prompt-contract.md` §1–§2.

**Agent.** `docs-writer`.

---

### RT121 — 1.0 UI-contract lock (at RE10 exit) [DOC]

**Build.** Before the 1.0 cutover, on RE10's exit commit:

1. Re-run check 4, `node scripts/gen-ui-registry.mjs --check`, the mockups typecheck/build, and
   `node scripts/measure-mockups.mjs --check`.
2. Freeze the trace matrix: a dated line in `docs/PROJECTPLAN.md` §2.3 (and the matching note in
   `docs/ui/README.md`) recording the freeze date, the commit or tag, the ten-document count and the
   control count **as printed by** `node scripts/gen-ui-registry.mjs --check`. No count is restated
   from memory.
3. Update `README.md`, `STATUS.md` and `TODO.md` so every current-state UI count matches the generated
   registry and the frozen ten; historical counts stay labelled as historical.

**Dev-steps.**

- **Red.** Compare every stated control count and document count against the registry output and the
  §2.3 rows; list each mismatch.
- **Green.** Correct the counts and add the dated freeze line; rerun the four gates.
- **Refactor.** Confirm the date and count appear once, in §2.3, and are cited elsewhere rather than
  copied.
- **Validate.** All four §7 gates exit 0 on the lock commit; the lock commit is on `main` before the
  1.0 tag.

**Acceptance.**

1. The four gates in §7 exit 0 on the lock commit.
2. The matrix is dated and committed, with the freeze commit/tag named; the stated control count equals
   the generated registry's count.
3. No stale current-state count remains in `README.md`, `STATUS.md`, `TODO.md`,
   `docs/PROJECTPLAN.md` §2.3 or `docs/ui/README.md`.
4. The lock commit is on `main` before `v1.0.0`; no tag is moved or re-pushed.

**RFR-trace.** `RFR-11` (primary); requirement `R-92`; release ordering
`docs/CI-AND-RELEASE.md` §5.1.

**Agent.** `docs-writer`.

---

### Epic RFR-trace

| RFR | RE11 task(s) | Requirements | Evidence |
|---|---|---|---|
| `RFR-11` | RT117, RT118, RT119, RT120, RT121 | `R-81`, `R-82`, `R-83`, `R-89`, `R-92` | the ten-doc reference graph in §2.3 and the four tables; check 4 with its two fixtures; the RT119 round in `docs/REVIEW-FINDINGS.md`; the two index rows; the dated 1.0 matrix |

RE11 owns the **references and gates**, not the UI behaviour. `R-81`–`R-89` are implemented by RE6 and
audited by RE10; RE11 keeps the documents that specify them wired and gated, and does not mint a
second owner for any requirement.

---

## 4 TDD protocol

**Order.** RT117 → RT118 → RT119 → RT120 → RT121, strictly. RT117 verifies the blocks that check 4
asserts, and RT118 maintains and characterizes check 4 on a conformant tree; RT119 audits the result;
RT120 verifies the indexes; RT121 freezes it at 1.0. This epic is docs-and-gate work: the red state is a
failing check or a failing reference walk, never a new source test.

**Fixture sourcing.** The two check-4 fixtures are copies of the committed tree, built at run time with
`git archive HEAD | tar -x -C "$tmp"` after the phase commit; nothing is captured from the pin and no
duplicate tree is committed. The preflight `bash scripts/check-docs.sh` must exit 0 first. Each fixture
then applies one exact mutation to one epic prompt, runs the check, and asserts the diagnostic text —
a non-zero exit alone is not the proof.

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

Both fixtures are Bash 3.2-compatible and invent no flag and no committed path. They are the exact
proof that check 4 rejects a non-canonical UI doc and an epic prompt with its references removed; a
check that passes both is not accepted.

**Required negative/error matrix.**

| Check 4 assertion | Positive proof | Required negative proof | Task |
|---|---|---|---|
| Ten documents exist | the tree | a canonical file deleted from a temp copy → exit 1; reviewed by the walk, since neither fixture removes a document | RT118 |
| Ten referenced from the required files | the tree | one required file's reference removed from a temp copy → exit 1; reviewed by the walk | RT118 |
| Every epic sheet/prompt has a block | RE1–RE11 | Fixture B — every `docs/ui/` reference removed from the RE6 prompt → exit 1 with `UI design docs are missing or unreferenced` | RT117, RT118 |
| Only canonical names | RE1–RE11 | Fixture A — a non-canonical doc appended to the RE6 prompt → exit 1 with `an epic names a non-canonical UI doc` | RT118 |
| Non-empty input | the tree | the canonical list emptied in a temp copy → exit 1; reviewed by the walk | RT118 |

**Coverage.** This epic produces no coverage number: it adds no `.rs` or `.swift` file. The workspace
floor stays 90% line and 90% branch with non-zero raw counts, measured only by
`docs/CI-AND-RELEASE.md` §4.1 step 5, with `src/main.rs` the only exclusion. RE11 neither reads nor
changes that number, and it never claims a coverage result from a docs gate.

**Audit independence.** RT119 re-runs from a clean checkout over the committed files; the record quotes
the commands and the surfaces, not a memory of the review. A "zero findings" verdict with no recorded
inputs is an empty audit, not a pass.

---

## 5 CI updates

| Workflow | Job | Change this epic makes | Required context |
|---|---|---|---|
| `.github/workflows/ci.yml` | `docs` (job name `Docs gate`) | `bash scripts/check-docs.sh` at gate step 10 already carries check 4; no step is added and nothing is reordered | inside `Gate success` |
| `.github/workflows/ci.yml` | `ui-registry` (job name `UI registry`) | unchanged; gate step 11 `node scripts/gen-ui-registry.mjs --check` still proves the registry | inside `Gate success` |
| `.github/workflows/ci.yml` | `gate` (job name `Gate success`) | unchanged; it remains the only required context and the only aggregator | the required context |
| — (local) | — | `cd mockups && npm run typecheck && npm run build` and `node scripts/measure-mockups.mjs --check` stay local/epic gates (R-92; `docs/PROJECTPLAN.md` §2.3, Phase 6 Exit); no workflow job is added | not a required context |

No trigger-level `paths:`/`paths-ignore:`, no `continue-on-error`, no step-level `if:` on a gate step,
and no new workflow. A `docs` job that runs check 4 with an empty reference set is a failure, not a
pass.

---

## 6 Coding standards

**Files to read.** `~/.agents/standards/CODINGSTANDARDS-SHELL.md` (Bash 3.x),
`CODINGSTANDARDS-SIMPLELANG.md`, `CODINGSTANDARDS-COPYRIGHT.md`; the docs rules in
`docs/PROJECTPLAN.md` §5.6.

**Shell.** Bash 3.2 only (macOS `/bin/bash`): no `mapfile`, no `${var,,}`, no associative arrays, no
`grep -P`. `set -euo pipefail`; quote every expansion; use `mktemp -d` and remove it; write a one-line
diagnostic to stderr and exit 1. `bash -n scripts/check-docs.sh` must pass. No new external tool: the
check uses `grep`, `find`, `sort`, `awk` and `printf`, the commands the script already uses.

**Lint and unsafe.** No Rust or Swift file changes; the workspace lints, `forbid(unsafe_code)` and the
clippy/rustdoc `-D warnings` settings are untouched.

**Error types.** A check failure is a one-line message naming the file and the missing or unknown
document, followed by `exit 1`. There is no exit-0-with-nothing-checked path, and no failure is
swallowed.

**Async boundary.** Not applicable: no runtime code is added.

**Dependencies.** None added — no crate, no npm package, no new `node` module. The mockups build uses
the committed `mockups/package.json` pins. The rejected-crate list is unchanged and repeated in §1 of
the shared defaults.

**Clocks and crypto.** Not applicable to this epic's artifacts; the debug-tap and token rules are
RE10's and are not touched.

**Docs.** Relative links resolve (check 1); every cited id is defined once (check 5) and cited
elsewhere (check 6); a new id is never invented — RE11 adds none. Tables list ids and rows in ascending
order. Every path, flag and command in this sheet traces to the plan set or the repo; an unverified
detail is an `OPEN:` in §12, never a guess.

**Copyright.** Every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`; the RE11
pair carries `<!-- Copyright (c) 2026. All rights reserved. -->`.

---

## 7 Validation required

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

Then the two check-4 fixtures copied from §4 (fixture A: an epic prompt naming a non-canonical UI doc;
fixture B: an epic prompt with every `docs/ui/` reference removed). Each fixture block must end with the
asserted check-4 diagnostic; the fixture shell itself must exit 0.

`node scripts/measure-mockups.mjs --check` requires the built mockups and the host `playwright-cli`
tool (`scripts/measure-mockups.mjs` header; the same harness `scripts/capture-mockups.sh` uses). If the
tool is absent, record `OPEN: geometry-check-unavailable` in the PR body and do not claim the geometry
check as green. Do not invent measurements.

All five commands and both fixture blocks must exit 0.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `docs-writer` | RT117, RT119 (fix pass), RT120, RT121 |
| `shell-code-writer` | RT118 |
| `adversarial-reviewer` (finder), `refuter`, `judge`, `completeness-critic` | RT119 audit; read-only, dispatched by the main session |
| PR review fixes | the same owner role (`docs-writer` / `shell-code-writer`); no `pr-fix-*` writer exists for Markdown or shell and none is invented |

**Owner split.** `.md` → `docs-writer`; `scripts/check-docs.sh` → `shell-code-writer`; the RT119 review
swarm is read-only and the fixes land through `docs-writer`.

**Sequential-writer rule.** One writer at a time on a file; the docs files are serial across RT117 →
RT120 → RT121, and RT118 owns `scripts/check-docs.sh` exclusively. RT117 must land before RT118 (the
check asserts the blocks); RT118 before RT119 (the audit reads a conformant, gated tree); RT120 after
RT119 (the indexes cite the final task list). No two tasks write the same file in parallel.

---

## 9 PR & merge

- **Branch:** `topic/re11-ui-contract-conformance`, cut from `origin/main`.
- **One PR** carries RT117–RT120. Its body states: the task checklist with each `RTnn` and `RFR-11`;
  the §2.3 diff and the list of epic blocks verified, with each epic's subset and the §2.3 rows it comes
  from; the check-4 assertions and the two fixture runs with their diagnostics and exit codes; the RT119
  round and every disposition; the index rows verified; the `Gate success` run URL for the PR; and every
  `OPEN:` decision with its evidence.
  RT121's 1.0 lock cannot be in that PR because its entry is RE10 exit; it lands as a second, small PR
  cut from `main` at RE10 exit (OPEN-4), which is the documented exception to the one-PR default, not a
  second branch name.
- **Green policy:** the required context is exactly `Gate success`, green on this epic's own PR head with
  the branch up to date with `main`; the run URL is recorded in the PR body. No bypass, no admin merge,
  no skipped job.
- **Merge:** squash-merge, delete the branch after each PR. No commit is pushed to `main`; no tag is
  created by either PR. The 1.0 version bump and the `v1.0.0` tag are separate and belong to RE10
  (`docs/CI-AND-RELEASE.md` §4.4, §5.1).
- **Ownership:** the PR body is signed by the `docs-writer` owner for the doc set and by
  `shell-code-writer` for the check; a UI-doc content change is signed by its owning epic.

---

## 10 Deployment steps

RE11 deploys nothing; it changes documents and one local check, and no release artifact. The ordering
of repo artifacts against the 1.0 release is fixed:

1. RT117 and RT118 land together in the epic PR; check 4 is green on the tree and red on both
   fixtures. From that commit, every PR's `docs` job enforces the reference graph.
2. RT119's audit round and RT120's index rows land in the same PR before RE10 exits.
3. RE10 exits; the 1.0 version bump merges through its own PR (`docs/CI-AND-RELEASE.md` §4.4).
4. RT121 runs on that state as the second PR (OPEN-4): the four gates are re-run, the matrix is dated
   and frozen, and `README.md`/`STATUS.md`/`TODO.md` carry no stale current-state count.
5. Tag `v1.0.0` after the lock commit is on `main`; the release notes quote the dated matrix. No
   workflow, job or asset changes because of this epic.

A doc-gate change that is green on a branch but red on `main` is not merged; check 4 runs on every PR
and on the release commit.

---

## 11 Exit criteria

RE11 exits when, at RE10 exit / the 1.0 cutover:

1. `bash scripts/check-docs.sh` exits 0 on the tree and exits 1 on both §4 fixtures (an epic prompt
   naming a non-canonical UI doc; an epic prompt with every `docs/ui/` reference removed), each with its
   asserted diagnostic, and the header and progress output name six checks.
2. All ten canonical UI documents are referenced from `docs/PROJECTPLAN.md` §2.3,
   `docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8; every epic sheet and
   prompt carries a UI-reference block naming only canonical documents, and every epic's subset is
   non-empty.
3. The RT119 round is committed in `docs/REVIEW-FINDINGS.md` with zero surviving findings and a
   recorded disposition for every candidate, and it confirms the updated macOS 27.3 permission-flow
   content in `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md` and `docs/ui/UI-DATA-MAP.md`
   (`RD-21`/`RD-22`) with the 120 control ids and `docs/ui-control-registry.json` unchanged.
4. This sheet and its prompt are 1:1, and both index files carry the RE11 row with the `RE6`, `RE10`
   dependency.
5. The trace matrix is dated and frozen at the 1.0 lock, the stated control count matches the generated
   registry, and no current-state count in `README.md`, `STATUS.md`, `TODO.md`, §2.3 or
   `docs/ui/README.md` is stale; the lock commit is on `main` before `v1.0.0` and no tag is moved.
6. No `BLOCKING:` line is open, no new workflow/job/required context exists, no UI document, control
   id or route name was renamed, and no id was renumbered.
7. This epic's own PR is green under `Gate success` on its head commit, with the run URL recorded.

**Status at 2026-12-13: the wiring change has landed; the recurring verify/audit/lock work is not
started.** The UI-reference blocks, check 4, both index rows and the six-check header already exist in
the tree. RT117 verifies the graph is current, RT118 maintains and characterizes check 4, and RT119–RT121
remain open. Every acceptance above is an obligation to verify, not a present result.

---

## 12 Open questions & risks

### Open questions

- **OPEN: does the epic start at RE6 exit or after RE10 exit (OPEN-1)?** — `docs/PROJECTPLAN.md` §2.2
  declares `RE6`, `RE10`; §2.1 and §3 call RE11 continuous across Phase 6–10. — Options: (a) RT117–RT120
  start at RE6 exit and RT121 waits for RE10 exit; (b) the whole epic waits for RE10. — Evidence:
  `docs/PROJECTPLAN.md` §2.1 (Phase `6–10 (continuous)`), §2.2 (`Depends on: RE6, RE10`), §3 Phase 6–10.
  — Owner: the main session (dispatch); fallback: (a), because it honours the declared dependency at the
  task that needs it and does not serialise a continuous epic behind Phase 10.
- **OPEN: how does `docs/ui/README.md` satisfy its own "appears in docs/ui/README.md" assertion
  (OPEN-2)?** — The document map lists the nine docs and the runbook but not `README.md` itself. —
  Options: add a `README.md` row to the document map, or exempt README from the "appears in itself"
  clause. — Evidence: `docs/ui/README.md` document map (lines 38–49), `Referenced by` (lines 56–63),
  `R-92`. — Owner: `docs-writer`; fallback: add the row, so check 4 needs no exception list and R-92's
  "README plus the nine" reads literally.
- **OPEN: where does the check-4 negative fixture live (OPEN-3)?** — The plan names the fixture
  outcome, not its location. — Options: derive tree copies with `git archive HEAD` in `mktemp -d` (the
  §4 commands), or commit two fixture trees under `scripts/`. — Evidence: RT118 acceptance;
  `scripts/check-docs.sh`'s existing empty-input rule; the repo has no `scripts/fixtures/` directory. —
  Owner: `shell-code-writer`; fallback: the derived copy, so no duplicate tree is committed and the
  mutation stays one append or one `grep -v`.
- **OPEN: how does RT121 land under the one-PR-per-epic default when its entry is RE10 exit
  (OPEN-4)?** — The epic's other four tasks are live from Phase 6, but the lock must be a commit after
  RE10 exits, and `main` is PR-only. — Options: (a) one long-lived epic PR held open until RE10 exit;
  (b) the epic PR lands RT117–RT120 and RT121 lands as a second small PR cut from `main` at RE10 exit,
  on the same branch name. — Evidence: `docs/PROJECTPLAN.md` §4 RT121 ("at RE10 exit"),
  `docs/CI-AND-RELEASE.md` §4.5 (PR-only `main`). — Owner: the main session (dispatch); fallback: (b),
  because it keeps `main` PR-only and the lock commit after RE10; the exception is recorded in both PR
  bodies.

**Hand-off note (not a blocker).** The two index files (`docs/epic-task-sheets/00-README.md`,
`docs/execution-prompts/00-README.md`) carry the RE11 row landed with the wiring change. RT120 verifies
both rows are present and current rather than adding them.

**Residual UI decisions — cross-link only, none reopened here.** `docs/ui/UI-GAP-REGISTER.md` §4 owns
`D-13` (synthetic cursor and second detail window are v1 non-goals), `OPEN-1` (Safari's
Developer-features prerequisite cannot be detected), `PR-16` (Full Disk Access may not reach the
launch-agent child) and `RE6-O4` (the preview frame shape on the wire), plus the residual control gaps
`RC-01`…`RC-08`. RE11 keeps their cross-links true and decides none of them; a change to one is made in
the owning document, not here. The macOS 27.3 permission-flow follow-up in §4 is closed by
`RD-21`/`RD-22` with the 120 control ids and the generated registry unchanged; RE11 audits the
updated `UI-COPY-DECK.md`, `UI-BEHAVIOUR.md` and `UI-DATA-MAP.md` content and the recorded `Q15`
host-verification result from RE7 `RT71`, and re-decides neither.

### Blocking

None. No `BLOCKING:` line is open at plan time: every entry condition in §2 is a repo state this epic
can verify, and no external decision gates the work. If a prerequisite is false at execution, stop at
the last completed task, leave the branch green, and report the exact missing state — do not fabricate a
pass.

### Risks

- **A green check that checked nothing.** Mitigation: the non-empty assertions in RT118, the two
  negative fixtures, and a diagnostic that names the failing file.
- **The tables drift from §2.3.** Mitigation: §2.3 is the single source; the blocks cite names only;
  RT117's refactor pass re-reads every table against §2.3.
- **A stale current-state count survives to 1.0.** Mitigation: RT121 compares every stated count with
  the registry's printed output and the ten rows.
- **A cross-epic edit collides with another PR.** Mitigation: entry condition 5 freezes the shared
  tables; one writer per file; the epic lands as one PR.
- **A block over-fits prose and forks a fact.** Mitigation: the block is a table of names and concerns;
  a purpose or count lives once, in §2.3 or the UI doc.
- **`measure-mockups --check` is not in CI.** Mitigation: R-92 keeps it a local/epic gate; §7 runs it on
  every task and at the 1.0 lock; a missing harness is a red gate, never a skip.
- **The process runbook is mistaken for an eleventh canonical doc.** Mitigation: §2.1 marks it outside
  the frozen ten; check 4 asserts exactly ten.
- **An epic's subset becomes empty after a rename.** Mitigation: RT117's non-empty acceptance and check
  6's non-empty assertion fail the PR.
