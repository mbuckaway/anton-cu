# Anton-cu — design and flow

Anton-cu is a **local-only desktop-control service for AI agents** on macOS. It lets an agent
observe and drive the Mac — list apps and windows, read the accessibility tree, take screenshots,
click, type, scroll, drag, paste, and record/replay actions — through a small set of local
control surfaces.

This document is the implementation design for Anton-cu. It describes the processes, trust
boundaries, control surfaces, tool pipeline, observation and input model, recording, the optional
browser bridge, and the update path, at a level detailed enough to build the system. It is not a
description of the original proprietary implementation; that evidence is kept separately as
provenance (Appendix A).

**Platform:** macOS 14+ is the first implementation. Windows and Linux are planned but later;
all OS-specific behaviour is isolated behind the platform layer described in §1.3.

---

## 0. Non-negotiable rules

These rules outrank every feature, convenience, and integration in this document.

1. **Local only.** Anton-cu has no telemetry, analytics, crash reporting, event upload, or
   "usage improvement" channel. Nothing about the user, the machine, the apps, the screen, or the
   agent's actions leaves the machine.
2. **No listener beyond loopback.** The service, the browser bridge, and every future component
   bind to loopback only. There is no LAN mode, no wildcard bind, no remote client, no relay.
3. **No cloud dependency.** There is no account, no vendor service, no remote agent gateway, and
   no cloud-stored state. The app must work with the network disconnected.
4. **Security is a first-class requirement.** Anything that allows access beyond the local system
   is forbidden. A feature that cannot be built within the local trust boundary is not built.
5. **The only network egress is a user-initiated download** of published release assets from
   GitHub for installation or update. It carries no user data, runs only when the user asks, and
   is verified before use (§10, §11).
6. **Recording is opt-in, visible, and local.** Capture never starts silently, the user can stop
   it at any time, and recordings are stored only on the machine.
7. **No hidden background network.** There is no periodic phone-home, no update poll, no remote
   feature flag, and no remote configuration.

If a proposed change conflicts with any of these rules, the change is rejected.

---

## 1. What Anton-cu is

### 1.1 Capability

Anton-cu gives an agent a reliable observe → act → verify loop on the desktop:

- **Observe** — enumerate apps and windows, capture a bounded accessibility snapshot, take
  screenshots, and read the focused/selected content.
- **Act** — launch and activate apps, click (by element or by screenshot coordinates), type,
  press keys, scroll, set values, select text, perform a control's secondary action, paste, and
  drag.
- **Record** — optionally capture a consented session of agent/user activity for replay and
  analysis, locally.

The capability lives in the service. Agents and front-ends orchestrate; the service owns
correctness, permissions, and the desktop boundary.

### 1.2 Delivery shape

One product, several roles:

- a **menu-bar app** (`LSUIElement`, no Dock icon) that owns onboarding, permissions, the control
  panel, status, and the update UI;
- a per-user **service daemon** (`anton-cu service`) that owns the tool engine and accepts local
  client connections;
- **front-ends** — an MCP stdio server and optional local agents — that speak to the service over
  XPC or the Unix-domain socket;
- an optional **browser bridge** (extension + local bridge daemon) for browser automation.

The menu-bar app is the user's control surface. It is also the only place where the user grants
desktop access and permissions.

### 1.3 Platform layer

The Rust core is OS-independent. Four capabilities are platform-specific and sit behind traits:

| Capability | macOS implementation (first) | Later |
|---|---|---|
| UI tree / accessibility | AXUIElement APIs | Windows UI Automation; Linux AT-SPI |
| Screen capture | ScreenCaptureKit + ImageIO | Windows Graphics Capture; PipeWire/portal |
| Input injection | CGEvent post-to-pid + SkyLight | SendInput; libei/uinput |
| Service registration | launchd / SMAppService | Windows Service; systemd user unit |

The rest — protocol, tool schema, state, admission, cancellation, recording pipeline, MCP
front-end — is shared Rust. No platform-specific type leaks into the core API.

### 1.4 Component map

```
                    ┌──────────────────── Anton-cu.app ────────────────────┐
                    │  menu-bar app (panel, onboarding, permissions,       │
                    │  status, update UI)  ───────────────XPC─────────────┐│
                    │        │ registers launch agent                     ││
                    │        ▼                                            ││
                    │  anton-cu service (per-user daemon) ◀───────────────┘│
                    │        ├── XPC  (code-signing-validated clients)     │
                    │        ├── UDS  (same-user + token + peer check)     │
                    │        └── tool engine                               │
                    │              ├── accessibility observation           │
                    │              ├── background input                    │
                    │              ├── screen capture                      │
                    │              └── record/replay                       │
                    │                                                      │
                    │  MCP stdio front-end (separate invocation)           │
                    └──────────────────────────────────────────────────────┘
                         │                                   │
              local agents / IDEs / CLIs        optional browser bridge
                                                (extension + loopback daemon)
```

The MCP stdio server is a separate invocation of the same binary. It speaks JSON-RPC to an
agent's MCP host on stdin/stdout and acts as an **XPC client** of the service. A local agent may
instead speak the Unix-socket protocol directly.

---

## 2. Actors and trust boundaries

Everything is local. The trust boundary is the machine and the user's TCC grants.

| Actor | Role | Trust |
|---|---|---|
| Local user | Grants permissions, toggles desktop access, starts/stops recording, installs the bridge | The authority |
| macOS TCC | Accessibility, Screen Recording, Input Monitoring | OS-enforced |
| Menu-bar app | UI, onboarding, permissions, control panel, update UI | Signed Anton-cu app |
| `anton-cu service` | Tool engine, IPC servers, recording control | Signed Anton-cu app; launched by the app/launchd; same user |
| XPC client | App UI and MCP stdio front-end | Code-signing validated against Anton-cu's designated requirement |
| UDS client | Local agents and scripts | Same-user socket + token; peer signature validated when available |
| MCP stdio child | An agent's MCP host front-end | Parent process; XPC to the service |
| Browser bridge + extension | Optional browser automation | Loopback only; authenticated local API; user-installed |

**Two trust postures:**

- **XPC is the trusted channel.** Peers are validated with the code-signing APIs against
  Anton-cu's own team/designated requirement. Only signed Anton-cu-family clients (the app UI and
  the MCP front-end) connect.
- **UDS is the local-agent channel.** The gate is the same-user socket (mode `0600`) plus the
  shared runtime token (mode `0600`). Peer code-signature validation is attempted and, when the
  peer is signed, must match the allowed identity; an unsigned same-user client is rejected by
  default and can only be admitted by an explicit, off-by-default developer override.

There are **no remote actors**. The browser bridge is a local component; it does not relay to a
cloud service.

---

## 3. Process and service model

### 3.1 Identifiers (provisional)

| Item | Value |
|---|---|
| Bundle id | `io.github.mbuckaway.anton-cu` |
| Launch agent label | `io.github.mbuckaway.anton-cu.service` |
| Mach services | `AntonCU.ServiceXPC`, `AntonCU.RRServiceXPC` |
| State directory | `~/Library/Application Support/AntonCU/` |
| Runtime socket | `…/AntonCU/runtime.sock` |
| Runtime token | `…/AntonCU/runtime.token` |
| Settings | `…/AntonCU/settings.json` |
| Desktop-access state | `…/AntonCU/desktop-access.json` |
| Recordings | `…/AntonCU/recordings/` |
| UDS protocol | `ANTON-CU-UDS-1` |
| Environment prefix | `ANTON_CU_` |

These names are design placeholders. The implementation may change them, but must keep the
same separation and permissions.

### 3.2 Launch agent

The app registers a per-user launch agent:

- `ProgramArguments = [anton-cu, service]`
- `MachServices = { AntonCU.ServiceXPC = true, AntonCU.RRServiceXPC = true }`
- `RunAtLoad = false`
- `ProcessType = Interactive` — input timing depends on the priority tier.

The service starts on demand for XPC connections. A UDS-only client depends on an already-running
daemon, so the socket has its own health loop.

### 3.3 State and lifecycle

- The state directory is created with user-only permissions. `runtime.sock` and `runtime.token`
  are `0600`.
- The UDS server runs a periodic watchdog: it probes the socket, rebinds if the path disappears
  or is replaced, and drops clients whose sends stall (about two seconds).
- Desktop access is a JSON setting; enabling computer use writes a `computer-use` entry under an
  exclusive file lock.
- The app registers the agent on first run. The daemon starts on demand. An update stops the
  service, replaces the bundle, and restarts it (§11).
- No TCP listener exists. The only socket is the per-user UDS.

---

## 4. Control surfaces

### 4.1 XPC (trusted)

Two Mach services: `AntonCU.ServiceXPC` and `AntonCU.RRServiceXPC`. On accept, the daemon
resolves the peer pid and validates its code signature (team + designated requirement).
Untrusted peers are rejected and never resumed.

The exported handler exposes, in broad terms:

- two **perform** entry points — tool-only, and tool-plus-context with caller identity,
  observation context, optional recording task, and deadline;
- a **permission / recording** group (probe, ensure, recording capabilities/request/status);
- **cursor** show/hide; and
- **runtime-socket** status.

The context variant is the modern entry point; the tool-only variant is the legacy shape.

### 4.2 Unix-domain socket (agent runtime)

The runtime server speaks **`ANTON-CU-UDS-1`**: a length-prefixed JSON protocol over a same-user
Unix socket.

- **Framing:** 4-byte little-endian length prefix + JSON body; 64 KiB receive chunks; 8 MiB body
  cap; outbound writes are non-blocking with retries and a stalled-client drop after ~2 s.
- **Peer policy:** the practical gate is the **same-user socket + the shared `runtime.token`**
  (constant-time compare). The server also reads the peer audit token and validates the process
  against its allowed team/bundle identities. Signed peers must match; unsigned same-user peers
  are rejected unless a developer override is explicitly enabled. The socket and token are both
  `0600`.
- **Handshake (`hello`):** requires the protocol name, version 1, and the token. Optional
  observation context (UUID), recording task id, and context-menu owner (`create` mints one). The
  reply advertises the runtime version, session id, the method list, a **capability map**, an
  optional context-menu owner, and an optional `service_identity` (binary hash).
- **Capabilities negotiated:** observation contexts, snapshot binding, cancellation,
  attachments, state diff, foreground fallback, and a `requires_approval_token` policy flag.
  Clients gate behaviour on these.
- **Messages:**
  - `hello` — handshake (above).
  - `finish_cell` — context-menu handoff; requires a live, open menu-owner input session and no
    in-flight request; optionally takes `preserve_context_menu`; replies `{id, ok}`.
  - `cancel` — cancel an in-flight request id.
  - `invoke` — run a tool.
- **`invoke`:** checks the session, resolves the tool name, rejects duplicate in-flight request
  ids, enforces the approval token **when policy requires it**, requires a **positive
  `deadline_ms`**, registers a pending request with a deadline timer, dispatches asynchronously,
  and sends the result. The 180 s default belongs to the higher-level context entry point when
  the context omits a deadline — not to `invoke`.
- **Error codes:** `unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`,
  `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`.
- **Attachment delivery:** results can carry attachments (MIME type, byte length, SHA-256, and
  optional base64 payload). This is how screenshots and PDFs reach a client.
- **Observation semantics:** actions bind a snapshot id + element index + screenshot id
  (+ optional window id). **Snapshot entries are cached per pid without a TTL**; the **60 s**
  expiry applies to the saved accessibility *page lease*, and an expired lease yields the
  stale-page error.
- **Budgets (design constants):** accessibility capture is bounded to about 4,000 nodes, depth
  63, and 2 MiB of attribute text with a ~5 s traversal deadline; accessibility messaging timeout
  ~0.2 s; `get_app_state` caps capture at ~10 s and attaches at most 3 extra window screenshots,
  warning below a ~0.999 on-screen fraction.

### 4.3 MCP over stdio (agent front-end)

A separate invocation of the binary runs an MCP stdio server: JSON-RPC 2.0, **line-delimited**
(one request per line, one response line out), with a bounded observation-state tracker; EOF
exits. It is a thin **XPC client** of the service, so an agent's MCP host reaches the tool engine
through it without touching the UDS.

Anton-cu does not bundle a vendor agent kernel. A third-party agent connects through the MCP
front-end or speaks `ANTON-CU-UDS-1` directly. The MCP surface contains the same 18 tools as the
UDS surface.

### 4.4 Menu-bar app and control panel

The app is an `LSUIElement` accessory: no Dock icon, one menu-bar status item. **Clicking the
status item opens the control panel; there is no separate dropdown menu** — the panel *is* the
menu. The daemon can also open the panel (or jump to the browser-use page) through a local
notification, and a tool call can request it.

The panel is a compact, translucent, self-sizing window with a route stack and a back button:

- **Dashboard** — two module rows, each with an icon, subtitle, live status, and a switch:
  **Computer apps** and **Browser connection**. Below them: **Automatic connection** (detected
  local agents, connect toggles), a **Permissions required** row with a "Grant permissions"
  action, and a version footer with update state. A settings gear opens settings.
- **Computer apps** — the desktop-access toggle, a warning that turning it off blocks new
  requests but lets an in-progress operation finish safely, and Accessibility/Screen Recording
  status rows.
- **Browser connection** — install/connect/verify/pin states, extension status, and an advanced
  section for the local service address (§10).
- **Agent connection** — detected agents, per-agent connect switches, and a copyable MCP setup
  block. States: detecting, installed, enabled (restart the agent), failed, no agents.
- **Permissions onboarding** — a separate floating card, not a route (§4.5).
- **Settings / About** — version, user-initiated update check, provenance/licenses.
- **Security posture** — a read-only view of the local-only guarantees (loopback-only, no
  telemetry, no cloud, permission state, bridge authentication). This screen is an Anton-cu
  addition; the original UI has no equivalent.

The panel is a design surface, not a fixed asset: each route supplies its own height. The
screen inventory, states, test ids, and visual references are in
[`../mockups/README.md`](../mockups/README.md).

### 4.5 Permissions and desktop access

Two TCC permissions are required for the core capability, and one is advisory:

- **Accessibility** — app interfaces (click, type, scroll, read the tree).
- **Screen Recording** — screen capture.
- **Input Monitoring** — required only by listeners that observe global input; not part of the
  core tool path unless a feature needs it.

`PermissionFlow` has two paths:

- **probe/ensure** — check both permissions without prompting; if satisfied, complete
  immediately; otherwise start a waiter that polls (about 0.5 s) until granted or a timeout
  (about 240 s) is reached. A timeout returns the current values, not an error.
- **guide** — open the relevant System Settings pane, show a floating onboarding card docked
  beside the Settings window, and poll. The card explains the benefit, offers a draggable app
  icon for the TCC list, and advances through "I've turned it on" → "Finish & apply". Granting
  Screen Recording may require relaunching the app; the UI says so.

Desktop access is a separate app-level toggle stored in `desktop-access.json`. Tools that drive
the desktop are refused when it is off, with a typed `desktop_access_denied` failure. Denying a
TCC permission does not crash the app: screenshots fail immediately without prompting, input
taps cannot be created, and the panel reports exactly which permission is missing.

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
  cancelled or expired request returns a typed failure rather than running stale input.
- **Desktop-access gate.** Tools that drive the desktop are refused if the user has not enabled
  desktop access.
- **Result contract.** Handlers report success, whether the effect was *verified*, an
  `effect: unverifiable` state when it cannot be confirmed, whether verification is required, and
  a stable error code. Stale snapshot/screenshot ids are rejected before any input.

### 5.1 The tools

| Group | Tools |
|---|---|
| Observation | `list_apps`, `list_windows`, `get_window`, `get_app_state`, `get_window_state` |
| Activation | `launch_app`, `activate_window` |
| Input | `click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths` |
| Debug | `debug_tap` |

An alias map normalises caller spellings (`windowId`/`id` → `window_id`, `element_index` →
`index`, `key` → `keys`, and so on). Two internal pseudo-tools (`control_panel.open` and its
alias) open the UI and are not part of the public MCP set.

- **`launch_app`** opens an application through the workspace launch services and waits briefly
  for a pid. **`activate_window`** activates the owning process without raising a window unless a
  window id is supplied.
- **`select_text`** and **`perform_secondary_action`** target a specific accessible element
  (selection ranges; the element's secondary/context action) rather than synthesising
  coordinates.
- **`debug_tap`** installs a listen-only event tap on a target pid for a short period (~30 s) and
  writes raw events to a temp log; an env flag can restrict it to mouse events. It is a
  diagnostic capability with privacy implications and is disabled in release builds unless
  explicitly enabled.

---

## 6. Observation (accessibility) design

The observation layer builds an accessibility snapshot of a target and renders it into a compact,
agent-readable form.

- **Capture:** a provider walks the accessibility tree of the target pid/window, producing nodes
  (role, path, identifier, description, url, frame, label, text, value, state flags,
  interactivity), window records, the primary window id, and truncation reasons. Traversal is
  bounded (node count, depth, total attribute text, time — see §4.2).
- **Rendering:** the app renders a header — app name, bundle id, pid, window title,
  `active_surface`, `active_surface_title`, parent window id, modal flag, element count,
  Electron/CEF/Chromium hints, truncation, captured/window bounds, coordinate space, and
  observation scope — followed by one line per node. Large trees are paged.
- **Snapshot store:** captured snapshots are cached per pid (no TTL); an action target can be
  pinned so the next action refers to the same element even if the tree shifted. The **60 s TTL**
  applies to the saved accessibility *page lease*, not to the snapshot entries. An expired lease
  yields a stale-page error and the caller must re-observe.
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
- **Private path (macOS):** a small set of SkyLight functions loaded at runtime provides
  focus/activation without raising windows and posts events to a pid; a signed-keyboard path
  exists behind an env flag.
- **Click routing:** a click chooses a channel (`auto`, `skylight`, or `public`), then tries, in
  order, a menu-command path, an indexed accessibility press, and a screenshot-anchored
  coordinate click; it refuses when the window title changed since the anchor screenshot. A short
  "burst context" caches the front window for rapid multi-step actions.
- **Text entry:** prefers accessibility insertion, verifies by readback, pauses before
  redelivery, and falls back to posting keyboard events only when the field is focused and
  verified. `set_value` polls the control's value for a bounded time; search fields auto-submit;
  clears are refused if unverified. `paste` supports text/Markdown/HTML and preserves inactive
  text focus.
- **Keys and scrolling:** key presses can be batched; scroll parks an occluded window and waits
  briefly after a no-raise focus. Drags verify movement within a small tolerance and move
  title-bar drags via window position because synthetic events cannot engage the window-server
  move session. Multi-path drags support many strokes/points with cursor-intrusion aborts.
- **Editor safety:** a decision ladder detects repeated or contradictory editor writes and can
  block or acknowledge a write rather than double-applying it.
- **Context-menu recovery:** after a menu interaction it can restore the prior front window if
  the click did not change focus, using a short-lived listen-only event tap.

---

## 8. Screenshots

Screenshots use the platform capture API (ScreenCaptureKit on macOS, with ImageIO JPEG encoding
and cropping). A capture returns image data, pixel size, the sampled region, and a blank flag;
detail is expressed as a longest/shortest-edge bound. Capture first checks screen-recording
permission and **throws immediately without prompting or retrying** if it is missing. A progress
object tracks capture stages. Window previews are driven by a separate stream.

**Delivery:** image bytes reach the caller as UDS **attachments** on the invoke response (MIME
type, byte length, SHA-256, optional base64) — the observation/action loop's "what did I see"
half. `get_app_state` caps capture time, attaches a bounded number of extra window screenshots,
and warns when a window is barely on screen.

On Windows and Linux the same contract is implemented by the platform layer; the protocol and
attachment shape do not change.

---

## 9. Record / replay design

Recording is an **opt-in, visible, local** feature. It never starts without consent.

- **Control surface:** start/stop/status are exposed through the record/replay XPC methods and a
  record/replay MCP front-end whose `elicitation/create` asks for consent. The UDS handshake can
  attach a `recording_task_id` to a session so tool activity is attributed to a recording. The
  recording HUD is the user's stop/discard control.
- **Pipeline:** capture sources emit normalised events; a normaliser/projector turns them into a
  canonical stream; a redactor and a filter decide record / exclude / redact / suppress.
- **Capture sources:** a global/pid event tap (mouse, keys, scrolling), an accessibility observer
  with tree diffs, and a browser capture source that polls the local bridge for richer page
  events when the bridge is connected.
- **Filtering:** excluded apps, excluded/blocked URL domains, private-browsing exclusion, and the
  recorder's own pid. It also classifies the target surface (external browser, native app, HTTP
  page) and suppresses events that fail identity/evidence checks.
- **UX and limits:** a recording coordinator/overlay shows the active state. The HUD is a small,
  draggable, non-activating floating pill: a monospaced elapsed timer, **Stop**, **Discard** (with
  a destructive confirmation), and a drag handle. The engine enforces session and time limits
  (30 minutes by default).
- **Storage:** `~/Library/Application Support/AntonCU/recordings/` holds a JSON-lines event
  stream (with a schema version) and a session record (start/end/reason/suppressed count).

Recordings are never uploaded. Stale or partial recordings are reported honestly; a stopped or
discarded recording is not silently presented as complete.

This is the privacy-sensitive subsystem: it can capture keystrokes, clicks, window content, and
supported webpage content. It is off by default, visibly active while on, and governed by the
filters above.

---

## 10. Browser bridge installation

The browser bridge is an **optional** component that lets an agent automate Chrome or Edge. It
has two parts: a browser **extension** and a local **bridge daemon**. Both are distributed as
release assets of this repository; neither is fetched from a store or a vendor content network.

Runtime behaviour, the extension's permissions, the local API, and the message flow are
documented in [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md) and
[`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md). This section defines only Anton-cu's
installation and trust contract.

### 10.1 Distribution

- Release assets are published on GitHub Releases in this repository:
  `https://github.com/mbuckaway/anton-cu/releases`.
- Each release publishes a `SHA256SUMS` file and a signature (or a signed release attestation).
  The installer verifies both before using an asset.
- The app, the bridge daemon, and the extension carry compatible version numbers. A release pins
  the trio; a mismatch is refused with a clear message and no partial install.
- There is **no** store listing, no vendor CDN, no background auto-update, and no
  vendor-controlled extension identity. The extension uses a manifest key committed to this
  repository, so its identity is stable and reproducible.

### 10.2 Install flow

Triggers: `anton-cu install-extension` (CLI), `anton-cu install`, and the control panel's
"Browser connection" row.

1. **Short-circuit:** if the extension is installed and connected, stop (unless an override forces
   a reinstall).
2. If Chrome and Edge are both absent, report that and stop.
3. **Choose a browser** (Chrome or Edge on macOS).
4. **Download and verify** the release assets for the chosen platform; reject a checksum or
   signature mismatch.
5. **Install locally:** load the unpacked extension by driving the browser's own extensions page
   (enable developer mode, "Load unpacked", choose the verified package path, confirm, reload).
   The installer drives the browser through Anton-cu's own computer-use tool router — it is a
   scripted local desktop operation, not a special-case automation API.
6. **Verify:** poll the bridge daemon's local status endpoint (running, extension connected,
   versions) **and** cross-check the browser profile's installed-extension record. A running
   daemon alone is not proof.
7. **Enable and optionally pin** the extension. Pinning is reported as pinned / unpinned /
   unconfirmed; an unconfirmed pin is not presented as success.

### 10.3 Local security contract

- The bridge daemon binds to **loopback only**. There is no wildcard bind option and no LAN mode.
- Its local API requires a per-install authentication token (stored `0600`), in addition to an
  `Origin` / `Sec-Fetch-Site` check that rejects cross-site browser requests. Authentication is
  required, not optional.
- The extension and daemon exchange only local messages. There is no remote side panel, no cloud
  agent gateway, and no telemetry.
- Installing or updating the bridge is a user action. The app never enables it silently.

### 10.4 Non-goals

The following are explicitly out of scope and must not be added:

- a store-distributed extension or a vendor-hosted extension update;
- a cloud side panel, remote agent gateway, or account-backed browser session;
- a bridge that listens on a non-loopback interface;
- automatic installation or reinstallation without the user's action.

---

## 11. Updating Anton-cu

There is no background updater. Updates are user-initiated.

1. **Check:** the user asks the app to check for updates. The app may query the GitHub Releases
   API for this repository. It does not send machine, user, or usage data.
2. **Download and verify:** the release bundle and its `SHA256SUMS`/signature are downloaded and
   verified. A checksum or signature mismatch aborts the update.
3. **Stage:** the new bundle is assembled in a temporary directory and its identity/signature is
   verified before installation.
4. **Apply:** stop the service, copy the new bundle into place, keep a backup and a recovery
   journal, register/restart the launch agent (with a `launchctl bootstrap` fallback), and roll
   back on failure.
5. **Report:** the UI reports checking / available / verifying / applying / failed / up to date.
   A recording or an in-progress operation blocks the update until it finishes; the app says so
   instead of forcing it.

The app never polls for updates in the background and never performs an unattended upgrade.

---

## 12. Composition and components

| Component | Language | Role |
|---|---|---|
| `anton-cu` app + service | Rust + platform layer | menu-bar UI, onboarding, permissions, tool engine, IPC, recording control |
| MCP stdio front-end | Rust | JSON-RPC over stdio; XPC client of the service |
| browser bridge daemon | Rust (or a small local service) | loopback relay between local agents and the extension |
| browser extension | TypeScript (MV3) | browser automation; local-only messaging |

**Composition:** an agent connects to a **front-end** — the MCP stdio server (JSON-RPC over XPC)
or speaks `ANTON-CU-UDS-1` directly. The front-end turns agent intent into tool calls; the
service executes them, observed through the accessibility tree/screenshots and acted on with
background input. Browser tasks can route through the optional bridge to the extension.

The design keeps the **capability in the service/bridge** and the **orchestration in the
agent/front-end** layers. Anton-cu does not bundle a vendor agent kernel; agents bring their
own runtime.

The platform layer is the only place with OS APIs. Adding Windows or Linux means implementing the
four traits in §1.3, not forking the core.

---

## 13. Security and privacy model

**The hard rule:** anything that allows access beyond the local system is forbidden. The
following are design requirements, not aspirations.

- **Network:** loopback only; no wildcard binds; no LAN discovery; no remote clients; no cloud
  endpoints; no telemetry, analytics, or crash reporting. The only egress is a user-initiated,
  verified GitHub Release download.
- **Channels:** XPC peers are code-signing validated against Anton-cu's designated requirement;
  UDS peers are same-user with a `0600` token, and signed peers must match the allowed identity.
  Unsigned same-user clients are rejected by default.
- **Permissions:** Accessibility, Screen Recording, and (where needed) Input Monitoring are
  TCC-granted. The app explains each one, guides the user, and never bypasses TCC.
- **Capability:** input is posted to a target pid (no global events); observation and screenshots
  are bounded; stale references are rejected before input; a screenshot without permission fails
  immediately and does not prompt behind the user's back.
- **Recording:** opt-in, visibly active, stoppable, filtered, stored locally, never uploaded.
- **Browser bridge:** loopback only; authenticated local API; no wildcard bind; no remote side
  panel; user-installed and user-updated.
- **Supply chain:** release assets are checksum- and signature-verified; the extension has a
  committed manifest key; the update path keeps a backup and rolls back on failure.
- **Least privilege:** the service runs as the user, not root; the launch agent is per-user; no
  privileged helper is installed.
- **Failure posture:** when a permission, token, or verification check fails, the operation is
  refused with a typed error. The system does not fall back to a less safe path.

Threats considered: an untrusted local process connecting to the socket, a malicious web page
reaching the bridge, a prompt-injected agent attempting a destructive action, token theft from
the state directory, and a tampered update. The mitigations above are the design response.

---

## 14. Flow walkthroughs

**A tool call (MCP).** Agent MCP host → MCP stdio front-end → XPC `perform` with context →
router/admission/dispatch → handler → typed result. Failure paths: an untrusted XPC peer is
rejected at connect; a stale snapshot is refused before input; a deadline or cancellation returns
a typed failure.

**A tool call (UDS).** A local agent sends `hello` with the token, then `invoke` with a session,
tool, args, and a positive deadline → the runtime resolves the tool, enqueues it, and replies
with the result and optional attachments. Failure paths: `unauthorized`, duplicate request id,
`approval_required` when policy demands it, `deadline_exceeded`, and `no_extension_connected` for
browser tasks.

**Observe → act → verify.** `get_app_state` returns a rendered tree plus a snapshot id; a
`click`/`type_text`/`set_value` references that snapshot and is verified by readback or
postcondition; a snapshot whose page lease expired (60 s) is refused as stale.

**A recording session.** The user (or a consented MCP request) starts recording → event tap +
accessibility observer (+ browser source) feed the pipeline → filters decide
record/redact/suppress → events and a session record are written locally → the HUD shows elapsed
time → Stop finalises the session; Discard confirms and deletes it.

**Installing the browser bridge.** The user clicks "Browser connection" → choose Chrome/Edge →
download and verify the release assets → load the unpacked extension locally → verify daemon
status + browser profile → enable/pin. No store, no CDN, no remote service.

**Updating the app.** The user asks to check → GitHub Releases query → download and verify →
stage → stop the service, apply with backup/recovery journal, restart the launch agent → roll
back on failure.

---

## 15. Design requirements for the implementation

These are mandatory for Anton-cu; they are the parts that make the design work.

1. **Preserve the separation:** UI/app state, a service that owns the tool engine, and thin
   front-ends (MCP over XPC, UDS for local agents). The service owns correctness and permissions.
2. **Keep the observation model:** snapshot id + index + screenshot id, with a page-lease TTL and
   pinning. Do not collapse it into bare coordinates.
3. **Keep input background and cursor-safe:** post to the target pid; verify effects; never move
   the real cursor.
4. **Keep the typed result contract:** success/verified/effect/verification-required plus stable
   error codes. Agents depend on it.
5. **Authenticate and isolate the browser bridge:** loopback only, per-install token, no wildcard
   bind. The bridge is optional and user-installed.
6. **Make recording opt-in and visible:** explicit consent, a stop/discard HUD, redaction and
   exclusion filters, local-only storage.
7. **Be explicit about permissions:** Accessibility, Screen Recording, and Input Monitoring are
   first-class onboarding, not an afterthought.
8. **Keep every OS-specific path behind the platform layer:** the core must not depend on macOS
   APIs, so Windows and Linux can be added without forking.
9. **Do not add telemetry, analytics, crash reporting, remote configuration, or a background
   update poll.** The forbidden list is part of the architecture.

---

## Appendix A — Provenance

Anton-cu's design was informed by a static reverse-engineering study of the proprietary macOS
application **KimiCU 0.7.6** (`/Applications/KimiCU.app`). That study reconstructed the process
model, IPC, tool engine, observation/input/screenshot paths, recording pipeline, browser-bridge
installer, and updater from the shipped binary and bundled companions. The function/evidence-level
record is in [`KIMICU-HOW-IT-WORKS.md`](KIMICU-HOW-IT-WORKS.md), the recovery notes are in
[`REA-FINDINGS.md`](REA-FINDINGS.md), and the tooling procedure is in
[`REA-RUNBOOK.md`](REA-RUNBOOK.md).

The original shipped telemetry that transmitted installation and usage data without an opt-out.
That behaviour is documented separately in [`../telemetry/DATA-SENT.md`](../telemetry/DATA-SENT.md)
and is **not** part of Anton-cu: §0 and §13 forbid it. The original's browser bridge and its
distribution/telemetry model are documented in
[`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md) and
[`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md); those documents describe the original
system and are kept as provenance.

Anton-cu is a clean-room design. It reuses the *architecture and behaviour* needed to recreate a
compatible capability, not the original's proprietary code, branding, cloud services, or
telemetry.
