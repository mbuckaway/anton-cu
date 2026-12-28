> Paste everything below the rule into the executing agent.

---

# RE8 — Record and replay: execution prompt

**Epic.** `RE8` — Record and replay. Phase 8. Milestone `M8`. Twelve tasks, `RT75`–`RT86`.
**Ownership.** `tech-lead-recording` owns the epic; `tech-lead-security` owns the privacy review of
`RT79` and `RT80`.
**Topic branch.** `topic/re8-record-replay`. One PR for the epic; squash-merge; delete the branch.
**This prompt's pair.** `docs/epic-task-sheets/RE8-record-replay.md` is the 1:1 companion: same
tasks, same trace ids, same gate. Read it first and treat a divergence between the two as a defect
in this prompt.
**Why it matters.** Recording is the only place the product persists user content. A mistake here
stores keystrokes the user did not consent to, or stores a password the source would have redacted.
It is also the last user-facing plane before distribution (`RE9`), so every row it owns must read
`match` or `fixed` with a green test — a `match` row cites its fixture, a `fixed` row cites its
divergence, and a fixture is required only where `PARITY.md` records one — not "unverified, pending".

**Mandates that bind every task.**

- **Writer.** Rust code is written by `tdd-rust-writer`; Swift by `tdd-swift-writer`; PR review
  fixes by `pr-fix-rust-writer` / `pr-fix-swift-writer`. Fixtures are committed by the writer of the
  capturing task; the sheet, prompt and parity flips by the epic owner. No other writer is invented.
- **Sequential writes.** One writer at a time within a compile unit — crate, module, project. Two
  writers never touch one file. `apps/AntonCU` (Swift) may run in parallel with the Rust work only
  after `RT75`'s `recording.status` contract is merged.
- **Coverage.** 90% line **and** 90% branch for Rust, with non-zero raw counts, never excluded,
  never lowered, never satisfied by a filtered suite; `src/main.rs` is the only exclusion. Swift is
  exempt from the Rust floor but must pass its snapshot suite; the ~3,000-line budget is a design
  goal tracked in review (not a gate).
- **Runtime.** There is no async runtime. Recording uses one tap thread with a run loop and one
  pipeline thread fed by a channel; a platform callback never runs engine code on its own thread.

---

## Read first (in order)

1. `AGENTS.md` — not present at the repo root at this revision (verified). The binding rules are
   `${HOME}/.agents/rules/global-hard-rules.md` and
   `${HOME}/.agents/rules/coding-guidelines.md`; read them at step 15.
2. `docs/PROJECTPLAN.md` — §1.2 (scope and change control), §2.1 (`RE8` register row), §2.2 (`RE8`
   deliverables, depends-on `RE4`, `RE5`, `RE6`), §3 Phase 8 (Entry, Prove, Exit), §4 `RE8`
   (`RT75`–`RT86`, the task contract and the `[KIND]` legend), §5.1 (TDD and coverage), §5.2 (the
   merge gate), §5.3 (security and containment), §5.6 (engineering standards), §5.7 (WBS-100%),
   §5.8 (budgets), §5.9 (rehearsal), §6 (risks `PR-1`, `PR-2`, `PR-4`, `PR-7`, `PR-10`, `PR-13`,
   `PR-14`, `PR-15`), §7.1 (`M8`), §7.3 (B-8).
3. `docs/ARCHITECTURE.md` — §1.1 (RD-1, RD-2, RD-3, RD-4A, RD-5, RD-7, RD-8, RD-11, RD-20, RD-21,
   RD-22), §3 (planes and containers), §4.2 (engine pipeline and the frozen admin ops), §4.3 (the HUD
   component and
   route `06-recording-hud`), §5.1 (wire contract), §5.3 (on-disk state, including the three
   recording files), §5.4 (retention and lifecycle), §6 Flow 4 (recording), §7.5 (operator gate),
   §7.6 (secrets and storage).
4. `docs/DESIGN.md` — §2.3 (disposition), §3.1 (crate graph rules), §3.2 (target layout), §3.4
   (async boundary), §3.5 (feature flags), §5 (concurrency and invariants), §6.4 (admin messages,
   the four recording ops), §6.5 (observation and recording shapes), §6.6 (versioning), §6.7
   (serialization pitfalls), §7.1 (the recording error class), §8.1–§8.3 (test tiers, coverage,
   fixtures and the golden host), §11 Q8 (consent), Q9 (limit), Q10 (secure input).
5. `docs/CODE_STRUCTURE.md` — **does not exist at this revision** (verified). Do not create one;
   `DESIGN.md` §3.2 is the layout authority. If a subsequent revision adds one, read it before
   touching a module it describes.
6. `docs/PARITY.md` — §Oracle pin (repo commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`, binary
   SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, runtime `0.7.10`),
   §Fidelity classes (the recording row class), §RFR register (`RFR-4`, `RFR-10`), §2 (the
   `MCP/recording` row), §8 (all 18 recording rows), §Divergences (D-10, D-16, D-17, D-18),
   §Exclusions (browser capture source and playback engine), §Unverified register (`U-37`–`U-42`),
   §Blocking (B-8, B-10), §Capture and promotion procedure (all six steps), §ID integrity.
7. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.1 (runner labels, the adopted golden host, the
   `macos-15` gate split and the planned `tcc-integration` lane on `anton-tcc-arm64`), §2.2
   (toolchain pins), §3.1 (`ci.yml` jobs and the `Gate success` aggregator), §4.1 (the canonical
   command order), §4.2 (what each step proves), §4.3 (trustworthy green), §4.4 (what a PR must
   carry), §4.5 (branch protection), §7 (fail-loud table), §9 (local gate).
8. Runbooks: `docs/runbooks/local-development.md` (toolchains and the local gate),
   `docs/runbooks/permissions-and-tcc.md` (Accessibility, Input Monitoring, grant reset, the macOS
   27.3 per-app Choose App grant path and `RD-20` to `RD-22` — the recorder needs grants, and a
   signed build launched via LaunchServices holds them), `docs/runbooks/protocol-compatibility.md`
   (the wire contract the admin ops extend), `docs/spikes/15-golden-host.md` and
   `docs/spikes/17-observation-plane.md` (the RD-20 adopted golden host, the legacy Accessibility
   pane split and the grant state). `docs/runbooks/release-signing.md` is out of scope for
   this epic.
9. `docs/REQUIREMENTS.md` — §7 `R-60`…`R-69` (recording) and `R-87` (the HUD), plus `R-07`
   (admin tier), `R-09` (storage posture) and `R-46` (`preview.get` is memory-only and is not
   recording storage).
10. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — §9 (record/replay design), §13 (security and privacy
    model), §14 (flow walkthroughs), §15 (design requirements).
11. `docs/UI-CONTRACT.md` — §3 row 06 (`06-recording-hud` and its seven frozen test ids), §5.3 (HUD
    start, stop, discard); `mockups/src/screens/control-spec.json` screen 06;
    `mockups/src/screens/06-recording-hud.tsx`; `docs/ui-control-registry.json`.
12. `docs/source-inventory.md` — §Record/replay (lines 520–595: capture sources, normaliser and
    persistence, redaction and filtering, session/HUD/storage, control surfaces) and §Boundary &
    exclusions (the browser capture source and the bridge).
13. Source-oracle documents (read-only, exact paths). `docs/re/**` is local-only and gitignored
    (`.gitignore:2`), so it is optional and may be absent in a clean clone. When it is absent, use
    `artifacts/`, `fixtures/` and `docs/source-inventory.md`, and do not stop; never replace a
    missing oracle range with a guess.
    - `docs/KIMICU-HOW-IT-WORKS.md:407-431` — the record/replay section (sources, filter,
      storage, consent, `recording_task_id`).
    - `docs/KIMICU-HOW-IT-WORKS.md:120-121,251` — the UDS `recording_task_id` coupling.
    - `docs/KIMICU-HOW-IT-WORKS.md:188-190` — the MCP recording tools and `elicitation/create`.
    - `docs/re/data/rea-demangled.txt` — the demangled oracle. The recording line ranges cited by
      `PARITY.md` §8 and `docs/source-inventory.md` §Record/replay: `339-355` and `495-511`
      (window watcher, browser mapping), `558-560,7101` (secure input), `628-650` (HUD),
      `2541-2545,5087-5107` (task-scoped receipts), `3438-3461` (activity lease), `5204-5231`
      (action journal), `5312-5340` (filter presets), `5345-5356` (JSONL store), `5434-5485`
      (session meta), `5486-5488` (tree diff), `5635-5648` (surface classify), `5658-5669`
      (`SessionStore`), `5864` (canonical event), `5956-5958` (projector), `5967-5973` (persisted
      row), `6382-6394` (normaliser), `6399-6424` (keyboard reducer), `6429-6440` (recovery),
      `6553-6591` (`NormalizerOptions`), `6680-6697` (browser fusion, excluded), `6751-6760` (time
      limit), `7263-7268` (redactor), `7317-7420` (reply shape). Read the range, never extend it by
      guesswork.
    - `docs/re/pdg/pdg-recordfilter_disp.c:34-120` — `disposition(for:)`.
    - `docs/re/pdg/pdg-recordfilter_pid.c:30-161` — `disposition(pid:app:window:)` and the raw
      return bytes `0x00`, `0x43`, `0x02`, `0x01`, `0x80`.
    - `docs/re/notes/debug-tap.md:1-8` — proof that `debug_tap` is not the recorder.
    - `docs/re/notes/uds-connection-handle.md:89-90` — the `recording_task_id` UUID rule.
14. Source-oracle tests: **there are none.** The source has no test suite, no golden transcript and
    no `REQUIREMENTS.md` (`PARITY.md` `F-7`; Gap 2). The oracle evidence is the pinned binary plus
    the committed artifacts and the captured fixtures. Do not look for a source test to copy, and
    do not treat a target self-round-trip as evidence.
15. Standards and rules:
    - `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` (RS-1..RS-24; RS-13 is the gate),
    - `${HOME}/.agents/standards/CODINGSTANDARDS-SWIFT.md` (SW-1..SW-14; SW-13 is the line gate),
    - `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`,
    - `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md`,
    - `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLECODE.md`,
    - `${HOME}/.agents/rules/global-hard-rules.md`,
    - `${HOME}/.agents/rules/coding-guidelines.md`.
16. This epic's sheet: `docs/epic-task-sheets/RE8-record-replay.md` (§3 task blocks, §7 gate, §12
    OPEN/BLOCKING).

### UI contract (read first)

RE8 renders the recording HUD, so these five of the ten frozen UI documents (`PROJECTPLAN.md` §2.3)
bind the shell side of this epic. Read them before `RT85`, and cite the ones a task consumes in the
PR body:

- `docs/ui/UI-DATA-MAP.md` — the service op ↔ shell-state bindings for the HUD: `recording.status`,
  the shell-local timer and HUD position, the Stop/Discard ops, and the deliberate absence of a start
  control.
- `docs/ui/UI-BEHAVIOUR.md` — the HUD's focus order, the grip's arrow-key move, the non-activating
  behaviour, the VoiceOver announcement and the discard-confirmation key guard.
- `docs/ui/UI-GEOMETRY.md` — the HUD's measured 319 × 42 size, bottom-centre placement, drag and
  display clamping, and the 30-minute timer rule.
- `docs/ui/UI-COPY-DECK.md` — every recording, consent, timer and discard string with its stable copy
  key.
- `docs/ui/UI-GAP-REGISTER.md` — `G-12`: the HUD and recording-start are host-owned chrome, so no
  `start-recording` id is added.

RE11 verifies this block by review; a missing, empty or non-canonical reference is corrected in
review. There is no automated docs gate (removed 2026-12-21).

---

## Mission

Deliver a consented, visible, filtered, redacted and local recording plane: the service enforces
consent on `recording.start`, holds one live session, captures synthetic mouse/keyboard/AX events,
normalises and filters them, writes `events.jsonl` (`schemaVersion: 2`), finalises `session.json` on
Stop, removes the directory on Discard, marks an interrupted session interrupted, enforces 1800 s on
the monotonic clock, attributes agent actions through `recording_task_id` and `actions.jsonl`, shows
a non-activating HUD, and exposes the four MCP `event_stream_*` tools behind an `elicitation/create`
prompt. No event leaves the machine.

**Deliverables** (ascending task id; one entry per task):

1. `RT75` — Recording consent and admin lifecycle. Trace `RFR-10` (`rec16_service_consent`).
   Acceptance: consent required; tool-tier refusal; second start refused; four ops app-identity
   only; `recording.status` from service state.
   UI contract: `docs/ui/UI-DATA-MAP.md` §2 and §3.6 bind `recording.status` to the HUD and keep
   `recording.start` host-only; `docs/ui/UI-COPY-DECK.md` §5.6 owns the consent and recording strings.
2. `RT76` — Capture sources. Trace `RFR-10` (`rec01_event_tap_recorder`,
   `rec02_ax_observer_and_tree_diff`). Acceptance: tap + AX observer + window watcher + tree differ +
   selection reader + target resolver; recorder self-events dropped; browser source absent; bounds
   shared with `ax01`; `debug_tap` not reused.
3. `RT77` — Normaliser and keyboard reducer. Trace `RFR-10` (`rec03_normalizer_windows`).
   Acceptance: `U-37` fixture drives every window/radius/cap; repeated key suppressed; `flush()`
   emits once.
4. `RT78` — Event and persisted row. Trace `RFR-10` (`rec04_recorded_event_and_persisted_row`,
   `rec05_event_kind_literals`). Acceptance: 25-field `RecordedEvent`; `schemaVersion: 2`; string
   timestamp; lossless projection; URL redaction on write; no guessed raw enum.
5. `RT79` — Recording filter. Trace `RFR-10` (`rec06_filter_fields`, `rec07_disposition_order`,
   `rec08_private_browsing_and_surfaces`). Acceptance: field set; disposition order; own-pid exact;
   private browsing fail-closed; no ordinal case map fabricated.
6. `RT80` — Redaction and secure input. Trace `RFR-10` (`rec09_redactor_rules`,
   `rec10_secure_input_payload`). Acceptance: fixture-only patterns/token from the 2026-12-14 RD-17
   fixtures; secure payload never plaintext; B-8 is resolved (RD-17) and no fallback redactor ships.
7. `RT81` — Recording storage. Trace `RFR-10` (`rec12_jsonl_store`,
   `rec13_storage_root_anton_cu`). Acceptance: append returns the byte offset; partial tail
   truncates; `session.json` temp-and-rename; no path escapes the root; basenames unchanged.
8. `RT82` — Session lifecycle. Trace `RFR-10` (`rec11_session_lock_and_recovery`). Acceptance:
   single live session; interrupted marked interrupted; discard requires `confirm:true`; shutdown
   finalises once.
   UI contract: `docs/ui/UI-DATA-MAP.md` §3.6 maps Stop and Discard to `recording.stop` /
   `recording.discard{confirm:true}`; `docs/ui/UI-BEHAVIOUR.md` §5.2 fixes the discard-confirmation
   focus and key guard; `docs/ui/UI-COPY-DECK.md` §4.4 owns the confirmation copy.
9. `RT83` — Recording limit. Trace `RFR-10` (`rec14_time_limit_1800`). Acceptance: 1800 s default
   from settings; monotonic clock; expiry fires once; user stop wins.
   UI contract: `docs/ui/UI-DATA-MAP.md` §3.6 keeps the HUD timer shell-local (one tick per second
   from the start time, never a per-tick `recording.status`); `docs/ui/UI-GEOMETRY.md` §6.1 records
   the 30-minute limit and the HUD's hide-on-finalisation rule.
10. `RT84` — Action journal. Trace `RFR-10` (`rec18_task_attribution`,
    `rec17_action_journal_filename`). Acceptance: `recording_task_id` binds the connection and its
    calls; mismatched session id dropped; cached receipt on repeat; `actions.jsonl` with caps.
11. `RT85` — HUD. Trace `RFR-10` (`rec15_hud_controls`; route `ui06`). Acceptance: floating,
    draggable, non-activating pill; local timer; Stop and Discard with confirmation for the whole
    session; seven frozen test ids; no start control.
    UI contract: `docs/ui/UI-DATA-MAP.md` §3.6 (bindings and shell state), `docs/ui/UI-BEHAVIOUR.md`
    §3.6 and §5.2 (focus, keys, VoiceOver, discard confirmation), `docs/ui/UI-GEOMETRY.md` §6.1
    (319 × 42, placement, clamping), `docs/ui/UI-COPY-DECK.md` §4.4 and §5.6 (state and HUD strings)
    and `docs/ui/UI-GAP-REGISTER.md` `G-12` (host-owned chrome; no start control).
12. `RT86` — MCP recording tools. Trace `RFR-4` (`mcp05_recording_tools_and_consent`). Acceptance:
    four exact tool names; `elicitation/create`; denied consent never starts; front-end stays a UDS
    client; no telemetry.

**Landing order.** `RT75` → `RT76` → `RT78` → `RT77` → `RT79` → `RT80` → `RT81` → `RT82` → `RT83` →
`RT84` → `RT85` → `RT86`. `RT77` consumes the `RecordedEvent` type that `RT78` lands; the storage
task `RT81` feeds the lifecycle tasks `RT82`–`RT84`. Task ids do not change; only the landing order
is fixed.

**Epic exit.** `rec01`–`rec18` and `mcp05` green in the default gate (`rec15_hud_controls` and the
route snapshot `ui06_recording_hud_route` in `swift test`, the rest in nextest); `U-37`–`U-42`
closed by their `RT77`–`RT80` fixtures and gate tests (privacy fixtures captured 2026-12-14; B-8
resolved by RD-17); consent refusal from a tool-tier peer green; the privacy fixtures prove
disposition, private browsing, redaction and secure input before any row flips; the 1800 s limit
fires once on an injected clock; a second start is refused;
an interrupted session is marked interrupted; the HUD is floating, non-activating and always offers
Stop and Discard; no upload, telemetry or network call exists in the recording path; `PARITY.md` §8
`Rec/**Total**` reads `14 match · 4 fixed · 0 mismatch · 0 unverified`.

**Entry condition.** Phase 4, 5 and 6 Exit gates pass; `RT09`, `RT10`, `RT14`, `RT18`, `RT19`,
`RT53` are merged; the three `RT03` privacy fixtures are committed and verified (captured 2026-12-14;
B-8 resolved by RD-17); the Accessibility and Input Monitoring state on the adopted golden host
follows `RD-20`: macOS 27.3 (build 26C60) arm64 with the recorded accepted deviations from the macOS
14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items), macOS 14 as
the deployment floor, the per-app Choose App grant path under Privacy and
Security -> System and App Protection Override (`RD-21`, `RD-22`; the broad bypass override is never
instructed or relied on), and grants that follow the LaunchServices-launched signed bundle, not a
shell child attributed to its responsible parent. The `RT06` golden-host record is on file and
remains ENTRY: the TCC grant matrix is unreadable and the re-signed-build re-prompt proof is a Phase 7
task. The default `macos-15` gate uses the platform seam,
`test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing
identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in
`docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the `tcc-integration`
lane and is not a GitHub CI job;
the recorder integration tests (`rec01`/`rec02`) are grant-free default-gate tests using injectable
seams; the suite's TCC filter selects only the grant-dependent input rows for the planned
self-hosted `tcc-integration` lane on `anton-tcc-arm64` (`CI-AND-RELEASE.md` §2.1); Input Monitoring
remains advisory. The pinned toolchain
is installed; `RT07`'s fixture verifier passes offline; the source pin is unchanged. App
assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call
release-macos.sh, so no entry condition depends on `RT87`. `scripts/release-macos.sh` already exists
(commit `3ca70a0`); `RT87`/RE9 extends it rather than creating it. If `RT03`'s fixtures are absent or a
sub-probe failed, stop with `BLOCKING: B-8 ...` before `RT79`. Do not add a stub release script.

**Supersession note (2026-12-28):** the `tcc-integration` lane is no longer planned: the job landed
in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`), the runner `markmacmini-2` is registered
and online since 2026-12-27 (`anton-tcc-arm64`), the first green lane run on `main` is CI run
`52227710399` (push, head `edfed53`, 2026-12-28), and pre-merge `workflow_dispatch` validation run
`52222684623` (head `c9bb2b9`) was green including the lane (`O-13` RESOLVED, `OPEN-7` CLOSED). The
planned-lane wording above is the historical RE8 record; RE8's own `OPEN-7` disposition
(`scripts/fixtures-verify.sh`) is unrelated and unchanged.

---

## Rules of engagement

**Plan mode first.** Before writing a line, produce a plan file that lists, per task: the files to
create or change, the failing test(s) by frozen id, the fixture(s) to capture and their manifest
entries, the Open/BLOCKING items it consumes, and the landing order. The plan contains no code. Get
it reviewed, then execute task by task.

**Topic branch.** Work only on `topic/re8-record-replay`. Never commit to `main`. One PR for the
epic. Squash-merge; delete the branch after merge.

**Per-task agent tag.** Each task carries its `Agent:` tag from the sheet: `tdd-rust-writer` for
`RT75`–`RT84` and `RT86`; `tdd-swift-writer` for `RT85`. Serial writes within a compile unit. When
you delegate, delegate one task, not a module bundle.

**Frozen names — copy, never translate.** `recording_task_id`, `session.started`,
`session.ended`, `events.jsonl`, `session.json`, `actions.jsonl`, `event_stream_start`,
`event_stream_status`, `event_stream_stop`, `event_stream_start_task`, `elicitation/create`,
`"recording_task_id must be a UUID"`, `supports_audio_recording`, and every test id
`rec01`…`rec18` and `mcp05`. Wire-visible names are contracts; a rename forks downstream state
(`PARITY.md` §ID integrity).

**Do not invent APIs.** Mirror the source names and semantics exactly as `PARITY.md` §8 and
`docs/source-inventory.md` record them: `init(sink:)`, `start()`, `stop()`, `map(type:event:)`,
`ingest(_:) -> NormalizerDecision`, `flush()`, `redact(String)`, `redact(String?)`,
`redactLines(String)`, `append(_:) -> UInt64`, `readAll`, `truncate(toOffset:)`, `replaceAll`,
`truncateToZero`, `disposition(for:)`, `beginSession` / `begin(actionID:client:tool:taskID:)` /
`started` / `finish` / `endSession(sessionID:discard:)`, `recoverInterruptedSessions(taskOnly:)`.
Where Rust needs a different form (a `Result` instead of a throw, an `Option<RecordedEvent>`
instead of a nil return), keep the name and the semantics and document the mapping in the module
header.

**`OPEN:` handling.** Seven opens are listed in the sheet §12 (OPEN-1…OPEN-7). RE8 records the
dispositions chosen in this epic: OPEN-1 (a) `cu-core/src/record/` + `cu-service::mcp`; OPEN-2 one
`cu-macos/src/record.rs`; OPEN-3 settled (`swift test`); OPEN-4 `recording_limit_s` (default 1800);
OPEN-5 minimal `recording.status` reply + `consent_source`; OPEN-6 suppress-and-count fail-closed;
OPEN-7 settled (`scripts/fixtures-verify.sh`). The executing agent records the evidence in the PR
body and updates the changed contract (`DESIGN.md` §3.2/§6.4/§6.5, `PARITY.md` §8
`target_impl`/`target_tests`) in the same PR. An `OPEN:` is never closed by silence and never
answered with a guess presented as parity.

**`BLOCKING:` handling.** If U-37, U-38, U-40, B-10 or the licence header blocks you, stop the
epic, leave the branch green at the last completed task, and report the exact line from the sheet
§12. B-8 is resolved by RD-17 and the three privacy fixtures were captured 2026-12-14; their rows
flip only on green tests. Never stub, never defer, never ship a fallback redactor or an ordinal case
map.

**Scope guards.** Touch only `cu-core::record`, `cu-service::recording`, the four recording ops in
`cu-service::admin`, the recording tools inside `cu-service::mcp`, the `cu-macos` FFI surface the
recorder needs, the HUD in `apps/AntonCU`, `fixtures/kimicu-0.7.10/recording/`, and the parity/design
cells this epic owns. Do not touch the 21-tool catalog, the protocol version, the admin op set
beyond the four recording ops, the browser-bridge route, the update engine, `release.yml`,
`deny.toml`, the coverage floor or the exclusion regex.

**Change control.** A scope change updates `PROJECTPLAN.md` and the design decision list in the same
PR. A new requirement takes the next free `R-id`; a new task takes a letter suffix with the next
free trace number. No existing id is renumbered. The task set is exactly `RT75`–`RT86`; do not add,
drop, merge, split or re-scope a task (WBS-100%, `PROJECTPLAN.md` §5.7).

---

## Development standards

**Toolchain.** Rust `1.100.0`, edition 2024, MSRV = `[workspace.package] rust-version` in the root
`Cargo.toml` (edition 2024 floor 1.85; the exact value is pinned by `RE1` — read it, do not invent
it). Branch coverage runs on the dated nightly `nightly-2026-12-01` with `llvm-tools-preview`.
Swift and Xcode are pinned per `CI-AND-RELEASE.md` §2.2. `rust-toolchain.toml` is the pin.

**Unsafe and panics.** `cu-core` and `cu-service` carry `#![forbid(unsafe_code)]`. `cu-macos` may
use `unsafe` only inside a named FFI mapping with the justification comment required by
`PROJECTPLAN.md` §5.6 — the event tap and AX observer need it; `cu-core` never does. No `unwrap`,
`expect` or `panic!` in library code. No `todo!()`, no `unimplemented!()`, no `#[allow(dead_code)]`
to silence a half-built seam.

**Error types.** Recording failures are typed in `cu-core::error` and map to the result envelope:
session busy, invalid session, consent required, write failure, limit expired, journal cap. A
missing permission or a storage failure is reported, never masked and never retried blindly.

**Clocks and crypto.** Time comes from the injected monotonic clock trait (`cu-core::clock`).
No `SystemTime::now()` in the recording path. `RE8` adds no cryptography and no secret.

**Dependencies.** Library first; exact pins; promote on first use and record the promotion in the
PR. No new dependency is expected. Rejected categories, repeated in full: HTTP-server crates and
telemetry crates (banned by `deny.toml`, RD-7), any async runtime (`DESIGN.md` §10), any
WebSocket/relay or browser-automation crate (RD-10), any third-party updater framework (RD-9). Run
`cargo deny check` and `cargo machete` before you add one.

**TDD placement and naming.** Tests live with their crate: unit tests beside the module, functional
tests in `crates/cu-core/tests/` or `crates/cu-service/tests/` as the crate already organises them,
integration tests where `RT16` put the socket suite. Test names are the frozen ids exactly
(`rec01_event_tap_recorder`, …). No `#[ignore]`, no feature gate that is off in CI, no profile
filter that hides a test. Red is the committed failing test; Green is the complete implementation;
Refactor changes no behaviour.

**Security.** Recordings are 0700/0600 under the recordings root only; the runtime token is never
logged; no recording value appears in a diagnostic line; no network API is linked into the
recording path; consent is enforced in the service, not only in the front-end (D-16); the
recorder's own events are dropped by pid, not by app name.

**Copyright.** Every new file carries the header convention `RT09` established
(`${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`). If no convention exists in the tree, stop
with `BLOCKING: source-file licence header — exact decision needed: the licence identifier and
copyright holder for source headers`. Do not invent a licence.

**Language of the text.** Code comments, error messages and docs follow
`${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md`. Commit messages and the PR body carry no
tool attribution.

---

## Validation gate

Run from the repo root when the code and the tests for the current task set are complete. Run only
the targeted test during the Red→Green cycle. Every command must exit 0 — **all must exit 0**.

```sh
# 1. Format
cargo fmt --check

# 2. Lints (warnings are errors)
cargo clippy --all-targets --locked -- -D warnings

# 3. Docs (warnings are errors; deps are not ours to fix)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4. Tests, and a non-zero test count
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# 5. Coverage: >=90% line AND >=90% branch, non-zero counts, one documented exclusion
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
# O-14: the route snapshot suite and package tests live in the ShellKit package (two runs, both required).
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
# RD-7 static scan (O-12): the shell is a UDS client. A Network.framework listener or connection means
# the shell has grown its own transport, which the design forbids.
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]   # the scan saw a non-empty source set
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10. Generated UI registry drift
node scripts/gen-ui-registry.mjs --check
```

**Epic-specific assertions.** Each is unconditional: it fails non-zero rather than skipping. The
paths below use the RE8 OPEN-1 (a) layout (`cu-core/src/record/`); no alternative path is read.

```sh
set -eu

# Every Rust recording gate test is present in the default run (no profile filter).
cargo nextest list --locked > target/nextest-list.txt
for t in rec01_event_tap_recorder rec02_ax_observer_and_tree_diff rec03_normalizer_windows \
         rec04_recorded_event_and_persisted_row rec05_event_kind_literals rec06_filter_fields \
         rec07_disposition_order rec08_private_browsing_and_surfaces rec09_redactor_rules \
         rec10_secure_input_payload rec11_session_lock_and_recovery rec12_jsonl_store \
         rec13_storage_root_anton_cu rec14_time_limit_1800 rec16_service_consent \
         rec17_action_journal_filename rec18_task_attribution; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: $t is not in the suite"; exit 1; }
done
grep -q mcp05_recording_tools_and_consent target/nextest-list.txt

# No test is ignored: `#[ignore]`, `#[ignore = "…"]` and `#[ignore("…")]` all fail the gate.
if grep -RnE --include='*.rs' --include='*.swift' '#\[ignore' crates/ apps/ \
   | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)'; then
  echo "FAIL: #[ignore] attribute found"; exit 1
fi

# The Rust recording tests are green when run by name.
cargo nextest run --locked -E 'test(rec)'
cargo nextest run --locked -E 'test(mcp05_recording_tools_and_consent)'

# The HUD is Swift, so `rec15_hud_controls` is not a nextest case. It runs by frozen id in the
# ShellKit package, and the route snapshot test is named `ui06_recording_hud_route`.
swift test --package-path apps/AntonCU/Packages/ShellKit --filter rec15_hud_controls
swift test --package-path apps/AntonCU/Packages/ShellKit --filter ui06_recording_hud_route
# O-14: the full ShellKit suite is the second required Swift run in ci.yml (both runs required).
swift test --package-path apps/AntonCU/Packages/ShellKit

# No browser capture source and no playback engine (RD-10; PARITY §Exclusions).
# Symbol declarations only: a comment that names an excluded symbol is not a regression.
if grep -RInE --include='*.rs' --include='*.swift' \
     '(struct|enum|class|actor|trait|fn|typealias) +[A-Za-z_]*[Pp]layback' crates/ apps/; then exit 1; fi
if grep -RInE --include='*.rs' --include='*.swift' \
     '(struct|enum|class|actor|trait|fn|typealias) +[A-Za-z_]*(WebBridgeCaptureSource|BrowserCaptureSource|BrowserEventFusion|BrowserWindowMapper)' \
     crates/ apps/; then exit 1; fi
if grep -RInE --include='*.rs' --include='*.swift' 'replay_engine|replayEngine' crates/ apps/; then
  exit 1; fi

# No network API in the recording path, the platform layer or the recording MCP tools (RD-7, RD-8).
# Containment is type-scoped (RD-7, RD-15): no TCP/UDP or Network.framework listener exists anywhere,
# and `TcpStream`/`NWConnection` fail here too — the only permitted network surface is the user-initiated
# `safari_automation` probe module (and its planted-listener negative test, RT113), which this scan excludes.
for p in crates/cu-core/src/record crates/cu-service/src/recording.rs \
         crates/cu-service/src/mcp.rs crates/cu-service/src/mcp crates/cu-macos \
         apps/AntonCU/Sources apps/AntonCU/Packages/ShellKit/Sources; do
  [ -e "$p" ] || continue
  if grep -RInE 'TcpListener|UdpSocket|NWListener|URLSession|NSURLSession|TcpStream|NWConnection' "$p" \
     | grep -vE '^crates/cu-macos/src/safari_automation'; then exit 1; fi
done

# No source code string carries a source identifier or the original recordings root (RD-11, D-10).
# The scan covers production sources only; the existing XPC forbidden-token test constant in
# crates/cu-service/tests is a negative assertion, not a shipped identifier.
if grep -RInE '"KIMICU_|"kimi-record-replay|"ai\.kimi\.cu' \
     crates/cu-core/src crates/cu-service/src crates/cu-macos/src \
     apps/AntonCU/Sources apps/AntonCU/Packages/ShellKit/Sources; then exit 1; fi

# No panic surface in the recording modules, the platform layer or the recording MCP tools
# (comment lines and test files excluded: the no-panic rule binds library code).
for p in crates/cu-core/src/record crates/cu-service/src/recording.rs \
         crates/cu-service/src/mcp.rs crates/cu-service/src/mcp crates/cu-macos/src; do
  [ -e "$p" ] || continue
  if grep -RInE --include='*.rs' '\.unwrap\(\)|\.expect\(' "$p" \
     | grep -vE ':[0-9]+:[[:space:]]*(//|/\*|\*)' \
     | grep -vE '(/tests\.rs|/tests/)'; then exit 1; fi
done

# The six recording fixtures exist and the manifest verifies offline.
for f in disposition-map redactor secure-input normalizer-tuning event-kinds filter-defaults; do
  test -f "fixtures/kimicu-0.7.10/recording/$f.json"
done
# RT07's verifier at its canonical path.
scripts/fixtures-verify.sh

# No recording row flips without its test: list what the PR claims, assert none is unverified.
grep -n 'Rec/\*\*Total\*\*' docs/PARITY.md
```

The last command is read-only evidence for the reviewer: the `Rec/**Total**` line must read
`0 mismatch · 0 unverified` before the phase Exit is claimed. B-8 is resolved by RD-17 (fixtures
captured 2026-12-14); a missing required fixture stops the epic at the last green commit and the Exit
is not claimed.

---

## Definition of done

- All twelve tasks (`RT75`–`RT86`) are complete, in the sheet's landing order, each with its
  acceptance satisfied and its gate test green.
- Every parity row `RE8` owns reads `match` or `fixed` with its green test: `PARITY.md` §8's 18
  rows, plus §2 `MCP/recording`. A `match` row cites its fixture; a `fixed` row cites its
  divergence, and a fixture only where `PARITY.md` records one. The six previously `unverified`
  rows (`U-37`–`U-42`) are closed by their fixtures and gate tests (privacy fixtures captured
  2026-12-14; B-8 resolved by RD-17) — an `unverified` row at the Exit means the Exit is not claimed.
- Coverage is ≥90% line and ≥90% branch with non-zero raw counts and `src/main.rs` the only
  exclusion; the Swift HUD passes `rec15_hud_controls` and the `ui06_recording_hud_route` snapshot
  (the ~3,000-line budget is a design goal tracked in review, not a gate).
- The full validation gate above is green and `Gate success` is green on the PR head — a green
  check with a skipped job is red; `Gate success` remains the only required context.
- The crate README/module documentation that `RT09` established names the recording modules (if no
  crate README exists, the crate-level `//!` doc does).
- `fixtures/kimicu-0.7.10/recording/` holds the six fixtures, each in `manifest.json` with SHA-256,
  `kind`, capture command, source-side assertion and row; the offline verifier passes.
- No `BLOCKING:` remains and no `todo!()`, `unimplemented!()`, `#[ignore]` or deferral marker
  exists. B-8 is resolved by RD-17 (fixtures captured 2026-12-14); if a required fixture is missing,
  the epic stops at the last green commit and the Definition of done is **not** met.

---

## Finish

Hand back:

1. The branch `topic/re8-record-replay`, the PR link, and the `Gate success` URL on the PR head
   showing green (a skipped job is red).
2. The pinned toolchain dates used (Rust `1.100.0`, nightly `nightly-2026-12-01`) and the source pin
   (commit `f7982596…`, binary SHA-256 `30185f52…`).
3. The stable seams you created, by module and by signature, so `RE9` and `RE10` can consume them
   without reading this prompt.
4. The parity evidence: the rows flipped, each with its green test name and, only where `PARITY.md`
   records a fixture, its fixture SHA-256; the `Rec/**Total**` line before and after.
5. The OPEN decisions you took (OPEN-1…OPEN-7; OPEN-3 and OPEN-7 were already settled), each with
   the option chosen and the evidence, and the contract files you updated in the same PR.
6. The coverage numbers: line %, branch %, raw counts, the exclusion list.
7. Either the completed Definition of done, or the exact `BLOCKING:` line and the last green commit
   on the branch. Never a stub, never a deferral, never a fabricated pass.
