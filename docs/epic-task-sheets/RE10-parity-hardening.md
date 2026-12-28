# RE10 — Parity closure and 1.0 hardening (Phase 10)

| Item | Value |
|---|---|
| Epic | `RE10` — Parity closure and 1.0 hardening |
| Phase(s) | Phase 10 (`docs/PROJECTPLAN.md` §3 "Phase 10 — Parity closure and 1.0") |
| Milestone | `M10` (`docs/PROJECTPLAN.md` §7.1) |
| Size | L (24 tasks: `RT97`–`RT106` plus appended `RT134`–`RT147`; epic register §2.1; `M10` is sized M in §7.1 — the epic carries the schedule buffer) |
| Owner role(s) | `tech-lead-program` (phase owner); with `tech-lead-security` (RT98, RT102), `tech-lead-release` (RT104, RT105), `tech-lead-core` (RT99–RT103) |
| Status | **DONE (2026-12-24) — merged via PR #33 (squash `e6e56aa`; branch `topic/re10-parity-hardening` deleted).** RT97–RT106 and appended RT134–RT147 (14 tasks) are implemented and landed; RT99–RT103 audit reports `docs/spikes/19`–`23` are committed; RT105 rehearsal `docs/spikes/24-rollback-rehearsal.md` is **PASS**; `docs/PARITY.md` §Gate summary is 177 rows — **144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`**; 57 fixtures; local gate on 2026-12-24: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests; PR head `41398ce`, PR-head CI run `51523835574` `Gate success` green. |
| Topic branch | `main` (branch `topic/re10-parity-hardening` deleted) |
| Plan refs | `docs/PROJECTPLAN.md` §1.1, §2.1–§2.2, §3 Phase 10, §4 RE10 (RT97–RT106, RT134–RT147), §5.1–§5.9, §6, §7.1, §7.3, §7.4; `docs/ARCHITECTURE.md` §1.1; `docs/DESIGN.md` §3.5, §9; `docs/PARITY.md` §Gate summary, §Divergences, §Unverified register, §Blocking, §Capture and promotion, §ID integrity; `docs/CI-AND-RELEASE.md` §1, §4, §5.8–§5.10, §8–§11; `docs/REVIEW-FINDINGS.md` |

**Shared defaults (restated in full; the executing agent applies these without reading the plan).**

- **Method:** strict TDD, tests first. Every code task is Red → Green → Refactor → validate; the named failing test is committed before the implementation.
- **Writer:** `tdd-rust-writer` for every Rust task; `tdd-swift-writer` for Swift; `shell-code-writer` for shell; `config-writer` for `.toml`/`.yml`/`.json`; `docs-writer` for documents. PR fixes by `pr-fix-rust-writer` / `pr-fix-swift-writer`.
- **Coverage:** 90% line **and** 90% branch for the Rust workspace, with non-zero raw counts, never excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite. The Swift shell carries no percentage floor: the route snapshot suite is its measure, the ~3,000-line budget is a design goal tracked in review (not a gate), and the Rust floor does not apply to it (`docs/PROJECTPLAN.md` §5.1).
- **Oracle:** the pinned KimiCU 0.7.10 binary (SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`) and the four committed artifacts under `artifacts/`. Never `main`, a branch, a date, or "latest".
- **Fixtures:** captured from the pin, committed under `fixtures/kimicu-0.7.10/<area>/`, hashed in `fixtures/kimicu-0.7.10/manifest.json`, compared with snapshots or exact asserts.
- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV = `[workspace.package] rust-version` (edition-2024 floor 1.85); branch coverage on the pinned dated nightly `nightly-2026-12-01` with `llvm-tools-preview`; Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2. A floating channel is not a pin.
- **Panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic` in library code; typed errors only.
- **Dependencies:** library first, exact pins, promote on first use; the rejected list is repeated in §6.
- **Branch / PR / merge:** `topic/re10-parity-hardening`; one PR per epic; squash-merge; delete the branch; the required context is exactly `Gate success`; no commit to `main`.
- **Deferral:** not allowed; `BLOCKING:` instead.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in the same PR; ids append at the next free number and are never renumbered.

---

## 1 Objective & outcome

**Outcome.** RE10 closes the product-level cutover gate. When it exits, `docs/PARITY.md`'s ten-matrix
summary reads **0 `mismatch` and 0 `unverified`** over the 177 rows, every `fixed` row carries an
`RD-n`, a `D-nn` entry and a regression test, every active requirement (`R-01`…`R-121` plus
`R-108A`; 110 active; `R-47`/`R-76` excluded by design) is cited by at least one green gate test,
`debug_tap` ships release-gated behind a recorded decision, the remaining
blocking divergences are decided, the rollback/coexistence rehearsal is recorded on the golden host
(adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per
`RD-27`, `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14,
network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted
and remain host-preparation/RT06 items; macOS 14 deployment floor), and the 1.0 cutover
record describes only shipped facts.

**Artifacts this epic owns.**

- `crates/cu-service/src/handlers/` — the `debug_tap` handler module (one module per tool,
  `docs/DESIGN.md` §3.2), registered through `crates/cu-core/src/catalog.rs`.
- `crates/cu-macos/src/input.rs` — the pid-scoped tap for `debug_tap` (the delivery module named in
  `docs/DESIGN.md` §3.2).
- `docs/ARCHITECTURE.md` §1.1 — RD-17 (B-8), RD-18 (B-1) and RD-19 (B-5/D-22) are registered
  (2026-12-14), RD-20 to RD-22 are registered for the golden host and macOS 27.3 permissions, and
  RD-23 (D-23) records typed render errors; RE10 registers RD-27 (golden-host drift), RD-28
  (single-lease mutual exclusion) and RD-29…RD-33 (input seams); appended, never renumbered.
- `docs/PARITY.md` §Gate summary, §Divergences, §Unverified register, §Blocking — row flips,
  `D-nn` entries, retirement status, blocker decisions.
- `fixtures/kimicu-0.7.10/input/debug-tap-availability.json` — created by RT08 in Phase 0, read by
  RT97; `in18` is `fixed` (D-22) and U-34 is retired; RE10 captures the eight missing `tools`/
  `result`/`input` fixtures (final count 57, hashed in `manifest.json`).
- Audit and rehearsal records under `docs/spikes/` (the `NN-<slug>.md` convention established by
  `docs/spikes/00-README.md`; the exact file names are an `OPEN:` in §12).
- `.github/workflows/ci.yml` — pin resolution and the unsigned-override assertion only; no new job,
  no new required context.
- `README.md`, `STATUS.md`, the release notes and the cutover record.

**Non-goals (explicit).**

- No new tool: the 21 tool names and 2 pseudo-tools are frozen (`R-20`); `debug_tap` is already the
  18th, and this epic only gates it.
- No playback engine (`docs/source-inventory.md` Gap 62), no browser bridge (`RD-10`), no telemetry,
  no TCP/listener, no state migration (`R-108`).
- No source change: the pinned binary is read-only evidence. Capture is a read-only probe,
  re-disassembly or mockup render (`docs/PARITY.md` §Capture and promotion).
- No re-opening the resolved divergences B-3 (`RD-12`/D-19), B-11 (`RD-13`/D-20,
  `RD-14`/D-21) or the retired rows U-07, U-10, U-17, U-43, U-44, U-45, U-47, U-49.
- No id renumbering, no task splitting or merging. At the original revision RE10 was `RT97`–`RT106`;
  under the 2026-12-24 change-control addendum (append-only) `RT134`–`RT147` (14 tasks) were appended
  for the RE9 audit findings #1–#32, completeness item C1 and the RE10 completeness pass. No existing
  id was renumbered and no task is letter-suffixed.

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE10's UI/update audit (RT103) reads these six documents; each is the authority for the clause named.

- `docs/ui/UI-INVENTORY.md` — controls, roles, states and frozen ids; the registry RT103 audits against.
- `docs/ui/UI-GEOMETRY.md` — panel/HUD/preview geometry and route heights; the measurements `U-46` asserts.
- `docs/ui/UI-DATA-MAP.md` — service operation ↔ shell state mapping; what the shell derives from each op.
- `docs/ui/UI-BEHAVIOUR.md` — focus, keyboard and VoiceOver behaviour; the interaction contract the audit preserves.
- `docs/ui/UI-COPY-DECK.md` — user-visible copy and error strings; the text the audit may not silently change.
- `docs/ui/UI-GAP-REGISTER.md` — open UI decisions and residuals; where a residual audit finding is recorded.

The ten `docs/ui/` documents are owned by the epics that authored them (RE6/RE8/RE10 and their
siblings); RE11 owns the **references** only and must not rewrite the ten UI docs. RE11 verifies by
review that every epic cites its relevant UI docs; there is no automated docs gate (removed
2026-12-21).

**Entry conditions (all must be true).**

1. Phases 1–9 Exit gates pass (`docs/PROJECTPLAN.md` §3); `Gate success` is green on `main` and
   `main` equals `origin/main`.
2. Every row named `unverified` at plan time has been closed by its phase suite: the 42-row plan-stage
   count in `docs/PARITY.md` §Gate summary has reached 0, and no row was flipped without a gate test in
   the same PR (`§Capture and promotion` step 5).
3. B-10 is already closed by this plan's close-out commit (Phase 8), which precedes RE1 — RE10
   does not close it: the plan document set and the fixture tree are committed, `git status --short`
   shows neither as untracked, `fixtures/kimicu-0.7.10/manifest.json` exists, and
   `bash scripts/fixtures-verify.sh` passes offline from a clean checkout.
4. B-7 is closed by RT01/RT02: `fixtures/kimicu-0.7.10/ax/depth-bound.json` (U-20) and
   `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (U-22) exist and are cited by the matrix.
5. B-8 is resolved by RD-17 and the three fixtures were captured 2026-12-14:
   `fixtures/kimicu-0.7.10/recording/` holds `disposition-map.json`, `redactor.json` and
   `secure-input.json`; `U-39`/`U-41`/`U-42` close with the RE8 tests. If any of the three is absent,
   this epic stops with the `BLOCKING:` line in §12.
6. `SIGN-1` in `docs/CI-AND-RELEASE.md` §11 is resolved before RT105: the six signing secrets and
   both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`)
   exist (the combined `.p12` carries both Developer ID Application and Developer ID Installer
   certificate+key), and `packaging/check-signing.sh` passes on the release host.
7. The golden host is reachable (adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host now
   runs macOS 27.4 build 26D5036g per `RD-27`, `docs/spikes/25-golden-host-drift.md`) with the
   recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on,
   daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain
   host-preparation/RT06 items), and macOS 14 as the deployment floor
   (`docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`). On macOS 27.3 and later the
   app-control grant is the per-app Choose App path under Privacy and Security -> System and App
   Protection Override (`RD-21`, `RD-22`; the broad bypass override is never instructed or relied on),
   and grants follow the LaunchServices-launched signed bundle, not a shell child attributed to its
   responsible parent. The default `macos-15` gate uses the platform seam, `test-platform` fake and
   committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness,
   `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX
   conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job;
   `tcc-integration` is a planned self-hosted lane on `anton-tcc-arm64`, release-blocking and never
   a merge gate (`docs/CI-AND-RELEASE.md` §2.1). **Superseded (RT163, 2026-12-28):** the
   `tcc-integration` lane now exists in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the
   self-hosted runner `markmacmini-2` (registered and online since 2026-12-27; labels `self-hosted,
   macOS, ARM64, anton-tcc-arm64`); first green `main` run CI `52227710399` (head `edfed53`);
   `O-13` and `OPEN-7` are closed; the lane remains non-PR and never a merge gate.
8. Every `fixed` row recorded through Phase 9 cites an RD and a `D-nn` entry
   (`docs/PARITY.md` §Divergences); a fixed row without one is a defect fixed by RT98 before any
   audit reads it.
9. The Phase-0 evidence records numbered 10–16 and 18 under `docs/spikes/` (`RT01`–`RT08`) exist. If any of
   the eight is absent, stop with `BLOCKING: Phase 0 / RE1 spike records — records 10–16 and 18 are
   missing` before any audit reads a fixture.

**Scope guards (what this epic must not touch).**

- Do not edit a parity row before the audit task that re-runs it; an audit cannot pre-date its test.
- Do not edit `docs/source-inventory.md`, `docs/REQUIREMENTS.md`, the source binary, or any artifact
  under `artifacts/`.
- Do not change the coverage floor, the `src/main.rs` exclusion, `deny.toml` bans, or the branch
  protection list; RT104 binds them and changes none of them.
- Do not add a workflow job, a required context, or a trigger-level `paths:` filter.
- Do not alias, rename or renumber a source-language id, a frozen tool name, or a wire-visible string
  (`session.started`, `session.ended`, `events.jsonl`, `session.json`, `recording_task_id`).

---

## 3 Task breakdown

### RT97 — `debug_tap`, release-gated [PORT]

**Build.** Port the source's session listen-only tap from `docs/source-inventory.md` §Per-tool
contracts (`debug_tap` row, lines 215) and §Per-tool behaviour (line 401): `CGEventTapCreate(1,0,1,mask)`
on one pid; mask `[1,2]` when `ANTON_CU_TAP_MOUSE_ONLY=1`, else
`[1,2,3,4,5,6,7,22,10,11,12]`; skip event type `0x40`; a registry under a lock; `asyncAfter` auto-stop
after `seconds` (default `30.0`); log lines of type/keycode/flags or mouse location; failure string
`tapCreateForPid failed for pid <pid>`. The handler lives in `crates/cu-service/src/handlers/`, the
tap in `crates/cu-macos/src/input.rs`, the registration gate in `crates/cu-core/src/catalog.rs`.
The whole surface sits behind the `debug-tap` feature, default off (`docs/DESIGN.md` §3.5).

**Dev-steps.**

- **Red.** `in18_debug_tap_availability` already existed and was green at
  `crates/cu-core/tests/integration/in.rs:67` (availability + not-registered; it stays in the default
  gate). Add a NEW failing cu-service test
  `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool` (feature-off invoke returns
  `unknown tool: debug_tap`) and NEW cu-macos `MacDebugTap` unit tests (mask table, refusal string);
  confirm the new tests fail.
- **Green.** Implement the tap, the handler and the registration gate; change the dispatch refusal to
  `unknown tool: debug_tap` and update the existing pinned expectation in
  `crates/cu-service/src/dispatch/tests.rs`; read the committed
  `fixtures/kimicu-0.7.10/input/debug-tap-availability.json` (U-34 retired; `in18` fixed) to pin
  what the shipped build actually gates. Make the new tests pass.
- **Refactor.** Extract mask selection into a pure function with a table test; no allocation inside
  the tap callback; no `unwrap` in the callback path.
- **Validate.** Run the §7 gate; confirm the assembled release binary contains no `debug_tap`
  registration and no `debug-tap` feature string.

**Acceptance.**

1. The new cu-service test `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool` and the
   new cu-macos `MacDebugTap` tests are red first and green in the default gate;
   `in18_debug_tap_availability` (already present and green at
   `crates/cu-core/tests/integration/in.rs:67`) stays green and in the default gate; neither is
   `#[ignore]`d or filtered out.
2. A default (feature-off) build does not expose the tool; a feature-on build does.
3. No environment variable enables the feature in a release build; the decision that resolves the
   `docs/DESIGN.md` §3.5 `ANTON_CU_ENABLE_DEBUG_TAP=1` sentence is recorded in RD-19/D-22 (see §12
   OPEN-3).
4. The availability policy is recorded as RD-19 in `docs/ARCHITECTURE.md` §1.1 and D-22 in
   `docs/PARITY.md`, with the rejected option and its evidence.
5. `fixtures/kimicu-0.7.10/input/debug-tap-availability.json` is hashed in `manifest.json`, `in18` is
   `fixed`, U-34 is retired, and the fixture is cited by `docs/PARITY.md` and `R-28`.

**RFR-trace.** `RFR-9` (primary); rows `U-34` / `in18_debug_tap_availability`; requirements `R-08`,
`R-20`, `R-28`, `R-114`.

**Agent.** `tdd-rust-writer`.

---

### RT98 — Resolve the blocking divergences [DOC]

**Build.** RD-17 (B-8), RD-18 (B-1) and RD-19/D-22 (B-5) are already registered (2026-12-14) in
`docs/ARCHITECTURE.md` §1.1 and `docs/PARITY.md` (B-1, B-5 and B-8 resolved; `in18` fixed and U-34
retired). Audit those entries, add a `D-nn` entry for every row that flips to `fixed`, update
§Blocking and the U-11 entry, and record each rejected option with the evidence that rejected it.
Carry B-3 (`RD-12`/D-19) and B-11 (`RD-13`/D-20, `RD-14`/D-21) forward unchanged; do not reopen them.

**Dev-steps.**

- **Red.** On a tree where a new `fixed` row has no `D-nn` entry or a cited RD is undefined, record
  the gap in review; there is no automated docs gate (removed 2026-12-21).
- **Green.** Verify the registered RD/D-entries, retire U-11 when its RE5 test is green, and make the
  docs pass review with unique ids and no orphan citation.
- **Refactor.** Re-read the RD register for ascending order and one definition per id; re-read every
  `fixed` row against §Divergences.
- **Validate.** The RD/D-entry review passes with unique ids and no orphan citation; the §7 gate runs.

**Acceptance.**

1. Each of B-1, B-5 and B-8 has a decision, an RD id, a `D-nn` entry or an explicit exclusion
   recorded (RD-17, RD-18, RD-19, D-22); no blocker is left as prose.
2. Every `fixed` row cites its RD and D-entry and has a named regression test; a missing one fails
   the task.
3. Review confirms unique ids, ascending order and no orphan citations (there is no automated docs
   gate; removed 2026-12-21).
4. No source id is aliased; no existing id is renumbered; new ids append at the next free number.
5. Every rejected option is recorded with the evidence that rejected it.

**RFR-trace.** `RFR-6` (primary); rows `U-11` (B-1), `U-34` (B-5 decision reference), `U-39`/`U-41`/
`U-42` (B-8); requirements `R-28`, `R-114`.

**Agent.** `docs-writer`.

---

### RT99 — UDS/result parity audit [TEST]

**Build.** Re-run `U-01`…`U-19` independently of the phase suites: the EAGAIN budget, the oversize
response, the token compare and provenance, the deadline default, `RpcId` preservation, the peer
`SecCode` mapping, the approval set, the `OkResult` field set, the error-code catalogue, the schema
rows `U-12`…`U-14`, and the retired entries U-07, U-10, U-17 (confirmed retired, not reopened).
Confirm each named fixture exists and is hashed; run each named test in the default gate; restate the
matrix 1–4 totals against `docs/PARITY.md` §Gate summary; commit the audit report under
`docs/spikes/`.

**Dev-steps.**

- **Red.** From a clean checkout, run the audit list with no profile filter and record the first
  missing, skipped or failing test as the red state.
- **Green.** Restore each named test to the default run (fixture first, test second); re-author a
  residual row's test in the same PR with its fixture citation.
- **Refactor.** Remove duplicate assertions; keep one test per named row; verify the fixture hash
  check covers every file the audit read.
- **Validate.** Run the §7 gate plus the audit list; `bash scripts/fixtures-verify.sh` exits 0.

**Acceptance.**

1. Every named fixture for `U-01`…`U-19` exists under `fixtures/kimicu-0.7.10/` and is hashed in
   `manifest.json`.
2. Each named gate test runs in the default gate (no `#[ignore]`, no filter, no feature gate that is
   off in CI).
3. A residual unverified row is re-authored here and blocks the audit; a missing fixture is a
   `BLOCKING:` line, never an invented file.
4. The audit report is committed under `docs/spikes/` and restates the matrix 1–4 arithmetic.
5. The retired entries U-07, U-10 and U-17 are confirmed retired with their resolving RD/D-entry.

**RFR-trace.** `RFR-1` (primary); the audited rows also exercise `RFR-2`, `RFR-3`, `RFR-4`, `RFR-5`
and `RFR-6` (their requirement rows remain owned by the tasks in `docs/PROJECTPLAN.md` §5.7).

**Agent.** `tdd-rust-writer`.

---

### RT100 — Observation/screenshot parity audit [TEST]

**Build.** Re-run `U-20`…`U-28`: depth 63 vs 64, snapshot payload layout, page-failure strings, page
limit, `mode=image` publish, live-provider timeout, JPEG encode, pixel payload, leased capture pool.
A one-level depth difference or a payload offset difference must be visible in a fixture, never in a
comment. Restate the matrix 5–6 totals against §Gate summary and commit the report under
`docs/spikes/`.

**Dev-steps.**

- **Red.** Run the nine named tests from a clean checkout with no filter; record the first failure or
  missing fixture.
- **Green.** Fix the failing assertion against its fixture; re-author a residual row's test with its
  fixture citation (`U-20`/`U-22` must already be closed by RT01/RT02).
- **Refactor.** Make the depth and offset assertions read the fixture bytes, not a constant copied
  into the test.
- **Validate.** Run the §7 gate; the `ax`/`shot` coverage counts are non-zero and unchanged.

**Acceptance.**

1. Every row `U-20`…`U-28` reads green with its named fixture hashed in `manifest.json`.
2. A one-level depth difference and a payload-offset difference fail a fixture-backed assertion, not
   a comment.
3. The matrix 5 and matrix 6 totals are restated and reconcile with `docs/PARITY.md` §Gate summary.
4. A residual row blocks the audit and is re-authored here, never silently promoted.
5. The audit report is committed under `docs/spikes/`.

**RFR-trace.** `RFR-7` (primary); `RFR-8` through `U-26`…`U-28`.

**Agent.** `tdd-rust-writer`.

---

### RT101 — Input parity audit [TEST]

**Build.** Re-run `U-29`…`U-36` and `U-50`: click delivery and timing, key-batch timing, Electron
`set_value`, paste delivery, drag synthetic fallback, debug-tap availability, the `activate_window`
effect literal, burst tag 3, and the burst clock decision ladder. Every fixture is an event trace or a
byte capture, not prose. Confirm the no-auto-repeat test (the static scan for `CGEventPost(`,
`CGWarpMouseCursorPosition` and IOHID) is in the gate, and restate the matrix 7 totals.

**Dev-steps.**

- **Red.** Run the ten named tests from a clean checkout with no filter; record the first failure.
- **Green.** Fix each assertion against its event-trace or byte-capture fixture; re-author a residual
  row's test with its fixture citation.
- **Refactor.** Keep one assertion per timing constant (56 pt, 50 ms, 2.0 pt, 0.1 s, 2.5 s) so a drift
  names the constant.
- **Validate.** Run the §7 gate; the static input scan exits 0.

**Acceptance.**

1. Every row `U-29`…`U-36` and `U-50` reads green with a fixture that is an event trace or byte
   capture, hashed in `manifest.json`.
2. The no-auto-repeat test passes and fails if `CGEventPost(`, `CGWarpMouseCursorPosition` or an IOHID
   symbol is introduced.
3. The matrix 7 totals are restated and reconcile with §Gate summary.
4. A residual row blocks the audit and is re-authored here.
5. The audit report is committed under `docs/spikes/`.

**RFR-trace.** `RFR-9` (primary); rows `U-29`…`U-36`, `U-50` (their requirement rows remain owned by
the tasks in `docs/PROJECTPLAN.md` §5.7).

**Agent.** `tdd-rust-writer`.

---

### RT102 — Recording parity audit [TEST]

**Build.** Re-run `U-37`…`U-42`: normaliser tuning, event-kind literals, the disposition numeric→case
map, filter defaults and private-window markers, redactor rules, and secure-input payload handling. A
private-browsing/redaction fixture must prove the privacy behaviour; a guessed raw enum is a finding,
not a pass. Fixtures carry synthetic data only. Restate the matrix 8 totals.

**Dev-steps.**

- **Red.** Run the six named tests from a clean checkout with no filter; record the first failure or
  absent fixture.
- **Green.** Fix each assertion against its fixture; confirm the disposition map is read as raw bytes,
  not as an ordinal; confirm secure-field text is redacted per the fixture.
- **Refactor.** Keep the negative cases (consent refusal, private window, secure field) one per
  behaviour.
- **Validate.** Run the §7 gate; scan the fixtures for non-synthetic content before commit.

**Acceptance.**

1. Every row `U-37`…`U-42` reads green with its named fixture hashed in `manifest.json`.
2. A private-browsing/redaction fixture proves the privacy behaviour end to end.
3. A guessed raw enum (an ordinal mapped where a numeric disposition exists) is a finding and fails
   the audit.
4. The fixtures contain synthetic data only; a real user string is a defect.
5. The matrix 8 totals are restated and reconcile with §Gate summary.

**RFR-trace.** `RFR-10` (primary); rows `U-37`…`U-42` (their requirement rows `R-62`–`R-65` remain
owned by RT77–RT80).

**Agent.** `tdd-rust-writer`.

---

### RT103 — UI/update parity audit [TEST]

**Build.** Re-run `U-46` (route enum cases, body heights, back-destination behaviour) from
`mockups/src/screens/registry.ts`, `mockups/README.md` and the generated
`docs/ui-control-registry.json`; re-run `U-48` (update-state, auto-upgrade-status,
pending-upgrade and recovery-journal schemas) from `fixtures/kimicu-0.7.10/update/state-schemas.json`;
confirm `U-49` stays retired under `RD-14`/D-21 and that the `ui12` test proves the 0600 mode and the
enabled/disabled semantics.

**UI audit inputs (cite these, never reconstruct from memory).** `docs/ui/UI-INVENTORY.md` for the
controls, roles, states and ids; `docs/ui/UI-GEOMETRY.md` for panel/HUD/preview geometry and route
heights; `docs/ui/UI-DATA-MAP.md` for the service-op ↔ shell-state mapping; `docs/ui/UI-BEHAVIOUR.md`
for focus, keyboard and VoiceOver behaviour; `docs/ui/UI-COPY-DECK.md` for copy and error strings;
`docs/ui/UI-GAP-REGISTER.md` for the UI decisions and residuals this audit must close or record.

**Dev-steps.**

- **Red.** Run the route snapshot suite and the update-schema tests; record the first height, case or
  schema mismatch.
- **Green.** Correct the Swift route assertions against the mockup measurements; re-run the existing
  Rust update-schema tests; do not re-author a Rust test under this task.
- **Refactor.** Keep one snapshot per route and one schema assertion per file; no duplicated height
  literal.
- **Validate.** Run `swift test --package-path apps/AntonCU`, the §7 gate, and
  `node scripts/gen-ui-registry.mjs --check`.

**Acceptance.**

1. `U-46` is green with route heights taken from the mockup registry, not from memory.
2. `U-48` is green with the pinned update-state and recovery-journal schemas.
3. `U-49` is confirmed retired under `RD-14`/D-21 and the desktop-access file keeps the versioned
   envelope.
4. Every active matrix 9 and matrix 10 row is green and the totals reconcile with §Gate summary.
5. A residual Rust-side row is reported before writing; it is re-authored under a letter-suffixed
   addendum to RT103 by `tdd-rust-writer`, with no existing id renumbered.

**RFR-trace.** `RFR-11` (primary); `RFR-12` through `U-48`; rows `U-46`, `U-48`, `U-49` (retired);
their requirement rows `R-46` and `R-105` remain owned by RT34/RT67 and RT93/RT94.

**Agent.** `tdd-swift-writer`.

**Owner split.** `.swift` → `tdd-swift-writer`; the update-schema re-run executes the existing Rust
tests authored under RT93/RT95 (`tdd-rust-writer`), it does not re-author them; `docs/` → `docs-writer`
for the audit report. One writer per compile unit at a time.

---

### RT104 — 1.0 dependency sweep [INFRA]

**Build.** Run and pin the containment and supply-chain gates on the release commit: the RD-7 static
scan for `TcpListener`/`TcpStream`/`UdpSocket` in `cu-core`/`cu-service`/`cu-macos`
(`clippy.toml` `disallowed-types`), `cargo deny check` with the `deny.toml` `[bans]` list rejecting
HTTP-server and telemetry crates, `cargo machete`, the workspace 90/90 coverage gate and UI-registry
drift. Assert the unsigned override is absent from the release binary with the
`docs/CI-AND-RELEASE.md` §5.9 `strings`/`nm` rows (`ANTON_CU_ALLOW_UNSIGNED_PEERS`,
`dev-allow-unsigned`, each count `0`). Resolve the tool pins that `docs/CI-AND-RELEASE.md` §11 still
lists as open (`O-1`…`O-6`, `O-10`) in the same PR. Add no job: every check runs inside the existing
`lint`, `test`, `ui-registry` or `swift` job.

**Dev-steps.**

- **Red.** Introduce a temporary `TcpListener` reference and an unused dependency on a scratch branch;
  confirm `cargo clippy` and `cargo machete` fail. Revert the probe.
- **Green.** Pin the open versions, land the missing assertion, and make the gate pass on the release
  commit.
- **Refactor.** Remove every duplicate pin; one place per version (`docs/CI-AND-RELEASE.md` §2.2).
- **Validate.** Run the §7 gate and the §5.9 rows against the assembled `AntonCU.app`.

**Acceptance.**

1. Every containment step is a required gate job under the existing `Gate success`; no job, context or
   trigger filter is added.
2. An introduced `TcpListener`/`TcpStream`/`UdpSocket` (or a telemetry/HTTP-server dependency) fails
   the gate.
3. Coverage is ≥90% line and ≥90% branch with non-zero counts; the only exclusion is `src/main.rs`.
4. The assembled release binary reports `0` for both unsigned-override strings under `strings` and
   `nm`.
5. The open version pins named in `docs/CI-AND-RELEASE.md` §11 are resolved and recorded in §2.2.

**RFR-trace.** `RFR-1` (primary); requirements `R-01`, `R-02`, `R-115`.

**Agent.** `config-writer`.

---

### RT105 — Rollback rehearsal [TEST]

**Build.** On the golden host (adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host now
runs macOS 27.4 build 26D5036g per `RD-27`, `docs/spikes/25-golden-host-drift.md`; accepted
deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14
deployment floor),
script and record the full rehearsal: install N, update to
N+1, force a rollback, uninstall/reinstall, and run side-by-side with the original application without
shared state.
The record quotes the commands, the observed result and the artifact hashes, and is checked into
`docs/spikes/` (`NN-<slug>.md` convention; exact name is OPEN-1 in §12). No local `cargo run` counts as
a rehearsal.

**Dev-steps.**

- **Red.** Run the rehearsal once against a deliberately broken update payload; record that it restores
  the previous bundle and reports typed rather than leaving the host broken.
- **Green.** Run the full N → N+1 → forced rollback → uninstall/reinstall → side-by-side sequence and
  record each observed state.
- **Refactor.** Reduce the record to the commands a second operator can replay; keep every raw log
  excerpt that proves a claim.
- **Validate.** Re-run the record's command list from a clean host snapshot; all steps exit 0.

**Acceptance.**

1. Rollback restores the previous bundle and agent, leaves the state directory intact, and marks an
   interrupted recording `interrupted`, never `complete`.
2. Uninstall removes the launch agent; reinstall bootstraps the service again.
3. Side-by-side with the original shares no bundle, label, socket, token, state directory or
   recordings root (`R-108`).
4. The rehearsal record is committed under `docs/spikes/` with the exact commands and evidence.
5. `SIGN-1` is resolved before the first rehearsal step (see §12 `BLOCKING:`).

**RFR-trace.** `RFR-12` (primary); requirements `R-107`, `R-108`.

**Agent.** `shell-code-writer`.

---

### RT106 — Cutover record [DOC]

**Build.** Publish the product-level cutover record: the ten-matrix gate summary reading zero
`mismatch` and zero `unverified`, the RD/divergence index, the shipped-state correction to `README.md`
and `STATUS.md`, and the 1.0 release notes. Every doc claim is either a present fact or marked as a
planned exit criterion; the two retired requirement rows `R-47` and `R-76` are excluded by design.

**Dev-steps.**

- **Red.** Read `README.md`/`STATUS.md` against the tree (there is no automated docs gate; removed
  2026-12-21); list every claim that is not a present fact.
- **Green.** Correct each claim, quote the §Gate summary verbatim, publish the index and the notes;
  the docs review passes.
- **Refactor.** Cross-check `docs/PROJECTPLAN.md` §5.7's requirement→task map against the gate's test
  list (`cargo nextest list --locked`); record 110/110 active requirements covered (`R-01`…`R-121`
  plus `R-108A`; `R-47` and `R-76` retired/excluded by design).
- **Validate.** Run the §7 gate and re-read the record against the release commit.

**Acceptance.**

1. The record quotes the §Gate summary: 177 rows, 0 `mismatch`, 0 `unverified`.
2. Every `fixed` row appears in the RD/divergence index with its regression test.
3. Every active `R-id` is cited by at least one green test; `R-47` and `R-76` are excluded by design.
4. No unfinished-work marker (the placeholder tokens that RT106 forbids) remains in the shipped docs.
5. `README.md`, `STATUS.md`, the runbooks and the release notes describe only shipped facts.

**RFR-trace.** `RFR-12` (primary); requirements `R-107`, `R-108`.

**Agent.** `docs-writer`.

---

### Appended tasks (2026-12-24 change-control addendum; RT134–RT147)

These 14 tasks fold the RE9 audit findings #1–#32, completeness item C1 and the RE10 completeness
pass into RE10. They append at the next free numbers (`RT134`–`RT147`); no existing id was
renumbered or reused, and RT97–RT106 keep their names and scope.

### RT134 — Launch-agent failure surfacing [PORT]

- **Build.** Surface the launch-agent registration outcome instead of discarding it:
  `AgentLaunchRegistrar.registerOnLaunch() -> AgentRegistrationStatus` (enum:
  `.notRegistered`/`.enabled`/`.requiresApproval`/`.notFound`/`.registered`/`.failed`);
  `.notRegistered` and `.notFound` (macOS 27 reports `.notFound` for a never-registered agent) both
  attempt `register()`, returning `.registered` on success and `.failed` when `register()` throws;
  `.requiresApproval`/`.failed` are returned as-is. `App.swift` consumes, announces and logs any
  non-`.registered` outcome, and a new `CopyKeys`/`LocalizedCopy` key
  (`state.launch-agent.unregistered`) carries the user-visible text.
- **Dev-steps.**
  - **Red:** extend `AgentRegistrarTests`/`AppShellTests` to assert fresh-install `.notRegistered`/
    `.notFound` registration and `.requiresApproval`/`.failed` surfacing (announcement + copy key +
    log), failing today.
  - **Green:** land `AgentRegistrationStatus`, the App.swift consume/announce/log, and the copy key.
  - **Validate:** one test per status; Swift app and ShellKit suites green; format/lint clean.
- **Acceptance.** `.notRegistered`/`.notFound` register and stay quiet (`.registered`); each of
  `.requiresApproval` and `.failed` (including a `register()` throw from `.notRegistered`/`.notFound`)
  is surfaced with the `state.launch-agent.unregistered` copy key and a log line; no bare `false`
  discard remains.
- **RFR-trace.** `RFR-12`; requirements `R-101`, `R-108`.
- **Agent.** `tdd-swift-writer`.

### RT135 — Update-state and update-matrix closure [PORT]

- **Build.** Close the update-matrix gaps: `up04_update_state_schemas` asserts all six schemas
  including `HelperIdentity`/`LegacyState`; `up10_update_ui_states` gains footer/three-press/
  `staged:true` assertions; `up07_update_fenced_by_activity` runs `update.prepare`/
  `UpdateManager::prepare` with a live `recording.lease`; `launchd` `target_impl` asserts the
  bundled plist `BundleProgram`; document `RecoveryPhase::Committed` and `Verb::Update`; scope
  `LeaseError::InvalidDescriptor` construction or removal.
- **Dev-steps.**
  - **Red:** the `up04` schema, `up10` footer/three-press/staged, `up07` prepare-fenced and
    `launchd` `target_impl` tests fail first.
  - **Green:** land `HelperIdentity`/`LegacyState`, the docs, and the assertions.
  - **Validate:** full §7 gate; update matrix stays 0 unverified.
- **Acceptance.** All four extended tests are green in the default gate; no update row regresses;
  the update matrix reads 7 match · 3 fixed · 0 mismatch · 0 unverified.
- **RFR-trace.** `RFR-12`; requirements `R-105`, `R-106`.
- **Agent.** `tdd-rust-writer`.

### RT136 — Fence mutual exclusion [PORT]

- **Build.** Replace the two-file check-then-publish scheme with a single `activity.lease` carrying
  `kind` under `<state_dir>/upgrade-activity/`, published atomically via a private temp file, a
  held exclusive advisory lock and a hard link; stale reclaim only under the exclusive lock on the
  stale inode with path re-verification.
- **Dev-steps.**
  - **Red:** cross-kind concurrency test (one `acquire_recording`, one `acquire_maintenance`, same
    state dir → exactly one wins) fails against the two-file scheme.
  - **Green:** land the single-lease protocol and `LeaseOwner::kind`.
  - **Validate:** §7 gate; `up07_update_fenced_by_activity` stays green.
- **Acceptance.** `test_fence_cross_kind_concurrent_acquire_has_one_winner` is red first and green;
  `PARITY.md` fence claim is true; RD-28/D-31 registered.
- **RFR-trace.** `RFR-12`; requirements `R-105`, `R-106`.
- **Agent.** `tdd-rust-writer`.

### RT137 — PARITY recording/selectors/session/filter [DOC]

- **Build.** Correct `-P unit: rec::rec04…` selectors to the actual test names across
  `docs/PARITY.md`, `docs/CI-AND-RELEASE.md` and `docs/runbooks/local-development.md`; change the
  PARITY key list `consent_source` → `consentSource` (9 keys); add the `recorderBundleID` target
  change `ai.kimi.record-replay` → `io.github.mbuckaway.anton-cu` with **D-30**; add
  `BundleProgram` to Update/launchd `target_impl` (with RT135).
- **Dev-steps.**
  - **Red:** the cited selectors do not resolve to real test names; review finds the mismatches.
  - **Green:** correct every selector and key name; mint D-30; reconcile the docs with code.
  - **Validate:** doc review against the tree (no automated docs gate).
- **Acceptance.** Every cited selector matches a real test name; `consentSource` is used; D-30
  records the recorder bundle id; no id is renumbered.
- **RFR-trace.** `RFR-10`; `RFR-12`; requirements `R-62`–`R-65`.
- **Agent.** `docs-writer`.

### RT138 — Protocol-compatibility G-14 [DOC]

- **Build.** Fix `docs/runbooks/protocol-compatibility.md` G-14 and the stale `:19-21` wording to
  state that the four recording tools *are* advertised (`crates/cu-service/src/mcp/server.rs:197-199,
  241-242`; `docs/PARITY.md:297`).
- **Dev-steps.**
  - **Red:** review finds the G-14 statement contradicts the server inventory.
  - **Green:** correct G-14 and the stale line references.
  - **Validate:** doc review against the code and PARITY.
- **Acceptance.** The runbook states the four recording tools are advertised; no stale line
  reference remains.
- **RFR-trace.** `RFR-12`.
- **Agent.** `docs-writer`.

### RT139 — Release workflow hardening [INFRA]

- **Build.** Harden `.github/workflows/release.yml`: entitlements `codesign -d --entitlements :-`
  assert; PKG `xcrun stapler validate` on the expanded app + `/Applications` install-location
  check; `SHA256SUMS` exact-two-line assert; PKG `identifier="…"` attribute assert; a negative
  probe under `scripts/release-negative.sh` before green.
- **Dev-steps.**
  - **Red:** the negative probe fails the workflow assertions before the fix.
  - **Green:** add the four assertions; harden the negative harness.
  - **Validate:** `bash -n`, negative harness, §7 gate A/B; no new CI job.
- **Acceptance.** Workflow asserts pass in `build-sign`; the negative harness is green; the
  required context stays exactly `Gate success`.
- **RFR-trace.** `RFR-12`; requirements `R-102`, `R-103`.
- **Agent.** `config-writer`.

### RT140 — Release docs reconciliation [DOC]

- **Build.** Reconcile `docs/runbooks/release-signing.md` ancestry/immutability wording; reconcile
  the `workflow_dispatch publish:true` vs tag-push-only wording in `docs/CI-AND-RELEASE.md` and
  the runbook; fix the `release-signing.md:776` argv claim against `release.yml:437` `${GH_TOKEN}`.
- **Dev-steps.**
  - **Red:** review finds the docs contradict the workflow.
  - **Green:** correct the three passages.
  - **Validate:** doc review against `release.yml`.
- **Acceptance.** The runbook and CI doc match the workflow on ancestry, immutability, dispatch and
  argv.
- **RFR-trace.** `RFR-12`.
- **Agent.** `docs-writer`.

### RT141 — Settings read path + admin comments + scan [PORT]

- **Build.** Route the recording coordinator's `recording_limit_s` read through the declared
  settings accessor (or narrow the sheet acceptance wording consistently with the prompt); fix the
  stale `settings.*`/RT66 comments in `crates/cu-service/src/admin.rs`; widen
  `assert_no_stale_identifiers` to production Swift sources and the release app binary.
- **Dev-steps.**
  - **Red:** the settings-accessor path test and the widened scan test fail first.
  - **Green:** route the read or narrow the wording; fix the comments; widen the scan.
  - **Validate:** §7 gate.
- **Acceptance.** The recording coordinator obtains the limit through the declared accessor (or the
  narrowed wording matches the code); the comments match the code; the widened scan passes.
- **RFR-trace.** `RFR-10`; `RFR-12`.
- **Agent.** `tdd-rust-writer`.

### RT142 — README Install + mockups runbook [DOC]

- **Build.** Name `anton-cu-<version>-arm64.pkg` and the four-asset set in README `## Install`;
  tell the reader to download `SHA256SUMS`/`SHA256SUMS.minisig`; fix the
  `mockups-to-mac-app.md:388-390` Xcode pin (CI image Xcode 16.4,
  `docs/CI-AND-RELEASE.md:166,1512`, `local-development.md:158`).
- **Dev-steps.**
  - **Red:** review finds the README/runbook do not match the release assets and CI image.
  - **Green:** correct README `## Install` and the runbook pin.
  - **Validate:** doc review against the cask and workflow.
- **Acceptance.** README names the four assets and both checksum files; the runbook pin matches the
  CI image; no non-GitHub forge instructions.
- **RFR-trace.** `RFR-12`; requirements `R-108`, `R-108A`.
- **Agent.** `docs-writer`.

### RT143 — Golden-host drift (RD-27) + RE9 exit-box disposition [DOC]

- **Build.** Register **RD-27** in `docs/ARCHITECTURE.md` §1.1 (the host drifted from RD-20's
  macOS 27.3/26C60 to macOS 27.4/26D5036g on the same arm64 host), citing the evidence in
  `docs/spikes/25-golden-host-drift.md`; register **RD-28** (single-lease mutual exclusion);
  disposition the tag-driven round-trip/four-asset path (unexercised until the 1.0 tag) and the
  `OPEN-7` `tcc-integration` lane (release-blocking, not a merge gate; superseded RT163 2026-12-28:
  the lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on self-hosted runner
  `markmacmini-2`, first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed) in
  `docs/CI-AND-RELEASE.md` §11 + the cutover checklist.
- **Dev-steps.**
  - **Red:** review finds the drift and the RE9 exit boxes are not yet dispositioned.
  - **Green:** append RD-27/RD-28 and record the dispositions.
  - **Validate:** doc review; no id renumbered.
- **Acceptance.** RD-27/RD-28 append in ascending order; the tag-driven path and `OPEN-7` are
  dispositioned; evidence is cited; no fixture re-capture. **Superseded (RT163, 2026-12-28):**
  `OPEN-7`/`O-13` are closed — the `tcc-integration` lane landed in `.github/workflows/ci.yml` via
  PR #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2`; first green `main` run CI
  `52227710399` (head `edfed53`).
- **RFR-trace.** `RFR-12`.
- **Agent.** `docs-writer` (+ `shell-code-writer`).

### RT144 — PARITY `up10` rationale + D-entries [DOC]

- **Build.** Tighten the `up10_update_ui_states` rationale to match the actual substring checks
  (behaviour carried by Swift `SettingsUpdateFlowTests`/`SettingsUpdateFailureTests`/
  `DashboardRouteTests`) or note the RT135 extension; mint/reject the proposed D-entries
  (`UpdateJournal.Identity` opaque types, update error vocabulary, `update.prepare staged:true`,
  lease dir, additive `ANTON_CU_RECORDING_MAINTENANCE_FD`) in RT98's numbering.
- **Dev-steps.**
  - **Red:** review finds the rationale overstates the test or the proposed entries are unplaced.
  - **Green:** tighten the rationale; mint D-26–D-29 or record the rejection.
  - **Validate:** doc review; no id renumbered.
- **Acceptance.** The rationale matches the test; D-26–D-29 are minted or explicitly rejected;
  no D id is reused.
- **RFR-trace.** `RFR-12`; requirement `R-106`.
- **Agent.** `docs-writer`.

### RT145 — Carry-over sweep [DOC]

- **Build.** Confirm every audit item #1–#32 + completeness item C1 is dispositioned; reconcile the
  paired artifacts: `docs/PROJECTPLAN.md` §2.1/§2.2/§3/§4 and the RE10 sheet + prompt (RT97
  `in18` wording, 110-vs-109 active-requirement count, sheet §7 jq alignment with `ci.yml:68`,
  appended RT134–RT147 register, OPEN dispositions) and status notes; `STATUS.md`/`TODO.md`
  shipped state.
- **Dev-steps.**
  - **Red:** review finds a stale count, stale wording or missing disposition.
  - **Green:** reconcile every paired artifact and status note.
  - **Validate:** doc review; grep sweep for stale current-state claims.
- **Acceptance.** Paired artifacts agree; no stale current-state count or placeholder remains;
  every audit item and C1 is dispositioned; no historical dated note is falsified.
- **RFR-trace.** `RFR-12`.
- **Agent.** `docs-writer`.

### RT146 — Four match-row limitation closures [PORT]

- **Build.** Close completeness item C1: `list_apps` accessory-app window-pid filter + localized
  case-insensitive sort; `get_window_state` `ERROR_ENCODE` fallible branch; wire
  `ShareableContentCache` into capture; re-verify `BoundedScreenshot` layout against the pinned
  evidence.
- **Dev-steps.**
  - **Red:** red-first tests per limitation fail today.
  - **Green:** implement each closure; update the PARITY rationales.
  - **Validate:** §7 gate; `shot`/`ax` coverage non-zero.
- **Acceptance.** Each limitation has a red-first test and a closure; each row stays `match` or
  mints an RD + D-nn `fixed` with a regression test; PARITY rationales updated.
- **RFR-trace.** `RFR-7`; `RFR-8`.
- **Agent.** `tdd-rust-writer`.

### RT147 — Release shell-script hardening [INFRA]

- **Build.** `packaging/check-signing.sh`: assert Developer ID Application/Installer types, not
  only the identity string; `scripts/release-macos.sh --verify-app`: read and assert
  `MachServices` absence + `RunAtLoad`/`KeepAlive`; keep bash 3.2 compatibility; `bash -n` green.
- **Dev-steps.**
  - **Red:** a wrong-type identity or altered plist fails the hardening assert.
  - **Green:** land the asserts.
  - **Validate:** `bash -n`; negative harness; §7 gate A/B; no new CI job.
- **Acceptance.** `check-signing.sh` asserts both Developer ID types; `--verify-app` asserts the
  plist keys; scripts pass `bash -n` under bash 3.2.
- **RFR-trace.** `RFR-12`; requirements `R-102`, `R-103`.
- **Agent.** `shell-code-writer`.

---

### Epic RFR-trace

| RFR | RE10 task(s) | Rows / evidence |
|---|---|---|
| `RFR-1` | RT99, RT104 | U-01…U-10; containment and coverage gates |
| `RFR-2` | RT98, RT99 | U-07 (retired), U-09; handshake and message rows |
| `RFR-3` | RT99 | U-03, U-04, U-08, U-09; `uds21` fixed D-13 |
| `RFR-4` | RT98, RT99 | U-11 / B-1 decision |
| `RFR-5` | RT99 | U-12, U-13, U-14 |
| `RFR-6` | RT98, RT99 | U-15, U-16, U-18, U-19 |
| `RFR-7` | RT100, RT146 | U-20…U-25; four match-row limitation closures |
| `RFR-8` | RT100, RT146 | U-26, U-27, U-28; `BoundedScreenshot` layout re-verification |
| `RFR-9` | RT97, RT101 | U-29…U-36, U-50; `in18` |
| `RFR-10` | RT102, RT137, RT141 | U-37…U-42; recording selectors/`consentSource`; settings read path |
| `RFR-11` | RT103 | U-46 |
| `RFR-12` | RT103, RT105, RT106, RT134, RT135, RT136, RT137, RT138, RT139, RT140, RT141, RT142, RT143, RT144, RT145, RT147 | U-48; rollback; cutover; launch-agent surfacing, update matrix, fence, release pipeline/docs, README/runbook, golden-host drift, carry-over |

Appended-task trace (`RT134`–`RT147`):

| Task | Title | Kind | RFR | Evidence | Writer |
|---|---|---|---|---|---|
| `RT134` | Launch-agent failure surfacing | PORT | `RFR-12` | `AgentRegistrarTests`/`AppShellTests` per status; copy key; log | `tdd-swift-writer` |
| `RT135` | Update-state + update-matrix closure | PORT | `RFR-12` | `up04`/`up10`/`up07`/`launchd` assertions green | `tdd-rust-writer` |
| `RT136` | Fence mutual exclusion | PORT | `RFR-12` | `test_fence_cross_kind_concurrent_acquire_has_one_winner`; RD-28/D-31 | `tdd-rust-writer` |
| `RT137` | PARITY recording/selectors/session/filter | DOC | `RFR-10`, `RFR-12` | real selector names; `consentSource`; D-30; `BundleProgram` | `docs-writer` |
| `RT138` | Protocol-compatibility G-14 | DOC | `RFR-12` | runbook states the four recording tools are advertised | `docs-writer` |
| `RT139` | Release workflow hardening | INFRA | `RFR-12` | entitlements/stapler/SHA256SUMS/PKG identifier asserts; negative probe | `config-writer` |
| `RT140` | Release docs reconciliation | DOC | `RFR-12` | ancestry/immutability, dispatch wording, `${GH_TOKEN}` argv | `docs-writer` |
| `RT141` | Settings read path + admin comments + scan | PORT | `RFR-10`, `RFR-12` | accessor path; comments; widened `assert_no_stale_identifiers` | `tdd-rust-writer` |
| `RT142` | README Install + mockups runbook | DOC | `RFR-12` | `anton-cu-<version>-arm64.pkg`, four assets, checksum files, Xcode pin | `docs-writer` |
| `RT143` | Golden-host drift + RE9 exit-box disposition | DOC | `RFR-12` | RD-27/RD-28; `25-golden-host-drift.md`; tag path and `OPEN-7` disposition (closed by RT163, 2026-12-28) | `docs-writer` + `shell-code-writer` |
| `RT144` | PARITY `up10` rationale + D-entries | DOC | `RFR-12` | rationale matches support tests; D-26–D-29 minted/rejected | `docs-writer` |
| `RT145` | Carry-over sweep | DOC | `RFR-12` | paired artifacts; 110 count; jq alignment; OPEN dispositions | `docs-writer` |
| `RT146` | Four match-row limitation closures | PORT | `RFR-7`, `RFR-8` | `list_apps`, `ERROR_ENCODE`, `ShareableContentCache`, `BoundedScreenshot` | `tdd-rust-writer` |
| `RT147` | Release shell-script hardening | INFRA | `RFR-12` | Developer ID type asserts; `--verify-app` plist reads; `bash -n` | `shell-code-writer` |

---

## 4 TDD protocol

**Order.** Every implementation task commits its named failing test first (Red), makes it pass
(Green), refactors without changing behaviour, then validates through §7. Documentation tasks (RT98,
RT106) use review against the tree as their red/green signal (there is no automated docs gate;
removed 2026-12-21); infrastructure (RT104) uses the gate as its
signal; the rehearsal (RT105) uses a forced failure as its red state. No task starts from an
implementation.

**Fixture sourcing.** Every fixture is captured from the pin recorded in `docs/PARITY.md` §Oracle pin
(binary SHA-256 `30185f52…398`, repo commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`) under the
§Capture and promotion procedure: Pin → Capture (runtime/static/mockup) → Commit with a manifest
entry → Test → Flip. In-process seams that the shipped binary does not expose stay `unverified` with
a named fixture; they are never promoted on a guess. No fixture is authored from `main`, a branch, a
date or "latest".

**Required negative/error matrix.** Each audit task must prove at least one refusal per surface, not
only the happy path:

| Surface | Positive proof | Required negative/error proof | Task |
|---|---|---|---|
| UDS / result | U-01…U-19 | EAGAIN drop line; oversize body closes with no frame; bad token; invalid deadline; unknown tool; refused approval | RT99 |
| Observation | U-20…U-25 | stale or foreign `snapshot_id` refused before any action; expired lease; page limit rejection; missing permission | RT100 |
| Screenshots | U-26…U-28 | capture without Screen Recording fails immediately; over-limit response | RT100 |
| Input | U-29…U-36, U-50 | `unverifiable` is not retried; cursor intrusion; button-down; no global post or cursor warp | RT101 |
| Recording | U-37…U-42 | tool-tier consent refusal; private window filtered; secure-field payload redacted | RT102 |
| UI / update | U-46, U-48 | route back-destination; forced update failure; downgrade with unreadable schema refuses | RT103 |

**Coverage.** Measured only by `docs/CI-AND-RELEASE.md` §4.1 step 5: 90% line and 90% branch with
non-zero raw counts, the only exclusion `src/main.rs`, on the pinned dated nightly. The swift suite is
measured by its route snapshots; the ~3,000-line budget is a design goal tracked in review (not a gate). A filtered, feature-off, ignored or
`continue-on-error` run is not coverage.

**Audit independence.** An audit is a re-run from a clean checkout with no local profile selection
(`cargo nextest run --locked`), not a reading of the phase report. The audit commit records the test
list it ran; the report is written from that run, not from memory.

---

## 5 CI updates

| Workflow | Job | Change this epic makes | Required context |
|---|---|---|---|
| `.github/workflows/ci.yml` | `lint` | resolves the `cargo-deny` / `cargo-machete` / `cargo-hack` pins (`O-1`…`O-6`) already named in `docs/CI-AND-RELEASE.md` §2.2; no new step that duplicates an existing one; adds step 2b `cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings` so the `debug-tap` feature-on code is compiled and linted | inside `Gate success` |
| `.github/workflows/ci.yml` | `test` | keeps the nextest count assert and the 90/90 coverage floor; no filter, no exclusion change; adds step 4b `cargo nextest list --locked --workspace --features cu-service/debug-tap --message-format json` count assert plus `cargo nextest run --locked --workspace --features cu-service/debug-tap` (feature-on `debug_tap` tests; `cu-service/debug-tap` forwards to `cu-core` and `cu-macos`) | inside `Gate success` |
| `.github/workflows/ci.yml` | `swift` | step 9 is the Swift build/test/format/lint only (the ~3,000-line budget is a design goal tracked in review, not a CI gate); the unsigned-override `strings`/`nm` assert runs in release.yml build-sign (RE9), not here; no job added | inside `Gate success` |
| `.github/workflows/ci.yml` | `ui-registry` | unchanged; RT103 reads it | inside `Gate success` |
| `.github/workflows/release.yml` | all | no change; RT105 exercises it and its `round-trip` proof | not a required context |
| `.github/workflows/ci.yml` | `tcc-integration` | unchanged: not a required context, release-blocking through the checklist. **Superseded (RT163, 2026-12-28):** the lane now exists in `ci.yml` via PR #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13`/`OPEN-7` closed | none |

The feature-on steps stay inside the existing `lint` and `test` jobs: no new job, no new required
context (the required-context set stays exactly **`Gate success`**), no trigger-level `paths:`, and no
step-level `if:` on a gate step. The gate jobs run on `macos-15`;
`core-linux` on `ubuntu-24.04-arm` is optional and informational (not a `needs:` of `gate`; its
failure does not block). No trigger-level `paths:`, no new `continue-on-error`, no step-level `if:`
on a gate step, and no new workflow are added by RE10.

---

## 6 Coding standards

**Files to read.** `~/.agents/standards/CODINGSTANDARDS-RUST.md`, `CODINGSTANDARDS-SWIFT.md`,
`CODINGSTANDARDS-SHELL.md`, `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLELANG.md`; the
project rules in `docs/PROJECTPLAN.md` §5.6.

**Lint and unsafe.** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`; `swiftformat --lint` and
`swiftlint lint --strict`; shell scripts pass `bash -n` and the shell gate. `#![forbid(unsafe_code)]`
in `cu-core` and `cu-service`. `cu-macos` is the only crate with FFI (`CGEventTapCreate`, the
SkyLight `dlopen`/`dlsym` bundle); every such block carries a named justification and a SAFETY
comment, and no new `unsafe` lands without an RD (`docs/PROJECTPLAN.md` §5.6).

**Error types.** Typed errors from `crates/cu-core/src/error.rs` (transport, policy, tool, platform);
no stringly error in a library path; no `unwrap`/`expect`/`panic` outside tests; no error frame to an
unauthenticated peer; a missing permission, symbol, signature or stale reference fails typed
(`R-08`).

**Async boundary.** There is no async runtime (`docs/DESIGN.md` §3.4). The tap callback resolves a
channel; it never runs engine code on its own thread. Cancellation is an atomic flag plus the platform
stop call.

**Dependencies.** Library first; exact version pins; a dependency is promoted on first use in the same
PR; `Cargo.lock` is committed and `--locked` is mandatory. Rejected crates, repeated in full: any HTTP
server crate, any telemetry/analytics/event-upload crate, any crate that opens a TCP or UDP listener,
any async runtime, and any crate that would resolve to a browser-bridge relay or playback engine
(`docs/CI-AND-RELEASE.md` §4.2 step 6; `RD-7`, `RD-10`; `docs/PARITY.md` §Exclusions).

**Clocks and crypto.** Use the injected `crates/cu-core/src/clock.rs` monotonic clock; no
`SystemTime` in library code. The token compare is constant-time (`secure_eq`); no secret is logged,
printed, or written into an audit record; the debug tap may log event metadata only, never field text.

**Tests.** Rust tests live beside the module or under `tests/` with the `uds::`, `ax::`, `shot::`,
`in::`, `rec::`, `ui::`, `up::` module prefixes the parity rows name; Swift snapshot tests live in the
`apps/AntonCU` package. One behaviour per test; the failure names the contract constant.

**Security.** No new listener; no telemetry; the unsigned override stays out of the release binary
(`R-114`); the `debug-tap` feature is off by default and is not enableable by environment in a
release build; no fixture contains user data.

**Copyright.** Every new file carries the SPDX/copyright line required by
`CODINGSTANDARDS-COPYRIGHT.md`. Every path, flag and crate named in this sheet comes from the plan set
or the repo; an unverified detail is an `OPEN:` in §12, never a guess.

---

## 7 Validation required

Run the local gate exactly as `docs/CI-AND-RELEASE.md` §9 defines it; do not improvise, reorder, or
substitute a flag.

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
cargo nextest list --locked --workspace --features cu-service/debug-tap --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked --workspace --features cu-service/debug-tap
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6-8: supply chain + MSRV
cargo deny check
cargo machete
cargo hack check --rust-version --workspace

# 9: Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

Then run the RE10-specific assertions:

```sh
set -euo pipefail

# A. Every committed fixture re-hashes against the pin.
bash scripts/fixtures-verify.sh

# B. The generated UI registry matches the frozen mockup registry.
node scripts/gen-ui-registry.mjs --check

# C. The debug_tap availability test is present in the default gate.
cargo nextest list --locked | grep -q 'in18_debug_tap_availability'

# D. No unfinished-code macro ships in the workspace.
if grep -RInE --include='*.rs' 'todo!\(|unimplemented!\(' crates/; then
  echo "FAIL: todo!/unimplemented! present"; exit 1
fi

# E. The assembled release binary carries no unsigned-peer override.
binary=dist/AntonCU.app/Contents/MacOS/anton-cu
test -f "$binary" || { echo "FAIL: $binary is absent — build the app before assertion E"; exit 1; }
for sym in ANTON_CU_ALLOW_UNSIGNED_PEERS dev-allow-unsigned; do
  test "$(strings -a "$binary" | grep -c "$sym" || true)" = "0"
  test "$(nm -a "$binary" | grep -c "$sym" || true)" = "0"
done
```

Assertion F is reviewed, not scripted: `docs/PARITY.md` §Gate summary is read on the audit commit and
its total row must read `177` rows with `0` `mismatch` and `0` `unverified`; the cutover record quotes
it verbatim. No script parses that table because none exists in the repo, and an invented parser is
not evidence.

Every command in both blocks must exit 0 under `set -euo pipefail`. C requires a match: a zero match
for `in18_debug_tap_availability` fails it. D requires the scan to find nothing, and a hit exits
non-zero. In E the expected `grep -c` value is `0` for both symbols.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | RT97, RT99, RT100, RT101, RT102, RT135, RT136, RT141, RT146 |
| `tdd-swift-writer` | RT103, RT134 |
| `docs-writer` | RT98, RT106, RT137, RT138, RT140, RT142, RT143, RT144, RT145 (RT103's audit report) |
| `config-writer` | RT104, RT139 |
| `shell-code-writer` | RT105, RT147 (RT143 shell half) |
| `pr-fix-rust-writer` / `pr-fix-swift-writer` | PR review fixes for their language |

**Sequential-writer rule.** One writer at a time inside a compile unit — `cu-core`, `cu-macos`,
`cu-service`, `apps/AntonCU`, `docs/`. RT99–RT102 all write Rust test modules and run strictly in
order (RT99 → RT100 → RT101 → RT102). RT103 may run in parallel with the Rust audits because
`apps/AntonCU` and `cu-core` are disjoint units, but its Rust-side re-run waits for RT99–RT102 to
finish. RT98 lands before any audit so that a `fixed` row already has its RD and D-entry. One writer
per file at a time; a docs edit and a code edit in the same file set are split across writers.

---

## 9 PR & merge

- **Branch:** `topic/re10-parity-hardening`, cut from `origin/main`.
- **One PR** carries RT97–RT106 plus appended RT134–RT147. Its body states: the task checklist with each `RTnn` and its trace
  id; the RD ids allocated in §1.1 and the rejected options; every `OPEN:` decision with its evidence;
  the fixture hashes added or read; the audit report paths; the parity delta (the §Gate summary before
  and after, with zero mismatch and zero unverified); the `Gate success` run URL on the PR head; the
  coverage line and branch percentages with their raw counts; the rehearsal record path; the release
  run id if a release was rehearsed.
- **Green policy:** the required context is exactly `Gate success`, green on the PR head with the
  branch up to date with `main`; no bypass, no admin merge, no skipped job.
- **Merge:** squash-merge, delete the branch. No commit is pushed to `main`; no tag is created by this
  PR. The 1.0 version bump is its own merged PR (`docs/CI-AND-RELEASE.md` §4.4), never part of the
  cutover PR and never at tag time.
- **Ownership:** the PR body is signed by `tech-lead-program`; security-relevant decisions (RT98,
  RT102) need `tech-lead-security`'s note; the release steps in RT104/RT105 need
  `tech-lead-release`'s note.

---

## 10 Deployment steps

RE10 deploys nothing: it is the product-level cutover gate, and a release is not a deploy. The
ordering of repo artifacts against the eventual 1.0 release is fixed:

1. RT97–RT106 and appended RT134–RT147 merge on `main`; `Gate success` is green on that commit.
2. The 1.0 version bump merges through its own PR; `[workspace.package] version` is `1.0.0` and no
   member overrides it.
3. The cutover record and the `README.md`/`STATUS.md` corrections are already in the history before
   the tag, because the release notes are generated from the commit history.
4. Tag `v1.0.0` on `origin/main`; `release.yml` runs `guard` → `build-sign` → `publish` →
   `round-trip` → `success`; `tcc-integration` is green on the tagged commit.
5. `round-trip` proves the published assets: `minisign` verifies `SHA256SUMS` before the digests,
   the `.dmg` leg passes signature, Gatekeeper, stapled ticket and `--version`; the required `.pkg`
   leg passes `pkgutil --check-signature` (Developer ID Installer), `spctl --assess --type install`,
   `stapler validate` and the expanded-payload app signature/version/`anton-cu --version`; both
   negative tests fail closed.
6. The updater path (RT105) has already moved N → N+1 and rolled back on the golden host (adopted by
   `RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per `RD-27`,
   `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14, network
   on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and
   remain host-preparation/RT06 items; macOS 14 deployment floor)
   before the tag; the release repeats that proof on the published asset.
7. Users install and update explicitly; nothing is pushed. The previous bundle and recovery journal
   are retained until one successful session, then deleted.

A release whose `round-trip` is red is not a release; it is fixed forward with a new patch tag, never
by moving or re-pushing the tag (`docs/CI-AND-RELEASE.md` §10).

---

## 11 Exit criteria

Phase 10 exits when, on the release commit:

- [x] `docs/PARITY.md` §Gate summary reads **144 `match` · 33 `fixed` · 0 `mismatch` · 0
  `unverified`** over 177 rows (57 fixtures); every `fixed` row has an RD, a `D-nn` entry and a
  regression test in the gate. *(Verified in the branch docs on 2026-12-24; merged via PR #33,
  squash `e6e56aa`.)*
- [x] Every active requirement (`R-01`…`R-121` plus `R-108A`; **110** active) maps to at least one
  green test; `R-47` and `R-76` are excluded by design. *(110/110; `docs/PROJECTPLAN.md` §5.7;
  `docs/REQUIREMENTS.md:205`.)*
- [x] RT99–RT103 audit reports are committed under `docs/spikes/` (`19`–`23`) and green, each
  independent of its phase suite, with the exact test list quoted in each report.
- [x] `debug_tap` is release-gated behind RD-19/D-22; the default and release builds do not expose
  the tool (no `debug_tap` tap/feature markers in the default release binary); no environment
  variable enables it in a release build.
- [x] B-1 (RD-18), B-5 (RD-19/D-22) and B-8 (RD-17) are decided and recorded (2026-12-14); B-3 and
  B-11 remain resolved and unopened; no blocking item lacks a decision, an RD, a D-entry or an
  explicit exclusion.
- [x] The no-TCP, no-telemetry, no-unsigned-peer and 90/90 coverage gates pass locally on
  2026-12-24 (coverage 92.11% lines (30357/32958) / 90.58% branches (4248/4690), only
  `src/main.rs` excluded; `cargo deny`, `cargo machete`, `cargo hack`, `cargo doc` pass;
  unsigned-override `strings`/`nm` = 0); `Gate success` is the only required context. **PR-head CI
  run `51523835574` is green (`Gate success`, on `41398ce`).**
- [x] RT105's rollback/coexistence rehearsal passes on the golden host (now macOS 27.4 / 26D5036g
  per RD-27) and its record is committed (`docs/spikes/24-rollback-rehearsal.md`, PASS
  2026-12-24); the previous bundle is retired only after one healthy session.
- [x] RT106's cutover record is published in `STATUS.md`; `README.md`, `STATUS.md` and the runbooks
  describe the shipped state, and no doc claims a not-yet-built fact. *(Merged via PR #33, squash
  `e6e56aa`.)*
- [x] **PR/merge:** open the PR for `topic/re10-parity-hardening`, `Gate success` green on the PR
  head, squash-merge and delete the branch; then mark RE10 DONE. **Done: merged via PR #33 (squash
  `e6e56aa`; branch `topic/re10-parity-hardening` deleted); PR head `41398ce`, PR-head CI run
  `51523835574` `Gate success` green.**

**Status at 2026-12-24: DONE — merged via PR #33 (squash `e6e56aa`; branch
`topic/re10-parity-hardening` deleted).** RT97–RT106 + appended RT134–RT147 (14 tasks) are
implemented and landed; RT99–RT103 audit reports `docs/spikes/19`–`23` are committed; RT105
rehearsal `docs/spikes/24-rollback-rehearsal.md` is PASS; `docs/PARITY.md` §Gate summary is 177
rows — 144 match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures; local gate 2026-12-24: 4,769
Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on, `--features
cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches (4248/4690), only
`src/main.rs` excluded; Swift 28 app / 236 ShellKit tests; PR head `41398ce`, PR-head CI run
`51523835574` `Gate success` green. All exit boxes above are verified. Residuals remain: the
tag-driven GitHub release round-trip is unexercised until the 1.0 tag; `OPEN-7`
(`anton-tcc-arm64` `tcc-integration` lane planned/absent, release-blocking per
`docs/CI-AND-RELEASE.md` §8, not a merge gate; superseded RT163 2026-12-28: the lane landed in
`.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`;
first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed); the 1.0 version
bump remains its own PR
(`docs/CI-AND-RELEASE.md` §4.4).

**Status at 2026-12-11: Not started.** RE10 is a plan-stage epic; no task in it has run, and every
acceptance above is an obligation, not a present result.

---

## 12 Open questions & risks

### Open questions

- **OPEN: which file names do the audit and rehearsal records use (OPEN-1)?** — The plan requires
  reports under `docs/spikes/` but names no file. — Options: continue the existing `NN-<slug>.md`
  numbering from `19` (the Phase-0/RE2 evidence records occupy 10–18), or use one report per task with a
  task suffix. — Evidence: `docs/spikes/00-README.md` numbering convention;
  RT99/RT100/RT101/RT102/RT103/RT105 acceptance "committed under `docs/spikes/`" — Owner:
  `tech-lead-program`; fallback: continue from `19` and record the mapping in the PR body.
  — **Resolved (2026-12-24):** continued from `19` — `19-parity-audit-uds-result.md` (RT99),
  `20-parity-audit-observation-screenshot.md` (RT100), `21-parity-audit-input.md` (RT101),
  `22-parity-audit-recording.md` (RT102), `23-parity-audit-ui-update.md` (RT103),
  `24-rollback-rehearsal.md` (RT105), `25-golden-host-drift.md` (RT143) and
  `26-input-seam-recovery.md` (RT101 evidence); mapping recorded in the PR body.
- **Resolved: RD id allocation (OPEN-2).** RD-17 (recording privacy, B-8), RD-18 (MCP observation
  tracker, B-1) and RD-19 (`debug_tap`, B-5) were allocated in ascending order; D-22 registers the
  `debug_tap` divergence. No id was reused and no existing id was renumbered.
- **OPEN: how is `debug_tap` enabled in a release build (OPEN-3)?** — RT97's acceptance says the
  feature cannot be enabled by an environment variable in release, while `docs/DESIGN.md` §3.5 says
  release-disabled "unless `ANTON_CU_ENABLE_DEBUG_TAP=1`". — Options: (a) the `debug-tap` feature is
  the only gate and the environment variable is compiled out of release; (b) the variable is honoured
  in non-release builds only. — Evidence: `docs/PROJECTPLAN.md` RT97; `docs/DESIGN.md` §3.5; `R-114`;
  `R-28`. — Owner: `tech-lead-security`; fallback: option (a), recorded in the RD and in §1.1 of
  `ARCHITECTURE.md`, with the `DESIGN.md` sentence corrected in the same PR under change control.
  — **Resolved (2026-12-24):** option (a) — the `debug-tap` feature is the only gate; no environment
  override exists in release; `docs/DESIGN.md` §3.5 carries the corrected sentence; recorded in
  RD-19/D-22.
- **The fixture-verifier path — settled, not open (OPEN-4): `scripts/fixtures-verify.sh`.** The canonical
  name is `scripts/fixtures-verify.sh` in both `docs/PROJECTPLAN.md` RT07/Phase 0 Exit and
  `docs/PARITY.md` §Oracle pin and §Capture; `RT07` commits that single path. — No option is left:
  every gate command here uses `scripts/fixtures-verify.sh`, and no second name is added. — Owner:
  `tech-lead-core`.
- **OPEN: where does the cutover record live (OPEN-5)?** — The plan says "publish the cutover record"
  without naming a path. — Options: a new `docs/CUTOVER.md`, or `docs/PARITY.md` §Gate summary plus
  `README.md`, `STATUS.md` and the generated release notes. — Evidence: `docs/PROJECTPLAN.md` RT106;
  no such file exists at this revision. — Owner: `tech-lead-program`; fallback: the second option (no
  new doc invented); a new file needs a recorded decision.
  — **Resolved (2026-12-24):** the second option — no new `docs/CUTOVER.md`; the cutover record is
  the `STATUS.md` `## Cutover record (1.0)` section quoting `docs/PARITY.md` §Gate summary, plus
  `README.md`, `STATUS.md` and the release notes generated at the tag.
- **OPEN: how are both `debug-tap` feature states proven without a feature-off test (OPEN-6)?** — The
  parity gate rule says a feature-gated-off test does not count, and CI must not add a job. — Options:
  the default-gate test asserts the feature-off contract and a second unit test asserts the
  availability predicate for both states, or the feature-on run is an explicit local audit recorded in
  the report and not a gate job. — Evidence: `docs/PARITY.md` §The gate rule;
  `docs/CI-AND-RELEASE.md` §4.2 "Tier coverage". — Owner: `tdd-rust-writer` with
  `tech-lead-program`; fallback: the first option, with no new CI job.
  — **Resolved (2026-12-24):** the first option — the default-gate feature-off test
  (`test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool`, with
  `in18_debug_tap_availability`) and a unit test for both feature states (`debug_tap_mask`/
  `available()`); no new CI job.
- **Resolved: B-1's resolution shape (OPEN-7).** The 0.7.10 binary yields
  `ServiceIPC.ObservationStateTracker` (128 entries keyed by Surface, oldest-revision eviction,
  session-scoped); RD-18 registers it and `mcp/observation-state-bound.json` is committed. `U-11`
  retires when its RE5 `RT55` gate test is green; no design amendment drops the contract.
- **OPEN: what evidence proves an audit is independent of the phase suites (OPEN-8)?** —
  "Independently of the phase suites" has no named procedure. — Options: a clean-checkout re-run of
  the default gate on the audit commit, or a re-run with the audit's test list recorded in the
  report. — Evidence: `docs/PROJECTPLAN.md` RT99 acceptance; `docs/CI-AND-RELEASE.md` §4.2. — Owner:
  `tech-lead-program`; fallback: clean checkout plus `cargo nextest run --locked`, with the exact
  test list quoted in the report.
  — **Resolved (2026-12-24):** clean checkout plus `cargo nextest run --locked`, with the exact
  test list quoted in each audit report (`docs/spikes/19`–`23`).
- **`Q15` (`docs/DESIGN.md` §11) — System and App Protection Override deep link and grant-scope
  visibility.** This is an implementation-time `OPEN` from `DESIGN.md`, owned by `cu-macos` and
  resolved in RE7 `RT71`: the golden-host verification records the observed pane URL or the Privacy
  and Security root fallback, and scope visibility is recorded as a limitation if no public probe
  exists. RE10 audits the recorded result in RT103/RT106 and invents neither a URL nor an API.
  — **Resolved:** Q15 remains resolved by RD-21/RD-22 (RE7 `RT71`, Privacy and Security root
  fallback; no deep link or scope-probe API invented); RE10 audits the recorded result.

**OPEN-A/OPEN-B dispositions (2026-12-24).** **OPEN-A** (input-seam disposition): resolved by the
Phase-0 recovery gate — each of the five seams was recovered or explicitly frozen from evidence
(`docs/spikes/26-input-seam-recovery.md`), never guessed; `U-31`/`U-33`/`U-51`/`U-52`/`U-53` are
`fixed` under RD-29…RD-33 / D-32…D-36. **OPEN-B** (exact D-numbering): resolved as decided in
review — RD-27 (golden-host drift), RD-28 (single-lease mutual exclusion, D-31), RD-29…RD-33 (five
input seams, D-32…D-36); RT98 minted D-26…D-29 (update matrix), RT137 minted D-30
(`recorderBundleID`); no reuse or renumbering.

### Blocking

- **`BLOCKING: B-8 recording privacy — resolved (RD-17) on 2026-12-14.`** The three fixtures
  `fixtures/kimicu-0.7.10/recording/disposition-map.json`, `…/redactor.json` and `…/secure-input.json`
  are committed and hashed. At RT102, if any is absent or `U-39`/`U-41`/`U-42` has no gate test, stop
  the epic at the last completed task, leave the branch green, and report the missing evidence. Do not
  encode a guessed enum, a guessed redactor rule, or a guessed secure-input policy (`docs/PARITY.md`
  B-8 resolved by RD-17; `PR-4`).
- **`BLOCKING: SIGN-1 signing credentials — the rollback rehearsal and the 1.0 release need a signed
  N and N+1.`** At RT105, if the six signing secrets or either identity variable
  (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are absent, or
  `packaging/check-signing.sh` fails, stop before the rehearsal and report the missing items
  (`docs/CI-AND-RELEASE.md` §11 `SIGN-1`; the combined `.p12` carries both Developer ID
  certificates; `docs/REVIEW-FINDINGS.md` "BLOCKING").
- **`BLOCKING: B-7 byte-layout evidence — U-20/U-22 must be closed at entry.`** If
  `fixtures/kimicu-0.7.10/ax/depth-bound.json` or `…/snapshot-payload-layout.json` is absent at entry,
  RT100 cannot audit the rows; stop and report the missing re-disassembly record (`docs/PARITY.md`
  B-7; `PR-3`).
- **`BLOCKING: B-10 doc-set and fixture commit — a clean clone must reproduce parity capture.`** If
  the plan set or `fixtures/kimicu-0.7.10/manifest.json` is untracked, stop before RT99; the audit is
  not reproducible from a clean clone (`docs/PARITY.md` B-10; `PR-2`).

### Risks

- **PR-1 — a row stays `unverified` at the exit.** Mitigation: RT99–RT103 audit every matrix
  independently; a residual row blocks the audit; the §Gate summary is read on the release commit.
- **PR-2 — a fixture is fabricated or self-asserting.** Mitigation: manifest SHA-256 plus
  `bash scripts/fixtures-verify.sh`; every fixture records the source-side assertion; byte-exact
  comparisons; the audit re-reads the fixture.
- **PR-4 — recording privacy is guessed.** Mitigation: the B-8 fixtures were captured 2026-12-14
  (RD-17) and precede RT102; a guessed raw enum is a finding; the epic stops on missing evidence.
- **PR-11 — rollback or update leaves the host broken.** Mitigation: RT105's forced-failure rehearsal;
  the previous bundle and journal are retained until one healthy session; the record is replayable.
- **PR-13 — the gate is green with nothing run.** Mitigation: `Gate success` is `if: always()`; the
  nextest and coverage count asserts; no `paths:` filter; no step-level `if:`; RT104 binds it.
- **PR-14 — golden-host drift makes fixtures unstable.** Mitigation: one golden host (adopted by
  `RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per `RD-27`,
  `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14, network
  on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and
  remain host-preparation/RT06 items; macOS 14 deployment floor), structural goldens, hashed manifest;
  re-capture on OS change; the default `macos-15` gate uses the platform seam, `test-platform` fake
  and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness,
  `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, while real-AX
  conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job. **Superseded
  (RT163, 2026-12-28):** the lane landed in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on
  the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27); first green
  `main` run CI `52227710399` (head `edfed53`); `O-13` and `OPEN-7` are closed.
- **PR-15 — a task spans four modules.** Mitigation: RT97–RT106 and appended RT134–RT147 stay one boundary each; a discovered
  split is a letter-suffixed addendum with no renumbering, reported in the PR.
