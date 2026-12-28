# RE3 — Screenshots and attachments (Phase 3) — epic task sheet

**Pairing.** This sheet pairs 1:1 with `docs/execution-prompts/RE3-screenshots.md`. Same epic, same
tasks `RT29`–`RT34`, same trace ids. A change to one side is a change to both in the same PR.

| Field | Value |
|---|---|
| Epic | `RE3` — Screenshots and attachments (an agent can see the screen: window, app, region and display captures with masks and JPEG attachments) |
| Phase(s) | Phase 3 — Screenshots and attachments (`RE3`) |
| Milestone | `M3` — Screenshots: capture, masks, JPEG, five-key attachments, preview store (critical path `M3` → `M4`) |
| Size | M (6 tasks; `PROJECTPLAN.md` §2.1) |
| Owner role(s) | `tech-lead-platform` (Phase 3 owner, capture). Writer for all six tasks: `tdd-rust-writer`. |
| Status | **DONE — merged to `main` via PR #18 (squash, `1be4b58`), branch `topic/re3-screenshots` deleted** (`PROJECTPLAN.md` §2.1 register). Sheet status line, 2026-12-17: RT29–RT34 complete; gate green on the merged branch — 1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) / 92.12% branches (958/1040); PARITY §6 13/13 rows (12 match + 1 fixed, `shot11`/D-19); 34 fixtures verified; all 13 `shot::shot*` selectors plus `rt33_observation_attachments` and `rt34_preview_frame_store` in the default run; golden-host real-SCK conformance green (2026-12-17, signed harness `ca.buckaway.anton-cu.harness`; evidence in `docs/spikes/05-screencapturekit.md`); CI on PR #18 green (all 8 checks passed including `Gate success`). Exit criteria 1–8 all satisfied (see §11). |
| Topic branch | `topic/re3-screenshots` (base: `main`; merged via PR #18, branch deleted) |
| Plan refs | `PROJECTPLAN.md` §2.1 (`RE3` row), §2.2 (`RE3` deliverables/depends-on), §3 Phase 3 (Owner/Entry/Prove/Exit), §4 "RE3 — Screenshots and attachments" (RT29–RT34), §5.1 (integration tier), §5.2 (merge gate), §5.3 (security and containment), §5.6 (engineering standards), §5.7 (WBS-100%), §6 (`PR-2`, `PR-14`, `PR-15`), §7.1 (`M3`), §7.3 (RESOLVED B-3 / RD-12); `ARCHITECTURE.md` §1.1 (RD-1, RD-3, RD-4A, RD-5, RD-11, RD-12, RD-20, RD-21, RD-22), §4.1 (crate graph), §4.2 (`admin` tier incl. `preview.get`), §4.4 (Capture row), §5.1 (Attachment), §5.2 (Screenshot), §6 Flow 3, §7.6 (screenshots never persisted), §9.3 (preview frames memory-only), §9.4 (10 s cap, ≤3 extra windows); `DESIGN.md` §2.2 (port-order step 5), §2.3 (attachment `sha256`), §3.1–§3.2 (layout), §3.4 (async boundary), §4.2 (boundary rules), §5.2, §6.1 (oversize reply), §6.3–§6.5 (attachment, admin, preview), §6.7 (serialization pitfalls), §8.1–§8.3 (tiers, coverage, fixtures); `PARITY.md` §Oracle pin, §Fidelity classes, §RFR register (`RFR-8`; `RFR-6` on `shot11`), §6 (all 13 rows), §Divergences (`D-19`), §Unverified register (`U-26`–`U-28`), §Capture and promotion, §ID integrity; `REQUIREMENTS.md` `R-09`, `R-40`–`R-46`, `R-110`, `R-112`; `CI-AND-RELEASE.md` §2.1 (TCC lane), §2.2 (toolchain pins), §4.1 (canonical gate), §4.2–§4.4; `docs/source-inventory.md` §ScreenCaptureKit (332–348), §Screenshot attachments (350–359), Gaps 33–35/39 (683–689); `docs/re/notes/screenshot-capture.md` and `docs/re/notes/uds-send-result.md:119-207` (local-only and optional; when absent, use the committed `artifacts/`, `fixtures/` and `docs/source-inventory.md`); `docs/spikes/05-screencapturekit.md`; `docs/runbooks/permissions-and-tcc.md`; `docs/ANTON-CU-DESIGN-AND-FLOW.md` §8 |

## 1 Objective & outcome

The epic delivers the observe half's image path: ScreenCaptureKit capture in five modes with an
immediate typed permission preflight, auth-dialog masking, crop, JPEG encoding with the frozen
`standard`/`high` caps, the five-key attachment dict plus the RD-12 `sha256`, the shared 8 MiB
response cap, screenshot wiring into `get_app_state`/`get_window_state`, and the in-memory preview
frame store served by the `preview.get` admin op (`PROJECTPLAN.md` §2.2; `PARITY.md` §6).

**Owned artifacts (exact paths).**

| Task | Owns |
|---|---|
| RT29 | `crates/cu-macos/src/capture/mod.rs` (`preflight`), `crates/cu-macos/src/capture/mode.rs`, `crates/cu-macos/src/capture/query.rs`, `crates/cu-macos/src/capture/geometry.rs`; core seam: `crates/cu-core/src/platform.rs` (`Capture` trait), `crates/cu-core/src/screenshot.rs` (`CaptureMode`, `ScreenshotRequest`, `CaptureError`, `CaptureResult`, moved `ScreenshotDetail`), `crates/cu-core/src/lib.rs`, `crates/cu-core/src/test_platform.rs`, `crates/cu-core/src/platform/tests.rs`; macOS registration/FFI: `crates/cu-macos/src/{lib.rs,apps.rs,ffi.rs}` |
| RT30 | `crates/cu-macos/src/capture/stream.rs`, `crates/cu-macos/src/capture/pool.rs` |
| RT31 | `crates/cu-macos/src/capture/mask.rs`, `crates/cu-macos/src/capture/encode.rs`, `crates/cu-core/src/screenshot.rs` (`CaptureResult` wiring); consumes the ScreenCaptureKit/ImageIO wrappers in `crates/cu-macos/src/ffi.rs` |
| RT32 | `crates/cu-core/src/attachment.rs` (`top_level`, `per_window`, `Attachment`) + `crates/cu-core/src/attachment/tests.rs` / `attachment/tests/shot.rs`; re-exports from `crates/cu-core/src/uds/response.rs` without changing `prepare` |
| RT33 | `crates/cu-core/src/tools/get_app_state.rs`, `crates/cu-core/src/tools/get_window_state.rs` (attachment wiring only), the capture seam in `crates/cu-core/src/tools`/`RunContext`, and `crates/cu-service/src/handlers/{mod.rs,get_app_state.rs,get_window_state.rs}` wiring |
| RT34 | `crates/cu-service/src/admin.rs` (memory-only preview frame store + `preview.get` op shape, `DESIGN.md` §6.4), new `crates/cu-service/src/lib.rs` (`pub mod admin`), `crates/cu-service/Cargo.toml` lib/bin targets, and minimal `type:"admin"`/`preview.get` dispatch in `crates/cu-service/src/dispatch.rs` |

These paths are the `target_impl` cells of `PARITY.md` §6 and the `DESIGN.md` §3.2 layout; no other
module is in scope.

**Non-goals (explicit).**

- No input plane: no `CGEventPost`, no `CGEventPostToPid`, no SkyLight, no cursor movement (`RE4`).
- No AX capture, traversal, renderer, snapshot store, page lease or binding change (`RE2`); RT33
  only attaches images to results `RE2` already produces.
- No UDS framing, admission, deadline, dispatch or peer change (`RE1`/`RE5`); RT32 calls the shared
  cap and adds no second cap.
- No recording consent, session lifecycle, filter or storage (`RE8`); RT34 defines a session-source
  seam and proves the store with a fake session.
- No Swift change (`RE6` owns route `07-operation-preview`, RT67); no new tool, no new capability
  key, no protocol change.
- No persistence of any image: screenshots are never written to disk and never logged (`R-09`,
  `ARCHITECTURE.md` §7.6); preview frames are memory-only and cleared at session end.

**Addendum block.** None. No task was added, split or letter-suffixed: the epic is exactly
RT29–RT34, and no existing id is renumbered.

**Addendum (RE12 RT150, 2026-12-27).** The dropped RE3 to RE8 hand-off recorded under Documented
limitations — the RT34 preview store's fake-session seam with binding to the real producer left
to RE8 — is closed. The `RecordingCoordinator` now feeds the shared `PreviewStore`: it marks the
session live at start, captures one display frame immediately and at 1 Hz while live through the
platform `Capture` seam, stores only JPEG frames up to `PREVIEW_MAX_FRAME_BYTES` (6,290,688 bytes,
so the base64 reply stays under the 8 MiB body cap), and clears the session on stop, discard,
limit expiry, shutdown finalise and startup recovery. `preview.get` never captures. The
coordinator-to-store-to-`preview.get` half is proven by `rec19_preview_frame_producer`;
`rt34_preview_frame_store` stays green; the capture half is the production ScreenCaptureKit path
proven live by `scripts/capture-conformance.sh` in the lane.

**Addendum (RE12 RT151, 2026-12-27).** `screenshots_for` now propagates a primary or extra-window
`CaptureError` as a typed failure result (`Result::failure(error.to_string())`, `ok:false`, defaults
plus `error`, no snapshot published) instead of swallowing it, under **RD-35 / D-38**; the
`Shot/attachment` top-level row `shot09` flips to `fixed` (Shot matrix 13 rows — 11 match · 2 fixed ·
0 mismatch · 0 unverified; `PARITY.md` §Gate summary 177 rows — 143 match · 34 fixed · 0 mismatch ·
0 unverified). Covered by `test_get_app_state_screenshots_for_*` (ok and error paths, `Message`/`Crop`
Display text, `PermissionDenied` as `screen recording permission denied`, failure publishes no
snapshot); the 10 s cap and ≤ 3 extras stay unchanged.

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE3 is a service-side epic: it produces the frames, attachments and preview state the shell renders.
It cites three canonical UI documents (`docs/PROJECTPLAN.md` §2.3):

- `docs/ui/UI-DATA-MAP.md` — which service op feeds which control, what the shell stores, what it must
  never write, and how a typed error becomes copy; the `preview.get` states and the 1 Hz freshness rule
  RT34 serves.
- `docs/ui/UI-BEHAVIOUR.md` — focus order, key equivalents, non-activating panel behaviour, VoiceOver
  labels/values/hints and announcements; the preview surface (`preview-close`, `preview-retry`,
  `preview-state-*`) that RT34's frames feed.
- `docs/ui/UI-GEOMETRY.md` — measured panel/HUD/preview/card geometry, per-route height, scroll policy
  and display clamping; the preview 320 × 278 / 280 × 210 surfaces and their 16 : 10 canvas.

The ten `docs/ui/` documents are owned by the epics that authored them; RE11 owns the **references**
only and verifies these references by review; there is no automated docs gate (removed 2026-12-21).
This block changes no task, id or acceptance: RE3 still owns RT29–RT34.

**Conditions true before RT29 starts.**

1. **Phase 2 Exit passes** (`PROJECTPLAN.md` §3 Phase 2): `ax01`–`ax19` green, including
   `ax19_capture_cap_and_extras` (10 s cap, ≤3 extra windows, partial-result warning), and RT26/RT27
   merged so `get_app_state`/`get_window_state` exist for RT33 to extend.
2. **Phase-0 evidence set is present**: `docs/spikes/00-README.md` plus 01–07;
   `fixtures/kimicu-0.7.10/manifest.json` and the offline fixture verifier `scripts/fixtures-verify.sh`
   landed by RT07; the verifier passes offline from a clean checkout.
3. **RE3's spike hand-off is read and honoured**: `docs/spikes/05-screencapturekit.md` §"ENTRY
   (RE3)" lists the three things RT29 must do on the golden host, and the 2026-12-16 transition
   record shows the signed harness `ca.buckaway.anton-cu.harness` reports
   `CGPreflightScreenCaptureAccess() == true` (the earlier `false` was the unsigned 2026-12-11
   probe binary; it is evidence, not a target value).
4. **Golden host (RD-20)**: the RD-20 adopted macOS 27.3 (build 26C60) arm64 host, with the recorded
   accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use
   user; fixed display scaling and synthetic-app provisioning were not accepted and remain
   host-preparation/RT06 items; `docs/spikes/15-golden-host.md`,
   `docs/spikes/17-observation-plane.md`); macOS 14 remains the deployment floor. The **signed
   build under test** for RE3 golden-host evidence is the RD-20 signed harness bundle
   `ca.buckaway.anton-cu.harness` (G2 Developer ID `MARK BUCKAWAY (XYXZZT45G4)`, LaunchServices;
   same precedent as RE2) — the signed `AntonCU.app` release bundle does not exist until RE9. The
   harness holds the Screen Recording grant; the transition (`false` → `true`) is appended to
   `docs/spikes/05-screencapturekit.md`. The dev-host System & App Protection Override grant is a
   **test-host fact only** (`RD-22`; the product path stays per-app **Choose App**). No `TCC.db`
   access, no `tccutil` grant path and no `sudo`. If the preflight reads `false` on this harness,
   see §12 Blocking — do not start RT29.
5. **Workspace and toolchain from RT09**: `cargo check --workspace --locked` green on arm64; the six
   core traits including `Capture` exist in `cu-core`; `rust-toolchain.toml`, edition 2024, the
   workspace `rust-version`, `deny.toml` and `clippy.toml` are committed.
6. **RE3 fixtures are captured in Phase 0.** `screenshots/jpeg-encode.json` (`U-26`),
   `screenshots/pixel-payload.json` (`U-27`) and `screenshots/lease-pool.json` (`U-28`) are
   captured statically from the pinned 0.7.10 binary and committed under
   `fixtures/kimicu-0.7.10/`, hashed in `manifest.json` with kind, capture command and source-side
   assertion before RT29 starts (`PARITY.md` §Capture and promotion, steps 1–3).

**Scope guards — this epic must not touch.**

- `crates/cu-macos/src/ax.rs`, `crates/cu-core/src/observe/**` (RE2), except the two tool entry
  points RT33 extends.
- `crates/cu-macos/src/{input,skylight,ctxmenu}.rs` (RE4);
  `crates/cu-service/src/{server,conn,dispatcher}.rs` framing/dispatch (RE1/RE5).
- `apps/AntonCU/**` (RE6); `crates/cu-core/src/record/**`, `crates/cu-service/src/recording.rs`
  (RE8).
- `.github/workflows/**`, `deny.toml` bans, the coverage floor, `--ignore-filename-regex`
  (`CI-AND-RELEASE.md` §4.4): a change to any of these is a gate change needing an RD, and this epic
  makes none.
- The five source attachment keys and the `screenshot:<window_id>` id format are wire-visible and
  are not renamed (`PARITY.md` §ID integrity).

## 3 Task breakdown

Order is strict: RT29 → RT30 → RT31 → RT32 → RT33 → RT34. Every task is TDD: the named failing test
is committed first (Red), made to pass (Green), refactored without behaviour change (Refactor), then
validated through §7. No task starts before the previous task's tests are green.

### RT29 — Capture preflight, modes and geometry [PORT]

- **Build:** implement the `Capture` trait (RT09) for macOS in `crates/cu-macos/src/capture/`:
  extend `crates/cu-core/src/platform.rs` `Capture` with core-only request/result/error types in new
  `crates/cu-core/src/screenshot.rs` (`CaptureMode`, `ScreenshotRequest`, `CaptureError`,
  `CaptureResult`, move/re-export `ScreenshotDetail`; no macOS type crosses the API), update
  `test_platform.rs`/`platform/tests.rs`; `mod.rs::preflight` calls `CGPreflightScreenCaptureAccess()`
  and maps `false` to screenshot error case 2 with no prompt, retry, timer or recovery path;
  `mode.rs` implements the five modes in tag order (0 window-by-id, 1 app-by-pid smart target,
  2 window-by-id ignoring shadows, 3 subregion, 4 display); `query.rs` calls
  `getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:` with exclude-desktop **false**
  and on-screen-only **true**, awaiting the shareable-content cache and the geometry-validated
  capture cache; `geometry.rs` intersects the requested rect with the display, rejects a null or
  sub-1×1 intersection, offsets to a display-local source rect, and maps the error taxonomy case 0
  message / 1 crop / 2 permission. Add the ScreenCaptureKit ObjC wrappers and ImageIO
  `unsafe extern "C"` declarations in the single existing unsafe module
  `crates/cu-macos/src/ffi.rs`; promote `objc2 = "=0.6.5"` and `block2 = "=0.6.2"` (already
  transitive in `Cargo.lock`) to direct exact pins where needed (`config-writer`). Verify the trait
  signature carries `mode`, `cropToRect`, `windowID`, `subregion`, `detail`,
  `maintainWindowCapture` and a session owner without any macOS type crossing it (`R-112`).
- **Dev-steps:**
  1. The `docs/spikes/05-screencapturekit.md` §"ENTRY (RE3)" grant transition is recorded in
     Phase 0 (2026-12-16): the signed harness `ca.buckaway.anton-cu.harness` launched via
     LaunchServices reports `CGPreflightScreenCaptureAccess() == true`; keep that record and the
     denied-grant failure text intact. Real capture conformance runs on the golden host in Phase 7
     with the same signed harness.
  2. **Red:** commit four failing tests — `shot::shot01_permission_preflight` (integration),
     `shot::shot02_capture_modes`, `shot::shot03_shareable_content`,
     `shot::shot04_geometry_and_crop_errors` (functional, against the `test-platform` fake). Assert
     the byte-exact strings from `docs/re/notes/screenshot-capture.md:268-277` (local-only and
     optional; when absent, use the committed `artifacts/`, `fixtures/` and `docs/source-inventory.md`):
     `window <id> not found`, `panel proxy window <id> not found`,
     `region <CGRect> intersects no display`, `no app for pid <pid>`, `no display`, and case-1
     `requested window crop is outside the captured display`.
  3. **Green:** implement preflight → content query → mode dispatch → target selection → geometry.
     Map the source's `Double → Int` traps to typed geometry errors, never a panic.
  4. **Refactor + validate:** run the §7 gate; confirm the capture path contains no request call.
- **Acceptance:**
  1. `shot01_permission_preflight`, `shot02_capture_modes`, `shot03_shareable_content` and
     `shot04_geometry_and_crop_errors` are red first and green, in the default `cargo nextest run`
     (no filter, no `#[ignore]`).
  2. No prompt or retry exists: `CGRequestScreenCaptureAccess` does not appear under
     `crates/cu-macos/src/capture/`, and no timeout, sleep or retry count exists inside `capture`
     (grep assert in §7; `R-41`).
  3. The two query booleans are exact: exclude-desktop `false`, on-screen-only `true` (`R-40`).
  4. The error taxonomy is case 0 message / 1 crop / 2 permission; the case-1 string and the five
     case-0 messages are byte-exact (`PARITY.md` §6 `Shot/geometry`).
  5. `cu-macos` exposes no macOS type across its public capture API; platform errors map into the
     core taxonomy (`R-110`, `R-112`).
- **RFR-trace:** RFR-8; `R-40`, `R-41`, `R-42`, `R-110`, `R-112`.
- **Agent:** `tdd-rust-writer`

### RT30 — Stream configuration and single-shot capture [PORT]

- **Build:** in `crates/cu-macos/src/capture/stream.rs`, size the stream as
  `width/height = trunc(backingScale × rect.size)` with overflow and NaN guards mapped to a typed
  geometry error; set `showsCursor = 0`; set the shadow flags per mode
  (`setIgnoreShadowsSingleWindow` for single-window targets, `setIgnoreShadowsDisplay: 1` for tag 2);
  set `sourceRect` for sub-region captures; perform the single-shot
  `SCScreenshotManager.captureImageWithFilter:configuration:completionHandler:` call. In
  `crates/cu-macos/src/capture/pool.rs`, take a leased session from the capture-session pool **only**
  when `maintainWindowCapture && window != nil`; otherwise use the single-shot path.
- **Dev-steps:**
  1. `fixtures/kimicu-0.7.10/screenshots/lease-pool.json` (`U-28`) is captured statically in Phase 0
     from the 0.7.10 `WindowCaptureSessions`/`CaptureSessionPool` disassembly (pool idle 30.0 s,
     automaticMaintenance true, maximumEntries 4, release/reuse deadline now+30.0, sweep keeps
     now < deadline, 1 s maintenance tick, owner close/transfer) and hashed in `manifest.json`.
  2. **Red:** commit `shot::shot05_stream_configuration` (functional) and
     `shot::shot13_lease_pool` (integration, reading `screenshots/lease-pool.json`).
  3. **Green:** implement the stream configuration and the two capture paths; a sub-1×1 region fails
     with RT29's typed geometry error and never reaches SCK.
  4. **Refactor + validate:** run the §7 gate; assert no upscale on a 1× display and a 2× display.
- **Acceptance:**
  1. `shot05_stream_configuration` and `shot13_lease_pool` are red first and green; `shot13` is
     fixture-gated from `screenshots/lease-pool.json` (`U-28`).
  2. No upscale exists: the requested pixel size is `trunc(backingScale × rect.size)` and never
     exceeds the display's native backing size on either scaling factor.
  3. A sub-1×1 region returns the typed geometry error from RT29 and performs no capture call.
  4. `showsCursor` is off on every path (`R-42`).
  5. The leased pool is used only under `maintainWindowCapture && window != nil`; if the `U-28`
     fixture cannot pin expiry, `shot13` stays `unverified` and Phase 3 is blocked — the task does
     not invent pool semantics.
- **RFR-trace:** RFR-8; `R-42`, `R-110`.
- **Agent:** `tdd-rust-writer`

### RT31 — Masking, crop and JPEG [PORT]

- **Build:** in `crates/cu-macos/src/capture/mask.rs`, blank every window whose owning application
  bundle id is exactly `com.apple.SecurityAgent` or `com.apple.LocalAuthentication.UIAgent` and whose
  frame intersects the display; apply masks **before** crop and encode. In
  `crates/cu-macos/src/capture/encode.rs`, crop after capture (`cropWindowImage`, with a crop miss
  returning case 1 `requested window crop is outside the captured display`) and encode JPEG through
  ImageIO per `detail` ∈ {`standard`, `high`}, applying the frozen dual caps (long edge ≤ 2048,
  short edge ≤ 1536) with no upscale. The 0.7.10 fixture pins the encode path: both details use the
  same caps; `downscale` rounds to the capped target (`frinta`, clamp ≥ 1); JPEG starts at quality
  0.8 (options key `kCGImageDestinationLossyCompressionQuality`) and retries at −0.2 (0.8 → 0.6 →
  0.4 → 0.2) while the encoded data exceeds 921,600 bytes and quality > 0.3. In
  `crates/cu-core/src/screenshot.rs`, carry
  `CaptureResult { imageData, pixelWidth, pixelHeight, sampledRectInWindow, isBlank }` plus
  `frameReadinessFailure: Option<String>`.
- **Dev-steps:**
  1. `fixtures/kimicu-0.7.10/screenshots/jpeg-encode.json` (`U-26`) is captured statically in Phase 0
     from the 0.7.10 `ScreenshotDetail`/`downscale`/`jpegData`/`encodeCapture` disassembly (decoded
     dimensions, caps, quality ladder, ImageIO calls) and hashed in `manifest.json`.
  2. `fixtures/kimicu-0.7.10/screenshots/pixel-payload.json` (`U-27`) is captured statically in
     Phase 0: `Data.base64EncodedString(options: [])` at `0x1003f6410` stored into
     `BoundedScreenshot.image_base64`, and `isBlank` = lumaStats present with stddev < 1.5; hashed
     in `manifest.json`. If the fixture cannot prove both, stop at Green step 1 with a typed refusal
     on the image path and report §12 Blocking — do not guess.
  3. **Red:** commit `shot::shot06_auth_dialog_masking` (integration: a synthetic auth dialog is
     present and is blank in the output), `shot::shot07_jpeg_detail` (functional, fixture-gated from
     `screenshots/jpeg-encode.json`) and `shot::shot08_pixel_payload` (functional, fixture-gated from
     `screenshots/pixel-payload.json`).
  4. **Green:** implement mask → crop → encode in that order; assert with a spy encoder that it
     receives a masked image. Exercise both `detail` values and a 1× and 2× display.
  5. **Refactor + validate:** run the §7 gate.
- **Acceptance:**
  1. `shot06_auth_dialog_masking` and `shot07_jpeg_detail` are red first and green; `shot07` is
     fixture-gated from `screenshots/jpeg-encode.json` (`U-26`).
  2. Masking happens before crop and encode, and both bundle ids are byte-exact (`R-42`, `R-43`).
  3. `CaptureResult` carries the blank flag, pixel dimensions and `sampledRectInWindow`; a crop miss
     returns the case-1 string byte-exact.
  4. `shot08_pixel_payload` (`U-27`) is fixture-gated from `screenshots/pixel-payload.json`; until it
     is proven the image path fails typed and never guesses the base64 source or the blank-flag
     derivation.
  5. `detail` accepts exactly `standard` and `high`; the 2048/1536 dual caps are applied and native
     pixels are never upscaled (`artifacts/tool-schemas.json`, `screenshot_detail`).
- **RFR-trace:** RFR-8; `R-42`, `R-43`.
- **Agent:** `tdd-rust-writer`

### RT32 — Attachment assembly and response cap [PORT]

- **Build:** in `crates/cu-core/src/attachment.rs`, build the top-level attachment with the five
  source keys — `id: "screenshot"`, `screenshot_id` (fallback the literal `"screenshot"`),
  `mime_type: "image/jpeg"`, `byte_length` (decoded length), `data_base64` (the original base64
  string) — plus the RD-12 `sha256` over the decoded image bytes; build per-window attachments with
  `id = "screenshot:" + window_id` (fallback the array index), `screenshot_id`, `window_id`
  (fallback `0`), `mime_type`, `byte_length`, `data_base64`, `sha256`, and drop an element whose id
  equals the top-level `screenshot_id`. Make `attachment.rs` the single source of truth and re-export
  `Attachment`, `top_level`, `per_window` from `crates/cu-core/src/uds/response.rs`; keep `prepare`
  + its 300-byte `response_too_large` text in `response.rs` (gate 7.6 single non-test mention) and
  keep `uds06`/`uds07` green. The shared cap sizes the response after the top-level `image_b64` is
  removed and base64-decoded; over the cap the shared path re-encodes `response_too_large` and
  closes with no frame if still oversize. SHA-256 reuses existing `sha2 = "=0.10.9"` and
  `cu_core::uds::handshake::sha256_hex` over decoded bytes (settled, no new crate).
- **Dev-steps:**
  1. **Red:** commit `shot::shot09_top_level_attachment`, `shot::shot10_per_window_attachment`,
     `shot::shot11_attachment_sha256` (unit) and `shot::shot12_response_cap` (integration, real
     socket).
  2. **Green:** implement `top_level`, `per_window` and `Attachment`; compute `sha256` over the
     decoded bytes and assert it differs from the digest of the base64 text; assert an empty
     `attachments` array (never null) when no image is present.
  3. **Green:** remove `image_b64` from `value` before sizing and drive the shared cap; assert the
     300-byte 0.7.10 `response_too_large` text is **not** re-implemented here (`U-02` owns it,
     RE1/RE5).
  4. **Refactor + validate:** run the §7 gate; assert no image bytes are written to disk or stderr.
- **Acceptance:**
  1. `shot09_top_level_attachment`, `shot10_per_window_attachment`, `shot11_attachment_sha256` and
     `shot12_response_cap` are red first and green.
  2. `sha256` is computed over the decoded image bytes (RD-12 / `D-19`) and `byte_length` is the
     decoded length, not the base64 length.
  3. The top-level dict has exactly the five source keys plus `sha256`; `screenshot_id` falls back to
     `"screenshot"`; per-window ids are `screenshot:<window_id>` (fallback index) and dedupe against
     the top-level id.
  4. An over-8-MiB encoded response produces `response_too_large` and then a close if still oversize,
     through the shared `prepare`; the task adds no second cap and no new error text.
  5. No image is persisted or logged anywhere in the path (`R-09`).
- **RFR-trace:** RFR-8 (the `shot11` row carries `RFR-6` + `D-19`; the task's trace pointer stays
  RFR-8 as `PROJECTPLAN.md` §4 states); `R-09`, `R-44`, `R-45`.
- **Agent:** `tdd-rust-writer`

### RT33 — Wire screenshots into observation [PORT]

- **Build:** add a capture seam to `RunContext` and `HandlerPlatform::capture()` (wired in
  `crates/cu-service/src/handlers/{mod.rs,get_app_state.rs,get_window_state.rs}` and all test
  contexts). In `crates/cu-core/src/tools/get_app_state.rs` and
  `crates/cu-core/src/tools/get_window_state.rs`, attach the primary screenshot on the paths that ask
  for one — `get_app_state` `mode: "full"` or `"image"`, and `get_window_state` when
  `include_screenshot` is not `false` (subject to RT27's bug-compatible guard) — plus at most three
  extra-window attachments from `additional_window_ids` (max 3, including same-app transient windows
  included automatically), and ship the partial result with RE2's warning when the 10 s capture cap
  is hit.
- **Dev-steps:**
  1. **Red:** author the failing integration test
     `cu_core::tools::get_app_state::rt33_observation_attachments` — an end-to-end `get_app_state`
     (`mode: "full"`) returns `tree_text` and `attachments` in one typed result. This name is this
     sheet's proof name: RT33 owns no `PARITY.md` §6 row, so no parity selector is added or
     renumbered.
  2. **Red:** add cases for the extra-window cap (primary + 3, never 4), dedupe (same rule as
     `shot10`), `mode: "ax"` attaching nothing, and a masked auth dialog being absent from the
     returned image.
  3. **Green:** attach the primary screenshot and the extras; reuse RT32's assembly and RT26's cap and
     warning; do not re-implement either.
  4. **Refactor + validate:** run the §7 gate; confirm `ax19_capture_cap_and_extras` is unchanged and
     green.
- **Acceptance:**
  1. An end-to-end `get_app_state` (`mode: "full"`) returns `tree_text` and `attachments` in one typed
     result, red first then green.
  2. The extra-window cap is exact: one primary plus at most three extras.
  3. Dedupe matches `shot10`; no duplicate attachment ids appear.
  4. A masked auth dialog is absent from the returned image (integration, golden host).
  5. The 10 s cap, the partial-result warning and `ax19_capture_cap_and_extras` stay RE2's: unchanged
     and green. This task only attaches.
- **RFR-trace:** RFR-8. RT33 owns no `R-id` row in `PROJECTPLAN.md` §5.7; its proof is the named
  test above plus the Phase 3 Exit bullet on `get_app_state` attachments.
- **Agent:** `tdd-rust-writer`

### RT34 — Preview frame store and `preview.get` [PORT]

- **Build:** in `crates/cu-service`, hold at most the latest bounded frame per live session in
  memory, expose it through the `preview.get` admin op shape (`session_id?` → the latest bounded
  preview frame for the live session, or `unavailable`; memory only — `DESIGN.md` §6.4), and clear
  the frame when the session ends. The store lives in `crates/cu-service/src/admin.rs` exposed by a
  new `crates/cu-service/src/lib.rs` (`pub mod admin`); the capture path writes the latest frame
  only while a live session exists and `preview.get` never captures. State mapping: frame → `live`;
  no live session → `waiting`; explicitly requested absent/ended session or undecodable frame →
  `unavailable`. Add minimal `type:"admin"`/`preview.get` dispatch in
  `crates/cu-service/src/dispatch.rs` with an injected app-identity gate seam (full admin tier
  remains RE5 `RT53`). The store takes an opaque session id from a session-source seam so a fake
  session can drive it; RE8 (RT75/RT82) binds the seam to the real recording coordinator.
- **Dev-steps:**
  1. **Red:** author the failing functional test
     `cu_service::admin::rt34_preview_frame_store` with a fake session: latest-frame-only (a second
     frame replaces the first and one session never holds two), memory-only (no file appears under a
     temporary state root), clear-on-end (after end, `preview.get` returns `unavailable`).
  2. **Red:** add cases for an unknown/absent session returning `unavailable` (never a stale frame)
     and for a tool-tier peer being refused the op.
  3. **Green:** implement the store and the op; no disk, no log, no retention beyond the live session.
  4. **Refactor + validate:** run the §7 gate; confirm `uds33_admin_messages` is not modified (RT53
     re-proves the gate).
- **Acceptance:**
  1. The fake-session test proves latest-frame-only, memory-only and clear-on-end, red first then
     green.
  2. The `admin` gate is applied — app-identity peers only — and is proven again in RT53
     (`uds33_admin_messages`).
  3. An absent or ended session returns `unavailable`, never a stale frame.
  4. No file is created under the state root, and no frame content reaches stderr (`R-09`, `R-46`).
  5. The store holds one frame per live session; a second live session does not overwrite the first.
- **RFR-trace:** RFR-8; `R-09`, `R-46` (shared with RT67, which renders it in `RE6`).
- **Agent:** `tdd-rust-writer`

**Epic RFR-trace summary**

| Task | Deliverable | Gate rows / proof | RFR | R-ids |
|---|---|---|---|---|
| RT29 | preflight, five modes, shareable-content query, geometry errors | `shot01`, `shot02`, `shot03`, `shot04` | RFR-8 | `R-40`, `R-41`, `R-42`, `R-110`, `R-112` |
| RT30 | stream configuration, single-shot capture, leased pool | `shot05`, `shot13` (`U-28`) | RFR-8 | `R-42`, `R-110` |
| RT31 | auth-dialog masking, crop, JPEG, `CaptureResult`, pixel payload | `shot06`, `shot07` (`U-26`), `shot08` (`U-27`) | RFR-8 | `R-42`, `R-43` |
| RT32 | five-key attachments + `sha256`, per-window ids + dedupe, 8 MiB cap | `shot09`, `shot10`, `shot11` (`D-19`), `shot12` | RFR-8 (`RFR-6` on `shot11`) | `R-09`, `R-44`, `R-45` |
| RT33 | screenshots attached to `get_app_state`/`get_window_state` | `rt33_observation_attachments` (this sheet's proof name) | RFR-8 | — (no `R-id` row in §5.7) |
| RT34 | preview frame store + `preview.get` | `rt34_preview_frame_store` (this sheet's proof name) | RFR-8 | `R-09`, `R-46` |

Thirteen `shotNN` rows are the epic's parity gate: the target end state is 9 `match`
(`shot01`–`shot06`, `shot09`, `shot10`, `shot12`), 1 `fixed` (`shot11`, `D-19`), 3 `unverified`
(`shot07`, `shot08`, `shot13`, closed by the `U-26`–`U-28` fixtures). Baseline correction on the
first commit: the 10 rows currently prefilled `match`/`fixed` without a landed test —
`shot01`–`shot06` and `shot09`–`shot12`, including the `fixed` `shot11` — are set to `unverified`
in Phase 0 and each flips with its green test/fixture in the owning task. Phase 3 does not exit
while any of the thirteen is `unverified`.

## 4 TDD protocol

**Test-first order.** Strictly serial, one task at a time, in the order RT29 → RT30 → RT31 → RT32 →
RT33 → RT34. Each task commits its named failing test(s) before any implementation, in the default
`cargo nextest` run: no `#[ignore]`, no feature gate, no profile filter (`PROJECTPLAN.md` §5.1;
`CI-AND-RELEASE.md` §4.2 "Tier coverage"). Red is a committed test that fails for the intended
reason; a test that passes before the implementation is a finding.

**Oracle and fixture sourcing.** The oracle is the pinned binary plus the committed artifacts, never
`main` or a date (`PARITY.md` §Oracle pin: binary SHA-256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, repo pin
`f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`). The source has no test suite (Gap 2), so every capture
asserts the source side **before** writing (`PARITY.md` §Capture and promotion step 2). RE3's three
fixtures and what each must prove:

| Fixture | Row | Must prove |
|---|---|---|
| `fixtures/kimicu-0.7.10/screenshots/jpeg-encode.json` | `U-26` | JPEG quality/ImageIO call selected by `standard`/`high`; decoded dimensions |
| `fixtures/kimicu-0.7.10/screenshots/pixel-payload.json` | `U-27` | Where `image_base64`/`image_b64` is produced and how `isBlank` is set |
| `fixtures/kimicu-0.7.10/screenshots/lease-pool.json` | `U-28` | Leased pool lifetime/expiry and reuse across captures |

Each lands with its `manifest.json` entry (relative path, SHA-256, kind `runtime`/`static`, exact
capture command, the assertion made on the source side, the pin) and the test that reads it, in the
same PR. Fixtures carry synthetic windows only; no user content is captured.

**Required negative/error matrix.** Every task lands its success case and at least one refusal; the
epic's matrix is:

- preflight `false` → case-2 permission error, no prompt, no retry;
- null or sub-1×1 intersection → `region <CGRect> intersects no display`;
- crop miss → `requested window crop is outside the captured display` (case 1);
- unknown window id, panel-proxy miss, `no app for pid <pid>`, `no display` → the case-0 messages;
- geometry overflow/NaN → typed error, never a panic or a silent clamp;
- a window that is not an auth agent is **not** blanked (negative mask case);
- invalid or absent base64 → no attachment, empty `attachments` array, no error frame;
- dedupe hit → the per-window element is dropped, not duplicated;
- encoded response over 8 MiB → `response_too_large`, then close if still oversize;
- `mode: "ax"` → no attachment; a fourth extra window → refused or capped exactly at three;
- absent or ended preview session → `unavailable`, never a stale frame;
- a tool-tier peer calling `preview.get` → refused.

**Coverage.** The single floor is **90% line and 90% branch** on the workspace, with non-zero raw
line and branch counts, measured by gate step 5 exactly as written in §7. The only permitted
exclusion is `src/main.rs`. The floor is never lowered, never averaged across epics, never met by a
filtered suite, and no module may be excluded to reach it. The Swift shell is outside this epic; the
epic adds no Swift and no route snapshot.

## 5 CI updates

**No workflow, job or gate-command change.** `.github/workflows/ci.yml`, `deny.toml`, the coverage
floor and the `--ignore-filename-regex` are untouched (`PROJECTPLAN.md` §5.2: "this plan adds no
job"; `CI-AND-RELEASE.md` §4.4). RE3 lands its tests in the existing jobs, and the required context
stays exactly one: **`Gate success`**. The `tcc-integration` job does not exist in
`.github/workflows/ci.yml`; the lane filter is fixed at RE4 (`CI-AND-RELEASE.md` §2.1, O-13).
**Superseded (RT163, 2026-12-28):** the `tcc-integration` job now exists in
`.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2`
(registered and online since 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`);
first green `main` run CI `52227710399` (head `edfed53`); `O-13` and `OPEN-7` are closed. The lane
remains non-PR and never a required context.

| Lane | Runner | RE3 rows that land there |
|---|---|---|
| `test` (step 4–5, part of `Gate success`) | `macos-15` | all 13 `shot::shot*` selectors — `shot01`–`shot13` — plus `rt33_observation_attachments` and `rt34_preview_frame_store`, through the platform seam, `test-platform` fake and committed fixtures (unfiltered default run) |

Real ScreenCaptureKit/TCC conformance (`shot06` mask, `shot13` lease, RT33's masked-auth-dialog
end-to-end case) runs on the golden host with the signed harness `ca.buckaway.anton-cu.harness`
launched via LaunchServices; the command and output are recorded in
`docs/spikes/05-screencapturekit.md` and `17-observation-plane.md` and linked in the PR body. The
PR body records that the `tcc-integration` GitHub job is planned/not present (O-13) and supplies
the golden-host evidence instead. **Superseded (RT163, 2026-12-28):** the `tcc-integration` job
exists in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner
`markmacmini-2` (registered and online since 2026-12-27); first green `main` run CI `52227710399`
(head `edfed53`); `O-13` and `OPEN-7` are closed. A red golden-host conformance record blocks Phase 3 Exit even
though it does not block the merge (`CI-AND-RELEASE.md` §8). No `.config/nextest.toml` change is
made: the default profile runs every test target.

## 6 Coding standards

**Standards files to read.** `~/.agents/standards/CODINGSTANDARDS-RUST.md` (toolchain, unsafe,
error handling, testing RS-1…RS-24, Miri) and `~/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`
(SPDX). Repo contracts: `DESIGN.md` §3.4 (async boundary), §4.2 (boundary rules), §6.7
(serialization pitfalls); `CI-AND-RELEASE.md` §4.2 (what each gate step proves).

**Toolchain.** Rust stable `1.100.0`, edition 2024, `resolver = "3"`
(`CI-AND-RELEASE.md` §2.2). MSRV is the value of `[workspace.package] rust-version` set by RT09 —
do not raise it in this epic. Branch coverage runs on the pinned dated nightly
(`nightly-2026-12-01` or later, with `llvm-tools-preview`); a stable-only coverage run is a false
green and fails the gate.

**Unsafe.** `cu-core` and `cu-service` carry `#![forbid(unsafe_code)]`. `cu-macos` confines `unsafe`
to the single capture FFI module, declared `#[expect(unsafe_code, reason = "...")]`, written in the
edition-2024 form (`unsafe extern "C"`, `#[unsafe(no_mangle)]`), one operation per block with a
`// SAFETY:` comment, `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks` and
`multiple_unsafe_ops_per_block` denied, a `# Safety` section on every `unsafe fn`, and Miri run on
`cu-macos` (RS-7). No `unsafe` is added elsewhere; a signature that seems to need it is restructured
first.

**Panics and errors.** No `unwrap`, `expect`, `panic`, `todo!`, `unimplemented!` or unbounded
indexing in library code; a proven invariant uses `#[expect(clippy::expect_used, reason = "...")]`
with a `# Panics` section. One `thiserror` enum per module for public errors; no `anyhow::Error` in a
public API. Every platform failure maps into the core taxonomy (`R-112`); an absent frame, a denied
permission and a missing session are typed values, never a silent `Ok`.

**Async boundary.** There is no async runtime (`DESIGN.md` §3.4). ScreenCaptureKit completion
handlers resolve a channel; the capture call is awaited by the engine thread with a timeout; a
platform callback never runs engine code on its own thread. Cancellation is an `AtomicBool` plus the
platform stop call.

**Dependencies.** Library-first, exact pins (`=`), promoted on first use; `cargo machete` clean;
`cargo deny check` clean. Banned by policy: HTTP-server and telemetry crates (`deny.toml [bans]`,
RD-7); `TcpListener`, `UdpSocket` and `NWListener` anywhere, and `TcpStream`/`NWConnection` outside
`cu-macos::safari_automation` (`clippy.toml` disallowed-types; RD-7, R-115) — no TCP listener and no
loopback listener. The only TCP client is one user-initiated `TcpStream` from
`cu-macos::safari_automation` to the service's own `safaridriver` child, under that module's sole
`#[allow(clippy::disallowed_types)]` citing RD-15; RE3 adds none. Also banned: an async runtime in the
service (`DESIGN.md` §10), third-party updater frameworks (RD-9). Banned by this epic's contract: an
image crate that replaces ImageIO as the encoder, a shell-out to `screencapture(1)` or any silent
fallback when SCK fails (`PROJECTPLAN.md` §5.3 "No silent fallback"), and a second response cap. The
SHA-256 provider is an OPEN (§12).

**Clocks and crypto.** Monotonic time only, through `cu-core::clock`; no wall clock in capture,
lease or preview expiry. SHA-256 is computed over the decoded image bytes (RD-12; `DESIGN.md` §6.7).
No token, base64 payload or frame content is ever logged.

**Security.** Screenshots are never persisted by the service and preview frames are memory-only
(`R-09`, `ARCHITECTURE.md` §7.6, §9.3). The capture path never prompts: `CGRequestScreenCaptureAccess`
is the shell's call, not the service's (`docs/runbooks/permissions-and-tcc.md` rule 2). No `TCC.db`
edit, no SIP change, no `sudo`. Fixtures use synthetic content.

**Copyright.** The SPDX line is on every new `.rs` file, matching the workspace header
(`CODINGSTANDARDS-COPYRIGHT.md`). No AI attribution in commits or PRs.

## 7 Validation required

Run from the repository root. The first block is the canonical gate, copied command-for-command from
`CI-AND-RELEASE.md` §4.1; the second block is this epic's specific assertions. **All must exit 0.**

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
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU          # route snapshot suite (DESIGN.md §8.2)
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

RE3-specific assertions (run after the canonical block):

```sh
# 7.1 The thirteen shot rows are present in the unfiltered default run (never filtered out).
test "$(cargo nextest list --locked | grep -cE 'shot::shot[0-9]{2}_')" -eq 13

# 7.2 RT33 and RT34's proof tests are present in the default run.
cargo nextest list --locked | grep -q 'rt33_observation_attachments'
cargo nextest list --locked | grep -q 'rt34_preview_frame_store'

# 7.3 The capture path never prompts (R-41; the shell requests, the service probes).
if grep -RIn --include='*.rs' 'CGRequestScreenCaptureAccess' crates/cu-macos/src/capture; then
  echo "FAIL: capture requests Screen Recording (R-41: preflight only, no prompt)"; exit 1
fi

# 7.4 Screenshots are never persisted and never logged (R-09).
if grep -RInE --include='*.rs' '(image_b64|data_base64|jpeg|imageData)' \
     crates/cu-core/src crates/cu-macos/src crates/cu-service/src | grep -E 'write|File::create|eprintln|println|log::'; then
  echo "FAIL: image bytes reach a file or a log line (R-09: screenshots never persisted)"; exit 1
fi

# 7.5 The three RE3 fixtures verify offline and are all listed in the manifest.
scripts/fixtures-verify.sh
jq -e '[.fixtures[].path] | (index("screenshots/jpeg-encode.json") != null)
       and (index("screenshots/pixel-payload.json") != null)
       and (index("screenshots/lease-pool.json") != null)' \
  fixtures/kimicu-0.7.10/manifest.json

# 7.6 No second response cap and no invented response_too_large text (R-45; U-02 owns the 300-byte 0.7.10 text).
# Non-test sources only: tests/ dirs and *_test.rs/test_*.rs are excluded.
test "$(grep -RIl --include='*.rs' --exclude-dir=tests --exclude='*_test.rs' --exclude='test_*.rs' 'response_too_large' crates/ | wc -l | tr -d ' ')" -eq 1
```

Gate 7.6 expects exactly one non-test Rust source file to mention `response_too_large` — the shared
`crates/cu-core/src/uds/response.rs`. A hit in `attachment.rs` or any other production source means
the epic grew a second cap; test-source mentions are out of scope.

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | RT29, RT30, RT31, RT32, RT33, RT34 |

**Owner split.** `.rs` → `tdd-rust-writer`; `fixtures/kimicu-0.7.10/screenshots/*.json` + the
matching `manifest.json` entries → the owning task's `tdd-rust-writer` (capture command and
source-side assertion recorded in the manifest); `docs/PARITY.md` §6 row flips and the
`docs/spikes/05-screencapturekit.md` evidence append → the epic owner in the same PR. This epic has
no shell, config or docs-only task, so no other writer is named.

**Sequential-writer rule.** One writer at a time within a compile unit. RT29–RT31 all edit
`crates/cu-macos/src/capture/**`, RT31–RT33 edit `crates/cu-core/src/{screenshot,attachment}.rs` and
`crates/cu-core/src/tools/**`, and RT34 edits `crates/cu-service`; the compile units overlap, so
**this epic is strictly serial — no two tasks run in parallel**. Parallel writers are permitted only
across disjoint compile units, and none exist here.

## 9 PR & merge

- **Branch:** `topic/re3-screenshots`, cut from `main`; one branch. Each task lands a red-first commit
  — its named test committed and failing for the intended reason before any implementation — then its
  green commit and a behaviour-preserving refactor; the PR body carries each task's red commit SHA and
  the captured failure.
- **One PR per epic**, squash-merged; the branch is deleted after merge. No direct commit to `main`
  (`main` is PR-only).
- **PR body must carry:** the task list RT29–RT34 with the gate rows each task turned green; the
  flipped `PARITY.md` §6 rows with their fixtures; the SHA-256 and manifest entry of each of the three
  RE3 fixtures; the recorded resolution of every §12 OPEN with its evidence; the golden-host
  conformance evidence (signed harness `ca.buckaway.anton-cu.harness`, LaunchServices) and the
  statement that the `tcc-integration` GitHub job is planned/not present (O-13; superseded RT163
  2026-12-28: the job now exists in `.github/workflows/ci.yml`, PR #39, squash `edfed53`, on the
  self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`;
  `O-13`/`OPEN-7` closed); the statement that
  the five source attachment keys and the `screenshot:<window_id>` format are unchanged; and the
  `sha256` decision under `D-19`/RD-12.
- **Green policy:** the required context is exactly `Gate success` on the PR head, with the branch up
  to date with `main` (strict). No merge with a red gate or a skipped heavy job. PR fixes go to
  `pr-fix-rust-writer`; a fix never edits a test to match a bug.
- A scope change updates `PROJECTPLAN.md` and the design decision list in the same PR; a new id
  appends (letter suffix + next free trace number), never renumbers.

## 10 Deployment steps

**Nothing deploys in RE3.** Phase 3 ships code into the workspace and evidence into `docs/`; no
release, no signed artifact, no install, no migration.

- **Repo-artifact ordering (binding):** fixture → manifest entry → the test that reads it → the
  `PARITY.md` §6 row flip, all in the same PR (`PARITY.md` §Capture and promotion steps 3–5). A row
  written `match` ahead of its green test is a false green and is reverted.
- **State on disk:** the epic adds no file under `~/Library/Application Support/AntonCU/`. Screenshots
  are never persisted (`R-09`); preview frames are memory-only and cleared at session end
  (`ARCHITECTURE.md` §9.3). No state-schema version changes.
- **Cutover:** the seam flips when `PARITY.md` §6 reads 13/13 `match` or `fixed` with green tests,
  the rollback path is "revert the PR" (no persisted state to migrate), and no identity is shared with
  the original app (`PROJECTPLAN.md` §5.5).
- **Downstream:** `RE4` (input verification reads a frame) starts only after Phase 3 Exit; `RE6`'s
  route `07-operation-preview` (RT67) consumes `preview.get` in its own phase and is out of scope
  here.

## 11 Exit criteria

Phase 3 Exit (`PROJECTPLAN.md` §3), restated as checkable conditions:

1. `shot01`–`shot13` are green in the gate — including `shot08_pixel_payload` (`U-27`) from
   `fixtures/kimicu-0.7.10/screenshots/pixel-payload.json` — and `shot07`, `shot08`, `shot13` read
   `match` with `U-26`, `U-27`, `U-28` closed by their fixtures, or the phase is blocked and no
   `RE4` task starts. **Status: SATISFIED** — all 13 `shot::shot*` selectors run and pass in the
   default nextest run; U-26/U-27/U-28 are closed.
2. `PARITY.md` §6 reads 13 rows, 0 `mismatch`, 0 `unverified`, 12 `match` + 1 `fixed` (`shot11`,
   `D-19`); each row cites its `PARITY.md` fixture where one is recorded, else the named source line
   or test. **Status: SATISFIED** — 12 `match` + 1 `fixed`, 0 `unverified`/0 `mismatch`.
3. The attachment dict has the five source keys (`id`, `screenshot_id`, `mime_type`, `byte_length`,
   `data_base64`) plus `sha256` over the decoded image bytes (RD-12 / `D-19`), with `byte_length` the
   decoded length. **Status: SATISFIED** — `shot09`–`shot11` green; `cu-core/src/attachment.rs`.
4. The auth-dialog mask test proves `com.apple.SecurityAgent` and
   `com.apple.LocalAuthentication.UIAgent` windows are blanked, and that a non-auth window is not.
   **Status: SATISFIED** — `shot06_auth_dialog_masking` green (TCC-free seam/fixture path;
   auth-dialog masking is not claimed from a live auth dialog; the golden-host real-SCK run under
   item 7 covers display, subregion and window only).
5. An 8 MiB+ encoded response produces `response_too_large` and then a close if still oversize,
   through the single shared cap in `crates/cu-core/src/uds/response.rs`. **Status: SATISFIED** —
   `shot12_response_cap` green; the shared cap is unchanged.
6. `get_app_state` attaches at most three extra windows and ships a partial result with a warning
   when the 10 s cap is hit; `preview.get` returns `unavailable` for an absent session and never a
   stale frame. **Status: SATISFIED** — `rt33_observation_attachments` and
   `rt34_preview_frame_store` green; `ax19_capture_cap_and_extras` unchanged and green.
7. The canonical gate (§7) exits 0 on the merge commit, and the golden-host conformance record from
   the signed harness `ca.buckaway.anton-cu.harness` is green in `docs/spikes/` and the PR body; the
   `tcc-integration` GitHub job is planned/not present (O-13; superseded RT163 2026-12-28: the job
   now exists in `.github/workflows/ci.yml`, PR #39, squash `edfed53`, on the self-hosted runner
   `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed)
   and recorded as such. **Status:
   SATISFIED** — golden-host real-SCK conformance executed
   2026-12-17 and is GREEN (evidence in `docs/spikes/05-screencapturekit.md`: display 2048x857,
   subregion 320x200, window 2023 989x646, all `status: ok`; signed bundle
   `ca.buckaway.anton-cu.harness` with hardened runtime `flags=0x10000(runtime)`; auth-dialog
   masking remains the `shot06` TCC-free seam/fixture proof, no live auth dialog used; the
   `tcc-integration` GitHub job is planned/not present, O-13; superseded RT163 2026-12-28: the job
   exists in `.github/workflows/ci.yml`, PR #39, squash `edfed53`, on self-hosted runner
   `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7`
   closed). The canonical gate is green on the
   merged branch (1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) / 92.12%
   branches (958/1040); 34 fixtures verified). PR #18 squash-merged to `main` as `1be4b58` with CI
   green on all 8 checks including `Gate success`, so the gate exit on the merge commit is green.
8. No `BLOCKING:` line is open, no `todo!()`/`unimplemented!()` remains, and no test is `#[ignore]`d
   or filtered out. **Status: SATISFIED** — no open `BLOCKING:`, no `todo!()`/`unimplemented!()`, no
   `#[ignore]`; 0 skipped in the default run.

**Status 2026-12-17 (current): DONE — merged to `main` via PR #18 (squash, `1be4b58`); branch
`topic/re3-screenshots` deleted.** Gate green on the merged branch: 1082 tests passed, 0 skipped;
coverage 92.73% lines (7184/7747) / 92.12% branches (958/1040); PARITY §6 13/13 rows (12 match + 1
fixed, `shot11`/D-19), U-26/U-27/U-28 closed; 34 fixtures verified; all 13 `shot::shot*` selectors
plus `rt33_observation_attachments` and `rt34_preview_frame_store` present in the default run.
Golden-host real-SCK conformance executed 2026-12-17 and GREEN with the signed temp bundle
`ca.buckaway.anton-cu.harness`
(Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened runtime
`flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok; display 2048x857,
`byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`; subregion 320x200,
`byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window 2023 989x646,
`byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; evidence and commands in
`docs/spikes/05-screencapturekit.md`. Exit criteria: items 1–8 all satisfied. CI on PR #18 was
green (all 8 checks passed including `Gate success`). Honest scope: auth-dialog masking remains
proven by the TCC-free seam/fixture test `shot06` (no live auth dialog used); the
`tcc-integration` GitHub job
remains planned/not present (O-13; superseded RT163 2026-12-28: the job exists in
`.github/workflows/ci.yml`, PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`;
first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed); the leased-window path tracks the pool lease around the
single-shot `SCScreenshotManager` (not a full leased `SCStream`); `PreviewStore` is shared across
connections but the RT34 fake-session seam remains until RE8; the admin gate seam landed at the
dispatcher boundary in PR #23 (`peer_tier == Admin`; refusal `error_code:"unauthorized"`), and
RE5 `RT53` re-proves the 11-op admin table. What remains for RE3: nothing — PR #18 merged with CI green and branch
`topic/re3-screenshots` was deleted locally and on the remote.

**Status 2026-12-16 (Phase 0, historical):** Phase 0 executed on `topic/re3-screenshots` after
PR #17 remediation (live 939-test count): the three RE3 fixtures
(`screenshots/jpeg-encode.json`, `pixel-payload.json`, `lease-pool.json`) are captured statically
from 0.7.10 and hashed in the manifest, the grant transition is recorded in
`docs/spikes/05-screencapturekit.md` on the signed harness `ca.buckaway.anton-cu.harness`, and the
PARITY §6 baseline correction is applied.

**Status 2026-12-16 (implementation, historical):** RT29–RT34 are complete on
`topic/re3-screenshots`; at that snapshot the PR was pending and **not** merged, the gate read 1068
tests passed / 0 skipped with coverage 92.73% lines (7177/7740) / 92.12% branches (958/1040), and
real-SCK golden-host conformance was still pending (no golden-host pass claimed at that time).
That snapshot is superseded by the 2026-12-17 current status above.

## 12 Open questions & risks

### Open questions

Each is resolved by the executing agent from the source behaviour and repo constraints; the choice
and its evidence go in the PR body. None is closed by silence.

- **Offline fixture verifier — settled: it lives at `scripts/fixtures-verify.sh`.** `RT07` commits that
  single path; `PROJECTPLAN.md` §3 Phase 0 Exit and §4 `RT07`, and `PARITY.md` §Oracle pin and §Capture
  and promotion step 3, all write it, and every `scripts/*` file carries the `.sh` suffix. Owner
  `RE1`/`RT07`; RE3 only consumes the verifier and never creates a second name.
**OPEN resolutions (settled in the RE3 execution plan, 2026-12-16; evidence recorded in the PR
body).**

- **Binding surface — resolved: (a) + the existing single FFI module.** Extend
  `crates/cu-macos/src/ffi.rs` (the crate's only unsafe module, `#![expect(unsafe_code, ...)]`) with
  ScreenCaptureKit Objective-C runtime wrappers and ImageIO `unsafe extern "C"` declarations
  (`CGImageDestinationCreateWithData`, `CGImageDestinationAddImage`,
  `CGImageDestinationFinalize`, `kCGImageDestinationLossyCompressionQuality`, `UTType.jpeg` via
  `public.jpeg`). `objc2 = "=0.6.5"` and `block2 = "=0.6.2"` are already present transitively in
  `Cargo.lock` (Cargo.lock:258,27); promote them to direct exact pins `objc2 = "=0.6.5"` and
  `block2 = "=0.6.2"` where needed (verify MSRV 1.85; `config-writer`). No second unsafe module;
  `cu-core` and `cu-service` stay `#![forbid(unsafe_code)]`.
- **SHA-256 provider — resolved: reuse the existing crate.** Use `sha2 = "=0.10.9"` (Cargo.toml:29,
  cu-core/Cargo.toml:26) and `cu_core::uds::handshake::sha256_hex` over the decoded bytes; no new
  crate and no macOS type in core.
- **Preview frame producer — resolved: (a).** The capture path writes the latest bounded frame to the
  in-memory store only while a live session exists; `preview.get` never captures. State mapping:
  frame → `live`; no live session → `waiting`; explicitly requested absent/ended session or
  undecodable frame → `unavailable`.
- **Preview store location — resolved: `crates/cu-service/src/admin.rs` via a new library target.**
  Add `crates/cu-service/src/lib.rs` exposing `pub mod admin` (keeping the `anton-cu` binary) so the
  frozen proof name `cu_service::admin::rt34_preview_frame_store` resolves; add minimal
  `type:"admin"`/`preview.get` dispatch in `crates/cu-service/src/dispatch.rs` with an injected
  app-identity gate predicate (full admin tier/peer policy stays RE5 `RT53`). Record the module path
  in `crates/cu-service/README.md`.
- **Capture trait ownership — resolved.** RT29 extends `cu-core/src/platform.rs` `Capture` with
  core-only request/result/error types in new `cu-core/src/screenshot.rs`
  (`CaptureMode`, `ScreenshotRequest`, `CaptureError`, `CaptureResult`, moves/re-exports
  `ScreenshotDetail` from `get_app_state.rs`), updates `test_platform.rs`/`platform/tests.rs` and all
  implementors; no macOS type crosses the API.
- **RT32 / RT11A reconciliation — resolved.** Create `cu-core/src/attachment.rs` holding
  `Attachment`, `top_level`, `per_window` as the single source of truth, re-export them from
  `cu-core/src/uds/response.rs`; keep `prepare` + its 300-byte `response_too_large` text in
  `response.rs` (gate 7.6 single non-test mention), keep `uds06`/`uds07` green, and add the frozen
  `shot::shot09`–`shot12` tests (test hosts: `crates/cu-macos/tests/{functional,integration}/{main.rs,shot.rs}`,
  `crates/cu-core/tests/integration/{main.rs,shot.rs}`).

### Documented limitations (2026-12-18 RE1–RE4 audit remediation)

- **Live masked-auth-dialog proof.** Owned by RE7 `tcc-integration` (`RT71`); live auth-dialog and
  TCC proof cannot run in CI, and `shot06_auth_dialog_masking` remains the TCC-free seam proof.
  **Superseded (RT163, 2026-12-28):** the `tcc-integration` lane now runs in
  `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2`
  (registered and online since 2026-12-27); first green `main` run CI `52227710399` (head
  `edfed53`); `O-13` and `OPEN-7` are closed.
- **Preview frame producer — CLOSED by RE12 RT150 (2026-12-27).** The RT34 fake-session seam is
  now fed by the real `RecordingCoordinator` producer (start capture, 1 Hz while live, bounded
  JPEG cap, clear on every stop path); `rec19_preview_frame_producer` covers the coordinator to
  store to `preview.get` chain and `rt34_preview_frame_store` stays green. See the RT150 addendum.
- **`get_window_state` screenshot attachment wiring.** The handler wiring test
  `test_handlers_get_window_state_attaches_screenshot_through_capture_seam` now exists in
  `crates/cu-service/src/handlers/tests.rs`.
- **`screenshots_for` `CaptureError` swallowing.** Documented RE3-follow-up limitation; a
  behaviour change needs a source decision.
  **Superseded 2026-12-27 by RE12 `RT151` (RD-35 / D-38):** `screenshots_for` now returns
  `Result::failure(error.to_string())` for a primary or extra-window `CaptureError` instead of
  swallowing it; the 10 s cap and ≤ 3 extras stay unchanged.
- **RT29–RT31 fixture-gated tests and Shot/query claim.** The gate tests are hardened in the
  remediation; the Shot/query `ShareableContentCache` claim is a documented RE10 parity-audit
  limitation.

### Risks

| Risk | Mitigation |
|---|---|
| `PR-14` — golden-host drift makes screenshot fixtures unstable (display scaling, OS build, synthetic window chrome). | One RD-20 golden host (macOS 27.3 (26C60) arm64; accepted deviations are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling (unrecorded) and synthetic-app provisioning (not provisioned) were not accepted and remain host-preparation/RT06 items), structural goldens (dimensions + keys, not pixels where the OS varies — `DESIGN.md` §8.3), hashed manifest; re-capture on any OS or scaling change and mark the affected rows stale (`PARITY.md` §Capture step 6). |
| `PR-2` — a fixture is fabricated or self-asserting. | Capture asserts the source side before writing; no round-trip-only test; every fixture has a command and an assertion in `manifest.json`; the verifier is offline and fails on a tampered byte. |
| `PR-15` — RT33 spans two tool handlers and could grow past one writer-day. | The task is limited to attachment wiring; the 10 s cap, the extra-window rule and the warning stay RE2's and are asserted unchanged (`ax19_capture_cap_and_extras`). A discovered second boundary is split with a letter suffix and the next free trace number, never absorbed. |
| `U-26` unrecoverable (JPEG quality/ImageIO call). | `shot07` stays `unverified`; the target does not freeze a quality by guess. Phase 3 is blocked and the decision (an RD registering a target quality, or a source capture) is escalated as a BLOCKING line. |
| `U-28` unrecoverable (pool lifetime/expiry). | `shot13` stays `unverified`; the leased path is used only under the exact condition and no expiry is invented; Phase 3 is blocked. |
| An image reaches disk, stderr or a fixture with user content. | Gate assertions 7.4 and the `R-09` contract; fixtures are synthetic; `runbooks/permissions-and-tcc.md` forbids `TCC.db` edits and host-user capture. |
| The service prompts for Screen Recording behind the user's back. | Gate assertion 7.3 (no `CGRequestScreenCaptureAccess` in the capture path) plus `shot01`; the request stays the shell's, per `docs/runbooks/permissions-and-tcc.md` rule 2. |
| Screen Recording is revoked or re-consented mid-run (macOS re-asks). | Re-probe at every operation boundary, never cache "granted"; a revoked grant yields the typed case-2 failure (`docs/runbooks/permissions-and-tcc.md` G-10). |

### Blocking

- **Resolved 2026-12-16 — golden-host Screen Recording grant.** The signed harness
  `ca.buckaway.anton-cu.harness` (G2 Developer ID `MARK BUCKAWAY (XYXZZT45G4)`, LaunchServices)
  reports `CGPreflightScreenCaptureAccess() == true`; the `false` → `true` transition is recorded in
  `docs/spikes/05-screencapturekit.md`. The dev-host System & App Protection Override grant is a
  test-host fact only (`RD-22`; product path stays per-app Choose App). If the preflight later reads
  `false` on this signed harness (grant revoked), stop before the dependent task at the last green
  commit and re-verify the harness grant.
- **Resolved 2026-12-16 — U-27 pixel payload source.**
  `fixtures/kimicu-0.7.10/screenshots/pixel-payload.json` proves `Data.base64EncodedString(options:
  [])` at `0x1003f6410` stored into `BoundedScreenshot.image_base64` and `isBlank` = lumaStats
  present with stddev < 1.5. If a later capture cannot prove one of these facts, stop at RT31 with
  the image path refusing typed (no RT33 image path, no Phase 3 Exit); fail typed rather than guess.
