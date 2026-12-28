> Paste everything below the rule into the executing agent.

---

# RE10 — Parity closure and 1.0 hardening (Phase 10)

> **Status (2026-12-24): DONE — merged via PR #33 (squash `e6e56aa`; branch
> `topic/re10-parity-hardening` deleted).** On the branch, RT97–RT106 and appended RT134–RT147
> (14 tasks) were implemented; RT99–RT103 audit reports `docs/spikes/19`–`23` are committed; RT105
> rehearsal `docs/spikes/24-rollback-rehearsal.md` is PASS; `docs/PARITY.md` §Gate summary is 177
> rows — **144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`**; 57 fixtures; local gate
> 2026-12-24: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on,
> `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches
> (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests;
> `swiftformat --lint` 0/87; `swiftlint --strict` 0 violations; `cargo deny check`,
> `cargo machete`, `cargo hack check --rust-version --workspace`, `cargo doc` pass; 57 fixtures
> verify; UI registry/copy keys OK; release-binary unsigned-override `strings`/`nm` = 0; no
> `debug_tap` tap/feature markers in the default release binary; `todo!`/`unimplemented!`/`#[ignore]`
> scans clean. **PR head `41398ce`, PR-head CI run `51523835574` `Gate success` green; merged via
> PR #33 (squash `e6e56aa`; branch deleted).**

You own **RE10** as `tech-lead-program`, with `tech-lead-security` (RT98, RT102),
`tech-lead-release` (RT104, RT105) and `tech-lead-core` (RT99–RT103). RE10 is the product-level
cutover gate: it closes `docs/PARITY.md` to **0 `mismatch` and 0 `unverified`** over 177 rows, decides
the last blocking divergences, gates `debug_tap` behind a recorded decision, rehearses rollback and
coexistence on the golden host (adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host now
runs macOS 27.4 build 26D5036g per `RD-27`, `docs/spikes/25-golden-host-drift.md`; accepted
deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14
deployment floor),
and publishes a cutover record that contains only shipped
facts. It matters because 1.0 is a claim the repo must be able to prove; no row flips on prose, and
no doc claims a fact the tree cannot show.

This prompt and `docs/epic-task-sheets/RE10-parity-hardening.md` are a 1:1 pair: same epic, same tasks
`RT97`–`RT106` plus appended `RT134`–`RT147`, same trace ids `RFR-1`, `RFR-6`, `RFR-7`, `RFR-8`,
`RFR-9`, `RFR-10`, `RFR-11`, `RFR-12`, same gate. If they ever differ, the sheet is the authority for
scope and this prompt for execution order. The appended tasks were added under the 2026-12-24
change-control addendum (append-only; no renumbering; no letter suffix).

**Writer and coverage mandates.** Strict TDD, tests first, every task through the named writer:
`tdd-rust-writer` for Rust, `tdd-swift-writer` for Swift, `shell-code-writer` for shell,
`config-writer` for config, `docs-writer` for documents; PR fixes by `pr-fix-rust-writer` /
`pr-fix-swift-writer`. Rust coverage is **90% line and 90% branch**, non-zero raw counts, never
excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite.
The Swift shell carries no percentage floor; it is measured by the route snapshot suite, and the
~3,000-line budget is a design goal tracked in review (not a gate). The oracle is the pinned KimiCU 0.7.10 binary and the committed artifacts; the
runtime is the per-user service with no async runtime and no telemetry.

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`; `.sh` → `shell-code-writer`;
`.toml`/`.yml`/`.json` → `config-writer`; `docs/` → `docs-writer` (the epic owner signs the cutover
record). One writer per compile unit at a time.

## Read first (in order)

1. `README.md` — repository orientation. `AGENTS.md` does **not** exist at this revision (verified
   2026-12-11); if it lands before execution, it is read first and wins over this list.
2. `docs/PROJECTPLAN.md` — §1.1 (MVP and exclusions), §2.1–§2.2 (epic register, deliverables,
   depends-on), §3 "Phase 10 — Parity closure and 1.0", §4 "RE10 — Parity closure and 1.0 hardening"
   (`RT97`–`RT106`, `RT134`–`RT147`), §5.1–§5.9, §6 (risk register), §7.1, §7.3 (B-1, B-5, B-7, B-8, B-10 and the
   OPEN lines), §7.4.
3. `docs/ARCHITECTURE.md` — §1.1 (the RD register, `RD-1`…`RD-33` including `RD-2A`, `RD-4A`,
   `RD-5A`, `RD-17` (B-8), `RD-18` (B-1), `RD-19` (B-5/D-22), `RD-20` to `RD-22` (golden host,
   macOS 27.3 grant path, fine-grained permission posture), `RD-23` (D-23 typed render errors),
   `RD-24`/`RD-25` (UDS deadline/approval strictness), `RD-26` (Swift line budget),
   `RD-27` (golden-host drift), `RD-28` (single-lease mutual exclusion) and `RD-29`…`RD-33`
   (five input seams); new RD ids continue at the next free number),
   §4.1–§4.2 (crate graph, engine), §5.1, §7 (security), §7.5 (operator gate), §8 (install,
   coexistence, rollback), §9.
4. `docs/DESIGN.md` — §2.3 (disposition and the two target divergences), §3.2 (target layout), §3.4
   (async boundary), §3.5 (feature flags, including `debug-tap`), §6 (frozen data contract), §8
   (testing design), §9 (cutover and rollback), §11 (`Q1`…`Q15`). `Q15` (the macOS 27.3 System and
   App Protection Override deep link and grant-scope visibility) is an implementation-time `OPEN`
   owned by `cu-macos` and resolved in RE7 `RT71`; RE10 cites the recorded result and does not
   re-decide it.
5. `CODE_STRUCTURE.md` — **not present at this revision**. `docs/DESIGN.md` §3.2 is the file-placement
   authority; if `CODE_STRUCTURE.md` lands, it wins for placement and this prompt's design layout is
   reconciled in the same PR.
6. `docs/PARITY.md` — all ten matrices (§1–§10), §Gate summary, §Divergences (`D-01`…`D-37`),
   §Exclusions, §Unverified register (`U-01`…`U-54`), §Blocking (`B-1`…`B-11`), §Capture and
   promotion, §ID integrity.
7. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.2 (pins), §3 (workflow inventory), §4 (merge gate),
   §5.1 and §5.7–§5.10 (guard, publish, round-trip, signed checks, script interface), §8 (release
   checklist), §9 (local gate), §10 (rollback), §11 (`O-1`…`O-13`, `SIGN-1`).
8. `docs/REQUIREMENTS.md` — `R-01`, `R-02`, `R-08`, `R-20`, `R-28`, `R-107`, `R-108`, `R-114`, `R-115`
   (plus the `R-47` and `R-76` retired rows in the cutover cross-check).
9. `docs/REVIEW-FINDINGS.md` — the confirmed findings and the remaining blocker list.
10. `docs/runbooks/release-signing.md`, `docs/runbooks/local-development.md`,
    `docs/runbooks/permissions-and-tcc.md`, `docs/runbooks/protocol-compatibility.md`.
11. `docs/spikes/00-README.md` — the probe numbering and status vocabulary. The Phase-0 evidence
    records numbered 10–16 and 18 under `docs/spikes/` (`RT01`–`RT08`) must exist at entry; if any of the
    eight is absent, stop with `BLOCKING: Phase 0 / RE1 spike records — records 10–16 and 18 are missing`
    before any audit reads a fixture. Read the record for every fixture your audit touches.
    `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md` — the golden host
    (adopted by `RD-20` as macOS 27.3/26C60; now macOS 27.4/26D5036g per `RD-27`,
    `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14, network
    on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and
    remain host-preparation/RT06 items; macOS 14 deployment floor) and the grant state.
12. `mockups/src/screens/registry.ts`, `mockups/README.md` and the generated
    `docs/ui-control-registry.json` — the frozen UI contract for RT103.
13. **Source-oracle files (exact paths):** `artifacts/kimicu-uds-protocol.json`
    (SHA-256 `36245e3e83ed14057b7a4cbf00974dbcf906bf50a7b8a9678ff7dab442a0def9`),
    `artifacts/tool-dispatch-table.json` (`e193c8433de9595cef9d40a8e559096d9113b5bee8106b4a4fcc8567d3e02ea9`),
    `artifacts/tool-schemas.json` (`790f00a61ef1429a1976a10a84931a1ed98c4203e284741b804fd1de45310685`),
    `artifacts/key-functions.txt` (`b21bafdc599d367664b4de9cded2ab60d869efe0f89870b866eb81c7f4d63183`),
    `docs/source-inventory.md` (§Dispatch 158–192, §Per-tool contracts 194–217, §Input plane 363–427,
    §Record/replay 520–597, §Gaps 646–729), `docs/KIMICU-HOW-IT-WORKS.md` and
    `docs/REA-FINDINGS.md`; the read-only binary `/Applications/KimiCU.app/Contents/MacOS/kimi-cu`
    (Mach-O arm64, SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`).
14. **Source-oracle tests: none exist.** `docs/source-inventory.md` Gap 2 records that
    `git ls-files` contains no test, spec or fixture, and the source is a shipped binary. The oracle
    is the binary plus the four artifacts; every fixture must assert on the source side before it is
    written (`docs/PARITY.md` §Capture and promotion step 2). A self-asserting round-trip test is not
    evidence.
15. **Standards:** `~/.agents/standards/CODINGSTANDARDS-RUST.md`, `CODINGSTANDARDS-SWIFT.md`,
    `CODINGSTANDARDS-SHELL.md`, `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLELANG.md`.
16. **Rules:** `~/.agents/rules/global-hard-rules.md` (no hallucination, never defer work),
    `~/.agents/rules/coding-guidelines.md` (lean TDD, one 90% gate, the mocking rule).
17. This pair: `docs/epic-task-sheets/RE10-parity-hardening.md` (scope authority) and this prompt.

### UI contract (read first)

RE10's UI/update work (RT103, with RT104 and RT106 consuming the result) reads these six documents;
each is the authority for the clause named.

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

## Mission

**Outcome.** The `docs/PARITY.md` ten-matrix gate closes: 177 rows, 0 `mismatch`, 0 `unverified`,
every `fixed` row with an RD, a `D-nn` entry and a regression test in the gate; every active
requirement (`R-01`…`R-121` plus `R-108A`; 110 active; `R-47`/`R-76` excluded by design) cited by
at least one green test; `debug_tap` release-gated behind RD-19/D-22;
B-1 (RD-18), B-5 (RD-19/D-22) and B-8 (RD-17) decided and recorded; the rollback/coexistence
rehearsal recorded on the golden host (adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host
now runs macOS 27.4 build 26D5036g per `RD-27`, `docs/spikes/25-golden-host-drift.md`; accepted
deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14
deployment floor); the cutover record published with zero unproven
claims.

**Ordered deliverables.**

1. **RT97 — `debug_tap`, release-gated [PORT]** (`RFR-9`; rows `in18`/`U-34`). Port the session
   listen-only tap, mask `[1,2]` under `ANTON_CU_TAP_MOUSE_ONLY=1` else
   `[1,2,3,4,5,6,7,22,10,11,12]`, the `/tmp` log, the `seconds` auto-stop and the
   `tapCreateForPid failed for pid <pid>` failure text behind the `debug-tap` feature. `in18_debug_tap_availability`
   already existed and was green at `crates/cu-core/tests/integration/in.rs:67` (it stays in the
   default gate); RT97 adds the NEW cu-service test
   `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool` and NEW cu-macos `MacDebugTap`
   tests. Accept when those new tests are red first and green, a feature-off build does not expose
   the tool, no environment variable enables it in a release build (OPEN-3), and the policy is
   recorded in RD-19/D-22 (`in18` already `fixed`; U-34 retired). Writer `tdd-rust-writer`.
2. **RT98 — Resolve the blocking divergences [DOC]** (`RFR-6`). RD-17 (B-8), RD-18 (B-1) and
   RD-19/D-22 (B-5) are already registered (2026-12-14); audit those entries, carry B-3/B-11 forward
   unopened, retire U-11 when its RE5 test is green, and record every rejected option. Accept when each
   blocker has a decision, an RD, a `D-nn` entry or an explicit exclusion; every `fixed` row cites its
   RD; review confirms unique ids and no orphan citation (there is no automated docs gate; removed
   2026-12-21). Writer `docs-writer`.
3. **RT99 — UDS/result parity audit [TEST]** (`RFR-1`; the audited rows also exercise `RFR-2`,
   `RFR-3`, `RFR-4`, `RFR-5`, `RFR-6`; `U-01`…`U-19`). Re-run the rows independently
   of the phase suites, in the default gate, fixtures hashed, matrix 1–4 arithmetic restated, audit
   report under `docs/spikes/`. Accept when every named fixture exists and is hashed, every named test
   runs unfiltered, and a residual row blocks the audit. Writer `tdd-rust-writer`.
4. **RT100 — Observation/screenshot parity audit [TEST]** (`RFR-7`, `RFR-8`; `U-20`…`U-28`). A
   one-level depth difference and a payload-offset difference must fail a fixture-backed assertion,
   not a comment; matrix 5–6 totals restated. Writer `tdd-rust-writer`.
5. **RT101 — Input parity audit [TEST]** (`RFR-9`; `U-29`…`U-36`, `U-50`). Every fixture is an event
   trace or byte capture; the no-auto-repeat static test passes; matrix 7 totals restated. Writer
   `tdd-rust-writer`.
6. **RT102 — Recording parity audit [TEST]** (`RFR-10`; `U-37`…`U-42`). A private-browsing/redaction
   fixture proves the privacy behaviour; a guessed raw enum is a finding; fixtures are synthetic only;
   matrix 8 totals restated. The three privacy fixtures were captured 2026-12-14 (RD-17); if any is
   absent, stop on the B-8 `BLOCKING:` line. Writer `tdd-rust-writer`.
7. **RT103 — UI/update parity audit [TEST]** (`RFR-11`; `U-46`, `U-48`, `U-49` retired). Route heights
   come from the mockup measurements; update-state and journal schemas are pinned; the desktop-access
   file keeps the `RD-14`/D-21 versioned envelope. Writer `tdd-swift-writer`; the Rust schema re-run
   executes the existing RT93/RT95 tests and does not re-author them.
   UI inputs: `docs/ui/UI-INVENTORY.md`, `docs/ui/UI-GEOMETRY.md`, `docs/ui/UI-DATA-MAP.md`,
   `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-GAP-REGISTER.md`.
8. **RT104 — 1.0 dependency sweep [INFRA]** (`RFR-1`; `R-01`, `R-02`, `R-115`). Run and pin the
   no-TCP/no-telemetry scan, `cargo deny`, `cargo machete`, the 90/90 coverage gate and
   UI-registry drift; assert the unsigned override is absent with the `docs/CI-AND-RELEASE.md` §5.9
   `strings`/`nm` rows; resolve `O-1`…`O-6` and `O-10`. Add no job. Writer `config-writer`.
   UI-registry drift is read against `docs/ui/UI-INVENTORY.md`.
9. **RT105 — Rollback rehearsal [TEST]** (`RFR-12`; `R-107`, `R-108`). On the golden host (adopted by
   `RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per `RD-27`,
   `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14, network
   on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and
   remain host-preparation/RT06 items; macOS 14 deployment floor), install N, update to N+1, force a
   rollback, uninstall/reinstall, run side-by-side with the original without shared state; record the
   commands and evidence under `docs/spikes/`. Accept when
   rollback restores the bundle and agent, leaves the state directory intact, marks an interrupted
   recording `interrupted`, and uninstall removes the agent. Stop on the `SIGN-1` `BLOCKING:` line if
   the credentials are absent. Writer `shell-code-writer`.
10. **RT106 — Cutover record [DOC]** (`RFR-12`). Publish the §Gate summary (zero mismatch, zero
    unverified), the RD/divergence index, the shipped-state `README.md`/`STATUS.md` correction and the
    1.0 release notes. Accept when every active `R-id` is cited by a green test, the two retired rows
    are excluded by design, and no unfinished-work marker remains. Writer `docs-writer`.
    UI facts in the record come from `docs/ui/UI-GAP-REGISTER.md` and `docs/ui/UI-INVENTORY.md`.

**Appended tasks (2026-12-24 change-control addendum; RT134–RT147, append-only, no renumbering).**

| Task | Scope | RFR | Writer |
|---|---|---|---|
| `RT134` | Launch-agent failure surfacing (`AgentRegistrationStatus`, App.swift announce/log, copy key) | `RFR-12` | `tdd-swift-writer` |
| `RT135` | Update-state + update-matrix closure (`up04`/`up10`/`up07`/`launchd`) | `RFR-12` | `tdd-rust-writer` |
| `RT136` | Fence single-lease mutual exclusion (RD-28/D-31) | `RFR-12` | `tdd-rust-writer` |
| `RT137` | PARITY recording selectors/`consentSource`/`recorderBundleID` (D-30) | `RFR-10`; `RFR-12` | `docs-writer` |
| `RT138` | Protocol-compatibility G-14 | `RFR-12` | `docs-writer` |
| `RT139` | Release workflow hardening | `RFR-12` | `config-writer` |
| `RT140` | Release docs reconciliation | `RFR-12` | `docs-writer` |
| `RT141` | Settings read path + admin comments + stale-identifier scan | `RFR-10`; `RFR-12` | `tdd-rust-writer` |
| `RT142` | README Install + mockups runbook | `RFR-12` | `docs-writer` |
| `RT143` | Golden-host drift RD-27 + RE9 exit-box disposition (RD-28) | `RFR-12` | `docs-writer` + `shell-code-writer` |
| `RT144` | PARITY `up10` rationale + proposed D-entries (D-26–D-29) | `RFR-12` | `docs-writer` |
| `RT145` | Carry-over sweep (paired artifacts, 110 count, jq alignment, OPEN dispositions) | `RFR-12` | `docs-writer` |
| `RT146` | Four match-row limitation closures (C1) | `RFR-7`; `RFR-8` | `tdd-rust-writer` |
| `RT147` | Release shell-script hardening | `RFR-12` | `shell-code-writer` |

**Epic exit.** All 24 tasks (`RT97`–`RT106` plus appended `RT134`–`RT147`) done; the §Gate summary
reads 0/0 over 177 rows; every `fixed` row has an RD, a D-entry and a regression test; 110/110 active
requirements (`R-01`…`R-121` plus `R-108A`; `R-47`/`R-76` retired/excluded by design) are covered;
the audits are committed and green; `debug_tap` is release-gated by an RD; the release commit passes
the no-TCP, no-telemetry,
no-unsigned-peer and 90/90 gates; the rehearsal record is committed on the golden host (adopted by
`RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per `RD-27`,
`docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS 14, network on,
daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain
host-preparation/RT06 items; macOS 14 deployment floor); the
cutover record is published.

**Entry condition.** Phases 1–9 Exit; `Gate success` green on `main`; the 42 plan-stage `unverified`
rows already closed by their phase suites; B-7 closed by RT01/RT02; B-8 resolved by RD-17 (the three
privacy fixtures were captured 2026-12-14 and their RE8 tests close U-39/U-41/U-42); B-10 closed
(doc set and `fixtures/kimicu-0.7.10/manifest.json` committed, `bash
scripts/fixtures-verify.sh` green offline); `SIGN-1` resolved before RT105 (the six CI secrets and
both identity variables `DEVELOPER_ID_APPLICATION_IDENTITY` and `DEVELOPER_ID_INSTALLER_IDENTITY`;
the combined `.p12` carries both Developer ID certificates); the golden host is reachable (adopted by
`RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g per `RD-27`,
`docs/spikes/25-golden-host-drift.md`) with the recorded accepted deviations from the macOS 14
recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items), macOS 14 as the
deployment floor; `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`; the macOS
27.3-and-later per-app Choose App grant path under Privacy and Security -> System and
App Protection Override, `RD-21`/`RD-22`, with grants following the LaunchServices-launched signed
bundle); the default `macos-15` gate uses the platform seam, `test-platform` fake and committed
fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness,
`AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX
conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job; the planned
self-hosted `tcc-integration` lane on `anton-tcc-arm64` is reachable. If any entry condition is false, stop with a
`BLOCKING:` line — do not fabricate a pass.

**Supersession note (2026-12-28):** the `tcc-integration` lane is no longer "planned": the job
landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`), the runner `markmacmini-2` is
registered and online since 2026-12-27 (`anton-tcc-arm64`), the first green lane run on `main` is CI
run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), and pre-merge
`workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) was green including the lane
(`O-13` RESOLVED, `OPEN-7` CLOSED). The planned-lane wording above is the historical RE10 record;
RE10's own `OPEN-7` (B-1 resolution shape) is unrelated and unchanged.

## Rules of engagement

**Plan mode first.** Before editing, produce a plan that contains: (a) the read set above, confirmed
line by line; (b) the task order `RT97` → `RT98` → `RT99` → `RT100` → `RT101` → `RT102` → `RT103` →
`RT104` → `RT105` → `RT106`; (c) for each task the files it will touch and the exact failing test or
check that starts it; (d) the fixtures it reads and their manifest entries; (e) the RD ids it will
append (RT97 first, RT98 after, ascending, no reuse); (f) every `OPEN:` below with the chosen option
and its evidence; (g) the `BLOCKING:` checkpoints it will hit; (h) the gate commands from §Validation
gate. Do not write code or docs before the plan is recorded.

- **Branch:** `topic/re10-parity-hardening`, cut from `origin/main`. One PR for `RT97`–`RT106` plus
  appended `RT134`–`RT147`; never commit to `main`; squash-merge and delete the branch. The 1.0
  version bump is its own PR, never part of this one and never at tag time.
- **Per-task agent tag and serial writes.** Every task lands through its named writer. One writer at a
  time inside a compile unit: `cu-core`, `cu-macos`, `cu-service`, `apps/AntonCU`, `docs/`. RT99 →
  RT100 → RT101 → RT102 are serial (they share Rust test modules); RT103 may run beside them because
  `apps/AntonCU` is disjoint, but its Rust-side re-run waits. RT98 lands before the audits so a
  `fixed` row already has its RD and D-entry.
- **`OPEN:` handling.** Each `OPEN` below is a decision the source tree does not settle. Choose the
  option the source behaviour and repo constraints imply, record the choice and its evidence in the PR
  body, and update any changed contract (`docs/ARCHITECTURE.md` §1.1, `docs/PARITY.md`,
  `docs/DESIGN.md`, `docs/PROJECTPLAN.md`) in the same PR. An `OPEN` is never closed by silence.
  - **OPEN: which file names do the audit and rehearsal records use (OPEN-1)?** — Options: continue
    the `NN-<slug>.md` numbering from 19 under `docs/spikes/` (the Phase-0/RE2 evidence records occupy
    10–18 and the Phase-0 probes must exist at entry), or one report per task with a task suffix. —
    Evidence: `docs/spikes/00-README.md`.
    — Fallback: continue from 19.
    — **Resolved (2026-12-24):** continued from `19` — `19`–`23` audit reports, `24` rollback
    rehearsal, `25` golden-host drift, `26` input-seam recovery; mapping recorded in the PR body.
  - **Resolved: RD id allocation (OPEN-2).** RD-17 (B-8), RD-18 (B-1) and RD-19 (B-5/D-22) are
    allocated in ascending order; no id was reused.
  - **OPEN: how is `debug_tap` enabled in a release build (OPEN-3)?** — Options: the feature is the
    only gate and the environment variable is compiled out of release, or the variable is honoured in
    non-release builds only. — Evidence: `docs/PROJECTPLAN.md` RT97; `docs/DESIGN.md` §3.5. —
    Fallback: feature-only, with the design sentence corrected in the same PR.
    — **Resolved (2026-12-24):** option (a) — the `debug-tap` feature is the only gate; no
    environment override exists in release; `docs/DESIGN.md` §3.5 carries the corrected sentence;
    recorded in RD-19/D-22.
  - **The fixture verifier — settled, not open (OPEN-4): `scripts/fixtures-verify.sh`.** Both
    `docs/PROJECTPLAN.md` RT07/Phase 0 Exit and `docs/PARITY.md` §Oracle pin name it; `RT07` commits that
    single path. — No option is left: every gate command here uses `scripts/fixtures-verify.sh`.
  - **OPEN: where does the cutover record live (OPEN-5)?** — Options: a new `docs/CUTOVER.md`, or
    `docs/PARITY.md` §Gate summary plus `README.md`, `STATUS.md` and the generated release notes. —
    Fallback: the second option; no new doc invented.
    — **Resolved (2026-12-24):** the second option — no new `docs/CUTOVER.md`; the `STATUS.md`
    `## Cutover record (1.0)` section quotes `docs/PARITY.md` §Gate summary, plus `README.md`,
    `STATUS.md` and the release notes generated at the tag.
  - **OPEN: how are both `debug-tap` feature states proven without a feature-off test (OPEN-6)?** —
    Options: the default-gate test asserts the feature-off contract and a second unit test asserts the
    availability predicate for both states, or the feature-on run is a recorded local audit. —
    Fallback: the first option; do not add a CI job.
    — **Resolved (2026-12-24):** the first option — default-gate feature-off test
    (`test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool`, with
    `in18_debug_tap_availability`) and a unit test for both feature states; no new CI job.
  - **Resolved: B-1's resolution shape (OPEN-7).** RD-18 registers the recovered 128-entry
    Surface-keyed tracker with oldest-revision eviction and session scope; `U-11` retires when its
    RE5 `RT55` gate test is green.
  - **OPEN: what evidence proves audit independence (OPEN-8)?** — Options: a clean-checkout run of the
    default gate on the audit commit, or a re-run with the test list recorded. — Fallback:
    clean checkout, with the exact test list quoted in the report.
    — **Resolved (2026-12-24):** clean checkout plus `cargo nextest run --locked`, with the exact
    test list quoted in each audit report (`docs/spikes/19`–`23`).
  - **`Q15` (`docs/DESIGN.md` §11) — System and App Protection Override deep link and grant-scope
    visibility.** This is an implementation-time `OPEN` from `DESIGN.md`, owned by `cu-macos` and
    resolved in RE7 `RT71`: the golden-host verification records the observed pane URL or the Privacy
    and Security root fallback, and scope visibility is recorded as a limitation if no public probe
    exists. RE10 audits the recorded result in RT103/RT106 and invents neither a URL nor an API.
    — **Resolved:** Q15 remains resolved by RD-21/RD-22 (RE7 `RT71`, Privacy and Security root
    fallback; no deep link or scope-probe API invented).
  - **OPEN-A/OPEN-B dispositions (2026-12-24).** **OPEN-A** (input-seam disposition): resolved by the
    Phase-0 recovery gate — each of the five seams recovered or explicitly frozen from evidence
    (`docs/spikes/26-input-seam-recovery.md`), never guessed (`U-31`/`U-33`/`U-51`/`U-52`/`U-53`
    `fixed` under RD-29…RD-33 / D-32…D-36). **OPEN-B** (exact D-numbering): resolved as decided in
    review — RD-27 (golden-host drift), RD-28 (single-lease mutual exclusion, D-31), RD-29…RD-33
    (five input seams, D-32…D-36); RT98 minted D-26…D-29, RT137 minted D-30 (`recorderBundleID`);
    no reuse or renumbering.
- **`BLOCKING:` handling.** Stop the epic, leave the branch green at the last completed task, and
  report the exact decision or dependency. Never guess, stub, park the work, or convert it to prose.
  The checkpoints are: `SIGN-1` credentials absent at RT105; B-7 fixtures absent at entry/RT100; B-10
  doc-set or manifest untracked at entry/RT99. (B-8 is resolved by RD-17 and its fixtures were captured
  2026-12-14; a missing fixture at RT102 still stops the epic.)
- **Do not invent APIs.** Mirror the source names and semantics verbatim: `debug_tap`, the mask
  values, the failure string, `session.started`/`session.ended`, `events.jsonl`, `session.json`,
  `recording_task_id`. A wire-visible name is a contract and is never renamed. New file paths come
  from `docs/DESIGN.md` §3.2; new ids append and are never renumbered.
- **Change control.** A scope change updates `docs/PROJECTPLAN.md` and the design decision list in the
  same PR. A discovered task split is a letter suffix with the next free trace number, recorded as
  "letter-suffixed addendum — no existing id was renumbered"; it is not a re-scope of `RT97`–`RT106`
  or the appended `RT134`–`RT147`.

## Development standards

- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV `[workspace.package] rust-version`
  (edition-2024 floor 1.85); branch coverage on the pinned dated nightly `nightly-2026-12-01` with
  `llvm-tools-preview`; Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2. Never a floating channel.
- **Unsafe and panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`. `cu-macos` is the
  only crate with FFI (`CGEventTapCreate`, the SkyLight `dlopen`/`dlsym` bundle); every block has a
  named justification and a SAFETY comment, and no new `unsafe` lands without an RD. No
  `unwrap`/`expect`/`panic` in library code.
- **Errors:** typed errors from `crates/cu-core/src/error.rs` (transport, policy, tool, platform); no
  stringly library error; no error frame to an unauthenticated peer; a missing permission, symbol,
  signature or stale reference fails typed (`R-08`).
- **Banned crates (repeated, not summarised):** any HTTP server crate, any telemetry/analytics/
  event-upload crate, any crate that opens a TCP or UDP listener, any async runtime, and any crate
  that would resolve to a browser-bridge relay or a playback engine (`RD-7`, `RD-10`;
  `docs/CI-AND-RELEASE.md` §4.2 step 6; `docs/PARITY.md` §Exclusions).
- **Dependencies:** library first, exact pins, promote on first use in the same PR, `Cargo.lock`
  committed, `--locked` on every gate command.
- **Clocks and crypto:** the injected `crates/cu-core/src/clock.rs` monotonic clock; no `SystemTime`
  in library code; constant-time token compare (`secure_eq`); no secret logged, printed or written to
  an audit record; the debug tap logs event metadata only, never field text.
- **TDD placement and naming:** Rust tests beside the module or under `tests/`, with the `uds::`,
  `ax::`, `shot::`, `in::`, `rec::`, `ui::`, `up::` prefixes the parity rows name; Swift snapshot
  tests in `apps/AntonCU`; one behaviour per test and a failure that names the contract constant. A
  test that is `#[ignore]`d, filtered, feature-gated off or `continue-on-error` does not exist.
- **Security:** no new listener, no telemetry, no unsigned override in the release binary (`R-114`),
  the `debug-tap` feature off by default and not enableable by environment in release, and no fixture
  containing user data.
- **Copyright:** every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`.
- **Fixture discipline:** fixtures are captured from the pin, committed under
  `fixtures/kimicu-0.7.10/<area>/`, hashed in `fixtures/kimicu-0.7.10/manifest.json`, and compared at
  the row's declared fidelity class (`docs/PARITY.md` §Fidelity classes). No fixture is authored from
  `main`, a branch, a date or "latest"; a changed binary SHA-256 invalidates every runtime fixture.

## Validation gate

Run the local gate exactly as `docs/CI-AND-RELEASE.md` §9 defines it; do not improvise, reorder or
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

# 9: Swift shell (two SwiftPM test runs, both required: app package + ShellKit/route snapshots)
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
# O-14: the route snapshot suite and package tests live in the ShellKit package (two runs, both required).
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

Then the RE10-specific assertions:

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

Assertion F is reviewed, not scripted: read `docs/PARITY.md` §Gate summary on the audit commit; the
total row must read `177` rows with `0` `mismatch` and `0` `unverified`, and the cutover record quotes
it verbatim. No script parses that table because none exists in the repo; an invented parser is not
evidence.

Every command in both blocks must exit 0 under `set -euo pipefail`. C requires a match: a zero match
for `in18_debug_tap_availability` fails it. D requires the scan to find nothing, and a hit exits
non-zero. In E the expected `grep -c` value is `0` for both symbols.

## Definition of done

**Status (2026-12-24): DONE — merged via PR #33 (squash `e6e56aa`; branch `topic/re10-parity-hardening` deleted).** RT97–RT106 plus
appended RT134–RT147 are implemented and landed; `docs/PARITY.md` §Gate
summary is 177 rows — 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`; 57 fixtures; local
gate 2026-12-24: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58%
branches (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests; RT105
rehearsal PASS (`docs/spikes/24-rollback-rehearsal.md`). **PR head `41398ce`, PR-head CI run
`51523835574` `Gate success` green; merged via PR #33 (squash `e6e56aa`; branch deleted).** All
boxes below are met.

- `RT97`–`RT106` and appended `RT134`–`RT147` are all done, each through its named writer, each with
  its named test or check red first and green.
- Every parity row the epic owns reads `match` or `fixed`, each citing its fixture and its gate test;
  the ten-matrix total is 177 rows with 0 `mismatch` and 0 `unverified`; every `fixed` row cites an RD,
  a `D-nn` entry and a regression test.
- The audit reports (RT99–RT103) and the rehearsal record (RT105) are committed under `docs/spikes/`
  and independently reproducible from a clean checkout; the rehearsal is recorded on the golden host
  (adopted by `RD-20` as macOS 27.3 build 26C60 arm64; the host now runs macOS 27.4 build 26D5036g
  per `RD-27`, `docs/spikes/25-golden-host-drift.md`; accepted deviations macOS 27.3/26C60 vs macOS
  14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not
  accepted and remain host-preparation/RT06 items; macOS 14 deployment floor).
- Coverage is ≥90% line **and** ≥90% branch with non-zero raw counts on the release commit; the only
  exclusion is `src/main.rs`; the Swift route snapshot suite passes (the ~3,000-line budget is a design goal tracked in review, not a gate).
- `Gate success` is the only required context and is green; the gate jobs run on `macos-15`, and
  `core-linux` on `ubuntu-24.04-arm` is optional and informational (not a `needs:` of `gate`; its
  failure does not block); no new job, no trigger filter, no new `continue-on-error`, no step-level
  `if:` on a gate step.
- The containment gates pass: no TCP/UDP listener, no telemetry, no unsigned-peer override in the
  release binary, no `NWListener`/`NWConnection` in the shell.
- `debug_tap` is release-gated behind a recorded RD, absent from a default build, and not enableable by
  environment in release.
- B-1 (RD-18), B-5 (RD-19/D-22) and B-8 (RD-17) are decided and recorded; B-3 and B-11 are untouched; no blocker is left as prose.
- The workspace `README.md` and `STATUS.md` describe the shipped state; a crate without a README is not
  given one by this epic, and no doc claims a not-yet-built fact.
- No `BLOCKING:` line is open, no `todo!()`/`unimplemented!()` exists in `crates/`, and no placeholder
  marker remains in the shipped docs.

## Finish

Hand back:

1. The branch `topic/re10-parity-hardening` and the PR link, with the PR body carrying the task
   checklist (`RT97`–`RT106` plus appended `RT134`–`RT147`), each trace id, the allocated RD ids and rejected options, every `OPEN`
   decision with its evidence, the fixture hashes, the audit report paths, the parity delta before and
   after, the `Gate success` run URL on the PR head, the coverage line and branch percentages with
   their raw counts, the rehearsal record path, and the release run id if a release was rehearsed.
2. The pinned toolchain, stated once: Rust `1.100.0`, edition 2024, MSRV `[workspace.package]
   rust-version`, nightly `nightly-2026-12-01`, and the Swift/Xcode pin from
   `docs/CI-AND-RELEASE.md` §2.2.
3. The stable seams the next phase depends on: the `debug_tap` feature gate, the RD register appended
   at `docs/ARCHITECTURE.md` §1.1, the parity summary arithmetic, and the audit/rehearsal record
   numbering.
4. Parity evidence: the §Gate summary quoted verbatim (177 rows, 0 mismatch, 0 unverified), and for
   every `fixed` row its RD, `D-nn` and regression test.
5. The open decisions that remain `OPEN` with the option chosen and its evidence — never an unrecorded
   choice.

If a `BLOCKING:` line is hit, hand back instead: the exact blocker (`SIGN-1`, `B-7` or `B-10` as
named in the sheet; a missing B-8 fixture also stops RT102/RE8), the last green commit SHA, the branch
left green at the last completed task, and the precise decision or credential needed to continue. Do
not continue past a blocker, do not stub it, and do not describe unfinished work as done.
