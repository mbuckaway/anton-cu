# RE8 — Record and replay: task sheet

| Field | Value |
|---|---|
| Epic | `RE8` — Record and replay |
| Phase(s) | 8 |
| Milestone | `M8` (Recording) |
| Size | XL — 12 tasks (`RT75`–`RT86`) |
| Owner role(s) | `tech-lead-recording`; `tech-lead-security` for the privacy rows |
| Status | DONE — merged via PR #29 (squash b6ffa50; branch deleted) |
| Topic branch | `main` (branch deleted) |
| Plan refs | `PROJECTPLAN.md` §2.1 (`RE8` register row), §2.2 (`RE8` deliverables), §3 Phase 8, §4 `RE8` (`RT75`–`RT86`), §5.1, §5.2, §5.3, §5.6, §5.7, §5.8, §7.1 (`M8`), §7.3 (B-8); `ARCHITECTURE.md` §1.1 (RD-3, RD-4A, RD-8, RD-11, RD-20, RD-21, RD-22), §4.2, §4.3, §5.3, §5.4, §6 Flow 4, §7.5, §7.6; `DESIGN.md` §3.1, §3.2, §3.4, §6.4, §6.5, §6.6, §8.1–§8.3, §11 (Q8, Q9, Q10); `PARITY.md` §RFR register (`RFR-4`, `RFR-10`), §8, §Divergences (D-10, D-16, D-17, D-18), §Exclusions, §Unverified register (`U-37`…`U-42`), §Blocking (B-8, B-10); `REQUIREMENTS.md` §7 (`R-60`…`R-69`) and `R-87`; `CI-AND-RELEASE.md` §2.1, §2.2, §3.1, §4.1–§4.5; `ANTON-CU-DESIGN-AND-FLOW.md` §9; `docs/source-inventory.md` §Record/replay (lines 520–595) |

**Companion prompt:** `docs/execution-prompts/RE8-record-replay.md`. The pair is 1:1: same tasks,
same trace ids, same gate. A change to one without the other is a defect.

---

## 1 Objective & outcome

**Outcome.** A user can start a recording only with explicit consent, see a floating non-activating
HUD for the whole session, and stop or discard it. The service records synthetic mouse, keyboard and
accessibility events into a per-session
`~/Library/Application Support/AntonCU/recordings/<session>/events.jsonl` with `schemaVersion: 2`,
finalises `session.json` on Stop, removes the directory on Discard, refuses a second start, marks an
interrupted session interrupted at next start, enforces a 1800 s default on the monotonic clock, and
attributes agent tool calls through `recording_task_id` and `actions.jsonl`. No event leaves the
machine.

**Crates and modules this epic owns**

| Artifact kind | Owned path | Notes |
|---|---|---|
| Rust core | `cu-core::record` (`crates/cu-core/src/record/`) | The `RE8` register names `cu-core::record`; `DESIGN.md` §3.2 lays the module out as `record/` |
| Rust service | `cu-service::recording` (`crates/cu-service/src/recording.rs`), the four recording ops in `crates/cu-service/src/admin.rs` | `DESIGN.md` §3.2 |
| Rust MCP front-end | the recording tools module inside `cu-service::mcp` | `RE5` owns `cu-service::mcp` (`PROJECTPLAN.md` §2.1) |
| Rust platform | the event-tap and AX-observer implementations in `cu-macos` | RD-1 forbids macOS types in `cu-core`; file placement is OPEN-2 |
| Swift | the HUD inside `apps/AntonCU` | RD-3; route `06-recording-hud`, test ids in `UI-CONTRACT.md` §3 row 06 |
| Fixtures | `fixtures/kimicu-0.7.10/recording/` | Six named fixtures, §4 below |
| Tests | `rec01`…`rec18` (PARITY §8) and `mcp05` (PARITY §2) | Ids are frozen; never renamed |

**Path note.** Every `cu-core/src/record/...` path below is the `DESIGN.md` §3.2 layout. `PARITY.md`
§2 already uses `cu-service::mcp` for the MCP front-end, and `PARITY.md` §8 `Rec/hud` already uses
the Swift path `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift`; only
`PARITY.md` §8's `target_impl` column writes `cu-core/src/recording/...`. This is OPEN-1 in §12,
resolved in RE8 as option (a): `cu-core/src/record/` plus `cu-service::mcp`, with the `PARITY.md` §8
path-only rewrite to `cu-core/src/record/`. The resolution changes a directory segment, nothing
else: module names, frozen test ids and row statuses do not change.

**Non-goals (explicit).**

- No playback engine. The source has none (`docs/source-inventory.md` Gap 62; `PARITY.md`
  §Exclusions); "replay" here means capture plus attribution.
- No browser capture source. `WebBridgeCaptureSource`, browser/native fusion and browser evidence
  are excluded with the browser bridge (RD-10; `PARITY.md` §Exclusions).
- No telemetry, no upload, no network call, no second transport anywhere in the recording path
  (RD-7, RD-8).
- No reuse of `debug_tap` as the recorder (`PARITY.md` §8 row `Rec/source`; Gap 64). `debug_tap`
  stays `RT97`'s seam.
- No rename of any frozen name: `recording_task_id`, `session.started`, `session.ended`,
  `events.jsonl`, `session.json`, `actions.jsonl`, `event_stream_*`, `elicitation/create`,
  `"recording_task_id must be a UUID"`, `supports_audio_recording` (`PARITY.md` §ID integrity).
- No new admin op beyond the four recording ops already frozen in `ARCHITECTURE.md` §4.2.

**Addendum.** None. `RT75`–`RT86` are contiguous with no letter suffix, so no id was renumbered and
no addendum block applies at this revision. WBS-100%: `RT75`–`RT86` are exactly the 12 tasks the
plan assigns to `RE8` (`PROJECTPLAN.md` §5.7); none is added, dropped, merged, split or re-scoped.

**Addendum (RE12 RT150, 2026-12-27).** The RE3 preview-frame producer hand-off dropped when RT34
landed is closed. The `RecordingCoordinator` feeds the shared `PreviewStore` through the
`RecordingPipelineOptions::with_preview` and `with_capture` seams (the production `MacApps` and
the `test-platform` fake implement `HandlerPlatform::recording_capture`): a live session is marked
at start, one display frame is captured immediately and at 1 Hz while live, stored frames are
capped at `PREVIEW_MAX_FRAME_BYTES` (6,290,688 bytes so the base64 reply fits the 8 MiB body cap),
a capture error or over-cap/non-JPEG frame keeps the prior frame, and stop, discard, limit expiry,
shutdown finalise and startup recovery clear the preview session. `preview.get` never captures.
The coordinator-to-store-to-`preview.get` half is proven by `rec19_preview_frame_producer`; no
`RE8` task id was renumbered or re-scoped. The capture half is the production ScreenCaptureKit
path proven live by `scripts/capture-conformance.sh` in the lane. **Addendum (RE12 RT151, 2026-12-27):**
`screenshots_for` `CaptureError` propagation (RD-35 / D-38) is an RE3/observation change recorded in
the RE3 sheet addendum; it does not alter the recording preview hand-off here.

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE8 owns the recording HUD (route `06-recording-hud`) and the state and copy it renders, so it cites
these five of the ten frozen UI documents (`PROJECTPLAN.md` §2.3):

- `docs/ui/UI-DATA-MAP.md` — §2 and §3.6 bind `recording.status`, `recording.stop` and
  `recording.discard` to the HUD controls, record the shell-local timer and HUD position, and state
  that start has no control.
- `docs/ui/UI-BEHAVIOUR.md` — §3.6 and §5.2 own the HUD focus order, the grip's arrow-key move, the
  non-activating behaviour and the discard-confirmation key guard.
- `docs/ui/UI-GEOMETRY.md` — §3.2 and §6.1 fix the HUD at 319 × 42, bottom-centre 54 pt above the
  visible frame, with the drag and display-clamping rules.
- `docs/ui/UI-COPY-DECK.md` — §4.4 and §5.6 own every recording state, HUD, consent and
  discard-confirmation string and its copy key.
- `docs/ui/UI-GAP-REGISTER.md` — `G-12` records the HUD and recording-start as host-owned chrome, so
  no `start-recording` id is invented.

RE11 verifies these references by review: a sheet or prompt whose block is missing, empty or names a
non-canonical document is corrected in review; there is no automated docs gate (removed 2026-12-21).

**Conditions that must be true before `RT75` starts**

1. Phase 4, Phase 5 and Phase 6 Exit gates pass (`PROJECTPLAN.md` §3 Phase 8 Entry): the input
   plane (`RT35`–`RT47`), the full control plane and MCP front-end (`RT48`–`RT58`), and the shell
   routes (`RT59`–`RT68`) are merged and green.
2. `RT09` (workspace, crate skeleton, the six platform traits, the clock and path traits) and
   `RT10` (merge gate) are merged. `RT14`, `RT18`, `RT19`, `RT53` are merged: hello, the AX
   budget/reader, and the admin tier with app-identity admission.
3. The privacy fixtures from `RT03` are committed, hashed and verified:
   `fixtures/kimicu-0.7.10/recording/disposition-map.json`,
   `fixtures/kimicu-0.7.10/recording/redactor.json`,
   `fixtures/kimicu-0.7.10/recording/secure-input.json` (captured 2026-12-14; B-8 resolved by RD-17),
   each listed in `fixtures/kimicu-0.7.10/manifest.json`, and the verifier passes offline. If any is
   absent, or `docs/spikes/12-recording-privacy.md` records a failed sub-probe, stop before `RT79`
   with `BLOCKING: B-8 recording privacy semantics — exact decision needed: restore or re-capture the
   committed privacy fixtures from the pin` (`PARITY.md` §Blocking B-8 resolved by RD-17;
   `PROJECTPLAN.md` §7.3; risk `PR-4`).
4. Accessibility and Input Monitoring state on the adopted golden host follows `RD-20`: macOS 27.3
   (build 26C60) arm64 with the recorded accepted deviations from the macOS 14 recipe (macOS
   27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app
   provisioning were not accepted and remain host-preparation/RT06 items), and macOS 14 as the
   deployment floor (`docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`). On
   macOS 27.3 the app-control grant is the per-app Choose App path under Privacy and Security -> System
   and App Protection Override (`RD-21`, `RD-22`; the broad bypass override is never instructed or
   relied on), and grants follow the LaunchServices-launched signed bundle, not a shell child
   attributed to its responsible parent. The `RT06` golden-host record is on file and remains ENTRY:
   the TCC grant matrix is unreadable and the re-signed-build re-prompt proof is a Phase 7 task. The
   default `macos-15` gate proves the recording contracts
   through the platform seam, `test-platform` fake and committed fixtures; the golden-host
   ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is
   recorded in `docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the
   `tcc-integration` lane and is not a GitHub CI job, and the recorder integration tests
   (`rec01`/`rec02`) are grant-free default-gate tests using injectable seams; the suite's TCC
   filter selects only the grant-dependent input rows for the planned self-hosted `tcc-integration`
   lane on `anton-tcc-arm64` (`CI-AND-RELEASE.md` §2.1). **Superseded (RT163, 2026-12-28):** the
   `tcc-integration` lane landed in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the
   self-hosted runner `markmacmini-2` (registered and online since 2026-12-27; labels `self-hosted,
   macOS, ARM64, anton-tcc-arm64`); first green `main` run CI `52227710399` (head `edfed53`);
   `O-13` and `OPEN-7` are closed. Input Monitoring remains advisory.
5. The pinned toolchain is installed: Rust `1.100.0`, edition 2024, the dated branch-coverage
   nightly, and the Xcode/Swift pins (`CI-AND-RELEASE.md` §2.2). `rust-toolchain.toml` exists.
6. `RT07`'s fixture verifier exists and passes offline from a clean checkout.
7. The source pin is available and unchanged: repo commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`,
   binary SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, runtime
   version `0.7.10` (`PARITY.md` §Oracle pin).
8. `B-10` / `F-9`: `B-10` is closed before `RE1` by this plan's close-out commit (Phase 8), which
   commits the doc set; `RE8` does not close it and must not claim to. The doc set must still be
   present, and `fixtures/kimicu-0.7.10/manifest.json` must exist from the first fixture-bearing PR.
   If either is missing from the working tree, stop with
   `BLOCKING: B-10 doc set and fixtures untracked — exact decision needed: restore the doc set and
   the first fixture set so capture is reproducible from a clean clone`.
9. The source-file header convention established by `RT09` is in the tree (licence and holder per
   `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`). If `RT09` left no convention, stop
   with `BLOCKING: source-file licence header — exact decision needed: the licence identifier and
   copyright holder for source headers`; do not invent one.
10. No `CODE_STRUCTURE.md` exists in this repo at this revision (verified). `DESIGN.md` §3.2 is the
    layout authority; do not create a competing structure document.
11. App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call
    release-macos.sh, so RE8 has no assembly-step entry dependency. `scripts/release-macos.sh`
    already exists (commit `3ca70a0`); `RT87`/RE9 extends it rather than creating it, and the release
    skeleton may run concurrently with `RE8` (`PROJECTPLAN.md` §7.2). Do not add a stub script — the
    script already exists and must not be replaced by a stub.

**Scope guards — this epic must not touch**

- `.github/workflows/ci.yml` job set, `.github/workflows/release.yml`, `deny.toml`, the coverage
  floor or the exclusion regex, without an RD (`CI-AND-RELEASE.md` §4.4).
- Any module owned by `RE1`–`RE7`: `cu-core::protocol`, `wire`, `catalog`, `dispatch`, `observe`,
  `input`, `uds`, `pending`, `admission`; `cu-macos::ax`, `capture`, `input`, `apps`, `windows`,
  `permissions`, `launchd`, `codesign`; the shell routes other than the HUD.
- The 21-tool catalog, the protocol name/version, the capability map, and the admin op set beyond
  the four recording ops.
- `apps/AntonCU` beyond the HUD files. No recording logic in Swift; the shell draws and sends admin
  ops (RD-3).
- The browser-bridge route `04-browser-bridge` (RD-10) and the update engine (`RE9`).

---

## 3 Task breakdown

Ordering within the epic (explicit, because `RT77` consumes `RT78`'s event type and the storage
tasks feed the lifecycle tasks): `RT75` → `RT76` → `RT78` → `RT77` → `RT79` → `RT80` → `RT81` →
`RT82` → `RT83` → `RT84` → `RT85` → `RT86`. Task ids do not change; only the landing order is
fixed. `RT80` requires the committed `RT03` fixtures (captured 2026-12-14; RD-17) and stops at `BLOCKING: B-8` only if they are absent.

### RT75 — Recording consent and admin lifecycle [PORT]

**Build.** `crates/cu-core/src/record/consent.rs` (`ConsentDecision`, the start gate);
`crates/cu-core/src/record/session.rs` (the per-session `SessionLock` acquire/refuse path needed
here; `RT82` extends it with recovery); the four recording ops in
`crates/cu-service/src/admin.rs` (`recording.start` with `consent:true` and `task_only?`,
`recording.stop` with `session_id`, `recording.discard` with `session_id` and `confirm:true`,
`recording.status`); the start gate and coordinator entry in
`crates/cu-service/src/recording.rs`. Reuse `RT53`'s app-identity admission; do not add an op.

**Dev-steps.**

- **Red.** Add `rec16_service_consent` asserting: `recording.start` with `consent:true` from an
  app-identity peer succeeds and returns a session id and start time; a start with no consent
  assertion is refused with a typed error; a start from a tool-tier peer is refused; a second start
  while one session is live is refused; an unknown recording op is `invalid_request`. Run
  `cargo nextest run --locked -E 'test(rec16_service_consent)'` and record the failure.
- **Green.** Implement the gate, the ops and the refusal paths; no `unwrap`/`expect`; errors are
  typed (`cu-core::error`), never a panic.
- **Refactor.** Remove duplicated admission checks; keep one consent decision per start.
- **Validate.** The targeted test exits 0; `cargo clippy --all-targets --locked -- -D warnings`
  exits 0.

**Acceptance.**

1. `rec16_service_consent` is red first and green.
2. A start without `consent:true` is refused with a typed error and creates no session directory.
3. A second start while a session is live is refused; the first session keeps running.
4. Every recording op is refused for a tool-tier peer even when that peer is admitted for tools
   (RD-4A).
5. `recording.status` reports live-or-idle from service state, never from a shell value.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 `Rec/consent`, D-16); `R-60`. **Agent.** `tdd-rust-writer`.

### RT76 — Capture sources [PORT]

**Build.** `crates/cu-core/src/record/tap.rs` (the recorder contract: `init(sink:)`, `start()`,
`stop()`, `map(type:event:) -> RecordedEvent?` returning `None` for unrecorded event types, the
recorder pid embedded so self-events are dropped) and `crates/cu-core/src/record/ax.rs` (the AX
observer contract, `AXWindowWatcher` with `debounceMs`/`maxWaitMs`/`minContentFrameIntervalMs` and
its `(pid, app, window) -> Bool` suppression precheck, `AXTreeDiffer` storing a full tree first and
a diff after, `AXSelectionReader`, `AXTargetResolver`). Platform implementations in `cu-macos`
(RD-1; placement is OPEN-2). Bounds are shared with `RT18`
(`crates/cu-core/src/bounds.rs`): 4,000 nodes, depth 63, 2,097,152 attribute bytes, 5 s monotonic
deadline. Wire the sources into `cu-service::recording` through a channel; a platform callback never
runs engine code on its own thread (`DESIGN.md` §3.4).

**Dev-steps.**

- **Red.** Add `rec01_event_tap_recorder` (a synthetic event is mapped to a `RecordedEvent`; an
  unrecorded type maps to `None`; the recorder's own pid event is dropped) and
  `rec02_ax_observer_and_tree_diff` (first capture stores a full tree, the next stores a diff;
  window changes are debounced; capture stops at the shared bounds with a truncation reason). Run
  both by name and record the failures.
- **Green.** Implement the contracts and the macOS implementations; no global post and no cursor
  movement (RD-6).
- **Refactor.** One channel type for tap and observer callbacks; one stop path.
- **Validate.** Both targeted tests exit 0; the bounds test `ax01_capture_budgets` still passes.

**Acceptance.**

1. `rec01_event_tap_recorder` and `rec02_ax_observer_and_tree_diff` are red first and green.
2. The browser capture source is absent: no `WebBridgeCaptureSource`, browser fusion or browser
   evidence symbol exists in the tree.
3. Capture bounds match `ax01` (4,000 nodes, depth 63, 2 MiB text, 5 s monotonic deadline).
4. `debug_tap` is not reused as the recorder; the recorder writes a `RecordedEvent` and the debug
   tap does not.
5. A recorder-pid self-event is dropped before normalisation.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/source`); `R-61`. **Agent.** `tdd-rust-writer`.

### RT77 — Normaliser and keyboard reducer [PORT]

**Build.** `crates/cu-core/src/record/normalise.rs`: stateful per-session
`EventNormalizer.ingest(_:) -> NormalizerDecision` suppressing repeated keys, duplicate
clicks/inputs, ineffective clicks, duplicate navigation and selection re-emissions;
`NormalizerOptions` with the recovered names `repeatedKeyWindowMs`, `duplicateClickWindowMs`,
`duplicateInputWindowMs`, `multiClickChainWindowMs`, `ineffectiveClickRadiusPx`,
`ineffectiveClickWindowMs`, `duplicateNavigationWindowMs`; `KeyboardReducer` coalescing printable
runs and `flush()` emitting the pending event exactly once. Values come only from the `U-37`
fixture.

**Dev-steps.**

- **Red.** Capture `fixtures/kimicu-0.7.10/recording/normalizer-tuning.json` read-only from the pin
  per `PARITY.md` §Capture and promotion procedure, with a manifest entry naming `U-37` and
  `rec03_normalizer_windows`; add `rec03_normalizer_windows` asserting each window/radius/cap and
  the suppression decisions from the fixture. Run and record the failure.
- **Green.** Implement the normaliser and reducer against the fixture values.
- **Refactor.** No hard-coded window remains outside the options type.
- **Validate.** Targeted test exits 0; `flush()` twice emits once.

If the `U-37` value cannot be recovered from the pin, stop with `BLOCKING: U-37 normaliser tuning —
exact decision needed: the window/radius/cap values, or a design decision to fix target values and
record the divergence`; do not guess.

**Acceptance.**

1. `rec03_normalizer_windows` is red first and green with `U-37`'s fixture.
2. A repeated key inside the window is suppressed with a stated suppression reason.
3. `flush()` emits the pending event exactly once, including at session end.
4. Every window/radius/cap is read from the options type; no tuning literal is duplicated in code.
5. A suppressed event increments the suppressed count that `session.json` carries at finalisation.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 `Rec/normalise`, U-37); `R-62`. **Agent.** `tdd-rust-writer`.

### RT78 — Event and persisted row [PORT]

**Build.** `crates/cu-core/src/record/event.rs`: `RecordedEvent` with the recovered 25 fields —
`id`, `timestampMs`, `kind`, `source`, `target`, `app`, `window`, `value`, `key`, `url`, `x`, `y`,
`ax`, `mouseButton`, `clickCount`, `keyboardModifiers`, `noise`, `surface`, `secureInput?`,
`mouseModifiers`, `dragDestination`, `selectedItems`, `selectedRange`, `pointerOffset`, `browser?`;
`PersistedEvent` as one JSON object per line with `schemaVersion: 2`, `timestamp` as a String, and
nested mouse/keyboard/selection/diagnostic records; `EventProjector.project`, `restore`,
`redactURL`, lossless except restored optionality, with URL redaction on the write path.

**Dev-steps.**

- **Red.** Add `rec04_recorded_event_and_persisted_row` with a golden JSONL row captured from the
  pin and compared byte-for-byte; capture
  `fixtures/kimicu-0.7.10/recording/event-kinds.json` and add `rec05_event_kind_literals` asserting
  the raw strings. Both fail first.
- **Green.** Implement the structs, the projection and the URL redaction hook. Only
  `"session.started"` and `"session.ended"` may be written before `U-38` supplies the rest.
- **Refactor.** One projector path for write and read; no ad-hoc JSON assembly.
- **Validate.** Both targeted tests exit 0; the golden row re-reads to an equal `RecordedEvent`.

If `U-38` cannot be recovered, stop with `BLOCKING: U-38 event-kind literals — exact decision
needed: the raw strings for EventKind beyond session.started/session.ended, and the other enums`;
no raw enum value is guessed (`PARITY.md` §8 row `Rec/event`; Gap 57).

**Acceptance.**

1. `rec04_recorded_event_and_persisted_row` is red first and green; the golden JSONL row
   byte-compares.
2. `rec05_event_kind_literals` is fixture-gated by `U-38`; no raw string is guessed.
3. The persisted row carries `schemaVersion: 2` and a string `timestamp`.
4. `project` → `restore` is lossless except restored optionality.
5. A URL is redacted on the write path, not on the read path.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/event`, U-38); `R-63`. **Agent.** `tdd-rust-writer`.

### RT79 — Recording filter [PORT]

**Build.** `crates/cu-core/src/record/filter.rs`: `RecordFilter` with the recovered fields
`excludedApplications: Set<String>`, `excludedURLDomains: [String]`, `blockedURLDomains: [String]`,
`excludePrivateBrowsing: Bool`, `recorderPID: Int32?`; `disposition(for:)` suppressing
`session.started`/`session.ended` and otherwise consulting browser evidence then the
pid/app/window overload; the target order own pid → excluded app → excluded URL domain → blocked
URL domain → missing app → private browsing off → non-external-browser → private-window marker →
default; `EventSurface.classify(app:window:)`; presets `standard`, `load(from:)`,
`defaultConfigURL`, `systemExcludedApplications`, `recorderBundleID`. The numeric→case map comes
only from `RT03`'s `disposition-map.json`. Private browsing uses the two source signals; with the
bridge excluded the lowercased title-marker signal is the only live one (R-64).

**Dev-steps.**

- **Red.** Add `rec06_filter_fields` (field set and session-boundary suppression) and
  `rec07_disposition_order` (each branch of the order, using the `RT03` map). Capture
  `fixtures/kimicu-0.7.10/recording/filter-defaults.json` read-only and add
  `rec08_private_browsing_and_surfaces` asserting the marker list, external-browser bundle ids,
  system-excluded apps and surface classification. All three fail first.
- **Green.** Implement the filter against the fixtures. Fail closed: with `excludePrivateBrowsing`
  on and an empty or missing marker list, a browser event is suppressed and counted, never
  recorded (OPEN-6).
- **Refactor.** One disposition function; no second decision path.
- **Validate.** All three targeted tests exit 0; own-pid suppression is exact (pid, not app name).

The disposition fixture is committed (2026-12-14; RD-17), so U-39 is not blocked; if `U-40` cannot be
recovered, stop with `BLOCKING: U-40 filter defaults ...`. The rows stay `unverified` until their RE8
gate tests are green, and no `fixed` substitute is invented.

**Acceptance.**

1. `rec06_filter_fields` and `rec07_disposition_order` are red first and green.
2. `rec08_private_browsing_and_surfaces` is fixture-gated by `U-40`.
3. Own-pid suppression is exact and precedes every app/URL rule.
4. A missing marker list cannot record private content silently.
5. No ordinal case number is fabricated from the raw `0x00`/`0x43`/`0x02`/`0x01`/`0x80` bytes.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/filter`, U-39, U-40); `R-64`. **Agent.**
`tdd-rust-writer`.

### RT80 — Redaction and secure input [PORT]

**Build.** `crates/cu-core/src/record/redact.rs` (`Redactor.redact(String)`,
`redact(String?)`, `redactLines(String)`) using only the patterns, replacement token and line
semantics in `fixtures/kimicu-0.7.10/recording/redactor.json`; URL/text redaction on the write path;
`crates/cu-core/src/record/secure_input.rs`: the `secure_input` flag is stamped from the probe,
payload text is redacted before write, and the flag and structure remain (`DESIGN.md` §6.5;
`R-65`).

**Dev-steps.**

- **Red.** Add `rec09_redactor_rules` (each pattern, the replacement token, line semantics against
  the byte fixture) and `rec10_secure_input_payload` (a secure field never writes plaintext; the
  flag survives; structure is intact). Both fail first.
- **Green.** Implement redaction at the single write boundary; never redact on read.
- **Refactor.** One redactor instance per pipeline; no per-caller copies.
- **Validate.** Both targeted tests exit 0; a grep for the fixture's raw sample values finds no
  plaintext in any written row.

`RT80` does not start until the `RT03` fixtures are committed. The three fixtures were captured
2026-12-14 (RD-17; B-8 resolved); if they are absent or a sub-probe failed, stop with
`BLOCKING: B-8 recording privacy semantics — ...`; a guess here leaks content the source would not.

**Acceptance.**

1. `rec09_redactor_rules` and `rec10_secure_input_payload` are red first and green.
2. A secure field never writes plaintext, even when the event is otherwise recordable.
3. A redaction fixture byte-compares.
4. B-8 is resolved by RD-17; the rows stay `unverified` until their tests are green and no fallback redactor ships.
5. The write path is the only place redaction runs.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/redact`, `Rec/secure`, U-41, U-42); `R-65`.
**Agent.** `tdd-rust-writer`.

### RT81 — Recording storage [PORT]

**Build.** `crates/cu-core/src/record/store.rs`: the recordings root
`~/Library/Application Support/AntonCU/recordings/` (0700) and one directory per session holding
`events.jsonl`, `session.json` and the lock file (0600 files); `JSONLStore.append(_:) -> u64`
returning the row byte offset, `readAll`, `truncate(toOffset:)`, `replaceAll(_:)`,
`truncateToZero()`; `SessionStore.directory(for:)`, `eventsURL`, `metaURL`, `lockURL`,
`writeMeta`, `readMeta`, `allMetas`, `scoped(toTask:)`; `RecordingService.ingest(_:expectedSessionID:)`
dropping a mismatched session id. No path escapes the recordings root.

**Dev-steps.**

- **Red.** Add `rec12_jsonl_store` (append returns the byte offset; a partial tail truncates;
  replace and zero behave as named; a mismatched session id is dropped) and
  `rec13_storage_root_anton_cu` (the root and the basenames; mode bits; no original path). Both
  fail first.
- **Green.** Implement the store with temp-and-rename for `session.json` and the exclusive lock
  (`RT72`'s primitives).
- **Refactor.** One path builder; no string concatenation of session ids.
- **Validate.** Both targeted tests exit 0; a `../` session id is refused.

**Acceptance.**

1. `rec12_jsonl_store` and `rec13_storage_root_anton_cu` are red first and green.
2. An append returns its byte offset and the offset re-reads the same row.
3. A partial tail truncates to the last complete row.
4. No file escapes the recordings root; a traversal attempt is a typed error.
5. `events.jsonl` and `session.json` basenames are unchanged from the source (D-10).

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/storage`, D-10); `R-66`. **Agent.**
`tdd-rust-writer`.

### RT82 — Session lifecycle [PORT]

**Build.** `crates/cu-core/src/record/session.rs` (extending `RT75`'s lock): `SessionMeta` with
`{id, startedAtMs, endedAtMs, endReason, eventsPath, suppressedEventCount,
suppressedEventCounts, taskOnly}`; finalise, discard, `recoverInterruptedSessions(taskOnly:)`
scanning sessions without a clean end; `ProcessShutdown` cleanup exactly once; the
single-live-session rule; shutdown finalises a live session as interrupted.

**Dev-steps.**

- **Red.** Add `rec11_session_lock_and_recovery` (a second live session is refused; an interrupted
  directory is marked interrupted at next start; a clean stop writes the end reason; discard
  removes only after `confirm:true`; shutdown finalises once). Fails first.
- **Green.** Implement the lifecycle; discard is idempotent for an already-removed directory.
- **Refactor.** One finalise function used by stop, limit expiry and shutdown.
- **Validate.** Targeted test exits 0; a crash-simulated directory is never reported complete.

**Acceptance.**

1. `rec11_session_lock_and_recovery` is red first and green.
2. A session without a clean end is marked interrupted at next start, never complete.
3. Discard removes the directory only after `confirm:true`.
4. A clean stop writes `endedAtMs` and an end reason.
5. Cleanup runs exactly once on shutdown, even with two signal deliveries.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 `Rec/session`); `R-67`. **Agent.** `tdd-rust-writer`.

### RT83 — Recording limit [PORT]

**Build.** `crates/cu-core/src/record/limit.rs`: a 1800 s default read from settings, enforced on
the injected monotonic clock (`cu-core::clock`, RT09), firing once and finalising the session with
an end reason. The value is a setting, not a constant (D-17; Q9).

**Dev-steps.**

- **Red.** Add `rec14_time_limit_1800` with an accelerated injected clock: expiry fires once at
  1800 s and finalises with an end reason; a user Stop before expiry wins; a setting override is
  honoured. Fails first.
- **Green.** Implement the timer and its cancellation on stop/discard/shutdown.
- **Refactor.** One timer registration; no wall-clock read anywhere in the module.
- **Validate.** Targeted test exits 0; a shortened setting is read, not hard-coded.

**Acceptance.**

1. `rec14_time_limit_1800` is red first and green with an accelerated clock.
2. Expiry fires once and finalises with an end reason.
3. A user Stop before expiry wins; no second end reason is written.
4. The 1800 s value is a setting, not a constant (OPEN-4).
5. No wall-clock call exists in `limit.rs`.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 `Rec/limit`, D-17); `R-68`. **Agent.** `tdd-rust-writer`.

### RT84 — Action journal [PORT]

**Build.** `crates/cu-core/src/record/journal.rs`: `actions.jsonl` (D-18) with `beginSession`,
`begin(actionID:client:tool:taskID:)`, `started`, `finish`, `endSession(sessionID:discard:)`, and
caps on queued items, bytes and pending actions; `recording_task_id` accepted on `hello` (a
non-UUID is `invalid_request` with `recording_task_id must be a UUID` and a close) and on per-call
context; `RecordedActionClient.taskID` and `scopedReceipts` so a repeat request returns the cached
reply; events whose expected session id does not match are dropped.

**Dev-steps.**

- **Red.** Add `rec18_task_attribution` (task id binds the connection and its calls; a mismatched
  session id drops the event; a repeat request returns the cached receipt) and
  `rec17_action_journal_filename` (the sidecar file name and record phases). Both fail first.
- **Green.** Implement the journal and the attribution path; reuse `RT14`'s hello, extended with
  the optional UUID.
- **Refactor.** One receipt cache; one cap check.
- **Validate.** Both targeted tests exit 0; an over-cap journal drops with a counted reason, never
  blocks the tool call.

**Acceptance.**

1. `rec18_task_attribution` and `rec17_action_journal_filename` are red first and green.
2. A mismatched session id drops the event and increments the suppressed count.
3. A repeat request returns the cached receipt; no duplicate journal record is written.
4. The journal filename `actions.jsonl` is port-defined and documented in the PR body and
   `DESIGN.md` §6.5 (D-18).
5. Caps on queued items, bytes and pending actions are enforced and tested at the boundary.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 rows `Rec/journal`, `Rec/attribution`, D-18); `R-69`.
**Agent.** `tdd-rust-writer`.

### RT85 — HUD [PORT]

**Build.** The recording HUD in `apps/AntonCU`: a floating, draggable, non-activating pill with a
monospaced elapsed timer, Stop, Discard with destructive confirmation, and a local-only consent
note, driven by `recording.status`; frozen test ids `recording-hud`, `hud-grip`, `recording-timer`,
`stop-recording`, `discard-recording`, `cancel-discard`, `confirm-discard`
(`UI-CONTRACT.md` §3 row 06; `mockups/src/screens/control-spec.json` screen 06). No start control exists in the
registry (do not invent `start-recording`). No recording logic in Swift: every action is an admin
op.

**Dev-steps.**

- **Red.** Add the HUD test carrying the frozen id `rec15_hud_controls` and the route snapshot test
  `ui06_recording_hud_route`: the pill appears for a live session and disappears on stop; Stop and
  Discard are available for the whole session; Discard opens the confirmation and `cancel-discard`
  returns; the timer is local and does not poll the service per tick; the panel never activates the
  app. Run `swift test --package-path apps/AntonCU/Packages/ShellKit --filter rec15_hud_controls`
  and `--filter ui06_recording_hud_route`; record both failures.
- **Green.** Implement the HUD against the frozen ids; the elapsed timer is computed from the start
  time the service returned, on a local display timer.
- **Refactor.** No layout constant outside the view; no service call per tick.
- **Validate.** `swift test`, `swiftformat --lint apps/AntonCU` and `swiftlint lint --strict --path
  apps/AntonCU` exit 0; the ~3,000-line Swift budget is a design goal tracked in review, not a gate.

**Acceptance.**

1. `rec15_hud_controls` and `ui06_recording_hud_route` are green in `swift test` and are the gate
   tests for `RT85` (OPEN-3, settled).
2. The HUD never activates the app and remains draggable and visible for the whole session.
3. Stop and Discard are available for the whole session; Discard requires the destructive
   confirmation.
4. The timer is local and does not poll the service per tick.
5. All seven frozen test ids exist as accessibility identifiers; no `start-recording` id is added.

**RFR-trace.** `RFR-10` (`PARITY.md` §8 `Rec/hud`); `R-87`; route `ui06`. **Agent.**
`tdd-swift-writer`.

### RT86 — MCP recording tools [PORT]

**Build.** The recording tools module inside `cu-service::mcp` (placement per OPEN-1): the four
tools `event_stream_start`, `event_stream_status`, `event_stream_stop`,
`event_stream_start_task`, and the `elicitation/create` consent prompt that holds a start until it
is answered. The front-end stays a UDS client and calls the `recording.*` admin ops; it never links
the engine (RD-4).

**Dev-steps.**

- **Red.** Add `mcp05_recording_tools_and_consent`: the four exact tool names are advertised; a
  start after an accepted consent reaches `recording.start`; a denied consent never starts and
  returns a typed refusal; a status/stop round-trip works over the UDS session. Fails first.
- **Green.** Implement the tools, the prompt and the mapping; no telemetry hook (`mcp06` stays
  green).
- **Refactor.** One consent decision per start; no second start path.
- **Validate.** Targeted test exits 0; `mcp07_mcp_over_uds` still passes.

**Acceptance.**

1. `mcp05_recording_tools_and_consent` is red first and green.
2. A denied consent never starts a recording.
3. The four tool names are exact and never renamed.
4. The front-end is still a separate invocation and a UDS client; no engine link.
5. No tool-call telemetry is emitted (`mcp06` stays green).

**RFR-trace.** `RFR-4` (`PARITY.md` §2 row `MCP/recording`); `R-60`, `R-69`. **Agent.**
`tdd-rust-writer`.

### Task → gate-test map

| Task | Gate test(s) | Tier | Fixture(s) |
|---|---|---|---|
| `RT75` | `rec16_service_consent` | functional | — (D-16 retired `U-44`) |
| `RT76` | `rec01_event_tap_recorder`, `rec02_ax_observer_and_tree_diff` | integration | — |
| `RT77` | `rec03_normalizer_windows` | functional | `recording/normalizer-tuning.json` (`U-37`) |
| `RT78` | `rec04_recorded_event_and_persisted_row`, `rec05_event_kind_literals` | unit | `recording/event-kinds.json` (`U-38`) |
| `RT79` | `rec06_filter_fields`, `rec07_disposition_order`, `rec08_private_browsing_and_surfaces` | unit | `recording/disposition-map.json` (`U-39`), `recording/filter-defaults.json` (`U-40`) |
| `RT80` | `rec09_redactor_rules`, `rec10_secure_input_payload` | unit, functional | `recording/redactor.json` (`U-41`), `recording/secure-input.json` (`U-42`) |
| `RT81` | `rec12_jsonl_store`, `rec13_storage_root_anton_cu` | functional, unit | — (D-10 fixes the root; no fixture gate) |
| `RT82` | `rec11_session_lock_and_recovery` | integration | — |
| `RT83` | `rec14_time_limit_1800` | integration (scaling fixture) | — (D-17 retired `U-43`) |
| `RT84` | `rec18_task_attribution`, `rec17_action_journal_filename` | integration, functional | — (D-18 retired `U-45`) |
| `RT85` | `rec15_hud_controls`, `ui06_recording_hud_route` | functional (Swift) | mockup registry |
| `RT86` | `mcp05_recording_tools_and_consent` | functional | — |

### Epic RFR-trace summary

| RFR | Statement (short) | Tasks | Matrix rows |
|---|---|---|---|
| `RFR-4` | MCP stdio front-end reproduces the tool surface and result mapping | `RT86` | `PARITY.md` §2 `MCP/recording` (1 row) |
| `RFR-10` | Recording sources, normalisation, filtering, storage, limits, HUD, consent, attribution | `RT75`–`RT85` | `PARITY.md` §8 (18 rows) |

Every task carries exactly one primary trace pointer; no `RFR` is invented and no row is left
without a task.

---

## 4 TDD protocol

**Test-first order.** For every code task, the named failing test is committed first (Red), the
complete implementation makes it pass (Green), the code is cleaned up without behaviour change
(Refactor), and the task closes only when its targeted test and the gate are green. A handler lands
with its success case **and** at least one refusal case (`PROJECTPLAN.md` §5.1). A test that is
`#[ignore]`d, filtered, feature-gated off or excluded from the default run does not exist for gate
purposes. Run only the targeted test during the Red→Green cycle; run the full gate at test-complete.

**Fixture sourcing.** All fixtures come from the pin (`PARITY.md` §Oracle pin) by the six-step
procedure in `PARITY.md` §Capture and promotion procedure: pin, capture read-only, commit under
`fixtures/kimicu-0.7.10/recording/` with a `manifest.json` entry (path, SHA-256, `kind`, exact
capture command, source-side assertion, pin), test against the declared fidelity class, flip the
row only in the same PR as the green gate test, re-capture on drift. Recording fixtures contain
synthetic events and a synthetic app only (`DESIGN.md` §8.3). A transcription is not a fixture, and
a test that compares the target to itself proves nothing.

**Required negative/error matrix** (at least one test per row, in the owning task).

| Negative case | Task |
|---|---|
| Start without `consent:true`; start from a tool-tier peer; second start | `RT75` |
| Unrecorded event type maps to no event; recorder self-event dropped; capture bound truncated | `RT76` |
| Repeated key suppressed; `flush()` twice emits once | `RT77` |
| Malformed/partial JSONL tail; unknown event kind refuses rather than guessing | `RT78`, `RT81` |
| Own pid suppressed; private-window marker suppressed; missing marker list fails closed | `RT79` |
| Secure field redacted; redactor leaves no plaintext sample | `RT80` |
| Path traversal refused; mismatched session id dropped | `RT81` |
| Interrupted session marked interrupted; discard without `confirm:true` refused | `RT82` |
| Expiry fires once; user stop wins | `RT83` |
| Non-UUID `recording_task_id` refused and closed; journal cap reached | `RT84` |
| Denied `elicitation/create` never starts | `RT86` |

**Coverage measurement.** Rust coverage is measured exactly as the gate does it:
`RUSTUP_TOOLCHAIN="nightly-2026-12-01" cargo llvm-cov --branch --locked --workspace --all-targets
--ignore-filename-regex '(^|/)src/main\.rs$' --fail-under-lines 90 ...`
with the non-zero count assert from `CI-AND-RELEASE.md` §4.1. The floor is 90% line **and** 90%
branch with non-zero raw counts; `src/main.rs` is the only exclusion; it is never lowered, never
skipped and never satisfied by a filtered suite. `cu-core`, `cu-service` and `cu-macos` are all
inside the floor. The Swift shell is exempt from the Rust floor but must pass the route snapshot
suite; the ~3,000-line budget is a design goal tracked in review (not a gate).

---

## 5 CI updates

**Workflows changed:** `.github/workflows/ci.yml` only. No job is added and no job is renamed.

| Job (id / `name:`) | Change | Effect on the required context |
|---|---|---|
| `test` / `Tests and coverage` | `rec01`–`rec14`, `rec16`–`rec18` and `mcp05` enter the default nextest run; `rec15_hud_controls` is Swift and does not enter it; nothing is registered under a profile filter | None — `Gate success` still requires `test` |
| `swift` / `Swift shell` | `rec15_hud_controls` and the route snapshot `ui06_recording_hud_route` for `06-recording-hud` run in `swift test` | None — `Gate success` still requires `swift` |
| `tcc-integration` / `TCC integration` | Planned self-hosted lane on `anton-tcc-arm64` (`CI-AND-RELEASE.md` §2.1; not a job in `ci.yml` today, not a merge gate, release-blocking). The lane's fixed TCC filter selects only the grant-dependent input rows (`-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'`); `rec01`/`rec02` are grant-free default integration tests using injectable seams and run in the default `test` job, not in this lane. Grant-dependent recording conformance is not added to this filter. **Superseded (RT163, 2026-12-28):** the lane landed in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13`/`OPEN-7` closed. | None — not a `needs:` of `gate`, not a required context, release-blocking only |
| `gate` / `Gate success` | Unchanged | **The only required context remains exactly `Gate success`** |

The gate jobs run on `macos-15`; `core-linux` on `ubuntu-24.04-arm` is optional and informational
(not a `needs:` of `gate`; its failure does not block). No trigger-level `paths:` filter, no new
`continue-on-error`, no step-level `if:` on a gate step, no
new required check, no change to `release.yml` (`CI-AND-RELEASE.md` §1, §4.3, §4.5). The recording
tests are not a separate lane: the PARITY profiles (`-P unit`, `-P functional`, `-P integration`)
are local selection filters, and the default `cargo nextest run --locked` runs every test.

---

## 6 Coding standards

**Read before writing.**

- `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` — rules RS-1..RS-24; RS-13 is the
  line+branch gate.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SWIFT.md` — rules SW-1..SW-14; SW-13 is the line gate.
- `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md` — the file-header rule; copy the
  convention `RT09` established.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md` — comments, error text, docs, PR text.
- `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLECODE.md` — whether a comment exists.
- `PROJECTPLAN.md` §5.6 and `DESIGN.md` §4.2 for the boundary rules.

**Lint and `unsafe`.** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
`RUSTDOCFLAGS="-D warnings" cargo doc`. `cu-core` and `cu-service` carry
`#![forbid(unsafe_code)]`. `cu-macos` may use `unsafe` only inside a named FFI mapping with the
justification comment required by `PROJECTPLAN.md` §5.6 — the event tap and AX observer need it;
`cu-core` never does. No `unwrap`, `expect` or `panic!` in library code; test code follows the same
rule where an assertion macro is available.

**Error types.** All recording failures are typed in `cu-core::error` (session busy, invalid
session, consent required, write failure, limit expired, journal cap) and map to the result
envelope; no stringly error, no silent fallback. A missing permission or storage failure is
reported, never masked.

**Async boundary.** There is no async runtime (`DESIGN.md` §3.4). The recording tap runs one thread
with a run loop; the pipeline runs one thread fed by a channel; a platform callback never runs
engine code on its own thread. The clock is the injected monotonic trait, never `SystemTime::now`.

**Dependencies.** Library first; exact pins in the root manifest; promote on first use and record
the promotion in the PR. No new dependency is expected; if one is proposed, run `cargo deny check`
and `cargo machete` before use. Rejected categories, repeated rather than summarized: HTTP-server
and telemetry crates (banned by `deny.toml`, RD-7), any async runtime (`DESIGN.md` §10), any
WebSocket/relay or browser-automation crate (RD-10), and any third-party updater framework (RD-9).

**Security.** Recording storage is 0700/0600 under the recordings root only; the runtime token is
never logged; no recording value appears in diagnostics; no network API is linked into the
recording path. Consent is enforced in the service, not only in the front-end (D-16).

**Secrets and crypto.** `RE8` adds no cryptography and no secret. No token, key or signing value is
read, written or logged by any recording module.

**Copyright.** Every new file carries the header convention `RT09` established (see §2 entry
criterion 9). Commit and PR text carry no tool attribution.

---

## 7 Validation required

Run from the repo root. Every command must exit 0 — **all must exit 0**.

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

**RE8-specific assertions.** Each is unconditional: it fails non-zero rather than skipping. The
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
captured 2026-12-14); if a required fixture is missing, the epic stops at the last green commit and
the Exit is not claimed.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | `RT75`, `RT76`, `RT77`, `RT78`, `RT79`, `RT80`, `RT81`, `RT82`, `RT83`, `RT84`, `RT86` |
| `tdd-swift-writer` | `RT85` |
| `pr-fix-rust-writer` | PR review fixes in `.rs` files |
| `pr-fix-swift-writer` | PR review fixes in `.swift` files |
| `tech-lead-recording` (epic owner) | sheet, prompt, fixture manifest review, PR body, parity flips |
| `tech-lead-security` | privacy review of `RT79`, `RT80`, and the B-8 evidence |

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`; fixtures → the writer of
the capturing task; the sheet, prompt and parity flips → the epic owner. No other writer is
invented; no task is assigned to an agent that does not exist.

**Sequential-writer rule.** One writer at a time within a compile unit — crate, module, project.
`cu-core::record` is one compile unit: `RT75`→`RT84` and `RT86`'s core-side types run serially
unless the epic owner explicitly splits them by module. `apps/AntonCU` is a separate unit and runs
in parallel with the Rust work only after `RT75`'s `recording.status` contract is merged. Two
writers never touch the same file at once.

---

## 9 PR & merge

**Branch.** `topic/re8-record-replay`, one PR for the epic. Squash-merge; delete the branch after
merge. Never commit to `main`; `main` is PR-only (`CI-AND-RELEASE.md` §1, §4.5).

**PR body must carry.**

1. The task list with each `RTnn`, its trace id and its gate test, and a checkbox per task.
2. The fixture table: path, SHA-256, `kind`, capture command, source-side assertion, row, pin.
3. The OPEN resolutions (OPEN-1…OPEN-7) with the choice and the evidence, and the contract files
   updated in the same PR.
4. The parity rows this PR flips, each with its green test — and its fixture only where
   `docs/PARITY.md` records one; a `fixed` row names its D-entry — plus the `Rec/**Total**` line
   before and after (`docs/PARITY.md` §Capture and promotion procedure step 5).
5. The coverage numbers: line %, branch %, raw counts, and the confirmation that
   `src/main.rs` is the only exclusion.
6. The B-8 status: the three `RT03` fixtures are cited (captured 2026-12-14; B-8 resolved by RD-17);
   any missing fixture is reported with `BLOCKING: B-8 ...` and the last green commit.
7. Confirmation that no workflow, `deny.toml`, coverage floor or exclusion changed (or the RD that
   authorises it).
8. No `TODO`/`TBD` marker, no deferral wording, no `#[ignore]`, no `todo!()`.

**Green-check and merge policy.** The only required check is `Gate success`; it must be green on
the PR head with the branch up to date. Squash-merge; delete the branch after merge. A green check
with a skipped job is red (`CI-AND-RELEASE.md` §4.3). A parity row flips only in the PR that lands
its green test.

---

## 10 Deployment steps

**What deploys.** Nothing. `RE8` ships no release artifact, no update and no tag; a release is not a
deploy (`PROJECTPLAN.md` §5.5). `RE9` owns distribution.

**Ordering of repo artifacts that does bind.**

1. `fixtures/kimicu-0.7.10/recording/*.json` and their `manifest.json` entries land before the tests
   that read them; the offline verifier passes on the same commit.
2. Code and tests land together, test first.
3. `docs/PARITY.md` §8 rows flip to `match` in the same PR as the green gate test; a `fixed` row
   cites its RD and D-entry.
4. `docs/DESIGN.md` §6.5 is updated in the same PR for the port-defined `actions.jsonl` name and any
   OPEN resolution that changes a contract.
5. `B-10` is not `RE8`'s to close: the plan close-out commit (Phase 8) that precedes RE1 already
   committed the doc set. The first fixture-bearing PR adds `manifest.json`; no capture step runs
   against an untracked tree.

**Runtime effect (not a deployment).** On first successful start the service creates
`~/Library/Application Support/AntonCU/recordings/` at 0700. No state is migrated from the original
application and no original recording is imported (RD-8, RD-11; `REQUIREMENTS.md` R-108).

---

## 11 Exit criteria

Restated from `PROJECTPLAN.md` §3 Phase 8 Exit as checkable conditions.

- [x] `rec01`–`rec14` and `rec16`–`rec18` are green in the default nextest run and each is present
      in `cargo nextest list --locked` (the §7 loop); `rec15_hud_controls` and
      `ui06_recording_hud_route` are green in `swift test`.
- [x] `mcp05_recording_tools_and_consent` is green; the four tool names are exact.
- [x] `U-37`–`U-42` are closed by the `RT77`–`RT80` fixtures and gate tests (privacy fixtures captured
      2026-12-14; B-8 resolved by RD-17); a missing fixture blocks the phase with a `BLOCKING:` line
      naming the dependent rows.
- [x] Consent refusal from a tool-tier peer is green (the `RT75` refusal case).
- [x] The privacy fixtures prove the disposition order, private-browsing markers, redactor rules
      and secure-input payload handling before any recording row flips.
- [x] The 1800 s limit fires once on an injected monotonic clock and finalises with an end reason.
- [x] A second start is refused; an interrupted session is marked interrupted at next start, never
      complete.
- [x] The HUD is floating, non-activating, and always offers Stop and Discard with confirmation.
- [x] No upload, telemetry or network call exists anywhere in the recording path (the §7 scans).
- [x] `PARITY.md` §8 `Rec/**Total**` reads `14 match · 4 fixed · 0 mismatch · 0 unverified`, and §2
      `MCP/recording` remains `match`.
- [x] Coverage is ≥90% line and ≥90% branch with non-zero counts, `src/main.rs` the only exclusion.
- [x] `Gate success` is green on the epic branch; `B-10` remains closed from the plan close-out
      commit (Phase 8) that precedes RE1; no `BLOCKING:` remains.

**Status (2026-12-22): DONE — merged to `main` via PR #29 (squash `b6ffa50`; branch `topic/re8-record-replay` deleted).** All 12 tasks (`RT75`–`RT86`) landed. Verification at merge: 4,276
Rust tests passed, 0 skipped; coverage 92.24% lines (27555/29873) / 91.12% branches (3918/4300), only
`src/main.rs` excluded; 48 fixtures; Swift 200 ShellKit / 22 app tests; CI run `50906671106` green
on `8c1d323` including `Gate success`. `PARITY.md` §8 `Rec/**Total**` reads `14 match · 4 fixed ·
0 mismatch · 0 unverified` (`U-37`–`U-42` closed), and §2 `MCP/recording` stays `match`. `OPEN-7`
is carried from RE7: the `anton-tcc-arm64` `tcc-integration` lane is planned/not present, with
real-permission tests release-blocking per `CI-AND-RELEASE.md` §8, not a merge blocker.
**Superseded (RT163, 2026-12-28):** `OPEN-7`/`O-13` are closed — the lane landed in
`.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2`
(registered and online since 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`); first
green `main` run CI `52227710399` (head `edfed53`).

---

## 12 Open questions & risks

### Open questions

Each is a decision the source tree or the plan set does not settle. The executing agent picks the
option the source behaviour and repo constraints imply, records the choice and evidence in the PR
body, and updates the changed contract in the same PR. An OPEN is never closed by silence.

- **OPEN-1 — Recording module and file placement — recorded disposition: option (a).**
  `cu-core/src/record/` and `cu-service::mcp`, with the `PARITY.md` §8 `target_impl`/module
  path-only rewrite to `cu-core/src/record/`. Corrected premise: `PARITY.md` §2 already uses
  `cu-service::mcp` for the MCP front-end and `PARITY.md` §8 `Rec/hud` already uses the Swift path
  `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudView.swift`; only `PARITY.md`
  §8 writes `cu-core/src/recording/*.rs`. Evidence: `PROJECTPLAN.md` §2.1 names `cu-core::record`
  and `cu-service::mcp`; `DESIGN.md` §3.2 lays out `record/` and `cu-service/src/mcp/`. Owner:
  `tech-lead-recording`. The resolution changes a directory segment, nothing else; frozen test ids
  and row statuses are unaffected.
- **OPEN-2 — `cu-macos` placement for the event tap and AX observer — recorded disposition: one
  `crates/cu-macos/src/record.rs`.** The single file carries the event-tap FFI, the AX-observer
  FFI and the secure-input probe, with the trait implementation documented in its module header;
  recorded in `DESIGN.md` §3.2. Evidence: RD-1 forbids macOS types in `cu-core`;
  `ARCHITECTURE.md` §4.4 names the Observation trait but no recording trait. Owner:
  `tech-lead-recording`.
- **OPEN-3 — How `rec15_hud_controls` is registered — settled, not open: option (a).** The Swift
  HUD test carries the frozen id and runs in `swift test --package-path apps/AntonCU/Packages/ShellKit`
  with `--filter rec15_hud_controls`; `ui06_recording_hud_route` is the route snapshot test and
  keeps the route ids; `PARITY.md` §8's `target_tests` cell names both ShellKit Swift invocations
  (updated in the same PR). Evidence: `PROJECTPLAN.md` §4 `RT85` assigns `tdd-swift-writer`,
  `ARCHITECTURE.md` §4.3 makes the HUD a Swift component, and the Rust nextest profiles cannot
  select a Swift test. Owner: `tech-lead-recording`. The id is not renumbered.
- **OPEN-4 — Settings key for the 1800 s limit — recorded disposition: `recording_limit_s`.**
  Recorded in `DESIGN.md` §6.5 in the same PR; the value stays a setting and the default stays
  1800. Evidence: `ARCHITECTURE.md` §5.3 says `settings.json` holds the "recording limit";
  `DESIGN.md` §6.5 defines `settings.json` with a version field and no key names. Owner:
  `tech-lead-recording`.
- **OPEN-5 — `recording.status` reply and the session-record extension fields — recorded
  disposition: the minimal reply plus `consent_source`.** `recording.status` returns
  `{state: "recording" | "idle", session_id?, started_at_ms?, end_reason?}` and `consent_source`
  is on `session.json` only, recorded in `DESIGN.md` §6.4/§6.5. Evidence: `ARCHITECTURE.md` §4.2
  and `DESIGN.md` §6.4 describe `recording.status` as "live session or idle" and `recording.start`
  as returning "session id and start time"; the HUD needs the start time to run a local timer.
  Owner: `tech-lead-recording`.
- **OPEN-6 — The fail-closed rule when the private-window marker list is empty — recorded
  disposition: suppress and count (fail closed).** An empty/missing marker list suppresses and
  counts the browser event, never records it; a start refusal would make a non-browser recording
  impossible. Evidence: R-64 says a missing marker list "cannot record private content silently";
  `U-40` leaves the list unrecovered. Owner: `tech-lead-security`; recorded in the PR body and
  `DESIGN.md` §6.5.
- **OPEN-7 — Fixture verifier path — settled, not open: `scripts/fixtures-verify.sh`.** `RT07` commits
  that single path, as `PROJECTPLAN.md` §3 Phase 0 Exit and §4 `RT07`, and `PARITY.md` §Capture step 3,
  all write. Evidence: every `scripts/*` file in the repo is a `.sh`. Owner: `tech-lead-recording`. No
  second script is added and no branch on a name is written.

### Blocking

- **B-8 — RESOLVED (RD-17) on 2026-12-14.** The `RecordDisposition` encoding, the 13-rule English-script `Redactor`
  table with its seven replacement tokens, and the secure-input no-text rule are captured in the three
  `fixtures/kimicu-0.7.10/recording/` fixtures. Governs `RT79`, `RT80` and the Phase 8 Exit; if a
  fixture is missing the epic stops at the last completed task and the branch stays green. Never
  resolved by a fallback redactor or an ordinal case map.
- **BLOCKING: U-37 normaliser tuning — exact decision needed: the window/radius/cap values, or a
  target decision to fix values and record the divergence.** Raised by `RT77` if the read-only
  capture fails.
- **BLOCKING: U-38 event-kind literals — exact decision needed: the raw strings for `EventKind`
  beyond `session.started`/`session.ended`, and the other enums.** Raised by `RT78` if the capture
  fails; a guessed raw value forks the JSONL schema.
- **BLOCKING: U-40 filter defaults — exact decision needed: `privateWindowMarkers`,
  `externalBrowserBundleIDs`, `systemExcludedApplications`, `kimiWorkBundleIDs`.** Raised by `RT79`
  if the capture fails.
- **BLOCKING: B-10 doc set and fixtures untracked — exact decision needed: restore the doc set and
  the first fixture set so capture is reproducible from a clean clone.** B-10 is closed before RE1
  by the plan close-out commit (Phase 8); RE8 does not close it. Raised at entry only if the doc set
  or the first fixture set is absent from the working tree.
- **BLOCKING: source-file licence header — exact decision needed: the licence identifier and
  copyright holder for source headers.** Raised at the first `.rs` file if `RT09` left no
  convention; do not invent a licence.

### Risks

| Risk | Mitigation in this epic |
|---|---|
| `PR-1` an unverified row survives the Exit | The Exit requires `0 unverified` in `Rec/**Total**`; B-8 is resolved (RD-17) but a row still cannot flip without its green test |
| `PR-2` a fixture is fabricated or self-asserting | `PARITY.md` §Capture procedure; manifest with SHA-256 and source-side assertion; `scripts/fixtures-verify.sh` offline; golden rows byte-compare |
| `PR-4` recording privacy semantics unrecovered (resolved by RD-17) | The three `RT03` fixtures were captured 2026-12-14; `RT79`/`RT80` pin the rules with tests; `RT102` audits `U-37`–`U-42`; no guess ships |
| `PR-6` the Swift shell grows past presentation | HUD is the only shell change; the `NWListener` scan runs in step 9; the ~3,000-line budget is a design goal tracked in review (not a gate) |
| `PR-7` scope creep into a playback engine or browser bridge | The §7 scans fail on playback/browser symbols; `PARITY.md` §Exclusions cited in every relevant task |
| `PR-10` recording starts without consent or records private/secure content | Service-side consent (`RT75`, D-16); fail-closed marker rule (OPEN-6); secure-input redaction (`RT80`); the §7 scans |
| `PR-13` a green gate with nothing run | Every Rust recording test is asserted present in `cargo nextest list`; `rec15_hud_controls` runs by id in `swift test`; no profile filter, no `#[ignore]` |
| `PR-14` golden-host drift | One adopted golden host (`RD-20`: macOS 27.3 build 26C60 arm64; accepted deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14 deployment floor), hashed manifest, re-capture on OS change (`DESIGN.md` §8.3); the default `macos-15` gate uses the platform seam, `test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, while real-AX conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job (superseded RT163 2026-12-28: the lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed) |
| `PR-15` sizing optimism | One writer, ≤5 acceptance criteria per task, one trace pointer; a new seam takes a letter suffix rather than a widened task |
| The recorder loses the AX grant and `rec01`/`rec02` go red on a host rebuild | `rec01`/`rec02` inject the tap/AX seams and a mock clock, so they are grant-free default integration tests and do not depend on the host's TCC grant; real-AX conformance remains ENTRY on the planned `tcc-integration` lane on `anton-tcc-arm64` (superseded RT163 2026-12-28: the lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed), and a lost grant is reported, never `#[ignore]`d |
