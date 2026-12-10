# KimiCU 0.7.6 — REA static analysis

**Method.** Cloned [`morluto/rea`](https://github.com/morluto/rea) (v7.0.0) and drove its
`native-macos` provider under Node 24 (`npx -y -p node@24 -p rea-agents@7.0.0 rea …`).
No Hopper/Ghidra/IDA/Kuna was installed, so this is **symbol/string/metadata level**:
`inspect-macho`, `inspect-native-dispatch-metadata`, `inspect-signature`, `inspect-plist`,
`inspect-macho-function-starts`, `inspect-go-binary`, plus a full
`xcrun swift-demangle` of all 8,428 exports. No pseudocode was produced (see Gaps).

**Artifact.** `/Applications/KimiCU.app/Contents/MacOS/kimi-cu`
sha256 `47eef14ffb0214d8c0083f4aedefa92666367ff60030a2b0303cfdc36a13613c`,
UUID `4DD6EAD7-32C8-3239-B959-8BFD0E9E8C88`, Mach-O thin **arm64**, 14,025,376 B,
`LC_BUILD_VERSION` minos **14.0**, SDK **15.2**, ld 1115.7.3.
**26,136 function starts**, **8,428 exports**, **1,850 imports**, 59 load commands,
41 dependencies.

**Signature / hardening** (observed). Developer ID Application:
**Beijing Moonshot Technology Co., Ltd (2J9472RW75)**; hardened runtime **true**;
**entitlements: none**; cdhash `07c0b47a…`; notarization/DR as before.
PIE enabled, stack execution disabled, heap execution disabled, not encrypted, plain
arm64 (not arm64e).

## Architecture recovered from Swift/ObjC runtime metadata

240 ObjC classes across 13 first-party Swift modules (class names from mangled metadata):

| Module | Classes |
|---|---|
| `ServiceIPC` (32) | RuntimeSocketServer, RuntimeSocketLifecycle, RuntimeSocketOwnership, ServiceHandler, ServiceClient, ServiceListenerDelegate, InputSession, ObservationContext(s), ObservationStateTracker, ObservedSnapshotStore, ScreenshotAnchorStore, PendingEditorWrites, EditorWriteDiagnosis, BackgroundInteractionHoldBox, BurstActionContext, ContextMenuLease/Recovery, RuntimeMenuOwners, ClipboardTransaction, PasteboardDataProvider, ToolRouter, ToolExecutionGate/Cancellation, AXSnapshotLifecycle, AXNotificationMonitor/RunLoop, RendererFrameValidity, RecordingActivityLease, CUActionRecording, CURecordingHost/Client |
| `kimi_cu` (12) | ControlPanelWindow/Model/Presenter, OperationPreviewWindow/Model/Stack/Presenter/FrameDelivery, PanelNavigation, BrowserUseModel, UpdateNotice, UpgradeFileLock |
| `MacCapture` (10) | MacEventTapRecorder, AXCaptureObserver, AXWindowWatcher, AXAccessibilityPrimer, AXNotificationRunLoop, BrowserWindowMapper, RecordingCoordinator, RecordingOverlayPanel, WebBridgeCaptureSource |
| `Screenshot` (6) | WindowPreviewStream/Subscription/Operations/Reservations, ReadbackCaptureActivity, CaptureProgress |
| `Permissions` (5) | PermissionFlow, PermissionModel, OnboardingController, SettingsWindowTracker, AppDragSourceView |
| `RecordReplayCore` (5) | RecordingService, RecordingPipeline, RecordingTimeLimit, SessionLock, ProcessShutdown |
| `BackgroundInput` (4) | BackgroundAXRunLoop, BackgroundWindowFocusLease, WindowFocusLeaseTracker, KeycodeLayoutTranslator |
| `RRCaptureRuntime` (4) | RecordingRuntime, RecordingActionJournal, KimiWorkNotificationClient, RecordingCompletionNotification |
| `RRServiceIPC` (3) | RRServiceHandler, ServiceClient, ServiceListenerDelegate |
| Telemetry | out of scope — see `telemetry/DATA-SENT.md` |
| `AXTree` / `Overlay` / `RRMCPServer` | AppInfoCache / OverlayController / RecordReplayMCPServer |

XPC protocols: `ServiceIPC.KimiServiceXPC`, `RRServiceIPC.RRServiceXPC`.
`ServiceHandler` implements `performWithTool:args:reply:`,
`performWithContextWithTool:args:context:reply:`, `permissionStatusWithReply:`,
`recordingCapabilitiesWithReply:`, `recordingRequest:reply:`,
`recordingPermissionStatusWithReply:`, `ensurePermissionsWithNeedsAX:needsScreen:reply:`,
`showCursorWithX:y:`, `hideCursor`, `runtimeSocketStatusWithReply:`.

## Wire protocols

**UDS** (`ServiceIPC.RuntimeSocketServer`, protocol `KimiCU-UDS-1`, version `1`):
`RuntimeHelloRequest/Response`, `RuntimeInvokeRequest/Response`, `RuntimeCancelRequest`,
`RuntimeCapabilities`, `RuntimeAttachment`. Capability flags observed in strings:
`inputMode`, `movesRealPointer`, `foregroundRequired`, `supportsCancellation`,
`observation_contexts`, `snapshot_binding`. Peer validation via
`LOCAL_PEERTOKEN` (getsockopt optname 6, 32-byte audit token) +
`SecCodeCopyGuestWithAttributes(kSecGuestAttributePid)`.
Env knobs: `KIMICU_RUNTIME_SOCKET`, `KIMICU_RUNTIME_TOKEN_FILE`,
`KIMICU_RUNTIME_APPROVAL_TOKEN_FILE`, `KIMICU_RUNTIME_REQUIRE_APPROVAL_TOKEN`,
`KIMICU_RUNTIME_REQUIRE_PEER_TOKEN`, `KIMICU_RUNTIME_DESIGNATED_REQUIREMENT`,
`KIMICU_RUNTIME_ALLOWED_BUNDLE_IDS`, `KIMICU_RUNTIME_ALLOWED_TEAM_IDS`.
Observation model: `snapshot_id` + `index` + `screenshot_id` + optional `window_id`;
saved AX pages expire after **60 s**; AX capture bounded to **4000 nodes, depth 64,
2 MiB** attribute text.

**MCP (stdio JSON-RPC 2.0).** 18 tools recovered verbatim:
`list_apps, list_windows, get_window, get_app_state, get_window_state, launch_app,
activate_window, click, type_text, press_key, scroll, set_value, select_text,
perform_secondary_action, paste, drag, drag_paths, debug_tap`.
Alias map recovered (e.g. `window_id ← windowId|id`, `screenshot_id ← screenshotId|screenshotID`,
`index ← element_index|elementIndex`, `mouse_button ← mouseButton`, …).
Input channel for clicks: `auto | skylight | public`.

## Private / sensitive API surface (from imports)

`CGEventPostToPid` (never `CGEventPost`), `CGEventTapCreate`, `CGEventTapCreateForPid`,
`CGEventTapEnable`, `CGEventCreate*`, `CGEventSet*`, `CGEventKeyboardSetUnicodeString`;
`AXUIElement*` (16), `AXObserver*` (5), `AXTextMarker*` (4), `AXIsProcessTrustedWithOptions`;
`SCScreenshotManager`, `SCShareableContent`, `SCContentFilter`, `SCStream`,
`SCStreamConfiguration`; `SMAppService`; `SecCode*`/`SecRequirementCreateWithString`;
`NSPasteboard*`, `NSWorkspace*`, `CGDisplay*`, `CGWindowListCopyWindowInfo`,
`CGSessionCopyCurrentDictionary`, `NSXPCListener/Connection/Interface`,
`CGPreflightScreenCaptureAccess`/`CGRequestScreenCaptureAccess`.
**SkyLight** is *not* in imports — it is `dlopen`/`dlsym`'d at runtime (a `SkyLight`
module is exported, 27 symbols; only two wrappers are exported: `keepTargetKey`,
`frontDefocusOnFocus`).

## Telemetry — out of scope

The original build uploads events to a third-party endpoint. That behavior is excluded
from the rewrite; it is documented separately: `telemetry/DATA-SENT.md` (summary) and
`telemetry/PROTOCOL.md` (full protocol). Do not implement it in the client.

## Dependencies / build

41 linked dylibs, all system frameworks + Swift runtime: AppKit, SwiftUI, Combine,
Foundation, CoreFoundation, CoreGraphics, CoreImage, CoreMedia, CoreServices,
ApplicationServices, **ScreenCaptureKit**, Carbon, **ServiceManagement**, CFNetwork,
Security, CryptoKit, ImageIO, QuartzCore, libobjc, Swift runtime (Concurrency, Dispatch,
Darwin, IOKit, Metal, OSLog, Spatial, UniformTypeIdentifiers, XPC, simd, AVFoundation/CoreAudio/CoreMIDI weak).
Segments: `__PAGEZERO, __TEXT, __DATA_CONST, __DATA, __LINKEDIT`.

**Bundled Go components** (REA `inspect-go-binary`):

- `codeact/codeact` — **go1.27.1**, `CGO_ENABLED=0`, module
  `dev.msh.team/harness/kimi-cua/cmd/kimi-cua`, vcs revision `624bc412…`,
  deps: `modelcontextprotocol/go-sdk v1.8.0`, `google/jsonschema-go v0.4.3`,
  `fsnotify`, `segmentio/encoding`, `uritemplate`, `x/oauth2`, `x/sync`, `x/sys`, `x/time`.
- `webbridge/kimi-webbridge` — **go1.24.13**, module
  `dev.msh.team/harness/agent-extension` (v0.0.0-20261019…-b62b61b69367+dirty),
  deps include `agent-extension-common`, `Shopify/sarama v1.34.1`,
  `coder/websocket v1.8.14`, `jcmturner/gokrb5/v8`, `cobra`, `zap`.

## Build-path / internal leaks (observed)

- Swift build path: `/Users/mengmugai/builds/XvlF45pxn/0/harness/kimi-cu/.build/arm64-apple-macosx/release/kimi-cu_kimi-cu.bundle`
- Internal git host `dev.msh.team` (NXDOMAIN publicly) in both Go module paths;
  `codeact/manifest.json` → `git@dev.msh.team:zouying/codeact.git`.
- Internal Swift source filenames: `RecordReplayCore/Redactor.swift`,
  `BackgroundInput/WindowFocusLeaseTracker`, `MacCapture/AXCaptureObserver`,
  `RecordReplayCore/RecordingService`, `SignedKeyboard`.

## Decompilation (r2ghidra)

Installed `r2ghidra` via `r2pm -ci r2ghidra` (builds the Ghidra decompiler into
`~/.local/share/radare2/plugins`). `pdg` now works:

```bash
r2 -q -e scr.color=0 -c 's 0x1002e3b20; af; pdg' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
```

Observations from the decompiled bodies:

- **Telemetry** — out of scope for the rewrite; see `telemetry/DATA-SENT.md` (summary) and
  `telemetry/PROTOCOL.md` (full protocol). Raw sender pseudocode is in
  `telemetry/pdg/pdg-telemetry_*.c`.
- **`ServiceIPC.ServiceHandler.performWithContext`** reads `client_name` /
  `client_version` from the hello context, then routes the tool call; it has explicit
  error paths for a missing/unknown tool and uses `ToolExecutionGate`/`ToolRouter`.
- **`BackgroundInput.KeycodeTextTyping.segments`** converts text to key segments,
  special-casing newline (`0x0a`) and carrying Carbon modifier flags.
- **`ServiceIPC.RuntimeSocketServer.start`** sets up the dispatch listener/closure
  and the watchdog/rebind path; peer identity is checked with `SecCode*` against the
  designated requirement and allowed team/bundle IDs.

## Exact runtime protocol schema (from exported Codable accessors)

| Message | Fields |
|---|---|
| `RuntimeHelloRequest` | `protocolName: String`, `versions: [Int]`, `clientName: String`, `clientVersion: String?` |
| `RuntimeHelloResponse` | `protocolName: String`, `version: Int`, `runtimeVersion: String`, `sessionID: String`, `capabilities: RuntimeCapabilities` |
| `RuntimeInvokeRequest` | `requestID: String`, `sessionID: String`, `method: String`, `arguments: [String: JSONValue]`, `deadlineMS: Int?`, `approvalToken: String?` |
| `RuntimeInvokeResponse` | `requestID: String`, `ok: Bool`, `value: JSONValue?`, `attachments: [RuntimeAttachment]`, `errorCode: String?`, `error: String?`, `meta: [String: JSONValue]` |
| `RuntimeCancelRequest` | `requestID: String`, `sessionID: String` |
| `RuntimeAttachment` | `id: String`, `mimeType: String`, `byteLength: Int`, `sha256: String?`, `dataBase64: String?` |
| `RuntimeCapabilities` | `inputMode: String`, `movesRealPointer: Bool`, `foregroundRequired: Bool`, `foregroundFallbackSupported: Bool`, `supportsStateDiff: Bool`, `supportsCancellation: Bool`, `supportsAttachments: Bool`, `supportsObservationContexts: Bool`, `supportsSnapshotBinding: Bool` |

Pseudocode dumps: `/tmp/pdg-runtime_start.c`, `/tmp/pdg-perform_ctx.c`,
`/tmp/pdg-keysegments.c`.

## Gaps / next

- REA's own `decompile` still needs Hopper, Ghidra, IDA or Kuna; we used the r2ghidra
  plugin instead. Full Ghidra (bring-your-own; Java 21 is present) would give better
  types/data-flow and `rea decompile` support.
- Numeric constants (frame limits, AX bounds, sleep timings) are still partly unknown;
  they need targeted decompilation of the initializers or dynamic observation.
- Next useful targets: `AXTree.AxSnapshot.renderAppState` (0x10005cf44),
  `ServiceIPC.ToolRouter` helpers, and `BackgroundInput.bgMouseClick` (0x100071664).
