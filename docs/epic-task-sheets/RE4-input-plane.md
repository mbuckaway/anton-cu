# RE4 — Input plane (Phase 4) — task sheet

| Field | Value |
|---|---|
| Epic | `RE4` — Input plane |
| Phase(s) | Phase 4 (`docs/PROJECTPLAN.md` §3) |
| Milestone | `M4` (`docs/PROJECTPLAN.md` §7.1) |
| Size | XL — 15 tasks (RT35–RT47 + RT35A + RT47A), roughly one writer-day each |
| Owner role(s) | `tech-lead-input` (phase owner); `tech-lead-platform` (SkyLight/FFI/TCC); `tech-lead-core` (preflight and result contract); `tech-lead-security` (input-safety review) |
| Status | DONE — merged to `main` via PR #21; branch `topic/re4-input-plane` deleted (15/15 tasks: RT35–RT47 + RT35A + RT47A; 26/26 gate tests present — 23 `in::` + 3 `res::`; 3 static epic fixtures authored + 6 runtime fixtures captured 2026-12-18 — `input/click-delivery.json` (U-29), `input/key-batch-timing.json` (U-30), `input/set-value-electron.json` (U-31, captured against Tabby — Electron 43.7.0, bundle `org.tabby`, pid 1276, Settings → Config file `AXTextArea` index 94, value `"anton-conformance"`, editor closed without saving; reply `ok:true`, `verified:true`, `used_backend:"background_menu_paste"`, `foreground_changed:false`), `input/paste-delivery.json` (U-32), `input/drag-synthetic.json` (U-33), `input/activate-window-effect.json` (U-35); 44 fixtures in the manifest; the six runtime-fixture-gated gate tests landed 2026-12-18: `in04`/`in07`/`in14`/`in19` read `match` (U-29/U-30/U-32/U-35 closed), no open `BLOCKING:`; U-35 wire reply carried no `effect` key (`used_backend:"foreground_targeted"`, `verified:true`, `foreground_changed:false`) and the 19-byte `content_mismatch\0\0\0` literal was not observed; U-15/U-36/U-50 closed; 1900 tests passed; `in10`/`in16` remain residual `unverified` (U-31/U-33: production macOS seams return `Unavailable`; fixture and gate test present)) (2026-12-18) |
| Post-merge remediation (2026-12-18) | Phase-4 delivery seams implemented from decompiled helper bodies; `docs/PARITY.md`/RT47A corrections landed; gate tests hardened; `input/paste-refusals.json` fixture added; library `.expect` removed. |
| Topic branch | `topic/re4-input-plane` |
| Plan refs | `docs/PROJECTPLAN.md` §1.2, §2.1, §2.2, §3 Phase 4, §4 RE4 (RT35–RT47, RT35A, RT47A), §5.1–§5.3, §5.7, §5.8, §6, §7.1, §7.3 · `docs/ARCHITECTURE.md` §1.1 (RD-5, RD-6, RD-11, RD-13, RD-20, RD-21, RD-22), §4.1–§4.4, §5.1–§5.2, §6 Flow 3, §7 · `docs/DESIGN.md` §2.2–§2.3, §3.1–§3.5, §5.1–§5.4, §6.3–§6.7, §7, §8.1–§8.3, §11 · `docs/PARITY.md` Oracle pin, Fidelity classes, §4, §7, §Divergences, §Unverified register, §Capture and promotion · `docs/CI-AND-RELEASE.md` §1–§4, §9, §11 · `docs/source-inventory.md` §Input plane (363–426) · `docs/spikes/06-input-injection.md` |

**Supersession note (2026-12-24):** RE10 `RT101` closed `U-31`/`U-33`/`U-51`/`U-52`/`U-53` as
`fixed` under RD-29…RD-33 / D-32…D-36 (the five production input seams are wired to the
fixture-pinned target contracts); `docs/PARITY.md` §7 reads 18 `match` · 6 `fixed` · 0 `mismatch` ·
0 `unverified`. The 2026-12-18 status and limitation text below is the historical merge snapshot.

**Shared defaults carried by this sheet and its paired prompt.** Strict TDD, tests first, one
`tdd-rust-writer` per task (PR fixes by `pr-fix-rust-writer`). Coverage is ≥90% line **and** ≥90%
branch for Rust, with non-zero raw counts, never excluded, lowered, skipped or made vacuous; the only
exclusion is `src/main.rs`. The oracle is the pinned source tree — binary SHA-256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, repo pin
`f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` — never `main`. Fixtures are captured from that pin,
committed under `fixtures/kimicu-0.7.10/input/` (plus `fixtures/kimicu-0.7.10/result/okresult-fieldset.json`
for RT35A), hashed in `fixtures/kimicu-0.7.10/manifest.json`, and compared with snapshots or exact
assertions. Toolchain: edition 2024, `rustc 1.100.0`, MSRV from
`[workspace.package] rust-version`, branch coverage on dated `nightly-2026-12-01`. Panics:
`#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic` in library
code. Dependencies: library first, exact pins, promoted on first use. Branch
`topic/re4-input-plane`, one PR per epic, squash-merge, delete the branch, required context
`Gate success`. Deferral is not a status: `BLOCKING:` instead. A scope change updates the plan and
the design decision list in the same PR.

---

## 1 Objective & outcome

**Outcome.** An agent can act on the desktop safely: a bound `click` and a bound `type_text` drive a
synthetic app, the effect is verified by readback, an unverifiable delivery reports `unverifiable` and
is not retried, and a static scan finds no `CGEventPost(`, no IOHID symbol and no cursor warp in the
workspace. The ten input tools — `click`, `type_text`, `press_key`, `scroll`, `set_value`,
`select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths` — behave as the pinned
source does, and the editor-write ladder, context-menu recovery and burst context are in place.

**Exact modules this epic owns.**

| Crate / area | Path | Owns |
|---|---|---|
| `cu-core::input` | `crates/cu-core/src/input/mod.rs` | `Cancellation`, `StopReason`, `LoopContext`, the shared cancellation/deadline poll and the module tree |
| `cu-core::input` | `crates/cu-core/src/input/preflight.rs` | `bad args` collapse, AX/permission gate, `PermissionRecovery`, `prepareExplicitActionWindow`, `isReplay` |
| `cu-core::input` | `crates/cu-core/src/input/pending_writes.rs` | editor-write decision ladder, scope, continuation rule |
| `cu-core::input` | `crates/cu-core/src/input/click.rs`, `type_text.rs`, `press_key.rs`, `scroll.rs`, `set_value.rs`, `select_text.rs`, `secondary_action.rs`, `paste.rs`, `drag.rs` | per-tool routing, verification and results |
| `cu-core::input` | `crates/cu-core/src/input/drag_paths.rs` | `drag_paths` preflight, cursor guard, non-rollback stroke batch and the bespoke `Result` envelope (moved to the input module) |
| `cu-core::input` | `crates/cu-core/src/input/context_menu.rs`, `burst.rs`, `verify.rs` | menu recovery state machine, burst ladder, unverifiable/verification outcomes |
| `cu-core::result` | `crates/cu-core/src/result.rs` | `OkResult` (RT35A), `PermissionRecovery` |
| `cu-core::error` | `crates/cu-core/src/error.rs` | `ToolFailure`, `ObservedErrorCode`, `ERROR_BAD_ARGS`/`ERROR_PERMISSION_DENIED` |
| `cu-core::config` | `crates/cu-core/src/config.rs` | the single environment-read seam `env_value` (shared config helper, clippy `disallowed-methods`) |
| `cu-core::platform` | `crates/cu-core/src/platform.rs` | `InputEvent` widening and the `EventBoundary` trait (`post_to_pid`, `post_to_pid_skylight`, `post_global` refusal, `post_event_to_pid`) |
| `cu-macos::input` | `crates/cu-macos/src/input/mod.rs`, `post.rs` | `CGEventPostToPid` delivery and event construction |
| `cu-macos::input` | `crates/cu-macos/src/input/click_deliver.rs`, `key_batch.rs`, `paste_deliver.rs`, `drag_deliver.rs`, `drag_paths_deliver.rs`, `type_text.rs`, `scroll.rs`, `set_value.rs`, `select_text.rs`, `secondary_action.rs` | delivery helpers whose bodies the source did not expose |
| `cu-macos::input` | `crates/cu-macos/src/input/signed_keyboard.rs` | optional signed-keyboard path and typed degradation |
| `cu-macos` | `crates/cu-macos/src/skylight.rs` | `dlopen`/`dlsym` bundle, 9 named symbols of the 27-symbol contract (11 names unresolved, per Gap 42; `SYMBOL_CONTRACT_SIZE=27`, `UNRESOLVED_SYMBOL_COUNT=11`), availability gate |
| `cu-macos` | `crates/cu-macos/src/ctxmenu.rs` | annotated-session listen-only tap |
| `cu-service` | `crates/cu-service/src/handlers/` | registration of the ten input handlers on the RT14 dispatcher entry |
| Fixtures | `fixtures/kimicu-0.7.10/input/*.json`, `fixtures/kimicu-0.7.10/result/okresult-fieldset.json` | 9 epic-owned fixture files: 3 static authored (`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`) + 6 runtime captured 2026-12-18 (`input/{click-delivery,key-batch-timing,set-value-electron,paste-delivery,drag-synthetic,activate-window-effect}.json`; U-31 `input/set-value-electron.json` captured against Tabby — Electron 43.7.0, Settings → Config file `AXTextArea` index 94, value `"anton-conformance"`, reply `ok:true`, `verified:true`, `used_backend:"background_menu_paste"`, `foreground_changed:false`), 44 total in the manifest (including the remediation `input/paste-refusals.json` consumed by `in13`); the six runtime gate tests landed 2026-12-18: `in04`/`in07`/`in14`/`in19` read `match` (production macOS seams are `Unavailable` for `in10`/`in16`, which remain residual `unverified`; fixtures and gate tests present); see §3/§11 |
| CI | `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 | the fixed `tcc-integration` selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` = 17 grant-dependent rows, all 17 present; **no `ci.yml` edit / no job** (still not a job in `ci.yml` today — O-13; superseded RT163 2026-12-28: the `tcc-integration` lane landed in `ci.yml` via PR #39, squash `edfed53`, on self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13` closed) |
| Parity | `docs/PARITY.md` §7 Input semantics + §4 `res01`/`res02`/`res06` | the 23 `in::` rows this epic owns (all 23 present) plus the 3 `res::` tests; §7 reads 21 match + 1 fixed + 0 mismatch + 2 unverified (`in10`/`in16` residual `unverified` with fixtures and gate tests present; production macOS seams `Unavailable`), `res01` flipped to `match`, `res02` target corrected, `res06` test landed |

**Requirement coverage (from `docs/PROJECTPLAN.md` §5.7).** Every active requirement this epic
decomposes, in ascending id order; each is defined once in `docs/REQUIREMENTS.md`.

| R-id | Task(s) | Requirement (short) |
|---|---|---|
| `R-08` | RT35, RT46 (with RT97) | no silent degradation to a less-safe path; input never falls back to a global post |
| `R-39` | RT47 | burst-context decision order, TTL and invalidation |
| `R-50` | RT35 | pid-scoped input; runtime-loaded SkyLight; optional signed keyboard |
| `R-51` | RT36 | shared preflight, permission recovery, editor-write ladder |
| `R-52` | RT37 | `click` channel validation, routing order, verification |
| `R-53` | RT38 | `type_text` verify ladder and failure behaviour |
| `R-54` | RT39 | `press_key` tokenisation, routing and verified Select All |
| `R-55` | RT40 | `scroll` park/unpark and pinned errors |
| `R-56` | RT41 | `set_value` paths and readback |
| `R-57` | RT42 | `select_text` and `perform_secondary_action` |
| `R-58` | RT43 | `paste` format, precedence and depth-64 renderer preparation |
| `R-59` | RT44, RT45 | `drag` title-bar gate and `drag_paths` cursor guard |
| `R-110` | RT35 (with RT09, RT18, RT29) | the six core traits; no platform type in `cu-core` |

**Explicit non-goals.**

- `debug_tap` — `cu-core/src/input/debug_tap.rs` and the release-gated port belong to RT97 (RE10);
  `in18` is `fixed` (D-22/RD-19) and U-34 is retired. Do not create that module, fixture or feature
  here.
- `activate_window` activation logic — owned by RT25 (RE2). The `in19_activate_effect_literal` /
  U-35 row is folded into RE4 `RT47A` (the minimal `effect` and `verified` slots, the runtime wire probe and the
  `docs/PARITY.md` path-cell fix); RE4 does not rewrite activation.
- Tool schemas and the alias map — `crates/cu-core/src/tools/*.rs` and `sch01`–`sch25` are RT17
  (RE2). RE4 consumes the `Args` types and never redefines them.
- `res07`/U-18 — a result-envelope row (matrix 4), not owned here. The `OkResult` field set
  (`res01`, U-15) and the `res02` semantics are owned here by `RT35A`: create `OkResult` from the
  captured `result/okresult-fieldset.json` and land the `res01`/`res02` gate tests; do not invent
  a second result type.
- Observation, snapshot store, page lease, screenshots and attachments — RE2 and RE3. RE4 calls
  the binding refusal from RT23 and the capture/attachment path from RT29–RT33.
- UDS dispatch, admission, deadline, cancellation, menu-owner and MCP work — RT48–RT58 (RE5).
  RE4 handlers are registered on the RT14 entry and obey the RT48/RT49 gate; they do not change it.
- The Swift shell (RE6), recording (RE8), packaging and release (RE9).
- Any global event post, IOHID use, cursor warp, TCP listener or new workflow/job. These are
  architecture-level prohibitions, not options (RD-6, RD-7).

**Addendum.** Two letter-suffixed tasks are folded into RE4 (owner-approved): `RT35A` — create
`cu-core::result::OkResult` from the captured `result/okresult-fieldset.json`, land
`res01_okresult_field_set` and `res02_result_semantics`, and close `U-15`; `RT47A` — add the minimal
`activate_window::Result.effect` and `verified` slots, correct the `docs/PARITY.md` `in19` path cells, and capture
the runtime golden-host wire probe: the fixture `input/activate-window-effect.json` was captured
2026-12-18 (the wire reply carried no `effect` key; `ok:true`, `verified:true`,
`used_backend:"foreground_targeted"`, `foreground_changed:false`), gate test `in19_activate_effect_literal`
landed 2026-12-18, and `in19`/`U-35` are `match`/closed. No existing id is renumbered or aliased.

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE4 is service-side and implements none of the shell, but two of the ten frozen UI build-contract
documents fix the boundary the input plane must respect and the states its results feed. Cite them in
the PR body; do not restate them.

| Document | What it governs for RE4 |
|---|---|
| `docs/ui/UI-DATA-MAP.md` | Which service message feeds each control and how a typed `error_code` becomes user-facing copy (§6); §7 fixes the shell/service boundary — the shell carries no `AXUIElement`, `AXIsProcessTrusted`, `CGEventPost`, `CGDirectDisplay`, `SCStream` or `NSXPCConnection` — which pid-scoped input must never cross. |
| `docs/ui/UI-BEHAVIOUR.md` | Focus order, key equivalents, VoiceOver labels and announcements, and pointer/drag rules; §4 fixes the no-global-chord/no-event-tap rule and §7 fixes the two draggable surfaces and the "no right-click menu" rule that the input plane must not contradict. |

RE11 owns this block and its enforcement: `RT117` writes the relevance-scoped blocks; RE11 verifies
these references by review; there is no automated docs gate (removed 2026-12-21).
The document set and the change process are `docs/PROJECTPLAN.md` §2.3; do not add, rename or remove
a document here.

Entry criteria — all must be true before RT35 starts.

1. **Phase 0 record.** `docs/spikes/06-input-injection.md` exists with status `PASS` for
   `CGEventPostToPid` linkability and `ENTRY: RE4` for live pid-scoped posting. If the record is
   missing or records `FAIL`, stop with `BLOCKING:`; do not fabricate a pass and do not re-run a probe
   into a claimed result.
2. **Phase 2 Exit (RE2).** All of RE2 (RT17–RT28) is merged. The contracts RE4 consumes are RT17
   (catalog/schemas/aliases), RT21–RT23 (snapshot store, page lease, binding refusal), RT25
   (`activate_window`; `in19` is folded into RE4 `RT47A`) and RT26–RT27 (observation tools). The
   `crates/cu-core/src/result.rs` definition site and the six core traits (RT09) exist; `OkResult`
   is created by `RT35A` from the captured fixture (no second result type).
3. **Phase 3 Exit (RE3).** RT29–RT34 are merged, including the capture path and the five-key
   attachment with the RD-12 `sha256`. Input verification reads back through this path.
4. **Golden host (RD-20, RD-21, RD-22).** The RD-20 adopted macOS 27.3 (build 26C60) arm64 host
   is the golden host, with the recorded accepted deviations from the macOS 14 recipe (macOS
   27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app
   provisioning were not accepted and remain host-preparation/RT06 items;
   `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`); macOS 14 remains the
   deployment floor. On macOS 27.3 the Accessibility app-control grant is made under Privacy &
   Security → System & App Protection Override via `+` → **Choose App** for the signed Anton-CU app
   (per-app scoping; **Bypass System Protections** is never instructed, requested, required or
   relied on — RD-21, RD-22); below macOS 27.3 the guide opens the legacy Accessibility pane. The
   grant follows a LaunchServices-launched signed bundle, and a shell child is attributed to its
   responsible process, not its own bundle. Input Monitoring remains advisory, not core, and its
   state is recorded. The grant procedure is `docs/runbooks/permissions-and-tcc.md` §1, §1a and
   §3–§4; no `TCC.db` access, no `tccutil` grant path and no `sudo` (`docs/runbooks/permissions-and-tcc.md` §7).
5. **Fixture-or-unverified entry rule.** `docs/PROJECTPLAN.md` §3 Phase 4 Entry names the input
   delivery fixtures as `RT34`, `RT36`, `RT44`. Of those, only RT44 owns an input delivery fixture
   (`input/drag-synthetic.json`, U-33); RT34 is the preview frame store and RT36 is preflight. Read
   the Entry as: every fixture-gated input row this epic consumes — U-29, U-30, U-31, U-32, U-33,
   U-35, U-36, U-50 — and the RT35A result row U-15 are either committed (fixtures under
   `fixtures/kimicu-0.7.10/input/` or `fixtures/kimicu-0.7.10/result/okresult-fieldset.json`) or
   explicitly recorded `unverified` with its named fixture and a blocking note. Do not invent a
   fixture to satisfy RT34 or RT36.
6. **Pins.** `rustc 1.100.0`, edition 2024, the MSRV recorded in the root `Cargo.toml`, and
   `nightly-2026-12-01` with `llvm-tools-preview`. `cargo nextest`, `cargo llvm-cov`, `cargo deny`,
   `cargo machete` and `cargo hack` are installed at the versions pinned by RE1. `scripts/fixtures-verify.sh`
   exists from RT07 and passes on a clean checkout. `docs/PARITY.md` §7 (all 24 rows) and the
   `RFR-9` register entry are readable and unchanged at the pin.
7. **A green shared gate on the Phase 3 commit.** The full `docs/CI-AND-RELEASE.md` §9 gate passes: lint,
   tests/coverage, supply chain, MSRV, the Swift build/test/format/lint (the ~3,000-line Swift budget is a design goal tracked in review, not a gate), and the UI
   registry. App assembly/signing runs only in release.yml build-sign (RE9); the
   merge gate does not call release-macos.sh.
8. **Scope guards.** No `debug_tap`; no `activate_window` rewrite; no schema edits; no result-type
   edits; no dispatcher-gate edits; no shell, recording, release or workflow work; no fixture authored
   for a row this epic does not own.

**Rows this epic does not close.** `in18_debug_tap_availability` / U-34 is `fixed` by D-22/RD-19
and U-34 is retired; RT97 (RE10) implements the release-gated tap, so RE4 does not create the
`debug-tap` module or fixture. `in19_activate_effect_literal` / U-35 is folded into RE4 `RT47A`
(not RT25): RT47A adds the minimal `effect` and `verified` slots, corrects the `docs/PARITY.md` path cells and
captured the runtime golden-host wire probe on 2026-12-18 (the reply carried no `effect` key:
`ok:true`, `verified:true`, `used_backend:"foreground_targeted"`, `foreground_changed:false`; the
19-byte `content_mismatch` literal was not observed); `in19` landed 2026-12-18 and reads `match`,
`U-35` is closed, and no fixture was invented (no `BLOCKING:` remains).

---

## 3 Task breakdown

Format: `Build` (what exists at Green), `Dev-steps` (Red → Green → Refactor → validate),
`Acceptance` (the plan's means of proof), `RFR-trace`, `Agent`. All fifteen tasks are `[PORT]`
(including `RT35A` and `RT47A`).
An `inNN` selector is the matrix 7 gate test (`-P integration|functional|unit: in::inNN_<name>`); an
`schNN` selector is the RT17 schema test (`-P unit: schema::schNN_<name>`, `docs/PARITY.md` matrix 3);
`res01`/`res02`/`res06` are matrix 4 gate tests (`-P unit: res::res01…`/`res02…`,
`-P functional: res::res06…`).

### RT35 — Input substrate [PORT]

- **Build.** `crates/cu-macos/src/input/post.rs`: construct, field-set and post events with
  `CGEventPostToPid(pid, event)` — pid first, per `docs/spikes/06-input-injection.md` — and no other
  posting symbol. `crates/cu-macos/src/skylight.rs`: `dlopen`/`dlsym` of the SkyLight module, 9
  named symbols of the 27-symbol contract resolved lazily through one cached NULL-checked bundle
  (11 names unresolved, per Gap 42; `SYMBOL_CONTRACT_SIZE=27`, `UNRESOLVED_SYMBOL_COUNT=11`), the `canReleaseTemporaryKeyFocus`
  (`0x100438948`) / `isAvailable` (`0x100438964`) gate, the seven wrappers and the seven SPI names
  recorded in `docs/source-inventory.md:374`, and a typed `missing_symbol` failure. The optional
  signed-keyboard path in a module under `crates/cu-macos/src/input/`: sign → setter → poster, typed
  degradation when any piece is missing. `.github/workflows/ci.yml`: **no edit** — record the fixed
  `tcc-integration` selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17 grant-dependent rows;
  `in18` excluded — RT08's availability-gate test at `crates/cu-core/tests/integration/in.rs:67`;
  RT97/RE10 is only the tap body) in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11; the lane is not a job
  in `ci.yml` today (O-13). **Superseded (RT163, 2026-12-28):** the `tcc-integration` lane landed in
  `.github/workflows/ci.yml` via PR #39 (squash `edfed53`) on the self-hosted runner
  `markmacmini-2` (registered and online since 2026-12-27); first green `main` run CI `52227710399`
  (head `edfed53`); `O-13` and `OPEN-7` are closed.
- **Dev-steps.**
  1. **Red.** Record the `ENTRY: RE4` proof first: post one harmless event to a synthetic app's pid,
     observe it, then record the refused no-grant case; commit the transcript beside the spike. Write
     `in01_post_to_pid_only`: a spy at the FFI boundary asserts exactly one post call, to the target
     pid, and zero calls to any global post. Prove it fails.
  2. **Green.** Implement the post path, the SkyLight bundle, the signed-keyboard path and the typed
     missing-symbol failure.
  3. **Refactor.** Remove duplicated symbol lookups; keep one lazy cache; keep every FFI call in the
     `ffi`/`sys` module under `#[expect(unsafe_code, reason = "…")]` with one `// SAFETY:` per
     operation.
  4. **Validate.** Run the task selector, the static scan, and the full gate.
- **Acceptance.**
  - `in01_post_to_pid_only` is red first and green.
  - A static test finds no `CGEventPost(`, no IOHID symbol and no `CGWarpMouseCursorPosition` in the
    workspace; the only post is `CGEventPostToPid`.
  - A missing SkyLight symbol returns a typed failure and never a global post.
  - The cursor never moves in the integration trace.
  - The `ENTRY: RE4` proof is recorded: a harmless pid-scoped post observed by a synthetic app, and
    the no-grant refusal recorded as-is.
- **RFR-trace.** `RFR-9` (`docs/PARITY.md` §RFR register; matrix 7, row `in01`).
- **Agent.** `tdd-rust-writer` (`.rs`); the matching `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11
  selector record is a status-only doc edit by the epic owner; no `ci.yml` edit and no job.
  Superseded RT163 2026-12-28: the `tcc-integration` lane landed in `.github/workflows/ci.yml` via
  PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`; first green `main` run CI
  `52227710399` (head `edfed53`); `O-13`/`OPEN-7` closed.

### RT35A — `OkResult` result type [PORT]

- **Build.** `crates/cu-core/src/result.rs`: `OkResult` with the 18 coding keys captured in
  `fixtures/kimicu-0.7.10/result/okresult-fieldset.json` (323 B / 0x143: `error_code`, `recovery`,
  `ax_error` singular, `ok`, `error`, `editor_write_diagnosis`, `selected_text`, `occluded`,
  `verified`, `verification_required`, `effect`, `message`, `used_backend`, `foreground_changed`,
  `user_intervened`, `window_id` `Int64?`, `window_ready`, `reused_existing`); nil optionals are
  omitted from JSON.
- **Dev-steps.**
  1. **Red.** Capture `result/okresult-fieldset.json` from the pinned 0.7.10 binary with a
     source-side assertion and a manifest hash; write `res01_okresult_field_set` and
     `res02_result_semantics` and prove them failing.
  2. **Green.** Implement `OkResult` with the captured keys and serde nil omission; keep
     `PermissionRecovery` at the same definition site.
  3. **Refactor.** One result type; no separate `Outcome` projection type.
  4. **Validate.** `res01`/`res02` selectors plus the full gate.
- **Acceptance.**
  - `res::res01_okresult_field_set` and `res::res02_result_semantics` are red first and green.
  - The field set matches the fixture (18 keys, `ax_error` singular, no `value` field, nil
    optionals omitted).
  - `docs/PARITY.md` §4 `res01` flips `unverified` → `match` and `res02`'s target is
    `cu-core/src/result.rs::OkResult`; `U-15` is closed.
- **RFR-trace.** `RFR-9` (`docs/PARITY.md` §RFR register; matrix 4, rows `res01`, `res02`).
- **Agent.** `tdd-rust-writer`.

### RT36 — Input preflight [PORT]

- **Build.** `crates/cu-core/src/input/preflight.rs`: decode-failure collapse to
  `{ok:false,error:"bad args"}` with no decoder text; the AX/permission gate returning
  `Result<pid, ToolFailure>` with `PermissionRecovery {permission, entrypoint, retry_after}`;
  `prepareExplicitActionWindow` returning a `ToolFailure` that every caller returns verbatim.
  `crates/cu-core/src/input/pending_writes.rs`: scope `{pid, launchDate, window?}`, decision tags 0
  blocked / 1 acknowledged / 2 acknowledgedTransformation / 3 acknowledgedUnverified / 4 allow,
  continuation requiring an `edit` with `format == "text"`, and `isReplay` with the `clear` asymmetry.
  `crates/cu-core/src/error.rs`: `ToolFailure` and `PermissionRecovery` on the existing error module.
- **Dev-steps.**
  1. **Red.** Write `in02_decode_and_gate` and `in20_pending_editor_ladder`; prove both fail.
  2. **Green.** Implement the decode collapse, the gate, `prepareExplicitActionWindow` and the
     ladder; expose one entry used by every editor write.
  3. **Refactor.** One preflight function; no per-tool copy of the gate.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `in02_decode_and_gate` and `in20_pending_editor_ladder` are red first and green.
  - A relaunched app starts clean (launch date is part of scope equality).
  - Continuation requires an `edit` with `format == "text"`.
  - Every caller returns the preflight failure verbatim.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in02`, `in20`).
- **Agent.** `tdd-rust-writer`.

### RT37 — `click` [PORT]

- **Build.** `crates/cu-core/src/input/click.rs::route`: `channel` validated against
  `auto`/`skylight`/`public` before any input; explicit channel bypasses menu/AX/anchor/burst; auto
  order is release public click → menu command (short-circuit) → drop cached AX element → indexed AX
  press unless `webTextFocus` → anchor → burst validate → delivery; diagnostics joined by the pinned
  separator; title drift warns without changing `ok`. `crates/cu-macos/src/input/click_deliver.rs`:
  the delivery helper. `crates/cu-core/src/input/verify.rs`: the shared
  `ok:true, verified:false, effect:"unverifiable"` outcome and the no-auto-repeat rule.
- **Dev-steps.**
  1. **Red.** `sch08_click` is already green from RT17 — keep it green; write
     `in03_click_routing_order` and `in24_no_auto_repeat` and prove them failing. Capture
     `input/click-delivery.json` (U-29) from the pin with a source-side assertion; the fixture was
     captured 2026-12-18 and `in04_click_delivery_timing` landed in the gate the same day.
  2. **Green.** Implement the channel gate, the route order, delivery, verification and the
     no-retry rule; consume the RT17 `Args` type unchanged.
  3. **Refactor.** Keep route stages individually testable; no branch duplicated between core and
     platform.
  4. **Validate.** Task selectors, the 41-byte error assertion and the full gate.
- **Acceptance.**
  - `sch08_click` stays green from RT17; `in03_click_routing_order` and `in24_no_auto_repeat` are red
    first and green.
  - The 41-byte channel error is exact: `channel must be auto, skylight, or public`.
  - An unconfirmed effect is `ok:true`, `verified:false`, `effect:"unverifiable"` and is not retried
    (`in24_no_auto_repeat`).
  - Delivery timing is fixture-gated by `input/click-delivery.json` (U-29): `count` pairs with
    `click_state` 1..=`count`, hover delay before the first down, hold delay between click pairs;
    the reply carries `ok:true`, `verified:false`,
    `verification_required:"accessibility_or_screenshot"`, `effect:"unverifiable"`,
    `used_backend:"background_targeted"` and `window_id` when supplied. The fixture was captured
    2026-12-18 and gate test `in04_click_delivery_timing` landed 2026-12-18; `in04` reads `match`
    and `U-29` is closed.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in03`, `in04`, `in24`; U-29).
- **Agent.** `tdd-rust-writer`.

### RT38 — `type_text` [PORT]

- **Build.** `crates/cu-core/src/input/type_text.rs`: pre-read value/selection/role; adaptive write;
  verify raw → normalised → placeholder-prefix-stripped; for renderer/non-`AXTextArea` targets one AX
  redelivery, a 1.2 s sleep and a re-read; set `verified`, `verification_required:"screenshot"`,
  `used_backend ∈ {ax_insert, screenshot}` and `editor_write_diagnosis`. Platform write and AX readback
  use `crates/cu-macos/src/input/` and `crates/cu-macos/src/ax.rs`.
- **Dev-steps.**
  1. **Red.** `sch09_type_text` is already green from RT17 — keep it green; write
     `in05_type_verify_ladder` and prove it failing.
  2. **Green.** Implement the pre-read, the write, the three-stage verify, the redelivery and the
     result fields.
  3. **Refactor.** The verify ladder is one function shared with `set_value` where the source shares
     it; do not create a second normaliser.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch09_type_text` stays green from RT17; `in05_type_verify_ladder` is red first and green.
  - Failure never clears the field and never raises the app.
  - A coordinate input that cannot verify adoption skips auto-submit.
- **RFR-trace.** `RFR-9` (matrix 7, row `in05`).
- **Agent.** `tdd-rust-writer`.

### RT39 — `press_key` [PORT]

- **Build.** `crates/cu-core/src/input/press_key.rs`: tokenise on Unicode whitespace; route single
  vs batch by token count; spell the space key `space`; single path captures the open-panel baseline;
  batch preserves order with dispatch timestamps; menu-command shortcuts are pressed as menu items;
  `ctrl+a` uses verified Select All on a focused text target; background is the default and
  `activate:true` is the only raise path. `crates/cu-macos/src/input/key_batch.rs`: batch delivery.
- **Dev-steps.**
  1. **Red.** `sch10_press_key` is already green from RT17 — keep it green; write
     `in06_key_tokenisation_and_routing` and prove it failing. Capture `input/key-batch-timing.json`
     (U-30) and hash it; the fixture was captured 2026-12-18 and `in07_key_batch_timing` landed in
     the gate the same day.
  2. **Green.** Implement tokenisation, routing, the baseline, the batch loop and the shortcut paths.
  3. **Refactor.** Keep tokenisation pure and table-tested; delivery stays in the platform module.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch10_press_key` stays green from RT17; `in06_key_tokenisation_and_routing` is red first and
    green.
  - Background is the default and `activate:true` is the only raise path.
  - The inter-key timing fixture (`input/key-batch-timing.json`, U-30) pins `KEY_HOLD=100 ms`
    (down→up) and `INTER_KEY_GAP=70 ms`; the pure batch result is `ok:true`, `verified:false`,
    `verification_required:"screenshot"` with message `delivered N keys in order: <tokens>` and no
    `effect` or `used_backend` key. The fixture was captured 2026-12-18 and gate test
    `in07_key_batch_timing` landed 2026-12-18; `in07` reads `match` and `U-30` is closed.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in06`, `in07`; U-30).
- **Agent.** `tdd-rust-writer`.

### RT40 — `scroll` [PORT]

- **Build.** `crates/cu-core/src/input/scroll.rs`: the `< 0.002` visible-fraction occlusion test; the
  park path (focus the indexed element via `AXFocused`, or resolve the screenshot point to a text
  element; acquire focus without raise; sleep 0.8 s; scroll; release the focus lease; unpark even on
  throw); the pinned worker errors.
- **Dev-steps.**
  1. **Red.** `sch11_scroll` is already green from RT17 — keep it green; write
     `in08_scroll_park_and_thresholds` and prove it failing.
  2. **Green.** Implement the threshold, the park/unpark path with error-safe release, and the exact
     worker errors.
  3. **Refactor.** Make the park a guard object whose `Drop` unparks; test the early-error path.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch11_scroll` stays green from RT17; `in08_scroll_park_and_thresholds` is red first and green.
  - Unpark runs on the error path.
  - `scroll needs {index} or {x,y}` is exact.
- **RFR-trace.** `RFR-9` (matrix 7, row `in08`).
- **Agent.** `tdd-rust-writer`.

### RT41 — `set_value` [PORT]

- **Build.** `crates/cu-core/src/input/set_value.rs`: native-sheet fast path; CEF roles
  `{AXTextArea, AXTextField}` re-dispatched as `type_text`; staged Electron replacement (the
  `electron` submodule); non-Electron focus-click then `AXValue`; the 2.0 s / 0.1 s readback with the
  exact mismatch text.
- **Dev-steps.**
  1. **Red.** `sch12_set_value` is already green from RT17 — keep it green; write
     `in09_set_value_readback` and prove it failing. Capture `input/set-value-electron.json` (U-31)
     and hash it — it was captured 2026-12-18 against Tabby (Electron 43.7.0, bundle `org.tabby`,
     pid 1276, Settings → Config file `AXTextArea` index 94, value `"anton-conformance"`, editor
     closed without saving); `in10_set_value_electron_path` landed 2026-12-18.
  2. **Green.** Implement the four paths and the readback loop; report a mismatch, never retry it.
  3. **Refactor.** One readback helper; the Electron order is data, not a second code path.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch12_set_value` stays green from RT17; `in09_set_value_readback` is red first and green.
  - The Electron order is fixture-gated (`input/set-value-electron.json`, U-31); the fixture was
    captured 2026-12-18 against Tabby (Electron 43.7.0, bundle `org.tabby`, pid 1276, Settings →
    Config file `AXTextArea` index 94, value `"anton-conformance"`, editor closed without saving):
    the staged default path is Clear→Type and reports `ok:true`, `verified:true`,
    `used_backend:"background_menu_paste"`, `foreground_changed:false`; the legacy path when
    `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0` is FocusClick→AxValueWrite (`used_backend:"ax_value"`).
    Gate test `in10_set_value_electron_path` landed 2026-12-18; `in10` remains residual
    `unverified` (`U-31`) because the production `MacSetValueHost::system` electron callbacks
    return `PlatformError::Unavailable` (fixture and gate test present; owner: RE4 follow-up /
    RE10 parity audit).
  - A mismatch is reported, never blindly retried; the text is
    `AXValue write did not verify exact value; observed "<normalized>"`.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in09`, `in10`; U-31).
- **Agent.** `tdd-rust-writer`.

### RT42 — AX element actions [PORT]

- **Build.** `crates/cu-core/src/input/select_text.rs`: cached index required; `text` wins over
  range; range requires `start` + `length` and sets `AXSelectedTextRange`; success is `{ok:true}` and
  the selected string is discarded; `snapshot_id` is decoded but never read.
  `crates/cu-core/src/input/secondary_action.rs`: three-pass action match (exact raw → display name →
  canonical raw); menu-bar/no-context targets go semantic; context-menu targets pass the native-sheet
  guard and same-window ownership, then arm the RT46 recovery; menu verification polls 5 × 0.08 s
  (~400 ms), else `AXShowMenu delivered once; menu not observed — re-observe before continuing` with
  `unverifiable`.
- **Dev-steps.**
  1. **Red.** `sch13`/`sch14` are already green from RT17 — keep them green; write
     `in11_select_text_semantics` and `in12_secondary_action_menu` and prove them failing.
  2. **Green.** Implement both tools and the menu-observation window; hand the recovery arm to RT46's
     interface.
  3. **Refactor.** One action-match function; no duplicated native-sheet guard.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch13_perform_secondary_action` and `sch14_select_text` stay green from RT17;
    `in11_select_text_semantics` and `in12_secondary_action_menu` are red first and green.
  - `selected_text` stays nil (`res07`/U-18 is not this epic's row to flip; do not emit an echo).
  - The menu-not-observed text is byte-exact.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in11`, `in12`).
- **Agent.** `tdd-rust-writer`.

### RT43 — `paste` [PORT]

- **Build.** `crates/cu-core/src/input/paste.rs`: format lowercased and allow-listed
  (`text`, `md`, `html`); window precedence explicit → keyboard → list+preferred → resolve; require
  live text focus owned by the target window; snapshot value and selection capture; renderer
  preparation only when an `AXWebArea` ancestor exists within depth 64; identity revalidation; six
  refusal strings from the fixture. `crates/cu-macos/src/input/paste_deliver.rs`: delivery and
  clipboard restore.
- **Dev-steps.**
  1. **Red.** `sch16_paste` is already green from RT17 — keep it green; write
     `in13_paste_precedence_and_format` and prove it failing. Capture `input/paste-delivery.json`
     (U-32) and hash it; the fixture was captured 2026-12-18 and `in14_paste_delivery` landed in the
     gate the same day.
  2. **Green.** Implement precedence, focus ownership, renderer preparation, revalidation and
     delivery; a focus loss refuses instead of pasting elsewhere.
  3. **Refactor.** One ownership predicate; the six refusals come from the fixture, not from memory.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch16_paste` stays green from RT17; `in13_paste_precedence_and_format` is red first and green.
  - The format error is exact:
    `paste format <x> is unsupported; use text, md, or html`.
  - Delivery and clipboard restore are fixture-gated (`input/paste-delivery.json`, U-32): a
    successful post retains the temporary clipboard and returns `ok:true`, `verified:false`,
    `verification_required:"accessibility_or_screenshot"`, `effect:"unverifiable"`,
    `used_backend:"background_clipboard_paste"`, `window_id`, message `paste completion was not
    observed; temporary clipboard retained; observe before continuing`; the clipboard is restored
    on write or post failure. The fixture was captured 2026-12-18 and gate test
    `in14_paste_delivery` landed 2026-12-18; `in14` reads `match` and `U-32` is closed.
  - A focus loss refuses instead of pasting elsewhere.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in13`, `in14`; U-32).
- **Agent.** `tdd-rust-writer`.

### RT44 — `drag` [PORT]

- **Build.** `crates/cu-core/src/input/drag.rs`: title-bar gate (start inside the window,
  `dy ≤ min(height, 56.0)`, reject `x < 78 && y < 30`, reject the 29 interactive roles);
  `AXPosition` write; 50 ms wait; ≥2.0 pt movement on both axes, else synthetic fallback reporting
  `used_backend:"background_targeted"` (no `effect` key) and `verification_required:"screenshot"`.
  `crates/cu-macos/src/input/drag_deliver.rs`: the window-move and synthetic paths.
- **Dev-steps.**
  1. **Red.** `sch15_drag` is already green from RT17 — keep it green; write
     `in15_drag_titlebar_gate` and prove it failing. Capture `input/drag-synthetic.json` (U-33) and
     hash it; the fixture was captured 2026-12-18 and `in16_drag_synthetic_fallback` landed in the
     gate the same day.
  2. **Green.** Implement the gate, the position write, the wait, the two-axis check and the fallback.
  3. **Refactor.** The gate is a pure predicate over the node frame; test its boundaries.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `sch15_drag` stays green from RT17; `in15_drag_titlebar_gate` is red first and green.
  - The synthetic path is fixture-gated (`input/drag-synthetic.json`, U-33): the fixture records
    left-down, three dragged moves (type 6) and left-up; the result reports
    `ok:true`, `verified:false`, `used_backend:"background_targeted"` (no `effect`),
    `verification_required:"screenshot"`, message `drag events delivered; target movement is not
    verified — call get_app_state to check the result`. The fixture was captured 2026-12-18 and
    gate test `in16_drag_synthetic_fallback` landed 2026-12-18; `in16` remains residual
    `unverified` (`U-33`) because the production `MacDragHost::system` synthetic path returns
    `PlatformError::Unavailable` (fixture and gate test present; owner: RE4 follow-up / RE10
    parity audit).
  - A failed move never reports success.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in15`, `in16`; U-33).
- **Agent.** `tdd-rust-writer`.

### RT45 — `drag_paths` [PORT]

- **Build.** `crates/cu-core/src/input/drag_paths.rs`: full preflight (pid, anchor, burst,
  permission, pending writes); 2.0 s anchor freshness; cursor guard on by default (the tool field
  `abort_if_cursor_in_window=false` is the documented disable), 0.1 s re-sampling; front-gated
  activation; per-stroke limits 1…500 strokes of 2…1024 finite points; errors prefixed `paths[i]: `;
  mid-batch abort not rolled back; result carries `delivered`, `total`, `ms`, `cursor_in_window` and
  the RD-13 top-level `ok`.
- **Dev-steps.**
  1. **Red.** `sch17_drag_paths` is already green from RT17 — keep it green; write
     `in17_drag_paths_cursor_guard` and `res::res06_drag_paths_envelope` and prove them failing.
  2. **Green.** Implement preflight, freshness, the guard, the batch loop and the result.
  3. **Refactor.** The guard re-sample is one loop; test the abort at the boundary.
  4. **Validate.** Task selectors, `res06` and the full gate.
- **Acceptance.**
  - `sch17_drag_paths` stays green from RT17; `in17_drag_paths_cursor_guard` and
    `res::res06_drag_paths_envelope` are red first and green.
  - The result carries `delivered`/`total`/`ms` and the top-level `ok` fixed by RD-13/D-20
    (`res06`; U-17 stays retired).
  - A button-down or cursor intrusion refuses.
- **RFR-trace.** `RFR-9` (matrix 7, row `in17`). The `res06` envelope is RFR-6/D-20 and lands its
  missing regression test `res::res06_drag_paths_envelope` with this task.
- **Agent.** `tdd-rust-writer`.

### RT46 — Context-menu recovery [PORT]

- **Build.** `crates/cu-core/src/input/context_menu.rs`: construction deadline `uptime + 2.5 s`;
  gates (the SPI, target alive with matching launch date, front app a different live pid, a
  resolvable front window id, no mouse button down); order snapshot; start; maintain every 20 ms;
  guard (deadline, identity, window owner, frontmost identity, cursor ≥1.0 pt, any button, HID click
  counters); idempotent stop. `crates/cu-macos/src/ctxmenu.rs`: the annotated-session listen-only tap
  (`CGEventTapCreate(2,0,1,0x200000)`, interest `1<<21`) accepting type `0x15`, field `0x40 ==
  0xf102`, field `0x49 == pid`, field `0x47` non-zero.
- **Dev-steps.**
  1. **Red.** Write `in21_context_menu_recovery` with a fake clock and a fake tap source; prove
     failure.
  2. **Green.** Implement the state machine, the tap filter and the maintenance loop; stop is
     idempotent.
  3. **Refactor.** Time and tap events are injected; the state machine has no wall-clock call.
  4. **Validate.** Task selector plus the full gate.
- **Acceptance.**
  - `in21_context_menu_recovery` is red first and green.
  - The tap predicates are exact: type `0x15`, field `0x40 = 0xf102`, field `0x49 = pid`, field
    `0x47` non-zero.
  - A cursor move ≥1.0 pt or a button press aborts within the 2.5 s deadline.
- **RFR-trace.** `RFR-9` (matrix 7, row `in21`).
- **Agent.** `tdd-rust-writer`.

### RT47 — Burst context [PORT]

- **Build.** `crates/cu-core/src/input/burst.rs`: decision order `ttl < 1` disabled → `verifyAfter`
  → empty (noContext) → pid/window/context mismatch (keyChanged) → elapsed ≥ ttl (expired) → anchor
  mismatch (anchorInvalidated) → frame mismatch (±2.0, frameChanged) → no-window nonzero rect
  (windowGone) → reuse; tags 0–8; invalidate set `1<<tag & 0xF4`; skip `0xB`; tag 8 refreshes
  `refreshedAt`; TTL from `ANTON_CU_BURST_CONTEXT_MS` (default 2000, signed i64, no clamp; the
  source key is `KIMI_CU_BURST_CONTEXT_MS`; the prefix is `ANTON_CU_` under OPEN-1, §12).
- **Dev-steps.**
  1. **Red.** Write `in22_burst_decision_ladder` and `in23_burst_verify_after`; prove failure.
     Capture `input/burst-clock.json` (U-50) and `input/burst-tag3.json` (U-36) and hash them
     (captured 2026-12-17; both rows read `match` and `U-36`/`U-50` are closed).
  2. **Green.** Implement the ladder, the tag set, the invalidate mask, the reuse refresh and the TTL
     read.
  3. **Refactor.** The decision is a pure function over an injected clock; tag 3 must not invalidate.
  4. **Validate.** Task selectors plus the full gate.
- **Acceptance.**
  - `in22_burst_decision_ladder` and `in23_burst_verify_after` are red first and green.
  - Tag 3 does not invalidate and is fixture-gated (`input/burst-tag3.json`, U-36).
  - The clock source is fixture-gated (`input/burst-clock.json`, U-50); a mismatch is a finding, not
    a guess.
- **RFR-trace.** `RFR-9` (matrix 7, rows `in22`, `in23`; U-36, U-50).
- **Agent.** `tdd-rust-writer`.

### RT47A — `activate_window` effect literal [PORT]

- **Build.** Minimal `effect: Option<String>` and `verified: Option<bool>` slots on
  `crates/cu-core/src/tools/activate_window.rs`'s `Result` (serde-serialized; DEC-4; the captured
  wire fixture carries `"verified": true`), and the corrected `docs/PARITY.md` `in19` path cells
  (`cu-core::tools::activate_window` / `crates/cu-core/src/tools/activate_window.rs`). Capture the
  runtime golden-host UDS wire probe of the pinned KimiCU 0.7.10 binary for
  `fixtures/kimicu-0.7.10/input/activate-window-effect.json`; this is the one recorded
  `tools/*.rs` scope-guard exception — no activation logic is rewritten.
- **Dev-steps.**
  1. **Red.** Writable: add the `effect` and `verified` serialization tests first. Fixture: run the
     runtime wire probe and record the observed wire bytes; the probe was captured 2026-12-18 and
     wrote `input/activate-window-effect.json` (`ok:true`, `verified:true`,
     `used_backend:"foreground_targeted"`, `foreground_changed:false`, no `effect` key on the wire),
     and the 19-byte `content_mismatch\0\0\0` literal was not observed.
  2. **Green.** Implement both slots; correct both wrong path cells; `in19_activate_effect_literal`
     landed 2026-12-18 and the row is `match`.
  3. **Refactor.** No decompiler artefact encoded; no activation rewrite.
  4. **Validate.** Selectors, path-cell check and the full gate.
- **Acceptance.**
  - Both the `effect` and `verified` slots are serialized and tested; both wrong `PARITY.md` cells
    are corrected.
  - `in19_activate_effect_literal` is green with the captured runtime wire fixture: the probe was
    captured 2026-12-18, its wire reply carried no `effect` key (`ok:true`, `verified:true`,
    `used_backend:"foreground_targeted"`, `foreground_changed:false`), and the 19-byte
    `content_mismatch\0\0\0` literal was not observed; the `in19` gate test landed 2026-12-18, so
    `in19` reads `match` and `U-35` is closed (no `BLOCKING:` remains).
  - No decompiler artefact is encoded in a fixture or implementation.
- **RFR-trace.** `RFR-9` (matrix 7, row `in19`; U-35).
- **Agent.** `tdd-rust-writer`.

### Epic RFR-trace

| Task | Kind | Trace | Gate tests | Fixture rows captured here | Writer |
|---|---|---|---|---|---|
| `RT35` | PORT | `RFR-9` | `in01` | — (U-34 is RT97) | `tdd-rust-writer` |
| `RT35A` | PORT | `RFR-9` | `res01`, `res02` | U-15 `result/okresult-fieldset.json` (captured) | `tdd-rust-writer` |
| `RT36` | PORT | `RFR-9` | `in02`, `in20` | — | `tdd-rust-writer` |
| `RT37` | PORT | `RFR-9` | `in03`, `in24`, `in04` present (`in04` landed 2026-12-18) | U-29 `input/click-delivery.json` — captured 2026-12-18; `in04` landed 2026-12-18; row `match` | `tdd-rust-writer` |
| `RT38` | PORT | `RFR-9` | `in05` | — | `tdd-rust-writer` |
| `RT39` | PORT | `RFR-9` | `in06`, `in07` present (`in07` landed 2026-12-18) | U-30 `input/key-batch-timing.json` — captured 2026-12-18; `in07` landed 2026-12-18; row `match` | `tdd-rust-writer` |
| `RT40` | PORT | `RFR-9` | `in08` | — | `tdd-rust-writer` |
| `RT41` | PORT | `RFR-9` | `in09`, `in10` present (`in10` landed 2026-12-18) | U-31 `input/set-value-electron.json` — captured 2026-12-18 against Tabby (Electron 43.7.0; reply `ok:true`, `verified:true`, `used_backend:"background_menu_paste"`, `foreground_changed:false`); `in10` landed 2026-12-18; row residual `unverified` (production macOS seam returns `Unavailable`; fixture and gate test present) | `tdd-rust-writer` |
| `RT42` | PORT | `RFR-9` | `in11`, `in12` | — (U-18 is matrix 4, not owned) | `tdd-rust-writer` |
| `RT43` | PORT | `RFR-9` | `in13`, `in14` present (`in14` landed 2026-12-18) | U-32 `input/paste-delivery.json` — captured 2026-12-18; `in14` landed 2026-12-18; row `match` | `tdd-rust-writer` |
| `RT44` | PORT | `RFR-9` | `in15`, `in16` present (`in16` landed 2026-12-18) | U-33 `input/drag-synthetic.json` — captured 2026-12-18; `in16` landed 2026-12-18; row residual `unverified` (production macOS seam returns `Unavailable`; fixture and gate test present) | `tdd-rust-writer` |
| `RT45` | PORT | `RFR-9` | `in17`, `res06` | — (U-17 retired, D-20; `res06` test landed) | `tdd-rust-writer` |
| `RT46` | PORT | `RFR-9` | `in21` | — | `tdd-rust-writer` |
| `RT47` | PORT | `RFR-9` | `in22`, `in23` | U-36 `input/burst-tag3.json`; U-50 `input/burst-clock.json` (captured) | `tdd-rust-writer` |
| `RT47A` | PORT | `RFR-9` | `in19` present/`match` (`in19` landed 2026-12-18) | U-35 `input/activate-window-effect.json` — captured 2026-12-18 (reply had no `effect` key; 19-byte `content_mismatch` literal not observed); `in19` landed 2026-12-18; row `match` | `tdd-rust-writer` |

`RFR-9` is defined once in `docs/PARITY.md` §RFR register and is cited here, never redefined. The
nine fixture files are the epic's complete fixture obligation: 3 static authored
(`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`) + 6 runtime
captured 2026-12-18 (`input/{click-delivery,key-batch-timing,set-value-electron,paste-delivery,drag-synthetic,activate-window-effect}.json`;
44 fixtures total in the manifest, including the remediation `input/paste-refusals.json` consumed by
`in13`); all six runtime-fixture-gated gate tests (`in04`/`in07`/`in10`/`in14`/`in16`/`in19`) landed
2026-12-18: `in04`/`in07`/`in14`/`in19` read `match` (`U-29`/`U-30`/`U-32`/`U-35` closed) and
`in10`/`in16` remain residual `unverified` (`U-31`/`U-33`: production macOS seams return
`Unavailable`; fixtures and gate tests present); no `BLOCKING:` remains.
U-31 `input/set-value-electron.json` was captured against Tabby (Electron 43.7.0, bundle
`org.tabby`, pid 1276, Settings → Config file `AXTextArea` index 94, value `"anton-conformance"`,
editor closed without saving; reply `ok:true`, `verified:true`,
`used_backend:"background_menu_paste"`, `foreground_changed:false`).
`input/activate-window-effect.json` (U-35) belongs
to RT47A; `input/debug-tap-availability.json` (U-34) is RT97's and already in the manifest.

---

## 4 TDD protocol

**Order.** For each task: capture the fixture (if any) with a source-side assertion → hash it in
`manifest.json` → write the named test and prove it fails for the stated reason → implement to green
→ refactor → validate. Red is a local micro-cycle: the working branch may hold a failing test, a
pushed commit may not (`CODINGSTANDARDS-RUST.md` RS-14: a commit holds passing tests only). The
branch is green at every push; the plan's "branch stays green at the last completed task" rule wins
over a literal red commit.

**Test placement and names.** File placement follows `CODINGSTANDARDS-RUST.md` RS-15: unit tests in
`src/**/tests.rs`, all other tiers in `tests/<category>/main.rs`. The test function names are the
frozen ids from `docs/PARITY.md` matrix 7 (`in01_post_to_pid_only` … `in24_no_auto_repeat`), and each
must be selectable by its frozen selector (`-P integration: in::in01_post_to_pid_only`, and the same
form for the other rows). If RS-15's module path and the frozen selector cannot both hold, the frozen
id wins; record the mapping in the PR body and do not add a duplicate test or wrapper.

**Fixture sourcing.** The source has no test suite (`docs/PARITY.md` F-7); the oracle is the pinned
binary plus the committed artifacts. Every fixture is captured from the pin named in §Oracle pin,
with a source-side assertion recorded before the file is written, `kind` (`runtime`/`static`),
the exact capture command, and the SHA-256. Delivery bodies and timings (`Gap 40`, `Gap 41`,
`Gap 43`) are not decompiled, so their fixtures are runtime event traces from the golden host, not
static readings. A fixture that cannot be captured leaves its row `unverified` and opens a
`BLOCKING:` naming the row, the fixture and the dependent task; it is never replaced by a guess or a
self-asserting round trip.

**Negative and error matrix.** Every task lands its success case plus at least one refusal. The
required set:

| Refusal | Exact evidence |
|---|---|
| Decode failure | `{ok:false,error:"bad args"}`, no decoder text (RT36) |
| Permission missing | `PermissionRecovery {permission, entrypoint, retry_after}` (RT36) |
| Stale or foreign binding | refused before any delivery call, through RT23 (all tools) |
| Invalid click channel | `channel must be auto, skylight, or public` (RT37) |
| Unconfirmed effect | `ok:true`, `verified:false`, `effect:"unverifiable"`, no retry (RT37) |
| Missing SkyLight symbol | typed failure, never a global post (RT35) |
| Scroll target missing | `scroll needs {index} or {x,y}` (RT40) |
| Set-value mismatch | `AXValue write did not verify exact value; observed "<normalized>"` (RT41) |
| Select-text arguments | `select_text needs {text} or {start,length}` (RT42) |
| Menu not observed | `AXShowMenu delivered once; menu not observed — re-observe before continuing` (RT42) |
| Paste format | `paste format <x> is unsupported; use text, md, or html` (RT43) |
| Paste focus lost | refuse; never paste into another window (RT43) |
| Drag gate | reject corner, `dy > min(height, 56.0)`, and the 29 interactive roles (RT44) |
| Drag-paths guard | refuse on button-down or cursor intrusion; mid-batch abort not rolled back (RT45) |
| Menu recovery guard | abort on identity, cursor or button-counter change (RT46) |
| Pending editor | blocked without an `edit` with `format == "text"` (RT36) |
| Cancellation | the input loop stops at the next poll and posts nothing further; the completion latch remains RE5's (all tools) |

The six paste refusal strings are not enumerated in the plan set; capture them from the pin before
encoding them, and do not invent one.

**Coverage.** `cargo llvm-cov --branch` on `nightly-2026-12-01`, ≥90% line and ≥90% branch, non-zero
raw counts, no exclusion beyond `src/main.rs`. A test that is `#[ignore]`d, filtered out of the default
run, feature-gated off or absent from the default profile does not exist for gate purposes. Name
coverage per changed module in the PR body; an uncovered input module is a red, not a rounding
question.

**Timing tests.** Assert the recovered bound from the pinned evidence (1.2 s redelivery, 0.8 s park,
2.0 s / 0.1 s readback, 2.5 s recovery, 20 ms maintenance, 5 × 0.08 s menu observation) with an
explicit tolerance declared in the test. Clock arithmetic (burst TTL, deadlines, maintenance) runs on
an injected clock; a wall-clock read in a pure decision path is a defect.

**Fixture-gated rows.** A row stays `unverified` until its fixture and gate test are both in the
default run, and it flips only in the same PR that lands the test (`docs/PARITY.md` §Capture and
promotion, step 5). A `match` written ahead of a green gate test is a false green.

---

## 5 CI updates

No new workflow, no new job and no new required context. The required check stays exactly
`Gate success` (`.github/workflows/ci.yml`, job `gate`). **There is no `.github/workflows/ci.yml`
edit in RE4** — the `tcc-integration` lane is not a job in `ci.yml` today (O-13). **Superseded
(RT163, 2026-12-28):** the `tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39
(squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since
2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13` and `OPEN-7` are
closed.

The selector is fixed by RE4 and recorded in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11: the
`tcc-integration` lane on `anton-tcc-arm64` selects the 17 grant-dependent input rows (`in01`,
`in04`–`in17`, `in19`, `in21`). `in18` is excluded because it already exists at
`crates/cu-core/tests/integration/in.rs:67` and is RT08's availability-gate test (RT97/RE10 is only
the tap body). The selector is:

```
-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'
```

The selector definition is 17 rows; on the current `topic/re4-input-plane` branch all 17 of those
rows are present (17/17), including the 6 runtime-fixture-gated rows (`in04`, `in07`, `in10`,
`in14`, `in16`, `in19`) whose gate tests landed 2026-12-18: `in04`/`in07`/`in14`/`in19` read
`match`, and `in10`/`in16` remain residual `unverified` because their production macOS seams return
`PlatformError::Unavailable` (fixtures and gate tests present; no fixture invented; no `BLOCKING:`
remains). Verify the present-row count:

```
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | keys[]] | map(select(test("(^|::)in(01|0[4-9]|1[0-7]|19|21)_"))) | length == 17'
```

The default run and the TCC lane are different sets. RE4 owns 23 `in::` rows (`in01`–`in24`
excluding `in18`, which is RT08's/RT97's) plus the 3 `res::` tests (`res01`, `res02`, `res06`); all
present `in::`/`res::` rows run in the default gate on every PR. The 17-row `tcc-integration`
overlay is `in01`, `in04`–`in17`, `in19` and `in21` — 17 of RE4's own `in::` rows (`in19` is
RT47A's). Six of RE4's rows are default-run only — `in02`, `in03`, `in20`, `in22`, `in23` and
`in24` — and never enter the TCC lane.

Record the selector in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 (no `.github/workflows/ci.yml` edit
and no job; the lane is not a job in `ci.yml` today — O-13; superseded RT163 2026-12-28: the
`tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the
self-hosted runner `markmacmini-2`, first green `main` run CI `52227710399`, head `edfed53`;
`O-13`/`OPEN-7` closed). Do not add a `paths:` filter, a
`continue-on-error`, a step-level `if:` or a second required context. The default test profile
gains no filter; every present `in::` test runs in the default gate, so `Gate success` proves them
on every PR. The `tcc-integration` run on the tagged commit remains release-blocking but is never a
required PR context.

---

## 6 Coding standards

**Read.** `CODINGSTANDARDS-RUST.md` (RS-1…RS-24, especially RS-2, RS-3, RS-5, RS-7, RS-9, RS-13,
RS-14, RS-15), `CODINGSTANDARDS-SIMPLECODE.md`, `CODINGSTANDARDS-SIMPLELANG.md`,
`CODINGSTANDARDS-COPYRIGHT.md`.

**Edition, MSRV, unsafe.** Edition 2024; `rustc 1.100.0`; the MSRV recorded in the root `Cargo.toml`.
`#![forbid(unsafe_code)]` at the root of `crates/cu-core` and `crates/cu-service`. `cu-macos` carries
the workspace `unsafe_code = "deny"` and confines FFI to one `ffi`/`sys` module marked
`#[expect(unsafe_code, reason = "CoreGraphics/SkyLight FFI per RD-6")]`; each `unsafe` operation gets
its own `// SAFETY:` naming the precondition and the consequence of violation. The link proof for
`CGEventPostToPid` is `docs/spikes/06-input-injection.md`; no other justification is accepted. Miri
cannot call foreign functions; the pure-logic `unsafe` (if any) is Miri-run, and the FFI calls are
covered by the integration trace and the static scan.

**Panics.** No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `unreachable!` in library
code. Tests use exact assertions, not a lone `is_ok()`.

**Error types.** `cu-core::error::ToolFailure` and `PermissionRecovery` for preflight; the existing
`cu-core::result::OkResult` for outcomes. Do not invent an `error_code` outside the observed
catalogue (`res08`/U-19); where the code is not observed, carry the literal in `error` and record the
gap. Exact strings are bytes and are asserted byte-for-byte.

**Async boundary.** No async runtime. Blocking platform calls run on the owning thread; a platform
callback resolves a channel and never runs engine code on its own thread (`docs/DESIGN.md` §3.4).
Cancellation is an atomic flag plus the platform's stop call; it is polled inside input loops and wins
over the deadline (`docs/DESIGN.md` §5.3).

**Clocks and crypto.** Use the `cu-core::clock` trait for every budget and TTL; inject it in tests.
No cryptography in this epic; do not add a hashing or signing crate.

**Dependencies.** Library first, exact pins, promoted to first use, `cargo machete` clean,
`cargo deny` clean. The workspace bans are the ones recorded: `std::net::{TcpListener, UdpSocket}`
and `NWListener` (O-12), HTTP-server and telemetry crates (`deny.toml [bans]`), `serde_yaml`
(`CODINGSTANDARDS-RUST.md`), `async-trait` in a covered crate, and any async runtime
(`docs/DESIGN.md` §10). One exception is type-scoped: `TcpStream` and `NWConnection` are permitted
only in `crates/cu-macos/src/safari_automation/`, under a module-level
`#[allow(clippy::disallowed_types)]` citing RD-15 — one user-initiated client to the service's own
`safaridriver` child, which binds nothing. `TcpListener`, `UdpSocket` and `NWListener` stay banned
there and everywhere else; no second TCP path exists. The plan set records no input-specific
rejected-crate list; do not claim one. A new crate records name, version, SPDX licence, source,
`build.rs`/proc-macro/`unsafe` status, and why `std` does not do the job.

**Security.** Pid-scoped posting only; no global post, IOHID or cursor warp; a missing symbol,
permission or stale reference fails typed; no silent fallback. Do not log keystroke text, paste
payloads, field values or window contents; diagnostics carry request id, method, error code and stage
timings only (`docs/PROJECTPLAN.md` §5.8).

**Copyright.** Every new `.rs` file starts with `// SPDX-License-Identifier: <LICENSE>` using the
licence value recorded in the root `Cargo.toml`. No `LICENSE` file exists at this revision; if the
manifest also has no licence value by the time RT35 starts, stop with `BLOCKING:` rather than
inventing one. Every new `.md` file carries `<!-- Copyright (c) 2026. All rights reserved. -->`.

---

## 7 Validation required

The local gate is the CI gate (`docs/CI-AND-RELEASE.md` §9). Copy it; do not improvise. Every command
must exit 0.

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4-5: tests + coverage (pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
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

# 9: Swift shell (unchanged by RE4; the gate still runs it)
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

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

Epic-specific assertions, appended to the same run:

```sh
# 23 epic-owned in:: rows; all 23 are present (in18 is RT08/RT97's; the 6 runtime-fixture-gated rows
# are in04/in07/in10/in14/in16/in19, all landed 2026-12-18)
# rows reading match: in04/in07/in14/in19; residual unverified: in10/in16 (production macOS seams
# return PlatformError::Unavailable; fixture+test exist); no BLOCKING: remains)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | keys[]] | map(select(test("(^|::)in(01|02|03|0[4-9]|1[0-7]|19|2[0-4])_"))) | length == 23'

# the 3 res:: tests (res01, res02, res06) are present
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | keys[]] | map(select(test("(^|::)res(01_okresult_field_set|02_result_semantics|06_drag_paths_envelope)$"))) | length == 3'

# the tcc-integration selector definition is 17 grant-dependent rows (in01, in04–in17, in19, in21;
# in18 excluded); all 17 of those rows are present on this branch (17/17)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | keys[]] | map(select(test("(^|::)in(01|0[4-9]|1[0-7]|19|21)_"))) | length == 17'

# no global post, no IOHID, no cursor warp anywhere in the workspace
test -d crates
if grep -RInE --include='*.rs' 'CGEventPost[[:space:]]*\(|CGWarpMouseCursorPosition|\bIOHID' crates/; then
  echo "FAIL: a global post, IOHID symbol or cursor warp exists (RD-6)"; exit 1
fi
test -n "$(grep -RIl --include='*.rs' 'CGEventPostToPid' crates/cu-macos/src)"

# no panic helper in input library code (tests.rs excluded)
test -d crates/cu-core/src/input
test -d crates/cu-macos/src/input
test -f crates/cu-macos/src/skylight.rs
test -f crates/cu-macos/src/ctxmenu.rs
if grep -RInE --include='*.rs' --exclude='tests.rs' '\.(unwrap|expect)\(|\b(todo!|unimplemented!)' \
     crates/cu-core/src/input crates/cu-macos/src/input crates/cu-macos/src/skylight.rs \
     crates/cu-macos/src/ctxmenu.rs; then
  echo "FAIL: unwrap/expect/todo/unimplemented in input library code"; exit 1
fi

# the epic fixtures are hashed and verify offline (44 fixtures in the manifest; 6 runtime fixtures
# captured 2026-12-18, U-31 set-value-electron against Tabby; all 6 runtime gate tests landed
# 2026-12-18: in04/in07/in14/in19 read match, in10/in16 remain residual unverified (production
# macOS seams return Unavailable; fixture+test exist); no BLOCKING: remains)
scripts/fixtures-verify.sh
```

`scripts/fixtures-verify.sh` is the canonical name (`docs/PROJECTPLAN.md` RT07 and the Phase 0 Exit;
`docs/PARITY.md` §Capture). `RT07` commits that single path; do not create a second script.

All must exit 0. The gate is not green if any step is skipped, cancelled, filtered or run with a
non-zero-test-but-vacuous suite.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | RT35, RT35A, RT36, RT37, RT38, RT39, RT40, RT41, RT42, RT43, RT44, RT45, RT46, RT47, RT47A |
| `pr-fix-rust-writer` | PR review fixes after the green gate |

The `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 selector record is a status-only doc edit owned by the
epic owner (no `docs-writer` is dispatched by RE4); there is **no `config-writer` and no
`.github/workflows/ci.yml` edit** (O-13 — the lane is not a job in `ci.yml` today; superseded RT163
2026-12-28: the `tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39, squash
`edfed53`, on the self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head
`edfed53`; `O-13`/`OPEN-7` closed).

**Sequential-writer rule.** One writer at a time within a compile unit — crate, module, project — and
parallel only across disjoint units. `cu-core`, `cu-macos` and `cu-service` are separate compile
units; a task that touches `crates/cu-core/src/input/…` and `crates/cu-macos/src/input/…` is executed
serially by its one writer, not split across two. No non-Rust workflow edit exists in this epic;
the selector is recorded in `docs/CI-AND-RELEASE.md` by the epic owner.

**Owner split.** `.rs` → `tdd-rust-writer`; the `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 selector
record → the epic owner (status-only doc edit; no `ci.yml` edit); `.json` fixtures under
`fixtures/kimicu-0.7.10/input/` and `fixtures/kimicu-0.7.10/result/` and their `manifest.json`
entries → the task's `tdd-rust-writer` (evidence, not configuration); `docs/PARITY.md` §7 and §4
status flips → the task owner in the same PR, as a status-only edit (`docs/PARITY.md` §Capture
step 5).

---

## 9 PR & merge

- **Branch.** `topic/re4-input-plane`, cut from `main` after Phase 2 and Phase 3 Exit. One PR for the
  epic; 15 task commits (or one commit per task group) on the branch.
- **No commit to `main`.** `main` is PR-only; force-push and bypass are disabled
  (`docs/CI-AND-RELEASE.md` §4.5).
- **PR body must carry.** The branch and the 15 task ids; each touched `docs/PARITY.md` §7/§4 row
  with old → new status, its fixture path + SHA-256 (where captured) and its gate selector; the
  `cargo nextest` count and the `cargo llvm-cov` line/branch totals with non-zero counts; each OPEN
  decision taken with its evidence; the fixed `tcc-integration` selector and its 17-row definition
  (all 17 present); the scope statement (no `debug_tap`, no global post, no schema/result-type edit
  except RT47A's minimal `activate_window::Result.effect`/`verified` slots); `in04`/`in07`/`in14`/`in19`
  closed with captured fixtures and gate tests landed 2026-12-18 (`U-29`/`U-30`/`U-32`/`U-35`; no
  fixture invented), and `in10`/`in16` recorded residual `unverified` (`U-31`/`U-33`: production
  macOS seams return `PlatformError::Unavailable`; fixtures and gate tests present). A `BLOCKING:`
  open means the epic is not DONE; no `BLOCKING:` remains open in RE4.
- **Green check.** `Gate success` on the PR head and branch up to date with `main`; the
  `tcc-integration` lane remains planned/not a job in `ci.yml` today (O-13; superseded RT163
  2026-12-28: the lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the
  self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`;
  `O-13`/`OPEN-7` closed). Every heavy job runs;
  a skipped job is red.
- **Merge.** Squash-merge, delete the branch, never tag. A version bump is its own PR, never part of
  this one.
- **Review.** `tech-lead-security` reviews the input-safety surface (post symbol, cursor, typed
  degradation, log hygiene); `tech-lead-platform` reviews the SkyLight bundle and TCC handling;
  `tech-lead-core` reviews the preflight and result contract.

---

## 10 Deployment steps

Nothing deploys. This epic produces no release artifact, no tag and no install. The only ordering that
binds:

1. Fixture captured with a source-side assertion and hashed in `manifest.json`.
2. Test committed and in the default run.
3. Row flipped in `docs/PARITY.md` §7 in the same PR as the test.
4. `Gate success` green and the PR merged.
5. `tcc-integration` green on the merged commit; it is release-blocking for RE9, not a merge gate.

The repository artifacts deploy in that order and no other. The service still runs only from a local
build on the golden host; there is no push, no publish and no update.

---

## 11 Exit criteria

The Phase 4 Exit restated as checkable conditions:

1. `in01`–`in17`, `in20`–`in24` and `res01`/`res02`/`res06` are green in the default gate (26/26 =
   23 present `in::` + 3 `res::`); all 23 `in::` rows are owned. The six runtime-fixture-gated rows
   (`in04`, `in07`, `in10`, `in14`, `in16`, `in19`) have captured fixtures and gate tests landed
   2026-12-18 (all 6 runtime fixtures were captured 2026-12-18 — U-31 `input/set-value-electron.json`
   against Tabby; no fixture invented): `in04`/`in07`/`in14`/`in19` are closed (`U-29`/`U-30`/
   `U-32`/`U-35`), while `in10`/`in16` remain residual `unverified` (`U-31`/`U-33`) because the
   production `MacSetValueHost::system` electron callbacks and `MacDragHost::system` synthetic path
   return `PlatformError::Unavailable` (owner: RE4 follow-up / RE10 parity audit); `in18` is `fixed`
   by D-22/RD-19 and U-34 is retired; RT97 implements the release-gated tap. No row this epic owns
   is `mismatch`; no `BLOCKING:` remains.
2. `U-36` and `U-50` are closed statically by
   `fixtures/kimicu-0.7.10/input/{burst-tag3,burst-clock}.json` and `U-15` by
   `fixtures/kimicu-0.7.10/result/okresult-fieldset.json` (`RT35A`), each hashed in the manifest,
   each cited by its gate test, and each row reads `match`. `U-29`, `U-30`, `U-32` and `U-35` are
   closed by their captured runtime fixtures (`input/{click-delivery,key-batch-timing,paste-delivery,activate-window-effect}.json`)
   and gate tests `in04`/`in07`/`in14`/`in19` landed 2026-12-18 (U-31 `input/set-value-electron.json`
   against Tabby; `input/drag-synthetic.json` for U-33; U-35's wire reply carried no `effect` key —
   `used_backend:"foreground_targeted"`, `verified:true`, `foreground_changed:false` — and the
   19-byte `content_mismatch` literal was not observed; no fixture invented); `U-31` and `U-33`
   remain residual `unverified` with fixtures and gate tests present (`in10`/`in16`); `U-34` is
   retired; no `BLOCKING:` remains.
3. Static test: no `CGEventPost(`, no `CGWarpMouseCursorPosition`, no IOHID symbol; the only post is
   `CGEventPostToPid`.
4. The editor-write ladder refuses a pending write without a `format == "text"` continuation and
   never clears the field on failure.
5. `drag_paths` refuses on cursor intrusion or button-down, does not roll back a mid-batch abort, and
   reports `delivered`/`total`.
6. Context-menu recovery aborts within 2.5 s when identity, cursor or button counters change.
7. Coverage ≥90% line and ≥90% branch with non-zero counts; no exclusion beyond `src/main.rs`.
8. The `tcc-integration` selector definition is 17 grant-dependent rows (`in01`, `in04`–`in17`,
   `in19`, `in21`; `in18` excluded — RT08's availability-gate test), recorded in
   `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11; no `ci.yml` edit and no job (the lane is still not a
   job in `ci.yml` today — O-13; superseded RT163 2026-12-28: the lane landed in
   `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the self-hosted runner
   `markmacmini-2`, first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed).
   All 17 of those rows are present on this branch (17/17).
9. Every task has its gate test, trace pointer and writer (all six runtime-fixture-gated gate
   tests landed 2026-12-18: `in04`/`in07`/`in14`/`in19` read `match`, `in10`/`in16` remain residual
   `unverified`; all 6 runtime fixtures were captured 2026-12-18, U-31's `set-value-electron`
   against Tabby; no `BLOCKING:` remains); no `todo!()` remains.

**Status at 2026-12-18:** DONE — merged to `main` via PR #21; branch `topic/re4-input-plane`
deleted. 15/15 tasks complete; 26/26 gate tests present (23 `in::` + 3 `res::`); 3
static epic fixtures authored + 6 runtime fixtures captured 2026-12-18 (44 fixtures in the
manifest after the remediation `input/paste-refusals.json`); U-31 `input/set-value-electron.json`
captured against Tabby (Electron 43.7.0, bundle `org.tabby`, pid 1276, Settings → Config file
`AXTextArea` index 94, value `"anton-conformance"`, editor closed without saving; reply `ok:true`,
`verified:true`, `used_backend:"background_menu_paste"`, `foreground_changed:false`); all six
runtime-fixture-gated gate tests (`in04`/`in07`/`in10`/`in14`/`in16`/`in19`) landed 2026-12-18:
`in04`/`in07`/`in14`/`in19` read `match` (`U-29`/`U-30`/`U-32`/`U-35` closed), while `in10`/`in16`
remain residual `unverified` (`U-31`/`U-33`: production macOS seams return `Unavailable`; fixtures
and gate tests present; no open `BLOCKING:`; U-35's wire reply carried no `effect` key —
`used_backend:"foreground_targeted"`, `verified:true`, `foreground_changed:false` — and the
19-byte `content_mismatch` literal was not observed); `U-15`/`U-36`/`U-50` closed; 1900 tests
passed, 0 skipped; coverage 92.81% lines (12943/13945) / 91.02% branches (1693/1860) (PR #21 merge
snapshot; current 2685 tests / 91.52% lines / 92.13% branches after the PR #23 remediation).

---

## 12 Open questions & risks

### Open questions

**OPEN-1 — Resolved: the input environment keys take the ANTON_CU_ prefix.** The target uses
`ANTON_CU_SIGNED_KEYBOARD`, `ANTON_CU_SET_VALUE_AXWRITE_FIRST`,
`ANTON_CU_DRAG_PATHS_CURSOR_ABORT` and `ANTON_CU_TAP_MOUSE_ONLY` under RD-11. The source literals
(`KIMI_CU_*`) stay recorded in `docs/PARITY.md` §7 and `docs/source-inventory.md` as provenance;
they are not aliased in the target. The PR that lands the code records each renamed key with its
source name. A choice is recorded; it is never closed by silence.

**OPEN-2 — Which FFI binding strategy does `cu-macos` use?** — options: (a) hand-written
`unsafe extern "C"` declarations for the CoreGraphics/AX/SkyLight entry points, as
`docs/spikes/06-input-injection.md` proved for `CGEventPostToPid`, with `libc` for `dlopen`/`dlsym`;
(b) macOS wrapper crates (`core-foundation`, `core-graphics`, `objc2`) where they cover the symbol —
evidence: the spike proves the C symbol and argument order; `CODINGSTANDARDS-RUST.md` prefers
generated bindings and requires one `// SAFETY:` per operation; the plan set records no binding crate
and `cargo deny` has not vetted one. Owner: `tech-lead-platform`. Fallback: option (a) for the symbols
the spike proves, with every dependency reviewed and exact-pinned; any symbol the ABI does not settle
stays behind a typed failure rather than a guessed call.

**OPEN-3 — Is the `set_value` readback normalization the same normaliser as `type_text`'s verify
ladder?** — options: (a) one shared normaliser in `cu-core::input`; (b) two functions because the
source paths are separate — evidence: `docs/PARITY.md` §7 rows `in05` and `in09` describe different
comparisons (three-stage verify vs exact `"<normalized>"`), and the source bodies are not decompiled
behind either. Owner: `tech-lead-core`. Fallback: one shared normaliser only where the observable
strings match; otherwise keep two functions and record the reason in the PR body. The observable
contracts in §3 do not move either way.

### Risks

| Risk | Mitigation |
|---|---|
| A silent fallback to a global post or cursor warp (PR-9). | The static scan in §7 runs in the gate; a missing SkyLight symbol returns typed; the integration trace asserts the cursor never moves. |
| A fixture is fabricated or self-asserting (PR-2). | Source-side assertion before write; SHA-256 in the manifest; offline `scripts/fixtures-verify.sh`; a self-asserting round trip is rejected at review. |
| Golden-host drift makes a delivery/timing fixture unstable (PR-14). | One RD-20 golden host (macOS 27.3 (26C60) arm64; accepted deviations are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling (unrecorded) and synthetic-app provisioning (not provisioned) were not accepted and remain host-preparation/RT06 items), structural trace with a declared tolerance, re-capture on OS or toolchain change, hash the manifest. |
| Timing assertions flake. | Inject the clock for TTL/deadline/maintenance; for real delivery assert the recovered bound with a declared tolerance and keep the trace structural. |
| A fixture-gated row is flipped green without its fixture (PR-1). | The 9 fixture files are enumerated in §3 (3 static authored + 6 runtime captured 2026-12-18, U-31 `set-value-electron` against Tabby); the six runtime gate tests landed 2026-12-18 (`in04`/`in07`/`in14`/`in19` read `match`; `in10`/`in16` remain residual `unverified` with fixtures and gate tests present; no `BLOCKING:` remains); a row without its gate test stays `unverified` and opens `BLOCKING:`; the phase Exit lists every row. |
| RT35 is oversized: delivery, a 27-symbol bundle and the signed keyboard in one task (PR-15). | Keep the three seams independently tested; if the task exceeds one writer-day, split with a letter-suffixed task on RT35 and take the next free trace number only if a new `RFR` is ever added — no existing id is renumbered. |
| A test is skipped or filtered and the gate goes green with nothing run (PR-13). | Count assertions for the 23 owned `in::` rows (23 present) + 3 `res::` tests and the 17-row TCC selector definition (17 present); no `#[ignore]`, no default-profile filter, no step-level `if:`. |
| Accessibility is not granted on the run host, so live injection cannot be proven. | Grant Accessibility on the RD-20 golden host under System & App Protection Override via `+` → **Choose App** for the signed app (per-app scoping, never Bypass; RD-21, RD-22), launched via LaunchServices; the `ENTRY: RE4` proof records the refused case as-is; the integration half runs on `anton-tcc-arm64`; if no grant exists anywhere, stop with `BLOCKING:` naming the host and the grant. |
| `OkResult` (`res01`, U-15) is created here by `RT35A`; `res07`/U-18 is a later matrix-4 row. | §2 requires `crates/cu-core/src/result.rs` and the RT23 binding; if either is absent, stop with `BLOCKING:` rather than defining a second type or an echo. |
| The plan's Phase 4 Exit says `in01`–`in24` while `in18` is RT08's/RT97's and `in19` is folded into `RT47A`. | §2 and §11 read the Exit with its own U-34 parenthetical and with the §4 ownership; RE4 never marks `in18` green and never re-implements `activate_window` (only RT47A's minimal `effect` slot). Recorded here so the next reader does not treat a 23-row state as a missing test. |
| A second fixture-verifier name is added next to the canonical `scripts/fixtures-verify.sh`. | The canonical name is `scripts/fixtures-verify.sh` (`PROJECTPLAN.md` RT07, Phase 0 Exit; `PARITY.md` §Capture); never add a duplicate script. |
| The shared gate's step 9 was thought to call release-macos.sh (RT87/RE9) before RE9 exists. | Resolved, not open: app assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh, so no gate step depends on RT87. |

---

<!-- Copyright (c) 2026. All rights reserved. -->
