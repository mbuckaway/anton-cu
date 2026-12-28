> Paste everything below the rule into the executing agent.

---

# RE4 — Input plane (Phase 4) execution prompt

You are executing **RE4 — Input plane** for Anton-CU, a local-only macOS desktop-control service
ported from KimiCU 0.7.10. RE4 owns the input plane: the pid-scoped delivery substrate, the shared
preflight, the editor-write safety ladder, the ten input tools, context-menu recovery and burst
context. It exists so an agent can act on the desktop safely: a bound `click` and a bound `type_text`
drive a synthetic app, the effect is verified by readback, an unverifiable delivery reports
`unverifiable` and is not retried, and no code path can fall back to a global event post, IOHID or a
cursor warp. This prompt is paired 1:1 with `docs/epic-task-sheets/RE4-input-plane.md`; the epic,
tasks (`RT35`–`RT47` + `RT35A` + `RT47A`), trace id (`RFR-9`) and gate commands are identical on
both sides. If they disagree, stop and report the discrepancy — do not pick one silently.
**Status (2026-12-18): DONE — merged to `main` via PR #21; branch `topic/re4-input-plane`
deleted.** 15/15 tasks landed; 26/26 gate tests present (23 `in::` + 3 `res::`: `res01`, `res02`,
`res06`); 3 static epic fixtures authored + 6 runtime fixtures captured 2026-12-18
(`input/click-delivery.json` U-29, `input/key-batch-timing.json` U-30,
`input/set-value-electron.json` U-31, `input/paste-delivery.json` U-32,
`input/drag-synthetic.json` U-33, `input/activate-window-effect.json` U-35), 44 in the manifest;
U-31 was captured against Tabby (Electron 43.7.0, bundle `org.tabby`, pid 1276, Settings → Config
file `AXTextArea` index 94, value `"anton-conformance"`, editor closed without saving; reply
`ok:true`, `verified:true`, `used_backend:"background_menu_paste"`, `foreground_changed:false`);
all six runtime-fixture-gated gate tests (`in04`, `in07`, `in10`, `in14`, `in16`, `in19`) landed
2026-12-18: `in04`/`in07`/`in14`/`in19` read `match` (U-29/U-30/U-32/U-35 closed) and `in10`/`in16`
remain residual `unverified` (U-31/U-33: production macOS seams return `Unavailable`; fixture and
gate test present), no open `BLOCKING:`;
U-35's captured wire reply carried no `effect` key — `used_backend:"foreground_targeted"`,
`verified:true`, `foreground_changed:false` — and the 19-byte `content_mismatch` literal was not
observed; no fixture invented); U-15/U-36/U-50 closed; 1900 tests passed (PR #21 merge snapshot; current 2685 tests after the PR #23 remediation).

**Supersession note (2026-12-24):** RE10 `RT101` closed `U-31`/`U-33`/`U-51`/`U-52`/`U-53` as
`fixed` under RD-29…RD-33 / D-32…D-36 (`docs/PARITY.md` §7 reads 18 `match` · 6 `fixed` · 0
`mismatch` · 0 `unverified`); the 2026-12-18 status and residual-limitation text below is the
historical merge snapshot.

**Supersession note (2026-12-28):** `O-13` is RESOLVED and `OPEN-7` is CLOSED: the `tcc-integration`
job landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`); the first green lane run on
`main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), with
pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) green including the lane.
The "not a `ci.yml` job (`O-13`)" statements below are the historical RE4 record.

**Writer mandate.** One `tdd-rust-writer` per task, PR fixes by `pr-fix-rust-writer`. Strict TDD,
tests first. **Coverage mandate.** ≥90% line and ≥90% branch for Rust, non-zero raw counts, never
excluded, lowered, skipped or vacuous; the only exclusion is `src/main.rs`. **Runtime mandate.** The
oracle is the pinned KimiCU 0.7.10 binary (SHA-256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`) at repo pin
`f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`; port behaviour, not vibes. No telemetry, no TCP, no
second transport, no deferral.

## Read first (in order)

Read these before planning. Cite the section you used in the PR body.

**Repository note.** There is no `AGENTS.md` and no `CODE_STRUCTURE.md` in this repo at this revision
(verified 2026-12-11). If either file appears before you start, read it first and treat it as binding.
The rules below are the current authority. Do not create either file.

### UI contract (read first)

RE4 implements none of the shell, but two of the ten frozen UI build-contract documents fix the
boundary the input plane must respect. Read both before planning and cite the section you used in the
PR body.

- `docs/ui/UI-DATA-MAP.md` — which service message feeds each control, what the shell stores, how a
  typed `error_code` becomes copy (§6), and the shell/service boundary in §7 (no `AXUIElement`,
  `AXIsProcessTrusted`, `CGEventPost`, `CGDirectDisplay`, `SCStream` or `NSXPCConnection` in the
  shell).
- `docs/ui/UI-BEHAVIOUR.md` — focus order, key equivalents, VoiceOver labels and announcements, and
  pointer/drag rules; §4 forbids a global chord or event tap, and §7 limits drag to the HUD grip and
  the preview title bar and gives the shell no right-click menu.

RE11 owns these blocks and verifies them by review; there is no automated docs gate (removed
2026-12-21) (`RT117` writes the blocks). Do not add, rename or remove a UI document;
the subset and change process are `docs/PROJECTPLAN.md` §2.3.

1. `${HOME}/.agents/rules/global-hard-rules.md` — no hallucination, never defer work, no AI
   attribution in commits or PRs.
2. `${HOME}/.agents/rules/coding-guidelines.md` — lean TDD, the single 90% gate, the four test
   categories, the mocking rule, the Rust rules.
3. `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` — RS-1…RS-24; RS-7 (unsafe/Miri), RS-9 (test
   names), RS-13 (coverage), RS-14 (tests first), RS-15 (test placement).
4. `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLECODE.md`,
   `CODINGSTANDARDS-SIMPLELANG.md`, `CODINGSTANDARDS-COPYRIGHT.md`.
5. `docs/PROJECTPLAN.md` — §1.2 (scope and change control), §2.1 (RE4 register row), §2.2 (RE4
   deliverables), §3 Phase 4 (Entry/Prove/Exit), §4 RE4 (`RT35`–`RT47`, the exact task text), §5.1
   (TDD and coverage), §5.2 (merge gate), §5.3 (security), §5.7 (WBS traceability), §5.8 (budgets),
   §6 (PR-1, PR-2, PR-9, PR-13, PR-14, PR-15), §7.1 (`M4`), §7.3 (open and blocking decisions).
6. `docs/ARCHITECTURE.md` — §1.1 (RD-5 observation binding, RD-6 background cursor-safe input,
   RD-11 identifiers, RD-13 `drag_paths` envelope, RD-20 golden host, RD-21 macOS 27.3 grant path,
   RD-22 fine-grained permission posture), §4.1 (crate rules), §4.2 (engine pipeline), §4.4
   (platform traits), §5.1 (wire contract), §5.2 (observation/burst rules), §6 Flow 3 (observe, act,
   verify), §7.2–§7.4 (containment and edge verification), §7.7 (no silent fallback).
7. `docs/DESIGN.md` — §2.2 (port order, input is step 6), §2.3 (disposition and divergences), §3.1
   (crate graph), §3.2 (target layout: `cu-core/src/input/`, `cu-macos/src/input.rs`,
   `skylight.rs`, `ctxmenu.rs`, `cu-service/src/handlers/`), §3.4 (no async runtime; callbacks resolve
   channels), §3.5 (feature flags and the RD-18 tracker link), §5.1–§5.4 (threads, invariants,
   cancellation, backpressure), §6.3 (tool messages), §6.5 (shapes), §6.7 (serialization pitfalls),
   §7 (error taxonomy and retry), §8.1–§8.3 (tiers, coverage, golden host), §11 (Q1, Q4, Q14, Q15
   — context only; none is yours to resolve).
8. `docs/PARITY.md` — §Oracle pin, §Fidelity classes (input event traces are `semantic` with declared
   tolerances; exact strings are `bytes`), §4 (result envelope: `res01`, `res02`, `res06`, `res07`),
   §7 Input semantics (all 24 rows — the contract you must reproduce), §Divergences D-19/D-20,
   §Unverified register (`U-17` retired, `U-18`, `U-29`–`U-36`, `U-50`), §Blocking (B-5 resolved by RD-19/D-22), §Capture and
   promotion (the five-step flip rule).
9. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.1 (runner labels and O-13's TCC lane), §2.2
   (toolchain pins), §3.1 (`ci.yml` jobs and the `Gate success` aggregator), §4.1–§4.5 (the ordered
   gate, coverage discipline, PR requirements, branch protection), §9 (local gate), §11 (O-13).
10. `docs/source-inventory.md` — §Control plane: Burst context (134–141); §Tool engine: Dispatch
    (158–192), Per-tool contracts (194–217: the input rows are 205–215), Result contract (241–264);
    §Observation & screenshots: Snapshot store (118–132, the binding you consume); §Input plane
    (363–426: Substrate, Shared entry contract, Per-tool behaviour, Context-menu recovery, Pending
    editor writes); §Gaps 13, 15, 18, 21, 22, 28, 40, 41, 43.
11. `docs/KIMICU-HOW-IT-WORKS.md` — §6 tool execution (196–347) and §7 input injection (348–365).
12. `docs/REA-FINDINGS.md:68-85` — the imported private/sensitive symbols: `CGEventPostToPid` (never
    `CGEventPost`), the SkyLight `dlopen`/`dlsym` fact, 27 symbols.
13. `docs/spikes/06-input-injection.md` — the `CGEventPostToPid` link proof and the `ENTRY: RE4`
    live-injection requirement. `docs/spikes/00-README.md` — the probe status table.
    `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md` — the RD-20
    adopted golden host and the grant state.
14. `docs/ANTON-CU-DESIGN-AND-FLOW.md` §7 (426–453) — the input-injection design narrative.
15. `docs/runbooks/permissions-and-tcc.md` §1–§4 (including §1a, macOS 27.3 app-control grants) and
    §7 — the grant procedure (System & App Protection Override `+` → **Choose App** for per-app
    scoping, never **Bypass System Protections**; RD-21, RD-22); never edit `TCC.db`, use a
    `tccutil` grant path or `sudo`. `docs/runbooks/local-development.md` §3 — the local gate.
16. **Warning — no source tests exist and no fixture tree exists yet.** `docs/PARITY.md` §F-7 records
    that the source repo has no test suite, no golden transcript and no `REQUIREMENTS.md` (the target
    register is `docs/REQUIREMENTS.md`). The source-side
    oracle is the pinned binary plus the committed artifacts (`artifacts/kimicu-uds-protocol.json`,
    `artifacts/tool-schemas.json`, `artifacts/tool-dispatch-table.json`, `artifacts/key-functions.txt`).
    The `docs/re/` notes and pseudo-C are a local-only, gitignored aid: read them when present, but
    they are not required. If `docs/re/` is absent, use `artifacts/`, `fixtures/` and
    `docs/source-inventory.md`. Do not look for a source test, do not claim one as evidence, and do
    not create a self-asserting round trip.
17. **Source-oracle files (optional; `docs/re/**` is local-only and gitignored).** Per tool, read the
    note and the pseudo-C together when `docs/re/` is present:
    - `docs/re/notes/click.md`, `docs/re/pdg/click.c`
    - `docs/re/notes/type-text.md`, `docs/re/pdg/type-text.c`
    - `docs/re/notes/press-key.md`, `docs/re/pdg/press-key.c`, `docs/re/pdg/pdg-keysegments.c`
    - `docs/re/notes/scroll.md`, `docs/re/pdg/scroll.c`
    - `docs/re/notes/set-value.md`, `docs/re/pdg/set-value.c`
    - `docs/re/notes/select-text.md`, `docs/re/pdg/select-text.c`
    - `docs/re/notes/secondary-action.md`, `docs/re/pdg/secondary-action.c`,
      `docs/re/pdg/pdg-perform_ctx.c`
    - `docs/re/notes/paste.md`, `docs/re/pdg/paste.c`
    - `docs/re/notes/drag.md`, `docs/re/pdg/drag.c`
    - `docs/re/notes/drag-paths.md`, `docs/re/pdg/drag-paths.c`
    - `docs/re/notes/pending-writes-assess.md`, `docs/re/notes/pending-writes-is-replay.md`,
      `docs/re/pdg/pending-writes-assess.c`, `docs/re/pdg/pending-writes-is-replay.c`
    - `docs/re/notes/ctxmenu-init.md`, `docs/re/notes/ctxmenu-start.md`,
      `docs/re/notes/ctxmenu-maintain.md`, `docs/re/notes/ctxmenu-stop.md` and the matching
      `docs/re/pdg/ctxmenu-*.c`
    - `docs/re/notes/burst-context-decide.md`, `docs/re/notes/burst-context-ttl.md`,
      `docs/re/pdg/burst-context-decide.c`, `docs/re/pdg/burst-context-ttl.c`
    - `docs/re/notes/activate-window.md`, `docs/re/pdg/activate-window.c` — read for the `in19` row
      that `RT47A` closes (minimal `effect` and `verified` slots only; do not rewrite activation).
    - `docs/re/pdg/pdg-signed_keyboard.c` — the signed-keyboard path.
18. **Source-oracle tests (exact paths).** There are none. The gate tests are the target tests named
    in `docs/PARITY.md` matrix 7: `in01`–`in24` (`-P integration|functional|unit: in::in<nn>_<name>`).
    The fixtures you author are listed in the Mission. A fixture is evidence only when the source-side
    assertion was recorded before the file was written.

If a required file named above is missing at the revision you start from, stop and report it. The
`docs/re/**` entries in item 17 are the only optional ones. Do not substitute a similarly named file.

## Mission

Deliver the input plane in this order. Each task is a single `tdd-rust-writer` unit unless the entry
says otherwise; implement the task exactly as `docs/PROJECTPLAN.md` §4 RE4 states it, with the
acceptance below as the means of proof.

1. **RT35 — Input substrate [PORT] — `RFR-9`.** Build pid-scoped `CGEventPostToPid` delivery
   (`crates/cu-macos/src/input/post.rs`), the SkyLight `dlopen`/`dlsym` bundle with 9 named symbols
   of the 27-symbol contract (11 names unresolved, per Gap 42; `SYMBOL_CONTRACT_SIZE=27`,
   `UNRESOLVED_SYMBOL_COUNT=11`; `crates/cu-macos/src/skylight.rs`), the optional signed-keyboard path, and typed
   degradation on a missing symbol. Acceptance: `in01_post_to_pid_only` red first and green; a static
   test finds no `CGEventPost(`, no IOHID and no cursor warp; a missing SkyLight symbol returns a
   typed failure and never a global post; the cursor never moves in the integration trace; the
   `ENTRY: RE4` proof (harmless post observed, no-grant refusal recorded) is committed. Record the
   fixed `tcc-integration` selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17 grant-dependent
   rows; `in18` excluded — RT08's availability-gate test) in `docs/CI-AND-RELEASE.md`
   §2.1/§3.1/§11; **no `.github/workflows/ci.yml` edit** and no job (the lane is not a job in
   `ci.yml` today — O-13) — see Validation gate.
   UI contract: `docs/ui/UI-DATA-MAP.md` §7 (the shell carries no `CGEventPost`) and
   `docs/ui/UI-BEHAVIOUR.md` §4 (no global chord or event tap) — pid-scoped posting is the only
   delivery path, and no global input path is added.
1a. **RT35A — `OkResult` result type [PORT] — `RFR-9`.** Create `cu-core::result::OkResult` from
    the captured `result/okresult-fieldset.json` fixture, implement `res01_okresult_field_set` and
    `res02_result_semantics`, and close `U-15`. Acceptance: `res::res01_okresult_field_set` and
    `res::res02_result_semantics` red first and green; the field set matches the static
    re-disassembly fixture (18 coding keys, `ax_error` singular, no invented `value`); `res01` flips
    `unverified` → `match` and `res02`'s target is `cu-core/src/result.rs::OkResult` (no separate
    `Outcome` type).
2. **RT36 — Input preflight [PORT] — `RFR-9`.** Build `crates/cu-core/src/input/preflight.rs`
   (`bad args` collapse, AX/permission gate with `PermissionRecovery`, `prepareExplicitActionWindow`)
   and `crates/cu-core/src/input/pending_writes.rs` (tags 0–4, scope with launch date, `format ==
   "text"` continuation, `isReplay` clear asymmetry). Acceptance: `in02_decode_and_gate` and
   `in20_pending_editor_ladder` red first and green; a relaunched app starts clean; continuation
   requires an `edit` with `format == "text"`; every caller returns the preflight failure verbatim.
   UI contract: `docs/ui/UI-DATA-MAP.md` §6 — the `desktop_access_denied` and `approval_required`
   `error_code`s the preflight returns are rendered by the shell as copy; the service returns them
   verbatim and never decides a permission for the UI.
3. **RT37 — `click` [PORT] — `RFR-9`.** Build channel validation before input, the auto route order,
   explicit-channel bypass, indexed AX press, anchor/burst validation, delivery, verification and the
   no-auto-repeat rule (`crates/cu-core/src/input/click.rs`, `crates/cu-macos/src/input/click_deliver.rs`,
   `crates/cu-core/src/input/verify.rs`). Acceptance: `sch08_click` is already green from RT17 — keep
   it green; `in03_click_routing_order` and `in24_no_auto_repeat` red first and green; the 41-byte
   error `channel must be auto, skylight, or public` is exact; an unconfirmed effect is
   `ok:true, verified:false, effect:"unverifiable"` and is not retried; delivery timing is
   fixture-gated by `input/click-delivery.json` (`U-29`) — captured 2026-12-18, and the `in04`
   gate test landed 2026-12-18 (row `match`, `U-29` closed; no `BLOCKING:`): `count` pairs with
   `click_state` 1..=`count`, hover delay before the first down, hold delay between click pairs;
   reply `ok:true, verified:false, verification_required:"accessibility_or_screenshot",
   effect:"unverifiable", used_backend:"background_targeted"`, `window_id` when supplied.
4. **RT38 — `type_text` [PORT] — `RFR-9`.** Build the pre-read, adaptive write, raw → normalised →
   placeholder-stripped verification, one AX redelivery plus 1.2 s re-read, and the `verified`,
   `verification_required`, `used_backend` and `editor_write_diagnosis` fields
   (`crates/cu-core/src/input/type_text.rs`). Acceptance: `sch09_type_text` is already green from
   RT17 — keep it green; `in05_type_verify_ladder` red first and green; failure never clears the
   field or raises the app; a coordinate input that cannot verify adoption skips auto-submit.
5. **RT39 — `press_key` [PORT] — `RFR-9`.** Build Unicode-whitespace tokenisation, single/batch
   routing by token count, the `space` spelling, ordered batch dispatch, menu-command shortcuts as
   menu items, the open-panel baseline and verified Select All for `ctrl+a`
   (`crates/cu-core/src/input/press_key.rs`, `crates/cu-macos/src/input/key_batch.rs`). Acceptance:
   `sch10_press_key` is already green from RT17 — keep it green; `in06_key_tokenisation_and_routing`
   red first and green; background is the default and `activate:true` is the only raise path;
   `input/key-batch-timing.json` (`U-30`) is captured 2026-12-18 and the `in07` gate test landed
   2026-12-18 (row `match`, `U-30` closed; no `BLOCKING:`): `KEY_HOLD=100 ms` down→up,
   `INTER_KEY_GAP=70 ms`, pure batch result `ok:true`, `verified:false`,
   `verification_required:"screenshot"`, message `delivered N keys in order: <tokens>`, no
   `effect`/`used_backend`.
   UI contract: `docs/ui/UI-BEHAVIOUR.md` §4 — panel chords are local and never global; `press_key`
   routing adds no `RegisterEventHotKey` and no event tap.
6. **RT40 — `scroll` [PORT] — `RFR-9`.** Build the `<0.002` occlusion test, the park/focus/resolve
   path, the 0.8 s sleep, scroll, lease release and unpark-on-error, plus the pinned worker errors
   (`crates/cu-core/src/input/scroll.rs`). Acceptance: `sch11_scroll` is already green from RT17 —
   keep it green; `in08_scroll_park_and_thresholds` red first and green; unpark runs on the error
   path; `scroll needs {index} or {x,y}` is exact.
7. **RT41 — `set_value` [PORT] — `RFR-9`.** Build the native-sheet fast path, CEF role re-dispatch as
   `type_text`, staged Electron replacement, non-Electron focus-click plus `AXValue`, and the
   2.0 s/0.1 s readback with the exact mismatch text (`crates/cu-core/src/input/set_value.rs`).
   Acceptance: `sch12_set_value` is already green from RT17 — keep it green;
   `in09_set_value_readback` red first and green; the Electron order is fixture-gated by
   `input/set-value-electron.json` (`U-31`) — captured 2026-12-18 against Tabby (Electron 43.7.0,
   bundle `org.tabby`, pid 1276, Settings → Config file `AXTextArea` index 94, value
   `"anton-conformance"`, editor closed without saving): the staged default path is Clear→Type and
   reports `ok:true`, `verified:true`, `used_backend:"background_menu_paste"`,
   `foreground_changed:false`; legacy `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0` is FocusClick→AxValueWrite
   (`used_backend:"ax_value"`); the `in10` gate test landed 2026-12-18; the row remains residual
   `unverified` (`U-31`; the production `MacSetValueHost::system` electron callbacks return
   `PlatformError::Unavailable`; fixture and gate test present; owner: RE4 follow-up / RE10);
   no `BLOCKING:`; a mismatch is reported, never blindly retried.
8. **RT42 — AX element actions [PORT] — `RFR-9`.** Build `select_text` (text wins over range,
   `start`+`length`, `{ok:true}` only) in `crates/cu-core/src/input/select_text.rs` and
   `perform_secondary_action` (three-pass action match, native-sheet guard, same-window ownership,
   ~400 ms menu verification with `unverifiable`) in `crates/cu-core/src/input/secondary_action.rs`.
   Acceptance: `sch13_perform_secondary_action` and `sch14_select_text` are already green from RT17
   — keep them green; `in11_select_text_semantics` and `in12_secondary_action_menu` red first and
   green; `selected_text` stays nil (`res07`/U-18 is not your row); the menu-not-observed text is
   byte-exact.
9. **RT43 — `paste` [PORT] — `RFR-9`.** Build format lowercasing and allow-list, window precedence,
   live text-focus ownership, snapshot value/selection capture, renderer preparation within depth 64,
   identity revalidation and delivery (`crates/cu-core/src/input/paste.rs`,
   `crates/cu-macos/src/input/paste_deliver.rs`). Acceptance: `sch16_paste` is already green from
   RT17 — keep it green; `in13_paste_precedence_and_format` red first and green; the format error is
   exact; delivery and clipboard restore are fixture-gated by `input/paste-delivery.json` (`U-32`)
   — captured 2026-12-18 and the `in14` gate test landed 2026-12-18 (row `match`, `U-32` closed; no
   `BLOCKING:`): successful post retains the temporary clipboard and returns `ok:true`,
   `verified:false`, `verification_required:"accessibility_or_screenshot"`,
   `effect:"unverifiable"`, `used_backend:"background_clipboard_paste"`, `window_id`, message
   `paste completion was not observed; temporary clipboard retained; observe before continuing`;
   clipboard restored on write/post failure; a focus loss refuses instead of pasting elsewhere.
10. **RT44 — `drag` [PORT] — `RFR-9`.** Build the title-bar gate (inside the window,
    `dy ≤ min(height, 56.0)`, corner and 29-role rejections), `AXPosition` write, 50 ms wait, ≥2.0 pt
    two-axis verification and synthetic fallback reporting `used_backend:"background_targeted"`
    (no `effect` key) (`crates/cu-core/src/input/drag.rs`, `crates/cu-macos/src/input/drag_deliver.rs`).
    Acceptance: `sch15_drag` is already green from RT17 — keep it green;
    `in15_drag_titlebar_gate` red first and green; the synthetic path is fixture-gated by
    `input/drag-synthetic.json` (`U-33`) — captured 2026-12-18 (fixture records left-down, three
    dragged moves (type 6) and left-up) and the `in16` gate test landed 2026-12-18; the row
    remains residual `unverified` (`U-33`; the production `MacDragHost::system` synthetic path
    returns `PlatformError::Unavailable`; fixture and gate test present; owner: RE4 follow-up /
    RE10 parity audit; no `BLOCKING:`): `ok:true`, `verified:false`,
    `used_backend:"background_targeted"` (no `effect`), `verification_required:"screenshot"`,
    message `drag events delivered; target movement is not verified — call get_app_state to check
    the result`; a failed move never reports success.
    UI contract: `docs/ui/UI-BEHAVIOUR.md` §7 — drag exists only on the HUD grip and the preview
    title bar; the tool's title-bar gate follows the same "title bar, not the whole window" rule.
11. **RT45 — `drag_paths` [PORT] — `RFR-9`.** Build full preflight, 2.0 s anchor freshness, the
    default-on cursor guard with 0.1 s re-sampling, front-gated activation, per-stroke limits and
    non-rollback mid-batch abort (`crates/cu-core/src/input/drag_paths.rs`). Acceptance:
    `sch17_drag_paths` is already green from RT17 — keep it green; `in17_drag_paths_cursor_guard`
    and `res::res06_drag_paths_envelope` are red first and green; the result carries
    `delivered`/`total`/`ms` and the top-level `ok` fixed by RD-13/D-20 (`res06`; U-17 stays
    retired); a button-down or cursor intrusion refuses.
12. **RT46 — Context-menu recovery [PORT] — `RFR-9`.** Build the 2.5 s deadline, the
    SPI/identity/front-window/button gates, the annotated-session listen-only tap, 20 ms maintenance
    and idempotent stop (`crates/cu-core/src/input/context_menu.rs`, `crates/cu-macos/src/ctxmenu.rs`).
    Acceptance: `in21_context_menu_recovery` red first and green; the tap predicates (type `0x15`,
    field `0x40 = 0xf102`, field `0x49 = pid`, field `0x47` non-zero) are exact; a cursor move ≥1.0 pt
    or a button press aborts.
    UI contract: `docs/ui/UI-BEHAVIOUR.md` §7 — the shell has no right-click menu and the only context
    menu is the system text menu; recovery targets app menus and adds no shell context menu.
13. **RT47 — Burst context [PORT] — `RFR-9`.** Build the decision ladder, tag set 0–8, invalidation
    mask, reuse refresh and `ANTON_CU_BURST_CONTEXT_MS` default 2000 ms
    (`crates/cu-core/src/input/burst.rs`). Acceptance: `in22_burst_decision_ladder` and
    `in23_burst_verify_after` red first and green; tag 3 does not invalidate and is fixture-gated by
    `input/burst-tag3.json` (`U-36`); the clock source is fixture-gated by `input/burst-clock.json`
    (`U-50`) and a mismatch is a finding, not a guess.
13a. **RT47A — `activate_window` effect literal [PORT] — `RFR-9`.** Add the minimal
    `effect: Option<String>` and `verified: Option<bool>` slots to `activate_window::Result`
    (DEC-4; the captured wire fixture carries `"verified": true`), correct the `docs/PARITY.md`
    `in19` path cells (`cu-core::tools::activate_window` /
    `crates/cu-core/src/tools/activate_window.rs`), and capture the runtime golden-host UDS wire
    probe for `input/activate-window-effect.json`; never encode a decompiler artefact. Acceptance:
    both slots are serialized and tested; both wrong path cells are corrected; the runtime probe
    was captured 2026-12-18 and its wire reply carried no `effect` key (`ok:true`, `verified:true`,
    `used_backend:"foreground_targeted"`, `foreground_changed:false`) and the 19-byte
    `content_mismatch\0\0\0` literal was not observed; the `in19` gate test landed 2026-12-18, so
    `in19` reads `match` and `U-35` is closed (no `BLOCKING:` remains).

**Epic exit.** `in01`–`in17`, `in19`, `in20`–`in24` and the three `res::` tests (`res01`, `res02`, `res06`)
are green in the default gate; all 23 of RE4's `in::` rows are present (`in04`, `in07`, `in10`,
`in14`, `in16`, `in19` landed 2026-12-18 — all six runtime fixtures were captured 2026-12-18, U-31
`set-value-electron` against Tabby; no fixture invented): `in04`/`in07`/`in14`/`in19` read `match`
(U-29/U-30/U-32/U-35 closed), while `in10`/`in16` remain residual `unverified` (U-31/U-33: the
production `MacSetValueHost::system` electron callbacks and `MacDragHost::system` synthetic path
return `PlatformError::Unavailable`; fixtures and gate tests present; owner: RE4 follow-up / RE10
parity audit); the six gate tests are in the default gate and 26/26 owned gate tests are present
(23 `in::` + 3 `res::`); `in18` is `fixed` by D-22/RD-19 and U-34 is retired (RT97 implements the
release-gated tap); `in19`/U-35 is folded into `RT47A`; its runtime wire probe was captured
2026-12-18, the reply carried no `effect` key (`ok:true`, `verified:true`,
`used_backend:"foreground_targeted"`, `foreground_changed:false`) and the 19-byte `content_mismatch`
literal was not observed, and `in19` landed 2026-12-18 (`match`, `U-35` closed).
`U-36` and `U-50` are closed by static fixtures, `U-15` by RT35A; 3 static epic fixtures are
authored + 6 runtime fixtures captured (44 total in the manifest); the static scan shows no
`CGEventPost(`, no cursor warp and no IOHID;
the editor ladder, `drag_paths` and context-menu exit conditions hold; coverage is ≥90/90 with
non-zero counts; no `todo!()` remains. No `BLOCKING:` remains open; the two residual rows
(`in10`/`in16`) are recorded `unverified` with fixtures and gate tests present, and the
`tcc-integration` selector definition is 17/17 rows present (still not a `ci.yml` job — O-13).

**Entry condition.** Phase 2 and Phase 3 Exit are merged; `docs/spikes/06-input-injection.md` records
`PASS` + `ENTRY: RE4`; the RD-20 golden host (macOS 27.3 (build 26C60) arm64; accepted deviations
from the macOS 14 recipe are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed
display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06
items; macOS 14 remains the deployment floor;
`docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`) holds the
Accessibility app-control grant under Privacy & Security → System & App Protection Override via `+` →
**Choose App** for the signed app (per-app scoping; **Bypass System Protections** is never
instructed, requested, required or relied on — RD-21, RD-22); below macOS 27.3 the guide opens the
legacy Accessibility pane. The grant is held by a signed bundle launched via
LaunchServices because a shell child is attributed to its responsible process; Input Monitoring
remains advisory, not core, and its state is recorded; every fixture-gated row is committed or
recorded `unverified` with its named fixture; `scripts/fixtures-verify.sh` passes;
`crates/cu-core/src/result.rs`, the six core traits (RT09) and the RT23 binding exist; `OkResult`
is created by `RT35A` from the captured fixture. If any is false, stop with `BLOCKING:` naming it.

**Gate-test inventory (frozen ids, `docs/PARITY.md` matrix 7).** RE4 owns 23 `in::` rows:
`in01_post_to_pid_only`, `in02_decode_and_gate`, `in03_click_routing_order`,
`in04_click_delivery_timing`, `in05_type_verify_ladder`, `in06_key_tokenisation_and_routing`,
`in07_key_batch_timing`, `in08_scroll_park_and_thresholds`, `in09_set_value_readback`,
`in10_set_value_electron_path`, `in11_select_text_semantics`, `in12_secondary_action_menu`,
`in13_paste_precedence_and_format`, `in14_paste_delivery`, `in15_drag_titlebar_gate`,
`in16_drag_synthetic_fallback`, `in17_drag_paths_cursor_guard`, `in19_activate_effect_literal`,
`in20_pending_editor_ladder`, `in21_context_menu_recovery`, `in22_burst_decision_ladder`,
`in23_burst_verify_after`, `in24_no_auto_repeat`. Not RE4's: `in18_debug_tap_availability`
(RT08/RT97, RE10). `RT35A` also owns `res01_okresult_field_set` and `res02_result_semantics`;
`RT45` owns `res06_drag_paths_envelope`. Do not mint a test id outside matrix 7.

**Two row sets.** All present `in::` and `res::` rows run in the default gate on every PR. The
`tcc-integration` overlay is 17 grant-dependent `in::` rows: `in01`, `in04`–`in17`, `in19` and
`in21` — all 17 of RE4's own `in::` rows that need the grant (`in18` excluded — RT08's
availability-gate test at `crates/cu-core/tests/integration/in.rs:67`; RT97/RE10 is only the tap
body; `in19` is RT47A's). Six of RE4's rows are default-run only and never enter the TCC lane:
`in02`, `in03`, `in20`, `in22`, `in23` and `in24`. The count assertions measure different sets:
23 present `in::` + 3 present `res::` = 26 present of 26 owned (including the six
fixture-gated rows `in04`/`in07`/`in10`/`in14`/`in16`/`in19`, whose gate tests landed 2026-12-18:
`in04`/`in07`/`in14`/`in19` read `match`, while `in10`/`in16` remain residual `unverified` because
their production macOS seams return `PlatformError::Unavailable`; selector definition = 17, all 17
of those rows present; still not a `ci.yml` job — O-13).

## Rules of engagement

**Plan mode first.** Produce a plan before writing code. The plan names, per task: the files to
create, the exact test ids, the fixture path(s), the parity rows to flip, the OPEN decisions consumed,
the CI filter expression, and the PR shape. It also states the serial order and the compile unit for
each write. Do not write production code until the plan is accepted.

**Topic branch.** `topic/re4-input-plane`, cut from `main` after Phase 2 and Phase 3 Exit. One PR for
the epic. Never commit to `main`. The branch is green at every push.

**Per-task agent tags and serial writes.** Each task carries its writer in the sheet: every task,
including `RT35`, `RT35A`, `RT47A`, is `tdd-rust-writer`. One writer at a time within a compile
unit — crate, module, project — and parallel only across disjoint units. `cu-core`, `cu-macos` and
`cu-service` are separate compile units; a task that edits both `crates/cu-core/src/input/…` and
`crates/cu-macos/src/input/…` is executed serially by its one writer. There is **no
`.github/workflows/ci.yml` edit and no `config-writer`**: the fixed `tcc-integration` selector is
recorded in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 by the epic owner (no job; not a job in
`ci.yml` today — O-13).

**Frozen ids.** `RT35`–`RT47` plus the folded `RT35A` and `RT47A` are frozen; `RFR-9` is defined
once in `docs/PARITY.md` §RFR register and cited, never redefined. Do not renumber, alias or
reorder. A new task is a letter suffix on its parent task; a new trace takes the next free number
only if a new `RFR` is ever added, and no existing id is renumbered. A task maps to exactly one
epic. Wire-visible names — tool names, result keys,
error codes, env keys, filenames — are stored verbatim from the pin unless an RD renames them; a
rename is a registered divergence, never a quiet edit.

**`OPEN:` and `BLOCKING:`.** `OPEN: <question> — <options> — <evidence>`: the source tree does not
settle it. Pick the option the source behaviour and repo constraints imply, record the choice and its
evidence in the PR body, and update any changed contract in the same PR. `BLOCKING: <decision or
dependency> — <exact decision needed>`: not resolvable from the repo. Stop the epic, leave the branch
green at the last completed task, and report it. Never guess or stub. Three OPENs are listed in the
sheet §12: OPEN-1 (input env-key prefix), OPEN-2 (FFI binding strategy) and OPEN-3 (shared
`set_value` normaliser). OPEN-1 is resolved: the input keys take the `ANTON_CU_` prefix —
`ANTON_CU_SIGNED_KEYBOARD`, `ANTON_CU_SET_VALUE_AXWRITE_FIRST`,
`ANTON_CU_DRAG_PATHS_CURSOR_ABORT` and `ANTON_CU_TAP_MOUSE_ONLY` — under RD-11; the `KIMI_CU_*`
literals stay in `docs/PARITY.md` §7 and `docs/source-inventory.md` as provenance and are not
aliased. OPEN-2 changes a contract and is recorded in the PR body; OPEN-3 is local to RT38/RT41. A
fixture that cannot be captured is a `BLOCKING:` naming the row, the fixture and the dependent task.

**Do not invent APIs.** Mirror the source names and semantics: symbol names, argument order
(`CGEventPostToPid(pid, event)` — pid first), exact error strings, byte counts, timeouts, tag
numbers and the decision-ladder order. If the pinned evidence does not expose a body, implement the
settled part, keep the row `unverified` until its fixture exists, and record what remains unknown.
Do not invent an error code outside the observed catalogue, a retry, a tolerance or a fallback.

**Scope discipline.** Do not build `debug_tap` (RT97/RE10), `activate_window` activation logic
(RT25/RE2), tool schemas (RT17/RE2), `res07`/U-18 or the rest of the result-envelope matrix 4,
dispatcher gate order, cancellation latch or deadline (RT48/RT49), the MCP front-end (RT54), the
shell (RE6), recording (RE8) or release work. `RT35A` owns `OkResult` + `res01`/`res02` here.
Do not edit `crates/cu-core/src/tools/*.rs` except `RT47A`'s minimal `effect: Option<String>` and
`verified: Option<bool>` slots on `activate_window::Result`; consume its `Args` types. Do not add a workflow, a job, a required
context, a `paths:` filter or a step-level `if:` (no `ci.yml` edit; the `tcc-integration` selector
is recorded in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11).

## Development standards

- **Edition and toolchain.** Edition 2024; `rustc 1.100.0`; MSRV from `[workspace.package] rust-version`
  in the root `Cargo.toml`; branch coverage on dated `nightly-2026-12-01` with `llvm-tools-preview`.
  A stable-toolchain coverage run measures line only and is the false green this gate exists to catch.
- **Unsafe.** `#![forbid(unsafe_code)]` at the root of `crates/cu-core` and `crates/cu-service`.
  `cu-macos` carries the workspace `unsafe_code = "deny"` and confines FFI to one `ffi`/`sys` module
  marked `#[expect(unsafe_code, reason = "CoreGraphics/SkyLight FFI per RD-6")]`; each operation gets
  its own `// SAFETY:` naming the precondition, the guarantee and the consequence of violation. The
  only justification accepted is the FFI requirement in RD-6 and the link proof in
  `docs/spikes/06-input-injection.md`. Miri cannot call foreign functions; pure-logic `unsafe` is
  Miri-run, FFI is covered by the integration trace and the static scan.
- **No panics.** No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!` or `unreachable!` in
  library code. Tests use exact assertions (`assert_eq!`, `assert!(matches!(..))`), never a lone
  `is_ok()`.
- **Error types.** `cu-core::error::ToolFailure` and `PermissionRecovery` for preflight; the existing
  `cu-core::result::OkResult` for outcomes. Exact strings are bytes; assert them byte-for-byte.
  A typed failure never degrades to a less safe path.
- **No async runtime.** Blocking platform calls on the owning thread; a platform callback resolves a
  channel and never runs engine code on its own thread. Cancellation is an atomic flag plus the
  platform stop call; poll it inside input loops; cancel wins over the deadline. The completion latch
  stays RE5's.
- **Clocks and crypto.** Use the `cu-core::clock` trait for every TTL and budget; inject it in tests.
  No cryptography in this epic.
- **TDD placement and naming.** Unit tests in `src/**/tests.rs`; other tiers in
  `tests/<category>/main.rs` (RS-15). Function names are the frozen ids
  (`in01_post_to_pid_only` … `in24_no_auto_repeat`); the frozen selector wins over a path convention,
  and any mapping is recorded in the PR body. No `#[ignore]`, no filter, no feature gate that is off
  in CI.
- **Dependencies.** Library first, exact pins, promoted on first use, `cargo machete` clean,
  `cargo deny` clean. Enforced bans: `std::net::{TcpListener, UdpSocket}` and `NWListener`,
  HTTP-server and telemetry crates, `serde_yaml`, `async-trait` in a covered crate, any async runtime.
  One exception is type-scoped: `TcpStream` and `NWConnection` are permitted only in
  `crates/cu-macos/src/safari_automation/`, under a module-level
  `#[allow(clippy::disallowed_types)]` citing RD-15 — one user-initiated client to the service's own
  `safaridriver` child, which binds nothing. `TcpListener`, `UdpSocket` and `NWListener` stay banned
  there and everywhere else; no second TCP path exists. A new crate records name, version, SPDX
  licence, source, `build.rs`/proc-macro/`unsafe` status and why `std` does not do the job.
- **Security.** Pid-scoped posting only; no global post, IOHID or cursor warp; a missing symbol,
  permission or stale reference fails typed. Do not log keystroke text, paste payloads, field values
  or window contents; diagnostics carry request id, method, error code and stage timings only.
- **Copyright.** `// SPDX-License-Identifier: <LICENSE>` on every new `.rs` file, using the value in
  the root `Cargo.toml`. No `LICENSE` exists at this revision; if the manifest has no licence value
  by RT35, stop with `BLOCKING:` rather than inventing one. `<!-- Copyright (c) 2026. All rights
  reserved. -->` on every new `.md` file.

## Validation gate

Run the local gate exactly as `docs/CI-AND-RELEASE.md` §9 lists it, then the epic assertions. Every
command must exit 0. Do not improvise a shorter gate.

```sh
#!/bin/sh
set -eu

cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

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

Epic-specific assertions:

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

# no global post, no IOHID, no cursor warp
test -d crates
if grep -RInE --include='*.rs' 'CGEventPost[[:space:]]*\(|CGWarpMouseCursorPosition|\bIOHID' crates/; then
  echo "FAIL: a global post, IOHID symbol or cursor warp exists (RD-6)"; exit 1
fi
test -n "$(grep -RIl --include='*.rs' 'CGEventPostToPid' crates/cu-macos/src)"

# no panic helper in input library code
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

CI: record the fixed `tcc-integration` selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17
grant-dependent rows; `in18` excluded — RT08's availability-gate test at
`crates/cu-core/tests/integration/in.rs:67`) in `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11. **No
`.github/workflows/ci.yml` edit** — the lane is not a job in `ci.yml` today (O-13). Add no job and
no required context. `Gate success` remains the only required check.

`scripts/fixtures-verify.sh` is the canonical name (`docs/PROJECTPLAN.md` RT07 and the Phase 0 Exit;
`docs/PARITY.md` §Capture). `RT07` commits that single path; never add a second script.

App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call
release-macos.sh, so no gate step depends on RT87.

## Definition of done

- All 15 tasks (`RT35`–`RT47` + `RT35A` + `RT47A`) are complete and every present named test is in
  the default run (26/26 gate tests: 23 `in::` + 3 `res::`; the six runtime-fixture-gated gate tests
  `in04`/`in07`/`in10`/`in14`/`in16`/`in19` landed 2026-12-18).
- Every landed parity row this epic owns reads `match` or `fixed`, except the two residual
  `unverified` rows `in10`/`U-31` and `in16`/`U-33` (production `MacSetValueHost::system` electron
  callbacks and `MacDragHost::system` synthetic path return `PlatformError::Unavailable`; fixtures
  and core-seam gate tests exist; owner: RE4 follow-up / RE10 parity audit): all other 21 `in::`
  rows read `match` (`in04`, `in07`, `in14`, `in19` closed 2026-12-18 with their captured runtime
  fixtures; `in18` is not claimed — it is `fixed` under D-22/RD-19) + the 3 `res::` tests
  (`res01`/`res02` `match`, `res06` `fixed` under D-20/RD-13); no fixture invented, no false green.
- `U-36` and `U-50` are closed by their static fixtures, `U-15` by `RT35A`; `U-34` is retired
  (D-22/RD-19); `U-29`, `U-30`, `U-32` and `U-35` are closed by their captured runtime fixtures and
  gate tests landed 2026-12-18 (U-35's captured wire reply carried no `effect` key —
  `used_backend:"foreground_targeted"`, `verified:true`, `foreground_changed:false` — and the
  19-byte `content_mismatch` literal was not observed; 6 runtime fixtures captured 2026-12-18, U-31
  against Tabby); `U-31` and `U-33` remain residual `unverified`; no open `BLOCKING:` remains.
- Coverage is ≥90% line **and** ≥90% branch with non-zero raw counts; no exclusion beyond
  `src/main.rs`; no `#[ignore]`, filter, feature gate or vacuous assertion.
- The full gate is green, including the static scan (no `CGEventPost(`, no IOHID, no
  `CGWarpMouseCursorPosition`; the only post is `CGEventPostToPid`) and the 23/3/17 count
  assertions (23 owned `in::` all present + 3 `res::`; selector definition 17 TCC rows, all 17
  present).
- The editor-write ladder refuses a pending write without a `format == "text"` continuation and never
  clears the field on failure; `drag_paths` refuses on cursor intrusion or button-down, does not roll
  back a mid-batch abort, and reports `delivered`/`total`; context-menu recovery aborts within 2.5 s
  on an identity, cursor or button-counter change.
- Crate READMEs: update the input section of `crates/cu-core/README.md` and
  `crates/cu-macos/README.md` if those files exist; their absence is not an RE4 deliverable and do not
  create one just to satisfy this line.
- No open `BLOCKING:` remains (`in04`/`in07`/`in14`/`in19` are closed; `in10`/`in16` remain residual
  `unverified` with fixtures and gate tests landed 2026-12-18, production macOS seams returning
  `PlatformError::Unavailable`; all 6 runtime fixtures were captured 2026-12-18, U-31 against Tabby);
  no `todo!()`/`unimplemented!()` exists in the input code. Every OPEN decision taken is
  recorded in the PR body with its evidence.

## Finish

Hand back:

- the branch `topic/re4-input-plane` and the PR link;
- the pinned toolchain used (`rustc 1.100.0`, edition 2024, MSRV value, `nightly-2026-12-01`), with the
  date the pins were verified;
- the stable seams for the next epic: the preflight entry, the pending-write ladder, the ten handler
  registrations, the `verify` outcomes and the burst/context-menu interfaces;
- parity evidence: the 23 `in::` + 3 `res::` rows owned (26/26 present: 23 `in::` + 3 `res::`; the
  six runtime-fixture-gated rows `in04`/`in07`/`in10`/`in14`/`in16`/`in19` landed 2026-12-18:
  `in04`/`in07`/`in14`/`in19` read `match`, `in10`/`in16` remain residual `unverified` because
  their production macOS seams return `PlatformError::Unavailable`; no open `BLOCKING:`), with old → new status, each
  fixture path + SHA-256, each test selector, the `cargo nextest` count and the `cargo llvm-cov`
  line/branch totals;
- the OPEN decisions taken (`OPEN-1`, `OPEN-2`, `OPEN-3`) with the evidence and the contract updates
  made in the same PR;
- the fixed `tcc-integration` selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17-row
  definition; all 17 rows present on this branch; still not a `ci.yml` job — O-13) and its record in
  `docs/CI-AND-RELEASE.md` §2.1/§3.1/§11 (no `ci.yml` edit/job).

If the epic is blocked: report the exact `BLOCKING: <decision/dependency> — <exact decision needed>`
line, the last green commit, the task and row it stops at, and the branch left green at the last
completed task. Do not hand back a partial epic as if it were complete.

---

<!-- Copyright (c) 2026. All rights reserved. -->
