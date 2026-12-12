# Anton-cu UI contract

**Status:** frozen. This document and [`ui-control-registry.json`](ui-control-registry.json) are the
presentation contract for the Swift shell. They are derived from the mockup screen registry
[`../mockups/src/screens/registry.ts`](../mockups/src/screens/registry.ts), which is the source of
truth for routes, screen order, and control ids.

The contract is machine-checked:

```sh
node scripts/gen-ui-registry.mjs --check   # exit 1 with a diff on drift
node scripts/gen-ui-registry.mjs --write   # regenerate the JSON after a registry change
```

Do not hand-edit `docs/ui-control-registry.json`. Do not edit the mockups to satisfy this document;
change `registry.ts` first, then regenerate.

## 1. Scope and authority

- The nine screens are the port's only routes. Screens `01`–`07` are grounded in the
  reverse-engineering evidence; `08` and `09` are **Proposal** screens with no original equivalent
  (`mockups/README.md` "Screens" and "Evidence and gaps").
- The mockups are design-review artifacts, not production code. Copy, layout, and the exact mockup
  interactions are illustrative; the ids and state names below are binding.
- The design reference is [`ANTON-CU-DESIGN-AND-FLOW.md`](ANTON-CU-DESIGN-AND-FLOW.md) §4.4
  (menu-bar app and control panel) and §4.5 (permissions), with the security posture from §13 and
  the update path from §11.
- Route order, route ids, and the per-route control lists are frozen as listed. A control may be
  disabled or hidden at runtime, but it keeps its identifier.
- Per `DESIGN.md` Q7, the nine route ids are frozen from the mockup registry; the shell owns
  layout, heights, and the route enum.

### Evidence labels

| Label | Meaning |
|---|---|
| **Evidence-backed** | Route vocabulary and states are recovered from the original app's binary, assets, or Swift metadata. |
| **Evidence-backed (structure)** | The structure is recovered; individual labels/copy and the Anton-cu release-distribution details are design decisions. |
| **Proposal** | Anton-cu addition. Not present in the original UI; required by the design's visible local-only posture or update story. |

## 2. Identifier scheme

Every interactive element keeps the mockup `data-testid`, and every Swift view gets an
accessibility identifier derived from it:

```text
id    = <screen>.<testid>          # frozen control id
a11y  = anton-cu.<id>              # Swift accessibility identifier
```

`<screen>` is the route slug without its numeric prefix. For example, route
`01-panel-dashboard` yields screen token `panel-dashboard`, so `open-settings` becomes:

```text
id    panel-dashboard.open-settings
a11y  anton-cu.panel-dashboard.open-settings
```

Rules:

- Identifiers are ASCII, lowercase, hyphen-separated, and locale-independent. Never translate or
  rewrite them for display.
- A screen-root control whose test id equals the screen token therefore repeats it, e.g.
  `anton-cu.panel-dashboard.panel-dashboard`. This is intentional and stable.
- The same test id may appear on two screens (`permission-accessibility` on `02` and `09`);
  screen-scoping makes the full ids distinct.
- No runtime suffixes, indexes, or state names are appended. State is carried by the control's
  value, not by a new identifier.
- Container/status controls are still addressable; their "action" is display-only.
- The generated JSON carries schema `"version": 1`; it changes only when the Swift shell must
  migrate to a different registry shape.

## 3. Screen inventory

| # | Route | Title | Purpose | Key states | Origin |
|---|---|---|---|---|---|
| 01 | `#/01-panel-dashboard` | Menu-bar panel | The dashboard the menu-bar item opens (panel title `Anton-CU`): computer apps, browser connection, the `Use Safari MCP` toggle with per-agent status, local agents, permissions, update status. | computer apps on/off; browser connection not set up/connected; Safari MCP off/on (off writes nothing; on lists Claude Code, Codex, Gemini and Kimi Code) and per-agent absent/equivalent/conflict; four agents enabled/installed; permissions required/granted; Safari automation not verified/checking/disabled/enabled/unknown; Restart-Safari dialog open/closed (Later / Check Again / Open Safari); update status | Evidence-backed (structure) |
| 02 | `#/02-computer-apps` | Computer apps | Desktop-access toggle, safety warning, TCC permission rows, Full Disk Access row, and the capability list. | desktop access on/off; Accessibility granted/missing; Screen Recording granted/missing; Input Monitoring not required; Full Disk Access granted/missing | Evidence-backed |
| 03 | `#/03-permissions-onboarding` | Permissions onboarding | The floating onboarding card and its System Settings guide: Accessibility, Screen Recording, Full Disk Access (guide only), drag-the-app, Finish & apply. | card open/closed; step idle → checked → applied; guide switch off/on while polling | Evidence-backed |
| 04 | `#/04-browser-bridge` | Browser bridge | Presentation-only connection states, pinning copy, and a display-only Safari setup card (four steps) pointing at Apple's Safari MCP server. The bridge is excluded (RD-10): there is no extension install, verification, loopback service, WebSocket or network call. | Not installed / Verifying / Connected / Failed (observed states); Chrome/Edge pick; Safari setup card (display-only, four steps); pinned/unpinned | Evidence-backed (structure); bridge excluded by RD-10 |
| 05 | `#/05-agent-connections` | Agent connections | Detected local agents, copy-only connect switches, the restart hint, the copyable MCP stdio setup and the Kimi Code config block. | Detected / None; per-agent enabled/installed (no detecting/failed); copy success/error | Evidence-backed (structure) |
| 06 | `#/06-recording-hud` | Recording HUD | The opt-in recording pill: elapsed timer, stop, discard with confirmation, and the local-only consent note. | recording (timer running); discard confirmation open/closed | Evidence-backed |
| 07 | `#/07-operation-preview` | Operation preview | The floating live preview of the agent's target, with waiting/live/unavailable states and local-only framing. | Waiting / Live / Unavailable; paused secondary preview | Evidence-backed (structure) |
| 08 | `#/08-settings-updates` | Settings & updates | General settings, user-initiated GitHub Release updates, privacy status, and About. Panel heading: "Settings & About". | launch at login on/off; update checking/available/verifying/applying/failed/up to date | **Proposal** |
| 09 | `#/09-security-local-only` | Security & privacy | Read-only local-only posture: no telemetry, no cloud, loopback-only listeners, permissions, bridge authentication, threat-model summary. | granted/not-required permission rows; all posture rows read-only | **Proposal** |

Nine screens, **101 registered controls** in total. Screens `03`, `06`, and `07` are floating
surfaces, not entries in the panel's route stack. Screens `08` and `09` are additions; the original
UI has no established settings route or security view (`mockups/README.md`).

## 4. Controls per screen

The tables below are exactly the ordered `testIds` from `registry.ts`; the generated JSON is the
machine-readable form. Controls marked display-only are still snapshot-asserted.

### 4.1 `01-panel-dashboard` — Menu-bar panel

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Panel surface | `panel-dashboard` | `anton-cu.panel-dashboard.panel-dashboard` | Panel root; hosts the dashboard rows. No action. |
| Local-only line | `security-line` | `anton-cu.panel-dashboard.security-line` | Displays "Local only — nothing leaves this Mac." Read-only. |
| Computer apps switch | `toggle-computer-apps` | `anton-cu.panel-dashboard.toggle-computer-apps` | Enables/disables operating apps on this Mac; badge shows On/Off. |
| Browser bridge switch | `toggle-browser-connection` | `anton-cu.panel-dashboard.toggle-browser-connection` | Display-only (bridge excluded, RD-10); badge shows Connected/Not set up. No connection is started. |
| Use Safari MCP switch | `toggle-safari-mcp` | `anton-cu.panel-dashboard.toggle-safari-mcp` | Off by default. On → `mcp.safari.set` writes a `safari-mcp` stdio entry (`/usr/bin/safaridriver --mcp`) into the user-scope config of detected agents via the per-agent adapters (RD-15) **and** `mcp.safari.enable` performs the Safari automation write (RD-16); on conflict, shows a diff and refuses; never overwrites a user entry. When Safari is running, the Restart-Safari dialog follows the write. |
| Safari MCP status | `safari-mcp-status` | `anton-cu.panel-dashboard.safari-mcp-status` | Read-only status line. Off: "no agent configuration is written." On: the configured agents plus the Safari hint (Settings ▸ Developer ▸ Allow remote automation and external agents; older builds say "Allow remote automation"). |
| Safari automation status | `safari-automation-status` | `anton-cu.panel-dashboard.safari-automation-status` | `Safari automation: <badge>` — `Not verified` (default), `Checking…`, `Disabled`, `Enabled` or `Unknown`. Separate from `toggle-safari-mcp`: an off toggle means "no agent config written", not "automation disabled". The hint is `~/Library/WebDriver/com.apple.Safari.plist` `AllowRemoteAutomation` (writing it, then quitting and reopening Safari, enables the setting); a missing plist or `false` hint, a timeout (a running Safari can time out after ~30 s → `Unknown`, never `Disabled`) or a failed handshake is never shown as "off". |
| Check Safari automation | `check-safari-automation` | `anton-cu.panel-dashboard.check-safari-automation` | User-initiated only → `mcp.safari.check`: spawn `/usr/bin/safaridriver -p 0`, poll `GET /status`, probe `POST /session` and report `Disabled` / `Enabled` / `Unknown`; disabled while `Checking…`. Checking may briefly open Safari and a Safari automation window when automation is enabled; the control never runs `safaridriver --enable`. |
| Claude Code switch | `toggle-agent-claude` | `anton-cu.panel-dashboard.toggle-agent-claude` | Copy-only (Q12; the `Use Safari MCP` toggle is the only writer, RD-15): shows the agent row and reveals the restart hint; never writes a connection state or third-party config. |
| Codex switch | `toggle-agent-codex` | `anton-cu.panel-dashboard.toggle-agent-codex` | Copy-only (Q12; the `Use Safari MCP` toggle is the only writer, RD-15): shows the agent row and reveals the restart hint; never writes a connection state or third-party config. |
| Gemini switch | `toggle-agent-gemini` | `anton-cu.panel-dashboard.toggle-agent-gemini` | Copy-only (Q12; the `Use Safari MCP` toggle is the only writer, RD-15): shows the agent row and reveals the restart hint; never writes a connection state or third-party config. |
| Kimi Code switch | `toggle-agent-kimi` | `anton-cu.panel-dashboard.toggle-agent-kimi` | Copy-only (Q12; the `Use Safari MCP` toggle is the only writer, RD-15): shows the Kimi Code row and its "start a new session" hint; never writes a connection state or third-party config. |
| Restart-Safari dialog | `restart-safari-dialog` | `anton-cu.panel-dashboard.restart-safari-dialog` | Modal surface (`role="dialog"`, `aria-modal`), shown after a Safari write while Safari is running. States the change applies on the next Safari launch and names Safari ▸ Quit Safari (⌘Q). Anton-CU does not quit Safari for the user (that needs the Automation grant). Read-only copy. |
| Dismiss restart | `dismiss-restart-safari` | `anton-cu.panel-dashboard.dismiss-restart-safari` | "Later": closes the dialog and leaves the one-line note; the pending flag survives a panel reopen. |
| Check Safari restart | `check-safari-restart` | `anton-cu.panel-dashboard.check-safari-restart` | "Check Again": re-reads `NSRunningApplication.launchDate` only. It never probes; after a detected restart the line says to use Check status. |
| Open Safari | `open-safari` | `anton-cu.panel-dashboard.open-safari` | Activates Safari through LaunchServices so the user can quit it with ⌘Q. No grant, no automation session. |
| Grant permissions | `grant-permissions` | `anton-cu.panel-dashboard.grant-permissions` | Opens the permissions onboarding card and the System Settings guide (flow 5.2). |
| Settings | `open-settings` | `anton-cu.panel-dashboard.open-settings` | Pushes the Settings & updates route (`08`). |
| Check for updates | `check-updates` | `anton-cu.panel-dashboard.check-updates` | Starts a user-initiated update check; reports state in the footer. |

The panel heading is **`Anton-CU`** (mirrors the mockup). The `Use Safari MCP` toggle writes the
`safari-mcp` stdio entry (`/usr/bin/safaridriver --mcp`) through the per-agent adapters and performs
the Safari automation write through `mcp.safari.enable`; it never overwrites a user entry, never runs
`safaridriver --enable`, and never wraps, proxies or bundles Apple's Safari MCP server (RD-15, RD-16).
The automation write needs Full Disk Access: without it the toggle reports `Needs Full Disk Access` and
`webdriver_plist_denied` rather than a half-write (R-77). The `Safari automation` line is a status, not
a toggle: it starts at `Not verified`, and `Check status` is the only trigger for the probe (a
user-initiated `POST /session`). A missing plist, a `false` value, a timeout or a failed handshake
renders `Not verified` or `Unknown`, never "Disabled"/"off"; a timeout is `Unknown` even though a
running Safari can accept the request and stall for ~30 s. The side-effect warning under the line reads
"Checking opens a brief Safari automation window when it is enabled." When Safari is running after a
write, the Restart-Safari dialog replaces the probe until the user restarts Safari (`R-120`, `R-121`).

### 4.2 `02-computer-apps` — Computer apps

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Desktop access switch | `toggle-desktop-access` | `anton-cu.computer-apps.toggle-desktop-access` | Allows agents to observe and act. Off blocks new requests; an in-progress operation finishes safely. |
| Accessibility row | `permission-accessibility` | `anton-cu.computer-apps.permission-accessibility` | Displays Accessibility grant state (Granted/Missing). Read-only. |
| Open Accessibility Settings | `open-accessibility-settings` | `anton-cu.computer-apps.open-accessibility-settings` | Opens the Accessibility pane in System Settings. Never grants TCC programmatically. |
| Open Screen Recording Settings | `open-screen-recording-settings` | `anton-cu.computer-apps.open-screen-recording-settings` | Opens the Screen Recording pane in System Settings; relaunch may be required. |
| Input Monitoring row | `permission-input-monitoring` | `anton-cu.computer-apps.permission-input-monitoring` | Displays advisory state; not required by the core tool path. Read-only. |
| Full Disk Access row | `permission-full-disk-access` | `anton-cu.computer-apps.permission-full-disk-access` | Displays Full Disk Access state (`Granted` / `Needs action`), the grant the Safari write needs. Probed with `open(O_RDONLY\|O_DIRECTORY\|O_CLOEXEC)` on `~/Library/WebDriver`; `stat` is never the probe. Read-only. |
| Open Full Disk Access Settings | `open-full-disk-access-settings` | `anton-cu.computer-apps.open-full-disk-access-settings` | Opens System Settings ▸ Privacy & Security ▸ Full Disk Access (`x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`). There is no prompt API; the user adds the app and authenticates. Never grants TCC programmatically, never uses `sudo`. |
| Check for updates | `check-updates` | `anton-cu.computer-apps.check-updates` | Starts a user-initiated update check from the footer. |

### 4.3 `03-permissions-onboarding` — Permissions onboarding

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Onboarding card | `onboarding-card` | `anton-cu.permissions-onboarding.onboarding-card` | Floating card surface docked beside System Settings. Not a route. |
| System Settings guide | `onboarding-guide` | `anton-cu.permissions-onboarding.onboarding-guide` | Shows the exact System Settings pane and the drag-the-app hint. Display-only. |
| Close | `close-onboarding` | `anton-cu.permissions-onboarding.close-onboarding` | Dismisses the card; permission state is unchanged. |
| I've turned it on | `permissions-turned-on` | `anton-cu.permissions-onboarding.permissions-turned-on` | Step 1: confirms the user's action and re-polls Accessibility; advances to the checked state. |
| Finish & apply | `permissions-finish` | `anton-cu.permissions-onboarding.permissions-finish` | Step 2: re-checks both permissions, applies the result, and completes onboarding. |
| Accessibility switch (guide) | `settings-accessibility-toggle` | `anton-cu.permissions-onboarding.settings-accessibility-toggle` | Mirrors the TCC switch in the guide. In the product the user changes it in System Settings; Anton-cu only observes/polls and never writes TCC. |
| Full Disk Access row | `onboarding-permission-full-disk-access` | `anton-cu.permissions-onboarding.onboarding-permission-full-disk-access` | Third permission row, marked optional: only needed to turn Safari automation on. Guide-only — Full Disk Access cannot be prompted, so the card names the pane and does not poll it. |

### 4.4 `04-browser-bridge` — Browser bridge

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Browser bridge panel | `browser-bridge` | `anton-cu.browser-bridge.browser-bridge` | Route root. No action. |
| State: Not installed | `bridge-state-not-installed` | `anton-cu.browser-bridge.bridge-state-not-installed` | Observed state, display-only; no install options exist in this port. |
| State: Verifying | `bridge-state-verifying` | `anton-cu.browser-bridge.bridge-state-verifying` | Observed state, display-only; this port performs no download, verification or load. |
| State: Connected | `bridge-state-connected` | `anton-cu.browser-bridge.bridge-state-connected` | Observed state, display-only; no extension or local service exists in this port. |
| State: Failed | `bridge-state-failed` | `anton-cu.browser-bridge.bridge-state-failed` | Observed state, display-only; there is no retry path in this port. |
| Choose Chrome | `choose-chrome` | `anton-cu.browser-bridge.choose-chrome` | Display-only browser pick; the bridge is excluded (RD-10), so no target is used. |
| Choose Edge | `choose-edge` | `anton-cu.browser-bridge.choose-edge` | Display-only browser pick; the bridge is excluded (RD-10), so no target is used. |
| Install from GitHub Releases | `install-extension` | `anton-cu.browser-bridge.install-extension` | Disabled in this port (bridge excluded, RD-10); display-only. No install action is implemented. |
| Safari setup card | `safari-support` | `anton-cu.browser-bridge.safari-support` | Safari setup card — display-only pointer to Apple's Safari MCP server. |
| Safari setup steps | `safari-setup-steps` | `anton-cu.browser-bridge.safari-setup-steps` | The four enablement steps: show features for web developers; **Allow remote automation and external agents**; point the MCP client at `/usr/bin/safaridriver --mcp`; quit Safari fully (Cmd+Q) and reopen it once after enabling. Display-only. |
| Copy Safari setup | `copy-safari-setup` | `anton-cu.browser-bridge.copy-safari-setup` | Copies the steps + `/usr/bin/safaridriver --mcp`. |
| Continue verification | `continue-verification` | `anton-cu.browser-bridge.continue-verification` | Disabled in this port (bridge excluded, RD-10); display-only. No verification poll exists. |
| Pin to toolbar | `pin-extension` | `anton-cu.browser-bridge.pin-extension` | Display-only; no extension exists to pin (bridge excluded, RD-10). |
| Reinstall | `reinstall-extension` | `anton-cu.browser-bridge.reinstall-extension` | Disabled in this port (bridge excluded, RD-10); display-only. No install path exists to restart. |
| Retry | `retry-connection` | `anton-cu.browser-bridge.retry-connection` | Display-only; there is no connection to retry (bridge excluded, RD-10). |
| Open advanced settings | `open-advanced-settings` | `anton-cu.browser-bridge.open-advanced-settings` | Reveals/scrolls to the Advanced section; local UI only. |
| Local service address | `local-service-address` | `anton-cu.browser-bridge.local-service-address` | Disabled in this port (bridge excluded, RD-10); display-only. No address is shown and no listener exists. |

Controls that would install, verify, connect, pin or pick a browser are disabled and display-only: the bridge is excluded (RD-10), so none performs an install, verification, listener or network action. The identifiers stay frozen so a future bridge can reuse them.

The Safari setup card (`safari-support`) is display-only and informational: it is **not** a third browser-install tile and it installs nothing. It is a pointer to Apple's Safari MCP server (`safaridriver --mcp`, Safari 27+), and its four steps include quitting and reopening Safari once after enabling (`docs/runbooks/safari-automation.md`). Anton-cu does **not** wrap, proxy, bundle, or re-expose that server; only the copy control (`copy-safari-setup`) touches the clipboard.

### 4.5 `05-agent-connections` — Agent connections

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Agent connections panel | `agent-connections` | `anton-cu.agent-connections.agent-connections` | Route root. No action. |
| State: Detected | `agents-detected` | `anton-cu.agent-connections.agents-detected` | Shows the detected-agent list. Observed state. |
| State: None | `agents-none` | `anton-cu.agent-connections.agents-none` | Shows the empty state and Rescan. Observed state. |
| Claude Code row | `agent-claude` | `anton-cu.agent-connections.agent-claude` | Row container for Claude Code status and switch. Display/container. |
| Codex row | `agent-codex` | `anton-cu.agent-connections.agent-codex` | Row container for Codex status and switch. Display/container. |
| Gemini row | `agent-gemini` | `anton-cu.agent-connections.agent-gemini` | Row container for Gemini status and switch. Display/container. |
| Kimi Code row | `agent-kimi` | `anton-cu.agent-connections.agent-kimi` | Row container for Kimi Code status and switch. Detection: `$KIMI_CODE_HOME` (or `~/.kimi-code`) with `bin/kimi`, or `kimi` on `PATH`; `/Applications/Kimi.app` is not a signal. Display/container. |
| Other agent row | `agent-other` | `anton-cu.agent-connections.agent-other` | Points any other MCP client at the setup block. Display/container. |
| Claude Code switch | `toggle-agent-claude` | `anton-cu.agent-connections.toggle-agent-claude` | Copy-only (Q12; amended by RD-15 — the Dashboard `Use Safari MCP` toggle is the only writer): reveals the MCP setup block and restart hint; never writes third-party configuration or a connection state. |
| Codex switch | `toggle-agent-codex` | `anton-cu.agent-connections.toggle-agent-codex` | Copy-only (Q12; amended by RD-15 — the Dashboard `Use Safari MCP` toggle is the only writer): reveals the MCP setup block and restart hint; never writes third-party configuration or a connection state. |
| Gemini switch | `toggle-agent-gemini` | `anton-cu.agent-connections.toggle-agent-gemini` | Copy-only (Q12; amended by RD-15 — the Dashboard `Use Safari MCP` toggle is the only writer): reveals the MCP setup block and restart hint; never writes third-party configuration or a connection state. |
| Kimi Code switch | `toggle-agent-kimi` | `anton-cu.agent-connections.toggle-agent-kimi` | Copy-only (Q12; amended by RD-15 — the Dashboard `Use Safari MCP` toggle is the only writer): reveals the MCP setup block, the Kimi config block and the "start a new session" hint; never writes third-party configuration or a connection state. |
| Rescan | `rescan-agents` | `anton-cu.agent-connections.rescan-agents` | Re-detects local agents and returns to the detected state. |
| Copy command | `copy-mcp-command` | `anton-cu.agent-connections.copy-mcp-command` | Copies the MCP stdio command; success and clipboard-error states. |
| Copy JSON | `copy-mcp-json` | `anton-cu.agent-connections.copy-mcp-json` | Copies the MCP JSON config; success and clipboard-error states. |

Agent state is exactly `Detected` / `None`, with per-agent `enabled` / `installed` flags; `detecting` and `failed` are not states. Four agents are listed: Claude Code, Codex, Gemini and Kimi Code. The per-agent switches are copy-only; the Dashboard `Use Safari MCP` toggle is the only writer of third-party agent config (Q12, amended by RD-15).

### 4.6 `06-recording-hud` — Recording HUD

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Recording HUD | `recording-hud` | `anton-cu.recording-hud.recording-hud` | Floating pill surface. Appears only while recording. |
| Drag handle | `hud-grip` | `anton-cu.recording-hud.hud-grip` | Repositions the HUD; position is local UI state. |
| Timer | `recording-timer` | `anton-cu.recording-hud.recording-timer` | Displays elapsed time as `mm:ss`. Display-only. |
| Stop | `stop-recording` | `anton-cu.recording-hud.stop-recording` | Stops and finalises the local recording session. |
| Discard | `discard-recording` | `anton-cu.recording-hud.discard-recording` | Opens the discard confirmation. |
| Keep recording | `cancel-discard` | `anton-cu.recording-hud.cancel-discard` | Closes the confirmation and keeps the recording. |
| Discard recording | `confirm-discard` | `anton-cu.recording-hud.confirm-discard` | Deletes the recording irreversibly and closes the confirmation. |

There is **no start control** in the frozen registry. Recording starts from an explicit user action
or a consented MCP request, and the HUD is a consequence (flow 5.3). Do not invent a
`start-recording` id in the Swift shell.

### 4.7 `07-operation-preview` — Operation preview

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Preview window | `preview-window` | `anton-cu.operation-preview.preview-window` | Floating preview surface; top-right stack, capped, draggable. |
| Close preview | `preview-close` | `anton-cu.operation-preview.preview-close` | Dismisses the preview window. |
| State: Waiting | `preview-state-waiting` | `anton-cu.operation-preview.preview-state-waiting` | Shows "Waiting for live frames…". Observed state. |
| State: Live | `preview-state-live` | `anton-cu.operation-preview.preview-state-live` | Renders live frames. Observed state. |
| State: Unavailable | `preview-state-unavailable` | `anton-cu.operation-preview.preview-state-unavailable` | Shows "Preview unavailable" and Retry. Observed state. |
| Retry | `preview-retry` | `anton-cu.operation-preview.preview-retry` | Requests frames again from the unavailable state. |
| Retry paused preview | `preview-retry-paused` | `anton-cu.operation-preview.preview-retry-paused` | Retries the paused secondary preview. |

### 4.8 `08-settings-updates` — Settings & updates

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Settings panel | `settings-updates` | `anton-cu.settings-updates.settings-updates` | Route root (panel heading "Settings & About"). No action. |
| Launch at login | `toggle-launch-at-login` | `anton-cu.settings-updates.toggle-launch-at-login` | Reads and writes the launch-at-login setting through the service `settings.get` / `settings.set` admin ops (RD-4A); never a direct shell state write. |
| Choose menu-bar icon | `choose-menu-bar-icon` | `anton-cu.settings-updates.choose-menu-bar-icon` | Selects the status-item icon and persists it through the service `settings.get` / `settings.set` admin ops (RD-4A); never a direct shell state write. |
| Check for updates | `settings-check-updates` | `anton-cu.settings-updates.settings-check-updates` | Starts the user-initiated update check. There is no background poll. |
| Update state | `update-state` | `anton-cu.settings-updates.update-state` | Displays checking / available / verifying / applying / failed / up to date. Display-only. |
| Telemetry row | `privacy-telemetry` | `anton-cu.settings-updates.privacy-telemetry` | Displays "None, by design". Read-only. |
| Cloud services row | `privacy-cloud` | `anton-cu.settings-updates.privacy-cloud` | Displays "None". Read-only. |
| Network listeners row | `privacy-loopback` | `anton-cu.settings-updates.privacy-loopback` | Displays "Loopback only". Read-only. |

### 4.9 `09-security-local-only` — Security & privacy

| Control | `data-testid` | Swift accessibility identifier | Action |
|---|---|---|---|
| Security panel | `security-local-only` | `anton-cu.security-local-only.security-local-only` | Read-only route root. No action. |
| No telemetry | `security-row-telemetry` | `anton-cu.security-local-only.security-row-telemetry` | Posture row. Read-only. |
| No cloud services | `security-row-cloud` | `anton-cu.security-local-only.security-row-cloud` | Posture row. Read-only. |
| Loopback only | `security-row-loopback` | `anton-cu.security-local-only.security-row-loopback` | Posture row. Read-only. |
| No remote clients | `security-row-remote` | `anton-cu.security-local-only.security-row-remote` | Posture row. Read-only. |
| Recording is opt-in | `security-row-recording` | `anton-cu.security-local-only.security-row-recording` | Posture row. Read-only. |
| Accessibility permission | `permission-accessibility` | `anton-cu.security-local-only.permission-accessibility` | Displays grant state. Read-only. |
| Screen Recording permission | `permission-screen-recording` | `anton-cu.security-local-only.permission-screen-recording` | Displays grant state. Read-only. |
| Input Monitoring permission | `permission-input-monitoring` | `anton-cu.security-local-only.permission-input-monitoring` | Displays advisory state. Read-only. |
| Bridge loopback | `bridge-loopback` | `anton-cu.security-local-only.bridge-loopback` | Posture row: no wildcard bind, no LAN mode. Read-only. |
| Bridge token | `bridge-token` | `anton-cu.security-local-only.bridge-token` | Posture row: per-install token, `0600`, required for every request. Read-only. |
| Bridge no cloud | `bridge-cloud` | `anton-cu.security-local-only.bridge-cloud` | Posture row: no cloud side panel. Read-only. |

## 5. Flows

### 5.1 Panel-as-menu open

The app is an `LSUIElement` accessory: no Dock icon, one menu-bar status item. **Clicking the status
item opens the control panel; there is no separate dropdown menu** (§4.4). The panel *is* the menu.

1. The user clicks the status item. The host opens the panel anchored under it on the dashboard
   route (`01-panel-dashboard`). The route is not pushed; it is the panel root.
2. The daemon may also open the panel, or jump to the browser-use page, through a local
   notification; a tool call may request the same. This uses the same panel and routes.
3. Navigation from the dashboard is explicit:
   - `open-settings` pushes `08-settings-updates`.
   - `grant-permissions` opens the floating onboarding surface (`03`).
   - The Computer apps and Browser bridge routes are pushed beneath the dashboard. The registry
     has no dedicated control that opens either route from the dashboard, so the shell must define
     the row activation and keep the existing test ids for the rows' switches; that entry control
     is a gap recorded in §6.
4. Sub-routes render the shared back affordance (`panel-back` in the mockups). It is shared chrome,
   not a per-screen frozen control; the shell may use one implementation for every pushed route.
5. Dismissing the panel (clicking the status item again or losing key) is host behavior. No panel
   open/close control is frozen; the status item is outside the registry.
6. Snapshot assertion: `anton-cu.panel-dashboard.panel-dashboard` exists, and the first focusable
   control is reachable. The HUD (`06`) and preview (`07`) are separate floating surfaces and are
   not part of this route stack.

### 5.2 Permissions onboarding

Entry points: `grant-permissions` on the dashboard, or the first-run path (whether onboarding opens
automatically is a design decision, not recovered evidence).

1. Anton-cu opens the exact System Settings pane. The guide surface (`onboarding-guide`) shows the
   pane, the accessible explanation, and the drag-the-app hint.
2. The card (`onboarding-card`) docks beside the Settings window. It is floating, not a route.
3. The card reports the two promptable TCC permissions — Accessibility and Screen Recording — and
   says that turning Screen Recording on may require relaunching Anton-cu. A third row,
   `onboarding-permission-full-disk-access`, is optional and guide-only: Full Disk Access cannot be
   prompted, so the card names System Settings ▸ Privacy & Security ▸ Full Disk Access and does not
   poll it.
4. The user changes the switch in System Settings. `settings-accessibility-toggle` mirrors that
   state; Anton-cu polls (about every 0.5 s, with a roughly 240 s timeout) and reports the current
   values on timeout rather than raising an error. It never writes TCC.
5. Step 1 `permissions-turned-on` advances to the checked state (`idle → checked`).
6. Step 2 `permissions-finish` applies the result and completes onboarding
   (`checked → applied`). Success copy names what is now possible.
7. `close-onboarding` dismisses the card without changing permissions. A missing permission is
   named in the dashboard/computer-apps rows; it is not a crash.
8. Desktop access is separate: the `02-computer-apps` toggle stored in `desktop-access.json`.
   Turning it off blocks new desktop requests but lets an in-progress operation finish safely.

### 5.3 Recording HUD start, stop, discard

1. **Start.** Recording is opt-in. It starts from an explicit user action or a consented MCP
   recording request. Consent covers keystrokes, clicks, window content, and supported page
   content; filters exclude apps, blocked sites, and private windows. There is no start control in
   the HUD registry (see §4.6).
2. **Active.** The floating HUD (`recording-hud`) appears with the elapsed timer
   (`recording-timer`), the drag handle (`hud-grip`), Stop, and Discard. A 30-minute limit applies;
   everything stays local.
3. **Stop.** `stop-recording` finalises the session and removes the HUD. A live recording blocks
   update apply; the app says so instead of forcing the update.
4. **Discard.** `discard-recording` opens the confirmation. `cancel-discard` (Keep recording)
   returns to the active HUD; `confirm-discard` deletes the recording irreversibly.
5. If the app quits or rolls back mid-session, the session is marked interrupted, not complete
   (`DESIGN.md` §9.3). No upload path exists.

### 5.4 Operation preview waiting, live, unavailable

The preview is a separate floating window in the top-right stack, capped and draggable. Frames are
local and memory-only.

1. **Waiting.** `preview-state-waiting` shows "Waiting for live frames…". The window
   (`preview-window`) and its close control (`preview-close`) are already present.
2. **Live.** `preview-state-live` renders frames for the agent's target. `preview-close` dismisses
   the preview; the tool call continues under the agent's control.
3. **Unavailable.** `preview-state-unavailable` shows the failure and `preview-retry`. Retry
   requests frames again and returns the view to Waiting or Live.
4. **Paused secondary preview.** The mockup shows a second, paused preview with
   `preview-retry-paused`. Its container (`preview-paused`) is not in the frozen registry; only the
   retry control is. The shell may reuse the preview window's identifiers for the container.
5. State transitions are driven by the frame pipeline, not chosen by the user. The mockup's
   Waiting/Live/Unavailable segments are demonstration controls; in the product they are state
   views carrying these identifiers.

### 5.5 Settings and security

**Settings & updates (`08`).**

1. `open-settings` on the dashboard pushes `08-settings-updates`.
2. General: `toggle-launch-at-login` controls starting at sign-in and `choose-menu-bar-icon` selects
   the status-item icon; both read and persist through the service `settings.get` / `settings.set`
   admin ops (RD-4A), never a direct shell state write.
3. Updates are always user-initiated: `settings-check-updates` starts the check;
   `update-state` reports checking / available / verifying / applying / failed / up to date.
   Download and verification check `SHA256SUMS` and the release signature; a mismatch aborts.
4. Apply stops the service, keeps a backup and recovery journal, restarts the launch agent, and
   rolls back on failure. A recording or an in-progress operation blocks apply until it finishes.
   The app never polls in the background and never performs an unattended upgrade.
5. Privacy rows (`privacy-telemetry`, `privacy-cloud`, `privacy-loopback`) and About/provenance
   are read-only.

**Security & privacy (`09`).**

1. The route is a read-only posture view: no telemetry, no cloud services, loopback-only
   listeners, no remote clients, opt-in recording, TCC state, and bridge authentication
   (`security-row-*`, `permission-*`, `bridge-*`).
2. It is a **Proposal** screen. The registry contains no control that navigates to it, so the shell
   must not fabricate one silently: decide and register an entry point (for example from Settings)
   with its own frozen id before implementing the route. Until then it is reachable only from the
   snapshot suite or programmatically. This is a contract gap (§6).
3. No row on this screen mutates state. Grant actions stay on `02-computer-apps` and `03`.

## 6. Contract gaps observed in the mockups

These `data-testid` values exist in the mockup markup but are **not registered for the screen
shown, or not registered at all** in `registry.ts`, so they are not part of the frozen contract.
They are recorded so the gap is visible; do not add them to the JSON by hand. Either promote them
in `registry.ts` (then regenerate) or remove them from the mockup markup in a separate mockup
change.

| Screen | Observed `data-testid` | Where | Note |
|---|---|---|---|
| 01 | `open-agent-connections` | `01-panel-dashboard.tsx` | "Set up" link to the agent connections route. No frozen navigation id exists for this entry. |
| 01 | `agent-claude`, `agent-codex`, `agent-gemini`, `agent-kimi` | `01-panel-dashboard.tsx` | The agent row containers are rendered but only the switches are registered. Pre-existing for Claude/Codex/Gemini; `agent-kimi` follows the same pattern. Screen `05` registers both. |
| 02 | `permission-screen-recording` | `02-computer-apps.tsx` | The row is rendered but not registered; only its "Open Settings" button is. |
| 02 | `security-line` | `02-computer-apps.tsx` | Shared component id; registered only on `01`. |
| 03 | `onboarding-permission-accessibility` | `03-permissions-onboarding.tsx` | Onboarding permission rows are unregistered. |
| 03 | `onboarding-permission-screen-recording` | `03-permissions-onboarding.tsx` | Same. |
| 04 | `check-updates-browser` | `04-browser-bridge.tsx` | Footer update button uses a different id from the registered `check-updates`. |
| 04 | `security-line` | `04-browser-bridge.tsx` | Shared component id; not registered on this screen. |
| 05 | `check-updates-agents` | `05-agent-connections.tsx` | Footer update button uses a different id from the registered `check-updates`. |
| 07 | `preview-paused` | `07-operation-preview.tsx` | Container for the paused secondary preview; only its retry control is registered. |
| 08 | `provenance-row` | `08-settings-updates.tsx` | About/provenance row is unregistered. |
| shared | `menu-bar`, `panel-back`, `security-line`, `panel` | `components/ui.tsx` | Shared chrome. `panel-back` is the route back affordance; `menu-bar` is gallery chrome. No per-screen control is frozen for them. |
| shared | `toggle-theme` | `App.tsx` | Gallery review-bar theme toggle; shared gallery chrome, not a per-screen control. |

Other route-entry gaps already called out above:

- **Computer apps (`02`)** — no registered control opens the route from the dashboard.
- **Security & privacy (`09`)** — no registered navigation control at all.
- **Panel open/close** — the menu-bar status item is outside the registry; the host owns it.
- **Recording start** — intentionally absent; start is an explicit action outside the HUD.

Resolve these before the Swift snapshot suite pins the shell: a snapshot may assert only controls
that exist in `docs/ui-control-registry.json`.

## 7. Change process

1. Change `mockups/src/screens/registry.ts` (ordered `screens`, `slug`, `title`, `testIds`).
2. Run `node scripts/gen-ui-registry.mjs --write`.
3. Review the JSON diff together with this document; update the per-screen tables and flows here.
4. Run `node scripts/gen-ui-registry.mjs --check` (CI step 11) and commit both files.
5. Adding a control is additive. Renaming or removing one is a contract break: call it out in the
   PR, update the snapshot suite, and bump `version` in the JSON if the Swift shell must migrate.
