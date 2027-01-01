# Anton-CU UI contract

**Status:** frozen. This document and [`ui-control-registry.json`](ui-control-registry.json) are the
presentation contract for the Swift shell. The single source of truth is
[`../mockups/src/screens/control-spec.json`](../mockups/src/screens/control-spec.json); the generated
[`ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md) is the ordered per-control table.

The spec, the JSON and the inventory are machine-checked:

```sh
node scripts/gen-ui-registry.mjs --check   # exit 1 on drift; also checks copy-key coverage
node scripts/gen-ui-registry.mjs --write   # regenerate the JSON and the inventory
```

Do not hand-edit `docs/ui-control-registry.json` or `docs/ui/UI-INVENTORY.md`. Change
`control-spec.json` and the mockup markup first, then regenerate. The prose in this document is not
parsed by the gate; treat a disagreement with the generated files as a bug here.

## 1. Scope and authority

- The nine screens are the port's only routes. Screens `01`–`07` are grounded in the
  reverse-engineering evidence; `08` and `09` are Anton-CU additions with no original equivalent
  (`origin: proposal` registry provenance; `mockups/README.md` "Screens" and "Evidence and gaps").
  They render no visible Proposal tag, banner or note.
- The mockups are design-review artifacts, not production code. Copy, layout, and the exact mockup
  interactions are illustrative; the ids, roles, states and copy keys in the generated inventory are
  binding.
- The design reference is [`ANTON-CU-DESIGN-AND-FLOW.md`](ANTON-CU-DESIGN-AND-FLOW.md) §4.4
  (menu-bar app and control panel) and §4.5 (permissions), with the security posture from §13 and
  the update path from §11.
- Route order, route ids, and the per-route control lists are frozen as generated. A control may be
  disabled or hidden at runtime, but it keeps its identifier.
- The nine route ids, their order and each route's height are frozen. The heights are measured, not
  chosen: [`ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md) is the size contract and
  `node scripts/measure-mockups.mjs --check` enforces it. The shell owns **presentation state only**
  — which route is showing, panel/HUD/preview position, expanded sections, busy flags — never a route
  id, its order or its height.

The app menu is host chrome, not part of this contract. **Settings…**, **Close Window** and
**Quit Anton-CU** are macOS menu items the shell installs for its window management; the app is
`LSUIElement`, so there is no Dock menu. They are not per-screen controls, carry no `data-testid` and
are not registered. If one of them needs a copy key, record it as a residual in
[`ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md) — do not invent a control for it. The dashboard
footer's registered Quit entry point (`panel-dashboard.quit`, §6) is a per-screen control, separate
from the app-menu **Quit Anton-CU**; the menu item itself stays host chrome.

### Evidence labels

| Label | Meaning |
|---|---|
| **Evidence-backed** | Route vocabulary and states are recovered from the original app's binary, assets, or Swift metadata. |
| **Evidence-backed (structure)** | The structure is recovered; individual labels/copy and the Anton-CU release-distribution details are design decisions. |
| **Proposal** | Anton-CU addition. Not present in the original UI; required by the design's visible local-only posture or update story. |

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

- Identifiers are ASCII, lowercase, hyphen-separated, and locale-independent. Never localise or
  rewrite them for display, and never use one as a copy key.
- A screen-root control whose test id equals the screen token therefore repeats it, e.g.
  `anton-cu.panel-dashboard.panel-dashboard`. This is intentional and stable.
- The same test id may appear on several screens (`permission-accessibility` on `02` and `09`,
  `security-line` on `01`/`02`/`04`, `check-updates` on four routes, `agent-*` on `01` and `05`);
  screen-scoping makes the full ids distinct.
- No runtime suffixes, indexes, or state names are appended. State is carried by the control's
  value, not by a new identifier.
- Container/status controls are still addressable; their "action" is display-only.
- The generated JSON carries schema `"version": 2`. A version bump is a Swift-shell migration note,
  not a routine change.

## 3. Screen inventory

| # | Route | Title | Purpose | Key states | Controls | Origin |
|---|---|---|---|---|---|---|
| 01 | `#/01-panel-dashboard` | Menu-bar panel | The dashboard the menu-bar item opens (panel title `Anton-CU`): computer apps, browser connection, the `Use Safari MCP` toggle with per-agent status and user-initiated automation check, the Safari setup dialog (three steps, Open Safari Settings, copy-only optional command), four local agents, the Restart-Safari dialog, permissions, update status, and the footer Quit button. | computer apps on/off; browser connection not set up/connected; Safari MCP off/on (off removes only entries Anton-CU wrote; on lists Claude Code, Codex, Gemini and Kimi Code) and per-agent absent/equivalent/conflict; Safari setup dialog open/closed; Safari automation not verified/checking/disabled/enabled/unknown; four agents enabled/installed; permissions required/granted; Restart-Safari dialog open/closed (Later / Check Again / Open Safari), opened locally by `safari-setup-done`; update status; Quit button idle | 35 | Evidence-backed (structure) |
| 02 | `#/02-computer-apps` | Computer apps | Desktop-access toggle, safety warning, TCC permission rows (Accessibility, Screen Recording, Input Monitoring), the Safari-automation note, and the capability list. Route root `computer-apps`. | desktop access on/off; Accessibility granted/missing; Screen Recording granted/missing; Input Monitoring not required | 9 | Evidence-backed |
| 03 | `#/03-permissions-onboarding` | Permissions onboarding | The first-run onboarding card (the separate first-run surface) and the single non-activating floating guide panel docked 16 pt to the left or right of System Settings within the visible frame (never below): Accessibility, Screen Recording, step indicator and live status, probe-first short-circuit when both permissions are granted, OS-variant app affordance (draggable app row below macOS 27.3; `+` → Choose App on macOS 27.3 and later; `UI-COPY-DECK.md` §5.3), 27.4 pane copy (System & App Protection Override, Screen & System Audio Recording), Finish & apply (relaunch). | card open/closed; step idle → checked → applied; guide panel visible/hidden; guide phase accessibility → screen recording → done; guide app row dragging; first-run auto-open (card only) once per install | 17 | Evidence-backed |
| 04 | `#/04-browser-bridge` | Browser bridge | Presentation-only connection states, pinning copy, and a display-only Safari setup card (five steps, Open Safari Settings, copy-only optional command) pointing at Apple's Safari MCP server. The bridge is excluded (RD-10): there is no extension install, verification, loopback service, WebSocket or network call. | Not installed / Verifying / Connected / Failed (observed states); Chrome/Edge pick; Safari setup card (display-only, five steps and optional copy-only command); pinned/unpinned | 22 | Evidence-backed (structure); bridge excluded by RD-10 |
| 05 | `#/05-agent-connections` | Agent connections | Detected local agents, copy-only Copy setup buttons, the restart hint, the copyable MCP stdio setup and the Kimi Code config block. | Detected / None; per-agent enabled/installed (no detecting/failed); copy success/error | 16 | Evidence-backed (structure) |
| 06 | `#/06-recording-hud` | Recording HUD | The opt-in recording pill: elapsed timer, stop, and discard with confirmation. | recording (timer running); discard confirmation open/closed | 7 | Evidence-backed |
| 07 | `#/07-operation-preview` | Operation preview | The floating live preview of the agent's target, with waiting/live/unavailable states, a paused secondary preview and local-only framing. | Waiting / Live / Unavailable; paused secondary preview | 8 | Evidence-backed (structure) |
| 08 | `#/08-settings-updates` | Settings & updates | General settings (the Anton mark is the fixed identity; no menu-bar icon chooser) including a conditional language picker, user-initiated GitHub Release updates, privacy status, About/provenance, and the Security entry. Panel heading: "Settings & About". No visible Proposal tag/note. | launch at login on/off; language picker visible only when more than one localization is available; update checking/available/verifying/applying/failed/up to date; security row present | 10 | Anton-CU addition (`origin: proposal` metadata) |
| 09 | `#/09-security-local-only` | Security & privacy | Read-only local-only posture: no telemetry, no cloud, loopback-only listeners, permissions, bridge authentication, threat-model summary. No visible Proposal tag/note. | granted/not-required permission rows; all posture rows read-only | 12 | Anton-CU addition (`origin: proposal` metadata) |

Nine screens, **136 registered controls** in total (120 at the 1.0 UI lock; RE12 `RT164` added
`panel-dashboard.quit` as the 121st on 2026-12-28; the permission guide added the nine `03` guide
controls on 2026-12-31, bringing `03` from 9 to 18; the zero-FDA Safari setup revision later on
2026-12-31 added eight controls on `01` (27 → 35), removed two on `02` (11 → 9), removed one on `03`
(18 → 17), added three on `04` (19 → 22) and removed one on `09` (13 → 12), for 137; the 2027-01-01
Anton identity revision removes `choose-menu-bar-icon` on `08` (11 → 10), for 136). Screens `03`,
`06`, and `07` are floating surfaces, not entries in the panel's route stack. Screens `08` and `09`
are Anton-CU additions (`origin: proposal` metadata; no visible Proposal tag or note); the original
UI has no established settings route or security view (`mockups/README.md`).

## 4. Controls per screen

The ordered per-control table is generated and must not be hand-edited:
[`ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md) is the generated inventory of all 136 controls in registry
order, with id, testid, accessibility identifier, role, kind, owner, origin, default, states,
visibility, enablement, action and copy key. The machine-readable form is
[`ui-control-registry.json`](ui-control-registry.json); regenerate both with
`node scripts/gen-ui-registry.mjs --write` and verify with `--check`.

| # | Route | Controls |
|---|---|---|
| 01 | `01-panel-dashboard` | 35 |
| 02 | `02-computer-apps` | 9 |
| 03 | `03-permissions-onboarding` | 17 |
| 04 | `04-browser-bridge` | 22 |
| 05 | `05-agent-connections` | 16 |
| 06 | `06-recording-hud` | 7 |
| 07 | `07-operation-preview` | 8 |
| 08 | `08-settings-updates` | 10 |
| 09 | `09-security-local-only` | 12 |
| | **Total** | **136** |

The hand-maintained per-screen tables that used to live here were removed: they drifted from the
registry (§4.9 was one row short and §4.1 was out of order). One generated list replaces them. The
schema is `version: 2`; per-control prose lives in the inventory, not in two places.

## 5. Flows

### 5.1 Panel-as-menu open

The app is an `LSUIElement` accessory: no Dock icon, one menu-bar status item. **Clicking the status
item opens the control panel; there is no separate dropdown menu.** The panel *is* the menu.

1. The user clicks the status item. The host opens the panel anchored under it on the dashboard
   route (`01-panel-dashboard`). The route is not pushed; it is the panel root.
2. A shell action may open the panel on a named route through the same window and stack. A
   service-initiated open is **not implemented** (`RE6-O6`): the protocol has no push channel, so
   there is no notification path to invent.
3. Navigation from the dashboard is explicit:
   - `open-computer-apps` pushes `02-computer-apps`.
   - `open-browser-bridge` pushes `04-browser-bridge`.
   - `open-agent-connections` pushes `05-agent-connections`.
   - `open-settings` pushes `08-settings-updates`.
   - `open-security` on `08` pushes `09-security-local-only`.
   - `grant-permissions` hides the main panel, opens the first unmet System Settings pane and shows
     the floating guide panel (`03`); closing the guide restores the remembered route and re-shows
     the main panel.
   The two dashboard rows keep their switches as independent hit targets; the trailing nav button is
   the route control.
4. Sub-routes render the shared back affordance (`chrome.panel-back`). It is shared chrome, not a
   per-screen frozen control; the shell may use one implementation for every pushed route.
5. Dismissing the panel (clicking the status item again or losing key) is host behavior. No panel
   open/close control is frozen; the status item is outside the registry. The dashboard footer
   carries the registered Quit button `quit` (control `panel-dashboard.quit`), which sends `host:quit`
   and terminates the app; it was additively the 121st control (RE12 `RT164`, 2026-12-28; see §6),
   then the nine permission-guide controls on `03` and the zero-FDA Safari setup revision brought
   it to 137, and the 2027-01-01 Anton identity revision brings it to 136 (§6).
6. Snapshot assertion: `anton-cu.panel-dashboard.panel-dashboard` exists, and the first focusable
   control is reachable. The HUD (`06`) and preview (`07`) are separate floating surfaces and are
   not part of this route stack.

### 5.2 Permissions onboarding

Two surfaces share route `03`:

- the **first-run card** (`onboarding-card`): the summary card with the two promptable TCC
  permissions (Accessibility and Screen Recording), the two-step buttons and its inline
  guide picture (`onboarding-guide` in the mockup and capture); and
- the **guide panel**, a separate non-activating floating `NSPanel` (`PermissionGuidePanel`) docked to
  System Settings: step indicator, phase hint, OS-variant app affordance, live status and the
  apply/relaunch action.

Entry points: `grant-permissions` on the dashboard, the card's `settings-accessibility-toggle`
action (Open Settings / Allow), or the first-run path. The first-run auto-open shows the **card
only**, **once per install**, after the first launch when a required permission is missing (decision
G-13, recorded in [`ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md)); it never opens System Settings
or the guide panel at launch. The completion flag is `onboarding.completed` in the shell's
`UserDefaults` and is written when the card is applied or dismissed. Manual entry stays
`grant-permissions`.

1. `grant-permissions` probes first and **short-circuits when both required permissions are already
   granted** (nothing opens — no panel, no System Settings pane). Otherwise it hides the main panel
   when it is visible, loads the guide with `permissions.guide{kind:"accessibility"}`, and opens the
   **first unmet** System Settings pane — Accessibility below macOS 27.3, System & App Protection
   Override on macOS 27.3 and later via the modern Privacy & Security extension deep link (spike 28)
   — or Screen Recording when Accessibility is already granted; then it shows the single floating
   guide panel (the onboarding card is the separate first-run surface and is not raised). The card's
   `settings-accessibility-toggle` action also starts the guide panel and opens the service-returned
   pane.
2. The guide panel is a non-activating floating window docked **16 pt to the left or right** of the
   System Settings window — whichever side has more room inside the visible frame — top-aligned with
   the window, clamped inside the visible frame (never below), with a centred fallback in the main
   screen's visible frame when System Settings is not on screen. The tracker matches the window
   whose owner process has `NSRunningApplication.bundleIdentifier == "com.apple.systempreferences"`
   and reads only `kCGWindowBounds`; it never reads `kCGWindowName` and requires no Accessibility or
   Screen Recording grant.
3. The guide panel renders the service-returned guide variant and pane: the step indicator
   (`guide-step-accessibility`, `guide-step-screen-recording`, `guide-step-done`), the phase hint
   (`guide-hint`) and status line (`guide-status`), the app affordance — `guide-app-drag` below
   macOS 27.3; `guide-app-choose` with `+` → **Choose App** on macOS 27.3 and later
   (`UI-COPY-DECK.md` §5.3) — and `permissions-apply` (Finish & apply) in the Screen Recording
   phase. The 27.4 copy names the panes **System & App Protection Override** and **Screen & System
   Audio Recording**. App-affordance and apply controls leave the surface in the Done phase.
4. While the guide panel is visible the shell refreshes the permission values every 0.5 s with the
   immediate probe `permissions.ensure{needs_ax:false, needs_screen:false}`; the
   service remains the probe authority and decides no grant. The refresh lives in
   `Permissions/PermissionGuideModel` and stops when the panel hides. When Accessibility flips to
   granted while the guide is user-started and visible, the shell opens the next required pane
   (Screen Recording) once, the step advances, and nothing else is opened. Opening the next pane
   during a user-started, visible guide transition is the recorded amendment to the runbook's
   no-transition-open rule.
5. When both required permissions are granted the guide shows Done and closes itself after a 1 s
   hold (design choice). `guide-close` closes the guide panel immediately; Done and `guide-close`
   both restore the remembered route and re-show the main panel when the guide hid it.
6. The Screen Recording Finish & apply action (`permissions-apply`) terminates and relaunches
   Anton-CU (`host:relaunch`) so the Screen Recording grant takes effect on the new instance.
7. The first-run card reports Accessibility and Screen Recording and notes that turning Screen
   Recording on may require relaunching Anton-CU; on macOS 27.3 and later the note adds the
   System & App Protection Override sentence. There is no Full Disk Access row: Safari automation
   needs no TCC permission and is enabled in Safari Settings (§5.6).
8. The user changes the switch in System Settings; Anton-CU never writes TCC. The card's two steps
   remain: `permissions-turned-on` advances `idle → checked`; `permissions-finish` applies the
   result (`checked → applied`) and completes onboarding. Success copy names what is now possible.
   `close-onboarding` dismisses the card without changing permissions and writes the completion
   flag. A missing permission is named in the dashboard/computer-apps rows; it is not a crash.
9. Guidance only: the user performs every grant. Anton-CU never prompts for a permission, never
   reads or writes `TCC.db`, never uses a private API or `sudo`, and never instructs the broad
   machine-wide override; on macOS 27.3 and later the copy directs the user to `+` → **Choose App**
   in System & App Protection Override.
10. Desktop access is separate: the `02-computer-apps` toggle stored in `desktop-access.json`.
    Turning it off blocks new desktop requests but lets an in-progress operation finish safely.

### 5.3 Recording HUD start, stop, discard

1. **Start.** Recording is opt-in and **host/MCP-only**: there is no start control in the panel or
   HUD. A consented MCP recording request or an explicit host action starts the session; consent
   covers keystrokes, clicks, window content, and supported page content; filters exclude apps,
   blocked sites, and private windows (`chrome.recording-start`).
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
local and memory-only. It refreshes at 1 Hz while visible and stops on hide (`R-93`; no callbacks).

1. **Waiting.** `preview-state-waiting` shows "Waiting for live frames…". The window
   (`preview-window`) and its close control (`preview-close`) are already present.
2. **Live.** `preview-state-live` renders frames for the agent's target. `preview-close` dismisses
   the preview; the tool call continues under the agent's control.
3. **Unavailable.** `preview-state-unavailable` shows the failure and `preview-retry`. Retry
   requests frames again and returns the view to Waiting or Live.
4. **Paused secondary preview.** The mockup shows a second, paused preview with
   `preview-retry-paused`; its container is registered as `preview-paused`. The shell must use that
   id and must not alias the live preview's identifiers.
5. State transitions are driven by the frame pipeline, not chosen by the user. The mockup's
   Waiting/Live/Unavailable segments are demonstration controls; in the product they are state
   views carrying these identifiers.

### 5.5 Settings and security

**Settings & updates (`08`).**

1. `open-settings` on the dashboard pushes `08-settings-updates`.
2. General: `toggle-launch-at-login` controls starting at sign-in and reads/persists through the
   service `settings.get` / `settings.set` admin ops (RD-4A), never a direct shell state write.
   There is no menu-bar icon chooser (`choose-menu-bar-icon` is removed; the Anton mark is the fixed
   identity and the wire `menu_bar_icon` field is retained server-side and ignored by the shell).
3. Updates are always user-initiated and three-press: `settings-check-updates` starts the check
   (`update.check`); `update-state` reports checking / available / verifying / applying / failed /
   up to date. Pressing Download (`update.prepare`) verifies `SHA256SUMS` and the release signature
   and stages the verified payload (`staged: true`); a mismatch aborts before any write. Pressing
   Apply runs the local `anton-cu update` helper.
4. Apply stops the service, keeps a backup and recovery journal, restarts the launch agent, and
   rolls back on failure. A recording or an in-progress operation blocks apply until it finishes,
   keeping the staged update. The app never polls in the background and never performs an
   unattended upgrade.
5. Privacy rows (`privacy-telemetry`, `privacy-cloud`, `privacy-loopback`), `provenance-row` and
   `open-security` are read-only or navigation; none mutates service state.
6. `choose-language` is visible only when the app bundle offers more than one localization
   (`Bundle.main.localizations` minus `Base`, unique); with English only it is hidden/absent. It
   persists shell-locally via `host:set-language` in `UserDefaults` key `language` (BCP-47 string;
   default: stored valid > system preferred if available > `en`). It is not a service op: the
   service never localises or receives the preference. Adding a language later is
   catalog/resource-only and the picker appears automatically.

**Security & privacy (`09`).**

1. `open-security` on `08` pushes `09-security-local-only`.
2. The route is a read-only posture view: no telemetry, no cloud services, loopback-only listeners,
   no remote clients, opt-in recording, TCC state, and bridge authentication (`security-row-*`,
   `permission-*`, `bridge-*`).
3. No row on this screen mutates state. Grant actions stay on `02-computer-apps` and `03`.

### 5.6 Safari automation setup (zero-FDA design)

Safari automation is a Safari setting the user enables manually; it needs **no TCC permission** and
Anton-CU never reads or writes Safari's WebDriver plist.

1. `toggle-safari-mcp` sends `mcp.safari.set{enabled}` only — it lists or removes the `safari-mcp`
   entry for Claude Code, Codex, Gemini and Kimi Code. Turning it on while automation is not already
   verified `Enabled` opens the Safari setup dialog (`safari-setup-dialog`) locally.
2. The setup dialog lists three steps (`safari-automation-steps`): turn on **Show features for web
   developers** in Safari Settings ▸ Advanced, turn on **Allow remote automation and external
   agents** in Safari Settings ▸ Developer, then quit Safari fully (Cmd+Q) and reopen it once.
   `open-safari-settings` opens Safari (`host:open-safari`). The optional hint
   (`safari-driver-optional`) names the literal command `/usr/bin/safaridriver --enable` and states
   that Anton-CU never opens Terminal for the user; `copy-safaridriver-enable` copies exactly that
   command to the clipboard (`copy:safaridriver-enable`) and nothing else. There is **no
   Terminal-open** control or action anywhere, and no control runs `--enable` or uses `sudo`.
3. `close-safari-setup` closes the dialog. `safari-setup-done` ("I've enabled it") closes the dialog,
   sets the shell's restart-pending note with the Safari `launchDate` baseline, and opens the
   **Restart Safari** dialog locally (`restart-safari-dialog`) — it is not triggered by a wire error
   code. The dialog explains that Safari reads the setting only when it starts; `dismiss-restart-safari`
   (Later) clears the note, `check-safari-restart` (Check Again) re-reads the Safari launch date and
   resets the status to `Not verified` without probing, and `open-safari` opens Safari.
4. `check-safari-automation` sends the user-initiated `mcp.safari.check`. The probe is FDA-free: it
   spawns `/usr/bin/safaridriver` on an explicit free port, polls `GET /status`, sends
   `POST /session`, and always terminates the driver. Not-configured / `--enable` / auth stderr or
   the Allow-remote-automation gate classifies as `disabled`; a session id classifies as `enabled`;
   a timeout or other answer classifies as `unknown`. It never reads the WebDriver plist, never runs
   `--enable`, and never uses `sudo`. The check is disabled while it runs and while the restart
   dialog is pending.
5. `04-browser-bridge` mirrors the same manual setup in `safari-setup-steps` (five numbered
   variants; the fifth is the optional `/usr/bin/safaridriver --enable` command to run in Terminal),
   with `open-safari-settings`, `copy-safari-setup` (copies the five steps), `safari-driver-optional`,
   and `copy-safaridriver-enable` (copies the literal command only).
6. Removed by this design: the Full Disk Access permission row/control on `02`/`03`/`09`,
   `mcp.safari.enable`, the error codes `webdriver_plist_denied` and `safari_restart_required`, and a
   wire-triggered Restart Safari dialog. Anton-CU never opens Terminal, never runs `--enable` and
   never uses `sudo`.

## 6. Contract status

All thirteen previously unfrozen points are closed. The decision record is
[`ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md); the generated list is
[`ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md). In summary:

- Routes `02`, `04` and `09` now have registered entry controls (`open-computer-apps`,
  `open-browser-bridge`, `open-security`).
- The rendered-but-unregistered ids (`open-agent-connections`, the four `agent-*` containers,
  `permission-screen-recording`, `security-line` on `02`/`04`, both onboarding permission rows,
  `preview-paused`, `provenance-row`, `computer-apps`) are registered.
- The two footer update ids are replaced by the canonical `check-updates`.
- Host-owned chrome is declared, not registered per screen: `chrome.menu-bar`,
  `chrome.panel-back`, `chrome.toggle-theme`, `chrome.status-item`, `chrome.recording-start`,
  `chrome.hud-host`, `chrome.preview-host`.
- First-run onboarding is a decided behaviour (G-13), not an open question.

Deliberately absent, and not to be invented: `start-recording`, `onboarding-open`, a tenth screen,
a Terminal-open control, a Full Disk Access control, and any mutating control on `09`. Residual
items that do not leave an id ambiguous are `UI-D-13` (cursor overlay / second detail window are v1
non-goals), `OPEN-1` (Safari Developer features), and `RE6-O4` (what feeds the browser route, Q11 —
closed 2026-12-27 by accepting fallback (a): render `not-installed` unconditionally, read no file, no
poll; `docs/epic-task-sheets/RE6-menu-bar-app.md:1191`; the earlier "preview frame shape" wording was
a mislabel, and RE12 `RT166` recorded the closure in the RE6 sheet/prompt on 2026-12-28). `PR-16`
(Full Disk Access reaching the launch-agent child) is **closed (2026-12-31) as superseded** by the
zero-FDA Safari setup design: there is no Full Disk Access probe, no WebDriver plist write, no
Full Disk Access control and no `webdriver_plist_denied`. `OPEN-1` remains copy-only in
`safari-automation-steps` and `safari-setup-steps`; the former owner-run `RT162`/`RT161` spikes are
no longer on the product path because Anton-CU never writes the plist. They are recorded in the gap
register.

**Residual control decisions resolved (2026-12-28).** `RC-05`: the registered Quit entry point
`panel-dashboard.quit` on `01` — appended after `check-updates`, additively the 121st control
(a11y id `anton-cu.panel-dashboard.quit`, role `button`, kind `button`, action `host:quit`, copy key
`panel.quit`, VoiceOver label `Quit Anton-CU`; the identifier is not spoken) — is implemented in RE12
`RT164`; `HostActions.quit()` calls `NSApplication.shared.terminate(nil)`, injected into
`DashboardModel`, and the app-menu **Quit Anton-CU** item remains host chrome (§1). `RC-06`: the
arrow nudge is kept (8 pt, Shift 1 pt) and the HUD origin persists across launches in `UserDefaults`
under `recordingHud.origin.x` / `recordingHud.origin.y`, restored clamped to the visible frame,
implemented in RE12 `RT165`. Recorded in [`ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md) §4.

**Freeze-note addendum (2026-12-28).** The 1.0 UI lock stands at ten documents and the lock commit
stays `240b4ab` (PR #35); RE12 `RT164` adds the **121st control** `panel-dashboard.quit`
(`anton-cu.panel-dashboard.quit`, role `button`, action `host:quit`, copy key `panel.quit`)
additively after the lock, moving `CopyKeys` 312 → 313 and `01` from 26 to 27 controls. The
registry, `UI-INVENTORY.md`, these UI documents, the mockups and the snapshot goldens move
together; `node scripts/gen-ui-registry.mjs --check` reported 121 controls at that change (130 after
the 2026-12-31 permission-guide addendum below, 137 after the zero-FDA Safari setup revision also
recorded there, and 136 after the 2027-01-01 Anton identity addendum below). Recorded with the
matching `docs/PROJECTPLAN.md` §2.3 addendum.

**Permission-guide addendum (2026-12-31).** The oracle-style permission guide adds nine additive
controls on `03-permissions-onboarding` — `guide-close`, `guide-step-accessibility`,
`guide-step-screen-recording`, `guide-step-done`, `guide-hint`, `guide-app-drag`,
`guide-app-choose`, `guide-status`, `permissions-apply` — moving `03` from 9 to 18 controls,
`CopyKeys` 313 → 318 and the registry to **9 screens, 130 controls**. The guide is guidance only
(no prompt, no private API, no TCC write), uses the verified macOS 27.3+ `system_app_protection_override`
pane via the modern Privacy & Security extension deep link (`docs/spikes/28-settings-deep-links-macos-27-4.md`),
and keeps the first-run card unchanged. The registry, `UI-INVENTORY.md`, the UI documents, the
mockups and the snapshot goldens move together; `node scripts/gen-ui-registry.mjs --check` reported
130 controls and Gate L1 reported 318 keys at that change (superseded by the addendum below).

**Zero-FDA Safari setup addendum (2026-12-31).** The Safari setup revision moves Safari automation
to a user-enabled Safari setting with no TCC permission and no WebDriver-plist read or write. It adds
eleven controls — eight on `01-panel-dashboard` after `check-safari-automation` in order:
`open-safari-setup`, `safari-setup-dialog`, `close-safari-setup`, `safari-setup-done`,
`safari-automation-steps`, `open-safari-settings`, `safari-driver-optional`,
`copy-safaridriver-enable`; and three on `04-browser-bridge` (`open-safari-settings`,
`safari-driver-optional`, `copy-safaridriver-enable`; the row order after `safari-setup-steps` is
`open-safari-settings`, `copy-safari-setup`, `safari-driver-optional`, `copy-safaridriver-enable`) —
and removes four Full Disk Access controls (`computer-apps.permission-full-disk-access`,
`computer-apps.open-full-disk-access-settings`, `permissions-onboarding.onboarding-permission-full-disk-access`,
`security-local-only.permission-full-disk-access`). At that revision the registry was **9 screens,
137 controls** (`01` 35, `02` 9, `03` 17, `04` 22, `05` 16, `06` 7, `07` 8, `08` 11, `09` 12) and
`CopyKeys` was **319** (the revision adds twelve keys and removes eleven); both counts were
superseded by the Anton identity addendum below. `mcp.safari.enable` is removed, leaving
16 frozen admin ops; the error codes `webdriver_plist_denied` and `safari_restart_required` are
removed; `toggle-safari-mcp` sends `mcp.safari.set` only; the Restart Safari dialog opens locally
from `safari-setup-done`; `permissions.ensure` takes `{needs_ax, needs_screen, timeout_ms?}` and
replies `{ok, accessibility, screen_recording, input_monitoring:"not_required"}` (no
`full_disk_access`); `status.get.permissions` and `permissions.guide.permissions` drop
`full_disk_access`. Anton-CU never opens Terminal, never runs `/usr/bin/safaridriver --enable`
itself, and never uses `sudo`; the optional command is copy-only. The registry, `UI-INVENTORY.md`,
the UI documents, the mockups, measurements and screenshots move together;
`node scripts/gen-ui-registry.mjs --check` reported 137 controls and Gate L1 reported 319 keys at
that revision.

**Anton identity addendum (2027-01-01).** The Anton mark replaces the earlier iconography on the app
icon, panel logo, status item, guide app row and drag source; screens `08` and `09` render no
visible Proposal tag or note while keeping `origin: proposal` registry metadata. The
`choose-menu-bar-icon` control on `08` is removed (11 → 10 controls), along with its five
menu-bar-icon copy keys and the three Proposal keys (`settings.proposal.tag`,
`settings.proposal.note`, `security.proposal.note`), while `onboarding.guide.screen-recording` is
added. The registry is **9 screens, 136 controls** (`01` 35, `02` 9, `03` 17, `04` 22, `05` 16,
`06` 7, `07` 8, `08` 10, `09` 12) and `CopyKeys` is **312** (English only); the wire `menu_bar_icon`
field is retained server-side and ignored by the shell. Route geometry is reconciled to the measured
mockups — 02 560 × 683, 03 card 430 × 337 / guide 430 × 366, 04 560 × 736 (frozen hidden-px policy
25; mockup scroll 701/612), 08 560 × 639, 09 560 × 676; only 01, 04 and 05 overflow and scroll. The
permission guide is a single non-activating floating panel docked 16 pt left or right of the System
Settings window within the visible frame (never below), with a probe-first short-circuit when both
permissions are already granted and 27.4 pane copy (System & App Protection Override, Screen &
System Audio Recording). `node scripts/gen-ui-registry.mjs --check` reports 9 screens / 136
controls, Gate L1 is an empty diff at 312 keys, and `node scripts/measure-mockups.mjs --check`
reports 22 matching measurements.

## 7. Change process

1. Change `mockups/src/screens/control-spec.json` (ordered screens, controls, semantics).
2. Update the mockup `data-testid` / `testId` to match, and the screen if the control is new.
3. Run `node scripts/gen-ui-registry.mjs --write`; it regenerates `ui-control-registry.json` and
   `ui/UI-INVENTORY.md`.
4. Update the affected `docs/ui/` documents: copy deck, data map, behaviour, geometry.
5. Run `node scripts/gen-ui-registry.mjs --check`, `bash scripts/capture-mockups.sh` and
   `node scripts/measure-mockups.mjs --check`.
6. Adding a control is additive. Renaming or removing one is a contract break: call it out in the
   PR, update the snapshot suite, and bump `version` in the JSON if the Swift shell must migrate.
