# 28 — System Settings deep links on macOS 27.4 (Q15 re-resolution)

**Date:** 2026-12-31
**Host:** macOS 27.4 (build `26D5036l`), arm64
**Question:** Which `x-apple.systempreferences` URL opens the System & App Protection Override pane
on macOS 27.3 and later, and which URL opens Accessibility and Screen Recording? Is the System
Settings window observable without Screen Recording or Accessibility?

**Supersedes:** the RE7 `RT71` finding that no verified override-pane deep link exists
(`docs/DESIGN.md` Q15, 2026-12-20). The RE7 inspection looked for an override-specific pane token
and recorded the `privacy_and_security_root` fallback; the evidence below shows the existing
`Privacy_Accessibility` anchor of the modern Privacy & Security extension opens the pane that
macOS 27.3+ presents as **System & App Protection Override**.

## 1. Local extension binary (read-only)

- Extension bundle: `/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex`
  (`CFBundleIdentifier` = `com.apple.settings.PrivacySecurity.extension`).
- `strings` on `Contents/MacOS/SecurityPrivacyExtension` contains the query anchors
  `Privacy_Accessibility`, `Privacy_AccessibilityApps`, `Privacy_AllFiles`, `Privacy_ScreenCapture`
  and the UTType tokens `privacy-autonomous-control`, `privacy-analytics`, `privacy-advertising`,
  `privacy-filesandfolders`, `privacy-localnetwork`, `privacy-pasteboard`.
- No override-specific `Privacy_*` anchor exists. The pane previously known as Device Control and
  Data Access / Accessibility is presented as **System & App Protection Override** on 27.3+.

## 2. Host probe (read-only, no TCC.db, no sudo, no private APIs)

Commands run on the host above:

```sh
open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility"
swift -e 'import CoreGraphics; ... CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) ...'
```

Observed:

- System Settings launches: window owner `System Settings`, layer 0, bounds
  `X=463 Y=123 W=740 H=738`.
- `kCGWindowName` is `nil` for every app window in the calling shell (the terminal process has no
  Screen Recording grant). Window owner name, PID and `kCGWindowBounds` are returned without Screen
  Recording or Accessibility.
- The shell cannot visually read the front pane title on this path; the direct visual confirmation
  is the signed-app live check (`Phase 6` of the permission-guide plan).

## 3. External measured reports (27.3+)

- WinPin, 2026-12-18 (`https://winpin.app/posts/macos-27-3-override-permission-measured/`):
  "Still opens the right page on 27.3; it is now titled System & App Protection Override" for
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`.
- AssemblyAI/blurt PR #770 (2026-12-23): opens
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
  on macOS 27.3+ and does not rely on the AX prompt; the pane is System & App Protection Override.
- Michael Tsai, 2026-11-30 (`https://mjtsai.com/blog/2026/11/`): the `Privacy_Accessibility` URL
  reaches the pane macOS 27.3 titles System & App Protection Override.
- Apple Developer Forums thread 860570 (macOS 27.3): the
  `x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility` URL opens the
  System & App Protection Override page; the user must add the app with `+`.
- TidBITS Talk / macOS 27.3 release notes summary (2026-12-14/16): `Privacy_AllFiles` is named as
  losing sub-pane targeting (it opens the Privacy & Security root and scrolls); no separate
  override URL is reported.
- CrossPaste PR #5036 and theJayTea/WritingTools PR #261: the modern extension id with
  `x-apple.systempreferences:` is the supported scheme (`x-apple.systemsettings` has no handler).

## 4. Decision

| Pane | URL on macOS 13+ (deployment floor macOS 14) | Notes |
|---|---|---|
| Accessibility (< 27.3) | `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` | Anchor present in the extension binary |
| System & App Protection Override (27.3+) | `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` | Measured reports above |
| Screen Recording | `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture` | Anchor present in the extension binary |
| Fallback | legacy `x-apple.systempreferences:com.apple.preference.security?…` / root | Used only when the modern URL fails to open |

- `PermissionRuntime::override_pane_verified` becomes `true`; `permissions.guide` returns
  `pane: "system_app_protection_override"` on macOS 27.3+ (no wire-shape change, `admin_version`
  stays 1).
- `SettingsWindowTracker` matches System Settings by window owner PID whose
  `NSRunningApplication.bundleIdentifier` is `com.apple.systempreferences` and docks from
  `kCGWindowBounds` only; it never reads `kCGWindowName`.
- The shell keeps the legacy/root URL only as a fallback when opening the modern URL fails.
