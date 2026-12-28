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
  reverse-engineering evidence; `08` and `09` are **Proposal** screens with no original equivalent
  (`mockups/README.md` "Screens" and "Evidence and gaps").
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
| 01 | `#/01-panel-dashboard` | Menu-bar panel | The dashboard the menu-bar item opens (panel title `Anton-CU`): computer apps, browser connection, the `Use Safari MCP` toggle with per-agent status, four local agents, the Restart-Safari dialog, permissions, update status, and the footer Quit button. | computer apps on/off; browser connection not set up/connected; Safari MCP off/on (off removes only entries Anton-CU wrote; on lists Claude Code, Codex, Gemini and Kimi Code) and per-agent absent/equivalent/conflict; four agents enabled/installed; permissions required/granted; Safari automation not verified/checking/disabled/enabled/unknown; Restart-Safari dialog open/closed (Later / Check Again / Open Safari); update status; Quit button idle | 27 | Evidence-backed (structure) |
| 02 | `#/02-computer-apps` | Computer apps | Desktop-access toggle, safety warning, TCC permission rows, Full Disk Access row, and the capability list. Route root `computer-apps`. | desktop access on/off; Accessibility granted/missing; Screen Recording granted/missing; Input Monitoring not required; Full Disk Access granted/missing | 11 | Evidence-backed |
| 03 | `#/03-permissions-onboarding` | Permissions onboarding | The floating onboarding card and its System Settings guide: Accessibility, Screen Recording, Full Disk Access (guide only), OS-variant guide hint (drag-the-app below macOS 27.3; `+` → Choose App on macOS 27.3 and later; `UI-COPY-DECK.md` §5.3), Finish & apply. | card open/closed; step idle → checked → applied; guide switch off/on while polling; first-run auto-open once per install | 9 | Evidence-backed |
| 04 | `#/04-browser-bridge` | Browser bridge | Presentation-only connection states, pinning copy, and a display-only Safari setup card (four steps) pointing at Apple's Safari MCP server. The bridge is excluded (RD-10): there is no extension install, verification, loopback service, WebSocket or network call. | Not installed / Verifying / Connected / Failed (observed states); Chrome/Edge pick; Safari setup card (display-only, four steps); pinned/unpinned | 19 | Evidence-backed (structure); bridge excluded by RD-10 |
| 05 | `#/05-agent-connections` | Agent connections | Detected local agents, copy-only Copy setup buttons, the restart hint, the copyable MCP stdio setup and the Kimi Code config block. | Detected / None; per-agent enabled/installed (no detecting/failed); copy success/error | 16 | Evidence-backed (structure) |
| 06 | `#/06-recording-hud` | Recording HUD | The opt-in recording pill: elapsed timer, stop, and discard with confirmation. | recording (timer running); discard confirmation open/closed | 7 | Evidence-backed |
| 07 | `#/07-operation-preview` | Operation preview | The floating live preview of the agent's target, with waiting/live/unavailable states, a paused secondary preview and local-only framing. | Waiting / Live / Unavailable; paused secondary preview | 8 | Evidence-backed (structure) |
| 08 | `#/08-settings-updates` | Settings & updates | General settings including a conditional language picker, user-initiated GitHub Release updates, privacy status, About/provenance, and the Security entry. Panel heading: "Settings & About". | launch at login on/off; language picker visible only when more than one localization is available; update checking/available/verifying/applying/failed/up to date; security row present | 11 | **Proposal** |
| 09 | `#/09-security-local-only` | Security & privacy | Read-only local-only posture: no telemetry, no cloud, loopback-only listeners, permissions, bridge authentication, threat-model summary. | granted/not-required permission rows; all posture rows read-only | 13 | **Proposal** |

Nine screens, **121 registered controls** in total (120 at the 1.0 UI lock; RE12 `RT164` adds
`panel-dashboard.quit`, 2026-12-28). Screens `03`, `06`, and `07` are floating
surfaces, not entries in the panel's route stack. Screens `08` and `09` are additions; the original
UI has no established settings route or security view (`mockups/README.md`).

## 4. Controls per screen

The ordered per-control table is generated and must not be hand-edited:
[`ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md) is the generated inventory of all 121 controls in registry
order, with id, testid, accessibility identifier, role, kind, owner, origin, default, states,
visibility, enablement, action and copy key. The machine-readable form is
[`ui-control-registry.json`](ui-control-registry.json); regenerate both with
`node scripts/gen-ui-registry.mjs --write` and verify with `--check`.

| # | Route | Controls |
|---|---|---|
| 01 | `01-panel-dashboard` | 27 |
| 02 | `02-computer-apps` | 11 |
| 03 | `03-permissions-onboarding` | 9 |
| 04 | `04-browser-bridge` | 19 |
| 05 | `05-agent-connections` | 16 |
| 06 | `06-recording-hud` | 7 |
| 07 | `07-operation-preview` | 8 |
| 08 | `08-settings-updates` | 11 |
| 09 | `09-security-local-only` | 13 |
| | **Total** | **121** |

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
   - `grant-permissions` opens the floating onboarding surface (`03`).
   The two dashboard rows keep their switches as independent hit targets; the trailing nav button is
   the route control.
4. Sub-routes render the shared back affordance (`chrome.panel-back`). It is shared chrome, not a
   per-screen frozen control; the shell may use one implementation for every pushed route.
5. Dismissing the panel (clicking the status item again or losing key) is host behavior. No panel
   open/close control is frozen; the status item is outside the registry. The dashboard footer
   carries the registered Quit button `quit` (control `panel-dashboard.quit`), which sends `host:quit`
   and terminates the app; it is additively the 121st control (RE12 `RT164`, 2026-12-28; see §6).
6. Snapshot assertion: `anton-cu.panel-dashboard.panel-dashboard` exists, and the first focusable
   control is reachable. The HUD (`06`) and preview (`07`) are separate floating surfaces and are
   not part of this route stack.

### 5.2 Permissions onboarding

Entry points: `grant-permissions` on the dashboard, or the first-run path. The card auto-opens
**once per install** after the first launch when a required permission is missing (decision G-13,
recorded in [`ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md)). The completion flag is
`onboarding.completed` in the shell's `UserDefaults` and is written when the card is applied or
dismissed. Manual entry stays `grant-permissions`.

1. Anton-CU opens the exact System Settings pane the service returns for the current OS variant. The
   guide surface (`onboarding-guide`) shows the pane, the accessible explanation, and the
   variant-matched guide hint: drag-the-app below macOS 27.3, and `+` → **Choose App** on macOS 27.3
   and later (`UI-COPY-DECK.md` §5.3).
2. The card (`onboarding-card`) docks beside the Settings window. It is floating, not a route.
3. The card reports the two promptable TCC permissions — Accessibility and Screen Recording — and
   says that turning Screen Recording on may require relaunching Anton-CU. A third row,
   `onboarding-permission-full-disk-access`, is optional and guide-only: Full Disk Access cannot be
   prompted, so the card names System Settings ▸ Privacy & Security ▸ Full Disk Access and does not
   poll it.
4. The user changes the switch in System Settings. `settings-accessibility-toggle` mirrors that
   state; Anton-CU polls (about every 0.5 s, with a roughly 240 s timeout) and reports the current
   values on timeout rather than raising an error. It never writes TCC.
5. Step 1 `permissions-turned-on` advances to the checked state (`idle → checked`).
6. Step 2 `permissions-finish` applies the result and completes onboarding
   (`checked → applied`). Success copy names what is now possible.
7. `close-onboarding` dismisses the card without changing permissions and writes the completion
   flag. A missing permission is named in the dashboard/computer-apps rows; it is not a crash.
8. Desktop access is separate: the `02-computer-apps` toggle stored in `desktop-access.json`.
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
2. General: `toggle-launch-at-login` controls starting at sign-in and `choose-menu-bar-icon` selects
   the status-item icon; both read and persist through the service `settings.get` / `settings.set`
   admin ops (RD-4A), never a direct shell state write.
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
and any mutating control on `09`. Residual items that do not leave an id ambiguous are
`UI-D-13` (cursor overlay / second detail window are v1 non-goals), `OPEN-1` (Safari Developer
features), `PR-16` (Full Disk Access reaching the launch-agent child) and `RE6-O4` (what feeds the
browser route, Q11 — closed 2026-12-27 by accepting fallback (a): render `not-installed`
unconditionally, read no file, no poll; `docs/epic-task-sheets/RE6-menu-bar-app.md:1191`; the
earlier "preview frame shape" wording was a mislabel, and RE12 `RT166` recorded the closure in the
RE6 sheet/prompt on 2026-12-28). They are recorded in the gap register; `OPEN-1` and `PR-16` remain
owner-blocked pending the owner-run RE12 `RT162`/`RT161` spikes (procedure prepared in
`docs/runbooks/safari-automation.md`; the agent session lacks Full Disk Access).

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
together; `node scripts/gen-ui-registry.mjs --check` reports 121 controls. Recorded with the
matching `docs/PROJECTPLAN.md` §2.3 addendum.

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
