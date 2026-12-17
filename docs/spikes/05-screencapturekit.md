# 05-screencapturekit

**Probe:** whether the Screen Recording preflight API is callable and what this host currently
reports, before any ScreenCaptureKit capture is attempted.
**Status:** PASS for the preflight check; ENTRY for real capture; grant transition observed 2026-12-16.
**Run:** 2026-12-11 on the probe host; transition record appended 2026-12-16.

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
  real ScreenCaptureKit capture/mask conformance runs on the golden host with this harness
  identity and is recorded here during Phase 7.

## Phase 7 conformance record (2026-12-16, RE3)

- **What landed.** Real ScreenCaptureKit Objective-C runtime wrappers and the ImageIO/CoreGraphics
  C bindings now live in the single unsafe module `crates/cu-macos/src/ffi.rs`, with direct exact
  pins `objc2 =0.6.5` and `block2 =0.6.2` and framework links for ScreenCaptureKit, CoreGraphics
  and ImageIO. `crates/cu-macos/src/capture/system.rs` runs preflight → shareable content →
  filter/config → `SCScreenshotManager` → mask → crop → JPEG ladder through ImageIO.
- **TCC-free checks exercised.** The default-gate unit tests exercised ImageIO JPEG
  encode/roundtrip and CoreGraphics RGBA conversion/downscale successfully on this host.
- **Golden-host real-SCK conformance remains OPEN/not executed in this environment.** The live
  ScreenCaptureKit capture/mask path was **not** executed on the golden host in this environment:
  the unsigned test process reports `CGPreflightScreenCaptureAccess() == false`, and the signed
  harness `ca.buckaway.anton-cu.harness` is an AX/preflight probe with no capture runner. The
  `tcc-integration` lane does not exist in CI (`O-13`), so no pass is claimed. The concrete
  runnable procedure is:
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
  4. **Expected evidence JSON.** One JSON object written to the `--output` file and stdout:
     - top level: `tool` (`"capture_conformance"`), `checksum_algorithm` (`"fnv1a64"`), `status`
       (`"ok"`, `"permission_denied"` or `"error"`; exit 0 only for `"ok"`), `preflight`
       (`status`, `error_type`, `error_message`) and `cases`;
     - each `cases[]` entry: `case` (`display`, `subregion`, optional `window`), `status`
       (`ok`, `error`, `permission_denied`), `error_type` (`message`, `crop`,
       `permission_denied` or null), `error_message` (string or null), `pixel_width`,
       `pixel_height`, `byte_length`, `is_blank`, `sampled_rect_present`, `fnv1a64`
       (16-hex-digit non-reversed 64-bit FNV-1a over `image_data`, or null) and
       `frame_readiness_failure` (string or null). Image bytes are never included.
  5. To close this item, run the procedure on the golden host and record here the command, the
     JSON metadata, and the signed-bundle `codesign -dvvv` evidence.
- **Known seams not claimed as complete.** The leased-window condition
  (`maintain_window_capture && window_id != nil`) acquires/releases a `CaptureLeasePool` lease,
  but the capture itself still uses the single-shot `SCScreenshotManager` path rather than a full
  leased `SCStream`/`WindowCaptureRefresh` stream. `PreviewStore` is now process-shared across
  all connections through `PreviewStore::shared()` (a frame written on one connection is served
  by `preview.get` on another), while the RT34 fake-session seam remains until RE8 binds the real
  recording coordinator; the admin app-identity gate remains the injected seam re-proved by RE5
  `RT53`.
