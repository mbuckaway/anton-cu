# Anton-CU — design and flow

Anton-CU is a **local-only desktop-control service for AI agents** on macOS. It lets an agent
observe and drive the Mac — list apps and windows, read the accessibility tree, take screenshots,
click, type, scroll, drag, paste, and record/replay actions — through a small set of local
control surfaces.

This document is the implementation design for Anton-CU. It describes the processes, trust
boundaries, control surfaces, tool pipeline, observation and input model, recording, and the
update path, at a level detailed enough to build the system. The original's browser bridge is
**excluded** (RD-10); only its `Browser bridge` panel route survives, as a presentation-only
seam. This is not a description of the original proprietary implementation; that evidence is kept
separately as provenance (Appendix A).

**Platform:** macOS-only for this plan (macOS 14+ is the first implementation). Windows and Linux
are planned for later; all OS-specific behaviour is isolated behind the platform layer described in §1.3.

## Companion documents

- [`ARCHITECTURE.md`](ARCHITECTURE.md) — the target architecture, the crate graph and the RD
  register (RD-1…RD-23). Where this narrative and the register differ, the register wins.
- [`DESIGN.md`](DESIGN.md) — implementation design: port strategy, concurrency, the frozen data
  contract, errors, tests and the rejected alternatives.
- [`PARITY.md`](PARITY.md) — the cutover gate: one matrix per surface, with the divergence and
  unverified registers.
- [`CI-AND-RELEASE.md`](CI-AND-RELEASE.md) — gate policy, the release pipeline and rollback.
- [`source-inventory.md`](source-inventory.md) — the evidence fact base for the original
  implementation.
- [`../mockups/README.md`](../mockups/README.md) — the nine UI routes (six panel routes plus the
  floating onboarding card and guide panel, HUD and preview), their states and the frozen test ids.

---

## 0. Non-negotiable rules

These rules outrank every feature, convenience, and integration in this document.

1. **Local only.** Anton-CU has no telemetry, analytics, crash reporting, event upload, or
   "usage improvement" channel. Nothing about the user, the machine, the apps, the screen, or the
   agent's actions leaves the machine.
2. **No listener beyond loopback.** The service and every future component bind to loopback only.
   There is no LAN mode, no wildcard bind, no remote client, no relay.
3. **No cloud dependency.** There is no account, no vendor service, no remote agent gateway, and
   no cloud-stored state. The app must work with the network disconnected.
4. **Security is a first-class requirement.** Anything that allows access beyond the local system
   is forbidden. A feature that cannot be built within the local trust boundary is not built.
5. **The only network egress is a user-initiated download** of published release assets from
   GitHub for installation or update. It carries no user data, runs only when the user asks, and
   is verified before use (§11).
6. **Recording is opt-in, visible, and local.** Capture never starts silently, the user can stop
   it at any time, and recordings are stored only on the machine.
7. **No hidden background network.** There is no periodic phone-home, no update poll, no remote
   feature flag, and no remote configuration.

If a proposed change conflicts with any of these rules, the change is rejected.

---

## 1. What Anton-CU is

### 1.1 Capability

Anton-CU gives an agent a reliable observe → act → verify loop on the desktop:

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
- a per-user **service daemon** (`anton-cu service`) that owns the tool engine and accepts
  authenticated local clients on one Unix-domain socket;
- **front-ends** — an MCP stdio server, a local CLI client (`anton-cu <tool>` subcommands and
  `anton-cu session`, built with `clap` 4.6.10; 24 tool subcommands in release, 25 with
  `debug-tap`; global `--deadline-ms` default 180000, `--attachment-dir`, `--json`; recording
  consent via a TTY prompt or `--consent`) and local agents — that are `ANTON-CU-UDS-1` clients
  of the service; the menu-bar app is one too (RD-2).

The original's browser **bridge** — extension plus local bridge daemon — is **not** shipped
(RD-10). It is excluded, not deferred: there is no extension, no daemon, no installer and no
relay. Only the `Browser bridge` panel route is carried over, as a presentation-only seam (§10).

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
                    ┌──────────────────── AntonCU.app ─────────────────────┐
                    │  menu-bar app (panel, onboarding, permissions,       │
                    │  status, update UI)  ───────────────UDS─────────────┐│
                    │        │ registers launch agent                     ││
                    │        ▼                                            ││
                    │  anton-cu service (per-user daemon) ◀───────────────┘│
                    │        ├── UDS  (same-user + token + peer check)     │
                    │        └── tool engine                               │
                    │              ├── accessibility observation           │
                    │              ├── background input                    │
                    │              ├── screen capture                      │
                    │              └── record/replay                       │
                    │                                                      │
                    │  MCP stdio front-end (separate invocation)           │
                    └──────────────────────────────────────────────────────┘
                         │
              local agents / IDEs / CLIs
```

The MCP stdio server is a separate invocation of the same binary. It speaks JSON-RPC to an
agent's MCP host on stdin/stdout and acts as a **UDS client** of the service. The app UI, the MCP
front-end and local agents all use the one control plane, `ANTON-CU-UDS-1`; there is no second
transport (RD-2).

The original's browser bridge — extension plus loopback daemon — is excluded (RD-10), so no
bridge component appears in this map.

---

## 2. Actors and trust boundaries

Everything is local. The trust boundary is the machine and the user's TCC grants.

| Actor | Role | Trust |
|---|---|---|
| Local user | Grants permissions, toggles desktop access, starts/stops recording | The authority |
| macOS TCC | Accessibility, Screen Recording, Input Monitoring | OS-enforced |
| Menu-bar app | UI, onboarding, permissions, control panel, update UI | Signed Anton-CU app |
| `anton-cu service` | Tool engine, the UDS server, recording control | Signed Anton-CU app; launched by the per-user agent; same user |
| UDS client | App UI, MCP stdio front-end, local agents and scripts | Same-user socket + `0600` token in constant-time compare + peer audit token validated against Anton-CU's designated requirement |
| MCP stdio child | An agent's MCP host front-end | Parent process; UDS to the service |

**One plane, two authorization tiers:**

- **The channel is `ANTON-CU-UDS-1`.** Every client — the app UI, the MCP front-end and local
  agents — connects to the same `0600` Unix socket. The gate is the same-user peer, the shared
  `0600` runtime token compared in constant time, and the 32-byte peer audit token validated with
  the code-signing APIs against Anton-CU's own team and designated requirement. An unsigned
  same-user client is rejected by default and can only be admitted by an explicit, off-by-default
  developer override (RD-2).
- **The tiers differ by peer identity.** The 21 tools are available to any admitted peer; status,
  permission, desktop-access, recording and update operations are `admin` messages accepted only
  from peers matching the Anton-CU app identity (RD-4A). A local agent admitted for tools cannot
  toggle desktop access, start a recording or drive an update.

There are **no remote actors**. The original's browser bridge is excluded (RD-10), so it adds no
actor, no channel and no trust boundary to this system.

---

## 3. Process and service model

### 3.1 Identifiers (provisional)

| Item | Value |
|---|---|
| Bundle id | `io.github.mbuckaway.anton-cu` |
| Launch agent label | `io.github.mbuckaway.anton-cu.service` |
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
- `RunAtLoad = true`
- `ProcessType = Interactive` — input timing depends on the priority tier.

The service starts at login and is restarted after an abnormal exit (RD-2A). There is no on-demand
start: launchd socket activation is not used, so the service binds `runtime.sock` itself and the
socket keeps its own 15 s health loop, watchdog and rebind backoff.

### 3.3 State and lifecycle

- The state directory is created with user-only permissions. `runtime.sock` and `runtime.token`
  are `0600`.
- The UDS server runs a periodic watchdog: it probes the socket, rebinds if the path disappears
  or is replaced, and drops clients whose sends stall (about two seconds).
- Desktop access is a JSON setting; enabling computer use writes a `computer-use` entry under an
  exclusive file lock.
- The app registers the agent on first run. The daemon starts at login and stays resident. An
  update stops the service, replaces the bundle, and restarts it (§11).
- No TCP listener exists. The only socket is the per-user UDS.

---

## 4. Control surfaces

### 4.1 XPC — removed (RD-2)

XPC and Mach services are not part of Anton-CU. The original's two Mach services
(`AntonCU.ServiceXPC`, `AntonCU.RRServiceXPC`) and their exported handler are deliberately not
ported: a second transport would mean a second peer model, a second lifecycle and a second test
surface behind the same engine, and a Rust service has no NSXPC. The operations that still need a
route — permissions, recording control, runtime status, and the context-bearing entry point —
survive as versioned `admin` messages and `invoke` on the UDS plane (RD-4A). **§4.2 is the single
control plane.**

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
  optional base64 payload). This is how screenshots and PDFs reach a client; the MCP front-end
  exposes the envelope's attachments additively on its tool result under `attachments` and omits
  the key when empty.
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
exits. It is a thin **UDS client** of the service (RD-4): it does not link the engine, so an agent's
MCP host reaches the tool engine through a separate process over `ANTON-CU-UDS-1`.

Anton-CU does not bundle a vendor agent kernel. A third-party agent connects through the MCP
front-end or speaks `ANTON-CU-UDS-1` directly. The MCP surface contains the same 21 tools as the
UDS surface. MCP tool results expose the UDS envelope's attachments additively under `attachments`
(including `data_base64` when the reply carries attachment bytes) and omit the key when empty.

### 4.3A Local CLI client

The same binary is also a local tool client built with `clap` 4.6.10: per-tool subcommands mirror
the MCP tool names in kebab-case — 24 in a release build (20 invoke tools plus the 4 recording
tools) and 25 with the `cu-service/debug-tap` feature. Global flags are `--deadline-ms` (default
180000), `--attachment-dir` (writes returned image attachments as files and adds
`attachment_files` to `--json` output) and `--json`. `anton-cu session` reads tool subcommand lines
from stdin over one persistent UDS connection so snapshot-bound sequences share one session.
Recording subcommands require consent from a TTY prompt or the explicit `--consent` flag and
forward nothing otherwise. Tool and admin dispatch reuses the same `UdsClient` paths as the MCP
front-end and adds no admin op.

### 4.4 Menu-bar app and control panel

The app is an `LSUIElement` accessory: no Dock icon, one menu-bar status item. **Clicking the
status item opens the control panel; there is no separate dropdown menu** — the panel *is* the
menu. The panel opens from the status item and from the shell's own actions only: a
service-initiated open is **not implemented**, because the protocol has no push channel.

The panel is a compact, translucent, self-sizing window with a route stack and a back button:

- **Dashboard** — two module rows, each with an icon, subtitle, live status, and a switch:
  **Computer apps** and **Browser bridge**. Below them: the **Use Safari MCP** row with its status
  line and the independent `Safari automation` line, **Automatic connection** (four detected local
  agents — Claude Code, Codex, Gemini, Kimi Code — with connect toggles), a **Permissions required**
  row with a "Grant permissions" action, and a version footer with update state. Turning on
  `Use Safari MCP` writes the agent entries only; when Safari automation is not enabled it opens the
  **Enable Safari automation** setup dialog (3-step instructions, an optional copy-only
  `/usr/bin/safaridriver --enable` command, Open Safari Settings, Close and "I've enabled it"), and
  "I've enabled it" opens the **Restart Safari** dialog instead of a probe. A settings gear opens
  settings.
- **Computer apps** — the desktop-access toggle, a warning that turning it off blocks new
  requests but lets an in-progress operation finish safely, and Accessibility / Screen Recording /
  Input Monitoring status rows. A note states that Safari automation (Safari MCP) needs no TCC
  permission and is enabled in Safari Settings from the Dashboard.
- **Browser bridge** — the presentation-only route: static state copy, the Safari setup card (Safari
  Settings steps, Open Safari Settings, and the optional copy-only `/usr/bin/safaridriver --enable`
  command) and loopback help text. There is no install, download, status poll, WebSocket or network
  call (§10, RD-10).
- **Agent connection** — detected agents, per-agent connect switches, a copyable MCP setup block and
  the Kimi Code config block. States: `Detected` / `None`, with per-agent `enabled` / `installed`;
  there is no detecting or failed state.
- **Permissions onboarding** — a separate floating surface, not a route: the first-run card plus
  the user-started guide panel (§4.5).
- **Settings & updates** (panel heading "Settings & About") — version, launch at login, the
  conditional language picker, user-initiated update check, privacy status, provenance/licenses and
  About; the Anton mark is the app identity, there is no menu-bar icon chooser (the wire
  `menu_bar_icon` field is retained server-side and ignored by the shell), and no Proposal block is
  shown (the registry keeps `origin: proposal` as provenance).
- **Security & privacy** — a read-only view of the local-only guarantees (loopback-only, no
  telemetry, no cloud, permission state). An Anton-CU addition; the original has no equivalent, the
  registry keeps `origin: proposal` as provenance, and the mockup renders no Proposal block.

The panel is a design surface, not a fixed asset: route heights are frozen in
[`ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md) from the measured mockups, not chosen per route at runtime.
The screen inventory, states, test ids, and visual references are in [`../mockups/README.md`](../mockups/README.md).
The Anton mark is the single product identity across the app icon, panel header logo, status item,
guide app row, drag source and menu-bar status item.

### 4.5 Permissions and desktop access

Two TCC permissions are required for the core capability and one is advisory:

- **Accessibility** — app interfaces (click, type, scroll, read the tree).
- **Screen Recording** — screen capture.
- **Input Monitoring** — required only by listeners that observe global input; not part of the
  core tool path unless a feature needs it.

**Safari automation needs no TCC permission and no Full Disk Access.** There is no FDA probe and no
`full_disk_access` field; Anton-CU never reads or writes `~/Library/WebDriver/com.apple.Safari.plist`
or Safari's container preferences. The user enables automation manually in Safari (Settings ▸
Advanced ▸ Show features for web developers; Settings ▸ Developer ▸ Allow remote automation and
external agents) and quits/reopens Safari. The UI provides the steps and an optional copy-only
`/usr/bin/safaridriver --enable` command for the user to paste into Terminal; Anton-CU never opens
Terminal, never runs `--enable`, never uses `sudo`, and never asks for or stores credentials (RD-16).

`PermissionFlow` has two paths:

- **probe/ensure** — check both permissions without prompting; if satisfied, complete
  immediately; otherwise start a waiter that polls (about 0.5 s) until granted or a timeout
  (about 240 s) is reached. A timeout returns the current values, not an error.
- **guide** — guidance only: open the relevant System Settings pane, show the single
  non-activating floating guide panel docked 16 pt to the left or right of the System Settings
  window within the visible frame (never below), and poll while the panel is visible. An explicit
  user start probes first and short-circuits when both required permissions are already granted
  (nothing opens). The service produces the guide variant and pane token (`permissions.guide`) and the
  shell renders them: below macOS 27.3 the pane is Privacy & Security → Accessibility
  (`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`)
  and the panel offers a draggable app icon for the TCC list; on macOS 27.3 and later the service
  returns `variant` `system_app_protection_override` and `pane` `system_app_protection_override`
  (`override_pane_verified: true`; Q15 re-resolved 2026-12-31, record 28) and the panel opens the
  same modern extension URL, which measured reports confirm opens the pane titled **System & App
  Protection Override**, instructing `+` → **Choose App** for per-app scoping of the signed
  Anton-CU app (RD-21). Screen Recording opens
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture`.
  The legacy `com.apple.preference.security?…` URL and the `privacy_and_security_root` pane are
  only the fallback when the modern URL fails to open. **Bypass System Protections** is never
  instructed, requested, required or relied on (RD-22); `probe` and `ensure` keep their no-prompt
  and timeout semantics. No new admin op is added and `admin_version` stays 1.

**Guide flow and boundary.**

- **First run shows the card only.** The onboarding card auto-opens at launch (once per install,
  while a required permission is missing) and never opens System Settings.
- **The guide is user-started.** Dashboard **Grant permissions** (or the card's Open Settings/Allow
  action) probes first and short-circuits when both required permissions are already granted
  (nothing opens — no panel, no System Settings); otherwise it opens the first unmet required pane
  — Accessibility, then Screen Recording — and shows the guide panel; the dashboard action hides
  the main panel while the guide is shown.
- **Guide panel.** A single non-activating floating panel (clear, rounded, shadowed; floating/modal-panel
  level) docked 16 pt to the left or right of the System Settings window — whichever side has more
  room inside the screen `visibleFrame`, top-aligned with Settings, clamped within the visible frame
  and never below it. It tracks Settings by window owner process whose bundle id is
  `com.apple.systempreferences` and by window bounds only — it never reads the window title, so
  tracking needs no Accessibility or Screen Recording grant. It centers on the main screen when
  Settings is absent and re-docks when Settings closes and reopens (round-trip). The first-run card
  is the separate first-run surface, not part of the guide panel; starting the guide probes first and
  short-circuits when both required permissions are already granted (nothing opens). The 27.4 copy
  names System & App Protection Override and Screen & System Audio Recording.
- **Live refresh.** While visible it runs an immediate `permissions.ensure` probe (waiter
  conditions off, `needs_ax:false, needs_screen:false`) and then every 0.5 s; it does not poll while
  hidden. The service remains the permission probe authority.
- **Advance and transition.** It advances Accessibility → Screen Recording → Done; the Done step
  holds 1 s (a design choice) and then closes. When Accessibility flips to granted while the
  guide is user-started and visible, it opens the next required Screen Recording pane once
  (amendment to runbook rules 3 and 4 and G-4); launch, card-only and hidden states still never
  open System Settings.
- **Apply and close.** On the Screen Recording step, **Finish & apply** terminates and relaunches
  the app. Closing the guide restores the remembered route that raised it (and shows the panel
  again when it was hidden).
- **Card.** The onboarding card explains the benefit, offers the drag-the-app hint below macOS
  27.3 (`+` → **Choose App** on 27.3+), advances through "I've turned it on" → "Finish & apply",
  and warns that Screen Recording may require relaunching the app.
- **Never programmatic.** The user performs every toggle. The app never grants, prompts,
  auto-clicks or adds itself to a permission list: no TCC prompt API, no `TCC.db`, no `tccutil`
  grant path, no `sudo`, no private API and no **Bypass System Protections**.

TCC grants follow the signed bundle's code identity: on macOS 27.3 and later an app-control grant
is attributed to the LaunchServices-launched signed bundle, not a shell child attributed to its
responsible parent (RD-20).

Desktop access is a separate app-level toggle stored in `desktop-access.json`. Tools that drive
the desktop are refused when it is off, with a typed `desktop_access_denied` failure. Denying a
TCC permission does not crash the app: screenshots fail immediately without prompting, input
taps cannot be created, and the panel reports exactly which permission is missing.

---

## 5. Tool execution design

All client surfaces converge on one engine:

```
request
  │  (MCP stdio front-end / UDS invoke)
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
| System state | `subscribe_system_state`, `get_system_state`, `unsubscribe_system_state` |
| Activation | `launch_app`, `activate_window` |
| Input | `click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths` |
| Debug | `debug_tap` |

An alias map normalises caller spellings (`windowId` → `window_id`, `key` → `keys`). The two internal
pseudo-tools (`control_panel.open`, `control_panel.open_bu`) keep their literals and one reply but are
not public MCP tools and do not open the UI: the panel opens only from the status item and shell actions.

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
and warns when a window is barely on screen. When the primary capture succeeds it populates the
screenshot dimensions (`- screenshot: W×H px` in the rendered text and `screenshot_width`/
`screenshot_height` on the result); a capture failure keeps the D-38 typed-failure path.

**Own-code verification capture.** The service's screenshots use ScreenCaptureKit; the app's own
visual-conformance captures are separate and own-code: `scripts/capture-app.sh` launches the built
app with a verification hook (`ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`,
`ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`,
`ANTON_CU_UI_APPEARANCE=light|dark`, `ANTON_CU_CAPTURE_WINDOW=<png path>`) and `WindowCapture`
renders the window in-process (`CALayer` render primary for layer-backed views, `cacheDisplay`
fallback), with no `/usr/sbin/screencapture` or subprocess and no TCC grant.
`scripts/visual-conformance.sh` runs the capture then `scripts/compare-ui-captures.swift` (png/jpg,
retina normalization, route 03 card/guide, route 07 top-left crop review-only, `--self-test`). The
latest live comparison: 14 PASS (deltas 11.1–19.9), 6 REVIEW (03 card/guide = host permission state
differs; 07 primary = state differs in the mockup), overall PASS. The guide capture uses the
presenter-only `showPermissionGuideForVerification` path (no probe, no System Settings pane).

On Windows and Linux the same contract is implemented by the platform layer; the protocol and
attachment shape do not change.

---

## 9. Record / replay design

Recording is an **opt-in, visible, local** feature. It never starts without consent.

- **Control surface:** start/stop/status are exposed as the `recording.*` `admin` ops on the UDS
  plane (RD-4A, app-identity peers only), through a record/replay MCP front-end whose
  `elicitation/create` asks for consent, and through the CLI recording subcommands
  (`event-stream-start`, `event-stream-start-task`, `event-stream-status`, `event-stream-stop`),
  which require an interactive TTY prompt or explicit `--consent` and otherwise print
  `recording consent denied` and forward nothing. The UDS handshake can attach a `recording_task_id` to a
  session so tool activity is attributed to a recording. The recording HUD is the user's
  stop/discard control.
- **Pipeline:** capture sources emit normalised events; a normaliser/projector turns them into a
  canonical stream; a redactor and a filter decide record / exclude / redact / suppress.
- **Capture sources:** a global/pid event tap (mouse, keys, scrolling) and an accessibility
  observer with tree diffs. There is no browser-bridge capture source: the bridge is excluded
  (RD-10), so no browser page events are collected.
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

## 10. Browser bridge — excluded (RD-10)

The original ships a browser bridge: an MV3 extension plus a local Go relay daemon. Anton-CU
**excludes** it entirely — no extension bundle, no relay daemon, no store or CDN installer, no
WebSocket relay, no cloud side panel. This is a decision, not a deferral (RD-10). Evidence for
the original is kept in [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md) and
[`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md); those documents describe the original
system only.

### 10.1 Nothing is distributed

There are no bridge release assets. The app's release assets are the app itself (§11); a bridge
daemon or extension is not built, not published, and not downloaded or verified. The bridge is
excluded; the route is a static seam.

### 10.2 The `Browser bridge` route is a static seam

The one survivor is the `Browser bridge` panel route (route `04-browser-bridge`, frozen title
`Browser bridge`). It is **presentation only**:

- it renders layout, state copy, security copy and the frozen test ids;
- it performs no install, no download, no status poll, no WebSocket and no network call;
- it shows the loopback text as copy, not as a live service address;
- it holds no bridge credential and starts no process.

Its four states (`not-installed`, `verifying`, `connected`, `failed`), test ids and copy are
specified in [`../mockups/README.md`](../mockups/README.md).

### 10.3 Non-goals

These remain out of scope and must not be added: a store-distributed or vendor-hosted extension,
a cloud side panel or account-backed browser session, a local relay that listens beyond loopback,
and any automatic bridge installation.

---

## 11. Updating Anton-CU

There is no background updater. Updates are user-initiated, and the Settings & updates route
uses one three-press control (`Check for updates` → `Download update` → `Apply update`) with
the frozen states `checking`, `available`, `verifying`, `applying`, `failed` and `up-to-date`.

1. **Check (press 1):** the user presses `Check for updates`; the shell sends `update.check`.
   The service makes the one egress the design allows (RD-7): an HTTPS query to the GitHub
   Releases API for this repository, carrying only `User-Agent: anton-cu/<current_version>`. The
   query is user-initiated, has no background schedule, and sends no machine, user, or usage
   data. The service verifies the minisign signature over `SHA256SUMS` with the embedded public
   key before reading the per-asset SHA-256, and persists `update-state.json`.
2. **Prepare (press 2):** once a release is available, the label becomes `Download update`; the
   press sends `update.prepare` with the cached version, asset URL, expected SHA-256 and
   signature URL. The service re-verifies the signature and digest, downloads the DMG, verifies
   its SHA-256, stages it under `$TMPDIR/anton-cu-upgrade-<UUID>` (mode 0700), verifies the app
   signature, bundle id and version, and writes the `update-recovery.json` journal. A signature
   or checksum mismatch aborts typed before any state or staging write. The reply carries the
   additive `staged: true` field and the label becomes `Apply update`.
3. **Apply (press 3):** the shell spawns the short-lived `anton-cu update` helper. The helper
   reads the journal, refuses an unreadable stored schema or downgrade, checks the recording /
   maintenance activity lease (the inherited mirror is passed as `ANTON_CU_RECORDING_MAINTENANCE_FD`),
   stops the launch agent, keeps a backup, swaps the bundle, restarts the agent (with a
   `launchctl bootstrap` fallback), verifies one healthy session, and only then removes the
   backup and journal; it prints one JSON line (`{"ok":true}` or `{"ok":false,"error_code":"..."}`)
   and never retries unattended.
4. **Report:** `update-state` shows checking / available / verifying / applying / failed / up to
   date, and the same copy drives the VoiceOver announcements. A live recording or an in-flight
   operation blocks apply with `update_blocked_recording` / `update_blocked_operation`; the UI
   says so and keeps the update staged instead of forcing it. Other failures use the documented
   update error codes and render as failed.

The app never polls for updates in the background and never performs an unattended upgrade.

**Installing a release.** Releases are available from the GitHub Releases page as the signed,
notarized `.dmg` and `.pkg`, and through the Homebrew tap in this repository:
`brew install --cask mbuckaway/anton-cu/anton-cu` installs the same signed `.pkg` through
`Casks/anton-cu.rb` (Apple Silicon, macOS 14 or newer). The update path and the Homebrew cask
both consume the same four published assets (`.dmg`, `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`).

---

## 12. Composition and components

| Component | Language | Role |
|---|---|---|
| `anton-cu` app + service | Rust + platform layer | menu-bar UI, onboarding, permissions, tool engine, IPC, recording control |
| MCP stdio front-end | Rust | JSON-RPC over stdio; UDS client of the service |
| CLI tool client | Rust | `clap` 4.6.10 per-tool subcommands (`anton-cu <tool>`) and `session` stdin loop; same `UdsClient` paths as MCP; recording consent via TTY prompt or `--consent` |

There is no browser-bridge daemon and no browser extension: the bridge is excluded (RD-10), and
only the `Browser bridge` panel route is carried, presentation only (§10).

**Composition:** an agent connects to a **front-end** — the MCP stdio server, itself a UDS client —
or speaks `ANTON-CU-UDS-1` directly. The front-end turns agent intent into tool calls; the
service executes them, observed through the accessibility tree/screenshots and acted on with
background input.

The design keeps the **capability in the service** and the **orchestration in the
agent/front-end** layers. Anton-CU does not bundle a vendor agent kernel; agents bring their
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
- **Channels:** one `ANTON-CU-UDS-1` control plane on a `0600` Unix socket. Peers must be the
  same user; the `0600` runtime token is compared in constant time; and the 32-byte peer audit
  token is validated with the code-signing APIs against Anton-CU's team and designated
  requirement. Unsigned same-user clients are rejected by default, and the developer override is
  off by default and absent from release builds (RD-2). No Mach service exists.
- **Permissions:** Accessibility, Screen Recording, and (where needed) Input Monitoring are
  TCC-granted. Safari automation needs no TCC permission and no Full Disk Access: there is no FDA
  probe, no plist read or write, and no `full_disk_access` field; the user enables it manually in
  Safari Settings (with an optional copy-only `/usr/bin/safaridriver --enable` command that Anton-CU
  never executes) and the FDA-free `mcp.safari.check` probe reports the state. The app explains each
  TCC permission and never bypasses TCC; the release entitlements file stays empty. The guide
  is OS-aware: Privacy & Security → Accessibility below macOS 27.3, and on macOS 27.3 and later
  the pane titled System & App Protection Override (`pane` `system_app_protection_override`,
  opened with the modern Privacy & Security extension URL; Q15 re-resolved 2026-12-31, record 28)
  with `+` → **Choose App** per-app scoping for the signed Anton-CU app (RD-21, RD-22), with the
  27.4 copy names System & App Protection Override and Screen & System Audio Recording. The guide
  is guidance only: the user performs every toggle, first-run launch shows the card only and never
  opens System Settings, the guide panel is a single non-activating floating panel docked 16 pt
  left or right of the System Settings window within the visible frame (never below), and starting
  it probes first and short-circuits when both required permissions are already granted; only an
  explicitly user-started, visible guide may open the next required pane on a permission flip
  (runbook rules 3/4 and G-4 amendment). **Bypass System Protections** is never instructed,
  requested, required or relied on (RD-22). Grants follow the LaunchServices-launched signed bundle
  identity rather than a shell child (RD-20).
- **Capability:** input is posted to a target pid (no global events); observation and screenshots
  are bounded; stale references are rejected before input; a screenshot without permission fails
  immediately and does not prompt behind the user's back.
- **Recording:** opt-in, visibly active, stoppable, filtered, stored locally, never uploaded.
- **Browser bridge:** excluded (RD-10). No extension, daemon, installer or relay exists, so the
  bridge adds no attack surface; the `Browser bridge` panel route is presentation only.
- **Supply chain:** the app's release assets are checksum- and signature-verified (minisign over
  `SHA256SUMS` before digests, for both the GitHub Releases download and the Homebrew cask that
  installs the same signed `.pkg`); the update path verifies before staging, writes a recovery
  journal, keeps a backup, fences on the recording/maintenance activity lease, and rolls back on
  failure without unattended retry.
- **Least privilege:** the service runs as the user, not root; the launch agent is per-user; no
  privileged helper is installed.
- **Failure posture:** when a permission, token, or verification check fails, the operation is
  refused with a typed error. The system does not fall back to a less safe path.

Threats considered: an untrusted local process connecting to the socket, a prompt-injected agent
attempting a destructive action, token theft from the state directory, and a tampered update. The
mitigations above are the design response.

---

## 14. Flow walkthroughs

**A tool call (MCP).** Agent MCP host → MCP stdio front-end → UDS `invoke` with context →
router/admission/dispatch → handler → typed result. Failure paths: a peer that fails the `hello`
gate is rejected before any request; a stale snapshot is refused before input; a deadline or
cancellation returns a typed failure.

**A tool call (UDS).** A local agent sends `hello` with the token, then `invoke` with a session,
tool, args, and a positive deadline → the runtime resolves the tool, enqueues it, and replies
with the result and optional attachments. Failure paths: `unauthorized`, duplicate request id,
`approval_required` when policy demands it, and `deadline_exceeded`.

**A tool call (CLI).** `anton-cu <tool>` connects, handshakes, sends one `invoke` with the global
`--deadline-ms` default (180000) and exits; `anton-cu session` keeps one UDS connection across
subcommand lines and remembers the recording session id, and `--attachment-dir` writes returned
image attachments (adding `attachment_files` to `--json` output). Recording subcommands require a
TTY prompt or `--consent`; without consent they print `recording consent denied` and forward
nothing.

**Observe → act → verify.** `get_app_state` returns a rendered tree plus a snapshot id; a
`click`/`type_text`/`set_value` references that snapshot and is verified by readback or
postcondition; a snapshot whose page lease expired (60 s) is refused as stale.

**A recording session.** The user (or a consented MCP request) starts recording → event tap +
accessibility observer feed the pipeline → filters decide record/redact/suppress → events and a
session record are written locally → the HUD shows elapsed time → Stop finalises the session;
Discard confirms and deletes it.

**The browser bridge.** There is none (RD-10). Opening the `Browser bridge` route shows static
state and help copy; nothing is installed, downloaded, started or polled.

**Updating the app.** The user asks to check → GitHub Releases query → download and verify →
stage → stop the service, apply with backup/recovery journal, restart the launch agent → roll
back on failure.

---

## 15. Design requirements for the implementation

These are mandatory for Anton-CU; they are the parts that make the design work.

1. **Preserve the separation:** UI/app state, a service that owns the tool engine, and thin
   front-ends (the MCP stdio server is a UDS client; local agents speak UDS directly). The service
   owns correctness and permissions.
2. **Keep the observation model:** snapshot id + index + screenshot id, with a page-lease TTL and
   pinning. Do not collapse it into bare coordinates.
3. **Keep input background and cursor-safe:** post to the target pid; verify effects; never move
   the real cursor.
4. **Keep the typed result contract:** success/verified/effect/verification-required plus stable
   error codes. Agents depend on it.
5. **Keep the browser bridge excluded (RD-10):** no extension, daemon, installer or relay. The
   `Browser bridge` panel route is a presentation-only seam and must stay free of install, poll,
   WebSocket and network code.
6. **Make recording opt-in and visible:** explicit consent, a stop/discard HUD, redaction and
   exclusion filters, local-only storage.
7. **Be explicit about permissions:** Accessibility, Screen Recording and Input Monitoring are
   first-class onboarding, not an afterthought; Safari automation is not a TCC permission and is
   enabled manually in Safari Settings through guidance copy and a copy-only optional
   `/usr/bin/safaridriver --enable` command (RD-16).
8. **Keep every OS-specific path behind the platform layer:** the core must not depend on macOS
   APIs, so Windows and Linux can be added without forking.
9. **Do not add telemetry, analytics, crash reporting, remote configuration, or a background
   update poll.** The forbidden list is part of the architecture.

---

## Appendix A — Provenance

Anton-CU's design was informed by a static reverse-engineering study of the proprietary macOS
application **KimiCU 0.7.10** (`/Applications/KimiCU.app`; re-pinned 2026-12-13 from 0.7.6, with the
contract artifacts and the `hello` fixture re-captured against the 0.7.10 binary). That study
reconstructed the process model, IPC, tool engine, observation/input/screenshot paths, recording
pipeline, browser-bridge installer, and updater from the shipped binary and bundled companions. The
function/evidence-level
record is in [`KIMICU-HOW-IT-WORKS.md`](KIMICU-HOW-IT-WORKS.md), the recovery notes are in
[`REA-FINDINGS.md`](REA-FINDINGS.md), and the tooling procedure is in
[`REA-RUNBOOK.md`](REA-RUNBOOK.md).

The original shipped telemetry that transmitted installation and usage data without an opt-out.
That behaviour is documented separately in [`../telemetry/DATA-SENT.md`](../telemetry/DATA-SENT.md)
and is **not** part of Anton-CU: §0 and §13 forbid it. The original's browser bridge and its
distribution/telemetry model are documented in
[`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md) and
[`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md); those documents describe the original
system only, and Anton-CU excludes the bridge (RD-10).

Anton-CU is a clean-room design. It reuses the *architecture and behaviour* needed to recreate a
compatible capability, not the original's proprietary code, branding, cloud services, or
telemetry.

**Where the target deliberately diverges from the original.** The original is the behavioural
reference, not the target contract. Divergences are recorded decisions in `ARCHITECTURE.md` §1.1:

- **XPC and Mach services (RD-2).** The original's trusted channel (`AntonCU.ServiceXPC`,
  `AntonCU.RRServiceXPC`) is not ported. Anton-CU has one authenticated local control plane,
  `ANTON-CU-UDS-1`, and its XPC-only operations become the versioned `admin` tier (RD-4A).
- **Bundle and launch identifiers (RD-11).** Bundle `io.github.mbuckaway.anton-cu`, launch label
  `io.github.mbuckaway.anton-cu.service`, protocol `ANTON-CU-UDS-1`, environment prefix
  `ANTON_CU_`; no identifier, state directory, socket or token is shared with the original.
- **No telemetry (RD-7).** The original's default-on telemetry stacks are excluded entirely; there
  is no opt-out to design because the channel does not exist.
- **Browser bridge excluded (RD-10).** The original's extension, local relay daemon and store/CDN
  installer are not ported. Only the `Browser bridge` panel route remains, presentation only.
- **arm64-only Developer ID distribution (RD-9).** GitHub Releases only; arm64 only; Developer ID
  Application (app/DMG, hardened runtime and notarization) and Developer ID Installer (PKG,
  notarized and stapled) certificates; four assets (`anton-cu-<version>-arm64.dmg`,
  `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` with two lines, `SHA256SUMS.minisig`). **PKG is now
  a required release asset per owner direction 2026-12-17** and installs `AntonCU.app` to
  `/Applications`; no distribution `.zip` (removed per owner decision 2026-12-17); no privileged
  helper, no Sparkle or background updater; updates are user-initiated and verified (checksum and
  minisign) before use.
