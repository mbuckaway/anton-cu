# KimiCU 0.7.6 — how the software works

> For the Anton-cu design built from this evidence — local-only, no telemetry, with the control
> surfaces, tool pipeline, and security model — see
> [`ANTON-CU-DESIGN-AND-FLOW.md`](ANTON-CU-DESIGN-AND-FLOW.md). This document is the
> function/evidence-level reference for the original 0.7.6 system.

> **Local-only citations.** `docs/re/**` is gitignored and **not published**; it is absent from a
> clean clone. Where this document cites a `docs/re/...` path it is marked `(local: docs/re/...)`
> and the fact is stated in the sentence itself, so the claim does not depend on the local tree.

Reconstructed from the shipped binary (`/Applications/KimiCU.app`, sha256
`47eef14f…`) using REA's static/dynamic metadata readers plus r2ghidra
(`pdg`) decompilation. Items marked **[obs]** are observed in symbols/strings/
metadata; **[dec]** are read from decompiled bodies; **[inf]** are inferences.

## 1. Process model

- One binary, `Contents/MacOS/kimi-cu`, is both the menu-bar app (`LSUIElement=true`)
  and the per-user daemon (`kimi-cu service`). **[obs]**
- The daemon is a launch agent registered through `SMAppService` from
  `Contents/Library/LaunchAgents/ai.kimi.cu.service.plist`:
  `ProgramArguments = [Contents/MacOS/kimi-cu, service]`,
  `MachServices = { ai.kimi.cu.service = true }`, `RunAtLoad = false`,
  `ProcessType = Interactive` (deliberate: input timing depends on the priority tier),
  `AssociatedBundleIdentifiers = [ai.kimi.cu]`. **[obs/dec]**
- Two client channels: an **NSXPC Mach service** (`ServiceIPC.KimiServiceXPC`,
  `RRServiceIPC.RRServiceXPC`) and a **Unix-domain JSON socket**
  (`ServiceIPC.RuntimeSocketServer`, protocol `KimiCU-UDS-1`). **[obs]**

## 2. Installation / state layout

`InstallationIdentity.CUInstallation` (decompiled accessors): **[obs]**

| Property | Value |
|---|---|
| `bundleID` / `displayName` / `serviceName` / `mcpServerName` | `ai.kimi.cu` family |
| `servicePlistName` | `ai.kimi.cu.service` |
| `codeactMCPServerName` | CodeAct MCP name |
| `stateDirectory(home)` | `~/Library/Application Support/KimiCU` (live path) |
| `socketPath(home)` | `<state>/runtime.sock` (build: app name + `/runtime` + `.sock`) |
| `tokenPath(home)` | `<state>/runtime.token` |
| `overlaySocketPath(uid)` | overlay socket under the state dir |
| `supportDirectory` / `appPath` | app/support locations |
| `allowsReleaseUpgrade` | release-channel flag |

- Two install identities exist: `KimiCU` and `KimiCU Preview` (string pair observed
  in `socketPath`). **[obs]**
- `DesktopAccessSettings` is a JSON file; `read(from:)` JSON-decodes a `UnifiedState`
  and returns whether its array contains **`computer-use`**; `setEnabled(_:at:)`
  writes it. Access is serialized with `SettingsFileLock.withExclusiveLock`. **[dec]**
- Live state: `~/Library/Application Support/KimiCU/runtime.sock` (`srw-------`),
  `runtime.sock.lock`, `runtime.token` (36-byte UUID). **[obs]**

## 3. Daemon startup and peer validation

**XPC accept** (`ServiceListenerDelegate.listener(_:shouldAcceptNewConnection:)`): **[dec]**
1. `connection.processIdentifier` → `PeerValidator.isTrusted(pid:)`.
2. If untrusted: write a rejection line to stderr via `NSFileHandle.fileHandleWithStandardError`
   and return `false` (connection not resumed).
3. If trusted: set `NSXPCInterface(protocol: KimiServiceXPC)`, set `exportedObject =
   ServiceHandler(recordingHost:)`, install invalidation/interruption handlers, `resume()`,
   return `true`.

**UDS server** (`RuntimeSocketServer`): **[obs/dec]**
- State: `listenFD`, `source` (`OS_dispatch_source_read`), `queue`, `watchdog`
  (`OS_dispatch_source_timer`), `started`, `listenerHealthy`, `rebindAttempt`,
  `rebindPending`, `rebindBaseDelay`, `probeTimeout`, `probeInFlight`,
  `endpointOwnership`, `boundIdentity` (device + inode), `menuOwners`,
  `toolRunnerOverride`, `inputToolRunnerOverride`,
  `contextualToolRunnerOverride`.
- `start()` wires the read source and watchdog; `stop()` tears it down.
- Peer policy: `RuntimePeerPolicy` + `PeerValidator`. The UDS path calls `getsockopt` with
  **`LOCAL_PEERTOKEN` (optname `6`, level `SOL_LOCAL`)** for a 32-byte audit token — *not*
  `LOCAL_PEERCRED` — then validates the process with
  `SecCodeCopyGuestWithAttributes(kSecGuestAttributePid)` / `SecCodeCheckValidity`
  against the designated requirement. Allowlists come from
  `KIMICU_RUNTIME_ALLOWED_TEAM_IDS`, `…_ALLOWED_BUNDLE_IDS`,
  `…_DESIGNATED_REQUIREMENT`, and `…_REQUIRE_PEER_TOKEN`
  (truthy values: `1`, `true`, `yes`, `on`). Default team is `2J9472RW75`. **[dec]**
- `accept()` is called with a `NULL` `sockaddr`/`socklen_t`, so peer identity never comes
  from the address; transient accept errors `EINTR`, `EPROTONOSUPPORT`, `ECONNABORTED`
  (errno bit set `0x20000800000010`) return silently with no log and no rebind. **[dec]**
- Health/rebind strings: “listener probe failed; rebinding”, “socket path missing or
  replaced; rebinding”, “dropping stalled client (send blocked >2s)”.
- Recovered from `start()` (`0x1002ca0b8`) and the initializer (`0x1002ca31c`): the watchdog
  interval is **15.0 s** (`self+0x108`), `listenFD` starts at `-1` (`self+0x20`), the accept
  source is `self+0x48`, the watchdog source is `self+0x50`, and `started` is a two-byte
  `0x0101` write at `self+0x120`. `start()` performs its work under `dispatch_sync` on the
  server queue and then unconditionally writes
  `"kimi-cu runtime: listening on UDS\n"` (34 bytes) to stderr. **[dec]**
- Other runtime diagnostics in `__cstring`: `"kimi-cu runtime: rejected peer uid="`,
  `"kimi-cu runtime: rejected peer identity\n"`, `"kimi-cu runtime: accept failed (errno="`,
  `"kimi-cu runtime: accept failed (fd exhaustion)\n"`,
  `"kimi-cu runtime: listener rebound after "`, `"kimi-cu runtime: rebind failed ("`. **[obs]**

## 4. Wire protocol (`KimiCU-UDS-1`) — exact schema

From the exported `Codable` accessors (complete field lists): **[obs]**

| Message | Fields |
|---|---|
| `RuntimeHelloRequest` | `protocolName: String`, `versions: [Int]`, `clientName: String`, `clientVersion: String?` |
| `RuntimeHelloResponse` | `protocolName`, `version: Int`, `runtimeVersion: String`, `sessionID: String`, `capabilities: RuntimeCapabilities` |
| `RuntimeInvokeRequest` | `requestID: String`, `sessionID: String`, `method: String`, `arguments: [String: JSONValue]`, `deadlineMS: Int?`, `approvalToken: String?` |
| `RuntimeInvokeResponse` | `requestID: String`, `ok: Bool`, `value: JSONValue?`, `attachments: [RuntimeAttachment]`, `errorCode: String?`, `error: String?`, `meta: [String: JSONValue]` |
| `RuntimeCancelRequest` | `requestID: String`, `sessionID: String` |
| `RuntimeAttachment` | `id: String`, `mimeType: String`, `byteLength: Int`, `sha256: String?`, `dataBase64: String?` |
| `RuntimeCapabilities` | `inputMode: String`, `movesRealPointer: Bool`, `foregroundRequired: Bool`, `foregroundFallbackSupported: Bool`, `supportsStateDiff: Bool`, `supportsCancellation: Bool`, `supportsAttachments: Bool`, `supportsObservationContexts: Bool`, `supportsSnapshotBinding: Bool` |

**Framing** (`RuntimeSocketConnection.readAvailable` `0x1002ce5a8`, `handle` `0x1002cee80`): **[dec]**
- Each frame is a **4-byte little-endian length prefix** followed by a JSON body.
- `recv` reads in **64 KiB** chunks (`0x10000`); partial headers/frames are buffered.
- Maximum body length is **8 MiB** (`0x800000`); a larger declared length closes the socket
  immediately **without** sending an error frame.
- `recv` returning `0` or `-1` (any errno) closes the connection with no retry.
- Outbound `send` uses `MSG_DONTWAIT` (`0x80`), sleeps **10 ms**, retries on `EAGAIN`
  (`errno 0x23`) up to **200** times (~2 s), then drops the client.

**Handshake and message types** (`handle`): **[dec]**
- `type` is one of `hello`, `finish_cell`, `cancel`, `invoke`; anything else is rejected.
- `hello` requires `protocol == "KimiCU-UDS-1"`, `versions` containing **1**, and the shared
  `token` (compared in constant time by `secureEqual` `0x1002d90fc`). Optional fields:
  `observation_context` (must be a UUID), `recording_task_id` (UUID),
  `context_menu_owner` (`"create"` mints a new owner token via `RuntimeMenuOwners.register`
  `0x1002b569c`).
- Hello reply: `protocol`, `version`, `runtime_version`, `session_id`,
  `observation_context`, `methods` (18 names), `capabilities`, optional
  `context_menu_owner`, optional `service_identity`. `client_name`/`client_version` are
  trimmed; empty ⇒ `"unknown"`.
- The wire `capabilities` is a **14-key `String: Bool` map**, not the 9-field Codable struct:

  | key | value |
  |---|---|
  | `state_diff` | true |
  | `attachments` | true |
  | `moves_real_pointer` | false |
  | `observation_contexts` | true |
  | `snapshot_binding` | true |
  | `foreground_fallback_supported` | true |
  | `supports_cancellation` | true |
  | `requires_approval_token` | policy flag (`self+0x38`) |
  | `supports_audio_recording` | false |
  | `supports_window_objects` | true |
  | `supports_app_policy` | false |
  | `supports_plain_text_paste` | true |
  | `supports_rich_paste` | true |
  | `context_menu_handoff` | true |

- `invoke` checks the session, resolves `ToolName` (18 cases; `0x12` = invalid), rejects a
  duplicate `request_id` already in flight, enforces the approval token, requires a positive
  `deadline_ms`, then registers a `RuntimePendingRequest` (97 bytes), schedules a deadline
  timer, and dispatches asynchronously; the result goes back through `sendResult`.
  Approval is **exempt** for `list_apps` and `get_app_state`.
- Error codes: `unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`,
  `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`.

Handshake gates observed in the bundled CodeAct client (`domains/computer-use/uds.mjs`):
`hello.ok === true`, `protocol === 'KimiCU-UDS-1'`, `version === 1`, non-empty
`session_id`, an `observation_context` UUID, and negotiated flags
`observation_contexts`, `snapshot_binding`, `supports_cancellation`. **[obs]**

Observation semantics: actions bind `snapshot_id` + `index` + `screenshot_id`
(+ optional `window_id`); saved AX pages expire after **60 s**; AX capture is bounded
to **4000 nodes**, **depth 63**, and **2 MiB** of UTF-8 attribute text, with a
**5.0 s** traversal deadline. **[dec]**

## 5. MCP front-ends

**Swift stdio server** (`MCPServer.runMCPServer`): **[dec]**
- Creates `ObservationStateTracker(maxEntries: 128)` and a
  `ServiceIPC.Client(observationContextID:recordingTask:)`.
- Loop: `readLine(strippingNewline: true)` from stdin → `parseRPCStrict` →
  `handleMCPMessage(agentNotice:stateTracker:)` → write JSON + `\n` to stdout;
  malformed input → `rpcError(id:code:message:)`. EOF → `exit(0)`.
- JSON-RPC 2.0 over stdio, line-delimited.

**18 tools** (exact names from the embedded catalog): **[obs]**
`list_apps, list_windows, get_window, get_app_state, get_window_state, launch_app,
activate_window, click, type_text, press_key, scroll, set_value, select_text,
perform_secondary_action, paste, drag, drag_paths, debug_tap`.
Alias map: `window_id ← windowId|id`, `screenshot_id ← screenshotId|screenshotID`,
`index ← element_index|elementIndex`, `count ← click_count|clickCount`,
`mouse_button ← mouseButton`, `keys ← key`, `selection ← selection_type|selectionType`, …
Click routing channel: `auto | skylight | public`.

**CodeAct** (Go, `dev.msh.team/harness/kimi-cua`, go1.27.1): MCP server over fd 3 to a
Node 26.10.0 kernel; exposes `js` / `js_reset`; domains `computer-use`, `browser-use`,
`android-use`, `jev`; cancellation/timeout discards the kernel (external effects are
not rolled back). **[obs/dec]**

**Record/replay MCP** (`RRMCPServer`): `event_stream_start`,
`event_stream_status`, `event_stream_stop`, `event_stream_start_task`, with
`elicitation/create` consent. **[obs]**

## 6. Tool execution path

- Call chain: `ToolRouter.run(...)` (`0x1004077b8`, public wrapper) →
  `ToolRouter._run` (`0x1004069cc`) → `ToolRouter.runRecorded` (`0x100407a28`) →
  `CUAActivity.run(domain: "computer-use", …)` → `runAdmitted` (`0x100408588`) →
  `ToolName.init(rawValue:)` (`0x10041d410`, 18 cases) →
  `ToolExecutionGate.withAdmission` → `dispatch` (`0x10040927c`). **[dec]**
- **`dispatch` jump table recovered** (`0x10040927c`, 5,960 bytes). At `0x10040bb80`:
  `and x8, x26, 0xff; ldrh w11, [0x10056bc10 + x8*2]; add x10, 0x10040bb9c, x11*4; br x10`.
  Table is 18 × `u16` offsets ×4 from `0x10040bb9c`. Ghidra 12.2 still truncates here
  (`ghidra-10154`); the table was read directly with r2. `ToolName.rawValue` uses the same
  shape at `0x10040e020` (`u8` table at `0x10056bec0`, ×4 from `0x10040e03c`). Full map in
  `artifacts/tool-dispatch-table.json`. **[dec]**

  | tag | tool | handler |
  |---|---|---|
  | 0 | `list_apps` | `ToolRouter.listApps` `0x1003a1a78` |
  | 1 | `list_windows` | `ToolRouter.listWindows` `0x1003922a8` |
  | 2 | `get_window` | `ToolRouter.getWindow` `0x1003a2758` |
  | 3 | `launch_app` | `ToolRouter.launchApp` `0x1003a2b5c` |
  | 4 | `get_app_state` | `ToolRouter.getAppState` `0x100393234` |
  | 5 | `get_window_state` | `ToolRouter.getWindowState` `0x10039293c` |
  | 6 | `activate_window` | `ToolRouter.activateWindow` `0x10039c61c` |
  | 7 | `click` | `ToolRouter.click` `0x100305dcc` |
  | 8 | `type_text` | `ToolRouter.typeTextAdaptiveImpl` `0x1003f800c` |
  | 9 | `press_key` | `ToolRouter.pressKey` `0x10034fe58` |
  | 10 | `scroll` | `ToolRouter.scroll` `0x1003cc254` |
  | 11 | `set_value` | `ToolRouter.setValue` `0x1003d3d28` |
  | 12 | `perform_secondary_action` | `ToolRouter.secondaryAction` `0x1002f9490` |
  | 13 | `select_text` | `ToolRouter.selectText` `0x1002faed8` |
  | 14 | `drag` | `ToolRouter.drag` `0x100331638` |
  | 15 | `paste` | `ToolRouter.paste` `0x1003a8d2c` |
  | 16 | `drag_paths` | `ToolRouter.dragPaths` `0x100332eec` |
  | 17 | `debug_tap` | `ToolRouter.debugTap` `0x10040cf44` |
  | 18 | — | `unknown tool: <name>` failure JSON |

  Note the binary's case order differs from the MCP listing: tag 12 is
  `perform_secondary_action` and tag 13 is `select_text`; tag 14 is `drag` and tag 15 is
  `paste`. `type_text` (tag 8) first samples the cursor with
  `CGEventCreate(NULL)`/`CGEventGetLocation` so the result can be annotated
  `user_intervened`. **[dec]**
- `run` builds a `ToolExecutionCancellation` from `DispatchTime`/UUID; `_run` adds
  `RecordedActionClient`/`CUActionRecording` and pushes a task-local
  `ToolExecutionCancellation`; `runRecorded` checks `isCancelled` (returns a
  `ToolFailure`/`EditorWriteDiagnosis` JSON), enforces `requiresDesktopAccess`
  (returns `desktopAccessDenied`), then runs the operation under `CUAActivity`. **[dec]**
  Pseudocode (local: `docs/re/ghidra/toolrouter-{run,_run,runRecorded,runAdmitted,dispatch}.c`)
  — decompiled bodies, not published.
- `ToolRouter` helper surface (observed): click/verification
  (`BackgroundMenuBarClickVerification`, `CursorWitness`, `ActionPostconditionStatus`,
  `clickRaiseRetry*`), scroll (`scrollVector`, `webAXScrollAmount`, `attemptAXScroll`),
  type text (`TypeTextPreparedAction`, `shouldRefuseTypeTextForForeignWindowTextFocus`),
  Finder Go-To/native panels (`GoToHostPanelState`, `goToFolderWindowIDs`,
  `nativeModalCount`), Chromium (`activateChromiumForKeyboard`, `cefWindowNoPark`,
  `coordinateClickTargetIsChromiumFamily`), window selection (`screenshotWindow`,
  `windowInfo`), key batches (`pressKeyBatchTokens`). **[obs]**
- `ServiceHandler.performWithContext(tool:args:context:reply:)` (`0x1002e3b20`) is the real
  entry point behind both NSXPC and UDS. It parses `args` and `context` as JSON, reads
  `client_name` / `client_version`, extracts `ObservationContextWire` (`id`, `arguments`),
  `recording_task_id`, and `deadline_uptime_ns`, builds a fresh `ToolExecutionCancellation`
  (UUID + deadline), and calls a `toolRunner` closure — normally `ToolRouter.shared`. **[dec]**
  - **Default request deadline is now + 180 s** (`0x4066800000000000` at `0x1002e474c`).
  - Two internal pseudo-tools are accepted before the normal path and are **not** MCP tools:
    `control_panel.open` and `control_panel.open_bu` (`__cstring` `0x10058c400` / `0x10058c3e0`).
    Both just hop to the main queue and reply `{"ok":true}`.
- Per-tool behaviour (all decompiled; full notes are local-only, under
  `(local: docs/re/notes/)` and not published):
  - **Observation** — `list_apps` merges `CGWindowListCopyWindowInfo(0x11,0)` owner PIDs with
    `NSWorkspace.runningApplications` (activation policy `.regular`, or `.accessory` when the
    app owns a window) and adds non-running bundles from `/Applications`,
    `/System/Applications`, `~/Applications`. `list_windows` uses
    `CGWindowListCopyWindowInfo(0x11,0)` + `includeAuxiliaryLayers: true`, then keeps
    `layer == 0`, `width/height > 1.0`, and sorts by area (epsilon 0.5) with a name tiebreak.
    `get_window` requires a non-zero `window_id` and returns `stale_window` when it is gone.
    `get_app_state` caps capture at **10 s**, attaches at most **3** extra window screenshots,
    and warns below **0.999** on-screen fraction. `get_window_state` requires
    `include_text` or `include_screenshot`. AX messaging timeout is **0.2 s**. **[dec]**
  - **Activation** — `activate_window` activates the owning app/process without raising a
    window unless a `window_id` is supplied; `launch_app` goes through
    `NSWorkspace.openApplication` (`used_backend: "launch_services"`) and waits **2 s** for a
    PID. **[dec]**
  - **Click** — `channel` must be `auto|skylight|public`; resolves the target pid/window,
    clears any public-click lease, tries the menu-command path, then indexed AX press, then a
    screenshot anchor; refuses when the window title changed after the anchor screenshot
    (`window title changed since the anchor screenshot: …`). Allowed-channel errors are
    `channel must be auto, skylight, or public`. **[dec]**
  - **Text input** — `type_text` prefers AX/`ax_insert` delivery, verifies via readback,
    pauses **1.2 s** before AX redelivery, and only falls back to `CGEventPostToPid` when the
    field is focused and verified. `set_value` polls AXValue for up to **2.0 s** at **0.1 s**
    intervals, treats `AXSearchField` as autosubmit, and refuses unverified clears. `paste`
    allows `text|md|html`, checks `AXWebArea` (max 64 ancestors) and preserves inactive text
    focus. **[dec]**
  - **Keys/drag** — `press_key` batches tokens when `count >= 2`; `scroll` parks an occluded
    window (`windowVisibleFraction < 0.002`), waits **0.8 s** after a no-raise focus, and sets
    `AXFocused`. `drag` sleeps **50 ms** after an AXPosition write, verifies movement within
    **2.0 pt**, and defaults to **10** steps; title-bar drags move the window via AXPosition
    because synthetic events cannot engage the WindowServer move session. `drag_paths` allows
    **1…500** paths, **2…1024** points each, `hold_ms` 0…1000, `step_ms` 0…100, `steps`
    1…500, re-samples the real cursor after **0.1 s**, and aborts on cursor/button intrusion
    unless `abort_if_cursor_in_window=false`. **[dec]**
  - **`debug_tap`** — installs a `CGEventTapCreate` on the pid for **30 s** by default and
    logs to `/tmp/kimicu-pidtap-<pid>.log`; `KIMI_CU_TAP_MOUSE_ONLY=1` restricts the mask. **[dec]**
- Gates/state: `ToolExecutionGate`, `ToolExecutionCancellation`, `InputSession`,
  `BurstActionContext`/`BurstContextPolicy`, `ObservationContext(s)`,
  `ObservationStateTracker`, `ObservedSnapshotStore`, `ScreenshotAnchorStore`,
  `PendingEditorWrites`, `EditorWriteDiagnosis`, `RendererFrameValidity`,
  `BackgroundInteractionHoldBox`, `ContextMenuLease/Recovery`, `RuntimeMenuOwners`,
  `ClipboardTransaction`, `PasteboardDataProvider`. **[obs]**
  - `BurstContextPolicy.ttlMilliseconds` (`0x10024b8b4`) defaults to **2000 ms**, overridable
    with `KIMI_CU_BURST_CONTEXT_MS`. `decide` (`0x10024b8c4`) returns `disabled` when the TTL
    is `< 1`, returns `verifyAfter` **before** inspecting the cache when `verifyAfter == true`,
    and otherwise compares the cached frame with `frameEpsilon`. **[dec]**
  - `ScreenshotAnchorStore.anchor(pid:window:)` returns an owned `ScreenshotAnchor` clone
    (0xC0 bytes: `mapping` +0x00, `window` +0x30, `screenshotID` +0x90,
    `renderedWindowFrame` +0xa0). The store itself does **no locking**; callers hold the
    router lock. **[dec]**
  - `ToolExecutionGate` (`0x1002ef360`) is the admission barrier. The caller takes the gate's
    `NSRecursiveLock` (`+0x10`) via `lockBeforeDate:` in **25 ms** slices; `performLocked`
    then drains queued maintenance when `executionDepth (+0x30) == 0` and
    `drainingMaintenance (+0x28)` is clear, increments the depth, checks
    `ToolExecutionCancellation.isCancelled`, and runs either the cancelled body or
    `ToolRouter.dispatch`. Its outlined `$defer` (`0x1002ef4f8`) decrements the depth,
    re-drains at zero, and unlocks. **[dec]**
  - `ObservedSnapshotStore` keeps `entries: [Int32: Entry]` at `+0xf0`, a pinned
    `actionTarget` at `+0x10`, a `PageLease` at `+0xa0`, and an invalidated-PID set at
    `+0xf8`. `Entry` is **0x98 bytes** (`snapshot` +0x00, `capturedAt` +0x78, `id` +0x80,
    `lifecycle` +0x90). `snapshot(pid:)` returns the pinned target when its `observedID`
    matches, else the latest entry. `readPage` is the only place the **60 s** AX-page TTL is
    enforced; expiry zeroes the lease and the next call gets the stale-page error. **[dec]**
  - `PendingEditorWrites.assess(pid:scope:operation:requestedTarget:replacementConfirms:)`
    (`0x10029441c`) gates every editor write. `Scope = {pid, launchDate, window?}`;
    `Operation` is `edit | returnKey | other` (0x28 bytes: `text`, discriminator at +0x08,
    `clear`, `format`). It clears stored `editAuthorization`, classifies the call as
    replay/continuation/correction/blocked, and returns a 5-case `Decision`:
    `blocked | acknowledged | acknowledgedTransformation | acknowledgedUnverified | allow`.
    `isReplay` (`0x1002978b0`) is true for an identical operation, or an identical
    `(text, format)` where `clear == false`, or `expectedContent` equality when `clear`. **[dec]**
  - `ContextMenuRecovery` (`init 0x100266888`, `start 0x1002671d8`) snapshots the pre-click
    identity (front app/window, launch dates, cursor, 3 physical click counters, window
    order) and arms a **2.5 s** deadline. `start()` installs a listen-only
    **`kCGAnnotatedSessionEventTap`** (mask `1<<21`) on a dedicated thread, pumps a CFRunLoop
    in 50 ms slices, and drives `maintain()` from a 20 ms `NSTimer`. If the identity and
    click counters are unchanged, `maintain()` restores the prior front window with `AXRaise`.
    All logging is gated on `KIMI_CU_MENU_RECOVERY_DEBUG=1`. **[dec]**
  - `RuntimeMenuOwners.register` mints a **72-character** token (two uppercase UUID strings
    concatenated) and maps it to `{context, InputSession, ObservationStateTracker(128)}`.
    `resolve` requires an exact `context` match and an **open** `InputSession`; there is no
    TTL. `remove` is called from `RuntimeSocketConnection.close`. **[dec]**
- Result contract includes `ok`, `verified`, `effect: unverifiable`,
  `verification_required`, `error_code`; stale `snapshot_id`/`screenshot_id` are rejected
  before input. **[obs]**

## 7. Input injection (background, no real cursor)

- `BackgroundInput` module: `KeycodePress` (`keyCode`, `flags`, `carbonModifiers`,
  `string`), `KeycodeTextTyping.segments(for:translator:)` (newline `0x0a` special-cased;
  `defaultEventIntervalMicros`), `KeycodeLayoutTranslator`,
  `WindowFocusLeaseTracker`, `BackgroundWindowFocusLease`, `BackgroundAXRunLoop`. **[obs/dec]**
- Public path: `CGEventCreate*`, `CGEventSet*`, `CGEventKeyboardSetUnicodeString`,
  **`CGEventPostToPid`** (never `CGEventPost`), `NSEvent` factory for the public channel. **[obs]**
- Private path: SkyLight via `dlopen`/`dlsym` —
  `SLPSPostEventRecordTo`, `SLPSPostEventToProcess`, `SLPSSetFrontProcessWithOptions`,
  `SLPSReleaseKeyFocusWithID`, `_SLPSGetFrontProcess`, `SLSEventAuthenticationMessage`,
  `kCGSSessionSecureInputPID`, `kCGSSessionScreenIsLocked`, `CGEventSetWindowLocation`;
  wrappers `focusWindow`, `focusWindowWithoutRaise`, `activateProcessNoRaise`,
  `defocusWindow`, `bringToFrontRaising`, `restoreFrontNoWindows`, `postEventToPid`. **[obs]**
- `SignedKeyboard.trySignedPost(_:pid:)` is gated by `KIMI_CU_SIGNED_KEYBOARD` and uses the
  Cua-AI-credited event-authentication mechanism. **[obs]**
- No IOHID, no `CGWarpMouseCursorPosition`, no ScriptingBridge/AppleEvents. **[obs]**

## 8. Accessibility observation

- `AXTree` module: `AxSnapshot` (`pid`, `app`, `rootIdx`, `nodeCount`,
  `truncationReasons`, `nodes: [AxNode]`, `windows: [WindowRef]`, `primaryWindowID`,
  `elements: [Int: AXUIElementRef]`), `AxNode` (`idx, path, role, identifier, description,
  url, frame, label, text, value, selected, expanded, disabled, focused, fullscreen,
  interactive, observationValue, …`), `AXTraversalMode`, `ImageMapping`. **[obs]**
- Rendering: `AxSnapshot.renderAppState(bundleID:windowTitle:mapping:screenshotAvailable:
  preferNativeSheet:view:onNodeLine:)`, `renderNodePage(offset:limit:onNodeLine:)`,
  `AXTreeRender.line/quote`, `AXRenderOptions`; page TTL 60 s. **[obs]**
  - `renderNodePage` (`0x10005fb98`) is `nodes.dropFirst(offset).prefix(limit).map { line }`
    joined with `"\n"`; nodes live at `self+0x50`, `AxNode` stride is **192 bytes**, and
    `offset >= count` or `limit == 0` yields `""`. **[dec]**
  - `renderAppState` (`0x10005cf44`, 1,863-line pseudocode) builds `id→AxNode` and
    `id→[child ids]` dictionaries, resolves the render root, trims the bundle id (falling back
    to `"App"`), then emits: `# <app> App State`, `- app:`, `- bundle_id:`, `- pid:`,
    `- window_title:`, `- active_surface:`, `- active_surface_title:`, `- parent_window_id:`,
    `- is_modal:`, `- element_count:`, `- is_electron:`, `- has_cef: true`, `- truncated: …`,
    `- captured_bounds:`/`- window_bounds:`, `- coords:`, `- observation_scope:` and the node
    lines. `AxNode` records are 192 B and window records 56 B. **[dec]**
- Providers/notifications: `AXProvider`/`LiveAXProvider`/`SystemAXReader`,
  `AXObserverCreateWithInfoCallback`/`AXObserverAddNotification`/
  `AXObserverGetRunLoopSource`, `AXNotificationMonitor`/`AXNotificationRunLoop`,
  `AXWindowWatcher`, `SystemAXNotificationSource`. **[obs]**
- Chromium/Electron priming: `AXAccessibilityPrimer`, `AXManualAccessibility`,
  `AXEnhancedUserInterface`, `BrowserWindowMapper`, `AXWebAreaProbe`; output flags
  `is_electron`, `has_cef`, `has_chromium_input_surface`. **[obs]**

## 9. Screenshots

- `Screenshot.capture(mode:cropToRect:windowID:subregion:detail:maintainWindowCapture:
  captureSessionOwner:progress:) async -> CaptureResult`, plus
  `captureWindowRegionPixels(windowID:rectInWindow:) async -> RegionPixels?`. **[obs]**
- `CaptureResult { imageData, pixelWidth, pixelHeight, sampledRectInWindow, isBlank }`;
  `ScreenshotDetail.longestEdge/shortestEdge`; `RegionPixels.rgb/width/height`. **[obs]**
- Backend: ScreenCaptureKit (`SCShareableContent`, `SCContentFilter`, `SCWindow`,
  `SCDisplay`, `SCStreamConfiguration`, `SCStream`, `SCScreenshotManager`), CoreGraphics
  crop/bitmap, ImageIO JPEG encode. `WindowPreviewStream` drives the live preview. **[obs]**
- `capture` (`0x100204524`) is an `async throws` coroutine. It starts with
  `CGPreflightScreenCaptureAccess()`; on refusal it **throws immediately** (ScreenshotError
  case 2) with no retry and no system prompt. `CaptureProgress` (`+0x10` NSLock, `+0x20`
  stage byte, `+0x28` `systemUptime`) advances stage 1 → 2 at the preflight boundary. The
  returned `CaptureResult` is ~73 bytes; `windowID` is passed as an `Optional<UInt32>` using
  the extra-inhabitant tag in bit 32. **[dec]**

## 10. Record / replay

- `RecordReplayCore.RecordingService.start(filter:taskOnly:)` / `stop(reason:)`;
  `RecordingPipeline.ingest(RecordedEvent) -> NormalizerDecision`; `EventNormalizer`,
  `EventProjector`, `KeyboardReducer`, `Redactor`, `RecordFilter`, `JSONLStore`,
  `SessionStore`, `SessionLock`, `RecordingLimits`, `RecordingTimeLimit`. **[obs/dec]**
- Capture sources: `MacEventTapRecorder` (`CGEventTapCreate`, `CGEventTapCreateForPid`,
  `CGEventTapEnable`, event field getters), `AXCaptureObserver`, `AXTreeDiffer`,
  `BrowserCaptureSource` / `WebBridgeCaptureSource` (polls `127.0.0.1:10086`,
  `pollIntervalMs`, `requestTimeout`). **[obs/dec]**
- `RecordFilter` fields: `excludedApplications`, `excludedURLDomains`, `blockedURLDomains`,
  `excludePrivateBrowsing`, `recorderPID`; `disposition(for:)` suppresses
  `session.started`/`session.ended` and events failing browser-evidence/target-identity
  checks (returns `0x80` = suppress). **[obs/dec]**
- Storage: `~/Library/Application Support/kimi-record-replay/recordings`
  (`events.jsonl` schemaVersion 2, `session.json` start/end/endReason/
  suppressedEventCount). **[obs]**
- `EventSurface` classifies the target: `externalBrowserBundleIDs` (observed Safari,
  Safari Technology Preview, Brave, …), `kimiWorkBundleIDs`, `isHTTPPageURL`,
  `classify(app:window:)`. **[obs]**
- `RecordFilter.disposition(pid:app:window:)` checks the recorder PID, the
  `excludedApplications` set, `privateWindowMarkers`, the `EventSurface`/external-browser
  bundle IDs, and URL allow/block lists, returning record / exclude / redact / suppress
  (`0x80` = suppress). **[dec]**
- Chromium-specific capture: `ChromiumAXPrimeSpec`, `ChromiumNoRaiseFocusEventSpec`,
  `ChromiumObserverLifetimeSpec`, `ChromiumNoRaiseFocusPhase`; env knobs
  `KIMI_CU_CHROMIUM_HOVER_MS`, `KIMI_CU_CHROMIUM_WARMUP`. **[obs]**

## 11. Permissions onboarding

`PermissionFlow.guide(kind:sourceFrame:timeout:completion:)`: **[dec]**
1. `AXIsProcessTrustedWithOptions({kAXTrustedCheckOptionPrompt: true})` and
   `CGPreflightScreenCaptureAccess()`.
2. If not granted, build `PermissionModel(needsAX:needsScreen:)`, show
   `OnboardingController.showGuideOnly`, `startGuiding(kind)`, register a
   `PermissionWaiter`, and start a poll timer until granted or `timeout`.
3. Deep links to `x-apple.systempreferences:…Privacy_Accessibility` / `…Privacy_ScreenCapture`.
Permission kinds include accessibility, screen recording, and input monitoring
(`CGPreflightListenEventAccess`). **[obs]**

`PermissionFlow.ensure(needsAX:needsScreen:timeout:completion:)` (`0x10012e74c`) always probes
**both** permissions first, with no short-circuit: `AXIsProcessTrustedWithOptions` is passed an
inline `[kAXTrustedCheckOptionPrompt: **false**]` dictionary (it does not prompt), and
`CGPreflightScreenCaptureAccess()` is called unconditionally. The result then drives the guide
path above. **[dec]**

## 12. Telemetry — out of scope

The original build uploads events to a third-party endpoint. That behavior is
**explicitly excluded from the rewrite** and is documented separately:
[`telemetry/DATA-SENT.md`](../telemetry/DATA-SENT.md) (summary) and
[`telemetry/PROTOCOL.md`](../telemetry/PROTOCOL.md) (full protocol). Do not implement
telemetry, analytics, or event upload in the client.

## 13. Update / install

- No Sparkle. Custom updater: manifest
  `https://cdn.kimi.com/kimi-computer-use/latest/version.json`, state files
  `update-state.json`, `auto-upgrade-status.json`, `pending-upgrade.txt`,
  `manual-upgrade-v2.lock`; staging under `$TMPDIR/kimi-cu-upgrade-<UUID>`;
  uses `/usr/bin/ditto` and `/bin/rm`, `launchctl bootstrap` fallback, recovery
  journal + backup bundle; env overrides `KIMI_CU_UPDATE_MANIFEST`,
  `KIMI_CU_UPDATE_STATE_DIR`, `KIMI_CU_NO_UPDATE_CHECK`, `KIMICU_SETUP_ALLOW_UNSIGNED`. **[obs]**
- Browser-extension install drives Chrome/Edge to the store pages and confirms the
  extension card; webbridge has its own `https://cdn.kimi.com/webbridge/latest/version.json`. **[obs]**
  Full analysis of the extension and its daemon: [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md).
- Launch agent register/unregister via `SMAppService.registerAndReturnError:` /
  `unregisterAndReturnError:` in `RRServiceIPC.LaunchAgent`. **[obs]**

## 14. Bundled companions

| Component | Language | Role |
|---|---|---|
| `codeact/codeact` | Go 1.27.1 (`dev.msh.team/harness/kimi-cua`) | MCP kernel; MCP Go SDK + jsonschema-go; runs Node |
| `codeact/node/bin/node` | Node 26.10.0 | executes `runtime/*.mjs` + `domains/*` |
| `webbridge/kimi-webbridge` | Go 1.24.13 (`agent-extension`) | browser bridge on `127.0.0.1:10086` |
| `kimi-cu-mcp` / `kimi-rr-mcp` | sh | launcher / recording MCP shim |
| `fix-health.mjs` | Node ESM | UDS health probe |

## 15. Security / privacy notes

- Unsandboxed, hardened runtime, **no entitlements**; TCC grants required for
  Accessibility, Screen Recording, Input Monitoring. **[obs]**
- Peer connections over **NSXPC** are code-signing validated (`SecCode`) against team
  `2J9472RW75`. The **UDS** path is different: with no `KIMICU_RUNTIME_*` policy env set,
  `requires_approval_token` was `false` and an unsigned same-user Python client that could
  read `runtime.token` completed `hello` and `invoke` successfully. The UDS gate is the
  token file plus same-user access, not code signing. **[dec]**
- Live probe (2026-12-10): `hello` returned `runtime_version 0.7.6`, 18 `methods` in enum
  order, the 14-key capability map, a fresh `observation_context` UUID, and
  `service_identity` = the binary's SHA-256. `list_apps` returned 6 apps plus
  `queue_ms/permission_ms/ax_ms/capture_ms/stage` timing fields. **[obs]**
- Recording has redaction and exclusion filters; `Redactor.swift` is an internal source
  file. **[obs]**
- Telemetry is out of scope for the rewrite; see [`telemetry/DATA-SENT.md`](../telemetry/DATA-SENT.md)
  (summary) and [`telemetry/PROTOCOL.md`](../telemetry/PROTOCOL.md) (full protocol). Do not
  implement it in the client.
- Leaks in the shipped binary: build path `/Users/mengmugai/builds/XvlF45pxn/0/harness/
  kimi-cu/.build/…`, internal host `dev.msh.team`, internal source filenames. **[obs]**
