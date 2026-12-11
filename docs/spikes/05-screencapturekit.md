# 05-screencapturekit

**Probe:** whether the Screen Recording preflight API is callable and what this host currently
reports, before any ScreenCaptureKit capture is attempted.
**Status:** PASS for the preflight check; ENTRY for real capture.
**Run:** 2026-12-11 on the probe host.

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
