# 05-screencapturekit

**Probe:** whether the Screen Recording preflight API is callable and what this host currently
reports, before any ScreenCaptureKit capture is attempted.
**Status:** PASS for the preflight check; golden-host real-SCK conformance GREEN (2026-12-17);
grant transition observed 2026-12-16; live masked-auth-dialog proof PASS on the golden host
(2026-12-27, `RT158`).
**Run:** 2026-12-11 on the probe host; transition record appended 2026-12-16; golden-host
conformance record appended 2026-12-17; live masked-auth-dialog record appended 2026-12-27.

## What was run

Source (`/tmp/anton-cu-spike05.*/ScreenPreflight.swift`):

```swift
import CoreGraphics
print("CGPreflightScreenCaptureAccess() = \(CGPreflightScreenCaptureAccess())")
```

```console
$ swiftc -o /tmp/.../screen-preflight /tmp/.../ScreenPreflight.swift
compile exit=0

$ /tmp/.../screen-preflight
CGPreflightScreenCaptureAccess() = false
run exit=0
```

`CGPreflightScreenCaptureAccess()` is the non-prompting half of the pair; it was safe to run.
`CGRequestScreenCaptureAccess()` would prompt and was not called.

## Observed result

- CoreGraphics exposes the preflight call; it compiles and runs.
- `CGPreflightScreenCaptureAccess()` returns **`false`**: this host has no Screen Recording grant
  for the probe binary.
- No prompt appeared, and no capture was attempted. `SCShareableContent`,
  `SCScreenshotManager`, `SCContentFilter` and `SCStream` were not imported or exercised in this
  probe; the original binary imports all of them (see `docs/REA-FINDINGS.md`).
- As with Accessibility, the value is tied to the probe binary's code identity; the eventual signed
  app requests its own grant.

## Decision it unblocks

`RE3` can gate capture on `CGPreflightScreenCaptureAccess()` and use
`CGRequestScreenCaptureAccess()` only from the shell during onboarding. It also fixes the expected
failure mode for an ungranted run: refuse the capture with a typed permission error rather than
calling SCK and receiving an opaque failure.

## ENTRY (RE3)

`ENTRY: RE3` — ScreenCaptureKit capture. A real capture needs the **Screen Recording** TCC grant,
which cannot be granted non-interactively. The first RE3 task must, on the golden host:

- grant Screen Recording to the signed app once;
- capture a window, an app and a display region through `SCShareableContent` +
  `SCScreenshotManager` (or `SCStream`) and verify pixel dimensions, masks, and JPEG attachment
  output;
- record the preflight/grant transition (`false` → prompt → `true`) and the failure text for a
  denied grant.

This probe proves only that the preflight API is available and currently ungranted.

## Grant transition (observed 2026-12-16, RE3 Phase 0)

The 2026-12-11 `false` reading was for the unsigned ad-hoc probe binary. The grant now follows the
signed test harness identity:

- **Signed build under test:** `/tmp/anton-cu-screenprobe/AXProbe.app` (RD-20 signed harness),
  bundle id `ca.buckaway.anton-cu.harness`, G2 Developer ID team `MARK BUCKAWAY (XYXZZT45G4)`,
  hardened runtime (`flags=0x10000`), launched via LaunchServices with
  `open -n /tmp/anton-cu-screenprobe/AXProbe.app`. This is the signed bundle identity used for the
  RE3 golden-host evidence, the same precedent as RE2 (`17-observation-plane.md`).
- **Command and output (recorded in `/tmp/anton-cu-screenprobe-result.txt`):**
  `AXIsProcessTrusted=true`, `CGPreflightScreenCaptureAccess=true`.
- **Transition:** `CGPreflightScreenCaptureAccess()` moved `false` (2026-12-11, unsigned probe) →
  `true` (2026-12-16, signed harness after the test-host grant). The grant was made through the
  macOS 27.3 Privacy & Security → System & App Protection Override pane on the development host;
  this is a **test-host fact only** (`RD-22`; the product path remains per-app **Choose App** for
  the signed Anton-CU app, and the broad override is never instructed or relied on).
- **Denied-grant text:** when the preflight returns `false`, `Screenshot.Screenshot.capture`
  (`0x100204560` in 0.7.10) throws `ScreenshotError` case 2 with no payload and no prompt/retry; the
  target reproduces the typed case-2 failure (`docs/runbooks/permissions-and-tcc.md` G-10). The
  target's preflight is immediate and non-prompting (`CGRequestScreenCaptureAccess` stays in the
  shell onboarding, never the capture path).
- The three 0.7.10 screenshot fixtures (`screenshots/jpeg-encode.json`, `pixel-payload.json`,
  `lease-pool.json`) are captured statically from the 0.7.10 binary rather than from user content;
  real ScreenCaptureKit capture conformance was executed on the golden host with this harness
  identity on 2026-12-17 and is recorded below.

## Phase 7 conformance record (2026-12-16, RE3; golden-host run appended 2026-12-17)

- **What landed.** Real ScreenCaptureKit Objective-C runtime wrappers and the ImageIO/CoreGraphics
  C bindings now live in the single unsafe module `crates/cu-macos/src/ffi.rs`, with direct exact
  pins `objc2 =0.6.5` and `block2 =0.6.2` and framework links for ScreenCaptureKit, CoreGraphics
  and ImageIO. `crates/cu-macos/src/capture/system.rs` runs preflight → shareable content →
  filter/config → `SCScreenshotManager` → mask → crop → JPEG ladder through ImageIO.
- **TCC-free checks exercised.** The default-gate unit tests exercised ImageIO JPEG
  encode/roundtrip and CoreGraphics RGBA conversion/downscale successfully on this host.
- **Golden-host real-SCK conformance executed 2026-12-17 and GREEN.** Real ScreenCaptureKit/ImageIO
  capture was executed on the golden host using the signed temp bundle
  `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened
  runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices). Commands:
  ```sh
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
    scripts/capture-conformance.sh --output /tmp/re3-capture-conformance.json
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
    scripts/capture-conformance.sh --window-id 2023 --output /tmp/re3-capture-conformance-window.json
  ```
  Results (all `status: ok`): preflight ok; display 2048x857, `byte_length` 30942, `is_blank=false`,
  `fnv1a64=5c1557113738f319`; subregion 320x200, `byte_length` 1884, `is_blank=true`,
  `fnv1a64=bb14c02b99e4c50c`; window 989x646, `byte_length` 82242, `is_blank=false`,
  `fnv1a64=111a1ee2ac7f60a2`. Bundle `codesign` evidence:
  `Identifier=ca.buckaway.anton-cu.harness`, `flags=0x10000(runtime)`,
  `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, valid on disk and satisfies
  Designated Requirement. No image bytes were printed or persisted.
  - **Honest scope.** Real SCK/ImageIO capture is exercised for display, subregion and window.
    Auth-dialog masking is not claimed live: it remains proven by the TCC-free seam/fixture test
    `shot06_auth_dialog_masking` (no live auth dialog was used). The `tcc-integration` GitHub job
    remains planned/not present (`O-13`); this is a recorded golden-host run, not a CI-lane pass.
    (Superseded 2026-12-27 by the `RT158` live masked-auth-dialog record below: the live proof
    passed on the golden host with `{"auth_dialog_masked": true}`; `shot06_auth_dialog_masking`
    remains the TCC-free seam proof. Superseded 2026-12-28 by `RT163`: the `tcc-integration` job
    is in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and the first green lane run
    on `main` is `52227710399` (head `edfed53`, 2026-12-28; T2 capture-conformance, T6
    auth-mask), with pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`);
    this 2026-12-17 record remains a preserved golden-host run.)
- **Reusable procedure (kept for re-runs).**
  1. Build and launch the std-only runner on the golden host with the signed harness identity
     (name only, never a secret):
     ```sh
     DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
       scripts/capture-conformance.sh --output /tmp/capture-conformance.json
     ```
     `scripts/capture-conformance.sh` builds
     `crates/cu-macos/examples/capture_conformance.rs` with
     `cargo build -p cu-macos --example capture_conformance --locked` (add `--release` to build the
     release example; `--window-id <id>` adds the window case). With the identity set, it creates a
     minimal `.app` bundle in a temp directory with bundle id `ca.buckaway.anton-cu.harness`,
     `LSUIElement` Info.plist, and the built binary, signs it with hardened runtime
     (`codesign --force --options runtime --sign "$DEVELOPER_ID_APPLICATION_IDENTITY"`), launches
     it through LaunchServices (`open -n -W ... --args --output <path>`), and prints the JSON
     result path.
  2. Without `DEVELOPER_ID_APPLICATION_IDENTITY`, the script runs the built example directly from
     the shell and prints a warning that an unsigned shell process reports `permission_denied`
     until Screen Recording is granted to the signed bundle. In that case the runner still emits
     the JSON metadata and exits non-zero with `"status": "permission_denied"` (and
     `preflight.status` `permission_denied`).
  3. The runner calls `cu_macos::capture::preflight` and `cu_macos::capture::capture` for a
     `CaptureMode::Display` capture (standard detail), a `CaptureMode::Subregion` capture with
     `Bounds { x: 0, y: 0, width: 320, height: 200 }`, and only with `--window-id <id>` a
     `CaptureMode::WindowById` capture. It never prompts TCC, never edits `TCC.db`, never uses
     `sudo`, and never prints or stores image bytes.
  4. **Evidence JSON shape (re-run reference).** One JSON object written to the `--output` file and
     stdout:
     - top level: `tool` (`"capture_conformance"`), `checksum_algorithm` (`"fnv1a64"`), `status`
       (`"ok"`, `"permission_denied"` or `"error"`; exit 0 only for `"ok"`), `preflight`
       (`status`, `error_type`, `error_message`) and `cases`;
     - each `cases[]` entry: `case` (`display`, `subregion`, optional `window`), `status`
       (`ok`, `error`, `permission_denied`), `error_type` (`message`, `crop`,
       `permission_denied` or null), `error_message` (string or null), `pixel_width`,
       `pixel_height`, `byte_length`, `is_blank`, `sampled_rect_present`, `fnv1a64`
       (16-hex-digit non-reversed 64-bit FNV-1a over `image_data`, or null) and
       `frame_readiness_failure` (string or null). Image bytes are never included.
- **Known seams not claimed as complete.** The leased-window condition
  (`maintain_window_capture && window_id != nil`) acquires/releases a `CaptureLeasePool` lease
  around the single-shot `SCScreenshotManager` capture, but does not yet run a full leased
  `SCStream`/`WindowCaptureRefresh` stream. `PreviewStore` is shared across connections through
  `PreviewStore::shared()` (a frame written on one connection is served by `preview.get` on
  another), while the RT34 fake-session seam remains until RE8 binds the real recording
  coordinator; the admin app-identity gate landed at the dispatcher boundary in PR #23
  (`peer_tier == Admin`; refusal `error_code:"unauthorized"`) and RE5 `RT53` re-proves the 11-op
  admin table.

## Live masked-auth-dialog conformance record (RT158, 2026-12-27)

- **What landed.** `scripts/auth-mask-conformance.sh` builds and signs a temporary bundle
  `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened
  runtime `flags=0x10000(runtime)`, `open -n -W`, `--output PATH`) and launches
  `crates/cu-macos/examples/auth_mask_conformance.rs`. The example checks the non-prompting
  Screen Recording preflight, spawns `osascript -e 'do shell script "true" with administrator
  privileges'`, locates the new `com.apple.SecurityAgent` / `com.apple.LocalAuthentication.UIAgent`
  window from the Quartz window list
  (`cu_macos::capture::conformance::auth_dialog_windows_on_screen`), captures that dialog-only
  window and a control display capture through the production `cu_macos::capture::capture` path,
  decodes the dialog JPEG through ImageIO (`ffi::decode_jpeg_rgba`) and evaluates the pure checks
  `auth_dialog_masked` / `max_channel_variance`. The trigger process is killed on drop before
  exit. The JSON reports counts, flags, variance and `fnv1a64` only; no image bytes are printed or
  stored. Pure checks `capture::conformance::tests::test_conformance_*` and
  `ffi::tests::test_ffi_decode_jpeg_rgba_*` run in the default unit profile (TCC-free).
- **Pass criterion.** Exit 0 only on JSON `{"auth_dialog_masked": true}`: the decoded dialog-only
  window capture is a constant blank block (maximum RGBA channel population variance 0.0, computed
  with integer-exact numerators), the control display capture of the same screen reports
  `is_blank: false`, and the dialog-only window capture reports `is_blank: true`.
- **Golden-host run executed 2026-12-27 and PASS.** Command:
  ```sh
  DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
    scripts/auth-mask-conformance.sh --output /tmp/auth-mask-conformance.json
  ```
  The run exited 0 with dialog bundle `com.apple.SecurityAgent`, layer 1000, dialog capture
  `260x400`, `byte_length` 2553, `is_blank: true`, `masked_region_variance: 0.0`,
  `fnv1a64=96fda60f1ac45afa`; control display capture `2048x857`, `byte_length` 31386,
  `is_blank: false`, `fnv1a64=2b6dd746dbb1f8cd`. Combined JSON:
  ```json
  {
    "tool": "auth_mask_conformance",
    "status": "ok",
    "auth_dialog_masked": true,
    "dialog_found": true,
    "dialog_bundle_id": "com.apple.SecurityAgent",
    "dialog_window_layer": 1000,
    "dialog_is_blank": true,
    "dialog_masked_region_variance": 0.0,
    "dialog_pixel_width": 260,
    "dialog_pixel_height": 400,
    "dialog_byte_length": 2553,
    "dialog_fnv1a64": "96fda60f1ac45afa",
    "control_is_blank": false,
    "control_pixel_width": 2048,
    "control_pixel_height": 857,
    "control_byte_length": 31386,
    "control_fnv1a64": "2b6dd746dbb1f8cd",
    "error": null
  }
  ```
  No TCC prompt, `TCC.db` edit or `sudo` was used; the authorization dialog appeared and was
  dismissed by terminating the trigger `osascript` child. The result is a host-run record, not a
  CI run id: the `tcc-integration` lane job is still pending (`RT155`/`RT163`). *(Superseded
  2026-12-28 by `RT163`: the `tcc-integration` job is in `.github/workflows/ci.yml` since PR #39
  (squash `edfed53`) and the first green lane run on `main` is `52227710399` (head `edfed53`,
  2026-12-28; T0–T7 and all required jobs success, including T2 capture-conformance and T4
  tcc-reidentity, T5 ax-conformance, T6 auth-mask, T7 signed-peer), with pre-merge
  `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`); the 2026-12-27 host-run
  record above is preserved.)*
- **Honest scope.** The dialog was triggered with `osascript` from the signed harness; the
  SecurityAgent window frame covered the whole captured window, so the masked region is the whole
  dialog-only capture. The `osascript` authorization dialog is owned by `com.apple.SecurityAgent`;
  `com.apple.LocalAuthentication.UIAgent` remains covered by the same pure filter and the
  TCC-free `shot06_auth_dialog_masking` seam test. No image bytes were printed or stored.
