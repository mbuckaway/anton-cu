# RE1 — Walking skeleton (Phase 0 + Phase 1) — epic task sheet

**Pairing.** This sheet pairs 1:1 with `docs/execution-prompts/RE1-walking-skeleton.md`. Same epic,
same tasks `RT01`–`RT16` plus `RT16A`, same trace ids. A change to one side is a change to both in the
same PR.

| Field | Value |
|---|---|
| Epic | `RE1` — Walking skeleton (epic register: `PROJECTPLAN.md` §2.1) |
| Phase(s) | 0 — de-risk spike gate; 1 — walking skeleton (`PROJECTPLAN.md` §3, Phase 0 and Phase 1) |
| Milestone | `M0` (Phase 0 gate) → `M1` (walking skeleton) (`PROJECTPLAN.md` §7.1) |
| Size | XL — 17 tasks, one writer-day each (T-shirt estimate, not a date) |
| Owner role(s) | `tech-lead-re` (Phase 0 probe execution) with `cu-core` and `cu-macos` reviewers; `tech-lead-core` (Phase 1) |
| Status | **DONE — merged to `main` via PR #14.** `RT01`–`RT16` and `RT16A` landed: `crates/` (`cu-core`, `cu-macos`, `cu-service`), `apps/AntonCU`, `.github/workflows/ci.yml`, `scripts/fixtures-verify.sh`, the `fixtures/kimicu-0.7.10/` tree and `docs/spikes/` records `10`–`17` exist; `Gate success` passed and the branch was deleted. The oracle is re-pinned to KimiCU 0.7.10 (`RT16A`, captured 2026-12-13, 21 tools) |
| Topic branch | `topic/re1-walking-skeleton` |
| Plan refs | `PROJECTPLAN.md` §1 (fixed vocabulary), §1.2, §2.1, §2.2, §3 (Phase 0, Phase 1), §4 (RE1, `RT01`–`RT16`, `RT16A`), §5.1–§5.7, §5.8, §6 (`PR-1`–`PR-15`), §7.1–§7.4; `ARCHITECTURE.md` §1.1 (`RD-1`, `RD-2`, `RD-2A`, `RD-5`, `RD-5A`, `RD-7`, `RD-11`), §2, §3, §4.1, §5.1, §5.3, §6 (Flow 1), §7.3–§7.5, §9.2, §9.4; `DESIGN.md` §2.3, §3.1–§3.5, §5.2, §6.1–§6.3, §6.7, §7, §8.1–§8.3, §9.2, §10, §11 (`Q1`–`Q5`, `Q14`); `PARITY.md` §Oracle pin, §Fidelity classes, §RFR register, §1 (`uds01`–`uds12`, `uds26`, `uds32`, `uds34`–`uds36`), §3 (`sch01`, `sch26`–`sch28`), §4 (`res03`), §Divergences (`D-01`, `D-03`, `D-06`), §Unverified register (`U-01`–`U-11`, `U-20`, `U-22`, `U-34`, `U-48`, `U-50A`–`U-50F`), §Blocking (`B-1`, `B-5`, `B-7`, `B-8`, `B-10`), §Capture and promotion, §ID integrity; `CI-AND-RELEASE.md` §1, §2.1, §2.2, §3.1, §4.1–§4.5, §9, §11 (`O-1`–`O-7`, `O-10`, `O-12`); `source-inventory.md` 21–149 (control plane), 165–217, 198; `ANTON-CU-DESIGN-AND-FLOW.md` §1.4, §3, §4.2, §14, §15; `docs/runbooks/local-development.md`; `docs/runbooks/protocol-compatibility.md` §1–§3; `docs/KIMICU-HOW-IT-WORKS.md` (historical 0.7.6 behaviour, cited as history only) |

## 1 Objective & outcome

**Outcome.** One job runs end-to-end through every layer it will ever cross: a real SwiftUI shell
connects to a real per-user service over the real `ANTON-CU-UDS-1` socket, completes `hello`, invokes
`list_apps` with a positive `deadline_ms`, receives the typed result envelope
(`id`/`request_id`/`session_id`), and renders the service status and the app count. The same flow is
the gate test `-P integration: ws01::ws01_hello_invoke_list_apps`, and `Gate success` is the only
required check on `main`. Before any of that, Phase 0 closes the de-risk spike gate: eight probes,
their fixtures, an offline verifier, and a recorded decision or `BLOCKING:` for each evidence gap they
touch (`PROJECTPLAN.md` §1 fixed vocabulary, §3 Phase 0/Phase 1, §2.2 `RE1` deliverables).

**Owned units** (epic register `PROJECTPLAN.md` §2.1; module map `ARCHITECTURE.md` §4.1 and
`PARITY.md` `target_impl` cells):

| Unit | Owns in this epic | Row-level paths (`PARITY.md` `target_impl`) |
|---|---|---|
| Workspace root | `Cargo.toml` `[workspace.package]`, `rust-toolchain.toml`, `Cargo.lock`, `deny.toml`, `clippy.toml`, `.config/nextest.toml`, `.github/workflows/ci.yml` | — (`RT09`, `RT10`) |
| `cu-core::uds` | `FrameCodec` and `MAX_BODY`; connection read/write with the 64 KiB receive and EAGAIN budget; result envelope; snake_case `WireKeys` and `RpcId`; `hello`; `invoke` admission; typed refusals | `cu-core/src/uds/{frame,conn,response,dispatch,handshake,invoke,json}.rs` |
| `cu-core::paths` | `InstallPaths` — state root 0700, `runtime.sock`/`runtime.token`/`runtime.sock.lock` 0600, `ANTON_CU_DATA_DIR` override | `cu-core/src/paths.rs` |
| `cu-core` traits | the six platform traits (Observation, Capture, Input, Permissions, Process and windows, Security and installation) plus clock and path traits; the `test-platform` fake | — (no parity row; the traits land in `cu-core`, and `DESIGN.md` §3.2 governs the modules that implement them from RE2) |
| `cu-core::tools::list_apps` | `Args` (`running_only` default `false`) and the `ListAppsResult` envelope for the one implemented tool | `cu-core/src/tools/list_apps.rs` |
| `cu-service` | the `anton-cu` binary, the `service` verb, bind/chmod/accept, the start line, and the `list_apps` handler at the engine edge | `cu-service/src/{main,server}.rs`, `cu-service/src/handlers/list_apps.rs` |
| `cu-macos::apps` | process and window resolution for `list_apps`: workspace scan, running set, dedupe, sort, pid 0 for a not-running app | `cu-macos/src/apps.rs` |
| `apps/AntonCU` | `Package.swift`, `MenuBarExtra` status item, `NSPanel` shell, `UDSClient` actor, the status card, the smoke test | `apps/AntonCU` (the Swift package; the internal file layout is the package's own) |
| Evidence | `docs/spikes/00-README.md` plus records 10–16 and 18, `fixtures/kimicu-0.7.10/**`, `fixtures/kimicu-0.7.10/manifest.json`, `scripts/fixtures-verify.sh` | — (`RT01`–`RT08`) |

`DESIGN.md` §3.1 puts "UDS framing, the accept/server loop" in `cu-service` while `PARITY.md`
`target_impl` puts `FrameCodec`, `read_available`, `write_frame_with` and the envelope in
`cu-core::uds`. The row cells are the obligation the gate reads, so this epic lands the frame/connection
state machine in `cu-core::uds` generic over `Read + Write`, and `cu-service` owns only the binary,
bind, accept and handler wiring. The prose is reconciled in the same PR — `OPEN: RE1-LAYOUT` in §12.

**Delivered at exit** (`PROJECTPLAN.md` §2.2): the 0.7.10 oracle re-pin and the re-captured artifacts
carrying 21 tools (`RT16A`); Cargo workspace and Swift package; `docs/spikes/`
Phase-0 evidence set and `scripts/fixtures-verify.sh`; `.github/workflows/ci.yml` with the `Gate success`
aggregator; `FrameCodec`, `hello`, `invoke`, `list_apps`; shell status card; the `ws01` gate test.

**Non-goals — this epic must not deliver them.**

- Any tool other than `list_apps`. `hello.methods` advertises the frozen 21-name catalog in enum
  order with `debug_tap` omitted in the default/release build (20 names; 21 with the `debug-tap`
  feature, RD-19/D-22), and the dispatcher refuses the other 19 with a typed error. The catalog, the 20 schemas and the alias map are `RT17`
  (`RE2`); the other handlers are `RE2`–`RE4`, and the three `*_system_state` handlers are `RT17A`
  (`RE2`) — a dependency note only, since RE1 freezes their names and schemas and implements none.
- `cancel`, `finish_cell`, deadlines beyond the positive-`deadline_ms` gate, the approval policy, the
  admin tier and the MCP stdio front-end (`RE5`, `RT48`–`RT58`). The shell must not call `status.get`
  in this epic: it is an admin op that does not exist until `RT53`.
- Peer signature policy, the 32-byte audit token and `SecCode` evaluation (`RT51`, `RE5`). RE1 binds a
  0600 socket and compares the token; it does not add `cu-macos::codesign`.
- Observation beyond `list_apps`: no AX read, no snapshot, no lease, no capture, no input, no
  recording, no launch agent, no install, no release or signing (`RE2`–`RE9`).
- Any TCP/UDP/loopback listener, any telemetry, analytics, crash reporting, remote config or update
  poll (`RD-7`), any async runtime (`DESIGN.md` §10), any NSXPC or Mach service (`RD-2`).

**Addendum.** One letter-suffixed task was added by change control: `RT16A` (oracle re-pin and 21-tool
contract) sits after `RT16`. The epic is `RT01`–`RT16` plus `RT16A` (`PROJECTPLAN.md` §4, 17 tasks;
§5.7 counts `RE1` at 17, total 123). No existing id was renumbered and no trace id was added, so the
frozen range stays contiguous.

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`; `.sh`
(`scripts/fixtures-verify.sh` and the `RT16A` re-capture probe) → `shell-code-writer`;
`.toml`/`.yaml` (`Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `clippy.toml`, `ci.yml`,
`.config/nextest.toml`) → `config-writer`; `docs/`, `fixtures/`, `artifacts/` and the parity-row flips →
the epic owner. No task's code is written by the epic owner.

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE1 consumes three of the ten frozen `docs/ui/` build-contract documents (`R-92`;
`PROJECTPLAN.md` §2.3). They bind the shell task (`RT15`), not the probes or the service tasks. Cite
them; do not restate them, and do not add a control, a height or a copy key here — RE11 keeps this
reference graph current and verifies these references by review; there is no automated docs gate
(removed 2026-12-21).

| Document | What it governs | Used for in RE1 |
|---|---|---|
| `docs/ui/README.md` | the index and authority order, the document map, naming rules, the non-negotiable security posture, evidence labels and the change process for the contract | the authority order and the presentation-only, local-only posture `RT15` must hold: no tool logic, no second protocol |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy and display clamping, backed by `docs/ui/ui-measurements.json` | the panel and card measurements that bound `RT15`'s `NSPanel` and status card; RE1 builds no route stack |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, owner, origin, default, states, visibility, enablement, action and copy key. Generated from the control spec; never hand-edited | the frozen control ids, roles and states any shell surface must reuse rather than invent, so `RT15` forks no id and adds no control |

**Phase 0 entry — all must be true before `RT01`/`RT07` starts.** Each item is checkable; a missing
item is reported as `BLOCKING:` (§12), never worked around.

1. **The evidence set is present and committed at the pin** (`PROJECTPLAN.md` §3 Phase 0 Entry;
   `PARITY.md` §Oracle pin, §Blocking `B-10`).
   Check: `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` exits 0;
   `shasum -a 256 artifacts/kimicu-uds-protocol.json artifacts/tool-dispatch-table.json
   artifacts/tool-schemas.json artifacts/key-functions.txt` matches the four pins;
   `shasum -a 256 /Applications/KimiCU.app/Contents/MacOS/kimi-cu` equals
   `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`.
   The installed KimiCU must report `CFBundleShortVersionString` 0.7.10 and that sha256. The
   2026-12-13 re-pin landed by `RT16A` is the only gate build. The check is
   `/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString'
   /Applications/KimiCU.app/Contents/Info.plist`; any other build stops the epic with
   `BLOCKING: ORACLE-BUILD` in §12.
   `git status --short` must be clean: the plan set, `docs/runbooks/`, `docs/diagrams/`,
   `docs/spikes/` and `scripts/gen-ui-registry.mjs` are committed by the
   plan-set close-out commit (pre-RE1), which precedes RE1, so `B-10` is already closed at entry.
   RE1 does not close it; if the doc set is missing from the tree, stop with `BLOCKING: B-10` in §12.
2. **The golden host is reachable** (`PROJECTPLAN.md` §3 Phase 0 Entry; `DESIGN.md` §8.3): macOS 14,
   arm64, fixed display scaling, no network, a dedicated user, synthetic apps only (recipe wording at
   RE1 entry; RD-20 adopts the observed macOS 27.3 (build 26C60) arm64 host with the recorded accepted
   deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed
   display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06
   items) and macOS 14 as the deployment floor —
   `docs/spikes/15-golden-host.md`). `RT06` verifies it
   against the recipe and provisions it if it is not yet set up. An unreachable host is
   `BLOCKING: GOLDEN-HOST` in §12 before `RT05` starts.
3. **Read-only probe rule is accepted** (`PARITY.md` §Capture and promotion step 2): every capture is
   a read-only runtime probe, a read-only re-disassembly or a mockup render; never an edit to the
   source, a patched test, a bumped dependency or a monkeypatch.
4. **`docs/spikes/` numbering is understood**: records `00`–`07` already exist (`docs/spikes/00-README.md`;
   probes 01–07 are the host/toolchain de-risk set, not the RT01–RT08 evidence probes). This epic adds
   records **10–16 and 18**, one per probe (`PROJECTPLAN.md` §3 Phase 0 Exit). The plan names `10-ax-depth.md`,
   `12-recording-privacy.md` and `14-uds-probe.md`; the other five take a descriptive slug with their
   fixed number (`11`, `13`, `15`, `16`, `18`).

**Phase 1 entry — before `RT09` starts.**

1. **Phase 0 Exit passes** (§11) — including the probes for `B-7` (resolved 2026-12-14 by the 0.7.10 re-disassembly fixtures) and the resolved `B-8`, `B-1`, `B-5` (RD-17/RD-18/RD-19), each carrying a recorded PASS.
2. **The fixtures framing/hello/`list_apps` need are committed** (`PROJECTPLAN.md` §3 Phase 1 Entry):
   `fixtures/kimicu-0.7.10/uds/**` from `RT05`, hashed in `manifest.json`, `scripts/fixtures-verify.sh`
   green. RE1's unit and integration tests read the committed artifacts and their own fixtures; they
   do not need the golden host to be online for the `test` job.
3. **The runner labels and toolchain pins are available** (`CI-AND-RELEASE.md` §2.1, §2.2): `macos-15`,
   `ubuntu-24.04-arm`, stable `1.100.0`, and a dated nightly ≥ `2026-12-01` with `llvm-tools-preview`.
   The nightly is not provisioned on the plan host (`docs/spikes/01-toolchain.md` §ENTRY (RE1)); `RT10`
   provisions and records it. Until it exists the coverage step cannot be green — that is `OPEN: O-1`
   (§12), not a licence to skip coverage.

**Scope guards — this epic must not touch.**

- `telemetry/`, `vendor/`, `docs/re/`, `mockups/node_modules/`, `mockups/dist/` (gitignored; never
  committed, never imported).
- `mockups/**` and `docs/ui-control-registry.json`: no route, control or test id changes in RE1; the
  shell has no route stack yet.
- The frozen identifiers: protocol `ANTON-CU-UDS-1` (`RD-11`, `D-01`), bundle
  `io.github.mbuckaway.anton-cu`, launch label `io.github.mbuckaway.anton-cu.service`, env prefix
  `ANTON_CU_`, state root `~/Library/Application Support/AntonCU/` (`RD-11`, `D-06`). A rename is a
  design decision, not a task.
- Every wire-visible name: the 21 tool names, JSON keys, error codes, `session.started`/`session.ended`,
  `events.jsonl`, `session.json`, `recording_task_id` are stored verbatim and never renamed
  (`PARITY.md` §ID integrity; `RD-5A`).
- `ARCHITECTURE.md` §1.1 (`RD-n`), `PARITY.md` §RFR register, §Divergences and §Unverified register are
  owner documents: RE1 cites them and flips only the rows it owns. It defines no new `RD`, `D`, `U` or
  `RFR` id.

## 3 Task breakdown

**Execution order.** Numbering is identity, not sequence. Inside Phase 0, `RT16A` runs first: it lands
the 0.7.10 pin, the re-captured artifacts and the 21-tool contract every later pin check and fixture
asserts. `RT07` then runs before the other probes because every probe's acceptance invokes
`scripts/fixtures-verify.sh`; `RT01`–`RT06` run in any order (disjoint fixtures, serial on
`manifest.json`), then `RT08`. Inside Phase 1: `RT09` → `RT11` → `RT12` → `RT13` → `RT14` → `RT15` →
`RT10` → `RT16`. `RT10` lands after `RT15` because its `swift` job can only be green once
`apps/AntonCU` exists, and before `RT16` because `RT16` proves the gate the workflow defines. No id is
renumbered and the epic still owns `RT01`–`RT16` plus `RT16A`.

### RT01 — AX depth bound probe [TEST]

**Build.** Re-disassemble the pinned binary read-only and resolve depth 63 vs 64; commit
`fixtures/kimicu-0.7.10/ax/depth-bound.json` and the record `docs/spikes/10-ax-depth.md`.

**Dev-steps.**

1. Run the pin check (`PARITY.md` §Oracle pin) and record the exact command output in the spike file.
2. Write the source-side assertion first: the probe prints the observed depth and the `node_count` at
   the boundary, and exits non-zero until the fixture records them (Red).
3. Run the read-only re-disassembly; record the tool invocation, address and binary SHA-256 verbatim
   (`kind: "static"`).
4. Write `depth-bound.json` with the observed boundary and evidence; add its `manifest.json` entry
   (path, SHA-256, `kind`, capture command, source-side assertion, pin).
5. Re-run the assertion against the fixture and `scripts/fixtures-verify.sh` (Green); record the RD-5
   decision (63) and the U-20 disposition in the spike (Refactor/validate).

**Acceptance.**

1. `docs/spikes/10-ax-depth.md` records the command, the observed boundary, the evidence path and the
   RD-5 decision (63).
2. `fixtures/kimicu-0.7.10/ax/depth-bound.json` is committed and hashed in `manifest.json`.
3. `scripts/fixtures-verify.sh` exits 0.
4. `PARITY.md` `U-20` cites `ax/depth-bound.json` (the row stays `unverified`; `ax02` lands in RE2).
5. The binary SHA-256 is unchanged before and after the probe (read-only).

**RFR-trace.** `RFR-7` (`PARITY.md` §RFR register; row `ax02`, `U-20`, `B-7`).
**Agent.** `shell-code-writer`.

### RT02 — Snapshot payload layout probe [TEST]

**Build.** Resolve the `AxSnapshot`/`Entry` offset conflict (`nodes` +0x50 vs +0xa0) by one read-only
re-disassembly; commit `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` and the record
`docs/spikes/11-snapshot-payload-layout.md`.

**Dev-steps.**

1. Pin check, then write the assertion: the probe prints each disputed offset and exits non-zero until
   all are resolved from the binary (Red).
2. Re-disassemble read-only; record every disputed offset (`nodes`, `AxSnapshot` 0x78, `Entry` 0x98)
   with its address and the resolved layout.
3. Write the fixture, with `kind: "static"` and the capture command, then the manifest entry.
4. Re-run the assertion; `scripts/fixtures-verify.sh` (Green).
5. Record in the spike whether the resolution makes U-22 a `match` or requires a `fixed` row, and name
   `ax12` (RE2) as the row that flips.

**Acceptance.**

1. The spike records every disputed offset and the resolved layout, each with its address.
2. The fixture is committed and hashed in `manifest.json`.
3. `scripts/fixtures-verify.sh` passes.
4. `PARITY.md` `U-22` cites the fixture.
5. The record states the `match`-vs-`fixed` consequence for `ax12`, without flipping the row here.

**RFR-trace.** `RFR-7` (row `ax12`, `U-22`, `B-7`).

**Agent.** `shell-code-writer`.

### RT03 — Recording privacy probe [TEST]

**Build.** Capture the `RecordDisposition` numeric→case map, the redactor patterns/replacement token,
and secure-input payload handling into
`fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json`; record
`docs/spikes/12-recording-privacy.md`.

**Dev-steps.**

1. Pin check; write one assertion per sub-probe (`0x00`, `0x43`, `0x02`, `0x01`, `0x80`; redactor
   patterns and replacement token; secure-field payload), each exiting non-zero until the raw value is
   recorded (Red).
2. Run each sub-probe read-only; record the raw observed values and the bounded evidence.
3. Write the three fixtures, then the manifest entries; `scripts/fixtures-verify.sh` (Green).
4. If a sub-probe fails, record it as observed (a failed sub-probe would open `BLOCKING B-8`); the
   fixtures captured 2026-12-14 resolve B-8 under RD-17 (never delete or edit a failed probe).
5. Name the dependent tasks in the spike: `RT79`, `RT80` (RE10 `RT102` audits).

**Acceptance.**

1. Each fixture records the observed raw values and the bounded evidence.
2. The captured fixtures resolve B-8 under RD-17; a future failed sub-probe would open `BLOCKING B-8`
   and is recorded as-is.
3. `docs/spikes/12-recording-privacy.md` names `RT79`/`RT80` as dependents.
4. Fixtures contain synthetic data only — no user input, window titles or keystrokes.
5. `scripts/fixtures-verify.sh` passes for every fixture that landed.

**RFR-trace.** `RFR-10` (`U-39`, `U-41`, `U-42`, `B-8`).

**Agent.** `shell-code-writer`.

### RT04 — State-schema probe [TEST]

**Build.** Pin the update state files and recovery-journal schema into `fixtures/kimicu-0.7.10/update/`,
and record the desktop-access filename/`UnifiedState` shape and the `drag_paths` result envelope as
source facts or registered target divergences (`RD-14`, `RD-13`); record `docs/spikes/13-state-schema.md`.

**Dev-steps.**

1. Pin check; write the assertion for `update-state.json`, `auto-upgrade-status.json`,
   `pending-upgrade.txt` and the recovery journal (Red).
2. Probe read-only; record each schema as recovered or explicitly missing.
3. Write `fixtures/kimicu-0.7.10/update/state-schemas.json` and its manifest entry; `scripts/fixtures-verify.sh`.
4. Record the desktop-access observation and the `drag_paths` result struct against `RD-14`/`RD-13`:
   source fact or registered target choice, never a guess.
5. State in the spike that `U-48` cites this fixture and that `U-49`/`U-17` stay retired.

**Acceptance.**

1. Each pinned fixture is committed and hashed in `manifest.json`.
2. The spike separates source facts from target choices and cites `RD-13`/`RD-14`.
3. `scripts/fixtures-verify.sh` passes.
4. `U-48` cites its fixture.
5. `U-49` and `U-17` stay retired; the record does not reopen them.

**RFR-trace.** `RFR-12` (`U-48`, `D-20`, `D-21`).

**Agent.** `shell-code-writer`.

### RT05 — UDS dynamic probe [TEST]

**Build.** On the golden host, exercise framing, the hello token, absent `deadline_ms`, approval
exemption and same-user peer acceptance against the pinned build; record the transcript and fixtures
under `fixtures/kimicu-0.7.10/uds/`; record `docs/spikes/14-uds-probe.md`.

**Dev-steps.**

1. Pin check; start the pinned service on the golden host; connect a same-user client with the token.
2. Assert source-side before writing each fixture: `hello.ok == true`, 21 methods, 14 capabilities, the
   expected envelope keys, each expected exact string (`PARITY.md` §Capture and promotion step 2).
3. Capture the fixtures named by the register that this probe can decide:
   `uds/send-eagain-budget.json` (`U-01`), `uds/response-too-large.json` (`U-02`),
   `uds/hello-token-compare.json` (`U-03`), `uds/runtime-token-provenance.json` (`U-04`),
   `uds/invoke-deadline-default.json` (`U-05`), `uds/id-type-preservation.json` (`U-06`),
   `uds/peer-policy-seccode-errors.json` (`U-08`), `uds/approval-policy.json` (`U-09`).
4. Hash each fixture in `manifest.json`; record discrepancies with
   `artifacts/kimicu-uds-protocol.json` as findings, quoting both.
5. Record each `U-01`…`U-11` status in the spike; leave the register untouched.

**Acceptance.**

1. The probe is read-only and re-runnable, and the transcript pins each observed byte/count.
2. Every captured fixture is hashed with its source-side assertion.
3. Discrepancies with the committed artifact are recorded as findings.
4. `docs/spikes/14-uds-probe.md` names each `U-01`…`U-11` status.
5. The observed same-user gate is recorded as observed; the target posture stays `RD-2`/`D-13` and is
   not copied from the permissive source default.

**RFR-trace.** `RFR-1` (`U-01`–`U-11`).

**Agent.** `shell-code-writer`.

### RT06 — Golden-host TCC probe [TEST]

**Build.** Verify the golden host against the entry condition, provision it if it is not yet set up,
prove a re-signed build re-prompts for Accessibility and Screen Recording, and record the Input
Monitoring probe state (Gap 46); record `docs/spikes/15-golden-host.md` with the host recipe.

**Read first.** `docs/runbooks/permissions-and-tcc.md` (the grant model, and why a hosted runner cannot
hold a grant) and `docs/spikes/07-signing-notarization.md` (the re-sign mechanism this probe exercises).

**Dev-steps.**

1. Write the host recipe as a checkable section: OS build, arm64, scaling, network off, dedicated user,
   synthetic apps, Xcode build, signing identity (RD-20 adopts the observed macOS 27.3 (build 26C60)
   arm64 host with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs
   macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not
   accepted and remain host-preparation/RT06 items) and macOS 14 as the deployment floor —
   `docs/spikes/15-golden-host.md`).
2. Record the grant matrix: grant → verify → re-sign → launch → observe the re-prompt, for Accessibility
   and Screen Recording.
3. Probe Input Monitoring read-only; record the raw observed string, or record it as explicitly missing
   (Gap 46) — never infer it.
4. Assert the re-signed build inherits nothing (`DESIGN.md` §8.3) and record the result.
5. Commit the record; no fixture tree is written by this task.

**Acceptance.**

1. The host recipe is committed and re-runnable, and the host is reachable and matches the entry
   condition or the task provisions it from the recipe and records the result.
2. The grant matrix (before/after re-sign) is recorded for both permissions.
3. The Input Monitoring raw string is recorded as observed, or explicitly missing.
4. No user data, window title or screenshot is captured.
5. The record states which later tasks depend on the host (RE3 capture, RE4 input, RE7 lifecycle).

**RFR-trace.** `RFR-11` (shell/onboarding evidence; `DESIGN.md` §8.3).

**Agent.** `shell-code-writer`.

### RT07 — Offline fixture verifier [TEST]

**Build.** Implement `scripts/fixtures-verify.sh` over `fixtures/kimicu-0.7.10/manifest.json` (per-file
SHA-256) with a negative test that rejects a tampered byte; record `docs/spikes/16-fixture-verifier.md`.
The script takes an optional fixture root (`scripts/fixtures-verify.sh [root]`, default
`fixtures/kimicu-0.7.10`) so the negative test can run against a copy.

**Dev-steps.**

1. Write the negative test first: a one-byte append must fail non-zero, and an empty selection must fail
   non-zero (Red).
2. Implement the verifier: read `manifest.json`, re-hash every listed file, check the pin block
   (`repo_commit`, `binary_sha256`, `runtime_version`, the four artifact SHA-256s), fail on a missing or
   extra file, and make no network call.
3. `#!/bin/bash`, Bash 3.2 syntax only (`CODINGSTANDARDS-SHELL.md`); description header; `chmod +x`.
4. Run against the real tree and against the tampered copy (Green); confirm the empty-selection case.
5. Record in the spike the command, the manifest shape it enforces, and that it runs as a local Phase-0
   gate step, not in CI.

**Acceptance.**

1. A clean checkout verifies offline with no network.
2. A one-byte append fails non-zero, naming the file.
3. An empty fixture selection fails non-zero.
4. The script runs as a local Phase-0 gate step; CI does not call it (there is no automated docs gate,
   removed 2026-12-21), recorded in the spike and §5.
5. `docs/spikes/16-fixture-verifier.md` records the command and the enforced manifest shape.

**RFR-trace.** `RFR-1` (fixture integrity; `PARITY.md` §Capture step 3).
**Agent.** `shell-code-writer`.

### RT08 — Control-surface de-risk probe [TEST]

**Build.** Pin the recovered MCP observation-state tracker (`U-11`/`B-1`, RD-18) and the `debug_tap`
availability fact (`U-34`/`B-5`, RD-19/D-22) into fixtures and a decision record:
`docs/spikes/18-control-surfaces.md`.

**Dev-steps.**

1. Pin check; write the assertion for the recovered tracker in the MCP observation state (Red).
2. Probe read-only; record the recovered 128-entry Surface-keyed tracker with oldest-revision eviction
   and session scope (RD-18; fixture `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`), never
   an invented cap.
3. Probe `debug_tap` availability (release guard present or absent) and write
   `fixtures/kimicu-0.7.10/input/debug-tap-availability.json`.
4. Hash both fixtures in `manifest.json`; both were captured 2026-12-14.
5. Record the `B-5` decision: RD-19/D-22 release-disables the tap behind the `debug-tap` feature with
   no environment override; `in18` is `fixed` and U-34 is retired; RT97 implements.

**Acceptance.**

1. `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` and
   `fixtures/kimicu-0.7.10/input/debug-tap-availability.json` are committed and hashed.
2. The recovered tracker is 128 entries keyed by Surface with oldest-revision eviction, session-scoped
   (RD-18; B-1 resolved; U-11 test lands in RE5 `RT55`).
3. `B-5` is resolved by RD-19/D-22 (`in18` `fixed`, U-34 retired).
4. The record names the dependent phases (`RE5` for `U-11`, `RE10`/`RT97` for `U-34`).
5. `scripts/fixtures-verify.sh` passes for both fixtures.

**RFR-trace.** `RFR-4` (`U-11`, `B-1`, `U-34`, `B-5`).

**Agent.** `shell-code-writer`.

### RT09 — Workspace, crate skeleton and platform seam [INFRA]

**Build.** Create the Cargo workspace (`crates/cu-core`, `crates/cu-macos`, `crates/cu-service`), the
Swift package at `apps/AntonCU`, the root `[workspace.package]` (`version`, `edition = "2024"`,
`rust-version` per `O-6`), `rust-toolchain.toml` pinning `1.100.0`, `deny.toml` (including the `[bans]`
list that rejects HTTP-server and telemetry crates, `O-12`) and `clippy.toml`
(`disallowed-types` for `std::net::{TcpListener, TcpStream, UdpSocket}`, `O-12`). Define the platform
seam in `cu-core`: the six core traits (Observation, Capture, Input, Permissions, Process and windows,
Security and installation) plus the clock and path traits, with no macOS type in any signature.
`cu-service/src/main.rs` parses the verbs and returns a typed error for a verb not yet implemented; no
`todo!()` or `unimplemented!()`. Add `target/` and `dist/` to `.gitignore` in this PR
(`docs/runbooks/local-development.md` §5).

**Dev-steps.**

1. Write the failing seam test first: `cu-core` must compile for
   `aarch64-unknown-linux-gnu` and must not depend on `cu-macos` (Red — no workspace exists).
2. `cargo new --lib` each crate, write the root `Cargo.toml` with `[workspace.dependencies]` exact pins
   (library first; promote on first use), `rust-toolchain.toml`, `deny.toml`, `clippy.toml`.
3. Define the eight traits with doc comments; add `#[automock]`-generated mocks behind the
   `test-platform` feature (`mockall`, the Rust test-double library named by
   `rules/coding-guidelines.md`); no hand-rolled stub.
4. Create `apps/AntonCU/Package.swift` (executable target `AntonCU`, deployment target
   `arm64-apple-macos14.0` explicitly — the host SDK is 27.2, `docs/spikes/01-toolchain.md`).
5. Validate: `cargo metadata`, `cargo check --workspace --locked`,
   `cargo check -p cu-core --target aarch64-unknown-linux-gnu`,
   `swift build -c release --package-path apps/AntonCU --arch arm64`.

**Acceptance.**

1. `cargo metadata` lists the three crates and the app package builds.
2. `cargo check --workspace --locked` passes on arm64.
3. The one-way dependency graph is asserted by a test (`cu-core` has no `cu-macos` dependency) and no
   `Tcp*`/`UdpSocket` symbol exists.
4. The `test-platform` fake implements all eight traits.
5. A cross-target compile assert proves the seam is macOS-free.

**RFR-trace.** `RFR-1` (covers `R-10`, `R-100`, `R-110`, `R-111`, `R-113`, `R-114` per
`PROJECTPLAN.md` §5.7).

**Agent.** Split by file kind, two commits for the one task. `config-writer` takes the manifests —
`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `clippy.toml`,
`apps/AntonCU/Package.swift` and the `.gitignore` edit (dev-steps 2 and 4). `tdd-rust-writer` takes the
eight traits, the `mockall`-generated doubles behind `test-platform`, and the failing cross-target seam
test (dev-steps 1 and 3). Dev-step 5 is validation by whichever writer lands the last commit. The
config commit comes first: the traits cannot compile before the workspace exists.

`OPEN: O-6` (MSRV) and `OPEN: RE1-LICENCE` apply here — §12.

### RT10 — Merge gate [INFRA]

**Build.** Write `.github/workflows/ci.yml` with the ordered gate (fmt → clippy `-D warnings` → rustdoc →
nextest + count assert → 90/90 llvm-cov + count assert → `cargo deny` → `cargo machete` → MSRV → Swift
build/test/format/lint → UI registry drift) and an `if: always()`
`Gate success` aggregator. Jobs and names exactly as `CI-AND-RELEASE.md` §3.1: `lint`, `test`,
`core-linux`, `swift`, `ui-registry`, `gate`; `core-linux` is optional/informational
(`continue-on-error`, not in `gate`'s `needs:`, so its failure does not block) and `tcc-integration` is
**not** added in RE1 (its filter is fixed at RE4, `CI-AND-RELEASE.md` §2.1 `O-13`). **Superseded
(RT163, 2026-12-28):** the `tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39
(squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27;
labels `self-hosted, macOS, ARM64, anton-tcc-arm64`); first green `main` run CI `52227710399` (head
`edfed53`); `O-13` and `OPEN-7` are closed. The lane is non-PR and never a required context. Add
`.config/nextest.toml` with the profile names `PARITY.md` rows cite (`unit`, `functional`,
`integration`) as local filters, and a default profile with no filter (`CI-AND-RELEASE.md` §4.2). Do
not add `scripts/fixtures-verify.sh` to CI: there is no automated docs gate (removed 2026-12-21) and
the script stays a local Phase-0 gate step.

**Dev-steps.**

1. Write the failing check first: a PR with no workflow produces no `Gate success` context (Red).
2. Write `ci.yml` from `CI-AND-RELEASE.md` §3.1 (triggers verbatim: `pull_request`, `push: branches:
   [main]`, `workflow_dispatch`; no `paths:`; no `continue-on-error` on any gate job — only the
   optional informational `core-linux` job carries it), with every action pinned to a
   full commit SHA and every tool to an exact version (`O-2`–`O-5`; `O-4`/`O-5` are closed for the
   Xcode/Node image defaults and the checksummed SwiftLint/SwiftFormat pins).
3. Write the `gate` aggregator body verbatim from §3.1; it runs `if: always()` and fails on
   `skipped`/`cancelled`/`failure`, naming the job; `gate`'s `needs:` is `lint, test, swift, ui-registry`.
4. Add `.config/nextest.toml`; do not add a docs job (there is no automated docs gate, removed
   2026-12-21).
5. Set the repository branch protection to exactly `CI-AND-RELEASE.md` §4.5 (PR required, required
   check `Gate success`, up to date, no bypass, no force push, no deletion); `O-7` is closed with 0
   required approvals, verified 2026-12-14.

**Acceptance.**

1. The aggregator fails on a skipped, cancelled or failed heavy job.
2. No trigger-level `paths:` exists.
3. `main` is PR-only in the documented settings.
4. The local gate (`CI-AND-RELEASE.md` §9, copied at `docs/runbooks/local-development.md` §3) reproduces
   the same order and exits 0 on the epic's final commit.

**RFR-trace.** `RFR-1` (covers `R-91`, `R-115` per `PROJECTPLAN.md` §5.7).
**Agent.** `config-writer`.

`OPEN: O-1`, `O-2`/`O-3`, `O-10` and `RE1-GATE-SCRIPT` apply here — §12; `O-4`, `O-5` (Swift/Node)
and `O-7` are closed (`CI-AND-RELEASE.md` §2.2, §4.5, §11). `RE1-ASM` is
settled, not open: app assembly/signing runs only in release.yml build-sign (RE9); the merge gate does
not call release-macos.sh, so this gate has no assembly step.

### RT11 — Protocol, framing and wire codec [PORT]

**Build.** Implement `FrameCodec` (4-byte LE `u32` + opaque JSON, `MAX_BODY = 8 MiB`), the result
envelope, the `WireKeys` snake_case mapping and the `RpcId` type preservation in
`cu-core::uds::{frame,response,json}`.

**Dev-steps.**

1. Commit the failing tests first: `uds01_frame_header_roundtrip` (Red), then
   `uds03_body_cap_close_no_reply` and `uds07_result_envelope_keys`.
2. Derive the golden from `artifacts/kimicu-uds-protocol.json` (framing block and envelope shape at the
   pinned lines) in a test-time reader; do not retype the bytes or keys from memory.
3. Implement `FrameCodec` (`header → body`, `MAX_BODY = 0x800000`, close on over-cap with no error
   frame), the envelope (`{id, ok (default true), request_id, session_id, value, attachments[]}`,
   nil optionals omitted) and `RpcId` that echoes number/string/null exactly.
4. Property test malformed frames inside `unit`: short header, huge length, non-monotonic length, empty
   body — each closes or fails typed, never panics.
5. Validate: `cargo nextest run -P unit` and then the workspace gate steps 1–5.

**Acceptance.**

1. `uds01_frame_header_roundtrip` is red first and green.
2. `uds03_body_cap_close_no_reply` and `uds07_result_envelope_keys` pass.
3. The wire golden is generated from `artifacts/kimicu-uds-protocol.json`, not hand-copied.

**RFR-trace.** `RFR-1` (rows `uds01`, `uds03`, `uds07`; `U-02` stays open for `uds06`).
**Agent.** `tdd-rust-writer`.

### RT12 — Paths, token and `secure_eq` [PORT]

**Build.** Implement `InstallPaths` (`~/Library/Application Support/AntonCU/`, 0700 root;
`runtime.sock`, `runtime.token`, `runtime.sock.lock`, 0600) with the explicit `ANTON_CU_DATA_DIR`
override for tests and development, and the constant-time token compare in
`cu-core::paths` and `cu-core::uds::{token,handshake}`.

**Dev-steps.**

1. Commit the failing tests first: `uds32_state_paths_anton_cu` and `uds10_token_compare` (Red).
2. Implement `InstallPaths`: create the root with mode 0700, create/read the 36-byte UUID token with mode
   0600, never log or echo the token, and refuse a token file with trailing data.
3. Implement `secure_eq`: compare lengths first without a data-dependent early exit inside the loop,
   then XOR-accumulate over the full length.
4. Prove the negative cases: a length difference fails, a one-byte difference fails, and neither path
   short-circuits on the first differing byte (assert by a counter, not by timing).
5. Validate: `cargo nextest run -P unit`, then the mode assertions in a temp `ANTON_CU_DATA_DIR`.

**Acceptance.**

1. `uds32_state_paths_anton_cu` and `uds10_token_compare` are red first and green.
2. Token length differences fail without a data-dependent early exit.
3. The token is a 36-byte UUID and is absent from every diagnostic line.

**RFR-trace.** `RFR-3` (rows `uds32` fixed `D-06`, `uds10` `match`; covers `R-04`, `R-09`).
**Agent.** `tdd-rust-writer`.

`OPEN: RE1-SECURE-EQ` is resolved: `test_uds10_capture_matches_the_token_compare` reads
`uds/hello-token-compare.json` (captured 2026-12-13); `uds10` is `match` and U-03 is retired.

### RT13 — UDS server and connection I/O [PORT]

**Build.** Bind and chmod the socket, accept one connection per readiness event, receive 64 KiB per
event with a partial-frame accumulator, send non-blocking with the 10 ms × ~200 `EAGAIN` budget, enforce
the 8 MiB cap, and write the start line. Server loop in `cu-service::server`; frame/connection state
machine in `cu-core::uds::conn` generic over `Read + Write`. No unsafe: `set_nonblocking(true)` plus
`ErrorKind::WouldBlock` gives the `EAGAIN` path in safe std.

**Dev-steps.**

1. Commit the failing tests first: `uds02_chunked_partial_frame`, `uds04_send_stall_drop`,
   `uds05_send_eagain_budget`, `uds26_server_start_stderr` (Red).
2. Implement bind + chmod 0600, accept, the 64 KiB one-recv-per-event read with a persistent accumulator
   that removes a complete frame before dispatch, and `recv <= 0` → close with no retry.
3. Implement the non-blocking write with the 10 ms retry budget; on timeout write exactly
   `anton-cu runtime: dropping stalled client (send blocked >2s)\n` (D-03's line discipline) and close.
4. Write the start line `anton-cu runtime: listening on UDS\n` (D-03) unconditionally to stderr.
5. Validate: `cargo nextest run -P integration` plus the functional send tests; then gate steps 1–5.

**Acceptance.**

1. `uds02_chunked_partial_frame`, `uds04_send_stall_drop`, `uds05_send_eagain_budget` and
   `uds26_server_start_stderr` are red first and green.
2. A stalled client is dropped with the pinned line.
3. `recv <= 0` closes with no retry.

**RFR-trace.** `RFR-1` (rows `uds02`, `uds04`, `uds26` — `uds02` `match`, `uds04`/`uds26` `fixed`
`D-03`; `uds05` `match`; covers `R-02`, `R-10`, `R-12`, `R-45`).

**Agent.** `tdd-rust-writer`.

`OPEN: RE1-EAGAIN` is resolved: the fixture fixes 200 sleeps of 10 ms (retry cap 1999, 2.0 s);
`test_uds05_capture_matches_the_eagain_budget` reads it, `uds05` is `match`, and U-01 is retired.

### RT14 — Hello, invoke and `list_apps` end-to-end [PORT]

**Build.** Implement the `hello` handshake, the minimal `invoke` admission, the dispatcher and the
`list_apps` handler over `cu-macos::apps` (workspace scan, `NSWorkspace`, running-wins dedupe, name
sort, pid 0 for not-running). `hello.methods` advertises the frozen catalog from
`artifacts/kimicu-uds-protocol.json` `methodsInEnumOrder` (20 names by default; 21 with the
`debug-tap` feature, RD-19/D-22); only `list_apps` has a handler.

**Dev-steps.**

1. Commit the failing tests first: `uds09_hello_gate`, `uds12_hello_reply_and_capabilities`,
   `sch01_list_apps`, `res03_list_envelopes` (Red).
2. Implement `hello`: accepted once, before authentication; gates in the pinned order (protocol
   `ANTON-CU-UDS-1` → `versions` contains 1 → token `secure_eq` → optional UUID fields); reply with
   `id`, `ok:true`, `protocol`, `version:1`, `runtime_version`, `session_id`, `observation_context`,
   the 21 `methods`, the 14-key `capabilities`; a failed gate is `unauthorized`/`invalid_request` and
   closes.
3. Implement `invoke` admission: non-empty `request_id` → session match → method in the 21 → duplicate
   guard → positive `deadline_ms` (absent/zero/negative is `invalid_request`,
   `docs/runbooks/protocol-compatibility.md` rule 4) → arguments re-encode; then register and dispatch.
   A known-but-unimplemented tool is refused with `invalid_request` and a message naming the tool —
   never a panic, never a silent success.
4. Implement `list_apps` over the Process/windows trait: `{running_only?: bool = false}`; success
   `{"ok":true,"apps":[…]}`; failure `{"ok":false,"apps":[],"error":…}` with
   `bad args: running_only must be a boolean`; `AppEntry` fields per `source-inventory.md:198`; sorted by
   localized case-insensitive name, ties by `bundle_id`, dedupe by `bundle_id` with running winning,
   pid 0 for not-running. Implement `cu-macos::apps` behind the trait with the chosen binding (see
   `OPEN: RE1-OBJC2`).
5. Validate: `cargo nextest run -P unit -P functional`, then `-P functional uds09_hello_gate`; then gate
   steps 1–5.

**Acceptance.**

1. `uds09_hello_gate` and `uds12_hello_reply_and_capabilities` are red first and green.
2. `sch01_list_apps` and `res03_list_envelopes` pass.
3. An unimplemented tool is refused with a typed error, never panics.

**RFR-trace.** `RFR-5` (rows `uds09` fixed `D-01`, `uds12` match, `sch01`, `res03`; covers `R-13`,
`R-20`).

**Agent.** `tdd-rust-writer`.

`OPEN: RE1-OBJC2`, `OPEN: RE1-CAP-FLAG` and `OPEN: RE1-UNIMPL-CODE` apply here — §12.

### RT15 — Shell walking skeleton [PORT]

**Build.** Build the `MenuBarExtra` status item, the `NSPanel` shell and the `UDSClient` actor (lazy
connect, request correlation, bounded reconnect), and render service status plus the `list_apps` count.
The shell talks `hello` + `invoke list_apps` only.

**Dev-steps.**

1. Commit the failing smoke test first: a `swift test` target drives a test-owned AF_UNIX listener that
   answers `hello` and `list_apps`; the client renders the count (Red).
2. Implement `UDSClient` as an actor: lazy connect on panel open or status refresh, one request in flight
   per id, correlation map, bounded reconnect with backoff, no poll while the panel is closed.
3. Implement the status card: `connecting` / `connected · runtime <version> · N apps` / typed error; an
   unreachable service renders the typed error, never a spinner forever. No tool logic, no snapshot
   parsing, no permission decision, no persistence beyond view state (`RD-3`).
4. Keep the package arm64-only with an explicit `arm64-apple-macos14.0` deployment target; the ~3,000-line
   Swift budget is a design goal tracked in review, not a gate (`O-10`).
5. Validate: `swift build -c release --package-path apps/AntonCU --arch arm64`, `swift test`,
   `swiftformat --lint apps/AntonCU`, `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU` and the `NWListener`
   scan.

**Acceptance.**

1. The Swift smoke test drives a fake UDS server.
2. The shell performs no tool logic and no persistence.
3. An unreachable service renders a typed error, not a spinner forever.
4. The ~3,000-line Swift budget is a design goal tracked in review (not a gate).

**RFR-trace.** `RFR-11` (presentation shell; the `R-91` line-budget row belongs to `RT10`, the route rows
to RE6).

**Agent.** `tdd-swift-writer`.

`OPEN: O-10` applies here — §12.

### RT16 — Walking-skeleton gate test [TEST]

**Build.** Author `-P integration: ws01::ws01_hello_invoke_list_apps` on the real socket and wire it into
the gate. The test lives in `crates/cu-service/tests/` (it needs the real binary and the real platform),
so the `core-linux` job's `cargo nextest run -p cu-core` never runs it. It runs in CI's `test` job on
`macos-15` (`CI-AND-RELEASE.md` §3.1); it needs no TCC grant.

**Dev-steps.**

1. Write the test before `RT14` lands where possible: it must fail with the dispatcher absent (Red).
2. Drive the real flow in CI's `test` job on `macos-15` (no TCC grant needed): connect to `runtime.sock`
   with the token → `hello` → `invoke list_apps` with a positive `deadline_ms` → assert
   `id`/`request_id`/`session_id` are echoed, the 21 method names and the 14 capability keys match the
   artifact, and the `list_apps` `value` is typed.
3. Assert the shell path: the same reply is what the shell renders (the shell test and this test read
   the same envelope; no second protocol).
4. Prove it is in the default gate: `cargo nextest list --locked` contains the test; no `#[ignore]`, no
   profile filter in the default run (`CI-AND-RELEASE.md` §4.2).
5. Validate: the full §7 gate on the PR head, then `Gate success` green on `main`; record the run URL in
   the PR body.

**Acceptance.**

1. The test fails before `RT14` lands and passes after.
2. It asserts `id`/`request_id`/`session_id`, the 21-name method list, the capability map and the typed
   `list_apps` value.
3. `Gate success` is green on `main`.
4. Coverage is ≥ 90/90.

**Trace.** `PROJECTPLAN.md` §3 Phase 1 Exit (the epic gate test; no `PARITY.md` row).
**Agent.** `tdd-rust-writer`.

### RT16A — Oracle re-pin and 21-tool contract [DOCS+SHELL]

**Build.** Re-pin the oracle to KimiCU 0.7.10 (Mach-O arm64, sha256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, captured 2026-12-13) and move
every tool-surface count to 21. Re-capture `artifacts/kimicu-uds-protocol.json`,
`artifacts/tool-dispatch-table.json` and `artifacts/tool-schemas.json` read-only from the installed
0.7.10, record their SHA-256s in `PARITY.md` §Oracle pin and in the pin block of
`fixtures/kimicu-0.7.10/manifest.json`, and freeze the three added tools — `subscribe_system_state`,
`get_system_state`, `unsubscribe_system_state` — with the 21-name enum order, the 21 schemas and the
invalid-method sentinel `0x15`. Add parity rows `uds34`–`uds36` (`U-50A`–`U-50C`) and `sch26`–`sch28`
(`U-50D`–`U-50F`). `docs/KIMICU-HOW-IT-WORKS.md` stays historical: it records 0.7.6 behaviour and is
cited as history, never re-pinned to the new build.

**Dev-steps.**

1. Pin check first: `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` exits
   0, the installed binary hashes to `30185f52…`, and the artifacts still carry the older surface (Red).
2. Re-capture the three artifacts read-only from the 0.7.10 build: `hello` plus `tools/list` on the
   golden host, with `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json` as the witness. Record the new
   SHA-256s in `PARITY.md` §Oracle pin and in `manifest.json`.
3. Freeze the 21 names in enum order in the protocol artifact and the dispatch table, and the sentinel
   `0x15` on the unknown-tool guard; assert `21 methods`, `14 capabilities`, `21 schemas`.
4. Record the six parity rows with their `U-50A`–`U-50F` cells, each `unverified` and naming a fixture;
   note that their handlers land in RE2 `RT17A` and that RE2 is not edited here.
5. Validate: `./scripts/fixtures-verify.sh`; the Phase-0 pin block in §7.2.

**Acceptance.**

1. Every oracle pin in the sheet, the prompt, `PARITY.md` and the manifest reads 0.7.10 at that sha256;
   no 0.7.6 gate reference remains.
2. The three artifacts are re-captured from 0.7.10 and their new SHA-256s are recorded.
3. `hello.methods` and the catalog both carry the 21 names in enum order; the sentinel is `0x15`.
4. `uds34`–`uds36` and `sch26`–`sch28` exist with their `U-50A`–`U-50F` cells, each `unverified` with a
   named fixture.
5. `docs/KIMICU-HOW-IT-WORKS.md` is unchanged; every count that described the old tool surface reads 21.

**RFR-trace.** `RFR-5` (rows `uds34`–`uds36`, `sch26`–`sch28`; `U-50A`–`U-50F`).

**Placement.** Runs first in Phase 0, before `RT07`: every later pin check, fixture assertion and gate
step reads the pin and the 21-tool contract this task lands.

**Agent.** `shell-code-writer` for the re-capture probe; the artifact, `PARITY.md` and sheet edits are
the epic owner's.

### Epic RFR-trace

Every task except `RT16` maps to exactly one trace id defined in `PARITY.md` §RFR register; every row
cited below is defined once in its matrix. `RT16` is the Phase 1 exit gate, cited from
`PROJECTPLAN.md` §3 Phase 1 Exit, and owns no parity row. "After RE1" is the row's disposition at this
epic's exit — a row is not flipped by a green test alone (`PARITY.md` §Capture and promotion step 5).

| Task | Trace | Parity row(s) and fixture | After RE1 |
|---|---|---|---|
| `RT01` | `RFR-7` | `ax02` / `U-20` — `ax/depth-bound.json` | `unverified`; fixture committed, row flips at `RT28` (RE2) |
| `RT02` | `RFR-7` | `ax12` / `U-22` — `ax/snapshot-payload-layout.json` | `unverified`; fixture committed, row flips at `RT28` (RE2) |
| `RT03` | `RFR-10` | `rec07`, `rec09`, `rec10` / `U-39`, `U-41`, `U-42`; `B-8` | `unverified`; fixtures committed 2026-12-14 (B-8 resolved by RD-17); `rec07` flips at `RT79`, `rec09`/`rec10` at `RT80` (RE8) |
| `RT04` | `RFR-12` | `up04` / `U-48` — `update/state-schemas.json` | `unverified`; fixture committed, row flips at `RT93` (RE9) |
| `RT05` | `RFR-1` | `uds05`, `uds06`, `uds10`, `uds11`, `uds16`, `uds20`, `uds23`, `uds25` / `U-01`–`U-06`, `U-08`, `U-09` | `uds05`, `uds06`, `uds10` are `match` and `uds23` is `fixed` (U-01/U-02/U-03/U-08 retired; U-08 retired by the RE1–RE4 remediation PR #23 with `uds23_peer_seccode_mapping` green); remaining rows `uds11`/`uds16`/`uds20`/`uds25` await fixtures and tests (U-04/U-05/U-06/U-09), fixtures committed, rows flip in `RT49`, `RT52`, `RT56` or the `RT57`/`RT99` suites (not `uds23`) |
| `RT06` | `RFR-11` | — (host evidence for `DESIGN.md` §8.3) | no row |
| `RT07` | `RFR-1` | — (fixture integrity, `PARITY.md` §Capture step 3) | no row |
| `RT08` | `RFR-4` | `mcp04` / `U-11`; `in18` / `U-34` | `mcp04`/U-11 fixture captured 2026-12-14 (RD-18; target test RE5 `RT55`); `in18` `fixed` (D-22/RD-19) and U-34 retired |
| `RT09` | `RFR-1` | — (seam; `R-110`, `R-111`, `R-113`, `R-114`) | no row |
| `RT10` | `RFR-1` | — (gate; `R-91`, `R-115`) | no row |
| `RT11` | `RFR-1` | `uds01`, `uds03`, `uds07` | `match` — three rows flipped |
| `RT12` | `RFR-3` | `uds32` (`D-06`), `uds10` (`U-03`) | `uds32` `fixed` — its flip is RE7's (`RT72`); `uds10` `match` (fixture captured, test reads it; U-03 retired) |
| `RT13` | `RFR-1` | `uds02`, `uds04`, `uds26` (`D-03`), `uds05` (`U-01`) | `uds02` `match`; `uds04`/`uds26` `fixed` — `uds26` flips in RE7 (`RT70`); `uds05` `match` (fixture captured, test reads it; U-01 retired) |
| `RT14` | `RFR-5` | `uds09` (`D-01`), `uds12`, `sch01`, `res03` | `uds09` `fixed`; `uds12`/`sch01`/`res03` `match` — four rows flipped |
| `RT15` | `RFR-11` | — (status card; route rows are `RE6`) | no row |
| `RT16` | `PROJECTPLAN.md` §3 Phase 1 Exit (no `PARITY.md` row) | `ws01_hello_invoke_list_apps` — CI `test` job, `macos-15` | gate test in the default run |
| `RT16A` | `RFR-5` | `uds34`–`uds36` (`U-50A`–`U-50C`), `sch26`–`sch28` (`U-50D`–`U-50F`) — `uds/hello-0.7.10.json` plus the `tools/subscribe-system-state`, `get-system-state`, `unsubscribe-system-state` runtime and schema fixtures | `unverified`; names and schemas frozen; the three handlers are RE2 `RT17A` |

**Totals at exit:** 13 rows gated here, all reading `match`/`fixed` — `match`: `uds01`, `uds02`,
`uds03`, `uds05`, `uds07`, `uds10`, `uds12`, `sch01`, `res03`; `fixed`: `uds04` (`D-03`), `uds09`
(`D-01`), `uds26` (`D-03`), `uds32` (`D-06`). Eleven are RE1's flips; `uds26` and `uds32` flip in RE7
(`RT70`, `RT72`), not here. `uds05` and `uds10` are `match` with their capture tests; no owned row
stays `unverified`. `RT16A` adds six rows — `uds34`–`uds36` and `sch26`–`sch28` — that read
`unverified`, carry their `U-50A`–`U-50F` cells, and flip with the handlers in RE2 `RT17A`; no RE1
test gates them. No row is claimed `mismatch`.

## 4 TDD protocol

**Test-first order — every code task.**

1. **Red.** The named failing test is committed before the implementation and fails for the right
   reason (`cargo nextest run -P <profile> <test>` names the assertion, not a compile error caused by a
   missing symbol in the test itself).
2. **Green.** The smallest implementation that satisfies the test. No test is added after the code it
   proves, and no test is weakened to pass.
3. **Refactor.** Behaviour unchanged; the full local suite stays green; no coverage exclusion, no
   `#[ignore]`, no feature gate that is off in CI.
4. **Validate.** The local gate block (`CI-AND-RELEASE.md` §9) on the task's final commit. A gate is
   not run in the edit loop; targeted tests are.

**Categories.** The four allowed categories are `unit`, `functional`, `integration`, `smoke`
(`rules/coding-guidelines.md`). A technique (property, boundary, table-driven, golden) is applied inside
a category, never a new category. The `PARITY.md` tier names map onto them: `scaling` fixtures run as
`functional`/`integration` tests, `shadow` is manual and not a gate (`CI-AND-RELEASE.md` §4.2). The
named `-P` profiles exist for reading a subset locally; the default run filters nothing.

**Fixture sourcing — the pinned oracle.** There is no source tree and no source test suite (`Gap 2`;
`PARITY.md` §Oracle pin "Evidence limit"). Every fixture is captured by one of three read-only kinds —
runtime wire, static re-disassembly, mockup render — after an assertion on the source side
(`PARITY.md` §Capture and promotion step 2). A fixture is committed under `fixtures/kimicu-0.7.10/<area>/`
and hashed in `manifest.json` with its `kind`, capture command, assertion and pin. A transcription, a
self-asserting round-trip, or a fixture from another build is not evidence. Fixtures are compared at the
row's declared fidelity class: `bytes` for framing and exact strings, `semantic` for JSON bodies,
`semantic+trivia` for schemas.

**Negative/error matrix — required per task, not sampled.**

| Area | Cases that must exist |
|---|---|
| Frame (`RT11`) | short header, huge declared length, non-monotonic length, empty body, exactly `0x800000`, `0x800001` |
| Envelope (`RT11`) | non-object body, missing `type`, `id` as number / string / null, nil optionals omitted |
| Token and paths (`RT12`) | equal length/one byte differs, length differs, token file with trailing data, wrong mode, missing root |
| Server and connection (`RT13`) | partial frame across two events, 70 KiB frame, stalled reader, `recv == 0`, `recv < 0`, send budget exhausted |
| Handshake (`RT14`) | wrong protocol, wrong version, wrong token, hello twice, pre-auth non-hello, bad UUID field, unknown type |
| `invoke` (`RT14`) | empty `request_id`, wrong `session_id`, unknown method, duplicate id, absent/zero/negative `deadline_ms`, known-but-unimplemented tool, bad `list_apps` args |
| Shell (`RT15`) | unreachable socket, refused connection, reply with an error envelope, malformed frame from the server, no infinite spinner |

**Coverage — measured once, at the end.** `cargo llvm-cov --branch` on the pinned dated nightly, with
`--fail-under-lines 90` and a jq assert that both raw counts are non-zero. The
floor is 90% line **and** 90% branch, never lowered, never averaged, never excluded beyond
`--ignore-filename-regex '(^|/)src/main\.rs$'`. Coverage is reported from `target/coverage-summary.json`
in the PR body with the four numbers (line %, line count, branch %, branch count). The Swift shell is
exempt from the Rust floor but must pass `swift test`; the ~3,000-line Swift budget is a design goal tracked in review, not a gate (`R-91`).

## 5 CI updates

**New file:** `.github/workflows/ci.yml` (`RT10`), one workflow, one required context.

| Job id | Job `name:` | Needs | Runner | Runs in RE1 |
|---|---|---|---|---|
| `lint` | `Lint and static checks` | — | `macos-15` | gate steps 1, 2, 3, 6, 7, 8 |
| `test` | `Tests and coverage` | — | `macos-15` | gate steps 4, 5 (includes `ws01` — TCC-independent) |
| `core-linux` | `Core on Linux arm64` | — | `ubuntu-24.04-arm` | `cargo clippy -p cu-core`, `cargo nextest list -p cu-core` + count assert, `cargo nextest run -p cu-core`; optional/informational (`continue-on-error`, not in `gate`'s `needs:`) |
| `swift` | `Swift shell` | — | `macos-15` | build, `swift test`, format, lint, `NWListener` scan, non-empty assert |
| `ui-registry` | `UI registry` | — | `macos-15` | `node scripts/gen-ui-registry.mjs --check` |
| `gate` | `Gate success` | `lint, test, swift, ui-registry` | `macos-15` | the `if: always()` aggregator, verbatim from `CI-AND-RELEASE.md` §3.1 |

**Required context.** Exactly `Gate success` (`CI-AND-RELEASE.md` §4.5). A skipped, cancelled or failed
gating job is red; the aggregator names the job. The optional `core-linux` job is informational only
and its failure does not block.

**Deliberately not added in RE1.**

- `tcc-integration` — the TCC-dependent half of the integration tier lands with the RE4 suite; its
  filter is fixed at `RT37`–`RT47` (`CI-AND-RELEASE.md` §2.1 `O-13`). It is never a required context.
  **Superseded (RT163, 2026-12-28):** `tcc-integration` landed in `.github/workflows/ci.yml` via PR
  #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since
  2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13` and `OPEN-7` are
  closed. It is still never a required context.
- App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call
  release-macos.sh (`RT87` creates the script in RE9). A stub script in RE1 would be a "green with
  nothing run" step and is banned (`CI-AND-RELEASE.md` §1 invariant 6).
- Any trigger-level `paths:`/`paths-ignore:`, any `continue-on-error` on a gate job (only the optional
  informational `core-linux` job carries it), any step-level `if:` on a gate step
  (`CI-AND-RELEASE.md` §4.3).

**Test config.** `.config/nextest.toml` gives the rows' `-P` selectors (`unit`, `functional`,
`integration`) as local filters and leaves the default profile unfiltered (`CI-AND-RELEASE.md` §4.2).

**Workflow-policy note.** A later change to `.github/workflows/`, `deny.toml`, the coverage floor or the
exclusion regex needs an RD recorded in `ARCHITECTURE.md` and a reviewer note in the PR
(`CI-AND-RELEASE.md` §4.4). RE1 lands the files; it changes no gate value afterwards.

## 6 Coding standards

**Standards files to read before the first file.**

- `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` — edition 2024, RS-1..RS-24, the deny lints,
  `#![forbid(unsafe_code)]` default, no `unwrap`/`expect`/`panic!` in library code, exact dependency
  pins in `[workspace.dependencies]`.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SWIFT.md` — SW-1..SW-14, the `.swift` copyright header,
  `swiftformat`/`swiftlint --strict`.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SHELL.md` — Bash 3.2 only; required description header;
  copyright notice optional for scripts.
- `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md` — the `.rs` default is a single
  `// SPDX-License-Identifier: <LICENSE>` line; `.swift` uses the full `.swift` header.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md` and `CODINGSTANDARDS-SIMPLECODE.md` —
  plain-language comments and messages; no speculative abstraction.
- `${HOME}/.agents/rules/coding-guidelines.md` — the four test categories, the mocking rule (Rust
  `mockall`; no hand-rolled fakes), the single 90% gate, the language rules.

**Lints and `unsafe`.** `#![forbid(unsafe_code)]` on `cu-core` and `cu-service`. `cu-macos` may use
`unsafe` only inside a module whose file states why (an FFI boundary); RE1's `cu-macos::apps` prefers a
safe binding layer so the crate's own `unsafe` surface stays zero (`OPEN: RE1-OBJC2`). `clippy
--all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings"`, and the `clippy.toml`
`disallowed-types` deny `std::net::{TcpListener, TcpStream, UdpSocket}`.

**Errors.** Typed errors only: a transport/admission failure returns one of the eight frozen codes
(`unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`, `request_not_found`,
`deadline_exceeded`, `approval_required`, `cancelled`) plus `response_too_large`; a tool failure returns
the typed result envelope. No `unwrap`/`expect`/`panic!`/`todo!()`/`unimplemented!()` in library code;
no error path that degrades to a less-safe behaviour (`DESIGN.md` §4.2 rule 6).

**Async boundary.** There is no async runtime (`DESIGN.md` §3.4, §10). One blocking accept thread with a
poll timeout, one reader thread per connection, a send lock per connection, one engine worker. A
platform callback never runs engine code on its own thread. `tokio` and every other async runtime are
rejected crates for this workspace.

**Dependencies.** Library first; an exact pin (`=x.y.z`) in `[workspace.dependencies]` plus a committed
`Cargo.lock`; promote on first use. `cargo deny check` and `cargo machete` must be clean. The rejected
list, repeated rather than summarized: any async runtime (`tokio`, `async-std`, `smol`); any HTTP server
or client crate used as a server; any telemetry, analytics or crash-reporting crate; any third-party
updater (Sparkle or equivalent); any crate that opens TCP/UDP as a listener. `mockall` is the only test
double library. `serde`/`serde_json` and a macOS binding crate are the only expected runtime
dependencies, each pinned when first used.

**Clocks and crypto.** One monotonic clock trait, injected (`cu-core` clock trait); no wall-clock reads
in socket or deadline code. The token compare is constant-time and length-safe; no hashing or
"encryption" is invented for the token (`RD-2`). No secret is logged, echoed, or placed in an error.

**Tests.** `unit` tests live beside the module in `src/`; `functional` and `integration` tests live
under `tests/`; a test name is `<row prefix><nn>_<snake_case>` exactly as `PARITY.md` names it. No
`#[ignore]`, no filtered default run, no `cfg`-gated-off test.

**Security and containment.** The only listener is the 0600 AF_UNIX socket; no TCP/UDP/loopback bind,
no NSXPC, no Mach service, no telemetry egress (`R-01`, `R-02`, `RD-7`). The socket and token are 0600
under a 0700 root; tests use a temp `ANTON_CU_DATA_DIR` and never write the real state root.

**Copyright.** Every new `.rs` file starts with the SPDX/header line, every `.swift` file with the
`.swift` header; the exact identifier is `OPEN: RE1-LICENCE` (§12). `.sh` scripts carry the required
description header. No file is committed without its header.

## 7 Validation required

### 7.1 The shared gate — every task's final commit

Copied from `CI-AND-RELEASE.md` §9 (identical to CI; the CI document wins if they differ). The coverage
nightly is the `OPEN: O-1` placeholder; the value below is defined once as `COVERAGE_NIGHTLY` and every
other occurrence — `ci.yml`, `CI-AND-RELEASE.md` §2.2/`O-1`,
`docs/runbooks/local-development.md` §1 and the execution prompt's gate block — changes with it in the
same PR.

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
# OPEN: O-1 — the dated coverage nightly. Placeholder: nightly-2026-12-01.
COVERAGE_NIGHTLY="${COVERAGE_NIGHTLY:-nightly-2026-12-01}"
RUSTUP_TOOLCHAIN="$COVERAGE_NIGHTLY" \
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
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

### 7.2 Phase-0 assertions — `RT16A`, `RT07` and the Phase-0 exit

```sh
# The pin is an ancestor of HEAD and the tree is clean.
git rev-parse HEAD
git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD
shasum -a 256 artifacts/kimicu-uds-protocol.json artifacts/tool-dispatch-table.json \
              artifacts/tool-schemas.json artifacts/key-functions.txt

# The oracle build is 0.7.10 at the pinned sha256; any other build is BLOCKING.
test "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' /Applications/KimiCU.app/Contents/Info.plist)" = '0.7.10' \
  || { echo 'BLOCKING: ORACLE-BUILD — installed KimiCU is not 0.7.10'; exit 1; }
shasum -a 256 /Applications/KimiCU.app/Contents/MacOS/kimi-cu \
  | grep -q '^30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398' \
  || { echo 'BLOCKING: ORACLE-BUILD — installed binary is not the pinned build'; exit 1; }
git status --short

# The 0.7.10 contract carries 21 tools in enum order, in the catalog and in the hello reply.
jq -e '(.tools | length) == 21' artifacts/kimicu-uds-protocol.json
jq -e '(.reply.methods | length) == 21 and (.tools_list.count == 21)' \
  fixtures/kimicu-0.7.10/uds/hello-0.7.10.json

# Every probe record exists (00-07 already land; 10-16 and 18 are this epic's).
ls docs/spikes/00-README.md docs/spikes/0[1-7]-*.md docs/spikes/1[0-6]-*.md docs/spikes/18-*.md

# Offline verifier: clean pass, tampered fail, empty fail.
./scripts/fixtures-verify.sh
tmp="$(mktemp -d)"; cp -R fixtures/kimicu-0.7.10 "$tmp/"
printf 'x' >> "$tmp/kimicu-0.7.10/ax/depth-bound.json"
if ./scripts/fixtures-verify.sh "$tmp/kimicu-0.7.10"; then echo "FAIL: tampered fixture passed"; exit 1; fi
if ./scripts/fixtures-verify.sh "$(mktemp -d)"; then echo "FAIL: empty selection passed"; exit 1; fi

# No application code exists at Phase-0 exit (PROJECTPLAN.md §3 Phase 0 Exit).
test -z "$(git ls-files 'crates/**' 'apps/**')"
```

### 7.3 Phase-1 / epic-exit assertions — `RT16` and the PR head

```sh
# Every row test this epic flips or gates is in the default run (no filter, no profile selection).
cargo nextest list --locked > target/nextest-list.txt
for t in uds01_frame_header_roundtrip uds02_chunked_partial_frame uds03_body_cap_close_no_reply \
         uds04_send_stall_drop uds05_send_eagain_budget uds07_result_envelope_keys \
         uds09_hello_gate uds10_token_compare uds12_hello_reply_and_capabilities \
         uds26_server_start_stderr uds32_state_paths_anton_cu \
         sch01_list_apps res03_list_envelopes ws01_hello_invoke_list_apps; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: $t is not in the default run"; exit 1; }
done

# The core seam is macOS-free.
cargo check -p cu-core --target aarch64-unknown-linux-gnu --locked

# The one implemented tool; nothing else registered.
cargo nextest run --locked -P integration ws01_hello_invoke_list_apps

# No skipped test, no deferred code, no second transport in our crates.
if grep -RIn '\[ignore\]' crates/ apps/AntonCU/Sources; then echo "FAIL: an #[ignore]d test exists"; exit 1; fi
if grep -RInE 'todo!\(|unimplemented!\(' crates/; then echo "FAIL: a deferred code path exists"; exit 1; fi
if grep -RInE 'TcpListener|UdpSocket|NWListener' crates/; then
  echo "FAIL: a TCP or UDP listener exists"; exit 1; fi
if grep -RInE 'TcpStream|NWConnection' crates/ | grep -v 'crates/cu-macos/src/safari_automation/'; then
  echo "FAIL: a second transport exists"; exit 1; fi

# Coverage: both numbers, both non-zero, one exclusion.
jq -e '.data[0].totals.lines.count > 0 and .data[0].totals.branches.count > 0' \
  target/coverage-summary.json

# Generated UI registry drift: the registry not hand-edited.
node scripts/gen-ui-registry.mjs --check
```

All must exit 0.

## 8 Agents used

| Agent | Tasks |
|---|---|
| `shell-code-writer` | `RT01`, `RT02`, `RT03`, `RT04`, `RT05`, `RT06`, `RT07`, `RT08`, `RT16A` (re-capture probe) |
| `config-writer` | `RT09` (manifests), `RT10` |
| `tdd-rust-writer` | `RT09` (traits, doubles, cross-target test), `RT11`, `RT12`, `RT13`, `RT14`, `RT16` |
| `tdd-swift-writer` | `RT15` |

**Sequential-writer rule.** One writer at a time within a compile unit — the workspace root, `cu-core`,
`cu-macos`, `cu-service`, `apps/AntonCU`. `RT09` lands two commits by file kind, config first, because
the traits cannot compile before the workspace exists. `RT11`–`RT14` all touch `cu-core` and `cu-service`,
so they run serially in that order. `RT15` touches only `apps/AntonCU` and may run in parallel with
`RT11`–`RT14` once `RT09` has created the package. `RT01`–`RT08` edit disjoint fixture areas but share
`fixtures/kimicu-0.7.10/manifest.json`, so their manifest writes are serialized; `RT16A` runs before all
of them and owns the pin block of that manifest. Parallel writing across disjoint units is allowed;
parallel writing inside one unit is not.

**PR fixes.** `pr-fix-rust-writer`, `pr-fix-swift-writer`, `shell-code-writer` and `config-writer` as the
file kind requires; a review fix does not change a task's scope or its acceptance list.

## 9 PR & merge

- **Branch.** `topic/re1-walking-skeleton`, cut from `main`; one PR for the whole epic. The 17 tasks
  (`RT01`–`RT16` plus `RT16A`) land as ordered commits on the branch (Phase 0 first, then Phase 1); the
  merge is a squash.
- **PR body must carry:**
  1. Every parity row this epic gates, quoting the row's `target_tests` cell and naming its fixture path
     (`fixtures/kimicu-0.7.10/...`) — `uds01`, `uds02`, `uds03`, `uds04`, `uds05`, `uds07`, `uds10`,
     `uds12`, `sch01`, `res03` (`match`); `uds09` (`D-01`) (`fixed`). `uds26` (`D-03`) and `uds32`
     (`D-06`) are gated here and flip in RE7 (`RT70`, `RT72`), not in this PR.
  2. `uds05` and `uds10` are `match` with their capture tests (`U-01`/`U-03` retired); the six
     `RT16A` rows (`uds34`–`uds36`, `sch26`–`sch28`) with their `U-50A`–`U-50F` cells and their
     owner, RE2 `RT17A`.
  3. Every `OPEN:` decision taken, with its evidence and the contract updated in the same PR (§12).
  4. The re-pin evidence: 0.7.10 at the pinned sha256, the capture date 2026-12-13, the four artifact
     SHA-256s, the 21-name enum order and the `0x15` sentinel, plus the grep showing no 0.7.6 gate
     reference remains.
  5. The Phase-0 exit evidence: the eight record paths, the manifest hash, and the three verifier runs.
  6. The coverage summary (line %, line count, branch %, branch count), and the `Gate success` run URL
     for the PR head and for `main` after merge.
  7. No AI attribution of any kind (`rules/global-hard-rules.md`).
- **Green-check and merge policy.** The required check is exactly `Gate success`; the branch is up to
  date with `main` before merge; a skipped, cancelled or failed heavy job is red
  (`CI-AND-RELEASE.md` §4.4, §4.5). Squash-merge, then delete the branch. Never commit to `main`; never
  merge with a required context absent or red.
- **Version.** No version bump in this PR (`CI-AND-RELEASE.md` §4.4): the root `[workspace.package]
  version` is set by `RT09` at `0.1.0` and is not a release.

## 10 Deployment steps

**This epic deploys nothing.** No host is modified, no launch agent is registered, no app is installed,
no release is built, signed, notarized or published (`RE7`, `RE9`). The `service` verb runs from
`target/` on a development machine only; tests use a temp `ANTON_CU_DATA_DIR` and never write
`~/Library/Application Support/AntonCU/`.

**Repo-artifact order (the merge order that keeps every commit green).**

1. The re-pinned artifacts, `docs/spikes/` record, `scripts/fixtures-verify.sh` + the Phase-0 fixture
   tree and `manifest.json` (`RT16A`, `RT07`, `RT01`–`RT06`, `RT08`) — no application code exists at
   this point.
2. The workspace root: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `clippy.toml`,
   `.gitignore` additions, and `apps/AntonCU/Package.swift` (`RT09`, config commit), then the traits,
   doubles and seam test (`RT09`, rust commit).
3. `cu-core::uds` codec, paths/token, connection and server (`RT11`–`RT13`).
4. `hello`, `invoke`, `list_apps` and `cu-macos::apps` (`RT14`).
5. The Swift shell and its smoke test (`RT15`).
6. `.config/nextest.toml` and `.github/workflows/ci.yml` (`RT10`), then branch protection.
7. The `ws01` gate test (`RT16`) and the post-merge `Gate success` run.

Nothing in steps 1–7 touches telemetry, the browser bridge, the mockups or the release pipeline.

## 11 Exit criteria

**Phase 0 — de-risk spike gate.** All must hold before `RT09` starts.

- [x] `docs/spikes/` holds `00-README.md`, records `01`–`07` and the eight evidence records `10`–`17`,
      one per probe, each with an evidence path and a status (`PASS`, `PASS (n/m checks; remainder
      deferred to RTnn)`, `ENTRY` or `FAIL`); RT06's record is `ENTRY` for RE7, not `PASS`.
- [x] The oracle is re-pinned to KimiCU 0.7.10 at
      `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398` (captured 2026-12-13); the
      three artifacts carry 21 tools, 21 schemas and the `0x15` sentinel; `PARITY.md` §Oracle pin and
      `fixtures/kimicu-0.7.10/manifest.json` agree; no 0.7.6 gate reference remains; and
      `docs/KIMICU-HOW-IT-WORKS.md` is unchanged and cited as history.
- [x] Every captured fixture is under `fixtures/kimicu-0.7.10/<area>/`, listed in `manifest.json` with a
      SHA-256, and `scripts/fixtures-verify.sh` passes offline from a clean checkout.
- [x] `scripts/fixtures-verify.sh` fails on a tampered fixture and on an empty selection at the Phase-0
      gate; the workspace and shell landed afterwards in `RT09`–`RT16`.
- [x] `U-20`/`U-22` (fixtures captured 2026-12-14; `B-7` resolved), and the resolved `U-39`/`U-41`/`U-42`/`B-8` (RD-17),
      `U-11`/`B-1` (RD-18) and `U-34`/`B-5` (RD-19/D-22) each have a recorded PASS result or an RD;
      `U-11`'s target test remains RE5 `RT55`, `U-34` is retired and `in18` is `fixed`; `U-48` cites its
      fixture and `U-49`/`U-17` stay retired under `RD-14`/`RD-13`.
- [x] The golden-host recipe and observed host results are recorded in `docs/spikes/15-golden-host.md`;
      the host matches 1/7 recipe checks and the TCC grant matrix is unreadable, so RT06 remains
      `ENTRY` for RE7 (not `PASS`); no user data was captured. *(2026-12-28 `RT160` clarification: RT06
      is closed by disposition — see `docs/spikes/15-golden-host.md` §RT160 resolution / closeout.
      Read-only recon records macOS 27.4 (26D5036l) arm64 and the `Odyssey G75F` main display at
      native 3440x1440 with `UI Looks like: 3440 x 1440 @ 60.00Hz` (1:1; verified, not a claim of scale
      locking); synthetic-app provisioning is dispositioned to per-run targets and per-run temporary
      signed `ca.buckaway.anton-cu.harness` bundles in the conformance scripts on the `RD-20`
      daily-use host; the TCC grant state became observable indirectly via the public trust probes in
      the `RT156`/`RT157`/`RT158` conformance runs and the live proofs are exercised by the green
      `tcc-integration` lane on `main` (run `52227710399`, head `edfed53`, 2026-12-28; `RT163`);
      `TCC.db` was not read; the earlier `ENTRY` history is kept; no user data was captured.)*

**Phase 1 — walking skeleton.** All must hold at the epic exit.

- [x] `-P integration: ws01::ws01_hello_invoke_list_apps` runs in CI's `test` job on `macos-15`
      (`PROJECTPLAN.md` §3 Phase 1 Exit; `CI-AND-RELEASE.md` §3.1) and drives the real socket:
      `hello` → `invoke` → `list_apps` → envelope with `id`/`request_id`/`session_id`, and the shell
      renders the reply.
- [x] `Gate success` is the only required check and is green; every heavy job ran or the aggregator
      failed (a skipped job is red).
- [x] Coverage is ≥ 90% line **and** ≥ 90% branch with non-zero counts on the workspace, and the only
      exclusion is `src/main.rs`.
- [x] No tool other than `list_apps` is registered; `hello.methods` advertises the frozen 21 names and
      the dispatcher refuses the other 20 with a typed error.
- [x] The Swift shell builds, passes its smoke test, and stays within the ~3,000-line design goal (not a gate).
- [x] The 13 rows in §3's trace table have their gate tests green; the eleven RE1-owned rows read
      `match`/`fixed`, `uds26`/`uds32` are gated here and flip in RE7, and `uds05`/`uds10` are `match`
      with their capture tests (U-01/U-03 retired). The six `RT16A` rows (`uds34`–`uds36`,
      `sch26`–`sch28`) are recorded `unverified` with their `U-50A`–`U-50F` cells and their owning task
      RE2 `RT17A`.
- [x] No `BLOCKING:` is open against this epic (`B-10` was closed at entry by the plan-set close-out
      commit, pre-RE1); no `todo!()`, no `TBD`, no "later" in the diff.

**Status as of 2026-12-14: DONE — merged to `main` via PR #14.** `RT16A` re-pinned the oracle to
KimiCU 0.7.10 (21 tools, sentinel `0x15`) and the Phase-0 evidence records `10`–`17` are committed.
`RT01`–`RT16` landed the workspace (`crates/cu-core`, `crates/cu-macos`, `crates/cu-service`), the
shell skeleton (`apps/AntonCU`), the merge gate (`.github/workflows/ci.yml`), the offline verifier
(`scripts/fixtures-verify.sh`) and the fixture tree (`fixtures/kimicu-0.7.10/`). The 2026-12-14
captures resolved RT03 (RD-17, B-8) and RT08 (RD-18/RD-19, B-1/B-5), and `uds05`/`uds10` capture tests
flipped both rows; O-4/O-5 and branch protection O-7 are closed. The PR head passed `Gate success`
and was squash-merged to `main`; the topic branch was deleted. All exit criteria above are met
except RT06, which remains `ENTRY` for RE7 (not `PASS`): the host matches 1/7 recipe checks and the
TCC grant matrix is unreadable.

## 12 Open questions & risks

### Open questions

Each line is `OPEN: <question> — <options> — <evidence>`. The executing agent picks the option the
source behaviour and repo constraints imply, records the choice and evidence in the PR body, and updates
any changed contract in the same PR. An `OPEN` is never closed by silence.

1. `OPEN: O-1 — which dated nightly carries branch coverage? — options: nightly-2026-12-01 (the
   placeholder single-sourced as `COVERAGE_NIGHTLY` in the gate blocks, `ci.yml` and
   local-development §1) or the earliest dated nightly ≥ 2026-12-01 that ships llvm-tools-preview —
   evidence: docs/spikes/01-toolchain.md §ENTRY (RE1) proves no dated nightly ≥ 2026-12-01 is installed
   and the floating nightly has no llvm-tools; CI-AND-RELEASE.md §2.2/O-1.` Owner `tech-lead-core`
   (`RT10`); fallback: install the next dated nightly after 2026-12-02, add `llvm-tools-preview`, and
   change the one `COVERAGE_NIGHTLY` value plus its copies in `ci.yml`, `CI-AND-RELEASE.md` §2.2/`O-1`,
   `docs/runbooks/local-development.md` §1, sheet §7.1 and the prompt's gate block in the same PR.
2. `OPEN: O-2/O-3 — exact versions of cargo-nextest, cargo-llvm-cov, cargo-deny, cargo-machete,
   cargo-hack and the full-SHA pins of actions/checkout, actions/upload-artifact,
   actions/download-artifact, taiki-e/install-action — options: the versions observed on the plan host
   (nextest 0.9.152, llvm-cov 0.9.2, deny 0.22.0, machete 0.10.1, hack 0.6.46) or newer exact releases —
   evidence: docs/spikes/01-toolchain.md; CI-AND-RELEASE.md §2.2/O-2, O-3 (a floating install is not a
   pin).` Owner `tech-lead-core` (`RT10`); fallback: the observed versions, pinned exactly.
3. `OPEN: O-10 — the Swift line budget — resolved 2026-12-20: the ~3,000-line target (RD-3 says
   "about 3,000") is a design goal tracked in review, not a gate (CI-AND-RELEASE.md §11, O-10).` Owner `tech-lead-core` (`RT15`); design goal: 3,000 lines. `O-4`, `O-5`
   (Swift/Node) and `O-7` are closed (`CI-AND-RELEASE.md` §2.2, §4.5, §11).
4. `OPEN: O-6 — the MSRV — options: 1.85 (the edition-2024 floor) or a later stable the dependency set
   requires — evidence: CI-AND-RELEASE.md §2.2/O-6; local-development.md §1; `cargo hack check
   --rust-version` is gate step 8.` Owner `tech-lead-core` (`RT09`); fallback: 1.85, raised only when a
   dependency forces it, in the same PR that records the reason.
5. `OPEN: RE1-LICENCE — which copyright/licence line opens every new source file? — options: (a) the
   two-line "Copyright (c) 2026. All rights reserved." header (no licence granted, which is the default
   posture of a repo with no LICENSE file); (b) an SPDX identifier once the owner publishes a LICENSE —
   evidence: CODINGSTANDARDS-COPYRIGHT.md requires a header and makes its absence build-blocking; the
   repo root has no LICENSE file; the `.rs` default is a single SPDX line whose identifier does not
   exist yet.` Owner repo owner (`RT09`); fallback: (a), with the identifier recorded in the PR; never
   invented as MIT/Apache.
6. `OPEN: RE1-LAYOUT — does the frame/connection state machine live in cu-core::uds or cu-service::{conn,server}?
   — options: the PARITY target_impl cells (cu-core::uds, generic over Read + Write, as this sheet
   assumes) or DESIGN §3.1's prose (framing and the accept loop in cu-service) — evidence:
   PARITY.md §1 target_impl for uds01/uds02/uds04/uds07; DESIGN.md §3.1, §3.2.` Owner `tech-lead-core`
   (`RT11`–`RT14`); fallback: this sheet's layout (the gate reads the row cells), with DESIGN §3.1
   corrected in the same PR; never both.
7. `OPEN: RE1-OBJC2 — which binding reaches NSWorkspace and the running-application set for list_apps?
   — options: (a) objc2 / objc2-foundation / objc2-app-kit safe wrappers; (b) hand-written
   objc_msgSend FFI inside cu-macos; (c) a Swift shim — evidence: ARCHITECTURE.md §4.1 puts app
   resolution in cu-macos::apps and forbids macOS types across its public API;
   local-development.md rule 3 allows unsafe only behind a cu-macos module that says why; no crate is
   named in the plan set.` Owner `tech-lead-core` (`RT14`); fallback: (a), because it keeps our own
   `unsafe` at zero; record the exact pins in the PR.
8. `OPEN: RE1-CAP-FLAG — what value does requires_approval_token advertise in RE1, before the approval
   policy exists? — options: false (the live value observed in the pinned probe) or true (the design's
   stated posture) — evidence: artifacts/kimicu-uds-protocol.json:146 (the 0.7.10 wire-capabilities
   block); PARITY.md uds12 rationale says the flag is the only dynamic capability; RT52 (RE5)
   implements the policy.` Owner `tech-lead-core`
   (`RT14`); fallback: false, matching the pinned observation, with the policy change in `RT52`.
9. `OPEN: RE1-UNIMPL-CODE — how is a frozen-but-unimplemented tool refused? — options: (a) invalid_request
   with a message naming the tool; (b) a new error code (a compatible change under protocol rule 7 but it
   needs a parity row, which RE1 cannot add); (c) unknown tool: <name> (false: the name is one of the 21)
   — evidence: docs/runbooks/protocol-compatibility.md rule 6/rule 7 and §1.4; source-inventory.md:270
   reserves "unknown tool: <name>" for a name outside the 21, and the 0.7.10 guard compares the
   invalid-method sentinel `0x15`; PROJECTPLAN.md §3 Phase 1 Exit requires a
   typed refusal.` Owner `tech-lead-core` (`RT14`); fallback: (a); the exact message wording is recorded
   in the PR because there is no oracle for it.
10. `RE1-ASM — where does the release assembly step run?` Resolved, not open: app assembly/signing
    runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh. `RT87`
    creates the script in RE9, which therefore owns the step; RE1's §7 gate has no assembly step.
    Evidence: `PROJECTPLAN.md` §4 `RT87`; `CI-AND-RELEASE.md` §4.1 step 9 and §5.2; §1 invariant 6
    bans a step that cannot run. Owner `tech-lead-release` (`RT87`).
11. `OPEN: RE1-GATE-SCRIPT — is "the local gate script" (RT10 acceptance) the documented §9 block or an
    executable scripts/gate.sh? — options: (a) the block, copied and run from the repo root; (b) a new
    scripts/gate.sh wrapper — evidence: CI-AND-RELEASE.md §9 ("identical to CI; copy-paste, do not
    improvise") and local-development.md §3 present the gate as a block; no gate script exists in the
    repo or in any task of the plan.` Owner `tech-lead-core` (`RT10`); fallback: (a); if the owner wants
    (b), it is a plan change, not an RE1 edit.
12. `RESOLVED: RE1-SECURE-EQ — uds10 flips on RT12's test plus the fixture.` `test_uds10_capture_matches_the_token_compare` reads `uds/hello-token-compare.json`; `uds10` is `match` and U-03 is retired. Owner `tech-lead-core` (`RT12`).
13. `RESOLVED: RE1-EAGAIN — the EAGAIN budget is 200 sleeps of 10 ms (retry cap 1999, 2.0 s).` `test_uds05_capture_matches_the_eagain_budget` reads `uds/send-eagain-budget.json`; `uds05` is `match` and U-01 is retired. Owner `tech-lead-core` (`RT13`).
14. `OPEN: Q5/U-05 — does invoke inherit a 180 s default when deadline_ms is absent? — options: the
    committed rule (positive deadline required; absent/zero/negative is invalid_request) or the source's
    observed absent branch (no timer) — evidence: docs/runbooks/protocol-compatibility.md rule 4;
    DESIGN.md §6.3; PARITY.md uds16/U-05; PROJECTPLAN.md §3 Phase 1 Exit requires a positive deadline in
    the gate test.` Owner `tech-lead-core` (`RT49`, RE5); fallback: RE1 implements the committed rule
    and does not pre-empt the row; `uds16` stays `unverified` until `RT49`.

### Blocking

- **B-10 is closed before this epic.** The plan set and `scripts/gen-ui-registry.mjs` are committed by
  the plan-set close-out commit (pre-RE1), which precedes RE1: `docs/PROJECTPLAN.md`,
  `ARCHITECTURE.md`, `DESIGN.md`, `PARITY.md`, `CI-AND-RELEASE.md`, `source-inventory.md`,
  `REQUIREMENTS.md`, `runbooks/`, `diagrams/`, `spikes/` and `scripts/gen-ui-registry.mjs`.
  RE1 does not close B-10 and must not claim to. If any of them is untracked at entry, stop with
  `BLOCKING: B-10 — the plan set or doc tooling is untracked; restore the plan-set close-out commit
  before the branch is cut` — evidence: `git status --short`; `git merge-base --is-ancestor
  f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` exits 0; `PARITY.md` §Capture step 1 refuses a tree
  missing the inventory or the gate. Owner repo owner. If unresolved: `RT01` and `RT07` do not start.
- **The oracle build and the golden host.** The installed KimiCU must be 0.7.10 at
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398` (the `RT16A` re-pin of
  2026-12-13); any other build is
  `BLOCKING: ORACLE-BUILD — install KimiCU 0.7.10 before RT01`. An unreachable golden host is
  `BLOCKING: GOLDEN-HOST — provision the host from the RT06 recipe before RT05`. Neither may be worked
  around with a fixture from another build or a substitute host.
- `B-7` is live in `PARITY.md` §Blocking; `RT01`/`RT02` serve it and name the phase it blocks (`RE2`).
  `B-8` (RD-17), `B-1` (RD-18) and `B-5` (RD-19/D-22) are resolved with their 2026-12-14 fixtures
  (`RT03`, `RT08`); none blocks RE1's own exit.

### Risks

| Risk | Mitigation in this epic | Trigger |
|---|---|---|
| `PR-2` — no source oracle, so a fixture could be fabricated or self-asserting | Source-side assertion before every fixture write; manifest with SHA-256, `kind`, command and assertion; offline verifier; the artifact golden is read, not retyped | A fixture lacks a source-side observation, or a test asserts its own output |
| `PR-3` — AX depth 63/64 and snapshot offsets disagree | `RT01`/`RT02` run before any observation code; `RD-5` selects 63; the fixture decides `match` vs `fixed` and the row is not flipped here | The probe and `RD-5` disagree, or `node_count` moves with a one-level shift |
| `PR-13` — the gate goes green with nothing run | `if: always()` aggregator that fails on `skipped`; nextest and coverage count asserts; no trigger `paths:`; no `continue-on-error` on a gate job (only the optional `core-linux` job is informational); the `ws01` test must appear in `cargo nextest list` | A heavy job is skipped but `Gate success` is green, or a zero-test run passes |
| `PR-1` — a row stays `unverified` at the exit | The epic names its 13 gated rows, including `uds05`/`uds10` (`match` from their capture tests), in the PR body with their fixtures and gate tests | A row is `unverified` without a named fixture and gate test |
| `PR-15` — sizing optimism | Every task is one writer, at most five acceptance criteria, one trace pointer; a discovered second boundary is a letter-suffixed task in the plan, not a widened bullet | A task lists more than one boundary or more than five criteria |
| `PR-6` — the Swift shell grows into tool logic | `RD-3` review; the `NWListener`/`NWConnection` scan; the ~3,000-line design goal tracked in review (not a gate); the shell has no route stack and no `status.get` in RE1 | Review flags the shell over the design goal, or Swift parses a snapshot or decides a permission |
