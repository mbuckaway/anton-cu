# 21-parity-audit-input

**Probe:** RE10 `RT101` — Input parity audit plus the five production macOS input seam wirings (`U-31`, `U-33`, `U-51`, `U-52`, `U-53`).
**Status:** PASS — all audited input rows are green, the five seams are wired and covered by cu-macos-local tests, and matrix 7 has zero `unverified` rows.
**Run:** 2026-12-23 on branch `topic/re10-parity-hardening`.
**Evidence kind:** committed fixtures (hashed below), the pinned 0.7.10 recovery memo `docs/spikes/26-input-seam-recovery.md`, and a fresh default-profile nextest run.

## Commands and results

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS — no formatting difference |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS — no lint error (the pre-existing `cu-macos` manifest semver-metadata warning remains) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked` | PASS — rustdoc built with no warning |
| `cargo nextest run --locked -p cu-core -p cu-macos -p cu-service` | PASS — 4720 tests passed, 0 skipped |
| `cargo nextest run --locked -E 'test(/in04_click_delivery_timing\|in07_key_batch_timing\|in10_set_value_electron_path\|in12_secondary_action_menu\|in13_paste_precedence_and_format\|in14_paste_delivery\|in16_drag_synthetic_fallback\|in17_drag_paths_cursor_guard\|in18_debug_tap_availability\|in19_activate_effect_literal\|in22_burst_decision_ladder\|in23_burst_verify_after\|test_static_scan_forbids_global_post_warp_hid_and_hotkey/)'` | PASS — 13 tests run, 13 passed |
| `bash scripts/fixtures-verify.sh` | PASS — 57 fixtures verified, runtime 0.7.10 |

The exact audit test list and result:

```console
$ cargo nextest run --locked -E 'test(/in04_click_delivery_timing|in07_key_batch_timing|in10_set_value_electron_path|in12_secondary_action_menu|in13_paste_precedence_and_format|in14_paste_delivery|in16_drag_synthetic_fallback|in17_drag_paths_cursor_guard|in18_debug_tap_availability|in19_activate_effect_literal|in22_burst_decision_ladder|in23_burst_verify_after|test_static_scan_forbids_global_post_warp_hid_and_hotkey/)'
    Starting 13 tests across 10 binaries (4706 tests skipped)
    PASS ( 1/13) cu-core::integration r#in::in12_secondary_action_menu
    PASS ( 2/13) cu-core::integration r#in::in04_click_delivery_timing
    PASS ( 3/13) cu-core::integration r#in::in07_key_batch_timing
    PASS ( 4/13) cu-core input::burst::tests::r#in::in22_burst_decision_ladder
    PASS ( 5/13) cu-core::integration r#in::in16_drag_synthetic_fallback
    PASS ( 6/13) cu-core::integration r#in::in14_paste_delivery
    PASS ( 7/13) cu-core::integration r#in::in13_paste_precedence_and_format
    PASS ( 8/13) cu-core::integration r#in::in10_set_value_electron_path
    PASS ( 9/13) cu-core::integration r#in::in17_drag_paths_cursor_guard
    PASS (10/13) cu-core::integration r#in::in23_burst_verify_after
    PASS (11/13) cu-core::integration r#in::in19_activate_effect_literal
    PASS (12/13) cu-core::integration r#in::in18_debug_tap_availability
    PASS (13/13) cu-core tests::test_static_scan_forbids_global_post_warp_hid_and_hotkey
    Summary [0.059s] 13 tests run: 13 passed, 4706 skipped
```

## Fixture hashes

| Fixture | SHA-256 |
|---|---|
| `input/click-delivery.json` | `a271995ffdf886bef3c78c59f597dfbba16ff7e014280de335de5cfd1e06c339` |
| `input/key-batch-timing.json` | `3d75f11d3f2a3212e97aebf2d4a56cf7890d691fb9518ccecd185cfff7efebd7` |
| `input/set-value-electron.json` | `e10561d502bf175372c992aedaecea18b3519cee81603558329448be5cb9fb16` |
| `input/paste-refusals.json` | `bb187dc8d9faff9bdb2021d66b971f64dd616c57b4d05810503bd9c1633f0757` |
| `input/paste-delivery.json` | `1e311d9cd75376452d3871c54fce414dbae2a247840512ef0dccc87c71c97ed1` |
| `input/drag-synthetic.json` | `5d5ac5ae4bbfc84995b0d1b71129ec3123859e97b2ac53759743974c09d9fc30` |
| `input/drag-paths-stroke.json` | `f96a90f66a5cf9a8218adf54a5583ea6e6dfa7fd5d88b51cf0d08e5d86a4ef2f` |
| `input/secondary-action-menu.json` | `347bce37ecff01346ac3cd48e085713481cbf361989eefee2387bb8548315515` |
| `input/debug-tap-availability.json` | `ca1d2d60749c15b84f4748421d64035ec94d8c9f3e1fa54b3ee05957e705368e` |
| `input/activate-window-effect.json` | `b350cacc32c4d38ba019d967462233bb58abab92658988b2904087f3952f24f5` |
| `input/burst-tag3.json` | `ce6e6d335e130daa5eadf0dfdc37b19833a9cb5d7487e040404d22a7874b30a5` |
| `input/burst-clock.json` | `37d3aadf07f377ebf003a691f2192fbcae08155e745129f60a5e335897e03275` |

## Per-row status

| Row | Gate test | Fixture | Status | RD / D |
|---|---|---|---|---|
| U-29 | `in04_click_delivery_timing` | `input/click-delivery.json` | `match` | — |
| U-30 | `in07_key_batch_timing` | `input/key-batch-timing.json` | `match` | — |
| U-31 | `in10_set_value_electron_path` | `input/set-value-electron.json` | `fixed` | RD-29 / D-32 |
| U-32 | `in14_paste_delivery` | `input/paste-delivery.json` | `match` | — |
| U-33 | `in16_drag_synthetic_fallback` | `input/drag-synthetic.json` | `fixed` | RD-30 / D-33 |
| U-34 | `in18_debug_tap_availability` | `input/debug-tap-availability.json` | `fixed` | RD-19 / D-22 (unchanged) |
| U-35 | `in19_activate_effect_literal` | `input/activate-window-effect.json` | `match` | — |
| U-36 | `in23_burst_verify_after` | `input/burst-tag3.json` | `match` | — |
| U-50 | `in22_burst_decision_ladder` | `input/burst-clock.json` | `match` | — |
| U-51 | `in12_secondary_action_menu` | `input/secondary-action-menu.json` | `fixed` | RD-31 / D-34 |
| U-52 | `in13_paste_precedence_and_format` | `input/paste-refusals.json` | `fixed` | RD-32 / D-35 |
| U-53 | `in17_drag_paths_cursor_guard` | `input/drag-paths-stroke.json` | `fixed` | RD-33 / D-36 |

The gate tests now read the captured fixtures: `in12` reads `input/secondary-action-menu.json`, and
`in17` reads `input/drag-paths-stroke.json`. `in10`, `in13` and `in16` assert the production seam
contracts (staged Clear→Type, legacy `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0`, clear-failure propagation,
md/html allow-list and unbound focus-preparation refusal, forwarded `hold_ms`/`step_ms` and synthetic
failure propagation). The cu-macos-local tests drive the production closures through injected
boundaries, so they run without TCC grants.

## Five seam implementations

### U-31 `set_value.rs` — RD-29 / D-32

- `MacSetValueHost::system()` wires `electron_clear` to `electron_clear_with` and `electron_type` to
  `electron_type_with`.
- `electron_clear_with(pid, post_key)` posts `Cmd+A` (`keycode 0`, `FLAG_CMD = 0x00100000`) then
  `Delete` (`keycode 51`, flags `0`) to the passed pid.
- `electron_type_with(pid, value, post_key, post_text)` runs `keycode_text_segments` with an empty
  layout table and posts the exact UTF-16 text through `post_unicode_text`.
- Both helpers reject a non-positive pid with `PlatformError::Denied` and never call `activate_no_raise`
  or a global post. The staged Clear→Type order, legacy env `"0"` FocusClick→AxValueWrite path and
  readback verification remain unchanged. Timing constants stay pinned: 2.0 s readback deadline,
  0.1 s poll, 0.002 occlusion threshold, only `"0"` selects legacy.

### U-33 `drag_deliver.rs` — RD-30 / D-33

- `drag_plan(request)` freezes the fixture-pinned sequence: one left mouse-down (`type 1`, button 0,
  click-state 1) at `from`, `steps - 1` left-dragged moves (`type 6`, click-state 1) ending at `to`,
  and one left mouse-up (`type 2`, button 0, click-state 1) at `to`.
- Intermediate moves use `k / steps` fractions and the final move lands on `to`. `hold_ms` delays the
  first move and `step_ms` delays later moves. `DragRequest` carries `hold_ms`/`step_ms` from `Args`;
  `steps` defaults to 10 in `DragRequest::from_args`.
- `post_bg_drag_with` posts through `CGEventPostToPid` only (`crate::ffi::deliver_spec`) and rejects a
  non-positive pid. `deliver_bg_drag_with` keeps the SkyLight gate and the ordered
  `note_delivery` → `begin_activation` → post → `end_activation` span. The core result contract stays
  `ok:true`, `verified:false`, `used_backend:"background_targeted"` (no `effect`),
  `verification_required:"screenshot"`.
- `EventSpec::Drag` was added and maps to `CGEventCreateMouseEvent` type 6 with left button 0 and the
  click-state field.

### U-51 `secondary_action.rs` — RD-31 / D-34

- `native_sheet_blocked_with` checks the target element and its host window `AXSheets` state through
  `ffi::sheets_state`; a non-empty/attached sheet returns true. `MacSecondaryActionHost::system()`
  now returns `Some(true|false)` and never `None`.
- `semantic_pending_guard_with` calls the existing pending-editor-write guard with the target pid,
  window and launch date and the frozen `Operation::Other` payload, propagating any blocking result.
- `snapshot_exposes_open_menu` reports an open menu when a cached snapshot node has role `AXMenu`;
  `open_menu_raw_observation` maps it to raw 0/1. Both `observe_open_menu` and
  `observe_open_menu_raw` return `Some` in production.
- `wait_for_open_menu_to_appear` keeps 5 observes and 4 × 80 ms sleeps. The exact
  `native_sheet_guard` (18 B), 122 B child-sheet message, 70 B another-window message and 77 B
  `AXShowMenu delivered once; menu not observed — re-observe before continuing` tagged
  `unverifiable` (12 B) are pinned from `input/secondary-action-menu.json`.

### U-52 `paste_deliver.rs` — RD-32 / D-35

- `write_clipboard_for_format` keeps the `text`/`md`/`html` allow-list contract: only `text` writes
  the exact payload; `md`, `html` and unknown formats return `PlatformError::Unavailable` without
  calling the write callback. No pasteboard UTI set is guessed.
- The frozen target helpers `preparation_is_bound_frozen` (false),
  `complete_renderer_preparation_frozen` (no-op), `begin_activation_frozen` (false) and
  `end_activation_frozen` (no-op) are wired into `MacPasteHost::system()`. Core therefore refuses an
  unbound focus-preparation target with the 93-byte message and never claims renderer preparation.
- The `AXWebArea` ancestor depth 64 gate and `kAXErrorNoValue = -25212` stay pinned. The six refusal
  strings stay byte-exact from `input/paste-refusals.json`.

### U-53 `drag_paths_deliver.rs` — RD-33 / D-36

- `plan_stroke(path)` freezes the schema-level stroke contract: one left mouse-down at the first
  point, one left-dragged move to every later supplied point in order, and one left mouse-up at the
  last point. Intermediate waypoints dwell for `max(step_ms, 35 ms)`; two-point paths have no dwell.
  Every supplied waypoint is preserved even when `steps` is small.
- `deliver_stroke_with` posts each event to the passed pid through `CGEventPostToPid` and rejects a
  non-positive pid. `system_deliver_stroke` wires it to `ffi::deliver_spec` and `thread::sleep`.
- Core keeps the full preflight, 2.0 s anchor freshness, cursor guard default on, button-down and
  intrusion refusals, 0.1 s re-sample, non-rolled-back mid-batch abort and `paths[i]: ` prefixes.
  `in17` pins all source literals from `input/drag-paths-stroke.json`.

## Matrix 7 totals

| Matrix | Rows | match | fixed | mismatch | unverified |
|---|---:|---:|---:|---:|---:|
| 7 — Input | 24 | 18 | 6 | 0 | 0 |

Before RT101 the matrix read 24 rows: 18 `match` · 1 `fixed` · 0 `mismatch` · 5 `unverified`.
After RT101: 18 `match` · 6 `fixed` · 0 `mismatch` · 0 `unverified`.
The overall gate summary before RT101 read 177 rows: 138 `match` · 28 `fixed` · 0 `mismatch` ·
11 `unverified`. Flipping these five rows gives 138 `match` · 33 `fixed` · 0 `mismatch` ·
6 `unverified` (the remaining non-input unverified rows).

**Closing note (2026-12-24):** the 6 `unverified` line above was the intermediate state at RT101;
the final RE10 gate summary after RT99, RT100–RT102 and RT146 is 144 `match` · 33 `fixed` ·
0 `mismatch` · 0 `unverified`.

## Row flips for the PARITY docs task

- `U-31` / `in10_set_value_electron_path`: `unverified` → `fixed`, RD-29 / D-32.
- `U-33` / `in16_drag_synthetic_fallback`: `unverified` → `fixed`, RD-30 / D-33.
- `U-51` / `in12_secondary_action_menu`: `unverified` → `fixed`, RD-31 / D-34; fixture
  `input/secondary-action-menu.json` (SHA-256 `347bce37…5515`).
- `U-52` / `in13_paste_precedence_and_format`: `unverified` → `fixed`, RD-32 / D-35; fixture
  `input/paste-refusals.json`.
- `U-53` / `in17_drag_paths_cursor_guard`: `unverified` → `fixed`, RD-33 / D-36; fixture
  `input/drag-paths-stroke.json` (SHA-256 `f96a90f6…ef2f`).

Rows `U-29`, `U-30`, `U-32`, `U-35`, `U-36` and `U-50` remain `match`. `U-34` remains `fixed` under
D-22.

## Evidence gaps resolved without guessing

- **U-33 coordinate space.** `input/drag-synthetic.json` records a request in screenshot pixels
  (`420,312 → 540,392`) and an AppKit event trace in resolved screen/local points
  (`450,436 → 510,396`). The conversion depends on the window anchor origin `(240,240)`, scale 0.5
  and a vertical flip, which the fixture does not include as a field. The target plan is applied to
  the `DragRequest` coordinates as passed by the core; the local test compares the fixture event
  shape, button/click-state fields and dimensionless interpolation fractions (`0, 0.25, 0.5, 1, 1`),
  not raw coordinates across the two coordinate spaces. This is frozen under RD-30 / D-33.
- **U-53 stroke engine schedule.** `drag-paths-stroke.json` records `event_level_trace: null`. The
  target freezes one move per supplied waypoint, the 35 ms intermediate dwell, `hold_ms` before the
  first move and `step_ms` as the later-move floor. `steps` is validated by core and every waypoint
  is preserved, but extra interpolation moves are not invented. This is frozen under RD-33 / D-36.
- **U-51 unrecovered bodies.** `NativeSheetContext.inspect`, `observeOpenMenu` classification and the
  pending-guard operation payload are absent from the dumps. The target uses the recovered predicates
  (`AXSheets` state, snapshot `AXMenu` role, `Operation::Other`) and keeps `inspect_body: null` and
  `observe_open_menu_body: null` in the fixture. Frozen under RD-31 / D-34.
- **U-52 unrecovered pasteboard map and limits.** The `md`/`html` `NSPasteboardType` map, the
  numeric html limit and the preparation/activation bodies are not decompiled. The target keeps the
  typed `PlatformError::Unavailable` refusal for `md`/`html` and the frozen false/no-op focus
  preparation contract. Frozen under RD-32 / D-35.
- **Fixture provenance vs target env key.** `input/drag-paths-stroke.json` records the 0.7.10
  env key `KIMI_CU_DRAG_PATHS_CURSOR_ABORT` (31 B) as `env_key` and the binary string
  `cursor_abort_env`; the target reads `ANTON_CU_DRAG_PATHS_CURSOR_ABORT` and keeps the source name as
  provenance only. `in17` asserts both separately.
- **Decode prefix.** The fixture carries the source `bad drag_paths args: ` (21 B) literal. The
  target core collapses input decode failures to `bad args` under the existing Input/decode row. The
  audit asserts the fixture literal and its length but does not emit it from the target.

## Static input scan result

The existing gate test `crates/cu-core/src/tests.rs::tests::test_static_scan_forbids_global_post_warp_hid_and_hotkey`
scans every Rust source under `crates/` for split needles representing `CGEventPost(`, cursor warp,
IOHID and `RegisterEventHotKey`, and asserts `CGEventPostToPid` is present. It returned:

```console
PASS cu-core tests::test_static_scan_forbids_global_post_warp_hid_and_hotkey
```

An independent grep over `crates/cu-macos/src` for the same forbidden tokens returned no match.

## Tests added or updated with red evidence

New cu-macos-local tests were written first and failed to compile against the stubs/helpers before
implementation:

- `drag_deliver/tests.rs`: `E0432` unresolved `RECORD_ACTION_KIND`, `drag_plan`, `post_bg_drag_with`;
  then 6 new tests passed alone (`test_drag_plan_fixture_request_matches_trace_shape`,
  `test_drag_plan_two_point_and_single_step`, `test_drag_post_bg_drag_with_posts_pid_scoped_sequence`,
  `test_drag_post_bg_drag_with_propagates_post_error`,
  `test_drag_post_bg_drag_with_rejects_non_positive_pid`,
  `test_drag_constants_record_action_kind_matches_source`).
- `ffi/tests.rs`: `test_ffi_create_event_drag_sets_left_button_and_click_state` creates the new
  dragged-move event through `create_event` and checks the left-button and click-state fields.
- `set_value/tests.rs`: `E0425`/`E0432` missing `electron_clear_with`, `electron_type_with`,
  `system_seams_with`; 12 new tests plus the updated system-seam test pass alone, including
  `test_set_value_mac_electron_clear_then_type_through_core_seam`,
  `test_set_value_mac_electron_clear_failure_propagates_without_readback` and the FFI-double
  system-wiring test.
- `secondary_action/tests.rs`: `E0425`/`E0432` missing `snapshot_exposes_open_menu`,
  `open_menu_raw_observation`, `native_sheet_blocked_with`, `semantic_pending_guard_with`,
  `semantic_pending_writes`, `system_semantic_pending_guard`; 13 new tests pass alone.
- `paste_deliver/tests.rs`: `E0425` missing `preparation_is_bound_frozen`,
  `complete_renderer_preparation_frozen`, `begin_activation_frozen`, `end_activation_frozen`;
  8 new tests pass alone, including the core unbound focus-preparation refusal.
- `drag_paths_deliver/tests.rs`: `E0432` unresolved `WAYPOINT_DWELL`, `deliver_stroke_with`,
  `plan_stroke`; 10 new tests pass alone, including
  `test_drag_paths_mid_batch_abort_keeps_posted_stroke_and_reports_resume`.
- Core gate tests updated: `in10` (legacy path, clear failure, timing constants), `in12` (reads
  `secondary-action-menu.json`), `in13` (md allow-list lowercasing and unbound focus-prep refusal),
  `in16` (forwards `hold_ms`/`step_ms` and synthetic failure), `in17` (reads
  `drag-paths-stroke.json` and pins all literals). All ran green after implementation; the first
  `in17` run exposed the fixture provenance env key mismatch and was corrected to assert the source
  key separately from the target key.

## Commits

No commits were created by this writer task; the parent session commits.

## Not run by this task

Unit coverage sweep (`cargo llvm-cov` and the 90/90 gate), the category/doctest audits, `cargo deny`,
`cargo machete`, `cargo hack`, `cargo semver-checks`, Miri/sanitizers, mutation testing, the
reproducible-build check, scaling (`cargo bench`) and the advisory LCS remain for the plan-owned
sweep.
