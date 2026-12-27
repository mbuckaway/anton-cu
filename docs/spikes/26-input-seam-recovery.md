# 26-input-seam-recovery

**Scope.** Phase-0 recovery gate for the five outlined production input seams (`OPEN-A` in the RE10
plan, §9 Phase 0.1.1–0.1.5): U-31 `set_value` (`electron_clear`/`electron_type`), U-33 `drag`
(`post_bg_drag_outlined`), U-51 `secondary_action` (`native_sheet_blocked`/`observe_open_menu`/
`pending_guard`), U-52 `paste` (`write_clipboard_for_format` for md/html, `preparation_is_bound`,
`complete_renderer_preparation`, `begin_activation`), and U-53 `drag_paths`
(`system_deliver_stroke`).

**Oracle pin.** `/Applications/KimiCU.app/Contents/MacOS/kimi-cu`, KimiCU 0.7.10, arm64,
SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398` (re-hashed
2026-12-23; matches `fixtures/kimicu-0.7.10/manifest.json` `.pin.binary_sha256`).

**Evidence read.** `docs/re/notes/{set-value,p4-set-value-helpers,drag,drag-paths,p4-drag-helpers,
secondary-action,p4-secondary-action-helpers,ctxmenu-*,paste,p4-paste-helpers,pending-writes-*}.md`;
`docs/re/pdg/{secondary-action,drag-paths,set-value,drag,p4-secondary-action-*,p4-drag_*,p4-set_value-*,
p4-paste-*,p4-shared-*}.c`; `docs/re/data/sym-addr-demangled-all.txt` (0.7.10 symbols);
`docs/re/ghidra/` (no seam body present); `docs/re/notes/phase4-decompile-targets.md`;
`fixtures/kimicu-0.7.10/input/{set-value-electron,drag-synthetic,paste-refusals,paste-delivery}.json`;
and direct read-only string/double checks on the pinned binary (byte searches with file offset =
`address - 0x100000000` in `__TEXT`, confirmed against `otool -l`:
`__TEXT vmaddr 0x100000000, fileoff 0`). No runtime probe of the pinned binary was run for this
memo; the two newly captured fixtures (`input/secondary-action-menu.json`,
`input/drag-paths-stroke.json`) are `static` and cite the exact sources below.

**Address convention.** The older notes (`secondary-action.md`, `drag-paths.md`, `drag.md`,
`set-value.md`, `paste.md`) were written against 0.7.6 and record 0.7.6 addresses; 0.7.10 addresses
below come from `docs/re/data/sym-addr-demangled-all.txt`. String literals were re-found in the
pinned 0.7.10 binary by byte search; file offsets and addresses are both listed where checked.
Nothing was inferred from a single address shift.

## Disposition summary

| Row | Seam (file:line) | Pinned 0.7.10 recovery state | Recommendation | Proposed RD / D |
|---|---|---|---|---|
| U-31 | `crates/cu-macos/src/input/set_value.rs:362-371` (`electron_clear`, `electron_type`) | Staged path and fixture reply recovered; the clear+type closure body `0x100399bbc` is not decompiled and the fixture has no event trace | `fixed` | RD-29 / D-32 |
| U-33 | `crates/cu-macos/src/input/drag_deliver.rs:307-313` (`post_bg_drag_outlined`) | `bgDrag` orchestration and the runtime event sequence in `drag-synthetic.json` recovered; the pixel-level `bgDrag`/interpolation body is not decompiled | `fixed` | RD-30 / D-33 |
| U-51 | `crates/cu-macos/src/input/secondary_action.rs:732-736,750-754,781-783,790` | Action matching, guards, recovery arm, poll shape and all output strings recovered; `NativeSheetContext.inspect`, `observeOpenMenu` and the semantic-menu pending-guard operation payload are unrecovered | `fixed` | RD-31 / D-34 |
| U-52 | `crates/cu-macos/src/input/paste_deliver.rs:443-452,1209-1225` | Format allow-list, transaction and refusal strings recovered; the md/html pasteboard type map, the 35-byte-limit value, and `pastePreparationIsBound`/`completeRendererPreparation`/`SyntheticActivation.begin` bodies are unrecovered | `fixed` | RD-32 / D-35 |
| U-53 | `crates/cu-macos/src/input/drag_paths_deliver.rs:460-464` (`system_deliver_stroke`) | Full preflight, validation, anchor freshness, pending-write refusal, cursor guard, timing and result strings recovered; the `bgDragPaths` stroke-engine body is not decompiled | `fixed` | RD-33 / D-36 |

**No seam qualifies for `match`.** Each of the five bodies is outlined in the binary and absent from
`docs/re/pdg`/`docs/re/ghidra`; implementing "to parity" would require inventing CGEvent/NSEvent
bytes, AX predicate internals, pasteboard UTIs or activation events. Each recommended `fixed` entry
therefore freezes a target contract over the *recovered* public contract and strings, and rejects the
option of fabricating the missing bytes. Final allocation (2026-12-23): RD-27 golden host (RT143), RD-28 single-lease mutual exclusion with D-31 (RT143), D-26–D-29 update matrix (RT98), D-30 `recorderBundleID` (RT137), then the five seams take the next free ascending numbers RD-29…RD-33 / D-32…D-36 as listed above. Exact allocation is recorded in `docs/ARCHITECTURE.md` §1.1 and `docs/PARITY.md` §Divergences in the same PR (never renumber).

---

## 1. U-31 — `set_value` Electron `electron_clear` / `electron_type`

### What the pinned 0.7.10 binary does

- `ServiceIPC.ToolRouter.setValue(Foundation.Data) -> ServiceIPC.OkResult` @ `0x1003439ac`
  (`docs/re/data/sym-addr-demangled-all.txt:6312`; 0.7.6 note address `0x1003d3d28`,
  `docs/re/notes/set-value.md:3`).
- `ServiceIPC.ToolRouter.setElectronTextValue(pid:index:targetPoint:element:value:node:)` @
  `0x1003981e0` (`sym-addr-demangled-all.txt:4725`), with the outlined staged closure
  `closure #2 () throws -> () in ...setElectronTextValue...` @ `0x100399bbc`
  (`sym-addr-demangled-all.txt:4727`, partial apply `0x10039d5dc`:4728).
- `setElectronTextValueViaAX` @ `0x10039e9c` (`:5328-5330`);
  `setElectronTextValueWithWakeGrab` @ `0x10040532c` (`:5814`);
  `setElectronDirectAXTextValue` @ `0x100436cb0` (`:5578`).
- `BackgroundInput.withPreparedWindowForBackgroundInput(pid:window:activateChromium:primeClick:
  keyboardFocusOnly:allowGrab:_:)` @ `0x1000b47e8` (`:18220`).
- `pendingEditorWriteGuard(pid:window:operation:reboundEditor:)` @ `0x10040bd40` (`:5160`).
- The outline call and arguments are recorded in `docs/re/notes/p4-set-value-helpers.md:116-168`:
  the staged clear+type branch calls `withPreparedWindowForBackgroundInput(pid: inputPid,
  window: windowID, activateChromium: chromium, primeClick: false, keyboardFocusOnly: true,
  allowGrab: false, closure #2 @0x100399bbc)`; the notes state explicitly that the closure body is
  **not** in the PDG (`p4-set-value-helpers.md:159-163`).
- Route/env state recovered (`p4-set-value-helpers.md:152-166`, `set-value.md:145-166`): default
  Electron text path uses the staged Clear→Type order; `KIMI_CU_SET_VALUE_AXWRITE_FIRST` (31 bytes;
  0.7.10 env key literal verified at 0x10061f4f0 in notes, 0.7.6) value `"0"` selects the legacy
  FocusClick→AxValueWrite path, target env key `ANTON_CU_SET_VALUE_AXWRITE_FIRST`.
- Timing/constants recovered (`set-value.md:246-254`, `p4-set-value-helpers.md:238-245`):
  readback deadline `0x4000000000000000` = **2.0 s**, poll interval `0x3fb999999999999a` = **0.1 s**,
  occlusion threshold `*0x1005df238` = **0.002**, OkResult copies `0x141`/`0x143` bytes,
  `recordAction` kind **8**, pending-editor operation **11**.
- Exact strings recovered include `"native sheet value could not be verified; observe the field
  before retrying"` (75 B), `"AXValue write did not verify exact value; observed "` (51 B) plus
  `"nil"` or `"\"<normalized>\""`, `"AXValue write ignored by Electron/Web text element; no
  verified background AX setter is available for this control"` (114 B), and `"...; target window
  is fully occluded; refusing foreground input"` (110 B) (`set-value.md:266-283`).
- Runtime fixture `fixtures/kimicu-0.7.10/input/set-value-electron.json` (captured 2026-12-18,
  Tabby Electron 43.7.0, AXTextArea index 94) records the staged reply `ok:true`, `verified:true`,
  `used_backend:"background_menu_paste"`, `foreground_changed:false`; it explicitly records
  `electron_caveat`: "set_value order (staged vs AXWRITE_FIRST) is visible in the reply/revalidation
  timing; no Electron event trace is captured".

### Current production stub

`crates/cu-macos/src/input/set_value.rs:362-371` — `MacSetValueHost::system()` wires
`electron_clear` and `electron_type` to closures returning `Err(PlatformError::Unavailable)` with
the comment "The staged clear+type closure (@0x100399bbc) is not in the PDG; keep the typed refusal
for this unverified branch."

### Evidence limiting recovery

The source closure @ `0x100399bbc` body (clear keystrokes, typing mechanism, hold/gap timings,
clipboard use if any, and exact FFI/CGEvent fields) is absent from `docs/re/pdg` and
`docs/re/ghidra`; the runtime fixture records no Electron/NSEvent trace, so there is no
event-byte evidence for the staged sequence. The backend label `"background_menu_paste"` is
fixture-pinned but the closure's concrete delivery mechanism is not.

### Recommendation: `fixed` (proposed RD-29 / D-32)

Target contract: wire `electron_clear` and `electron_type` to the existing pid-scoped background
keyboard primitives already recovered for `type_text` (`Cmd+A` + `Delete` for clear; Unicode text
injection for type, using `crates/cu-macos/src/input/type_text.rs:334-352` /
`crates/cu-macos/src/ffi.rs:2192-2228`), without activation, global post, HID or cursor warp;
preserve the fixture reply fields, the Clear→Type order and readback verification. The divergence
(D-32/RD-29) records that the source closure body and event bytes are unrecovered and the target
freezes this primitive choice rather than claiming byte parity.

Rejected option: fabricate a staged closure event sequence / FFI bytes from the `"background_menu_paste"`
label, or leave the seam as `PlatformError::Unavailable` (keeps U-31 unverified and fails Phase 5).

### RT101 assertions (concrete)

1. `in10_set_value_electron_path` fixture fields match the production `set_value` result exactly
   (`ok`, `verified`, `used_backend="background_menu_paste"`, `foreground_changed=false`, no
   `effect`/`message`/`error` keys) — keep the existing assertions at
   `crates/cu-core/tests/integration/in.rs:4443-4553`.
2. `MacSetValueHost::system()` `electron_clear(pid, element)` is `Ok(())` and emits a pid-scoped
   clear sequence (key events only, no global post); `electron_type(pid, element, "x")` is `Ok(())`
   and emits pid-scoped text input with the exact value; both use the passed pid and never call
   `activate_no_raise`/global post.
3. `MacSetValueHost::with_seams` delegation test still passes; add a cu-macos-local test that
   `electron_clear` precedes `electron_type` when driven through the core `set_value` seam and that
   a clear failure propagates as `PlatformError` (no readback success).
4. Timing constants remain pinned: readback deadline 2.0 s, poll 0.1 s, occlusion 0.002, env
   selector only `"0"` is legacy; assert each constant separately so drift names it.

---

## 2. U-33 — `drag` synthetic `post_bg_drag_outlined`

### What the pinned 0.7.10 binary does

- `ServiceIPC.ToolRouter.drag(Foundation.Data) -> ServiceIPC.OkResult` @ `0x100391a84`
  (`sym-addr-demangled-all.txt:6202`; 0.7.6 note address `0x100331638`, `drag.md:3`).
- `static ServiceIPC.ToolRouter.dragStartIsInWindowTitleBar(localX:localY:windowWidth:
  windowHeight:hitRole:)` @ `0x100391a80` (`:5468-5470`; 0.7.6 note `0x10033670c`).
- `BackgroundInput.bgDrag(pid:window:fromScreenX:fromScreenY:fromLocalX:fromLocalY:toScreenX:
  toScreenY:toLocalX:toLocalY:steps:activateChromium:via:holdMs:stepIntervalMs:)` @ `0x100078638`
  (`:19527`; 0.7.6 note `0x100076da4`, `drag.md:228`).
- `BackgroundInput.withFrontGatedProcessActivation(pid:force:_:)` @ `0x10008f27c` (`:19440`;
  specialization `:19443` for `bgDrag`).
- Adjacent 0.7.10 symbols recovered in the symbol map (bodies not in `docs/re/pdg`):
  `dragEventSpecs(fromScreenX:...:steps:via:hold:stepInterval:) -> [DragEventSpec]` @ `0x1000889ac`
  (`:18493`), `dragEventClickState(_:)` @ `0x1000889dc` (`:18789`),
  `dragHoldInterval()` @ `0x100088a0c` (`:18584`), `dragStepInterval()` @ `0x100088a10` (`:18586`),
  `dragHoverDwellInterval()` @ `0x100088a14` (`:19020`), `dragInterpolationPoints` in
  `artifacts/key-functions.txt`; `DragEventSpec` fields are `phase`, `screenX`, `screenY`,
  `localX`, `localY`, `eventNumber`, `pressure`, `delayAfter`, plus `eventType: CGEventType`
  (`artifacts/key-functions.txt:454-477`); `dragUseNSEventFactory`/`dragUsePublicPost` exist as
  helpers (`artifacts/key-functions.txt:518,664`).
- Recovered orchestration (`docs/re/notes/drag.md:164-190`, `p4-drag-helpers.md:63-84`):
  synthetic path records action kind **5** with overlay on, defaults `steps` to **10** when nil,
  computes the Chromium flag (Electron by `AXTree.detectAppInfo`, else `!BackgroundInput.isQtApp`),
  calls `bgDrag` (which first checks `SkyLight.windowLocationAvailable()`, then
  `noteDeliveryForFocusStealWatch(pid)` and `withFrontGatedProcessActivation(pid, 0, closure)`),
  checks cancellation before delivery, emits `drag: deliver dt=<int>ms`, and calls `burstRecord`.
- Timing/geometry constants recovered (`drag.md:242-256`): title-bar AXPosition write sleep
  **0.05 s** (`0x3fa999999999999a`), movement tolerance **2.0 pt**, title-bar height **56.0**,
  traffic-light exclusion **78.0 × 30.0**, `steps` default **10**, `recordAction` kind **5**,
  result size `0x141`; exact result strings:
  `"drag events delivered; target movement is not verified — call get_app_state to check the result"`,
  `"title-bar drag: AXPosition write accepted but the window did not move — verify via get_app_state"`,
  `"title-bar drag: window moved via AXPosition (synthetic events cannot engage the WindowServer
  move session)"`, `"ax_window_move"`.
- Runtime fixture `fixtures/kimicu-0.7.10/input/drag-synthetic.json` (captured 2026-12-18) records
  the observed NSEvent sequence for one request (`from 420,312 -> 540,392`, `hold_ms 40`, `steps 4`,
  `step_ms 10`): left mouse-down `type 1` (`button 0`, `click_count 1`), three dragged moves
  `type 6` (`button 0`), left mouse-up `type 2` (`button 0`, `click_count 1`), with timestamps,
  local and screen coordinates; the reply is `ok:true`, `verified:false`,
  `verification_required:"screenshot"`, `used_backend:"background_targeted"`, no `effect` key.

### Current production stub

`crates/cu-macos/src/input/drag_deliver.rs:307-313` — `post_bg_drag_outlined()` returns
`Err(PlatformError::Unavailable)` with the comment that the pixel-level step-interpolation closure
lives in the outlined `withFrontGatedProcessActivation` body (Gap 43, U-33). The surrounding host
wiring (`deliver_bg_drag_with` at `:185-207`, `system_post_synthetic` at `:283-304`) exists and
gates on `SkyLight.windowLocationAvailable()`.

### Evidence limiting recovery

The `bgDrag` body and its `dragEventSpecs` interpolation/interval helpers are not in
`docs/re/pdg`/`docs/re/ghidra`; the exact CGEvent fields/flags/pressure/event numbers/deltas and the
interpolation/timing schedule for arbitrary `steps`/`hold_ms`/`step_ms` are unrecovered. The single
runtime fixture pins one event *sequence* and its coordinates/timestamps, not the full field set or
the interpolation algorithm.

### Recommendation: `fixed` (proposed RD-30 / D-33)

Target contract: implement the synthetic post inside `deliver_bg_drag_with` as the fixture-pinned
pid-scoped mouse sequence — left down, interpolated dragged moves, left up (button 0,
click-state 1), forwarding `hold_ms`/`step_ms` and defaulting `steps` to 10 — using only
pid-scoped delivery (no global post, HID or cursor warp), with balanced
`begin_activation`/`end_activation` and the SkyLight gate. RD-30/D-33 record that the source
`bgDrag`/`dragEventSpecs` field bytes and interpolation schedule are unrecovered and the target
freezes the fixture-pinned sequence instead of claiming field-level parity.

Rejected option: infer the full CGEvent field set and interpolation schedule from the single
3-move trace (or from `dragEventSpecs` symbol names alone), or keep returning `Unavailable` while
marking U-33 fixed without a regression test.

### RT101 assertions (concrete)

1. `in16_drag_synthetic_fallback` fixture reply fields match (`ok:true`, `verified:false`,
   `used_backend:"background_targeted"`, `verification_required:"screenshot"`, message byte-exact,
   no `effect` key) — existing test `crates/cu-core/tests/integration/in.rs:4722` plus a cu-macos
   test for the production post.
2. `deliver_bg_drag_with` with `window_location_available=false` returns `Unavailable` and posts
   nothing; with `true`, calls `note_delivery(pid)` once, `begin_activation(pid)` then post then
   `end_activation(pid, activated)` in that order.
3. The synthetic sequence for the fixture request is exactly one type-1 left down, type-6 dragged
   moves, one type-2 left up, button 0, click-state 1, matching the fixture coordinates; no
   global-post/IOHID/cursor-warp symbol is introduced.
4. Constants stay pinned individually: steps default 10, title-bar sleep 0.05 s, movement tolerance
   2.0 pt, title-bar 56.0, traffic-light corridor 78.0 × 30.0, recordAction kind 5.

---

## 3. U-51 — `secondary_action` `native_sheet_blocked` / `observe_open_menu` / `pending_guard`

### What the pinned 0.7.10 binary does

- `ServiceIPC.ToolRouter.secondaryAction(Foundation.Data) -> ServiceIPC.OkResult` @ `0x100352634`
  (`sym-addr-demangled-all.txt:4469`; 0.7.6 note address `0x1002f9490`,
  `docs/re/notes/secondary-action.md:4`). Full behavior is in
  `docs/re/notes/secondary-action.md:19-129` and `docs/re/pdg/secondary-action.c`
  (1171 lines, 0.7.6 addresses).
- `ToolRouter.performSemanticMenuAction(pid:index:action:windowID:)` @ `0x1003b79d8` (`:5320`);
  `ToolRouter.snapshotIndexIsMenuBarTarget` @ `0x10037b724` (`:5595`);
  `ToolRouter.observeOpenMenu(pid:)` @ `0x1003bb75c` (`:4464`, plus merged closure `0x1003bd9d0`:4465);
  `ToolRouter.waitForOpenMenuToAppear(pid:)` @ `0x1003bb628` (`:5185`);
  `shouldVerifySecondaryActionMenuResult` @ `0x1003ac360` (`:6085`);
  `uncertainAXShowMenuResult` specialization @ `0x100257d78` (`:5337`);
  `startContextMenuRecovery(pid:window:delivery:)` @ `0x10046c39c` (`:5256`);
  `NativeSheetContext.inspect` generic specialization
  `$s10ServiceIPC18NativeSheetContextV7inspect...` (`sym-addr-demangled-all.txt:10876-10877`).
- **Action matching** (`secondary-action.md:78-87`; `secondary-action.c:515-632,781-786`):
  default `AXShowMenu` (10-byte small string); caller action replaces default; three passes over
  the node's action list — (1) exact raw `String ==`, (2) `AXTree.axActionDisplayName(raw)` match,
  (3) canonical raw re-check; first hit wins, no hit leaves the default.
- **Pre-dispatch guards** (`secondary-action.md:88-110`; `secondary-action.c:792-904`):
  `snapshotIndexIsMenuBarTarget` → semantic path; otherwise `snapshotContextMenuRoot` nil →
  semantic path; non-nil context-menu root → `releaseContextMenu(session:request:generation:)`
  (three UUIDs), then:
  - `NativeSheetContext.inspect` bit 24 (`uVar7 >> 0x18 & 1`) → failure code
    `native_sheet_guard` (18 B) and 122-byte message
    `"target is blocked by an attached child sheet; dismiss the innermost sheet first and observe again. No action was delivered"`
    (`:841-864`);
  - `BackgroundInput.hostWindowID(of:)` valid and different from snapshot/args window → failure
    `"AXShowMenu target belongs to another window — re-observe that window"` (70 B, `:871-889`);
  - otherwise `burstInvalidate(pid)` then `startContextMenuRecovery(pid:window:delivery:)` with
    `delivery = 1` (`:893-894`), then `AXAction.performAction(element:action:)` (`:904`).
- **Menu verification** (`secondary-action.md:111-124`; `p4-secondary-action-helpers.md:138-157`;
  `p4-secondary_action-waitforopenmenutoappear-pid.c:1-49`): only on the direct
  `performAction` path; `shouldVerifySecondaryActionMenuResult(requested:resolved)` gates
  `waitForOpenMenuToAppear(pid:)`. PDG shape: **5 `observeOpenMenu` calls separated by 4
  `NSThread.sleepForTimeInterval:` sleeps**, sleep constant `0.08 s` (`0x3fb47ae147ae147b`); the
  notes label this "up to 5 `observeOpenMenu` polls with 0.08 s each (≈400 ms budget)" and record
  the 0.7.6 constant address `0x100559690`; in the pinned 0.7.10 binary the double bits
  `7b14ae47e17ab43f` are at file offset `0x5dd210` = address `0x1005dd210` (matching the 0.7.10 PDG
  dereference `*0x1005dd210` at `p4-secondary_action-waitforopenmenutoappear-pid.c:20`). The loop
  is one initial observe then four sleeps (0.32 s sleeping plus probe time); raw `0` → observed
  `true`; raw `3` normalized to `2` initially and never overwrites later classification; raw `1`/`2`
  are not-open/unconfirmed; all non-zero → `false`.
- **Unverifiable outcome** (`secondary-action.md:113-124`; `secondary-action.c:963-968,1052`):
  menu not observed → `uncertainAXShowMenuResult` returns non-throwing `OkResult` with message
  `"AXShowMenu delivered once; menu not observed — re-observe before continuing"` (77 B) tagged
  `"unverifiable"` (12 B).
- **Semantic-menu `pending_guard`** (`p4-secondary-action-helpers.md:64-75,86-110`):
  `performSemanticMenuAction` calls `pendingEditorWriteGuard(...)`; a non-nil `OkResult`
  short-circuits and is copied out verbatim. The operation payload and the four non-allow message
  literals are not in the supplied artifacts (`p4-set-value-helpers.md:109-115`).
- Binary literal check in the pinned 0.7.10 binary (all bytes verified by python search; file
  offset = address − `0x100000000`):
  `AXShowMenu delivered once...` 77 B at `0x10061ca80`; `native_sheet_guard` 18 B at
  `0x10061cba0`; child-sheet message 122 B at `0x10061cb20`; another-window message 70 B at
  `0x10061cad0`; `unverifiable` 12 B at `0x1005eae30`.

### Current production stub

`crates/cu-macos/src/input/secondary_action.rs`:
- `pending_guard` seam (semantic menu) at `:732-736` returns `None` with "The semantic-menu
  pendingEditorWriteGuard operation payload is not in the supplied notes";
- `observe_open_menu_raw` at `:750-754` returns `None` with "observeOpenMenu is not in the supplied
  dumps; report no raw observation until its body is recovered";
- `system_observe_open_menu` at `:781-783` classifies `None`;
- `native_sheet_blocked` in `system_seams` at `:790` returns `None` (core turns this into the typed
  `NativeSheetGuard` unavailable failure).
The core `in12_secondary_action_menu` test (`crates/cu-core/tests/integration/in.rs:1817-2224`)
drives injected hosts, which is why PARITY keeps U-51 `unverified`.

### Evidence limiting recovery

`observeOpenMenu` body/classification algorithm is absent from `docs/re/pdg`/`docs/re/ghidra`
(only its signature, merge closure symbol and the raw enum rules in the helper note are present);
`NativeSheetContext.inspect`/`read` internals (what counts as an attached child sheet, the role/
parent/children/equal predicates) are not decompiled; the semantic-menu `pendingEditorWriteGuard`
operation payload and the four non-allow guard message literals are not recovered. The recovered
outputs, exact error code/message, same-window message, arm order, poll shape/timing and
`unverifiable` message are sufficient for a frozen target contract but not for claiming source
predicate parity.

### Recommendation: `fixed` (proposed RD-31 / D-34)

Target contract: wire `MacSecondaryActionHost::system()` to recovered predicates without inventing
the missing internals:
- `native_sheet_blocked`: inspect the target/host window's `AXSheets`/child-sheet state using the
  existing AX read primitives (`crates/cu-macos/src/ffi.rs:944-970`, `910-922`) and return
  `Some(true)` when an attached child sheet blocks the target, `Some(false)` otherwise;
- `pending_guard`: call the existing `pendingEditorWriteGuard` with the target pid/window and the
  frozen target operation payload (proposed `.other` — the source payload is unrecovered) and
  propagate any non-nil `OkResult` verbatim; core keeps short-circuit semantics;
- `observe_open_menu` / `observe_open_menu_raw`: return `Some(true)` only when the cached/observed
  snapshot exposes an open menu for the pid, `Some(false)` otherwise, never `None` in the
  production path; core preserves 5 observe calls / 4 × 0.08 s sleeps and the exact 77-byte
  `unverifiable` message;
- preserve `native_sheet_guard` (18 B code + 122 B message), same-window ownership (70 B),
  `burstInvalidate`, `startContextMenuRecovery(delivery = 1)`, and action matching raw → display →
  canonical with `AXShowMenu` default.
RD-31/D-34 record the unrecovered `NativeSheetContext.inspect`/`observeOpenMenu`/operation-payload
internals and the frozen target predicates.

Rejected option: reconstruct `NativeSheetContext.inspect`'s bitfield arithmetic and
`observeOpenMenu`'s raw enum classification by guessing, or encode the four unrecovered
pending-guard message literals.

### RT101 assertions (concrete) — fixture `input/secondary-action-menu.json`

1. Read `fixtures/kimicu-0.7.10/input/secondary-action-menu.json` and assert the exact literals:
   `native_sheet_guard` code 18 B + 122 B message; another-window message 70 B;
   `AXShowMenu delivered once; menu not observed — re-observe before continuing` 77 B tagged
   `unverifiable` 12 B; `"AXShowMenu"` default 10 B.
2. Action matching: raw exact match beats display-name match; display-name match beats no-match
   default; canonical raw selector is chosen when present; no hit leaves `AXShowMenu`.
3. Native-sheet guard blocks before performAction (no performAction call); same-window ownership
   blocks when `hostWindowID` valid and ≠ requested window; otherwise arm order is
   `burstInvalidate(pid)` then `startContextMenuRecovery(pid, window, delivery = 1)` then
   `performAction`.
4. Menu verification: exactly 5 `observe_open_menu` calls and 4 × 80 ms sleeps; raw 0 first →
   observed true; all non-zero → not observed and the exact unverifiable outcome; raw 3 first is
   normalized to 2 and later 3 never overwrites; each timing constant asserted separately.
5. `MacSecondaryActionHost::system()` no longer returns `None`/stub from
   `native_sheet_blocked`/`observe_open_menu`; cu-macos-local tests exercise the production
   predicates and injected seams for the 5-poll loop.

---

## 4. U-52 — `paste` md/html clipboard, `preparation_is_bound`, `complete_renderer_preparation`, `begin_activation`

### What the pinned 0.7.10 binary does

- `ServiceIPC.ToolRouter.paste(Foundation.Data) -> ServiceIPC.OkResult` @ `0x1004080d4`
  (`sym-addr-demangled-all.txt:6216`; 0.7.6 note address `0x1003a8d2c`, `paste.md:8`).
- `ToolRouter.runPreparedPaste(...)` @ `0x100409b0c` (`:4507`);
  `ToolRouter.withPreservedInactiveTextFocus(...)` @ `0x1003a6528` (`:5696`);
  `ToolRouter.focusedNativeTextElement` in helper dump; `AXAction.focusedTextElement` @
  `0x100009938`; `AXAction.stringValue` @ `0x10001782c`; `AXAction.ancestorOrSelf` @
  `0x100008e64`; `BackgroundInput.completeRendererPreparation(pid:window:windowX:windowY)` @
  `0x100c3bb8` (`:19291`, key-functions `:775`); `SyntheticActivation.beginBackgroundFocus` @
  `0x100c60a0` (`:17979`), `beginInteraction` @ `0x100c4f64` (`:18000`),
  `endBackgroundFocus` @ `0x1000ba444` (key-functions `:292`);
  `static ToolRouter.pastePreparationIsBound(window:explicit:observed:)` specialization @
  `0x10040a760` (`:5159`);
  `static PasteboardDataProvider.representations(text:format:) -> [NSPasteboardType: Data]` @
  `0x1002ae814` (`:13558`).
- Recovered wrapper contract (`paste.md:24-161`, `p4-paste-helpers.md:1-120`): format is
  lowercased and allow-listed `text`/`md`/`html`; unsupported format message `"paste format " +
  <lowercased> + " is unsupported; use text, md, or html"` (38-char suffix at 0x10059a390 in
  0.7.6 notes); window precedence explicit → keyboard → list+preferred → resolve; live text focus
  must belong to the target window; renderer preparation only when an `AXWebArea` ancestor exists
  within depth **64** (`0x40`); six refusal strings verified in `input/paste-refusals.json`;
  `paste` itself performs no CGEvents and no clipboard writes (delivery is in
  `runPreparedPaste`/`PasteOperation.run`).
- Delivery transaction recovered from symbols + U-32 fixture (`p4-paste-helpers.md:44-84`,
  `paste-delivery.json`): `ClipboardTransaction` saves the previous items, `PasteboardDataProvider.
  representations(text:format:)` maps format to `[NSPasteboardType: Data]`, `publish` writes,
  synthetic pid-scoped Cmd+V posts key-down `type=10` then key-up `type=11`, `key_code=9`, chars
  `"v"`, success retains the temporary clipboard and returns `ok:true`, `verified:false`,
  `verification_required:"accessibility_or_screenshot"`, `effect:"unverifiable"`,
  `used_backend:"background_clipboard_paste"`, `window_id`, and the 90-byte message
  `"paste completion was not observed; temporary clipboard retained; observe before continuing"`.
- Binary literals re-found in pinned 0.7.10 (verify offsets = address − `0x100000000`):
  `"net.daringfireball.markdown"` at file offset `0x611c10` (address `0x100611c10`), the sole
  pasteboard-UTI-shaped literal found near the `PasteboardDataProvider` metadata strings
  (`0x611ac0` etc.); `"html paste exceeds "` at `0x6119c0`, `" byte safe rendering limit; split
  the paste or use format:\"text\" "` at `0x6119e0`, `" no paste attempted"` at `0x61174c`;
  `"empty paste; no input attempted"` at `0x611a40`. No literal `public.html`, `text/html`,
  `public.utf8-plain-text` or `public.plain-text` exists in the pinned binary's cstring scan.
- Timing/limits recovered (`p4-paste-helpers.md:138-157,186-207`): focused-text walk limit 16;
  native traversal limit 512; `AXWebArea` depth 64; `kAXErrorNoValue` −25212; OkResult copy 0x143;
  partial-apply/context sizes; `SyntheticActivation.begin` failable Bool; `completeRendererPreparation`
  throws.

### Current production stubs

- `crates/cu-macos/src/input/paste_deliver.rs:443-452` `write_clipboard_for_format` writes only
  `FORMAT_TEXT` (`text`) and returns `PlatformError::Unavailable` for `md`/`html` (doc comment
  cites the documented gap at `p4-paste-helpers.md` §3).
- `crates/cu-macos/src/input/paste_deliver.rs:1209-1212` `preparation_is_bound` returns `false`;
  `:1219-1221` `complete_renderer_preparation` is a no-op; `:1222-1225` `begin_activation` returns
  `false`; `:1226` `end_activation` is a no-op. The preserve-closure seams at `:1130-1136` are
  likewise stubs.
- Core `in13_paste_precedence_and_format` (`crates/cu-core/tests/integration/in.rs:2285-2680`)
  drives injected hosts, which keeps U-52 `unverified`.

### Evidence limiting recovery

`PasteboardDataProvider.representations` body is not decompiled, so the exact `NSPasteboardType`
key set per format (`text`/`md`/`html`) and the numeric html byte-safe limit are unrecovered; the
only UTI-shaped literal present is `net.daringfireball.markdown` (its use is not proven without the
body). `pastePreparationIsBound`, `completeRendererPreparation`, `SyntheticActivation.begin` and
the `withPreservedInactiveTextFocus` local helpers (`…byF_`, `waitForPreparedRendererFocus`) are
not in the supplied dumps; the renderer-preparation failure literals (55/21/21/73/80/61/34/93/83/69
bytes cited in `p4-paste-helpers.md` §7) are also undecoded.

### Recommendation: `fixed` (proposed RD-32 / D-35)

Target contract: freeze the verified subset and keep a typed refusal for the unrecovered parts:
- `write_clipboard_for_format`: `text` remains plain text (`NSPasteboardTypeString`); `md`/`html`
  keep the typed `PlatformError::Unavailable` refusal (or, if product requires them, a documented
  target-only map must be recorded in D-35 — the source key map is not claimed); never emit a
  guessed UTI set;
- `preparation_is_bound`: returns `false` (unbound refusal path preserved; no false-positive
  renderer preparation);
- `complete_renderer_preparation`: explicit no-op under the frozen contract;
- `begin_activation`: returns `false` (core then skips renderer preparation, preserving the
  typed refusal path and never claiming verified activation);
- keep format lowercasing/allow-list, six refusal strings, depth-64 gate, delivery transaction
  and U-32 success fields byte-exact.
RD-32/D-35 record the unrecovered pasteboard type map, html limit, and activation/preparation
primitive bodies and the frozen target subset.

Rejected option: populate `public.html`/markdown keys and an activation sequence by inference from
the single UTI literal and symbol names, or claim a `match` row while withholding md/html support.

### RT101 assertions (concrete)

1. `input/paste-refusals.json` strings remain byte-exact in the production wrapper/tests; format
   allow-list `{text,md,html}` lowercased; `md`/`html` `write_clipboard_for_format` returns
   `PlatformError::Unavailable` and writes nothing to the board (fixture-backed refusal).
2. `text` `write_clipboard_for_format` writes the exact UTF-8 text through the injected write
   callback; a failing write propagates and triggers clipboard restore per the existing U-32 test
   (`in14_paste_delivery`).
3. `MacPasteHost::system()` `preparation_is_bound` is `false`, `begin_activation` is `false`, and
   `complete_renderer_preparation` performs no work; core therefore refuses an unbound focus-prep
   target with the exact 93-byte message and does not claim renderer preparation. Test each seam
   directly and through the core paste seam with injected hosts.
4. `AXWebArea` ancestor depth 64 and `kAXErrorNoValue` −25212 stay pinned; the U-32 success message/
   backend/fields stay exact and clipboard restoration on write/post failure still passes.

### Addendum (2026-12-27, RE12 `RT154`)

The clipboard gaps from §3 are frozen as **RD-38 / D-39** and the feasible pending-restore path is
now implemented: `crates/cu-macos/src/input/paste_deliver.rs` exposes
`restore_pending_clipboard_with` (core over `&mut PendingClipboardRestoration` with injected
generation and restore callbacks) and `restore_pending_clipboard_on_shutdown` (locks the pending
registry, reads `ffi::clipboard_generation()`, restores each entry only when the generation is
unchanged and skips a changed board); `crates/cu-service/src/lifecycle.rs` adds
`ClipboardRestoreHook` (registered in `crates/cu-service/src/main.rs`), whose `on_shutdown` calls
it before the runtime socket is removed. Non-text full-pasteboard preservation/restore remains a
frozen target-only safety divergence: `pasteboard_is_plain_text_only` refuses a non-text board
with typed `PlatformError::Unavailable` before any write. `inheritedPrevious` chain-inheritance is
not implemented and is recorded as frozen unimplemented in RD-38.

---

## 5. U-53 — `drag_paths` `system_deliver_stroke`

### What the pinned 0.7.10 binary does

- `ServiceIPC.ToolRouter.dragPaths(Foundation.Data) -> ServiceIPC.DragPathsResult` @ `0x1003931fc`
  (`sym-addr-demangled-all.txt:6393`, closure `0x100395b80`:6394; 0.7.6 note address
  `0x100332eec`, `drag-paths.md:1`).
- `static ToolRouter.cursorIntrusionInWindow(previous:current:window:)` @ `0x100393100` (`:5132`;
  specialized `:5133`, PDG `p4-drag_paths-cursorintrusioninwindow-previous-current-window.c`);
  `static ToolRouter.dragPathsCursorAbortEnabled(argument:environment:)` @ `0x100393110` (`:5467`);
  `reanchorOnAXFrameIfRehomed` and `axRehomeAlternateWindow` PDG
  `p4-drag_paths-reanchoronaxframeifrehomed-pid-anchor.c`; `anchorIsFresh` @ `0x1002ff124`
  (`:13807-13809`).
- `BackgroundInput.bgDragPaths(pid:window:paths:pressSeconds:gapSeconds:pathGapSeconds:
  activateChromium:onPathDone:) throws -> Int` @ `0x10007c390` (`:18288`), with the specialized
  post helper `post #1 (_: CGEventType, _: PathPoint, phase: Int64, pressure: Double) throws` @
  `0x10007dbd8` (`:18289`); `BackgroundInput.withFrontGatedProcessActivation` @ `0x10008f27c`
  (`:19440`). Adjacent drag helpers exist (`dragEventSpecs` @ `0x1000889ac`:18493,
  `dragEventClickState` @ `0x1000889dc`:18789, `dragHoldInterval` @ `0x100088a0c`:18584,
  `dragStepInterval` @ `0x100088a10`:18586, `dragHoverDwellInterval` @ `0x100088a14`:19020).
- Full preflight/gate order is recovered in `docs/re/notes/drag-paths.md:40-172` and
  `docs/re/pdg/drag-paths.c`:
  1. decode `DragPathsArgs`; decode error `"bad drag_paths args: "` (21 B, file offset
     `0x61f080`) + `String(describing:)`;
  2. `paths` cardinality `1...500` (`"paths must contain 1...500 items"`, 32 B,
     `0x61f410`); per-path validation prefixed `paths[\(i)]: ` (built from `"paths["` +
     `"]: "` small-string immediates), points `2...1024` (`0x61f0d0`, 35 B), every point finite
     (`0x61f0a0`, 40 B), `hold_ms` `0...1000` (`0x61f3d0`, 27 B), `step_ms` `0...100`
     (`0x61f3b0`, 26 B), `steps` `1...500` (`0x61f3f0`, 24 B);
  3. `resolveExplicitPid(pid:app:)`; explicit flag decides anchor pre-check under `NSLock` via
     `ScreenshotAnchorStore.anchor(pid, 0, 1)`;
  4. `burstValidate(pid:windowID:verifyAfter:)` and `ensurePermissionsSync(needsAX:true, ...)`;
     no burst context and missing permissions → `permissionFailure(0)` + `PermissionRecovery`;
  5. `prepareExplicitActionWindow(pid, windowID, app, screenshotID, false, 1, burst)`;
  6. `CFAbsoluteTimeGetCurrent()` timing start; anchor fetch after preparation; missing →
     `ScreenshotAnchorPolicy.missing`;
  7. pending-editor-write guard: `NSRunningApplication.runningApplicationWithProcessId(pid)` →
     `launchDate` (fallback `Date()`) → `PendingEditorWrites.Scope(pid, window, date)`; hit →
     342-byte refusal `"screenshot withheld: this renderer's mirror lagged behind an issued edit
     while fully covered, so its backing image may still show pre-edit content. Old screenshot
     coordinates are invalid. Use the current AX tree for supported operations; a new screenshot
     requires the window to be fully exposed and repainted. No window was moved or activated"`
     (file offset `0x61eb70`) with `results` false for every path;
  8. window identity: `Windows.WindowInfo(windowID:)`, `reanchorOnAXFrameIfRehomed`,
     `axRehomeAlternateWindow`, `ScreenshotAnchorPolicy.anchorIsFresh(..., epsilon = 2.0)` with
     double `0x4000000000000000`; stale → clear anchor under lock and error `"window_id <id>"`
     + `" is no longer available — call get_app_state again"` (`0x61e9e0`, 52 B) or
     `" moved or resized since its screenshot — call get_app_state again"` (`0x61ea20`, 67 B);
  9. app-kind detection: `AXTree.detectAppInfo(pid)` (Electron flag), `BackgroundInput.isQtApp(pid)`
     -> Chromium/activation flag (Electron or non-Qt);
  10. cursor guard default: `abort_if_cursor_in_window` nil ⇒ enabled unless
      `KIMI_CU_DRAG_PATHS_CURSOR_ABORT` (31 B, file offset `0x61a707`) equals `"0"`; pre-sample
      `CGEventCreate(NULL)` + `CGEventGetLocation` + `+NSEvent pressedMouseButtons`; valid sample
      with buttons != 0 inside window → immediate refusal
      `"the real mouse button is pressed inside the target window"` (57 B, `0x61f370`); otherwise
      one `NSThread sleepForTimeInterval:` **0.1 s** (`0x3fb999999999999a`), re-sample, and
      `cursorIntrusionInWindow` refusing with button-down (57 B) or
      `"the real cursor moved inside the target window"` (46 B, `0x61f440`); refusal suffix
      `" — refusing to post the batch (abort_if_cursor_in_window); wait for the real cursor to
      leave or rest and retry"` (112 B, `0x61f2f0`); post-run no-paths-posted suffix
      `" — no paths posted (abort_if_cursor_in_window); wait for the real cursor to leave or rest
      and retry"` (101 B, `0x61f1f0`);
  11. cancellation via `TaskLocal.get` / `ToolExecutionCancellation.isCancelled/refusal`;
  12. post strokes inside `BackgroundInput.withFrontGatedProcessActivation(pid, 0, closure)` with
      context capturing pid, window, `[DragPathItem]`, abort flag, cursor witness, window rect,
      Chromium flag, results and pending writes; engine `bgDragPaths(...)`; mid-batch abort text
      prefix `" — aborted mid-batch with "` (28 B, `0x61f100`) + n + `" paths posted (posted
      strokes are NOT rolled back); wait for the real cursor to leave or rest, re-observe the
      target, and resume from the first false entry in results"` (166 B, `0x61f120`), with
      `" also rejected: "` (16 B, `0x61f1d0`) joining secondary reasons; posted strokes are not
      rolled back;
  13. `burstRecord(pid, window, ...)`, fold results (`results` length = paths.count,
      `delivered = true count`, `total = paths.count`, `ms = elapsed × 1000` checked conversion),
      debug log `"drag_paths <delivered>/<total> in <ms>ms"`, result assembly
      (`" paths failed"`, `"rejected: "` 10 B at `0x61f1d6`, `" ("`, `"): "`,
      `" strokes posted; re-observe before resuming"` 43 B at `0x61f2c0`).
- Stroke semantics from the pinned 0.7.10 tools schema (file offset `0x61a324`, address
  `0x10061a324`): each path is a stroke, points are screenshot pixels, a dab is a 2-point path
  `[x,y] -> [x+1,y]`, each stroke visits every supplied point in order with **one mouse-down and
  one mouse-up**; `steps` is the total interpolation budget increased to preserve all waypoints;
  intermediate waypoints dwell **at least 35 ms** to resist event coalescing; two-point timing is
  unchanged; result fields `{ok, results, delivered, total, ms, cursor_in_window?}`; guard default
  and non-rollback described.

### Current production stub

`crates/cu-macos/src/input/drag_paths_deliver.rs:460-464` — `system_deliver_stroke(_pid, _path)`
returns `Err(PlatformError::Unavailable)` with the comment that the `BackgroundInput.dragPaths`
engine body is outlined and not in the p4-drag_paths PDG (Gap 43). The surrounding host seams
(anchor store, pending-writes, cursor witness via `crate::ffi::cursor_witness()` at
`crates/cu-macos/src/input/drag_paths_deliver.rs:449-450` and `crates/cu-macos/src/ffi.rs:4008-4031`,
activation at `:453-458`) exist; core `in17_drag_paths_cursor_guard` at
`crates/cu-core/tests/integration/in.rs:3041` drives injected hosts.

### Evidence limiting recovery

The `bgDragPaths` engine body and its `post #1` helper are not decompiled; the event-level stroke
trace (NSEvent/CGEvent types, coordinates, flags, pressure, event numbers, timestamps, per-segment
interpolation schedule, and the exact `pressSeconds`/`gapSeconds`/`pathGapSeconds` values) is not in
`docs/re/notes`/`docs/re/pdg`. The existing `input/drag-synthetic.json` fixture is for `drag`, not
`drag_paths`, and was not used to infer a trace. New fixture
`fixtures/kimicu-0.7.10/input/drag-paths-stroke.json` therefore records the schema-level stroke
semantics and the full recovered preflight/guard/string contract, with `event_level_trace: null`
and an explicit unrecovered note.

### Recommendation: `fixed` (proposed RD-33 / D-36)

Target contract: implement `system_deliver_stroke` with the recovered schema semantics using
pid-scoped delivery — one left mouse-down, moves through every supplied point in order, a dwell of
at least 35 ms at intermediate waypoints, one left mouse-up — forwarding the path's
`hold_ms`/`step_ms`/`steps` and never using global post, HID or cursor warp; keep the full
preflight, cursor guard (default on, 0.1 s re-sample, exact reasons/suffixes), anchor freshness
2.0 s, pending-write refusal, mid-batch non-rollback, `paths[i]: ` prefixes and result folding
byte-exact. RD-33/D-36 record that the source `bgDragPaths` event bytes and interpolation timing
constants are unrecovered and the target freezes the schema-level stroke contract.

Rejected option: invent a CGEvent/NSEvent byte stream or exact `pressSeconds`/`gapSeconds` values
from the symbol names, or leave `system_deliver_stroke` returning `Unavailable` without a
documented divergence and regression test.

### RT101 assertions (concrete) — fixture `input/drag-paths-stroke.json`

1. Read `fixtures/kimicu-0.7.10/input/drag-paths-stroke.json` and assert the exact literals/lengths:
   `bad drag_paths args: ` (21), `paths must contain 1...500 items` (32),
   `points must contain 2...1024 points` (35), `every point must be a finite [x, y] pair` (40),
   `hold_ms must be in 0...1000` (27), `step_ms must be in 0...100` (26),
   `steps must be in 1...500` (24), 342-byte screenshot-withheld message, 52/67-byte window
   messages, 57/46-byte cursor reasons, 112-byte refusing suffix, 101-byte no-paths-posted suffix,
   28-byte mid-batch prefix + 166-byte suffix, `"resume from the first false entry in results"`.
2. Preflight order in core (already covered by `in17_drag_paths_cursor_guard`): pid resolution,
   anchor check, burst/permission, prepare-window, pending-editor-write refusal, window identity,
   anchor freshness **2.0 s** (assert `ANCHOR_FRESHNESS` = 2 s), cursor guard default on with
   `ANTON_CU_DRAG_PATHS_CURSOR_ABORT=0` opt-out (source env name recorded as provenance only).
3. Cursor guard: valid pre-sample with button down inside window refuses immediately (no sleep,
   no post); otherwise exactly one 0.1 s (`CURSOR_RESAMPLE_DELAY`) re-sample; intrusion reason
   button (57) or moved (46); results all false; nothing posted.
4. `MacDragPathsHost::system().deliver_stroke(pid, path)` is no longer `Unavailable`: cu-macos-local
   test drives `system_deliver_stroke` through an injected post boundary and asserts one down, a
   move per supplied point in order, intermediate waypoint dwell >= 35 ms, one up, pid-scoped only;
   per-path results preserve order; a mid-batch failure stops, leaves remaining results false, and
   does not roll back posted strokes (message includes `"posted strokes are NOT rolled back"` and
   the first-false-entry resume text).
5. Stroke timing constants and result math: `delivered = true count`, `total = paths.count`,
   `ms = elapsed × 1000` integer, debug line `drag_paths {d}/{t} in {ms}ms`; assert `paths[i]: `
   prefix characters separately.

---

## Unrecovered register (do not guess)

| Item | Status | Where recorded |
|---|---|---|
| U-31 staged clear+type closure body @ `0x100399bbc`; Electron event trace | unrecovered (`null`/caveat) | `input/set-value-electron.json` `electron_caveat`; this memo §1 |
| U-33 `bgDrag` body, `dragEventSpecs` field/interpolation bytes, CGEvent flags/pressure/schedule | unrecovered; only fixture-pinned NSEvent sequence | this memo §2; `drag-synthetic.json` |
| U-51 `NativeSheetContext.inspect`/`read` internals; `observeOpenMenu` classification body; semantic-menu pending-guard operation payload and its 4 message literals | unrecovered | `input/secondary-action-menu.json` `inspect_body: null`, `observe_open_menu_body: null`; this memo §3 |
| U-52 `PasteboardDataProvider.representations` key map per format (only `net.daringfireball.markdown` literal at `0x100611c10`); html byte-safe limit value; `pastePreparationIsBound`, `completeRendererPreparation`, `SyntheticActivation.begin`, preserve helper bodies; undecoded 55/21/21/73/80/61/34/93/83/69-byte literals | unrecovered | this memo §4 |
| U-53 `bgDragPaths`/`post #1` event-level trace, `pressSeconds`/`gapSeconds`/`pathGapSeconds` values, `dragEventSpecs` constants | unrecovered (`event_level_trace: null`) | `input/drag-paths-stroke.json`; this memo §5 |
| 0.7.10 vs 0.7.6 address shifts | recorded, never inferred | every section lists both where the note used 0.7.6 |

## Fixtures captured this task

- `fixtures/kimicu-0.7.10/input/secondary-action-menu.json` — U-51 (static, captured 2026-12-23).
- `fixtures/kimicu-0.7.10/input/drag-paths-stroke.json` — U-53 (static, captured 2026-12-23).

Both are 2-space indented with trailing newline and carry `kind`, `captured`, `source`, `observed`,
and `asserts`; strings were byte-length/offset checked against the pinned 0.7.10 binary. Manifest
entries are appended by the main session's process (Phase 0.1.6) and hashes recorded there.
