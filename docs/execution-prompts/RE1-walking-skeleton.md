> Paste everything below the rule into the executing agent.

---

# RE1 — Walking skeleton (Phase 0 + Phase 1)

**Role.** You are the executing agent for epic `RE1` in `/Users/mark/src/anton-cu` (repo
`mbuckaway/anton-cu`). You own the whole epic end to end: the Phase-0 evidence probes and fixtures,
the Cargo workspace and Swift package, the UDS framing/`hello`/`invoke`/`list_apps` path, the shell
status card, the merge gate, and the `ws01` gate test.

**Why it matters.** This is the first executable epic. Every later epic (`RE2`–`RE10`) is a seam on
top of what you land: the one-way crate graph, the one authenticated local control plane, the frozen
21-tool surface and the gate that makes a green check mean something. If the frame, the token, the
handshake or the aggregator is wrong here, every later parity row is built on sand.

**Pairing.** This prompt pairs 1:1 with `docs/epic-task-sheets/RE1-walking-skeleton.md`. Same epic,
same tasks `RT01`–`RT16` plus `RT16A`, same trace ids, same gate commands. Read the sheet; it carries
the per-task detail. If you change one side, change both in the same PR.

**Mandates that apply to every task.**

- **Method.** Strict TDD, tests first, Red → Green → Refactor → validate. The named failing test is
  committed before the implementation. No test is added after the code it proves.
- **Writer.** One writer agent per task: `tdd-rust-writer` for `.rs`, `tdd-swift-writer` for `.swift`,
  `shell-code-writer` for `.sh`, `config-writer` for `.toml`/`.yaml`. `RT09` is the one split task:
  `config-writer` lands the manifests, `tdd-rust-writer` lands the eight traits, the `mockall` doubles
  and the failing cross-target test. PR review fixes go to `pr-fix-rust-writer` / `pr-fix-swift-writer`.
  Do not hand-write a language outside its writer.
- **Coverage.** 90% line **and** 90% branch for Rust (branch on the pinned dated nightly), with
  non-zero raw counts; never excluded beyond `src/main.rs`, never lowered, never averaged, never
  satisfied by a filtered or empty suite. Swift has no Rust floor but must pass `swift test`; the
  ~3,000-line budget is a design goal tracked in review, not a gate.
- **Oracle.** Port behaviour, not vibes. The oracle is the pinned binary
  `/Applications/KimiCU.app/Contents/MacOS/kimi-cu` (KimiCU 0.7.10, Mach-O arm64, sha256
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`), re-pinned 2026-12-13 by
  `RT16A`; the repo pin `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` (checked with
  `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD`); and
  `artifacts/*.json`. Never cite `main`, `HEAD`, a branch, a date or "latest" as an oracle. The
  installed build must report `CFBundleShortVersionString` 0.7.10 and that sha256; any other build is
  `BLOCKING: ORACLE-BUILD`, never an oracle.
- **Fixtures.** Captured from the pin by a read-only probe, asserted on the source side before they
  are written, committed under `fixtures/kimicu-0.7.10/<area>/`, hashed in `manifest.json`, compared by
  exact assert or snapshot. A transcription is not a fixture.
- **Runtime.** No async runtime. Threads: one blocking accept thread with a poll timeout, one reader
  thread per connection, a send lock per connection, one engine worker (`DESIGN.md` §3.4).

## Read first (in order)

1. **Rules.** `${HOME}/.agents/rules/global-hard-rules.md` (no hallucination, never defer work, no AI
   attribution), `${HOME}/.agents/rules/coding-guidelines.md` (the four test categories, the mocking
   rule, the single 90% gate, the Rust/Swift/Shell language rules),
   `${HOME}/.agents/rules/no-silent-failure.md`. The repository has **no `AGENTS.md`** at this
   revision (verified: repo-root listing); the rules above are the ones it would carry.
2. **The sheet.** `docs/epic-task-sheets/RE1-walking-skeleton.md` — read all twelve sections before
   you plan. It is the per-task contract this prompt summarizes.
3. **Plan.** `docs/PROJECTPLAN.md` §1 (fixed vocabulary), §1.2 (scope, change control), §2.1 and §2.2
   (the `RE1` row and its deliverables/depends-on), §3 Phase 0 and Phase 1 (Entry, Prove, Exit), §4
   `RE1` (`RT01`–`RT16`), §5.1 (TDD and coverage), §5.2 (the merge gate), §5.3 (security), §5.6
   (standards), §5.7 (`RE1` count and the requirement→task map), §5.8 (budgets), §6 (`PR-1`–`PR-15`),
   §7.1 (`M0`, `M1`), §7.3 (`B-1`–`B-11` and the open questions), §7.4 (plan status).
4. **Architecture.** `docs/ARCHITECTURE.md` §1.1 (`RD-1`, `RD-2`, `RD-2A`, `RD-5`, `RD-5A`, `RD-7`,
   `RD-11`), §2 (context rules), §3 (containers and lifecycle), §4.1 (crates and dependency rules),
   §5.1 (wire contract), §5.3 (on-disk state and modes), §6 Flow 1 (UDS tool call), §7.3–§7.5 (deny
   floor, edge verification, operator gate), §9.2 (error taxonomy), §9.4 (budgets).
5. **Design.** `docs/DESIGN.md` §2.3 (disposition and the deliberate divergences), §3.1–§3.2 (crate
   graph and target layout), §3.4 (async boundary), §3.5 (feature flags), §5.2 (invariants), §6.1–§6.3
   (framing, handshake, tool messages), §6.7 (serialization pitfalls), §7 (error taxonomy and
   precedence), §8.1–§8.3 (test tiers, coverage, fixtures), §9.2 (cutover gate), §10 (rejected
   alternatives), §11 (`Q1`–`Q15`).
6. **Parity.** `docs/PARITY.md` — §Oracle pin (the shas and the pin-integrity command), §Fidelity
   classes, §RFR register (`RFR-1`–`RFR-13`), §1 UDS control plane (`uds01`–`uds12`, `uds26`,
   `uds32`, `uds34`–`uds36`), §3 (`sch01`, `sch26`–`sch28`), §4 (`res03`), §Divergences (`D-01`,
   `D-03`, `D-06`), §Unverified register
   (`U-01`–`U-11`, `U-20`, `U-22`, `U-34`, `U-48`, `U-50A`–`U-50F`), §Blocking (`B-1`, `B-5`, `B-7`,
   `B-8`, `B-10`),
   §Capture and promotion, §ID integrity. Do not skim it: the row cells are your acceptance proof.
7. **CI.** `docs/CI-AND-RELEASE.md` §1 (invariants), §2.1 (runner labels, the TCC lane), §2.2
   (toolchain and tool pins), §3.1 (`ci.yml`: jobs, names, aggregator, triggers), §4.1 (the ordered
   command list), §4.3 (what makes a green check trustworthy), §4.4 (what a PR must carry), §4.5
   (branch protection), §9 (the local gate), §11 (`O-1`–`O-13`, `SIGN-1`).
8. **Runbooks.** `docs/runbooks/local-development.md` (setup, build/run, the local gate, the banned
   list, the gotchas), `docs/runbooks/protocol-compatibility.md` §1 (the wire contract: framing,
   handshake gates, capabilities, methods, error codes, compatibility rules), §2 (what a protocol
   change must carry), §3 (the artifact pin).
9. **Source evidence.** `docs/source-inventory.md` lines 21–149 (control plane: transport and framing,
   connection lifecycle, message dispatch, capabilities and error codes, peer policy, admission,
   cancellation/deadline, pending registry) and the `list_apps` row at line 198 plus the dispatch
   table at 165–217. `docs/ANTON-CU-DESIGN-AND-FLOW.md` §1.4 (component map), §3 (process model),
   §4.2 (the UDS contract), §14 (flow walkthroughs), §15 (design requirements).
10. **The committed contracts (the machine-readable oracle).**
    `artifacts/kimicu-uds-protocol.json` (framing block, handshake, capabilities, message types,
    `tools` array at lines 74–96), `artifacts/tool-dispatch-table.json`,
    `artifacts/tool-schemas.json` (`list_apps` slice at lines 4–16), `artifacts/key-functions.txt`
    (provenance only). Their SHA-256s are in `PARITY.md` §Oracle pin, re-pinned to 0.7.10 by `RT16A`.
11. **The source oracle and its "tests".** The source is the shipped binary named above; it is **not
    redistributed** and has **no source tree and no test suite** (`Gap 2`). There is therefore no
    source test file to read. The source-side "test" is the assertion you write into the capture harness
    before a fixture is written (`PARITY.md` §Capture and promotion step 2: assert `hello.ok == true`,
    21 methods, 14 capabilities, the expected envelope keys, the expected exact string). Read
    `docs/spikes/00-README.md`, `docs/spikes/01-toolchain.md` (the installed toolchain and the
    coverage-nightly gap), and `docs/spikes/03-uds-peer-validation.md` (what the peer probe could and
    could not prove; the peer gate itself is `RE5`).
12. **Standards.** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md`,
    `CODINGSTANDARDS-SWIFT.md`, `CODINGSTANDARDS-SHELL.md`, `CODINGSTANDARDS-COPYRIGHT.md`,
    `CODINGSTANDARDS-SIMPLELANG.md`, `CODINGSTANDARDS-SIMPLECODE.md`.
13. **Writer specs.** `${HOME}/.agents/agents/tdd-rust-writer.md`,
    `tdd-swift-writer.md`, `config-writer.md`, `shell-code-writer.md`,
    `senior-software-developer.md` (the canonical writer authority table).
14. **The repo facts.** `README.md`; `.gitignore` (today: `docs/re/`, `vendor/`, `.tools/`,
    `mockups/node_modules/`, `mockups/dist/`, `.playwright-cli/`, `.DS_Store`, `*.log` — no `target/`,
    no `dist/`); `scripts/gen-ui-registry.mjs` (exists and runs in the gate); `docs/spikes/` holds
    records `00`–`07` only.

### UI contract (read first)

RE1 consumes three of the ten frozen `docs/ui/` build-contract documents (`R-92`;
`docs/PROJECTPLAN.md` §2.3). They bind `RT15` only; read them before you write the plan-mode plan.

| Document | One-line purpose |
|---|---|
| `docs/ui/README.md` | index and authority order, the document map, naming rules, the non-negotiable security posture, evidence labels and the change process for the contract |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy and display clamping, backed by `docs/ui/ui-measurements.json` |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, owner, origin, default, states, visibility, enablement, action and copy key; generated from the control spec, never hand-edited |

`docs/runbooks/mockups-to-mac-app.md` is the process companion, not one of the ten; RE1 cites the
three above and no more. RE11 keeps the reference graph current and verifies these references by
review; there is no automated docs gate (removed 2026-12-21).

## Mission

**Outcome.** A real shell connects to a real service over the real `ANTON-CU-UDS-1` socket on the
golden host, completes `hello`, invokes `list_apps` with a positive `deadline_ms`, receives the typed
result envelope (`id`/`request_id`/`session_id`), and renders the service status and the app count.
The same flow is `-P integration: ws01::ws01_hello_invoke_list_apps`, and `Gate success` is the only
required check on `main`. Before that, Phase 0 closes the de-risk spike gate with eight probes, their
fixtures and an offline verifier.

**Entry condition.** `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` is an ancestor of `HEAD`
(`git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD`); the four
artifact SHA-256s and the binary SHA-256 match `PARITY.md` §Oracle pin; the installed KimiCU reports
`CFBundleShortVersionString` 0.7.10 and the pinned binary SHA-256 (the `RT16A` re-pin of 2026-12-13),
and any other build stops the epic
before `RT01` with `BLOCKING: ORACLE-BUILD`; `git status --short` is clean.
The plan set, `docs/runbooks/`, `docs/diagrams/`, `docs/spikes/` and `scripts/gen-ui-registry.mjs`
are committed by the plan-set close-out commit (pre-RE1), which precedes
RE1, so `B-10` is already closed at entry — RE1 does not close it. A missing doc set is a stop
condition: `BLOCKING: B-10` (§Rules of engagement), and `RT01` does not start. The golden host is
reachable (macOS 14, arm64, fixed scaling, no network, dedicated user, synthetic apps — recipe wording
at RE1 entry; RD-20 adopts the observed macOS 27.3 (build 26C60) arm64 host with the recorded accepted
deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed
display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06
items) and macOS 14 as the deployment floor, `docs/spikes/15-golden-host.md`); `RT06` verifies
it and provisions it from the committed recipe. If it is not reachable, stop with
`BLOCKING: GOLDEN-HOST` before `RT05`.

**Deliverables, in execution order.** Each entry names its task, trace id, the proof, and the
acceptance. Numbering is identity, not sequence: `RT16A` runs first because it lands the pin every
later assertion checks, then `RT07` because every other probe's acceptance invokes the verifier it
builds.

1. **`RT07` — offline fixture verifier** (`RFR-1`). `scripts/fixtures-verify.sh`
   (`#!/bin/bash`, Bash 3.2, optional root argument defaulting to `fixtures/kimicu-0.7.10`) re-hashes
   every file in `manifest.json`, checks the pin block, fails on a missing or extra file, makes no
   network call. Record: `docs/spikes/16-fixture-verifier.md`.
   *Acceptance:* clean checkout verifies offline; a one-byte append fails non-zero; an empty selection
   fails non-zero; run as a local Phase-0 gate step (CI does not call it; there is no automated docs
   gate, removed 2026-12-21); the manifest shape is recorded.
   *Writer:* `shell-code-writer`.
2. **`RT01` — AX depth bound probe** (`RFR-7`; `ax02`, `U-20`, `B-7`). Re-disassemble the pinned
   binary read-only, resolve depth 63 vs 64, commit `fixtures/kimicu-0.7.10/ax/depth-bound.json` and
   `docs/spikes/10-ax-depth.md`.
   *Acceptance:* the record holds the command, the observed boundary, the evidence path and the RD-5
   decision (63); the fixture is hashed; the verifier passes; `U-20` cites the fixture; the binary sha
   is unchanged.
   *Writer:* `shell-code-writer`.
3. **`RT02` — snapshot payload layout probe** (`RFR-7`; `ax12`, `U-22`, `B-7`). Resolve `nodes` +0x50
   vs +0xa0 by one read-only re-disassembly; commit `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`
   and `docs/spikes/11-snapshot-payload-layout.md`.
   *Acceptance:* every disputed offset and the resolved layout are recorded with addresses; the
   fixture is hashed; the verifier passes; `U-22` cites it; the record states the `match`-vs-`fixed`
   consequence without flipping the row.
   *Writer:* `shell-code-writer`.
4. **`RT03` — recording privacy probe** (`RFR-10`; `U-39`, `U-41`, `U-42`, `B-8`). Capture the
   `RecordDisposition` map (`0x00`, `0x43`, `0x02`, `0x01`, `0x80`), the redactor patterns and
   replacement token, and secure-input payload handling into
   `fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json`; record
   `docs/spikes/12-recording-privacy.md`.
   *Acceptance:* raw observed values and bounded evidence per fixture (fixtures captured
   2026-12-14; B-8 resolved by RD-17); a future failed sub-probe would open `BLOCKING B-8` and be
   recorded as-is; the record names `RT79`/`RT80`; synthetic data only; the verifier passes
   for what landed.
   *Writer:* `shell-code-writer`.
5. **`RT04` — state-schema probe** (`RFR-12`; `U-48`, `D-20`, `D-21`). Pin
   `update-state.json`, `auto-upgrade-status.json`, `pending-upgrade.txt` and the recovery journal into
   `fixtures/kimicu-0.7.10/update/state-schemas.json`; record the desktop-access shape and the
   `drag_paths` result envelope as source facts or registered target choices (`RD-14`, `RD-13`);
   record `docs/spikes/13-state-schema.md`.
   *Acceptance:* fixtures committed and hashed; the record separates facts from target choices;
   verifier passes; `U-48` cites its fixture; `U-49`/`U-17` stay retired.
   *Writer:* `shell-code-writer`.
6. **`RT05` — UDS dynamic probe** (`RFR-1`; `U-01`–`U-11`). On the golden host, exercise framing, the
   hello token, absent `deadline_ms`, approval exemption and same-user peer acceptance; record the
   transcript and the fixtures under `fixtures/kimicu-0.7.10/uds/`; record `docs/spikes/14-uds-probe.md`.
   *Acceptance:* read-only and re-runnable; each observed byte/count pinned; the fixtures the register
   names are captured and hashed (`uds/send-eagain-budget.json`, `uds/response-too-large.json`,
   `uds/hello-token-compare.json`, `uds/runtime-token-provenance.json`,
   `uds/invoke-deadline-default.json`, `uds/id-type-preservation.json`,
   `uds/peer-policy-seccode-errors.json`, `uds/approval-policy.json`); discrepancies with
   `artifacts/kimicu-uds-protocol.json` are findings; the record names each `U-01`…`U-11` status; the
   permissive source peer gate is recorded as observed, not copied (`RD-2`/`D-13`).
   *Writer:* `shell-code-writer`.
7. **`RT06` — golden-host TCC probe** (`RFR-11`). Verify the golden host against the entry condition and
   provision it if it is not yet set up; prove a re-signed build
   re-prompts for Accessibility and Screen Recording, and record the Input Monitoring state (Gap 46);
   record `docs/spikes/15-golden-host.md` with the host recipe. Read
   `docs/runbooks/permissions-and-tcc.md` (the grant model, and why a hosted runner cannot hold a
   grant) and `docs/spikes/07-signing-notarization.md` (the re-sign mechanism this probe exercises)
   first.
   *Acceptance:* the recipe is committed and re-runnable; the host is reachable and matches the entry
   condition, or the task provisions it from the recipe and records the result; the before/after-re-sign
   grant matrix is recorded, or its unreadable state is recorded and RT06 is left `ENTRY` for RE7 (not
   `PASS`, host matches 1/7 recipe checks); the Input Monitoring raw string is observed or explicitly
   missing; no user data is captured; the record names the later tasks that depend on the host.
   *Writer:* `shell-code-writer`.
8. **`RT08` — control-surface de-risk probe** (`RFR-4`; `U-11`/`B-1` resolved by RD-18, `U-34`/`B-5`
   resolved by RD-19/D-22). Pin the MCP observation-state bound/eviction and the `debug_tap`
   availability fact into fixtures and a decision record `docs/spikes/18-control-surfaces.md`.
   *Acceptance:* `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` and
   `fixtures/kimicu-0.7.10/input/debug-tap-availability.json` are committed and hashed (captured
   2026-12-14); the recovered tracker is 128 entries keyed by Surface with oldest-revision eviction
   and session scope (RD-18); `in18` is `fixed` (D-22/RD-19) and U-34 retired; the record names the
   dependent phases (`RE5` `RT55` for U-11; `RE10` `RT97` for the release-gated port); the verifier
   passes.
   *Writer:* `shell-code-writer`.
9. **`RT09` — workspace, crate skeleton and platform seam** (`RFR-1`; `R-10`, `R-100`, `R-110`,
   `R-111`, `R-113`, `R-114`). Cargo workspace (`crates/cu-core`, `crates/cu-macos`,
   `crates/cu-service`), Swift package `apps/AntonCU`, root `[workspace.package]` (`version`,
   `edition = "2024"`, `rust-version`), `rust-toolchain.toml` pinning `1.100.0`, `deny.toml`,
   `clippy.toml` (`disallowed-types` for `std::net::{TcpListener, TcpStream, UdpSocket}`),
   `.gitignore` gains `target/` and `dist/`. Define in `cu-core` the six core traits (Observation,
   Capture, Input, Permissions, Process and windows, Security and installation) plus the clock and path
   traits, with no macOS type in any signature.
   *Acceptance:* `cargo metadata` lists the three crates and the app builds; `cargo check --workspace
   --locked` passes on arm64; the one-way graph is asserted by a test and no `Tcp*`/`UdpSocket` symbol
   exists; the `test-platform` fake implements all eight traits; `cargo check -p cu-core --target
   aarch64-unknown-linux-gnu` proves the seam is macOS-free.
   *Writer:* split by file kind, two commits for the one task. `config-writer` takes the manifests —
   `Cargo.toml`, `rust-toolchain.toml`, `deny.toml`, `clippy.toml`, `apps/AntonCU/Package.swift` and the
   `.gitignore` edit. `tdd-rust-writer` takes the eight traits, the `mockall`-generated doubles behind
   `test-platform`, and the failing cross-target seam test. `OPEN: O-6` (MSRV: 1.85 floor or the later
   stable the dependency set needs) and `OPEN: RE1-LICENCE` (the header line; default "Copyright (c) 2026.
   All rights reserved.", never an invented SPDX id) apply here.
10. **`RT11` — protocol, framing and wire codec** (`RFR-1`; `uds01`, `uds03`, `uds07`).
    `FrameCodec` (4-byte LE `u32` + opaque JSON, `MAX_BODY = 8 MiB`), the result envelope, `WireKeys`
    snake_case and `RpcId` type preservation.
    *Acceptance:* `uds01_frame_header_roundtrip` red first and green; `uds03_body_cap_close_no_reply`
    and `uds07_result_envelope_keys` pass; the golden is generated from
    `artifacts/kimicu-uds-protocol.json`, not hand-copied.
    *Writer:* `tdd-rust-writer`. `OPEN: RE1-LAYOUT` applies: land the frame/connection state machine in
    `cu-core::uds` (generic over `Read + Write`) as the `PARITY.md` `target_impl` cells require, and
    correct `DESIGN.md` §3.1's prose in the same PR — never both layouts.
11. **`RT12` — paths, token and `secure_eq`** (`RFR-3`; `uds32` fixed `D-06`, `uds10` `match`,
    `U-03` retired). `InstallPaths` (`~/Library/Application Support/AntonCU/` 0700; `runtime.sock`,
    `runtime.token`, `runtime.sock.lock` 0600) with the explicit `ANTON_CU_DATA_DIR` override for
    tests and dev, and a constant-time token compare with no data-dependent early exit.
    *Acceptance:* `uds32_state_paths_anton_cu` and `uds10_token_compare` red first and green; length
    differences fail without an early exit; the token is a 36-byte UUID, absent from every diagnostic.
    *Writer:* `tdd-rust-writer`. `test_uds10_capture_matches_the_token_compare` reads `U-03`'s fixture
    (`uds/hello-token-compare.json`), so `uds10` is `match`; `RE1-SECURE-EQ` is resolved.
12. **`RT13` — UDS server and connection I/O** (`RFR-1`; `uds02`, `uds04`, `uds26` fixed `D-03`,
    `uds05` `match`, `U-01` retired). Bind and chmod the socket; accept one connection per readiness event;
    receive 64 KiB per event with a partial-frame accumulator; send non-blocking with the 10 ms × ~200
    `EAGAIN` budget; enforce the 8 MiB cap; write the start line. Server loop in `cu-service::server`;
    frame/connection state machine in `cu-core::uds::conn`. Safe std only: `set_nonblocking(true)` and
    `ErrorKind::WouldBlock` give the `EAGAIN` path without `unsafe`.
    *Acceptance:* `uds02_chunked_partial_frame`, `uds04_send_stall_drop`, `uds05_send_eagain_budget`
    and `uds26_server_start_stderr` red first and green; a stalled client is dropped with the pinned
    line `anton-cu runtime: dropping stalled client (send blocked >2s)\n`; `recv <= 0` closes with no
    retry.
    *Writer:* `tdd-rust-writer`. `test_uds05_capture_matches_the_eagain_budget` reads `U-01`'s fixture
    (`uds/send-eagain-budget.json`: 200 sleeps of 10 ms, retry cap 1999, 2.0 s), so `uds05` is `match`;
    `RE1-EAGAIN` is resolved.
13. **`RT14` — hello, invoke and `list_apps` end-to-end** (`RFR-5`; `uds09` fixed `D-01`, `uds12`,
    `sch01`, `res03`). The `hello` handshake; minimal `invoke` admission; the dispatcher; `list_apps`
    over `cu-macos::apps` (workspace scan, `NSWorkspace`, running-wins dedupe, name sort, pid 0 for
    not-running). `hello.methods` advertises the frozen catalog from
    `artifacts/kimicu-uds-protocol.json` `methodsInEnumOrder` (20 names by default; 21 with the
    `debug-tap` feature, RD-19/D-22); only `list_apps` has a handler.
    *Acceptance:* `uds09_hello_gate` and `uds12_hello_reply_and_capabilities` red first and green;
    `sch01_list_apps` and `res03_list_envelopes` pass; a known-but-unimplemented tool is refused with a
    typed error, never panics.
    *Writer:* `tdd-rust-writer`. Three `OPEN`s apply here: `RE1-OBJC2` (prefer objc2/objc2-app-kit
    safe wrappers so our own `unsafe` stays zero; record the pins), `RE1-CAP-FLAG`
    (`requires_approval_token: false` in RE1, matching the pinned probe; the policy is `RT52`), and
    `RE1-UNIMPL-CODE` (`invalid_request` with a message naming the tool; no new error code, no
    `unknown tool` lie, wording recorded in the PR).
14. **`RT15` — shell walking skeleton** (`RFR-11`; `R-91`). `MenuBarExtra` status item, `NSPanel`
    shell, `UDSClient` actor (lazy connect, request correlation, bounded reconnect), status card
    rendering service status plus the `list_apps` count. `hello` + `invoke list_apps` only — no
    `status.get`, no tool logic, no snapshot parsing, no persistence beyond view state.
    *Acceptance:* the `swift test` smoke test drives a test-owned AF_UNIX listener; the shell performs
    no tool logic and no persistence; an unreachable service renders a typed error, never an endless
    spinner; the ~3,000-line design goal is tracked in review (not a gate).
    *Writer:* `tdd-swift-writer`. `O-10` is closed (2026-12-20): the ~3,000-line budget is a design
    goal tracked in review, not a gate; it covers production Swift sources only (RD-3/RD-26).
    *UI contract:* control ids, roles and states → `docs/ui/UI-INVENTORY.md`; panel and status-card
    geometry → `docs/ui/UI-GEOMETRY.md`; presentation-only posture → `docs/ui/README.md`.
15. **`RT10` — merge gate** (`RFR-1`; `R-91`, `R-115`). `.github/workflows/ci.yml` with `lint`, `test`,
    `core-linux`, `swift`, `ui-registry`, `gate` (`Gate success`), triggers verbatim
    (`pull_request`, `push: branches: [main]`, `workflow_dispatch`), no `paths:`, no
    `continue-on-error` on any gate job (the optional informational `core-linux` job carries it and is
    not in `gate`'s `needs:`), an `if: always()` aggregator that fails on
    `skipped`/`cancelled`/`failure`; CI does not call `scripts/fixtures-verify.sh` (it stays a local
    Phase-0 gate step; there is no automated docs gate, removed 2026-12-21). `.config/nextest.toml` gives the `unit`,
    `functional`, `integration` profile names as local filters and leaves the default unfiltered.
    Branch protection matches `CI-AND-RELEASE.md` §4.5.
    *Acceptance:* the aggregator fails on a skipped/cancelled/failed heavy job; no trigger-level
    `paths:`; `main` is PR-only in the documented settings; the local gate
    (`CI-AND-RELEASE.md` §9 / `docs/runbooks/local-development.md` §3) reproduces the same order and
    exits 0.
    *Writer:* `config-writer`. `OPEN`s: `O-1` (dated nightly; the placeholder `nightly-2026-12-01`,
    else the earliest dated nightly ≥ 2026-12-01 with `llvm-tools-preview` — one `COVERAGE_NIGHTLY`
    value, changed together in `ci.yml`, §2.2/`O-1`, the runbook, the sheet §7.1 and this prompt's gate
    block), `O-2`/`O-3` (exact gate-tool versions and full-SHA action pins; the observed
    versions are nextest 0.9.152, llvm-cov 0.9.2, deny 0.22.0, machete 0.10.1, hack 0.6.46),
    `O-10` (resolved: ~3,000-line Swift budget design goal, not a gate), and `RE1-GATE-SCRIPT` (the local gate is the documented §9 block;
    no new wrapper script). `O-4`/`O-5` (Xcode/Node image defaults; checksummed SwiftLint 0.65.1 and
    SwiftFormat 0.64.7) and `O-7` (0 required approvals, verified 2026-12-14) are closed in
    `CI-AND-RELEASE.md` §2.2, §4.5 and §11. `RE1-ASM` is settled, not open: app assembly/signing runs
    only in release.yml build-sign (RE9; `RT87` creates the script), so this gate has no assembly step.
    `tcc-integration` is **not** added in RE1 (its filter is fixed at RE4). Superseded
    2026-12-28: the `tcc-integration` job is now added by RE12 `RT155` (PR #39, squash `edfed53`);
    the first green lane run on `main` is CI run `52227710399` (push, head `edfed53`), with pre-merge
    validation run `52222684623` (head `c9bb2b9`) green including the lane; `O-13`/`OPEN-7` closed.
16. **`RT16` — walking-skeleton gate test** (`PROJECTPLAN.md` §3 Phase 1 Exit; the epic gate test,
    no `PARITY.md` row). Author
    `-P integration: ws01::ws01_hello_invoke_list_apps` on the real socket and wire it into the default
    run.
    *Acceptance:* it fails before `RT14` lands and passes after; it asserts `id`/`request_id`/
    `session_id`, the method list derived from the artifact (20 names by default, 21 with the
    `debug-tap` feature; RD-19/D-22), the capability map and the typed `list_apps` value;
    `Gate success` is green on `main`; coverage is ≥ 90/90.
    *Placement:* `crates/cu-service/tests/` (it needs the real binary and the real platform), so the
    `core-linux` job's `cargo nextest run -p cu-core` never runs it. It runs in CI's `test` job on
    `macos-15` (`CI-AND-RELEASE.md` §3.1); it needs no TCC grant.
    *Writer:* `tdd-rust-writer`.
17. **`RT16A` — oracle re-pin and 21-tool contract** (`RFR-5`; `uds34`–`uds36`, `sch26`–`sch28`;
    `U-50A`–`U-50F`). Runs first, before `RT07`. Re-capture the three artifacts from the installed
    KimiCU 0.7.10 (sha256 `30185f52…`) read-only on 2026-12-13, record the new SHA-256s in
    `PARITY.md` §Oracle pin and `fixtures/kimicu-0.7.10/manifest.json`, and freeze the 21-name surface:
    `subscribe_system_state`, `get_system_state`, `unsubscribe_system_state`, the 21 `methods` in enum
    order, the 21 schemas and the invalid-method sentinel `0x15`. Add parity rows `uds34`–`uds36` and
    `sch26`–`sch28`, all `unverified`; their handlers land in RE2 `RT17A` — a dependency note only, do
    not edit the RE2 sheet. `docs/KIMICU-HOW-IT-WORKS.md` stays historical: it records 0.7.6 behaviour
    and is cited as history, never re-pinned.
    *Acceptance:* every oracle pin in the sheet, this prompt, `PARITY.md` and the manifest reads 0.7.10
    at that sha256 and no 0.7.6 gate reference remains; the three artifacts are re-captured and hashed;
    `hello.methods` and the catalog both carry the 21-name frozen list in enum order (20 in the
    default/release build with `debug_tap` omitted; RD-19/D-22); the sentinel is `0x15`; the
    six new rows exist with their `U-50A`–`U-50F` cells, each `unverified` with a named fixture;
    `docs/KIMICU-HOW-IT-WORKS.md` is unchanged.
    *Writer:* `shell-code-writer` for the re-capture probe; the artifact, `PARITY.md` and sheet edits are
    the epic owner's.

**Epic exit.** Phase 0 Exit and Phase 1 Exit both pass, checkable in the sheet §11: eight records; a
hashed fixture tree; a verifier that passes clean, fails tampered, fails empty; the 0.7.10 pin with 21
tools in the catalog and in `hello.methods`; no application code at Phase-0 exit; then `ws01` green in
CI's `test` job on `macos-15`, `Gate success` the only required check and green, 90/90 non-zero coverage
with `src/main.rs` the only exclusion, only `list_apps` registered, the Swift shell within budget, 11
parity rows `match`/`fixed` with `uds05`/`uds10` reported `unverified`, and the six `RT16A` rows
`unverified` and owned by RE2 `RT17A`.

## Rules of engagement

**Plan mode first.** Before you write a file, produce a plan in plan mode that contains, at minimum:
(1) the execution order from the sheet §3 (`RT16A` → `RT07` → `RT01`–`RT06` → `RT08` → `RT09` →
`RT11`–`RT14` → `RT15` → `RT10` → `RT16`) with the writer named per task; (2) the exact file list each
task creates or changes; (3) the failing test name and command per code task; (4) every `OPEN:` you will
decide, with the option you will take and its evidence; (5) the Phase-0 gate run and the Phase-1 gate
run as command blocks. Do not start a task whose entry condition is false.

**Topic branch.** Cut `topic/re1-walking-skeleton` from `main`. One PR for the whole epic; squash-merge;
delete the branch. Never commit to `main`.

**Per-task agent tags and serial writes.** Each task's commit message carries its `Agent:` tag
(`shell-code-writer`, `config-writer`, `tdd-rust-writer`, `tdd-swift-writer`); `RT09` carries one per
commit, config then rust. One writer at a time within a compile unit — workspace root, `cu-core`,
`cu-macos`, `cu-service`, `apps/AntonCU`. `RT11` → `RT14` share `cu-core`/`cu-service` and are serial.
`RT15` is disjoint once `RT09` exists. `RT16A` runs first and owns the pin block of
`fixtures/kimicu-0.7.10/manifest.json`; `RT01`–`RT08` serialize their manifest writes behind it.
Parallel writing is allowed only across disjoint units.

**`OPEN:` and `BLOCKING:`.**

- `OPEN: <question> — <options> — <evidence>`: the source tree does not settle it. Pick the option the
  source behaviour and repo constraints imply, record the choice and evidence in the PR body, and update
  any changed contract in the same PR. Never close an `OPEN` by silence.
- `BLOCKING: <decision/dependency> — <exact decision needed>`: not resolvable from the repo. Stop the
  epic, leave the branch green at the last completed task, report the blocker. Never guess, stub or
  park it as "later".
- **`B-10` is closed before this epic.** The plan set and `scripts/gen-ui-registry.mjs` are committed
  by the plan-set close-out commit (pre-RE1), which precedes RE1, so `B-10` is closed at entry. RE1 does not
  close it and must not claim to. If any of `docs/PROJECTPLAN.md`, `ARCHITECTURE.md`, `DESIGN.md`,
  `PARITY.md`, `CI-AND-RELEASE.md`, `source-inventory.md`, `REQUIREMENTS.md`, `runbooks/`,
  `diagrams/`, `spikes/` and `scripts/gen-ui-registry.mjs` is missing from
  the tree at entry, that is a stop condition:
  `BLOCKING: B-10 — the plan set or doc tooling is untracked; restore the plan-set close-out commit
  before the branch is cut`. Evidence: `git status --short`; `git merge-base --is-ancestor
  f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` exits 0; `PARITY.md` §Capture step 1 refuses a tree
  missing the inventory or the gate. Do not start `RT01` if it fires.
- **Probes and blockers.** `RT03` (`B-8`, RD-17) and `RT08` (`B-1`, RD-18; `B-5`, RD-19/D-22) are
  resolved with their 2026-12-14 fixtures; `RT01`/`RT02` resolved `B-7` with their 2026-12-14 fixtures. `U-34` is retired
  and `in18` fixed; `U-11` remains active until RE5 `RT55`. None of them blocks RE1's own exit.

**Do not invent APIs.** Mirror the source names and semantics: `ANTON-CU-UDS-1`, the 21 tool names,
JSON keys, error codes, the exact strings (`hello required`, `hello, matching session_id, and supported
method required`, `request_id is already in flight`, `request is not in flight`,
`approval_token is invalid or missing`, `unknown tool: <name>`, `finish_cell requires a live menu owner
and no in-flight requests`, `anton-cu runtime: listening on UDS\n`,
`anton-cu runtime: dropping stalled client (send blocked >2s)\n`,
`bad args: running_only must be a boolean`), the paths, the modes and the budgets. If the evidence does
not name a value, it is an `OPEN`, not a guess.

**Scope discipline.** Land only `RT01`–`RT16` plus `RT16A`. Do not add the other 20 tools, `cancel`,
`finish_cell`, the admin tier, the MCP front-end, peer `SecCode`, AX/capture/input, recording, routes,
the launch agent, packaging or signing. The three `*_system_state` handlers belong to RE2 `RT17A`; RE1
freezes their names and schemas only and does not edit the RE2 sheet. Do not edit `PARITY.md` §RFR
register, §Divergences or §Unverified register, or `ARCHITECTURE.md` §1.1: you cite them and flip only
the rows RE1 owns.

**Change control.** A scope change updates `PROJECTPLAN.md` and the design decision list in the same PR.
No task is split, merged or re-scoped silently. A new task is a letter suffix with the next free trace
id; `RT16A` is that task here, `RT16` keeps its id, and no existing id was renumbered.

## Development standards

- **Toolchain.** Stable `rustc`/`cargo` **1.100.0**, edition **2024**, pinned in `rust-toolchain.toml`
  (`docs/spikes/01-toolchain.md` proved edition 2024 on that compiler). MSRV is
  `[workspace.package] rust-version` (`OPEN: O-6`; edition-2024 floor 1.85). Branch coverage runs on a
  **dated** nightly ≥ `2026-12-01` with `llvm-tools-preview` (`OPEN: O-1`); a floating `nightly` or a
  `rustup default nightly` is forbidden. Swift builds arm64 only with an explicit
  `arm64-apple-macos14.0` deployment target (the host SDK is 27.2).
- **Panics and `unsafe`.** `#![forbid(unsafe_code)]` on `cu-core` and `cu-service`. `unsafe` only inside
  a `cu-macos` module whose file states why; prefer a safe binding layer so the crate's own `unsafe`
  stays at zero. No `unwrap`, `expect`, `panic!`, `todo!()` or `unimplemented!()` in library code; a
  test may `expect` on its own fixture.
- **Errors.** Typed only: the eight frozen codes plus `response_too_large` for transport/admission; the
  typed result envelope for tools. No silent fallback to a less-safe path (`DESIGN.md` §4.2 rule 6).
- **No banned crates.** No async runtime (`tokio`, `async-std`, `smol`); no HTTP server/client used as a
  server; no telemetry, analytics or crash-reporting crate; no third-party updater; no crate that opens
  TCP/UDP as a listener. `mockall` is the only test-double library; unit-test doubles are generated by
  it, never hand-rolled. `serde`/`serde_json` and one macOS binding crate are the expected runtime
  dependencies — each pinned exactly when first used.
- **Dependencies.** Library first; an exact pin (`=x.y.z`) in `[workspace.dependencies]`; promote on
  first use; `Cargo.lock` committed; `cargo deny check` and `cargo machete` clean. Never bump or add a
  dependency to make a capture or a test pass (`PARITY.md` §Capture step 2).
- **Clocks and crypto.** One injected monotonic clock trait; no wall-clock in socket or deadline code.
  The token compare is constant-time and length-safe; no hashing or "encryption" is invented.
- **TDD placement and naming.** `unit` tests beside the module in `src/`; `functional`/`integration`
  under `tests/`. Test names match the `PARITY.md` row name exactly (`uds01_frame_header_roundtrip`,
  `ws01_hello_invoke_list_apps`, …). No `#[ignore]`, no `cfg`-gated-off test, no filtered default run.
- **Security.** One 0600 AF_UNIX socket under a 0700 root; no TCP/UDP/loopback listener, no NSXPC, no
  Mach service, no telemetry egress (`R-01`, `R-02`, `RD-7`). Tests use a temp `ANTON_CU_DATA_DIR` and
  never write `~/Library/Application Support/AntonCU/`. Never log, echo or place the token in an error.
- **Copyright.** Every new `.rs` file opens with the SPDX/header line; every `.swift` file with the
  `.swift` header; every `.sh` file with the required description header. The identifier is
  `OPEN: RE1-LICENCE`; never invent MIT/Apache.
- **Plain language.** `CODINGSTANDARDS-SIMPLELANG.md` for every comment, error message and doc line.

## Validation gate

Run from the repo root. **Every command must exit 0.**

**Phase 0 — after `RT16A`, `RT07` and each probe.**

```sh
git rev-parse HEAD
git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD
shasum -a 256 artifacts/kimicu-uds-protocol.json artifacts/tool-dispatch-table.json \
              artifacts/tool-schemas.json artifacts/key-functions.txt
test "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' /Applications/KimiCU.app/Contents/Info.plist)" = '0.7.10' \
  || { echo 'BLOCKING: ORACLE-BUILD — installed KimiCU is not 0.7.10'; exit 1; }
shasum -a 256 /Applications/KimiCU.app/Contents/MacOS/kimi-cu \
  | grep -q '^30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398' \
  || { echo 'BLOCKING: ORACLE-BUILD — installed binary is not the pinned build'; exit 1; }
git status --short
ls docs/spikes/00-README.md docs/spikes/0[1-7]-*.md docs/spikes/1[0-7]-*.md
jq -e '(.tools | length) == 21' artifacts/kimicu-uds-protocol.json
jq -e '(.reply.methods | length) == 21 and (.tools_list.count == 21)' \
  fixtures/kimicu-0.7.10/uds/hello-0.7.10.json
./scripts/fixtures-verify.sh
tmp="$(mktemp -d)"; cp -R fixtures/kimicu-0.7.10 "$tmp/"
printf 'x' >> "$tmp/kimicu-0.7.10/ax/depth-bound.json"
if ./scripts/fixtures-verify.sh "$tmp/kimicu-0.7.10"; then echo "FAIL: tampered fixture passed"; exit 1; fi
if ./scripts/fixtures-verify.sh "$(mktemp -d)"; then echo "FAIL: empty selection passed"; exit 1; fi
test -z "$(git ls-files 'crates/**' 'apps/**')"
```

**Phase 1 — the shared gate, identical to CI** (`CI-AND-RELEASE.md` §9; the CI document wins if they
differ). The coverage nightly is the `OPEN: O-1` placeholder; when it resolves, change every occurrence
in the same PR (this block, `ci.yml`, `CI-AND-RELEASE.md` §2.2/`O-1`,
`docs/runbooks/local-development.md` §1, sheet §7.1).

```sh
#!/bin/sh
set -eu

cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# Every row test this epic flips or gates is in the default run (no filter, no profile selection).
cargo nextest list --locked > target/nextest-list.txt
for t in uds01_frame_header_roundtrip uds02_chunked_partial_frame uds03_body_cap_close_no_reply \
         uds04_send_stall_drop uds05_send_eagain_budget uds07_result_envelope_keys \
         uds09_hello_gate uds10_token_compare uds12_hello_reply_and_capabilities \
         uds26_server_start_stderr uds32_state_paths_anton_cu \
         sch01_list_apps res03_list_envelopes ws01_hello_invoke_list_apps; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: $t is not in the default run"; exit 1; }
done

# OPEN: O-1 — the dated coverage nightly. Placeholder: nightly-2026-12-01. One value, one place;
# when O-1 resolves, change this line and every other occurrence in the same PR.
COVERAGE_NIGHTLY="${COVERAGE_NIGHTLY:-nightly-2026-12-01}"
RUSTUP_TOOLCHAIN="$COVERAGE_NIGHTLY" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

cargo deny check
cargo machete
cargo hack check --rust-version --workspace

swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

node scripts/gen-ui-registry.mjs --check
```

**This epic's specific assertions, at the PR head.**

```sh
cargo check -p cu-core --target aarch64-unknown-linux-gnu --locked
cargo nextest list --locked > target/nextest-list.txt
for t in uds01_frame_header_roundtrip uds02_chunked_partial_frame uds03_body_cap_close_no_reply \
         uds04_send_stall_drop uds05_send_eagain_budget uds07_result_envelope_keys \
         uds09_hello_gate uds10_token_compare uds12_hello_reply_and_capabilities \
         uds26_server_start_stderr uds32_state_paths_anton_cu \
         sch01_list_apps res03_list_envelopes ws01_hello_invoke_list_apps; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: $t is not in the default run"; exit 1; }
done
cargo nextest run --locked -P integration ws01_hello_invoke_list_apps
if grep -RIn '\[ignore\]' crates/ apps/AntonCU/Sources; then echo "FAIL: an #[ignore]d test exists"; exit 1; fi
if grep -RInE 'todo!\(|unimplemented!\(' crates/; then echo "FAIL: a deferred code path exists"; exit 1; fi
if grep -RInE 'TcpListener|UdpSocket|NWListener' crates/; then
  echo "FAIL: a TCP or UDP listener exists"; exit 1; fi
if grep -RInE 'TcpStream|NWConnection' crates/ | grep -v 'crates/cu-macos/src/safari_automation/'; then
  echo "FAIL: a second transport exists"; exit 1; fi
jq -e '.data[0].totals.lines.count > 0 and .data[0].totals.branches.count > 0' target/coverage-summary.json
node scripts/gen-ui-registry.mjs --check
```

`ws01` runs in the `test` job on `macos-15`: it drives the real socket and `NSWorkspace`, neither of
which needs a TCC grant. It is not `#[ignore]`d and not filtered out of the default run.

## Definition of done

- All 17 tasks are done (`RT01`–`RT16` plus `RT16A`): each named test is in the merge gate and green,
  its acceptance list is satisfied, its trace pointer and writer are recorded.
- Every parity row this epic gates reads `match` or `fixed`, and each is listed in the PR body with its
  fixture path and its exact gate test: `uds01`, `uds02`, `uds03`, `uds04`, `uds05`, `uds07`, `uds10`,
  `uds12`, `sch01`, `res03` (`match`); `uds09` (`D-01`), `uds26` (`D-03`), `uds32` (`D-06`) (`fixed`).
  `uds05` and `uds10` are `match` with their capture tests (`U-01`/`U-03` retired) — not hidden.
- **Row ownership.** `uds26` (`D-03`) and `uds32` (`D-06`) flip in RE7 (`RT70`, `RT72`), not in RE1:
  RE1 lands `uds26_server_start_stderr` and `uds32_state_paths_anton_cu` and keeps them green, but it
  does not change their `PARITY.md` status.
- Coverage is ≥ 90% line and ≥ 90% branch on the workspace with non-zero raw counts, the only exclusion
  `src/main.rs`; no test is ignored, filtered, feature-gated off or excluded.
- The gate is green: `Gate success` is the only required check, green on the PR head and on `main` after
  merge, every heavy job ran, and a skipped job would have been red.
- `apps/AntonCU` builds, `swift test` passes, the ~3,000-line design goal is tracked in review (not a gate), and the shell contains no
  tool logic, no `status.get`, no snapshot parsing and no persistence.
- `hello.methods` advertises exactly the frozen 21 names; only `list_apps` is registered; the other 20
  are refused with a typed error and no panic.
- Every oracle pin reads KimiCU 0.7.10 at the sha256 above; the three artifacts carry 21 tools and the
  invalid-method sentinel is `0x15`; `docs/KIMICU-HOW-IT-WORKS.md` is untouched and cited as history.
- `uds34`–`uds36` and `sch26`–`sch28` are recorded `unverified` with their `U-50A`–`U-50F` cells; RE1
  implements none of the three handlers (RE2 `RT17A`).
- The Phase-0 evidence set is complete and reproducible: records `10`–`17`, a hashed fixture tree, a
  verifier that passes clean and fails on a tampered byte and on an empty selection. RT06 is `ENTRY`
  for RE7, not `PASS`: the host matches 1/7 recipe checks and the TCC grant matrix is unreadable.
- No `BLOCKING:` is open against this epic (`B-10` was closed at entry); no `todo!()`, `TBD`, "later" or
  "in a follow-up" exists in the diff.
- The PR body carries every `OPEN:` decision with its evidence, and every contract the decision touched
  is updated in the same PR.

## Finish

Hand back, in this order:

1. **Branch and PR.** `topic/re1-walking-skeleton` and the PR URL; the squash commit on `main`.
2. **Gate.** The `Gate success` run URL for the PR head and for `main`; the four coverage numbers
   (line %, line count, branch %, branch count).
3. **Pinned toolchain.** The stable version (`1.100.0`), the edition (`2024`), the MSRV, and the dated
   coverage nightly with the exact date, plus where each is recorded.
4. **Stable seams.** The crate graph as landed, the module that owns the frame/connection state machine,
   the row-level paths the gate reads, and the Swift client's contract.
5. **Parity evidence.** The 11 gated rows with fixture + test — the nine RE1 flips and the two
   (`uds26`, `uds32`) that flip in RE7 — and the two residual rows with their fixtures and closure
   task. Then the six `RT16A` rows (`uds34`–`uds36`, `sch26`–`sch28`) as `unverified` with their
   `U-50A`–`U-50F` cells and their owning task, RE2 `RT17A`.
6. **Oracle pin.** The 0.7.10 version, the binary sha256, the capture date (2026-12-13), the four
   artifact SHA-256s, and the 21-name surface in enum order — with the proof that no 0.7.6 gate
   reference remains.
7. **OPEN decisions.** Each `OPEN:` from the sheet §12 that you decided, the option taken, its evidence,
   and the file updated in the same PR. If any `OPEN` is still unanswered, say which and why it did not
   bind this epic.
8. **Or, if you are blocked:** the `BLOCKING:` line with the exact decision needed, the last green
   commit SHA, the branch left green, and the tasks not started. Never a stub, never a guess, never
   "later".
