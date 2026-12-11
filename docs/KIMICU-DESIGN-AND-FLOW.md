# KimiCU — design and flow

Companion to [`KIMICU-HOW-IT-WORKS.md`](KIMICU-HOW-IT-WORKS.md) (the function/evidence-level
reference). This document explains **how the KimiCU system is designed and how work flows through
it** — the processes, the control surfaces, the tool pipeline, observation and input, recording,
the browser-bridge install, and the updater. It stays at the design level (no addresses, no
decompiled listing) so the behaviour can be recreated in another implementation.

Target: **KimiCU 0.7.6** (`/Applications/KimiCU.app`, bundle `ai.kimi.cu`), a macOS
computer-use service for AI agents. The app is proprietary; behaviour was reconstructed by static
analysis.

> Privacy note: the original build ships telemetry (documented separately in
> [`../telemetry/DATA-SENT.md`](../telemetry/DATA-SENT.md)) and a browser extension + local daemon
> (documented in [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md) and
> [`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md)). A reimplementation can omit telemetry
> and keep the rest.

---

## 1. What KimiCU is

KimiCU lets an AI agent **observe and drive the Mac**: list apps and windows, read the
accessibility tree, take screenshots, click, type, scroll, drag, paste, and record/replay actions.
It exposes that capability through several client surfaces (MCP over stdio, a Unix-domain socket,
and XPC) and optionally through a browser bridge.

It is delivered as **one binary with several roles**:

- the **menu-bar app** (`LSUIElement`, no Dock icon), which owns the UI, onboarding, permissions,
  the control panel, and the updater;
- the per-user **daemon** (`kimi-cu service`), which runs the tool engine and accepts client
  connections; and
- **per-client front-ends**, such as the MCP stdio server, which are separate invocations of the
  same binary that connect to the service (the Swift MCP front-end over XPC; CodeAct over the
  Unix socket).

### Component map

```
            ┌─────────────────────────── KimiCU.app ───────────────────────────┐
            │  menu-bar app (UI, control panel, permissions, updater)  ──XPC──┐ │
            │        │  registers launch agent                                │ │
            │        ▼                                                       │ │
            │  kimi-cu service (per-user daemon)  ◀──────────────────────────┘ │
            │        ├── XPC  (code-signing-validated clients)                 │
            │        ├── UDS  (same-user + token clients, e.g. CodeAct)        │
            │        └── tool engine: ToolRouter / execution gate              │
            │              ├── AX observation                                  │
            │              ├── background input (CGEvent/SkyLight)             │
            │              ├── ScreenCaptureKit screenshots                    │
            │              └── record/replay engine                            │
            │                                                                  │
            │  bundled: codeact (Go) → node → MCP domains                      │
            │           webbridge (Go) ⇄ browser extension                     │
            └──────────────────────────────────────────────────────────────────┘
                         │                                    │
             clients (agents, IDEs, CLIs)          browser extension + daemon
```

The **MCP stdio server** is the exception to the "daemon runs everything" picture: it is a
short-lived child process spawned by an agent's MCP host, speaking JSON-RPC on stdin/stdout to
that host and acting as an **XPC client** of the service. CodeAct, by contrast, is an agent
kernel that speaks the **Unix-socket** protocol directly.

---

## 2. Actors and trust boundaries

| Actor | Role | Trust |
|---|---|---|
| Menu-bar app | UI, onboarding, permissions, update, control panel | The user |
| `kimi-cu service` daemon | tool engine, IPC servers | Launched by the app/launchd; same user |
| XPC client | app UI and the Swift MCP stdio front-end | Code-signing validated |
| UDS client | CodeAct / other local agents | Same-user + shared token (not code-signing) |
| MCP stdio child | an agent's MCP host front-end | Parent process; XPC to the service |
| CodeAct (Go) + Node | MCP kernel and JS runtime | Bundled, local; UDS to the service |
| Browser extension + webbridge daemon | browser automation | Localhost; see WebBridge docs |
| KimiCU cloud | app update CDN, telemetry | Remote |
| Extension cloud (`agent-gw.kimi.com`) | browser side panel | Remote; **not** a KimiCU dependency |

**Two trust postures:**

- **XPC** is the trusted channel: peers are validated with the code-signing APIs against the
  vendor team, so only signed KimiCU-family clients (the app UI and the Swift MCP front-end) can
  connect.
- **UDS** is the permissive channel: the gate is the same-user socket + a token file, with
  optional peer-token and allow-list checks driven by environment policy. In the observed build
  with no policy env set, an unsigned same-user client that could read the token was accepted.

This split is the core security design: the app and the Swift front-end use XPC; the CodeAct
runtime uses UDS.

---

## 3. Process and service model

- **Launch agent:** a `SMAppService`-registered agent (`ai.kimi.cu.service`) with
  `ProgramArguments = [kimi-cu, service]`, `MachServices = { ai.kimi.cu.service = true }`,
  `RunAtLoad = false`. It is deliberately `ProcessType = Interactive` because input timing
  depends on the priority tier.
- **State directory:** `~/Library/Application Support/KimiCU/`, containing `runtime.sock`
  (mode 0600), `runtime.sock.lock`, `runtime.token` (a UUID), and settings.
- **UDS lifecycle:** the server runs a periodic watchdog that probes the socket and rebinds if
  the path disappears or is replaced, and drops clients whose sends stall. This matters because
  launchd starts the service on demand for **XPC** connections; a UDS-only client depends on an
  already-running daemon (which is why the socket has its own health loop).
- **Settings:** desktop-access state is a JSON file; enabling computer use writes a
  `computer-use` entry under an exclusive file lock.
- **Lifecycle:** the app registers the agent on first run; the daemon starts on demand; updates
  stop and restart it.

---

## 4. Control surfaces

### 4.1 XPC (trusted)

Two Mach services (`ServiceIPC.KimiServiceXPC`, `RRServiceIPC.RRServiceXPC`). On accept, the
daemon resolves the peer pid and validates its code signature (team + designated requirement);
untrusted peers are rejected and never resumed. The exported handler exposes, in broad terms:

- two **perform** entry points (tool-only, and tool-plus-context with caller identity,
  observation context, optional recording task, and deadline);
- a **permission / recording** status group (probe, ensure, recording capabilities/request/
  status);
- **cursor** show/hide; and
- **runtime-socket** status.

The context variant is the modern entry point; the tool-only variant is the legacy shape.

### 4.2 Unix-domain socket (agent runtime)

The runtime server speaks **`KimiCU-UDS-1`**: a length-prefixed JSON protocol over a same-user
Unix socket.

- **Framing:** 4-byte little-endian length prefix + JSON body; 64 KiB receive chunks; 8 MiB body
  cap; outbound writes are non-blocking with retries and a stalled-client drop after ~2 s.
- **Peer policy (default vs optional):** the practical gate is the **same-user socket + the
  shared `runtime.token`**. The server *can* also read a peer audit token and validate the
  process against team/bundle allow-lists, but only when the `KIMICU_RUNTIME_*` policy is set;
  the live build with no policy accepted an unsigned same-user client.
- **Handshake (`hello`):** requires the protocol name, version 1, and the token (constant-time
  compare); optional observation context (UUID), recording task id, and context-menu owner
  (`create` mints one). The reply advertises the runtime version, session id, the 18 method
  names, a **capability map**, an optional context-menu owner, and an optional `service_identity`
  (the binary hash).
- **Capabilities negotiated:** the wire map names, among others, observation contexts, snapshot
  binding, cancellation, attachments, state diff, foreground fallback, and a
  `requires_approval_token` policy flag. Clients gate behaviour on these.
- **Messages:**
  - `hello` — handshake (above);
  - `finish_cell` — the context-menu handoff; requires a live, open menu-owner input session and
    no in-flight request, optionally takes `preserve_context_menu`, and replies `{id, ok}`;
  - `cancel` — cancel an in-flight request id;
  - `invoke` — run a tool.
- **`invoke`:** checks the session, resolves the tool name, rejects duplicate in-flight request
  ids, enforces the approval token **when policy requires it** (the live build reported
  `requires_approval_token = false`; token provisioning was not observed), requires a **positive
  `deadline_ms`**, registers a pending request with a deadline timer, dispatches asynchronously,
  and sends the result. The generous **180 s default** belongs to the higher-level context entry
  point when the context omits a deadline — not to `invoke`.
- **Error codes:** `unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`,
  `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`.
- **Attachment delivery:** results can carry attachments (MIME type, byte length, SHA-256, and
  optional base64 payload). This is how screenshots and PDFs reach a UDS client.
- **Observation semantics:** actions bind a snapshot id + element index + screenshot id
  (+ optional window id). **Snapshot entries are cached per pid without a TTL**; the **60 s**
  expiry applies to the saved AX *page lease*, and an expired lease yields the stale-page error.
- **Budgets (design constants):** AX capture is bounded to about 4,000 nodes, depth 63, and
  2 MiB of attribute text with a ~5 s traversal deadline; AX messaging timeout ~0.2 s;
  `get_app_state` caps capture at ~10 s and attaches at most 3 extra window screenshots, warning
  below a ~0.999 on-screen fraction.

### 4.3 MCP over stdio (agent front-end)

A separate invocation of the binary runs an MCP stdio server: JSON-RPC 2.0, **line-delimited**
(one request per line, one response line out), with a bounded observation-state tracker; EOF exits.
It is a thin **XPC client** of the service, so an agent's MCP host reaches the tool engine through
it without touching the UDS.

Separately, the bundled **CodeAct** kernel (Go) exposes its own MCP surface to the agent — a
JavaScript kernel (`js` / `js_reset`) over a file descriptor to Node — and the `computer-use`
domain inside that kernel is what calls the daemon over the UDS. CodeAct also ships `browser-use`,
`android-use`, and `jev` domains, and its cancellation/timeout discards the kernel (external
effects are not rolled back). There is also a record/replay MCP front-end
(`event_stream_start/status/stop/start_task`) that requests consent before capturing.

### 4.4 Menu-bar app and control panel

The app presents a control panel (window/model/presenter) with navigation, an operation preview,
a browser-use model, and update notices. It exposes "open panel" hooks so the daemon can bring
the UI forward. This is where the user turns on desktop access, grants permissions, and sees
update and browser-bridge status.

### 4.5 Permissions and desktop access

`PermissionFlow` probes and guides the TCC permissions:

- **Accessibility** (`AXIsProcessTrustedWithOptions`),
- **Screen Recording** (`CGPreflightScreenCaptureAccess`),
- **Input Monitoring** (`CGPreflightListenEventAccess`).

The **guide** path prompts (or deep-links into System Settings) and polls a permission waiter
until granted or timed out. The **ensure** path probes Accessibility and Screen Recording without
short-circuiting (the accessibility probe does not prompt in that path) and then shows the guide;
**Input Monitoring is a separate status/guide**, not part of `ensure`. Desktop access is a
separate app-level toggle in the settings file; tools that need the desktop require it.

---

## 5. Tool execution design

All client surfaces converge on one engine:

```
request
  │  (MCP stdio / UDS invoke / XPC perform)
  ▼
context entry            parse args + caller context, build cancellation token + deadline
  ▼
router entry             cancellation check, desktop-access gate, recording/activity wrapper
  ▼
admission gate           serialise execution, drain queued maintenance, check cancellation
  ▼
dispatch                 per-tool handler
  ▼
result                   ok / verified / effect / verification_required / error_code
```

Design points:

- **One execution at a time.** A recursive gate lock serialises tool execution; when the depth
  hits zero it drains queued maintenance work. Callers take the lock in short slices rather than
  blocking indefinitely.
- **Cancellation and deadlines.** Each request gets a cancellation token and a deadline; a
  cancelled/expired request returns a typed failure rather than running stale input.
- **Desktop-access gate.** Tools that drive the desktop are refused if the user has not enabled
  desktop access.
- **Result contract.** Handlers report success, whether the effect was *verified*, an
  `effect: unverifiable` state when it cannot be confirmed, whether verification is required, and
  a stable error code. Stale snapshot/screenshot ids are rejected before any input.

### The 18 tools

| Group | Tools |
|---|---|
| Observation | `list_apps`, `list_windows`, `get_window`, `get_app_state`, `get_window_state` |
| Activation | `launch_app`, `activate_window` |
| Input | `click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths` |
| Debug | `debug_tap` |

An alias map normalises caller spellings (e.g. `windowId`/`id` → `window_id`,
`element_index` → `index`, `key` → `keys`). Two internal pseudo-tools (`control_panel.open` and
its alias) open the UI and are not part of the MCP set.

- **`launch_app`** opens an application (via the workspace launch services) and waits briefly for
  a process id. **`activate_window`** activates the owning process without raising a window
  unless a window id is supplied.
- **`select_text`** and **`perform_secondary_action`** are specialised input operations that
  target a specific accessible element (selection ranges; the element's secondary/context
  action) rather than synthesising coordinates.
- **`debug_tap`** installs a listen-only event tap on a target pid for a short period (~30 s) and
  writes raw events to a temp log; an env flag can restrict it to mouse events. It is a
  diagnostic capability with privacy implications.

---

## 6. Observation (accessibility) design

The observation layer builds an accessibility snapshot of a target and renders it into a compact,
agent-readable form.

- **Capture:** a provider walks the AX tree of the target pid/window, producing nodes (role,
  path, identifier, description, url, frame, label, text, value, state flags, interactivity),
  window records, the primary window id, and truncation reasons. Traversal is bounded (node count,
  depth, total attribute text, time — see the constants in §4.2).
- **Rendering:** the app renders a header — app name, bundle id, pid, window title,
  `active_surface`, `active_surface_title`, parent window id, modal flag, element count,
  Electron/CEF/Chromium hints, truncation, captured/window bounds, coordinate space, and
  observation scope — followed by one line per node. Large trees are paged.
- **Snapshot store:** captured snapshots are cached per pid (no TTL); an action target can be
  pinned so the next action refers to the same element even if the tree shifted. The **60 s TTL**
  applies to the saved AX *page lease*, not to the snapshot entries.
- **Chromium/Electron priming:** for Chromium-family apps the observer primes accessibility and
  may re-read the web area, and output flags whether the target is Electron/CEF/Chromium so input
  routing can adapt.

The observation tools are thin views over this: `list_apps` merges window-server process info,
running applications, and installed bundles; `list_windows` filters to real windows and sorts by
area; `get_window` resolves one window; `get_app_state` captures the tree (and optionally
screenshots) within a time cap; `get_window_state` returns text and/or a screenshot.

---

## 7. Input-injection design

Input is **background and cursor-safe**: it is posted to the target process, never to the global
event stream, so the user's real pointer does not move.

- **Public path:** create events, set fields, and post them **to the target pid**. No global
  event post, no IOHID, no cursor warp.
- **Private path:** a small set of SkyLight functions loaded at runtime gives focus/activation
  without raising windows and posts events to a pid; a signed-keyboard path exists behind an env
  flag.
- **Click routing:** a click chooses a channel (`auto`, `skylight`, or `public`), then tries, in
  order, a menu-command path, an indexed accessibility press, and a screenshot-anchored
  coordinate click; it refuses when the window title changed since the anchor screenshot. A short
  "burst context" caches the front window for rapid multi-step actions.
- **Text entry:** prefers accessibility insertion, verifies by readback, pauses before redelivery,
  and falls back to posting keyboard events only when the field is focused and verified.
  `set_value` polls the control's value for a bounded time; search fields auto-submit; clears are
  refused if unverified. `paste` supports text/Markdown/HTML and preserves inactive text focus.
- **Keys and scrolling:** key presses can be batched; scroll parks an occluded window and waits
  briefly after a no-raise focus. Drags verify movement within a small tolerance and move
  title-bar drags via window position because synthetic events cannot engage the window-server
  move session. Multi-path drags support many strokes/points with cursor-intrusion aborts.
- **Editor safety:** a decision ladder detects repeated/contradictory editor writes and can block
  or acknowledge a write rather than double-applying it.
- **Context-menu recovery:** after a menu interaction it can restore the prior front window if
  the click did not change focus, using a short-lived listen-only event tap.

---

## 8. Screenshots

Screenshots use **ScreenCaptureKit** (with CoreGraphics cropping and ImageIO JPEG encoding). A
capture returns image data, pixel size, the sampled region, and a blank flag; detail is expressed
as a longest/shortest-edge bound. Capture first checks screen-recording permission and **throws
immediately without prompting or retrying** if it is missing. A progress object tracks capture
stages. Window previews are driven by a separate stream.

**Delivery:** image bytes reach the caller as UDS **attachments** on the invoke response (MIME
type, byte length, SHA-256, optional base64) — the observation/action loop's "what did I see"
half. `get_app_state` caps capture time, attaches a bounded number of extra window screenshots,
and warns when a window is barely on screen.

---

## 9. Record / replay design

Recording captures agent and user activity into a replayable session.

- **Control surface:** start/stop/status are exposed through the record/replay XPC methods
  (recording capabilities/request/permission-status) and a record/replay MCP front-end whose
  `elicitation/create` asks for consent. The UDS handshake can attach a `recording_task_id` to a
  session so tool activity is attributed to a recording.
- **Pipeline:** capture sources emit normalized events; a normalizer/projector turns them into a
  canonical stream; a redactor and a filter decide record / exclude / redact / suppress.
- **Capture sources:** a global/pid event tap (mouse, keys, scrolling), an accessibility observer
  with tree diffs, and a browser capture source that polls the local webbridge for richer page
  events.
- **Filtering:** excluded apps, excluded/blocked URL domains, private-browsing exclusion, and the
  recorder's own pid. It also classifies the target surface (external browser vs Kimi work app vs
  HTTP page) and suppresses events that fail identity/evidence checks.
- **UX and limits:** a recording coordinator/overlay shows the active state; the engine enforces
  session and time limits.
- **Storage:** `~/Library/Application Support/kimi-record-replay/recordings/` (outside the app
  state directory) holds a JSON-lines event stream (with a schema version) and a session record
  (start/end/reason/suppressed count). Recordings are local; they are not uploaded by this
  engine.

This is the privacy-sensitive subsystem: it can capture keystrokes, clicks, window content, and
supported webpage content, governed by the filters above.

---

## 10. Browser bridge install (extension + daemon)

KimiCU installs and drives a browser bridge so the agent can automate Chrome/Edge. This is a
two-part install: the **browser extension** and the local **webbridge daemon**. Full runtime
detail is in the two WebBridge documents; the install design is:

### 10.1 The installer

The extension installer runs from three triggers: `kimi-cu install-extension` (CLI),
`kimi-cu install`, and the control panel's "browser use" row. It supports only Chrome and Edge.

Flow:

1. **Short-circuit:** if the extension is already installed **and connected**, stop (unless an
   override forces a reinstall).
2. If the chosen browser is not installed, report that and stop.
3. **Choose a route:** an explicit `store` forces the store; `auto` prefers the offline route when
   a valid package can be prepared, otherwise the store.
4. **Drive the browser through the app's own computer-use tool router** — the installer reuses
   the same `launch_app`/`get_app_state`/`click`/`set_value`/`press_key` primitives an agent
   would use. It is a scripted desktop operation, not a special-case automation API.
5. **Store route (auto-updating):** open the store page, find and click "Add to Chrome/Edge",
   confirm the browser's install modal, then verify the connection.
6. **Offline route:** load an unpacked copy by driving `chrome://extensions` / `edge://extensions`
   — enable developer mode, "Load unpacked", type the package path, confirm, and reload.
7. **Verify and enable:** poll the daemon's local status endpoint (running, extension connected,
   versions) **and** cross-check the browser profile's installed-extension record; a running
   daemon alone is not proof. Then enable the extension and optionally pin it to the toolbar.

### 10.2 The offline package

An offline updater keeps an unpacked extension in the bridge directory
(`~/.kimi-webbridge/extension`). It downloads a zip from the extension CDN
(`kimi-web-img.kimi.ai`), checks the remote ETag, extracts it, validates that the manifest name is
"Kimi", and atomically swaps the directory with a backup for rollback.

The unpacked extension's identity is derived from its manifest key. **That identity is not either
published store ID** — so an offline install is a look-alike extension that does not receive store
updates, and the installer must handle both identities (and Edge's harder card binding).

### 10.3 Verifying and enabling

"Connected" is verified by the status poll plus the browser-profile record (above). The installer
can enable the extension and pin it; Edge has extra guards because its install record is harder
to bind to a card.

### 10.4 The daemon bootstrap

The bridge installer's ensure step starts or upgrades the local webbridge daemon from a bundled
manifest (which may be older than the CDN's latest), replacing the binary and starting it.
Uninstall deliberately keeps the shared daemon in `~/.kimi-webbridge` because it is not owned
exclusively by KimiCU.

---

## 11. Updating KimiCU itself

There is **no Sparkle**; a custom updater is used.

1. **Manifest:** a version document on the update CDN describes the latest release.
2. **State:** small files track the current/pending version, auto-upgrade status, a pending
   upgrade marker, and a manual-upgrade lock.
3. **Staging:** the new bundle is assembled and verified in a temporary directory. "Verified"
   means the bundle's code signature/identity is checked before install (setup contexts can
   explicitly allow unsigned installs via an env override).
4. **Apply:** copy with `ditto`, clean with `rm`, register/restart the launch agent (with a
   `launchctl bootstrap` fallback), keep a recovery journal and a backup bundle, and roll back on
   failure.
5. **Timing and controls:** the check runs at launch/periodically and surfaces a notice; the
   manual lock blocks automatic application so a user-initiated upgrade wins. Environment
   overrides can repoint the manifest/state directory, disable the check, or allow unsigned
   setup installs.

The browser-extension install is a separate concern (§10) and is not part of the app-bundle
update.

---

## 12. Bundled companions and composition

| Component | Language | Role |
|---|---|---|
| `kimi-cu` | Swift/ObjC | app + service + tool engine + Swift MCP front-end |
| `codeact` | Go | agent kernel; spawns Node; exposes `js`/`js_reset`; domains `computer-use`, `browser-use`, `android-use`, `jev` |
| `node` | Node | executes the JS runtime/domain modules |
| `kimi-webbridge` | Go | browser bridge daemon (localhost) |
| browser extension | JS (MV3) | browser automation + side panel |
| launcher shims | sh | MCP entry points |
| health probe | Node | UDS health check |

**Composition:** an agent connects to a **front-end** — the Swift MCP stdio server (JSON-RPC over
XPC) or CodeAct (whose `computer-use` domain speaks the UDS). The front-end turns agent intent
into tool calls; the service executes them, observed through AX/screenshots and acted on with
background input. Browser tasks can route through the webbridge daemon to the extension. The
design keeps the **capability in the service/extension** and the **orchestration in the
agent/CodeAct** layers. (The bundled webbridge Go version is reported slightly differently across
sources; treat it as a recent Go 1.24 build.)

---

## 13. Security and privacy model

- **App:** unsandboxed, hardened runtime, no entitlements; relies on TCC grants for Accessibility,
  Screen Recording, and Input Monitoring.
- **Channels:** XPC is code-signing-validated; UDS is same-user + token, with optional peer/
  allow-list policy. The XPC path is the trusted one; the UDS path is the practical agent
  boundary.
- **Browser bridge has no authentication.** The webbridge daemon's local API is gated only by a
  browser-origin CSRF check; any local process is served, and binding it to `0.0.0.0` (supported,
  with a warning) exposes it to the network. Do not describe it as "weak auth" — there is none.
- **Capability:** input is posted to a target pid (no global events); observation and screenshots
  are bounded; stale references are rejected.
- **Recording:** redaction/exclusion filters reduce captured sensitive content, but recording is
  inherently privacy-sensitive.
- **Telemetry:** the original build sends telemetry without an opt-out; it is documented separately
  and intentionally excluded from any reimplementation.

---

## 14. Flow walkthroughs

**A tool call (MCP).** Agent MCP host → Swift stdio front-end → XPC `performWithContext` →
router/admission/dispatch → handler → typed result. Failure paths: an untrusted XPC peer is
rejected at connect; a stale snapshot is refused before input; a deadline or cancellation returns
a typed failure.

**A tool call (CodeAct/UDS).** CodeAct's computer-use domain sends `invoke` with a session, tool,
args, and a positive deadline → the runtime resolves the tool, enqueues it, and replies with the
result and optional attachments. Failure paths: duplicate request id, `approval_required` when
policy demands it, `deadline_exceeded`, and `no_extension_connected` for browser tasks.

**Observe → act → verify.** `get_app_state` returns a rendered tree plus a snapshot id; a
`click`/`type_text`/`set_value` references that snapshot and is verified by readback or
postcondition; a snapshot whose page lease expired (60 s) is refused as stale.

**A recording session.** The user (or a consented MCP request) starts recording → event tap + AX
observer (+ browser source) feed the pipeline → filters decide record/redact/suppress → events and
a session record are written locally → stop finalizes the session.

**Installing the browser bridge.** App/CLI/control panel triggers the installer → short-circuit or
store/offline route (driven by the app's own CU tools) → verify against daemon status and browser
profile → enable/pin. The daemon bootstrap starts/upgrades the webbridge.

**Updating the app.** Check manifest → stage and verify the signed bundle → apply with `ditto`,
restart the launch agent, keep a backup/recovery journal → roll back on failure.

---

## 15. Design observations for a reimplementation

- **Preserve the separation:** UI/app state, a service that owns the tool engine, and thin
  front-ends (Swift MCP over XPC, CodeAct over UDS). The service is where correctness and
  permissions belong.
- **Keep the observation model:** snapshot id + index + screenshot id, with a page-lease TTL and
  pinning, is what makes "click the thing I just saw" reliable. Do not collapse it into
  coordinates.
- **Keep input background and cursor-safe:** post to the target pid; verify effects; never move
  the real cursor.
- **Keep the typed result contract:** success/verified/effect/verification-required plus stable
  error codes. Agents depend on it.
- **Treat the browser bridge as two installable pieces** (extension + local daemon) with explicit
  verification. If you care about the threat model, add authentication to the daemon's local API
  and keep it loopback-only — the original has neither.
- **Drop telemetry** and make recording opt-in with strong redaction if you want a privacy-safe
  replacement.
- **Be explicit about permissions:** accessibility, screen recording, and input monitoring are
  non-negotiable for the capability, so onboarding must be first-class.

---

## 16. How this was reconstructed

Static reverse engineering of the shipped binary (Swift/ObjC app plus bundled Go/Node
companions) using REA, r2ghidra, and Ghidra, plus dynamic probing of the local UDS and the
browser-bridge daemon. The function/evidence-level detail (symbols, addresses, pseudocode
pointers) is in [`KIMICU-HOW-IT-WORKS.md`](KIMICU-HOW-IT-WORKS.md) and
[`REA-FINDINGS.md`](REA-FINDINGS.md). This document describes the design and flows, not the
implementation.
