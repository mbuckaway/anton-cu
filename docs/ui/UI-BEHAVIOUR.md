# UI behaviour, focus and accessibility — Anton-CU

**Status:** frozen for the Swift shell. This is the behaviour contract beside [`UI-INVENTORY.md`](UI-INVENTORY.md)
(every control) and [`../UI-CONTRACT.md`](../UI-CONTRACT.md) (routes and identifiers). It answers one
question per control: how does it behave under a keyboard, under VoiceOver, and under a pointer?

Authority follows [`README.md`](README.md) §"Authority order": this document wins on behaviour where a
mockup disagrees, and the generated registry wins on whether a control exists. Spoken strings here say
*what* is announced; `UI-COPY-DECK.md` owns the wording, so no string is forked into Swift. Every
identifier below is the frozen `testid`; the Swift identifier is `anton-cu.<screen>.<testid>` and is
never spoken.

## 1. Principles

- **P-1 Keyboard-first where practical.** Every pointer action has a keyboard path — a tab stop, a chord,
  or both. Nothing is keyboard-exclusive; every flow completes with a mouse alone.
- **P-2 No hover-only essentials.** Hover may add emphasis, never information, a control or an action.
  The only `title=` in the mockups duplicates an accessible label
  (`mockups/src/components/ui.tsx:94`); the shell keeps the label, not the dependency.
- **P-3 Focus is always visible.** A 2 pt ring at a 2 pt offset in `--focus`
  (`mockups/src/styles.css:30-33`; light `mockups/src/tokens.css:29`, dark `:74`), never removed or
  animated in, at least 3:1 against the surface behind it in both themes. Focus is a shape, not a tint.
  With Reduce Motion nothing slides, scales or animates (`styles.css:1063-1073`); with Reduce Transparency
  the panel is opaque and the layout unchanged.
- **P-4 No focus stealing.** Opening the panel, card, guide panel, HUD, preview or a dialog never moves
  focus out of the app the user is working in. The app calls `NSApp.activate(ignoringOtherApps:)` only
  from an explicit click on its own window, and never raises a window to grab keys.
- **P-5 Full Keyboard Access is a user setting.** macOS decides whether Tab visits non-text controls;
  Anton-CU must not force it, fake it, or compensate for it. §3 is the FKA-on behaviour; with it off the
  platform degrades to text-field tabbing and the app must not hijack Tab. A control Tab cannot reach
  therefore stays reachable by pointer and VoiceOver, and the app owns only the chords in §4.
- **P-6 Destructive actions are never ambient.** Never the default button, never the initial focus, never
  on a chord, never fired from a surface that is not key (§5.4).

**Decisions frozen here** (the mockups settle layout and copy, not these): surfaces open with focus on the
**surface root, never a control**, so a stray Space or Return cannot mutate state; tab order is the spec
order bracketed by shared chrome — `panel-back` first on pushed routes, the footer buttons last
(`check-updates`, then `quit`), and the header gear's drawing position is not its tab position; and
`hud-grip` gets a keyboard equivalent — arrows nudge the HUD 8 pt, 1 pt with Shift, and the origin
persists across launches — because a drag has no keyboard path.

## 2. The panel and the menu-bar item

### 2.1 One accessory, one status item

`AntonCU.app` ships `LSUIElement=true`: no Dock icon, no app-switcher entry, one `NSStatusItem`
(`docs/REQUIREMENTS.md` R-80, `docs/ARCHITECTURE.md:124`). The status item is host chrome outside the
registry (`mockups/src/screens/control-spec.json:1922-1925`) with no screen-scoped id. It shows the
Anton mark as a template image (`AntonMarkAsset.templateImage`); there is no icon chooser anywhere
(`choose-menu-bar-icon` is removed; the wire `menu_bar_icon` field is retained server-side and
ignored by the shell). The Anton mark is the single identity on the app icon, panel logo, status
item, guide app row and drag source.

### 2.2 Open: a panel, not a dropdown

Clicking the status item toggles a `NSPanel` anchored under it. **There is no `NSMenu` and no dropdown** —
the panel is the menu (`docs/UI-CONTRACT.md:133-134`, `docs/ANTON-CU-DESIGN-AND-FLOW.md:285`). Right-click
does nothing; no context menu, no hidden "Quit" item. The window is configured so this works: `NSPanel`
subclass with `canBecomeKey = true` and `canBecomeMain = false`; `styleMask` including
`.nonactivatingPanel`; `level = .statusBar`, `isFloatingPanel = true`, `hidesOnDeactivate = false`,
`isReleasedWhenClosed = false`; `collectionBehavior` with `.moveToActiveSpace` and `.fullScreenAuxiliary`,
so it appears over a full-screen space as well as the desktop. The panel opens on `01` from the status
item; a shell action may open it on a named route through the same window and stack. A
service-initiated open is **not implemented** (`RE6-O6`): the protocol has no push channel, so do not
invent a notification path.

### 2.3 Dismissal

Exactly four triggers: a second click on the status item while open (suppress that click's own open in the
same run-loop turn so the panel does not flicker); `windowDidResignKey`, the click-outside path (no global
mouse monitor); `Escape` while the panel is key and no dialog is open; and the presenter withdrawing it.
Closing does not quit, stop the service, stop a recording, or cancel an operation.
`NSApplication.didResignActiveNotification` is **not** a trigger — a non-activating accessory never
activates, so it never fires. A dialog owns `Escape` while open and leaves the panel open behind it.

### 2.4 Activation and focus

Show with `orderFrontRegardless()` then `makeKey()`; never `makeKeyAndOrderFront` plus activation, never
`NSApp.activate`. The menu bar keeps belonging to the user's frontmost app while the panel is interactive —
correct, since the panel is a popover over their work, not a document — and that app is never deactivated,
so nothing needs reactivating on close. Nothing in the panel takes first responder on open. The presenter
records the key window's owner at open: if it was one of Anton-CU's own floating surfaces, focus returns
there on close; if it was another app, that app keeps focus throughout.

### 2.5 Chord routing in an inactive app

Chords normally resolve through the menu bar, because AppKit offers the event to
`NSMenu.performKeyEquivalent` before the key window sees it. An accessory app whose panel is key but which
is not active **does not get that pass**, so a chord defined only as a menu item is dead while the panel is
open. Therefore the panel subclass implements the frozen chords in `performKeyEquivalent(with:)` and
returns `false` for everything unowned; a local key-down monitor, installed while the panel is key, catches
events AppKit consumes earlier; and `⌘Q`, `⌘Tab`, `⌘Space`, `⌘H`, media keys and every chord outside §4
pass through unchanged. The panel must never swallow `⌘Q` — that would quit Anton-CU when the user meant to
quit the app they are looking at. The app menu mirrors the same items; local handling is the authority.

### 2.6 Route entry, back, and the remembered destination

Navigation is explicit (`docs/UI-CONTRACT.md:141-149`); the presenter owns one panel and one stack.

| Route | Entered by | On entry | Back |
|---|---|---|---|
| `01-panel-dashboard` | Status item click; a shell action | Stack reset to root; body to top; root focused | — (root) |
| `02-computer-apps` | `open-computer-apps` | Push; root focused | `panel-back` → `01` |
| `04-browser-bridge` | `open-browser-bridge` | Push; root focused | `panel-back` → `01` |
| `05-agent-connections` | `open-agent-connections` | Push; root focused | `panel-back` → `01` |
| `08-settings-updates` | `open-settings`, or `⌘,` from anywhere | Push once; a second `⌘,` does not stack a copy | `panel-back` → pushing route |
| `09-security-local-only` | `open-security` | Push; root focused | `panel-back` → `08` |

A push never animates focus into a control. `panel-back` pops one route and restores focus to the control
that pushed it (`open-computer-apps`, `open-browser-bridge`, `open-agent-connections`, `open-settings`,
`open-security`); a route opened by a shell action lands on the dashboard root. It is the first tab stop
on every pushed route, and the only pointer-free exit other than `Escape`, which closes the whole panel
rather than popping. The presenter remembers the route that opened the onboarding guide and returns there
(`docs/PARITY.md:522`), so `grant-permissions` from `01` returns to `01`; `⌘,` from a pushed route pushes
`08` on top and keeps the back path intact. Closing the guide panel (`guide-close`, or the 1 s Done
hold after both required permissions are granted) restores the remembered route and re-shows the main
panel when the guide hid it; `grant-permissions` hides the main panel while the guide is shown
(`docs/UI-CONTRACT.md` §5.2).

## 3. Focus order per screen

### 3.0 Rules

The spec order from `control-spec.json`, minus non-focusable rows: every `status` row (`status`+`text`,
`status`+`status-row`, `status`+`badge`, `status`+`segment` state views), `status`+`card` and `group`
containers. `panel-back` (host chrome, `control-spec.json:1912-1915`) precedes the spec order on pushed
routes. A `display-only` control renders disabled: announced, never a tab stop — which is why route `04`
has a short ring despite its twelve buttons. State-gated controls enter and leave the ring with their state;
the ring never holds an invisible or disabled stop, wraps at the end, and never crosses surfaces.

### 3.1 Menu-bar panel — `01-panel-dashboard`

Root `panel-dashboard`, no back affordance; the body scrolls (`mockups/src/styles.css:204-208`), header and
footer do not.

| # | testid | Control | Focus behaviour |
|---|---|---|---|
| 1 | `toggle-computer-apps` | Switch | Space toggles; the new state is announced. |
| 2 | `open-computer-apps` | Link | Return follows the link to `02`. |
| 3 | `open-browser-bridge` | Link | Return follows the link to `04`. |
| 4 | `toggle-safari-mcp` | Switch | Disabled while a check runs; sends `mcp.safari.set` only and, when turned on while automation is not already verified `Enabled`, opens the Safari setup dialog (§5.1). The only third-party config writer (RD-15). |
| 5 | `check-safari-automation` | Button | Disabled at `Checking…` (`:170`) and while the Restart-Safari dialog is pending; Return starts the FDA-free `mcp.safari.check`. |
| 6 | `open-safari-setup` | Button | Return opens the Safari setup dialog (§5.1) |
| 7-10 | `toggle-agent-claude`, `toggle-agent-codex`, `toggle-agent-gemini`, `toggle-agent-kimi` | Button | In that order; each copies that agent's MCP setup — announced `Copied`, or `Could not copy` — and writes nothing. |
| 11 | `open-agent-connections` | Link | Return pushes `05` (`:219-226`). |
| 12 | `grant-permissions` | Button | Probes first: when both required permissions are already granted nothing opens. Otherwise hides the main panel, opens the first unmet System Settings pane (`permissions.guide` decides the pane; Accessibility / System & App Protection Override on macOS 27.3 and later, or Screen Recording when Accessibility is granted) and shows the single floating guide panel (the onboarding card is the separate first-run surface); closing the guide restores this route and re-shows the panel. |
| 13 | `open-settings` | Icon button | Drawn in the header (`:60`), tabs here after the body; `⌘,` is the fast path. |
| 14 | `check-updates` | Button | Footer; disabled while an update is applying. |
| 15 | `quit` | Button | Footer; Return sends `host:quit` and quits the app. VoiceOver label `Quit Anton-CU`; the accessibility identifier `anton-cu.panel-dashboard.quit` is not spoken. |

`toggle-browser-connection` is a status badge, not a control: read, never tabbed, and Space does nothing.
The four `toggle-agent-*` controls are `Copy setup` buttons; none of them writes agent configuration, and
"enabled" on their rows is what the `Use Safari MCP` switch produced, not what the button does (RD-15,
Q12). The Safari setup dialog's `close-safari-setup`, `safari-setup-done`, `open-safari-settings` and
`copy-safaridriver-enable`, and the Restart-Safari dialog's `dismiss-restart-safari`,
`check-safari-restart` and `open-safari`, are out of this ring and form their own while the dialog is
open (§5.1, §5.2).

### 3.2 Computer apps — `02-computer-apps`

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `panel-back` | Return pops to `01`. |
| 2 | `toggle-desktop-access` | Space toggles; the warning card is static (`mockups/src/screens/02-computer-apps.tsx:57-70`). |
| 3-4 | `open-accessibility-settings`, `open-screen-recording-settings` | In that order; each opens its System Settings pane. `open-accessibility-settings` resolves its pane via `permissions.guide{kind:"accessibility"}` and opens the service-returned pane through `host:system-settings` — Accessibility below macOS 27.3, and on macOS 27.3 and later `system_app_protection_override`, mapped to the modern `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` deep link (spike 28; `…Privacy_ScreenCapture` for Screen Recording); the legacy `com.apple.preference.security?…` URL is a fallback only when the modern URL fails to open, and `privacy_and_security_root` only when the guide reply cannot be parsed. |
| 5 | `check-updates` | Footer. |

The three `permission-*` rows and `security-line` are status/text: read, never tabbed. The static note
under the permissions card (`computer-apps.note.safari-automation`) states that Safari automation needs
no TCC permission and is enabled in Safari Settings from the Dashboard.

### 3.3 Permissions onboarding — `03-permissions-onboarding` (floating)

Route `03` has two surfaces: the first-run **card** (`onboarding-card`) and the separate
non-activating **guide panel** (`PermissionGuidePanel`), the single guide surface; the route-03
capture records them as separate files (`03-card-<theme>.png` and `03-guide-<theme>.png`). The card
is the only surface opened at first-run launch; the guide panel appears only on an explicit user
action (`grant-permissions`, the card's `settings-accessibility-toggle`, or the Accessibility →
Screen Recording transition while the guide is already user-started and visible). Starting the guide
from the dashboard (`grant-permissions`) probes first and short-circuits when both required
permissions are already granted (nothing opens — no panel, no System Settings pane). The service
selects the guide variant and pane with `permissions.guide`; the shell renders the matching copy
variant and opens the returned pane, and decides no permission. On macOS 27.3 and later the service returns variant
`system_app_protection_override` and pane `system_app_protection_override`
(`override_pane_verified: true`); the pane opens through the modern
`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` deep
link, with the legacy `com.apple.preference.security?…` URL only as a fallback. The 27.4 copy names
the panes **System & App Protection Override** and **Screen & System Audio Recording**. Once the
guide is user-started, the flip of Accessibility to granted opens the next required pane (Screen
Recording, `…PrivacySecurity.extension?Privacy_ScreenCapture`) once. Guidance only: the user performs
every grant; Anton-CU never prompts, never writes TCC, and never uses a private API, `TCC.db` or
`sudo`.

**Card controls**

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `close-onboarding` | Dismisses the card without changing permissions. |
| 2 | `settings-accessibility-toggle` | Return opens the service-returned guide pane in System Settings (`host:system-settings`) and starts the guide panel session. Below macOS 27.3 it is Privacy & Security ▸ Accessibility; on macOS 27.3 and later the service returns `pane` `system_app_protection_override`, opened via `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` (spike 28), with the legacy URL only as fallback. The shell decides no permission and never writes the TCC value; the real grant is System Settings' own. |
| 3 | `permissions-turned-on` | Enabled at step `idle`; Return advances to `checked`. |
| 4 | `permissions-finish` | Enabled at step `checked`; Return applies and completes onboarding. |

**Guide panel controls**

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `guide-close` | First tab stop; closes the guide panel, restores the remembered route and re-shows the main panel when the guide hid it. |
| 2 | `guide-app-drag` | Below macOS 27.3 and before Done: the draggable Anton-CU app row (`NSDraggingSource`, 48 × 48 app icon, bundle file URL, copy/link/generic mask; §7). Pointer drag starts the session; it carries the `guide-app-drag` identifier and the `onboarding.guide.drag` label for VoiceOver. Absent on macOS 27.3 and later and in the Done phase. |
| 3 | `permissions-apply` | Screen Recording phase only; Return or Space terminates and relaunches Anton-CU (`host:relaunch`) so the Screen Recording grant takes effect. |

The guide panel's step indicator (`guide-step-accessibility`, `guide-step-screen-recording`,
`guide-step-done`), hint (`guide-hint`), status line (`guide-status`) and the macOS 27.3+ informational
row (`guide-app-choose`, with the `+` → **Choose App** badge) are status elements: read by VoiceOver,
never tab stops. `guide-hint` and `guide-status` change with the live phase; the panel refreshes the
permission values every 0.5 s while visible with the immediate probe
`permissions.ensure{needs_ax:false, needs_screen:false}`, so the step indicator and
status line advance without user action. When both required permissions are granted, the panel shows
Done and closes after a 1 s hold (design choice). The guide panel docks **16 pt to the left or right
of the System Settings window** — whichever side has more room inside that screen's `visibleFrame` —
top-aligned with the window and clamped inside the visible frame (never below), with a centred
fallback in the main screen's visible frame when Settings is not on screen (§8). Its tracking reads
only the System Settings window owner and bounds (`CGWindowListCopyWindowInfo` owner PID plus
`kCGWindowBounds`); `kCGWindowName` is never read, and the tracker needs no Accessibility
or Screen Recording grant. On macOS 27.3 and later the copy (the 27.4 pane names are **System & App
Protection Override** and **Screen & System Audio Recording**) directs the user to System Settings ▸
Privacy & Security ▸ System & App Protection Override, `+` → **Choose App**, select Anton-CU, and
enable it; the broad machine-wide override is never instructed or mentioned as a user path.
Non-activating exception in §3.10.

**Keyboard path.** `guide-close`, and `permissions-apply` in the Screen Recording phase, are tab
stops when the guide panel is key (user clicked it); pointer and VoiceOver remain available when it is
not key, as for the card. There is no keyboard drag equivalent for `guide-app-drag`: on macOS 27.3+
the `+` → Choose App row replaces the drag affordance, and below 27.3 the row stays reachable by
VoiceOver and pointer.

### 3.4 Browser bridge — `04-browser-bridge`

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `panel-back` | Return pops to `01`. |
| 2 | `choose-chrome` | Enabled in `not-installed`; selects Chrome for this view only, announced "Selected"; writes nothing. |
| 3 | `choose-edge` | Same for Microsoft Edge. |
| 4 | `open-safari-settings` | Opens Safari Settings (`host:open-safari`); no wire call. |
| 5 | `copy-safari-setup` | Copies the five setup steps, announced "Copied" or the copy error. |
| 6 | `copy-safaridriver-enable` | Copies exactly `/usr/bin/safaridriver --enable` to the clipboard, announced "Copied" or the copy error; never opens Terminal or runs the command. |
| 7 | `check-updates` | Footer. |

`install-extension`, `continue-verification`, `pin-extension`, `reinstall-extension`, `retry-connection` and
`open-advanced-settings` are `display-only` and never focusable (RD-10 excludes the bridge), but are still
announced. `safari-support`, `safari-setup-steps`, `safari-driver-optional` and `local-service-address` are
read-only status/list text: not focusable. `safari-setup-steps` carries the five ordered setup steps,
including the fifth, optional copy-only `/usr/bin/safaridriver --enable` command; `safari-driver-optional`
is the optional hint under the card buttons and states that Anton-CU never opens Terminal. The four
`bridge-state-*` rows are read-only state views, not controls: per `docs/UI-CONTRACT.md` §5.4 the mockup's
segments are demonstration controls and the product carries their ids as state text.
`local-service-address` is a static status line, not a field: it reads "Not available in this build",
takes no focus, and its text cannot be selected. No browser bridge, extension or loopback service is
built in this release (`mockups/src/screens/04-browser-bridge.tsx:353-364`).

### 3.5 Agent connections — `05-agent-connections`

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `panel-back` | Return pops to `01`. |
| 2-5 | `toggle-agent-claude`, `toggle-agent-codex`, `toggle-agent-gemini`, `toggle-agent-kimi` | In that order; each is a `Copy setup` button that announces `Copied` or `Could not copy`. None writes configuration. |
| 6 | `rescan-agents` | Visible in `view-none`; rescans and returns to `Detected`. |
| 7-8 | `copy-mcp-command`, `copy-mcp-json` | Copy; announce "Copied" or the copy error. |
| 9 | `check-updates` | Footer. |

The five agent rows are containers; `agent-other` has no control at all
(`mockups/src/screens/05-agent-connections.tsx:130-141`); `agents-detected`/`agents-none` are state. Each
agent row is a group that holds its own `Copy setup` button, so VoiceOver announces the agent's name with
the row before it reaches the button.

### 3.6 Recording HUD — `06-recording-hud` (floating)

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `hud-grip` | Pointer drags the pill; arrows nudge it 8 pt (Shift 1 pt, §1) and the origin persists across launches, restored clamped to the visible frame. |
| 2 | `stop-recording` | Stops, finalises, removes the HUD. |
| 3 | `discard-recording` | Opens the discard confirmation (§5.3). |

While `discard-confirm` is open the pill's three controls are inert and leave the ring; the confirmation
owns it, `cancel-discard` then `confirm-discard` (§3.10, §5.3). `recording-timer` is text: announced on
change, never focused.

### 3.7 Operation preview — `07-operation-preview` (floating)

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `preview-close` | Dismisses the preview; the tool call continues under the agent's control. |
| 2 | `preview-retry` | Visible in `unavailable`; requests frames again. |
| 3 | `preview-retry-paused` | In the paused secondary window (`:173-200`); retries that preview. |

The three `preview-state-*` rows are read-only state views; the paused container `preview-paused` is
registered on `07` and is a container, so it is not a tab stop.

### 3.8 Settings & updates — `08-settings-updates`

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `panel-back` | Pops to the pushing route. |
| 2 | `toggle-launch-at-login` | Persists through `settings.set`. |
| 3 | `choose-language` | Opens the language menu; the chosen language applies immediately and is persisted. Present and focusable only when a second localization is available; otherwise skipped. |
| 4 | `settings-check-updates` | One three-press action (§4.1): `Check for updates` → `Download update` → `Apply update`. Disabled while a check, download, verification or apply is running; enabled in `idle`, `available`, `up-to-date` and `failed`. The `available` reply caches the payload and shows `Download update`; the `update.prepare` reply's additive `staged:true` shows `Apply update`; the third press spawns the `anton-cu update` helper. A blocked helper result keeps the staged update and leaves the button enabled on `Apply update`. |
| 5 | `open-security` | Return pushes `09`. |

There is no menu-bar icon chooser (`choose-menu-bar-icon` is removed; the Anton mark is the fixed
identity on the app icon, panel logo, status item, guide row and drag source, and the wire
`menu_bar_icon` field is retained server-side and ignored by the shell).
`update-state`, the three privacy rows and `provenance-row` are read-only. `choose-language` is
present and focusable only when a second localization is available; with English only it is skipped.
The route has no footer, so nothing follows `open-security`
(`mockups/src/screens/08-settings-updates.tsx:38-44`). `update-state` carries the voice label
`settings.update-state.a11y` and the frozen values `state.update.*`; its changes are announced with
the same copy (§6.3).

### 3.9 Security & privacy — `09-security-local-only`

| # | testid | Focus behaviour |
|---|---|---|
| 1 | `panel-back` | Return pops to `08`. |

Read-only (`docs/UI-CONTRACT.md` §5.5): eleven status rows are read, never focused, and Up/Down scroll
the body when the root has focus. This is the one route where "no focusable control beyond
`panel-back`" is the right answer.

### 3.10 Floating surfaces: initial focus and non-activating exceptions

| Surface | Appears when | Initial focus | Activation | Keyboard reach |
|---|---|---|---|---|
| `03` card | First run, or `grant-permissions`/`settings-accessibility-toggle` when the guide starts | Card root | Non-activating; System Settings stays frontmost, which is the point of the guide | Tab only when the card is key (user clicked it); pointer and VoiceOver otherwise |
| `03` guide panel | Explicit user action only: `grant-permissions`, the card's `settings-accessibility-toggle`, or the Accessibility → Screen Recording transition while the guide is user-started and visible; `grant-permissions` probes first and short-circuits when both required permissions are already granted (nothing opens) | Panel root | Non-activating floating `NSPanel` (`styleMask` `[.borderless, .nonactivatingPanel]`, `level = .modalPanel`, `canBecomeKey = true`, `canBecomeMain = false`, `becomesKeyOnlyIfNeeded = true`, `hidesOnDeactivate = false`); System Settings stays frontmost | Tab only when the panel is key (user clicked it); pointer and VoiceOver otherwise; `guide-close` first, `permissions-apply` in the Screen Recording phase |
| `06` HUD | A consented start | HUD root | Non-activating; never steals focus (`docs/REQUIREMENTS.md` R-87) | Same; the discard confirmation additionally accepts no keys while the HUD is not key |
| `07` preview | A frame request for the target | Preview root | Non-activating; must not pull focus from the app the agent drives | Same; `preview-close` stays pointer- and VoiceOver-reachable in every state |

First-run launch shows the card only; it never opens System Settings or the guide panel. The guide
panel docks 16 pt to the left or right of the System Settings window (whichever side has more room
inside the visible frame), top-aligned with it and clamped inside the visible frame — never below —
and falls back to the centred position in the main screen's visible frame when Settings is not on
screen; it never covers the Settings window. The card is the separate first-run surface and never
covers the Settings window. The HUD's controls are the user's only stop/discard path, so the HUD
stays reachable by pointer and VoiceOver while it is not key; it is not a keyboard-only surface.

### 3.11 Default focus and first Tab

| Screen | Default focus | First Tab stop | Return on the root |
|---|---|---|---|
| `01-panel-dashboard` | `panel-dashboard` | `toggle-computer-apps` | nothing |
| `02-computer-apps` | `computer-apps` | `panel-back` | nothing |
| `03-permissions-onboarding` | `onboarding-card`; guide panel root when the guide panel is the key surface | `close-onboarding` on the card; `guide-close` on the guide panel | nothing |
| `04-browser-bridge` | `browser-bridge` | `panel-back` | nothing |
| `05-agent-connections` | `agent-connections` | `panel-back` | nothing |
| `06-recording-hud` | `recording-hud` | `hud-grip` (HUD key only) | nothing |
| `07-operation-preview` | `preview-window` | `preview-close` (preview key only) | nothing |
| `08-settings-updates` | `settings-updates` | `panel-back` | nothing |
| `09-security-local-only` | `security-local-only` | `panel-back` | nothing |

"nothing" is deliberate: Return on a surface root never activates a control, so a stray Return cannot
mutate state.

## 4. Key equivalents

"Menu" means also declared as an app-menu item; "local" means the panel or floating surface owns it because
the menu pass does not run (§2.5). Each chord is implemented once, locally; the menu item mirrors it.

| Chord | Scope | Action | Notices |
|---|---|---|---|
| `Escape` | local | Dismiss the innermost dismissible thing | Dialog open → cancel it. Confirmation open → cancel it. Otherwise → close the panel, or the key floating surface. |
| `Return` | local | Activate the focused control; in a dialog, its default button | On a surface root, nothing (§3.11). |
| `Tab` / `Shift-Tab` | local | Next / previous stop in the surface ring, wrapping | Subject to Full Keyboard Access (P-5); never leaves the surface. |
| `←` `→` | local | Move within a focused segmented group | Every segmented group in the registry (`bridge-state-*`, `agents-detected`/`agents-none`, `preview-state-*`) is a read-only state view, so there is no live target today. Fixed rule for any future interactive group: one tab stop with roving focus, arrow changes the value immediately. |
| `↑` `↓` | local | Scroll the panel body when the root has focus | A focused switch or button does not consume them, so the body still scrolls. |
| `Space` | local | Toggle the focused switch; press the focused button | `settings-accessibility-toggle` is a button, not a switch: Space presses it, opens the service-returned System Settings pane and starts the guide panel (§3.3); `permissions-apply` in the guide panel terminates and relaunches Anton-CU. |
| `⌘,` | local + menu ("Settings…") | Push `08` from any panel route | From a floating surface it opens the panel first, then pushes `08`; never stacks a duplicate. |
| `⌘W` | local + menu ("Close Window") | **Hide** the key surface | Not quit: the service, a recording and in-flight work continue. |
| `⌘Q` | menu only ("Quit Anton-CU") | Terminate the shell | Never bound locally; the panel passes it through so it reaches the frontmost app. Quit is also reachable from the dashboard footer `quit` button (`host:quit`, §3.1; RC-05 resolved by RE12 `RT164`, 2026-12-28). |

Why `⌘Q` is menu-only: if the panel intercepted it, a user pressing "quit" in the app they are looking at
would terminate Anton-CU's shell — the accident a non-activating panel must not cause. `⌘Q` stays
reachable while Anton-CU is active, which is rare for an accessory; RE12 `RT164` (2026-12-28) resolved
the gap with the registered footer Quit button (`quit` → `host:quit`) instead of binding a chord.
No chord is bound to a destructive action: not `⌘W` (hide), not `⌘Q` (quit), nothing on Stop, Discard or
the discard confirmation. No chord is global either — no `RegisterEventHotKey`, no event tap, no `CGEvent`
post — so the app cannot collide with another app's shortcut.

### 4.1 Multi-state actions

One control carries several labels when it is the only entry point for a sequence. `settings-check-updates`
is one three-press button whose one key, `settings.check-updates`, holds three labels in order:
`Check for updates` → `Download update` → `Apply update`. The registry's `activity-idle` gate is what
makes that safe — the button is enabled in `idle`, `available`, `up-to-date` and `failed`, the states
where nothing is running, and disabled in `checking`, `verifying` and `applying`, so a second Return
cannot start a step the first one began. The label follows the state and the staged flag: press 1
sends `update.check` and the `available` reply caches the payload and makes the label `Download update`;
press 2 sends `update.prepare` (state `verifying`) and the reply's additive
`{"ok":true,"state":"available","staged":true}` makes the label `Apply update`; press 3 spawns the
short-lived `anton-cu update` helper (state `applying`). A failed `update.prepare` retains the cached
payload, so the next press retries `update.prepare` without re-running `update.check`. A live recording
or an in-flight operation does not disable it; pressing `Apply update` there makes the helper return
`update_blocked_recording` / `update_blocked_operation`, and the button reports the blocked sentence
from [`UI-COPY-DECK.md`](UI-COPY-DECK.md) §4.2 on `update-state` instead of applying, staying enabled
with `staged` intact. `update-state` narrates the same steps with the existing `state.update.*` copy,
and no other control starts a download or an apply.

## 5. Dialogs

Three modal surfaces, all an in-window scrim over their host (`mockups/src/styles.css:633-649`;
`mockups/src/components/ui.tsx:309-321`) and all hiding the host content from accessibility while open — a
scrim that blocks only the pointer is not modal for VoiceOver. Only one dialog is open at a time:
`safari-setup-done` closes the Safari setup dialog and opens the Restart Safari dialog locally.

### 5.1 Safari setup — `safari-setup-dialog`

Presented inside the panel when `open-safari-setup` activates, or locally when `toggle-safari-mcp`
turns on while Safari automation is not already verified `Enabled`
(`mockups/src/screens/01-panel-dashboard.tsx:135-146`, `253-334`). Its title is **Enable Safari
automation**; the steps, Open Safari Settings, the optional command hint and Copy command are inside.

| Item | Behaviour |
|---|---|
| Initial focus | `safari-setup-done` ("I've enabled it"), the dialog's non-destructive primary. |
| Ring | `safari-setup-done` → `close-safari-setup` → `open-safari-settings` → `copy-safaridriver-enable`, wrapping; nothing outside is reachable. `safari-automation-steps` and `safari-driver-optional` are read-only list/text, not tab stops. |
| `Return` | Activates the focused button; on the dialog root, `safari-setup-done`. |
| `Escape` | `close-safari-setup` (Close). |
| `close-safari-setup` | Closes the dialog; changes nothing else, leaves the toggle as it is. |
| `safari-setup-done` | Closes the setup dialog, sets the shell's restart-pending note with the Safari `launchDate` baseline, and opens the Restart-Safari dialog locally — never from a wire error code. |
| `open-safari-settings` | Opens Safari Settings (`host:open-safari`); no wire call. |
| `copy-safaridriver-enable` | Copies exactly `/usr/bin/safaridriver --enable` to the clipboard (`copy:safaridriver-enable`) and announces `Copied` or `Could not copy`; never opens Terminal, never runs the command, never uses `sudo`. |
| Focus restore | `open-safari-setup`, or `toggle-safari-mcp` when the switch opened the dialog. |
| Close X | The mockup's `Dialog` renders an unfrozen close button (`mockups/src/components/ui.tsx:327`). The shell ships **no** extra unregistered close affordance; `close-safari-setup` is the registered close control. |

### 5.2 Restart Safari — `restart-safari-dialog`

Presented inside the panel locally when `safari-setup-done` closes the Safari setup dialog
(`mockups/src/screens/01-panel-dashboard.tsx:334-360`). It is not triggered by a wire error code;
the shell owns the restart-pending note and the Safari `launchDate` baseline.

| Item | Behaviour |
|---|---|
| Initial focus | `check-safari-restart`, the dialog's primary and non-destructive: it re-reads the launch date, resets the badge and closes. |
| Ring | `check-safari-restart` → `dismiss-restart-safari` → `open-safari`, wrapping; nothing outside is reachable. |
| `Return` | Activates the focused button; on the dialog root, `check-safari-restart`. |
| `Escape` | `dismiss-restart-safari` (Later); focus returns to `open-safari-setup` (or `toggle-safari-mcp` when the switch started the chain). |
| `dismiss-restart-safari` | Closes, leaves the toggle on, clears the restart-pending note, changes nothing else. |
| `check-safari-restart` | Closes, resets the badge to `Not verified`, re-reads the Safari launch date (`host:relaunch-check`); it does not probe (`mcp.safari.check` is user-initiated only). |
| `open-safari` | Closes and opens Safari — the only action here that reaches another app, so never the default. |
| Focus restore | `open-safari-setup`, or `toggle-safari-mcp` when the switch started the chain; the originating `safari-setup-done` closed with the setup dialog. |
| Close X | The mockup's `Dialog` renders an unfrozen close button (`mockups/src/components/ui.tsx:327`). The shell ships **no** extra close affordance; a fourth control with no id would duplicate `dismiss-restart-safari`. |

### 5.3 Discard recording — `cancel-discard` / `confirm-discard`

Presented as a separate floating card above the pill when `discard-recording` activates — outside
the 319 × 42 pill (`mockups/src/screens/06-recording-hud.tsx:72-105`; width 360, positioned above
the pill per `docs/ui/UI-GEOMETRY.md` §6.1; the mockup opens it by default at line 6, a mockup
convenience, not the product default).

| Item | Behaviour |
|---|---|
| Initial focus | `cancel-discard` (Keep recording). The destructive button is never the initial focus. |
| Ring | `cancel-discard` → `confirm-discard`, wrapping, inside the HUD only. |
| `Return` | Activates the focused button; on the dialog root, `cancel-discard`. |
| `Escape` | Cancels, same as `cancel-discard`. |
| `confirm-discard` | Deletes irreversibly, stops the session, removes the HUD; focus goes to the app the user was working in. |
| `cancel-discard` | Returns to the active HUD with the timer running; focus returns to `discard-recording`. |
| Non-key guard | If the HUD is not key the confirmation accepts no keys at all — a `Return` in the user's frontmost app must never discard a recording. |
| VoiceOver | `confirm-discard` carries the destructive trait ("Discard recording, button, destructive") and its hint says the recording cannot be recovered. |

### 5.4 Rules for all dialogs

1. **Focus trap.** The host ring is replaced, not extended, and the host content is `accessibilityHidden`, so VoiceOver cannot reach behind the scrim.
2. **Focus restore.** On dismissal focus returns to the presenting control (or the stable trigger that opened a replaced dialog, `open-safari-setup` / `toggle-safari-mcp`) — not the surface root, not the route's first control.
3. **Escape always cancels,** never confirms, and never cascades to close the panel while a dialog is open.
4. **One default button,** never the destructive one.
5. **Destructive action rule.** A destructive control is never the default button, never the initial focus, has no chord, requires activation on the control itself, states the irreversible consequence in its own copy, and carries the destructive trait for VoiceOver.
6. **No dialog without a host.** All three are in-window; the app never presents an app-modal `NSAlert`, which would activate the app and steal focus (P-4).

## 6. VoiceOver

### 6.1 Rules

- **Label is human copy, never an identifier.** Spoken text is the visible copy or its copy-deck value;
  `anton-cu.…` never reaches speech. An icon-only control takes its label from the copy key
  (`mockups/src/components/ui.tsx:88-98`).
- **Value carries state, not identity.** A switch's value is On/Off, a status row's value is its state
  text, a copy button's value is its copy state; no id gains a suffix, index or state name
  (`docs/UI-CONTRACT.md:79-80`).
- **Hints only where the action is not obvious** — one clause, never a restatement of the label, never a
  warning that belongs in visible copy.
- **Decorative icons are hidden.** Glyphs inside `row__icon`, `status-row__icon`, the agent monograms, the
  HUD record dot and grip artwork are `aria-hidden` in the mockups
  (`mockups/src/components/ui.tsx:182`, `211`, `243`; `mockups/src/screens/06-recording-hud.tsx:48`) and
  must be `.accessibilityHidden(true)`. Only an icon that is a control's entire visible content (chevron,
  close) contributes to its label string.
- **Composite rows.** A row with **no** focusable descendant — status, privacy, security, provenance and
  onboarding permission rows — is `.accessibilityElement(children: .combine)`: title, subtitle and state
  read as one element carrying the container's id. A row **with** a focusable descendant — agent rows, the
  desktop-access and launch-at-login rows — is `.accessibilityElement(children: .contain)`, so the control
  stays its own element and the container's id names a group that takes no action. On an agent row the
  group's title is what distinguishes its `Copy setup` button from the three others, so the button's own
  label stays the same string every time.
- **State views are not controls.** `status`+`segment` rows expose no press action and take no focus, but
  keep their ids and report `Selected` / `Not selected`.
- **Announcements are not focus moves.** A state change posts an announcement; it never moves focus and
  never makes a surface key.
- **Reading order is visual order** — top to bottom, panel header before body. The tab order in §3 is a
  keyboard concern and may differ; the header gear is the example.

The table covers every registered control, grouped by role within each screen; §3 gives the tab order.
Ids sharing a row are identical in role, value pattern and hint, with labels in id order; "Group (combine)"
and "Group (contain)" name the composite-row rule above.

Five spoken labels have no visible text of their own to inherit, so each has an explicit `.a11y` key in the
copy deck: `panel.safari-mcp-status.a11y` (`Safari MCP status`), `settings.update-state.a11y`
(`Update status`), `recording.timer.a11y` (`Elapsed time`), `onboarding.finish.a11y` (`Finish & apply`, on both
`permissions-finish` and `permissions-apply`) and `onboarding.settings.a11y` (the System Settings
destination). Every hint in the table below is a catalog
string too; the keys are `hint.<screen>.<testid>` when the catalog lands with RE6, so no hint is hard-coded
in Swift.

### 6.2 Labels, values and hints, per control

| Screen | id | Role | Label | Value | Hint |
|---|---|---|---|---|---|
| 01 | `panel-dashboard` | Group | Anton-CU | Local desktop control | — |
| 01 | `security-line` | Static text | Local only — nothing leaves this Mac | — | — |
| 01 | `toggle-computer-apps` | Switch | Computer apps | On / Off | Lets Anton-CU operate apps on this Mac |
| 01 | `open-computer-apps` | Button | Open Computer apps | — | Shows the Computer apps route |
| 01 | `toggle-browser-connection` | Status (badge) | Browser bridge | Not set up / Connected | Presentation only; no connection is started |
| 01 | `open-browser-bridge` | Button | Open Browser bridge | — | Shows the Browser bridge route |
| 01 | `toggle-safari-mcp` | Switch | Use Safari MCP | On / Off | Writes Safari MCP entries for the agents below; opens the Safari setup dialog when automation is not enabled |
| 01 | `safari-mcp-status` | Static text | Safari MCP status | Off — no agent configuration is written. / Added to Claude Code, Codex, Gemini and Kimi Code. Safari automation is enabled in Safari Settings; restart Safari when prompted. | — |
| 01 | `safari-automation-status` | Static text | Safari automation | Not verified / Checking… / Disabled / Enabled / Unknown | Updates live |
| 01 | `check-safari-automation` | Button | Check status | Idle / Checking… | Asks the service to verify Safari automation; never opens Terminal |
| 01 | `open-safari-setup` | Button | Set up | — | Opens the Safari setup dialog |
| 01 | `safari-setup-dialog` | Dialog | Enable Safari automation | Open / Closed | Modal; Escape chooses Close |
| 01 | `close-safari-setup` | Button | Close | — | Closes the Safari setup dialog |
| 01 | `safari-setup-done` | Button | I've enabled it | — | Closes setup and opens the Restart Safari dialog |
| 01 | `safari-automation-steps` | List | Safari automation setup steps | Three items | Read as a list; not focusable; paths and commands are literal |
| 01 | `open-safari-settings` | Button | Open Safari Settings | — | Opens Safari Settings |
| 01 | `safari-driver-optional` | Static text | Optional: if Safari's checkbox doesn't stick, paste `/usr/bin/safaridriver --enable` into Terminal and enter your administrator password. Anton-CU never opens Terminal for you. | — | Optional command hint; copy-only, never opens Terminal |
| 01 | `copy-safaridriver-enable` | Button | Copy command | Idle / Copied / Error | Copies `/usr/bin/safaridriver --enable`; never opens Terminal or runs the command |
| 01 | `agent-claude`, `agent-codex`, `agent-gemini`, `agent-kimi` | Group (contain) | Claude Code / Codex / Gemini / Kimi Code | Enabled. Restart your agent to use it. / Installed on this Mac | — |
| 01 | `toggle-agent-claude`, `toggle-agent-codex`, `toggle-agent-gemini`, `toggle-agent-kimi` | Button | Copy setup | Copied / Could not copy | Copies that agent's MCP setup; writes no configuration |
| 01 | `open-agent-connections` | Link | Set up | — | Opens Agent connections |
| 01 | `restart-safari-dialog` | Dialog | Restart Safari to finish enabling Safari automation | — | Modal; Escape chooses Later |
| 01 | `dismiss-restart-safari` | Button | Later | — | Closes this and leaves the toggle on |
| 01 | `check-safari-restart` | Button | Check Again | — | Re-reads Safari's launch date and resets the badge; does not probe |
| 01 | `open-safari` | Button | Open Safari | — | Opens Safari so it picks up the setting |
| 01 | `grant-permissions` | Button | Grant permissions | — | Hides the panel, opens the first unmet System Settings pane and shows the permissions guide |
| 01 | `open-settings` | Button | Settings | — | Opens Settings and About |
| 01 | `check-updates` | Button | Check for updates | Idle / Checking… / Update available / Up to date / Failed | Checks GitHub Releases; never in the background |
| 01 | `quit` | Button | Quit Anton-CU | — | Quits Anton-CU; the accessibility identifier is not spoken |
| 02 | `computer-apps` | Group | Computer apps | Let Anton-CU operate apps on this Mac | — |
| 02 | `toggle-desktop-access` | Switch | Desktop access | On / Off | Off blocks new requests; work in progress finishes safely |
| 02 | `permission-accessibility` | Group (combine) | Accessibility | Granted / Missing | Click, type and scroll in app interfaces |
| 02 | `permission-screen-recording` | Group (combine) | Screen Recording | Granted / Missing | Read the screen to identify where to act |
| 02 | `permission-input-monitoring` | Group (combine) | Input Monitoring | Not required / Granted / Missing | Only needed by listeners that observe global input |
| 02 | `open-accessibility-settings`, `open-screen-recording-settings` | Button | Open Settings | — | Opens Accessibility / Screen Recording in System Settings, in id order; `open-accessibility-settings` resolves its pane through `permissions.guide{kind:"accessibility"}` and opens the service-returned pane (`system_app_protection_override` on macOS 27.3 and later, opened via `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`; `accessibility` below 27.3; `privacy_and_security_root` only as the parse-failure fallback), while `open-screen-recording-settings` opens its pane directly |
| 02 | `security-line` | Static text | Screens and app content stay on this Mac | — | — |
| 02 | `check-updates` | Button | Check for updates | Idle / Checking… / Update available / Up to date / Failed | Checks GitHub Releases; never in the background |
| 03 | `onboarding-card` | Group | Enable Anton-CU Computer Use | — | — |
| 03 | `onboarding-guide` | Group | System Settings · Privacy & Security · Accessibility (macOS 27.3+: System Settings · Privacy & Security · System & App Protection Override) | — | Static guide of the service-returned pane; not interactive |
| 03 | `close-onboarding` | Button | Close | — | Dismisses the guide without changing permissions |
| 03 | `onboarding-permission-accessibility` | Group (combine) | Accessibility | Granted / Missing | — |
| 03 | `onboarding-permission-screen-recording` | Group (combine) | Screen Recording | Granted / Missing | Turning it on may require relaunching Anton-CU |
| 03 | `settings-accessibility-toggle` | Button | Allow Anton-CU in Accessibility (macOS 27.3+: Add Anton-CU in System & App Protection Override) | — | Opens the service-returned System Settings pane and starts the guide panel; the app never writes the permission |
| 03 | `permissions-turned-on` | Button | I've turned it on | Idle / Checked | Step 1 of 2; reads the current permission state |
| 03 | `permissions-finish` | Button | Finish & apply | Checked / Applied | Step 2 of 2; applies the result and finishes |
| 03 | `guide-close` | Button | Close | — | Closes the guide panel and returns to the previous route |
| 03 | `guide-step-accessibility` | Static text (step) | Accessibility | Pending / Current / Complete | Guide step indicator; read-only |
| 03 | `guide-step-screen-recording` | Static text (step) | Screen Recording | Pending / Current / Complete | Guide step indicator; read-only |
| 03 | `guide-step-done` | Static text (step) | Done | Pending / Current / Complete | Guide step indicator; read-only |
| 03 | `guide-hint` | Static text | In the Accessibility list, turn on the switch for Anton-CU. … / In System Settings ▸ Privacy & Security ▸ System & App Protection Override … / In the Screen Recording list, turn on the switch for Anton-CU. … / Permissions applied. … | — | Phase hint; updates live (below macOS 27.3 / macOS 27.3 and later variants) |
| 03 | `guide-app-drag` | Button (drag row) | Drag Anton-CU into the Accessibility list above, then turn on its switch. | — | Below macOS 27.3 and before Done only: drag the 48 × 48 app icon into the Settings list; no keyboard drag equivalent |
| 03 | `guide-app-choose` | Status (row) | Anton-CU · + → Choose App — Use + and Choose App in System & App Protection Override to select Anton-CU, then enable it. | — | macOS 27.3 and later and before Done only; informational, no drag affordance |
| 03 | `guide-status` | Static text | Waiting for the Accessibility switch to be turned on. / Accessibility is on. / Waiting for the Screen Recording switch to be turned on. / Screen Recording is on. Choose Finish & apply to relaunch Anton-CU. / Permissions applied. … | — | Status line while the guide panel is visible; updates live |
| 03 | `permissions-apply` | Button | Finish & apply | — | Screen Recording phase only; terminates and relaunches Anton-CU so the Screen Recording grant takes effect |
| 04 | `browser-bridge` | Group | Browser bridge | Optional. No bridge is built in this release. | — |
| 04 | `bridge-state-not-installed`, `bridge-state-verifying`, `bridge-state-connected`, `bridge-state-failed` | Static text | Not installed / Verifying / Connected / Failed | Selected / Not selected | Browser bridge state; read-only |
| 04 | `choose-chrome` | Button | Chrome | Selected / Not selected | Selects Chrome for this view; writes nothing |
| 04 | `choose-edge` | Button | Microsoft Edge | Selected / Not selected | Selects Edge for this view; writes nothing |
| 04 | `install-extension`, `continue-verification`, `pin-extension`, `reinstall-extension`, `retry-connection`, `open-advanced-settings` | Button (disabled) | Install from GitHub Releases / Continue / Pin to toolbar / Reinstall / Retry / Open advanced settings | Disabled | Display only; this build installs no extension |
| 04 | `safari-support` | Group (combine) | Safari, Apple's Safari MCP server | Setup required | Pointer only; Anton-CU does not bundle it |
| 04 | `safari-setup-steps` | List | Safari setup steps | Five items | Read as a list; not focusable; the fifth is the optional `/usr/bin/safaridriver --enable` command |
| 04 | `open-safari-settings` | Button | Open Safari Settings | — | Opens Safari Settings |
| 04 | `copy-safari-setup` | Button | Copy setup steps | Idle / Copied / Error | Copies the five steps |
| 04 | `safari-driver-optional` | Static text | Optional: if Safari's Developer checkbox doesn't stick, paste this command into Terminal and enter your administrator password: `/usr/bin/safaridriver --enable` | — | Optional command hint; copy-only, never opens Terminal |
| 04 | `copy-safaridriver-enable` | Button | Copy command | Idle / Copied / Error | Copies `/usr/bin/safaridriver --enable`; never opens Terminal or runs the command |
| 04 | `local-service-address` | Status (text) | Local service address | Not available in this build | No browser bridge, extension or loopback service is built in this release |
| 04 | `security-line` | Static text | No browser bridge, extension or loopback service is built in this release | — | — |
| 04 | `check-updates` | Button | Check for updates | Idle / Checking… / Update available / Up to date / Failed | Checks GitHub Releases; never in the background |
| 05 | `agent-connections` | Group | Agent connections | Give a local agent access to Anton-CU | — |
| 05 | `agents-detected`, `agents-none` | Static text | Detected / None | Selected / Not selected | Agent detection state; read-only |
| 05 | `agent-claude`, `agent-codex`, `agent-gemini`, `agent-kimi` | Group (contain) | Claude Code / Codex / Gemini / Kimi Code | Enabled. Restart your agent to use it. / Installed on this Mac | — |
| 05 | `agent-other` | Group (combine) | Other agent | Not detected | Use the MCP setup below for any other MCP client |
| 05 | `toggle-agent-claude`, `toggle-agent-codex`, `toggle-agent-gemini`, `toggle-agent-kimi` | Button | Copy setup | Copied / Could not copy | Copies that agent's MCP setup; writes no configuration |
| 05 | `rescan-agents` | Button | Rescan | Idle | Looks for supported agents again |
| 05 | `copy-mcp-command` | Button | Copy command | Idle / Copied / Error | Copies the stdio command |
| 05 | `copy-mcp-json` | Button | Copy JSON | Idle / Copied / Error | Copies the JSON block |
| 05 | `check-updates` | Button | Check for updates | Idle / Checking… / Update available / Up to date / Failed | Checks GitHub Releases; never in the background |
| 06 | `recording-hud` | Group | Recording controls | Recording / Discard confirmation | — |
| 06 | `hud-grip` | Button | Move recording controls | — | Drag, or use the arrow keys, to move the recording controls |
| 06 | `recording-timer` | Static text | Elapsed time | 00:00 … | Announces on change, not per second |
| 06 | `stop-recording` | Button | Stop recording | — | Stops and saves the recording on this Mac |
| 06 | `discard-recording` | Button | Discard recording | — | Asks before deleting the recording |
| 06 | `cancel-discard` | Button | Keep recording | — | Returns to the recording |
| 06 | `confirm-discard` | Button (destructive) | Discard recording | — | Deletes the recording; it cannot be recovered |
| 07 | `preview-window` | Group | Operation preview | Safari — ‹target window title› | Local preview; frames stay on this Mac |
| 07 | `preview-close` | Button | Close preview | — | Closes the preview; the operation continues |
| 07 | `preview-state-waiting`, `preview-state-live`, `preview-state-unavailable` | Static text | Waiting / Live / Unavailable | Selected / Not selected | Preview state; read-only |
| 07 | `preview-retry` | Button | Retry | — | Requests frames again |
| 07 | `preview-retry-paused` | Button | Retry | — | Retries the paused preview |
| 07 | `preview-paused` | Group | Paused preview | Paused | Registered on `07` (G-07); container only, not a tab stop |
| 08 | `settings-updates` | Group | Settings & About | Anton-CU 0.1.0-dev | — |
| 08 | `toggle-launch-at-login` | Switch | Launch at login | On / Off | Starts the menu-bar app when you sign in |
| 08 | `choose-language` | Button | Choose (accessibility label: Choose language) | English | Chooses the display language; appears only when more than one language is installed |
| 08 | `settings-check-updates` | Button | Check for updates / Download update / Apply update | Idle / Checking… / Update available / Verifying / Applying / Failed / Up to date | One three-press action for check, prepare/download and apply (§4.1); the additive `staged:true` reply selects the `Apply update` label; nothing is downloaded without it |
| 08 | `update-state` | Static text | Update status | Up to date / Checking… / Update available / Verifying / Applying / Failed / `state.update.blocked-recording` / `state.update.blocked-operation` | Also announced on change using the existing `state.update.*` copy (§6.3); the spoken label is `settings.update-state.a11y` |
| 08 | `privacy-telemetry`, `privacy-cloud`, `privacy-loopback` | Group (combine) | Telemetry / Cloud services / Network listeners | None, by design / None / Loopback only | No analytics or usage data; no accounts or relays; no wildcard bind or LAN discovery |
| 08 | `provenance-row` | Group (combine) | Provenance | Version 0.1.0-dev, local build | Original 0.7.6 study; MIT |
| 08 | `open-security` | Link | Open Security & privacy | — | Opens the local-only posture view |
| 09 | `security-local-only` | Group | Security & privacy | Local only by design | Read-only |
| 09 | `security-row-telemetry`, `security-row-cloud`, `security-row-loopback`, `security-row-remote`, `security-row-recording` | Group (combine) | No telemetry / No cloud services / Loopback only / No remote clients / Recording is opt-in | Yes | — |
| 09 | `permission-accessibility`, `permission-screen-recording` | Group (combine) | Accessibility / Screen Recording | Granted / Missing | — |
| 09 | `permission-input-monitoring` | Group (combine) | Input Monitoring | Not required / Granted / Missing | — |
| 09 | `bridge-loopback`, `bridge-token`, `bridge-cloud` | Group (combine) | Loopback only / Per-install token / No cloud side panel | Yes | Intended posture only; no browser bridge, extension or loopback service is built in this release |

A `04` display-only button is announced "dimmed" with its hint and never as available.
`permission-accessibility` and `permission-screen-recording` exist on `02` and `09`; the screen scope
(`anton-cu.security-local-only.…`) keeps them distinct. The consent card in
`mockups/src/screens/06-recording-hud.tsx:10-37` has no ids and is not shipped as a control; its content
belongs to the HUD group label and the start announcement.

### 6.3 State announcements

Update announcements reuse the existing `state.update.*` copy from
[`UI-COPY-DECK.md`](UI-COPY-DECK.md) §4.2 — the spoken text is the localized value for the state
key, with no separate announcement strings. The badge announces one change per transition.

| Event | Announcement |
|---|---|
| Safari automation → `Checking…` | "Safari automation, checking" |
| → `Enabled` / `Disabled` | "Safari automation, enabled" / "Safari automation, disabled. Safari automation is not enabled in Safari Settings." |
| → `Unknown` / `Not verified` | "Safari automation, unknown. The check could not confirm Safari's setting." / "Safari automation, not verified" |
| Recording starts | "Recording started. Keystrokes, clicks and window content stay on this Mac." |
| Recording stops / discarded | "Recording stopped. The recording is saved on this Mac." / "Recording discarded." |
| Update → `checking` | `state.update.checking`: "Checking for updates…" |
| Update → `available` | `state.update.available`: "Update available" |
| Update → `verifying` | `state.update.verifying`: "Verifying download" |
| Update → `applying` | `state.update.applying`: "Applying update" |
| Update blocked → `blocked-recording` / `blocked-operation` | `state.update.blocked-recording`: "Recording in progress. Stop the recording, then choose Apply update." / `state.update.blocked-operation`: "An operation is in progress. Choose Apply update when it finishes." |
| Update → `failed` / `up-to-date` | `state.update.failed`: "Update failed" / `state.update.up-to-date`: "Up to date" |
| Agent entry written | "‹Agent› is configured. Restart the agent to use it." |
| Agent write conflict | "‹Agent› already has a different Anton-CU entry. It was left unchanged." Also visible in `safari-mcp-status`. |
| Copy succeeded / failed | "Copied" / "Could not copy. Select the text and copy it manually." (`mockups/src/screens/05-agent-connections.tsx:202-206`) |

Announcements are queued, not stacked: one per transition, and a burst of four agent results announces the
count first ("Four agents checked. One conflict.") with detail on demand.

## 7. Pointer, hover and drag

**Hover is supplemental.** Rows tint (`mockups/src/styles.css:430-432`), buttons and icon buttons deepen one fill step (`:264`, `:321`), the HUD's buttons brighten (`:896-906`). None of it carries meaning: every state is also text, every control is drawn at rest, and the shell must not reveal a control, an essential tooltip, or a row action on hover.

**The row is not the hit target; the chevron is.** On `01` the Computer apps row pairs a switch with a separate chevron link (`mockups/src/screens/01-panel-dashboard.tsx:92-101`) and the Browser bridge row pairs a status badge with one (`:112-120`); on `08` the Security row pairs a status row with one (`mockups/src/screens/08-settings-updates.tsx:144-160`). The shared `Row` has no click handler at all (`mockups/src/components/ui.tsx:167-192`) and the shell must not add one: a whole-row click makes a switch's own click ambiguous and turns a reading surface into a navigation target. A switch is its own hit target and is drawn at rest (`mockups/src/styles.css:326-359`).

**Drag exists in three places.** `hud-grip` moves the pill — grab cursor (`mockups/src/styles.css:853-861`), arrows nudge it (8 pt, Shift 1 pt), and the origin persists across launches in `UserDefaults` (`recordingHud.origin.x` / `recordingHud.origin.y`), restored clamped to the visible frame. `preview-window` moves via its title bar, not the whole window, so the canvas keeps frame and text interaction (`mockups/src/screens/07-operation-preview.tsx:218`). On macOS below 27.3 the guide panel's app row (`guide-app-drag`, `AppDragSourceView`) drags the Anton-CU bundle into the System Settings permission list: an `NSDraggingSource` view whose pasteboard item is the bundle file URL (`.fileURL`), with a 48 × 48 app icon (`NSWorkspace.shared.icon(forFile:)`) and the copy/link/generic drag-operation mask; while the drag runs the guide panel passes mouse events through and orders itself back, restoring both at the end (`draggingSession(_:willBeginAt:)` / `endedAt:`). On macOS 27.3 and later the row is informational (`guide-app-choose`) and offers no drag affordance — the copy points at `+` → **Choose App** instead. Nothing else drags: the panel is not draggable or resizable, neither the card nor the guide panel itself is draggable or resizable, and selection in a code block is a text drag.

**Cursors.** Link/button convention on buttons, links, switches, segments and HUD buttons (`mockups/src/styles.css:236`, `259`, `318`, `335`, `377`, `893`); open hand, then closed hand while dragging, on `hud-grip` (`:859`) and on the guide panel's app row below macOS 27.3; I-beam in code blocks; arrow on rows, status rows, cards, panel background and panel edges (no resize affordance, because it does not resize).

**No hidden gestures.** No double-click action, no right-click menu, no long-press, no modifier-scroll; right-click does nothing anywhere, and the only context menu is the system text menu in a text field. **Scroll:** only the panel body scrolls (`mockups/src/styles.css:204-208`); header, footer, HUD, preview title bar and card title do not, and the app adds no custom scrolling or snap.

## 8. Multi-display and window clamping

**Anchor from the status item's screen** — `statusItem.button?.window?.screen ?? NSScreen.main`, never the screen under the pointer. The anchor rect is the status-item button's frame in screen coordinates. Place the panel's right edge on the status item's trailing edge and its top at `visibleFrame.maxY`: `x = min(statusItemTrailingEdge − width, visibleFrame.maxX − 8)`, floored at `visibleFrame.minX + 8`; `top = visibleFrame.maxY` (no canvas gap). The mockups' 1280×800 canvas offsets are screenshot framing, not the app.

**Clamp to `visibleFrame`.** Clamp x and y into `screen.visibleFrame.insetBy(dx: 8, dy: 8)`. Clamp, do not centre: a panel that would hang off a narrow display shifts inward instead of jumping to centre. If the width exceeds the visible width, cap it and scroll the body; if the route height exceeds the visible height, cap it and scroll. Per-route heights live in `UI-GEOMETRY.md`.

**Recompute on everything that can invalidate the anchor:** `didChangeScreenParametersNotification` (resolution, scale, arrangement, menu-bar height); `NSWindow.didChangeScreenNotification` (the anchor window migrated); a status-item button frame change (notch, menu-bar overflow, Stage Manager); `NSWorkspace.activeSpaceDidChangeNotification`; and display wake. Recompute is re-anchor plus re-clamp — it never changes the route, the scroll position or the focus.

**No `NSEvent.mouseLocation` for a hotkey open.** The pointer may be on another display, stale after a wake, or nowhere near the status item. A shell-initiated open anchors from the status item's screen, so the panel appears where the user will look; a click-driven open uses the button's frame too. The pointer is never an input to placement. A service-initiated open is not implemented (`RE6-O6`).

**Floating surfaces.** The HUD persists its origin in `UserDefaults` under `recordingHud.origin.x` and `recordingHud.origin.y`, written after a nudge, a grip drag and a content-size change; on launch it restores the saved origin clamped to the visible frame via `RecordingHudGeometry.clamped` (with the anchor size), and when no origin is saved it anchors bottom-centre of `NSScreen.main.visibleFrame`. The preview stack anchors top-right of the display holding the target app's focused window, falls back to the main screen, offsets each additional preview by 4 pt, and is capped at 320 pt wide. Both clamp before ordering on screen and re-clamp on the same notifications as the panel, so neither can land entirely off-screen.

**Guide panel tracking.** While the guide panel is visible, `SettingsWindowTracker` polls about 30 times a second (33 ms cadence, design choice) and repositions the panel on every tick. It finds the System Settings window from `CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)` by matching the window owner PID whose `NSRunningApplication.bundleIdentifier` is `com.apple.systempreferences`, and reads only `kCGWindowBounds`; it never reads `kCGWindowName` and requires no Accessibility or Screen Recording grant. The panel docks 16 pt to the left or right of the Settings window — whichever side has more room inside that screen's `visibleFrame`, with a tie choosing the right — top-aligned with the window and clamped inside the visible frame (never below); the screen is the one containing the window's centre (the primary screen drives the Core Graphics flip height); when no Settings window is on screen — or it is off every display — the panel is centred in the main screen's visible frame. Tracking starts on show and stops on hide, close and Done.

## 9. Accessibility audit

### 9.1 The six audit types on macOS

`XCUIApplication.performAccessibilityAudit` is the only automated accessibility gate; the shell enables all
six types macOS supports.

| Audit type | Catches, here |
|---|---|
| `.contrast` | Text and glyphs under the floor: badge copy on tinted fills, HUD white-on-dark labels, muted `row__sub` on a translucent panel, the focus ring against both themes |
| `.elementDetection` | Content that renders but is invisible to accessibility: a SwiftUI control with no accessible element, text drawn as a bitmap, a status view with no label |
| `.hitRegion` | A hit area under the minimum or overlapping: the 28 pt icon buttons, the 22 pt switch, the HUD's 28 pt round buttons, a chevron sharing space with a switch |
| `.sufficientElementDescription` | No label, a label that is only an identifier, or a label that does not describe the control |
| `.action` | A role with no activation action, or one no assistive technology can perform — the six `04` display-only buttons and the `04` status badge are the likely findings |
| `.parentChild` | A hierarchy that misrepresents the UI: a switch nested inside a focusable row, or dialog children still reachable in the host |

`.dynamicType` does not exist on macOS, so no audit covers text scaling; that is a manual check (§9.4), not
a silent pass.

### 9.2 Coverage and allowlists

Run per route per distinct state, not once per app: `01` idle, Safari setup dialog and Restart-Safari
dialog; `02`;
`03` card and guide panel (Accessibility waiting/on, Screen Recording waiting/on, Done, and both app
affordance variants below/at macOS 27.3); `04` all four states; `05` detected and none; `06` recording and confirmation; `07`
waiting, live, unavailable and paused; `08` idle and every update state; `09`. A route captured in one
state proves nothing about the others. Allowlist entries are keyed by `(auditType, accessibilityIdentifier)`
with a written reason and a gap link; `.contrast` may **not** be allowlisted (a contrast failure is a token
fix, not a known issue); a `.hitRegion` entry records the measured size, because "small but usable" is not
a reason; a stale entry whose control disappears fails the suite instead of silently passing.

### 9.3 Absence is not a pass

An audit type not requested, a route not visited, or a state not captured is **not verified** — the suite reports it and the gate fails on an unvisited route. A green audit says nothing about keyboard traversal, focus order, focus visibility, focus restoration, announcement quality or reduced motion; those are §9.4. The snapshot suite (frozen ids, `docs/REQUIREMENTS.md` R-92) proves an identifier exists, not that the element is described, reachable or operable: the two suites are separate gates and neither substitutes for the other.

### 9.4 Manual checklist, per release

1. FKA **on**: Tab all nine routes; §3's order, always-visible focus, no exit from the surface, no disabled stop.
2. FKA **off**: Tab skips non-text controls, the app does not hijack Tab, every essential action stays reachable by pointer and VoiceOver.
3. VoiceOver: §6's labels read as written, no identifier is spoken, one announcement per change, dialog traps read as modal.
4. Dialogs: open and close by pointer, `Escape`, `Return` and Tab plus Space; focus returns to the presenting control.
5. Panel dismissal: click-outside, status-item toggle, `Escape` and `⌘W`; none quits the app or stops a recording.
6. Reduced motion and transparency: no thumb slide, no button scale, no panel animation, opaque panel.
7. Two displays then unplug one: the panel re-anchors and re-clamps without losing route or focus; the HUD and preview come back on screen.
8. Largest system text size: no truncated state label, no clipped badge.

## 10. Residual points

For `UI-GAP-REGISTER.md`; none may be resolved by inventing a control.

1. **Quit reachability — resolved (RT164, 2026-12-28).** The dashboard footer carries the registered
   `quit` button (control `panel-dashboard.quit`), added as the 121st control after `check-updates`
   (the 2026-12-31 permission-guide controls later brought the registry to 130, the zero-FDA Safari
   setup revision later that day brought it to 137, and the 2027-01-01 Anton identity revision
   brought it to 136):
   role `button`, kind `button`, action `host:quit`, copy key `panel.quit`, VoiceOver label
   `Quit Anton-CU` (`a11yLabelKey` `panel.quit`; the identifier `anton-cu.panel-dashboard.quit` is not
   spoken). Pressing it calls `HostActions.quit()` → `NSApplication.shared.terminate(nil)`; it is not
   an interception of `⌘Q`, which stays menu-only. `CopyKeys.all.count` is 312 and the registry is
   9 screens / 136 controls (`01` has 35, `03` has 17, `08` has 10, `09` has 12).
   History: `⌘Q` is menu-only and the app is almost never
   active, so a keyboard-only user could not quit without a pointer; a fix needed a registered entry
   point, not an interception of `⌘Q`; decided 2026-12-27 for implementation in RE12 `RT164`.
2. **`hud-grip` keyboard move — resolved (RT165, 2026-12-28).** The arrow nudge is kept (8 pt per
   press, 1 pt with Shift) **and** the HUD origin persists across launches in `UserDefaults` under
   `recordingHud.origin.x` / `recordingHud.origin.y`; on launch the saved origin is restored clamped
   to the visible frame via `RecordingHudGeometry.clamped` (anchor size), else the HUD anchors
   bottom-centre. The origin is persisted after nudge, grip drag and content fit; the nudge still
   updates it. History: the arrow nudge is this document's decision, not recovered behaviour; decided
   2026-12-27 to keep the nudge and persist the origin in RE12 `RT165`.
3. **Accessibility mirror.** `settings-accessibility-toggle` is a button (role `button`, action
   `host:system-settings`), not a second switch: it opens the pane the service returns for the guide
   variant and starts the guide panel. Below macOS 27.3 that is System Settings ▸ Privacy & Security ▸
   Accessibility; on macOS 27.3 and later the service returns `pane` `system_app_protection_override`
   (Q15 re-resolved in spike 28; `override_pane_verified: true`) opened via
   `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`, with
   the legacy `com.apple.preference.security?…` URL and the `privacy_and_security_root` pane only as
   fallbacks. The service selects the variant and pane, the shell renders them and decides no
   permission, and the broad machine-wide override is never presented as a user path.
4. **Unregistered close affordance.** The Safari setup and Restart-Safari dialogs render an unfrozen
   close X (`mockups/src/components/ui.tsx:327`); the shell must not add an extra unregistered close
   control: the setup dialog has the registered `close-safari-setup` and the restart dialog its three
   buttons (`dismiss-restart-safari`, `check-safari-restart`, `open-safari`). The paused preview
   container is not a gap any more: `preview-paused` is registered on `07` (G-07) and stays a
   container, so it takes no focus and needs no close control of its own.
