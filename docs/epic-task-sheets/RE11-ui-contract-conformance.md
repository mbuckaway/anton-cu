# RE11 — UI contract conformance (Phase 6–10, continuous)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **2026-12-31 zero-FDA update (supersession note).** Owner approved the mockup changes and the
> zero-Full-Disk-Access Safari setup revision landed in the uncommitted working tree on
> `topic/permission-guide` (not merged, not released). Full Disk Access is removed from the product
> — no FDA probe, no `needs_fda`, no `full_disk_access` field; `cu-macos::webdriver` deleted;
> `mcp.safari.enable` removed (frozen admin ops **16 = 11 + 5**: `mcp.safari.get`/`set`/`check`);
> `webdriver_plist_denied` and `safari_restart_required` removed; `mcp.safari.check` is FDA-free
> and never reads the plist; Safari automation is user-enabled in Safari Settings with the
> Dashboard `safari-setup-dialog`, optional copy-only `/usr/bin/safaridriver --enable`, and the
> local Restart Safari dialog; screens 02/03/09 have no FDA row/control/note. Registry **9 screens,
> 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**;
> measurements 02 560×683, 03 card 430×293 / guide 430×366, 04 scroll 701, 09 560×695 fits.
> `RD-16` and `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place. **`PR-16`/`RT161`
> superseded/closed; `RT162` remains the one open owner-run Safari Settings checkbox verification;
> earlier UI review findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4
> Settings pane naming) remain open.** The 120-control and `PR-16`/`OPEN-1`/`PR-16`-open wording
> below is historical/superseded; this epic's historical audits keep their 1.0-lock counts as
> history. Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests;
> SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK;
> `measure-mockups --check` 22 measurements match. See `docs/REVIEW-FINDINGS.md` 2026-12-31
> (zero-FDA round).

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE11` — UI contract conformance | 6–10 (continuous; no dedicated phase — dispatched alongside RE6–RE10, `docs/PROJECTPLAN.md` §2.1, §3) | No milestone of its own; runs beside `M6`–`M10`, and the 1.0 lock lands on `M10` (`docs/PROJECTPLAN.md` §7.1) | S (4 active tasks: `RT117`, `RT119`, `RT120`, `RT121`; `RT118` removed 2026-12-21) | `docs-writer` (RT117, the RT119 fix pass, RT120, RT121); the RT119 review swarm (`adversarial-reviewer` / `refuter` / `judge` / `completeness-critic`) is dispatched by the main session, not a writer | DONE — PR #35 (squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch deleted) | `main` (branch deleted) | `docs/PROJECTPLAN.md` §2.1–§2.3, §4 RE11 (`RT117`–`RT121`), §5.1–§5.2, §5.6–§5.7, §6 (`PR-16`), §7.1, §7.3–§7.4; `docs/ARCHITECTURE.md` §4.3 (and RD-1, RD-3, RD-10, RD-15, RD-16, RD-20, RD-21, RD-22 in §1.1); `docs/DESIGN.md` §6.8, §11 (`Q7`, `Q11`, `Q12`, `Q15`); `docs/REQUIREMENTS.md` register integrity + `R-81`, `R-82`, `R-83`, `R-89`, `R-92`; `docs/CI-AND-RELEASE.md` §4.1 step 10, §4.2, §4.4–§4.5; `docs/PARITY.md` `RFR-11`; `docs/ui/README.md`; `docs/REVIEW-FINDINGS.md` |

**Shared defaults (restated in full; the executing agent applies these without reading the plan).**

- **Method:** strict TDD, tests first. This epic is docs work: the "test" is the failing reference walk
  against the canonical ten-doc list, recorded before the reference or document that makes it pass.
  No source test is invented for a document edit.
- **Writer:** `docs-writer` for every Markdown artifact. There is no `pr-fix-*` writer for Markdown;
  PR review fixes land through the same owner role and no new writer is invented. This epic has no
  shell code and no `shell-code-writer`. `.rs` → `tdd-rust-writer`, `.swift` → `tdd-swift-writer`,
  Pulumi → `python-pulumi-code-writer` remain the routing for any incidental code, but this epic adds
  none.
- **Coverage:** 90% line **and** 90% branch for the Rust workspace, with non-zero raw counts, never
  excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite.
  This epic adds no `.rs` or `.swift` file and changes no exclusion; the floors apply to the tree
  unchanged.
- **Oracle:** the pinned UI contract — `mockups/src/screens/control-spec.json` (schema `version: 2`,
  120 controls — 26/11/9/19/16/7/8/11/13 by route at the 1.0 lock; **137 controls** — 35/9/17/22/16/7/8/11/12 — and **319 copy keys** at the 2026-12-31 zero-FDA Safari setup revision: 9 screens; superseded 2027-01-01: **136 controls** — 35/9/17/22/16/7/8/**10**/12, the `choose-menu-bar-icon` chooser removed from route 08 — and **312 copy keys**) generated into `docs/ui-control-registry.json` and
  `docs/ui/UI-INVENTORY.md`, with `docs/ui/ui-measurements.json` for geometry; UI facts recovered from
  the pin are cited at `docs/source-inventory.md:490-500,711`. Never `main`, a branch, a date, or
  "latest".
- **Verification:** conformance is proven by a manual review walk against the canonical ten-doc list
  (§2.1, §4), not by a script. There is no automated docs check and no `scripts/check-docs.sh`. No
  parity fixture is authored or changed by this epic.
- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV = `[workspace.package] rust-version`;
  branch coverage on the pinned dated nightly `nightly-2026-12-01`; Swift/Xcode per
  `docs/CI-AND-RELEASE.md` §2.2. Node at the exact major/minor pinned in `ci.yml`
  (`docs/CI-AND-RELEASE.md` §2.2 — currently `OPEN: RE1`; do not invent a version). A floating channel
  is not a pin.
- **Panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic` in
  library code. Unchanged here.
- **Dependencies:** library first, exact pins, promote on first use. This epic adds no crate and no npm
  package. Rejected crates, repeated in full: any HTTP server crate, any telemetry/analytics/
  event-upload crate, any crate that opens a TCP or UDP listener, any async runtime, and any crate that
  would resolve to a browser-bridge relay or a playback engine (`RD-7`, `RD-10`).
- **Branch / PR / merge:** `topic/re11-ui-contract-conformance`; one PR for all four tasks (RT117,
  RT119, RT120, RT121) — the OPEN-4 one-PR disposition, resolved by owner decision 2026-12-26 (RE10 has
  exited and `main` is PR-only); squash-merge; delete the branch after the PR; the only required
  context is exactly `Gate success`; no commit to `main`.
- **Deferral:** not allowed; `BLOCKING:` instead.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in the
  same PR; ids append at the next free number and are never renumbered.

---

## 1 Objective & outcome

**Outcome.** The ten-document UI build contract stays wired to the plan instead of drifting beside it.
When RE11 exits, every canonical UI doc is referenced from the plan, the architecture, the design, the
UI epics and `docs/ui/README.md`; every epic sheet and execution prompt carries a relevance-scoped
UI-reference block that names only canonical documents; a manual review walk against the canonical
ten-doc list proves all of this on each task and at the 1.0 lock; a cross-doc conformance audit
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
| `docs/execution-prompts/RE1-…` … `RE10-…` | a `### UI contract (read first)` block under `## Read first (in order)` | `docs-writer` |
| `docs/epic-task-sheets/RE11-ui-contract-conformance.md`, `docs/execution-prompts/RE11-ui-contract-conformance.md` | this pair, kept 1:1 | `docs-writer` |
| `docs/REVIEW-FINDINGS.md` | the appended RT119 round | `docs-writer` |
| `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md` | the RE11 rows and dependency | `docs-writer` |
| `README.md`, `STATUS.md`, `TODO.md` | only the current-state UI counts at RT121 | `docs-writer` |

`scripts/check-docs.sh` and the CI `docs` job (`Docs gate`) were removed on 2026-12-21 (owner
decision); RE11 does not run, edit or restore them.

**Verified starting state (2026-12-21).** The ten UI documents exist at the paths named in §2.1. Every
epic sheet and prompt already carries its UI-reference block (added with the wiring change). On
2026-12-21 the owner removed the CI `docs` job (`Docs gate`) and `scripts/check-docs.sh`, never to run
again; there is no automated docs check and RT118 is removed. RT117 verifies the graph is present and
current by manual review walk against the canonical ten-doc list; RT119 audits it. Every acceptance
below is an obligation to verify, not a present result.

**Non-goals.**

- Do not rewrite the normative content of the ten UI docs: a control, copy key, state, geometry value
  or gap decision changes in the task that owns it (RE6/RE8/RE10), and RE11 updates the references in
  the same PR.
- Do not change `mockups/src/screens/control-spec.json`, `docs/ui-control-registry.json`,
  `docs/ui/UI-INVENTORY.md` or `docs/ui/ui-measurements.json`; they are generated or frozen.
- Do not add a workflow, a job, a required context, a trigger-level `paths:` filter, or a
  `continue-on-error`.
- Do not add or restore an automated docs check, the CI `docs` job or `scripts/check-docs.sh`.
- Do not rename a UI document, a route slug or title, a test id, a copy key, or a control id; no source
  id is aliased.
- Do not reopen the residual decisions in `docs/ui/UI-GAP-REGISTER.md` §4 (`UI-D-13`, `OPEN-1`, `PR-16`
  closed as superseded 2026-12-31, `RE6-O4`, `RC-01`…`RC-08`); RE11 keeps their cross-links true and leaves the decision where it lives.
- No `BLOCKING:` is expected: every prerequisite in §2 is a repo state this epic can verify.

**Addendum.** None. `RT117`–`RT121` are the plan's original RE11 task set (`docs/PROJECTPLAN.md` §4);
no letter-suffixed task was added and no existing id was renumbered. `RT118` was removed on
2026-12-21 (owner decision: the CI `docs` gate and `scripts/check-docs.sh` were removed, never to run
again), leaving four active tasks: `RT117`, `RT119`, `RT120`, `RT121`. The id `RT118` is not reused.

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
4. `docs/epic-task-sheets/` holds `RE1`–`RE10` and `docs/execution-prompts/` holds `RE1`–`RE10`; every
   file is on `main` and no other PR is editing the shared tables (`§2.3`, `§4.3`, `§6.8`,
   `docs/ui/README.md`).
5. **RT121 only:** `RE10` has exited (`docs/PROJECTPLAN.md` §3 Phase 10) and the 1.0 version-bump PR is
   merged or about to be. RT121 does not run before RE10's exit.
6. No unresolved UI-doc change is in flight: a document added, renamed or removed would invalidate the
   canonical ten and must land, with its reference updates, before RT117 starts.

**Scope guards (what this epic must not touch).**

- Do not edit the normative body of any file under `docs/ui/`; this epic edits index rows, concern
  tables and reference blocks.
- Do not edit the source binary or any artifact under `artifacts/`. (Scope amendment 2026-12-26, RT119:
  `docs/REQUIREMENTS.md` R-92 enumeration order and the source-inventory citations of `R-80`…`R-89` and
  the other active rows; `docs/PARITY.md` and `docs/source-inventory.md` citation-only edits; the
  `docs/UI-CONTRACT.md` / `docs/DESIGN.md` `UI-D-13` qualifier; stale-fact corrections in the RE6–RE10
  sheets and prompts and the `docs/spikes/20-…` reconciliation note. No control id, route, copy key,
  test id or frozen D-/RD-/R-/RT- id is renumbered or reused; see the `docs/PROJECTPLAN.md` §4
  change-control addendum 2026-12-26.)
- Do not change `deny.toml`, the coverage floor, the `src/main.rs` exclusion, branch protection, or the
  required-context list.
- Do not add an automated docs check, a workflow job or a script to assert references; conformance is
  verified by manual review walk.
- Do not invent an eleventh canonical document: R-92 freezes exactly the ten below.

### 2.1 UI contract references

The ten documents below are the frozen UI build contract (`R-92`; `docs/PROJECTPLAN.md` §2.3). Each
epic cites the subset it consumes; RE6 and RE11 cite all ten. The per-epic subset is the
`Referenced from` column in §2.3 and is not re-derived here.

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

`docs/runbooks/mockups-to-mac-app.md` is the process companion, cited by `docs/ui/README.md`, but it
is **not** one of the ten frozen documents and the review walk does not count it.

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
  `docs/epic-task-sheets/RE<n>-*.md`, and a `### UI contract (read first)` block under
  `## Read first (in order)` in `docs/execution-prompts/RE<n>-*.md`. The block is one table
  (`Document | Governs | Used for`) naming only canonical files; RE11's own pair already carries the
  full ten. The subset for each epic is the union of §2.3 rows whose `Referenced from` names that epic;
  every epic's subset is non-empty (for example `docs/ui/UI-DATA-MAP.md` and
  `docs/ui/UI-BEHAVIOUR.md` are referenced from RE2–RE11, while `docs/ui/README.md` is referenced
  only from ARCHITECTURE, DESIGN, PROJECTPLAN, RE1, RE6 and RE11).

No new document, no new section number outside the `2.1` slot (every RE1–RE11 sheet already carries
`### 2.1 UI contract references`), and no
restatement of purposes that already live in §2.3 — the blocks cite, they do not fork.

**Dev-steps.**

- **Red.** Walk every sheet, prompt and required table against §2.3 and the canonical ten-doc list;
  record each dropped reference, stale row or non-canonical name found. The wiring change already
  landed the blocks, so a clean result is possible — but the walk is still run and recorded, because a
  pass with no walk is not evidence.
- **Green.** Correct only the drifted rows and blocks; rerun the walk until it is clean.
- **Refactor.** Re-read §2.3 as the single source: every other table lists the ten in the frozen order;
  every block lists only its subset; no duplicated count, date or purpose beyond what §2.3 owns.
- **Validate.** Run the §7 gates and record the manual review walk result (files inspected, command or
  diff used) in the PR body.

**Acceptance.**

1. All ten canonical docs appear in `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`,
   `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8, in the frozen order.
2. Every epic RE1–RE11 has a non-empty UI-reference block in both its sheet and its prompt, and each
   block's subset equals the §2.3 union for that epic.
3. No block names a document outside the canonical ten, and no required table omits one of them.
4. The matrix is updated in the same PR as any UI-doc or control change; a UI change that leaves a
   block or table stale is a defect fixed before merge, not a separate change.
5. No new document file, no new id, and no change to the normative content of `docs/ui/`.
6. The manual review walk against the canonical ten-doc list is recorded in the PR body with the files
   inspected and the command or diff used.

**RFR-trace.** `RFR-11` (primary); requirements `R-81`, `R-82`, `R-83`, `R-89`, `R-92`; matrix
`docs/PROJECTPLAN.md` §2.3.

**Agent.** `docs-writer`.

---

### RT118 — UI-doc reference check (maintenance) [REMOVED]

**Removed 2026-12-21.** Owner decision: the CI `docs` job (`Docs gate`) and `scripts/check-docs.sh`
were removed, never to run again. RT118 (maintaining that script and its UI-reference check) is
obsolete; it is not executed, and its id is not reused. Automated checks are no longer part of RE11;
conformance is proven by manual review walk against the canonical ten-doc list (see RT117, RT119 and
§4).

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
  disposition; the manual review walk is clean and the §7 gates are green.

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
tasks `RT117`, `RT119`, `RT120`, `RT121` (`RT118` removed), dependency `RE6`, `RE10`, the status that
matches this sheet, and the branch `topic/re11-ui-contract-conformance`. Correct only what has
drifted. Keep this sheet and its prompt 1:1 — same tasks, same trace ids, same gate commands.

**Dev-steps.**

- **Red.** List every index row and every artifact file; find the pair with no row, the row with no
  file, and any row whose dependency, status or task range is stale.
- **Green.** Correct the two RE11 rows and the dependency line; correct the status board.
- **Refactor.** Re-read both tables in ascending order; confirm no row points at a missing file and no
  file lacks a row.
- **Validate.** Open the pair side by side; diff the task ids, trace ids and gate blocks.

**Acceptance.**

1. Sheet and prompt are 1:1: same four active tasks (`RT117`, `RT119`, `RT120`, `RT121`), same trace
   ids, same validation gate.
2. The RE11 row exists in both indexes with the dependency and the task range.
3. No orphan index row and no unindexed artifact file.

**RFR-trace.** `RFR-11` (primary); requirement `R-92`; index shape
`~/.agents/skills/plan-create/references/epic-prompt-contract.md` §1–§2.

**Agent.** `docs-writer`.

---

### RT121 — 1.0 UI-contract lock (at RE10 exit) [DOC]

**Build.** Before the 1.0 cutover, on RE10's exit commit:

1. Re-run `node scripts/gen-ui-registry.mjs --check`, the mockups typecheck/build, and
   `node scripts/measure-mockups.mjs --check`.
2. Freeze the trace matrix: a dated line in `docs/PROJECTPLAN.md` §2.3 (and the matching note in
   `docs/ui/README.md`) recording the freeze date, the commit or tag, the ten-document count and the
   control count **as printed by** `node scripts/gen-ui-registry.mjs --check`. No count is restated
   from memory.
3. Update `README.md`, `STATUS.md` and `TODO.md` so every current-state UI count matches the generated
   registry and the frozen ten; historical counts stay labelled as historical.

**Dev-steps.**

- **Red.** Compare every stated control count and document count against the registry output and the
  §2.3 rows; list each mismatch. Repeat the manual review walk against the canonical ten-doc list.
- **Green.** Correct the counts and add the dated freeze line; rerun the three gates and the walk.
- **Refactor.** Confirm the date and count appear once, in §2.3, and are cited elsewhere rather than
  copied.
- **Validate.** All three §7 gates exit 0 on the lock commit; the manual review walk is clean; the lock
  commit is on `main` before the 1.0 tag.

**Acceptance.**

1. The three gates in §7 exit 0 on the lock commit.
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
| `RFR-11` | RT117, RT119, RT120, RT121 | `R-81`, `R-82`, `R-83`, `R-89`, `R-92` | the ten-doc reference graph in §2.3 and the four tables; the manual review walk recorded in the PR body; the RT119 round in `docs/REVIEW-FINDINGS.md`; the two index rows; the dated 1.0 matrix |

RE11 owns the **references**, not the UI behaviour. `R-81`–`R-89` are implemented by RE6 and audited
by RE10; RE11 keeps the documents that specify them wired and verified, and does not mint a second
owner for any requirement.

---

## 4 TDD protocol

**Order.** RT117 → RT119 → RT120 → RT121, strictly. RT117 verifies the reference graph by manual
review walk against the canonical ten-doc list; RT119 audits the result; RT120 verifies the indexes;
RT121 freezes it at 1.0. This epic is docs work: the red state is a failing reference walk, never a
new source test or script.

**Manual review walk.** Conformance is verified by a manual review walk against the canonical ten-doc
list (§2.1), not by a script. There is no automated docs check. For each task the walk:

1. Reads `docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3 and
   `docs/DESIGN.md` §6.8 and confirms all ten canonical documents appear, in the frozen order.
2. Reads every RE1–RE11 epic sheet `### 2.1 UI contract references` block and every RE1–RE11 execution
   prompt `### UI contract (read first)` block, confirming each is non-empty, names only canonical
   documents, and equals the §2.3 union for that epic.
3. Records the files inspected, the command or diff used, and the result in the PR body; a verdict with
   no recorded inputs is not a pass.

The walk uses the frozen names in §2.1; a reference to `docs/runbooks/mockups-to-mac-app.md` is never
counted as one of the ten. No check script or committed duplicate tree is used.

**Coverage.** This epic produces no coverage number: it adds no `.rs` or `.swift` file. The workspace
floor stays 90% line and 90% branch with non-zero raw counts, measured only by
`docs/CI-AND-RELEASE.md` §4.1 step 5, with `src/main.rs` the only exclusion. RE11 neither reads nor
changes that number, and it never claims a coverage result from a docs review.

**Audit independence.** RT119 re-runs from a clean checkout over the committed files; the record quotes
the commands and the surfaces, not a memory of the review. A "zero findings" verdict with no recorded
inputs is an empty audit, not a pass.

---

## 5 CI updates

| Workflow | Job | Change this epic makes | Required context |
|---|---|---|---|
| `.github/workflows/ci.yml` | `ui-registry` (job name `UI registry`) | unchanged; runs on `macos-15`; gate step 10 `node scripts/gen-ui-registry.mjs --check` proves the registry | inside `Gate success` |
| `.github/workflows/ci.yml` | `gate` (job name `Gate success`) | unchanged; runs on `macos-15`; remains the only required context and the only aggregator | the required context |
| `.github/workflows/ci.yml` | `core-linux` | unchanged; optional/informational (`continue-on-error`, not a `needs:` of `gate`; its failure does not block) | not a required context |
| — (local) | — | `cd mockups && npm run typecheck && npm run build` and `node scripts/measure-mockups.mjs --check` stay local/epic gates (R-92; `docs/PROJECTPLAN.md` §2.3, Phase 6 Exit); no workflow job is added | not a required context |

RE11 changes no workflow. The `docs` job (`Docs gate`) and `scripts/check-docs.sh` were removed on
2026-12-21; the merge gate has no docs job and there is no automated docs check. No trigger-level
`paths:`/`paths-ignore:`, no step-level `if:` on a gate step, and no new workflow is added.

---

## 6 Coding standards

**Files to read.** `CODINGSTANDARDS-SIMPLELANG.md`, `CODINGSTANDARDS-COPYRIGHT.md`; the docs rules in
`docs/PROJECTPLAN.md` §5.6.

**Lint and unsafe.** No Rust or Swift file changes; the workspace lints, `forbid(unsafe_code)` and the
clippy/rustdoc `-D warnings` settings are untouched.

**Async boundary.** Not applicable: no runtime code is added.

**Dependencies.** None added — no crate, no npm package, no new `node` module. The mockups build uses
the committed `mockups/package.json` pins. The rejected-crate list is unchanged and repeated in §1 of
the shared defaults.

**Clocks and crypto.** Not applicable to this epic's artifacts; the debug-tap and token rules are
RE10's and are not touched.

**Docs.** Relative links resolve; every cited id is defined once and cited elsewhere; a new id is
never invented — RE11 adds none. Tables list ids and rows in ascending order. Every path, flag and
command in this sheet traces to the plan set or the repo; an unverified detail is an `OPEN:` in §12,
never a guess.

**Copyright.** Every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`; the RE11
pair carries `<!-- Copyright (c) 2026. All rights reserved. -->`.

---

## 7 Validation required

Run from the repository root. Every command must exit 0.

```sh
#!/bin/sh
set -eu

# 1: merge-gate step 10 (docs/CI-AND-RELEASE.md §4.1)
node scripts/gen-ui-registry.mjs --check

# 2-3: local/epic gates (R-92 keeps the geometry check out of the merge gate)
(cd mockups && npm run typecheck && npm run build)
node scripts/measure-mockups.mjs --check
```

Then the manual review walk against the canonical ten-doc list (§4): read `docs/PROJECTPLAN.md` §2.3,
`docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3, `docs/DESIGN.md` §6.8, and every RE1–RE11 sheet and
prompt UI-reference block; confirm all ten appear in the four tables in the frozen order, every block
is non-empty and names only canonical documents, and each epic's subset equals the §2.3 union. Record
the files inspected, the command or diff used, and the result in the PR body; a verdict with no
recorded inputs is not a pass.

`node scripts/measure-mockups.mjs --check` requires the built mockups and the host `playwright-cli`
tool (`scripts/measure-mockups.mjs` header; the same harness `scripts/capture-mockups.sh` uses). If the
tool is absent, record `OPEN: geometry-check-unavailable` in the PR body and do not claim the geometry
check as green. Do not invent measurements.

All three commands must exit 0 and the manual review walk must be clean.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `docs-writer` | RT117, RT119 (fix pass), RT120, RT121 |
| `adversarial-reviewer` (finder), `refuter`, `judge`, `completeness-critic` | RT119 audit; read-only, dispatched by the main session |
| PR review fixes | the same owner role (`docs-writer`); no `pr-fix-*` writer exists for Markdown and none is invented |

**Owner split.** `.md` → `docs-writer`; this epic has no shell code. The RT119 review swarm is read-only
and the fixes land through `docs-writer`.

**Sequential-writer rule.** One writer at a time on a file; the docs files are serial across RT117 →
RT119 → RT120 → RT121. RT117 must land before RT119 (the audit reads a conformant tree); RT119 before
RT120 (the indexes cite the final task list); RT121 at RE10 exit. No two tasks write the same file in
parallel.

---

## 9 PR & merge

- **Branch:** `topic/re11-ui-contract-conformance`, cut from `origin/main`.
- **One PR** carries RT117, RT119, RT120 and RT121 — the OPEN-4 one-PR disposition resolved by owner
  decision 2026-12-26 (option (a); RE10 has exited and the RT121 lock rides the same PR). Its body
  states: the task checklist with each `RTnn` and `RFR-11`; the §2.3 diff and the list of epic blocks
  verified, with each epic's subset and the §2.3 rows it comes from; the manual review walk record
  against the canonical ten-doc list (files inspected, command or diff used); the RT119 round and
  every disposition; the index rows verified; the dated 1.0 matrix and the registry count; the
  `Gate success` run URL for the PR; and every `OPEN:` decision with its evidence.
- **Green policy:** the required context is exactly `Gate success`, green on this epic's own PR head with
  the branch up to date with `main`; the run URL is recorded in the PR body. No bypass, no admin merge,
  no skipped job.
- **Merge:** squash-merge, delete the branch after the PR. No commit is pushed to `main`; no tag is
  created by the PR. RE10 is DONE; the 1.0 version bump is a separate post-RE10 PR
  (`docs/CI-AND-RELEASE.md` §4.4, `docs/PROJECTPLAN.md:274`) and the `v1.0.0` tag is cut only against
  the merged bump on `origin/main` (`docs/CI-AND-RELEASE.md` §5.1); root `Cargo.toml:13` is still
  `0.1.0`.
- **Ownership:** the PR body is signed by the `docs-writer` owner for the doc set; a UI-doc content
  change is signed by its owning epic.

---

## 10 Deployment steps

RE11 deploys nothing; it changes documents only, and no release artifact. The ordering of repo
artifacts against the 1.0 release is fixed:

1. RT117's reference-graph corrections land first in the RE11 PR; the manual review walk against the
   canonical ten-doc list is clean. From that commit, the reference graph is verified by manual walk
   on each task and at the 1.0 lock.
2. RT119's audit round and RT120's index rows land in the same PR.
3. RT121's dated freeze line lands in the same PR (OPEN-4 one-PR disposition, owner decision
   2026-12-26; RE10 has already exited and merged as PR #33 `e6e56aa`): the three gates are re-run,
   the manual review walk is repeated, the matrix is dated and frozen, and
   `README.md`/`STATUS.md`/`TODO.md` carry no stale current-state count.
4. The RE11 PR merges (squash-merge); the 1.0 version bump follows as its own separate PR
   (`docs/CI-AND-RELEASE.md` §4.4; root `Cargo.toml` is still `0.1.0` at the RE10 merge).
5. Tag `v1.0.0` after the bump merge on `main`; the release notes quote the dated matrix. No
   workflow, job or asset changes because of this epic.

A reference walk that is clean on a branch but stale on `main` is not merged; the walk is recorded in
the PR body and re-run at the 1.0 lock.

---

## 11 Exit criteria

RE11 exits when, at RE10 exit / the 1.0 cutover:

1. All ten canonical UI documents are referenced from `docs/PROJECTPLAN.md` §2.3,
   `docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3 and `docs/DESIGN.md` §6.8; every epic sheet and
   prompt carries a UI-reference block naming only canonical documents, and every epic's subset is
   non-empty; the manual review walk against the canonical ten-doc list is clean and recorded in the PR
   body.
2. The RT119 round is committed in `docs/REVIEW-FINDINGS.md` with zero surviving findings and a
   recorded disposition for every candidate, and it confirms the updated macOS 27.3 permission-flow
   content in `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-BEHAVIOUR.md` and `docs/ui/UI-DATA-MAP.md`
   (`RD-21`/`RD-22`) with the 120 control ids and `docs/ui-control-registry.json` unchanged.
3. This sheet and its prompt are 1:1, and both index files carry the RE11 row with the `RE6`, `RE10`
   dependency.
4. The trace matrix is dated and frozen at the 1.0 lock, the stated control count matches the generated
   registry, and no current-state count in `README.md`, `STATUS.md`, `TODO.md`, §2.3 or
   `docs/ui/README.md` is stale; the lock commit is on `main` before `v1.0.0` and no tag is moved.
5. No `BLOCKING:` line is open, no new workflow/job/required context exists, no UI document, control
   id or route name was renamed, and no id was renumbered.
6. This epic's own PR is green under `Gate success` on its head commit, with the run URL recorded.
   **Evidence (2026-12-28):** PR #35 squash-merged to `main` as `240b4ab` on 2026-12-26; PR-head CI
   run `52054322360` is `Gate success` green. The post-merge `main` run `52055812800` on `240b4ab`
   was red on the ShellKit `FakeRuntimeServer` fd-reuse race, owned and fixed by RE12 `RT149` (PR #36,
   squash `86cb91e`, 2026-12-27); its post-merge `main` run `52124309141` is green, and a later run
   `52168596690` on `90be0fc` is green.

**Status at 2026-12-21 (SUPERSEDED 2026-12-26 — see the dated status below): the wiring change has
landed; RT118 is removed; the recurring verify/audit/lock work is not started.** The UI-reference
blocks and both index rows already exist in the tree. On 2026-12-21 the owner removed the CI `docs`
job (`Docs gate`) and `scripts/check-docs.sh`, never to run again; RT118 is obsolete and RE11 has four
active tasks (`RT117`, `RT119`, `RT120`, `RT121`). RT117 verifies the graph is current by manual review
walk against the canonical ten-doc list, and RT119–RT121 remain open. Every acceptance above is an
obligation to verify, not a present result.

**Status at 2026-12-26: DONE — merged via PR #35 (squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch topic/re11-ui-contract-conformance deleted).** RT117, RT119, RT120 and RT121 landed and merged; the dated freeze line is in docs/PROJECTPLAN.md §2.3; next is the separate 1.0 version-bump PR and the v1.0.0 tag. The post-merge `main` run `52055812800` on `240b4ab` was red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by RE12 `RT149` (PR #36, squash `86cb91e`, green `main` run `52124309141`); superseded 2026-12-27 by the RE12/RE13 completion plan.

---

## 12 Open questions & risks

### Open questions

- **OPEN: does the epic start at RE6 exit or after RE10 exit (OPEN-1)?** — `docs/PROJECTPLAN.md` §2.2
  declares `RE6`, `RE10`; §2.1 and §3 call RE11 continuous across Phase 6–10. — Options: (a) RT117,
  RT119 and RT120 start at RE6 exit and RT121 waits for RE10 exit; (b) the whole epic waits for RE10. —
  Evidence: `docs/PROJECTPLAN.md` §2.1 (Phase `6–10 (continuous)`), §2.2 (`Depends on: RE6, RE10`),
  §3 Phase 6–10. — Owner: the main session (dispatch); fallback: (a), because it honours the declared
  dependency at the task that needs it and does not serialise a continuous epic behind Phase 10.
- **OPEN: how does `docs/ui/README.md` satisfy its own "appears in docs/ui/README.md" assertion
  (OPEN-2)? — Resolved by its fallback.** — The document map now carries a `README.md` row
  (`docs/ui/README.md:40`), and the runbook note sits below the table (`docs/ui/README.md:51`). —
  Evidence: `docs/ui/README.md` document map (lines 38–49), `README.md` row (line 40), runbook note
  (line 51), `Referenced by` (lines 58–65), `R-92`. — Owner: `docs-writer`; fallback: add the row, so
  the manual review walk needs no exception list and R-92's "README plus the nine" reads literally.
- **OPEN-3 (retired 2026-12-21).** — Retired with RT118; the question is moot and the id is kept to
  avoid renumbering OPEN-4.
- **OPEN: how does RT121 land under the one-PR-per-epic default when its entry is RE10 exit
  (OPEN-4)? — Resolved 2026-12-26 by option (a), owner decision: one PR carries RT117–RT121.** — The
  epic's other three tasks are live from Phase 6, but the lock must be a commit after RE10 exits, and
  `main` is PR-only. — Options: (a) one long-lived epic PR held open until RE10 exit; (b) the epic PR
  lands RT117, RT119 and RT120 and RT121 lands as a second small PR cut from `main` at RE10 exit, on
  the same branch name. — Evidence: `docs/PROJECTPLAN.md` §4 RT121 ("at RE10 exit"),
  `docs/CI-AND-RELEASE.md` §4.5 (PR-only `main`). — Owner: the main session (dispatch), decided
  2026-12-26; the historical fallback was (b), because it keeps `main` PR-only and the lock commit
  after RE10. Now that RE10 has exited, option (a) is taken: one PR carries RT117, RT119, RT120 and
  RT121 (the OPEN-4 one-PR disposition, recorded in the `docs/PROJECTPLAN.md` change-control addendum
  2026-12-26).

**Hand-off note (not a blocker).** The two index files (`docs/epic-task-sheets/00-README.md`,
`docs/execution-prompts/00-README.md`) carry the RE11 row landed with the wiring change. RT120 verifies
both rows are present and current rather than adding them.

**Residual UI decisions — cross-link only, none reopened here.** `docs/ui/UI-GAP-REGISTER.md` §4 owns
`UI-D-13` (synthetic cursor and second detail window are v1 non-goals), `OPEN-1` (Safari's
Developer-features prerequisite cannot be detected), `PR-16` (Full Disk Access may not reach the
launch-agent child) and `RE6-O4` (what feeds the browser route: the bridge-status source while the
bridge is excluded), plus the residual control gaps
`RC-01`…`RC-08`. RE11 keeps their cross-links true and decides none of them; a change to one is made in
the owning document, not here. The macOS 27.3 permission-flow follow-up in §4 is closed by
`RD-21`/`RD-22` with the 120 control ids and the generated registry unchanged; RE11 audits the
updated `UI-COPY-DECK.md`, `UI-BEHAVIOUR.md` and `UI-DATA-MAP.md` content and the recorded `Q15`
host-verification result from RE7 `RT71`, and re-decides neither. Superseded 2026-12-28: `RE6-O4` is
closed by RE12 `RT166` under fallback (a); `RC-05` and `RC-06` are resolved by `RT164`/`RT165`
(the 121st control `quit` and the persisted HUD origin); `OPEN-1` and `PR-16` remain PENDING
owner-run (`RT162`/`RT161`) with procedures in `docs/runbooks/safari-automation.md`. Superseded
2026-12-31: `PR-16` is closed as superseded by the zero-FDA Safari setup design and `RT161` is
superseded; `OPEN-1` remains copy-only inside `safari-automation-steps` / `safari-setup-steps`
with `RT162` the one open owner-run Safari Settings checkbox verification; registry **137 controls
/ 319 keys** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12); earlier UI review
findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane naming)
remain open and are not reopened here.

### Blocking

None. No `BLOCKING:` line is open at plan time: every entry condition in §2 is a repo state this epic
can verify, and no external decision gates the work. If a prerequisite is false at execution, stop at
the last completed task, leave the branch green, and report the exact missing state — do not fabricate a
pass.

### Risks

- **A clean walk that checked nothing.** Mitigation: the walk records every required table and every
  epic sheet/prompt it inspected against the canonical ten-doc list, with the command or diff used; a
  verdict with no recorded inputs is not a pass, and a dropped reference is fixed before merge.
- **The tables drift from §2.3.** Mitigation: §2.3 is the single source; the blocks cite names only;
  RT117's refactor pass re-reads every table against §2.3.
- **A stale current-state count survives to 1.0.** Mitigation: RT121 compares every stated count with
  the registry's printed output and the ten rows.
- **A cross-epic edit collides with another PR.** Mitigation: entry condition 4 freezes the shared
  tables; one writer per file; the epic lands as one PR.
- **A block over-fits prose and forks a fact.** Mitigation: the block is a table of names and concerns;
  a purpose or count lives once, in §2.3 or the UI doc.
- **`measure-mockups --check` is not in CI.** Mitigation: R-92 keeps it a local/epic gate; §7 runs it on
  every task and at the 1.0 lock; a missing harness is a red gate, never a skip.
- **The process runbook is mistaken for an eleventh canonical doc.** Mitigation: §2.1 marks it outside
  the frozen ten; the review walk checks exactly ten.
- **An epic's subset becomes empty after a rename.** Mitigation: RT117's non-empty acceptance fails the
  PR.
