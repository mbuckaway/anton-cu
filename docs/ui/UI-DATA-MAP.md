# Anton-CU UI data map

**Status:** frozen with the UI document set. This document answers one question only: **which service
message feeds which control, what the shell itself holds, what it must never write, and how a typed
error becomes user-facing copy.** It does not restate the wire contract or the control inventory; it
points at them.

| Question | Owner |
|---|---|
| What every screen and control is (id, role, kind, states, action, copy key) | [`UI-INVENTORY.md`](UI-INVENTORY.md) (generated) |
| The routes, flows and contract gaps | [`../UI-CONTRACT.md`](../UI-CONTRACT.md) |
| The frozen wire contract: framing, handshake, admin ops, error classes | [`../DESIGN.md`](../DESIGN.md) §6.1–§6.6, §7.1 |
| The RD register, the engine pipeline and the admin tier | [`../ARCHITECTURE.md`](../ARCHITECTURE.md) §1.1, §4.2, §4.3 |
| Which op each route is allowed to call | [`../ARCHITECTURE.md`](../ARCHITECTURE.md) §4.3 |
| Every user-visible string | [`UI-COPY-DECK.md`](UI-COPY-DECK.md) |
| Focus, key equivalents, VoiceOver announcements | [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) |
| Panel/HUD/preview geometry and per-route height | [`UI-GEOMETRY.md`](UI-GEOMETRY.md) |
| The closed control count (**136** after the 2027-01-01 Anton identity revision; 137 after the 2026-12-31 zero-FDA Safari setup revision; 130 after the 2026-12-31 permission-guide controls; 121 after RE12 `RT164`; 120 at the 1.0 lock), and the onboarding flag `G-13` | [`UI-GAP-REGISTER.md`](UI-GAP-REGISTER.md) |

Authority order is [`README.md`](README.md) §"Authority order". Where this document and the wire
contract disagree, the wire contract wins and this document is the bug.

---

## 1. Process and transport

The shell never speaks to a remote party. It is one UDS client of one per-user service started by one
launch agent.

| Element | Value | Owner section |
|---|---|---|
| Process | One per-user launch-agent service, label `io.github.mbuckaway.anton-cu.service`, `RunAtLoad`, no privileged helper, no second process | `../ARCHITECTURE.md` §1.1 RD-2A, §3 |
| Socket | `~/Library/Application Support/AntonCU/runtime.sock`, AF_UNIX stream, mode `0600`, bound by the service itself (no launchd socket activation) | `../DESIGN.md` §6.1 |
| Token | `runtime.token` next to the socket, mode `0600`, 36-byte UUID contents, compared in constant time, never echoed and never logged | `../ARCHITECTURE.md` §1.1 RD-2, §5.3 |
| Frame | 4-byte little-endian body length, then UTF-8 JSON; no tag byte; `snake_case` keys (RD-5A) | `../DESIGN.md` §6.1 |
| Body cap | 8 MiB (8,388,608 bytes). Over-cap behaviour is the service's (re-encode as `response_too_large`, then close). The shell never sends a frame near the cap. | `../DESIGN.md` §6.1 |
| Handshake | `hello` with `protocol:"ANTON-CU-UDS-1"`, `versions:[1]`, `token`; reply carries `session_id`, the 21 `methods` and the 14 `capabilities` | `../DESIGN.md` §6.2 |
| Admin envelope | `type:"admin"`, `admin_version:1`, `op`, `id`, `session_id`, `args`; reply reuses the result envelope (`id`, `ok`, `value`, `error_code`) | `../DESIGN.md` §6.4 |
| Admin gate | Accepted only from peers matching the Anton-CU app identity (RD-4A). A tool-tier agent is refused every op, including `desktop_access.set`, `recording.start` and `update.*`. | `../ARCHITECTURE.md` §4.2 |
| No other transport (shell) | The shell has no TCP, no loopback listener, no XPC, no WebSocket, no server callbacks and no server push. One carve-out, and it is the service's: a user-initiated `mcp.safari.check` spawns `/usr/bin/safaridriver` on an explicit free loopback port and makes a short-lived loopback connection from the service to its own `safaridriver` child on that port; the service binds nothing, carries no user data, and the shell is not involved. The shell itself never listens and never connects. | `../ARCHITECTURE.md` §1.1 RD-2, RD-7, RD-10, §7.2 (R-120); `../DESIGN.md` §6.6 |

Three consequences bind every screen:

1. **Admin, not tools.** The shell sends `admin` messages only. It never sends `invoke`, so it never
   parses an observation, never holds an `approval_token` and never sees a snapshot.
2. **One reply per request.** There is no subscription, push or event stream (`../DESIGN.md` §6.6).
   Everything the panel shows was asked for by the shell.
3. **The service owns state.** The shell's only durable writes are its own `UserDefaults` view state
   (§4). It never writes `~/Library/Application Support/AntonCU/` — not `settings.json`, not
   `desktop-access.json`, not `agent-setup.json`, not the token, not a recording.

## 2. The 16 admin ops

The op set is frozen in `../ARCHITECTURE.md` §4.2 and `../DESIGN.md` §6.4. The last two columns are
this document's contribution: where the shell calls it, and from which control.

| Op | Args | Result | Screen(s) | Controls |
|---|---|---|---|---|
| `status.get` | `refresh_agents?`: bool (true forces fresh agent detection; otherwise the cached per-host report is used) | Runtime version, status, permissions, desktop access, detected agents, recording state, and `update` (currently hard-coded `{"state":"unknown"}` in `admin.rs`; the shell never binds update state from `status.get`: the dashboard badge/footer starts `up-to-date` and follows the `update.check` result, while the settings route drives `update.check`, `update.prepare` and the `anton-cu update` helper) | 01, 02, 05, 08, 09 | `panel-dashboard.toggle-computer-apps`, `panel-dashboard.agent-claude`, `panel-dashboard.agent-codex`, `panel-dashboard.agent-gemini`, `panel-dashboard.agent-kimi`, `panel-dashboard.grant-permissions`, `computer-apps.permission-*`, `agent-connections.agents-detected`, `agent-connections.agents-none`, `agent-connections.agent-*`, `settings-updates.provenance-row`, `security-local-only.permission-*` |
| `settings.get` | — | Effective `{ok:true, launch_at_login, menu_bar_icon, recording_limit_s}` with defaults `true`/`shield`/`1800` when keys or the file are absent; an absent file returns defaults without writing, and a malformed or version-mismatched file is `invalid_request` without rewriting. The shell binds only `launch_at_login`; the wire `menu_bar_icon` field is retained server-side and ignored by the shell (there is no icon chooser) | 08 | `settings-updates.toggle-launch-at-login` |
| `settings.set` | Partial object (`launch_at_login?` bool, `menu_bar_icon?` one of `a-mark`/`shield`/`grid`; at least one key) | Merged effective value in the same `{ok, launch_at_login, menu_bar_icon, recording_limit_s}` shape; preserves `version` and stored `recording_limit_s`; unknown keys (including `recording_limit_s`/`version`) or a malformed file are `invalid_request`. The shell sends only `launch_at_login`; `menu_bar_icon` is retained server-side and ignored | 08 | `settings-updates.toggle-launch-at-login` |
| `permissions.ensure` | `needs_ax`, `needs_screen`, `timeout_ms?` | Current permission values `{ok, accessibility, screen_recording, input_monitoring:"not_required"}`; the service runs the 0.5 s / 240 s waiter and returns on timeout rather than erroring. The shell always sends the **immediate probe** `{needs_ax:false, needs_screen:false}` (no `timeout_ms`): with both wait conditions false the service's `wait_satisfied` is true on the first probe, so the reply returns immediately and never blocks for the 240 s default. The service remains the probe authority; the shell never probes TCC itself | 02, 03 | `permissions-onboarding.permissions-turned-on`, `permissions-onboarding.permissions-finish`, `permissions-onboarding.guide-status` (0.5 s refresh while the guide panel is visible) |
| `permissions.guide` | `kind` | Guide shown with the additive result fields `variant` (`legacy_accessibility` or `system_app_protection_override`) and `pane` (a pane token: `accessibility`, `system_app_protection_override`, or `privacy_and_security_root`; never a raw URL) selected by the service from the OS, plus `permissions` `{state, accessibility, screen_recording, input_monitoring}` (no `full_disk_access`). Below macOS 27.3: `variant` `legacy_accessibility`, `pane` `accessibility`. On macOS 27.3 and later: `variant` `system_app_protection_override` and `pane` `system_app_protection_override` (`override_pane_verified: true`; Q15 re-resolved in spike 28 — the modern Privacy & Security extension anchor opens the System & App Protection Override pane on macOS 27.4, where the Screen Recording pane is titled Screen & System Audio Recording), mapped by the shell to `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`; `privacy_and_security_root` is the recorded fallback only (`override_pane_verified: false`), not the macOS 27.3+ default. The panes are accessibility, system_app_protection_override, privacy_and_security_root and screen_recording — no full_disk_access. The user-facing `grant-permissions` guide start probes first and short-circuits when both required permissions are already granted (nothing opens). No new admin op and `admin_version` stays 1 | 03, 02 | `permissions-onboarding.onboarding-guide`, `permissions-onboarding.settings-accessibility-toggle`, `permissions-onboarding.guide-hint`, `permissions-onboarding.guide-status`, `permissions-onboarding.guide-app-drag`, `permissions-onboarding.guide-app-choose`, `computer-apps.open-accessibility-settings` (macOS 27.3 and later pane resolution) |
| `desktop_access.set` | `enabled` | Persisted value, or a typed write error | 01, 02 | `panel-dashboard.toggle-computer-apps`, `computer-apps.toggle-desktop-access` |
| `preview.get` | `session_id?` | Latest bounded preview frame for the live session, or unavailable; memory only | 07 | `operation-preview.preview-state-live`, `operation-preview.preview-state-waiting`, `operation-preview.preview-state-unavailable`, `operation-preview.preview-retry`, `operation-preview.preview-retry-paused` |
| `mcp.safari.get` | `refresh?`: bool (true forces fresh agent detection; otherwise the cached per-host report is used) | Detected agents and, per agent, `safari-mcp` ownership (`absent` / `equivalent` / `conflict`) and whether the entry is Anton-CU's | 01 | `panel-dashboard.toggle-safari-mcp`, `panel-dashboard.safari-mcp-status` |
| `mcp.safari.set` | `enabled`, `agents?` | Journal id plus per-agent `written` / `already_equivalent` / `removed` / `skipped_absent`, or a typed conflict with a diff and a refusal | 01 | `panel-dashboard.toggle-safari-mcp`, `panel-dashboard.safari-mcp-status` |
| `mcp.safari.check` | — | `disabled` / `enabled` / `unknown` from a user-initiated, FDA-free probe: spawns `/usr/bin/safaridriver` on an explicit free port, polls `GET /status`, sends `POST /session`, and always terminates the driver. Not-configured / `--enable` / authentication stderr or the Allow-remote-automation gate classifies as `disabled`; a session id classifies as `enabled`; a timeout or other answer classifies as `unknown`. It never reads the WebDriver plist, never runs `--enable` and never uses a private API | 01 | `panel-dashboard.safari-automation-status`, `panel-dashboard.check-safari-automation` |
| `recording.start` | `consent:true`, `task_only?` | Session id and start time | **host only** | **none — no UI control**; started by an explicit host action or a consented MCP request (`chrome.recording-start`, `../UI-CONTRACT.md` §5.3) |
| `recording.stop` | `session_id` | Finalised session summary | 06 | `recording-hud.stop-recording` |
| `recording.discard` | `session_id`, `confirm:true` | Directory removed | 06 | `recording-hud.confirm-discard` |
| `recording.status` | — | Live session or idle; the session start time is what the HUD timer counts from | 06 | `recording-hud.recording-hud`, `recording-hud.recording-timer` |
| `update.check` | — | `{ok:true,"state":"available",version,asset_url,sha256,signature_url}` or `{ok:true,"state":"up-to-date"}`; only `User-Agent: anton-cu/<version>` is sent; a failure returns `{ok:false,"state":"failed",error_code,error}` and persists `update-state.json` | 01, 02, 04, 05, 08 | `panel-dashboard.check-updates`, `computer-apps.check-updates`, `browser-bridge.check-updates`, `agent-connections.check-updates`, `settings-updates.settings-check-updates`, `settings-updates.update-state` |
| `update.prepare` | `version`, `asset_url`, `sha256`, `signature_url` | `{ok:true,"state":"available","staged":true}` after signature/checksum verification, staging and journal write, or a refused typed failure | 08 | `settings-updates.settings-check-updates` on its second press (`Download update`), the same control, not a second one (see §2.1) |

Agent detection is cached per host home: repeated `status.get` and `mcp.safari.get` calls reuse the
cached detection report and do not respawn host CLIs (`claude mcp get`, `kimi --version`).
`mcp.safari.set` refreshes detection and invalidates the cache after applying; `mcp.safari.check`
does not touch agent detection. `refresh_agents` / `refresh` are additive optional
booleans (`admin_version` stays 1); a non-boolean value is `invalid_request`.

### 2.1 The shell's action vocabulary is not the op set

`mockups/src/screens/control-spec.json` mixes wire ops with shell verbs in the same `action` field.
Read it as follows, or an engineer will send an op that does not exist.

| Action form | Meaning | Example |
|---|---|---|
| `<op>` where op is in §2 | Admin message, exactly as listed | `desktop_access.set` |
| `nav:<route>` | Shell route push or floating-surface open | `panel-dashboard.open-settings`, `settings-updates.open-security` |
| `copy:<what>` | Clipboard write, no wire call and no Terminal action | `agent-connections.copy-mcp-json`, `panel-dashboard.copy-safaridriver-enable` |
| `open:<pane>` | Open a `x-apple.systempreferences:` pane; the service is not involved and TCC is never written. Exception: `open-accessibility-settings` resolves its pane through `permissions.guide{kind:"accessibility"}` and opens the service-returned `pane` token: Accessibility below macOS 27.3, `system_app_protection_override` on macOS 27.3 and later via the modern `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` URL (spike 28), with the legacy `com.apple.preference.security?…` URL and the `privacy_and_security_root` pane only as fallbacks | `computer-apps.open-screen-recording-settings` |
| `host:<action>` | Shell host capability: LaunchServices activate, open Safari (`host:open-safari`), open/close the local Safari setup dialog (`host:open-safari-setup`, `host:safari-setup-done`), re-read `NSRunningApplication.launchDate` (`host:relaunch-check`), open the service-returned System Settings pane (modern Privacy & Security extension URL first, legacy URL only as fallback), persist the shell-local language preference, terminate the app (`host:quit`), or terminate-and-relaunch it (`host:relaunch`: opens a fresh instance with `createsNewApplicationInstance = true`, then `NSApplication.shared.terminate(nil)` once the new instance is open). The Restart Safari dialog opens locally from `host:safari-setup-done`, not from a wire error code; no `host:` action opens Terminal or runs `--enable` | `panel-dashboard.open-safari-setup`, `panel-dashboard.safari-setup-done`, `panel-dashboard.open-safari-settings`, `panel-dashboard.open-safari`, `panel-dashboard.check-safari-restart`, `permissions-onboarding.settings-accessibility-toggle`, `permissions-onboarding.permissions-apply`, `settings-updates.choose-language`, `panel-dashboard.quit` |
| `state:<name>` | Display-only state segment; no action | `operation-preview.preview-state-live` |
| `dismiss` / `drag` / `rescan` | Local view action. `dismiss` on `guide-close` closes the guide panel, restores the remembered route and re-shows the main panel when the guide hid it (`Presenter.handleGuideAction`); on `close-safari-setup` and `dismiss-restart-safari` it closes the local dialog; `drag` on `guide-app-drag` starts an `NSDraggingSource` session carrying the Anton-CU bundle file URL (below macOS 27.3 only) | `permissions-onboarding.close-onboarding`, `permissions-onboarding.guide-close`, `panel-dashboard.close-safari-setup`, `panel-dashboard.dismiss-restart-safari`, `permissions-onboarding.guide-app-drag` |
| `permissions.finish` | **Not a wire op.** The `checked → applied` step, run in the shell after a final `permissions.ensure` | `permissions-onboarding.permissions-finish` |
| `recording.discard.confirm` | **Not a wire op.** Maps to `recording.discard` with `confirm:true` | `recording-hud.confirm-discard` |

`recording.start` has no control by design: the HUD is a consequence of a consented start, never a
start button. Do not add a `start-recording` id. There is no Terminal-opening action anywhere:
`copy:safaridriver-enable` copies exactly `/usr/bin/safaridriver --enable` to the clipboard, and the
shell never opens Terminal, never runs the command and never uses `sudo`.

`settings-updates.settings-check-updates` is the **single multi-state update action** — one control,
not a check button with a missing apply sibling. It has three presses walking Check for updates →
Download update → Apply update:

1. `idle` / `up-to-date` (first press) — the press sends `update.check` (state `checking`). An
   `available` reply caches the payload `{version, asset_url, sha256, signature_url}` and moves the
   control to its **Download update** label; `up-to-date` clears any pending update; a `failed`
   reply renders `failed` with the error copy.
2. `available`, not yet staged (second press) — the press sends `update.prepare` with the cached
   `version`, `asset_url`, `sha256` and `signature_url` (state `verifying`). The service
   re-verifies the signature and digest, downloads, stages under `$TMPDIR/kimi-cu-upgrade-<UUID>`,
   verifies the app and writes the recovery journal. A reply of
   `{"ok":true,"state":"available","staged":true}` sets the shell's `staged` flag and moves the
   label to **Apply update**; a failure renders `failed`, retains the cached payload, and the next
   press retries `update.prepare` without re-running `update.check`.
3. `staged` (third press) — the press spawns the short-lived `anton-cu update` helper through the
   shell's `UpdateHelperRunner` (no wire op) and renders `applying`. The helper prints one JSON
   line (`{"ok":true}` or `{"ok":false,"error_code":"..."}`). On `ok` the shell refreshes
   `status.get`, clears the pending/staged update and renders `up-to-date`. The helper's
   `update_blocked_recording` / `update_blocked_operation` codes render the existing
   `state.update.blocked-recording` / `state.update.blocked-operation` copy on `update-state`
   while keeping the staged payload and the enabled **Apply update** label; other helper failures
   render `failed` with `error.unexpected`.

There is no separate apply control. The registry row's `action` is `update.check` because that is the
first press; the second and third presses are the same id in its `available` and `staged` phases, so
no `apply-update` / `download-update` id exists or may be invented. A condition that blocks apply (a
live recording, an in-progress operation) is refused by the helper with copy, never by disabling a
phantom control. The `update-state` badge announces its state changes using the existing
`state.update.*` copy (`UI-COPY-DECK.md` §4.2; `UI-BEHAVIOUR.md` §6.3).

`rescan-agents` has no dedicated op. It re-issues `status.get` with `{"refresh_agents": true}` to force
fresh agent detection and re-renders the detected list. Ordinary `status.get` reads (on panel open and
after an action) omit the argument and use the service's cached per-host report, so they never poll
or respawn host CLIs; the shell adds no wire vocabulary (see §6.2).

## 3. Per-screen data

Every read below is a reply to a request the shell made. "Shell-owned" means the value never crosses
the socket in either direction; the service has no opinion about it.

### 3.1 `01-panel-dashboard` — Menu-bar panel (35 controls)

| Item | Binding |
|---|---|
| Reads | `status.get` → `panel-dashboard.toggle-computer-apps` (desktop access), `panel-dashboard.agent-*` (four detected rows), `panel-dashboard.grant-permissions` (permissions-required state), and the dashboard permissions card's summary (`panel.permissions.summary` variants 0–5, from `status.get.permissions` `{state, accessibility, screen_recording, input_monitoring}`: both granted / Screen Recording missing / Accessibility missing / both missing / checking / unavailable); its `update` field is currently hard-coded `{"state":"unknown"}` and is never bound by the shell; the dashboard badge/footer starts `up-to-date` and follows `update.check` (the settings route drives `update.check`, `update.prepare` and the `anton-cu update` helper). `mcp.safari.get` → `panel-dashboard.toggle-safari-mcp` and `panel-dashboard.safari-mcp-status` (per-agent ownership). Last `mcp.safari.check` → `panel-dashboard.safari-automation-status`, defaulting to `Not verified`. `panel-dashboard.toggle-browser-connection` reads **nothing** (RD-10; its `connected` / `not-set-up` badge is a shell constant). |
| Writes | `panel-dashboard.toggle-computer-apps` → `desktop_access.set{enabled}`. `panel-dashboard.toggle-safari-mcp` → `mcp.safari.set{enabled}` only; on turning on while automation is not already `Enabled`, the shell opens the Safari setup dialog locally; no `mcp.safari.enable` exists. `panel-dashboard.check-safari-automation` → `mcp.safari.check` (FDA-free safaridriver probe). `panel-dashboard.check-updates` → `update.check`. `nav:*` for `open-computer-apps`, `open-browser-bridge`, `open-agent-connections`, `open-settings`. `grant-permissions` is the guide action: it loads `permissions.guide{kind:"accessibility"}`, hides the main panel when visible, opens the first unmet System Settings pane (`accessibility`/`system_app_protection_override`, or `screen_recording` when Accessibility is granted) and shows the floating guide panel; nothing opens at launch. `host:*` for `open-safari-setup` (opens the setup dialog locally), `safari-setup-done` (closes setup, sets the restart-pending note and Safari `launchDate` baseline, opens the Restart Safari dialog locally), `open-safari` (opens Safari; used by both `open-safari-settings` and `open-safari`), `check-safari-restart` (re-reads the Safari launch date) and `quit` (terminates the app; no wire call). `copy:*` for the four per-agent copy buttons and `copy-safaridriver-enable` (copies exactly `/usr/bin/safaridriver --enable`) — a clipboard write, and no config or state write of any kind; no Terminal action exists. |
| Shell state | Safari setup dialog open/closed and its copy state (`idle` / `copied` / `error`); restart-pending note and the Safari `launchDate` baseline (set locally by `host:safari-setup-done`, cleared by `dismiss-restart-safari`, by `host:relaunch-check` re-reading the launch date, or on relaunch); which agent row shows a copy result; the update presentation state; per-control busy flags. |
| Persistence | None to disk. The restart note survives a panel close/reopen within the app session (`../UI-CONTRACT.md` §5.1) and is dropped on relaunch; nothing is written after a relaunch because Check Again is the only re-check. |

### 3.2 `02-computer-apps` — Computer apps (9 controls)

| Item | Binding |
|---|---|
| Reads | `status.get.permissions` (`{state, accessibility, screen_recording, input_monitoring}`, no `full_disk_access`) → `computer-apps.permission-accessibility`, `computer-apps.permission-screen-recording`, `computer-apps.permission-input-monitoring`; `status.get.desktop_access` → `computer-apps.toggle-desktop-access`. `computer-apps.note.safari-automation` is static copy: Safari automation (Safari MCP) needs no TCC permission — enable it in Safari Settings from the Dashboard. The three permission rows are rendered values, never decided locally. |
| Writes | `computer-apps.toggle-desktop-access` → `desktop_access.set`. `computer-apps.open-accessibility-settings` is OS-aware: below macOS 27.3 it opens the Accessibility pane (`variant` `legacy_accessibility`, `pane` `accessibility`); on macOS 27.3 and later it requests `permissions.guide{kind:"accessibility"}` and opens the service-returned `pane` token (`system_app_protection_override`, mapped to `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`; `privacy_and_security_root` only if the guide reply cannot be parsed) via `host:system-settings`. No new admin op or control id; `admin_version` stays 1. `open:screen-recording` → host pane open, no service call, no TCC write (`…PrivacySecurity.extension?Privacy_ScreenCapture`; the legacy URL only as fallback). `computer-apps.check-updates` → `update.check`. |
| Shell state | The open-settings error state; nothing else. The three permission rows are rendered values, never decided locally. |
| Persistence | None. `desktop-access.json` is service-owned; the shell writes neither it nor the toggle's value. |

### 3.3 `03-permissions-onboarding` — Permissions onboarding (17 controls)

| Item | Binding |
|---|---|
| Reads | `permissions.guide{kind:"accessibility"}` → `permissions-onboarding.onboarding-guide` and the guide panel's variant/pane fields: additive result fields `variant` (`legacy_accessibility` or `system_app_protection_override`) and `pane` (`accessibility`, `system_app_protection_override`, or the fallback `privacy_and_security_root`; never a raw URL) selected by the service from the OS, plus `permissions` `{state, accessibility, screen_recording, input_monitoring}` (no `full_disk_access`). The shell renders the matching copy variant, the pane destination and the variant-matched guide hint/rows/app affordance — draggable `guide-app-drag` below macOS 27.3, `+` → Choose App on macOS 27.3 and later with `guide-app-choose`, per `UI-COPY-DECK.md` §5.3. On macOS 27.3 and later the service returns `pane` `system_app_protection_override` (`override_pane_verified: true`, Q15 re-resolved in spike 28) and the shell opens `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` (legacy `com.apple.preference.security?…` only as a fallback); Screen Recording opens `…PrivacySecurity.extension?Privacy_ScreenCapture`. `permissions.ensure{needs_ax:false, needs_screen:false}` → `permissions-onboarding.onboarding-permission-accessibility`, `permissions-onboarding.onboarding-permission-screen-recording`, and the guide panel's live `guide-step-*`, `guide-hint` and `guide-status` values. The shell decides no permission and never selects the variant or pane itself. |
| Writes | `permissions-onboarding.permissions-turned-on` → immediate `permissions.ensure` (step `idle → checked`). `permissions-onboarding.permissions-finish` → one final immediate `permissions.ensure`, then the shell's `checked → applied` step; `permissions.finish` is not on the wire. `permissions-onboarding.settings-accessibility-toggle` → `host:system-settings`: opens the pane returned by the current `permissions.guide` reply and starts the guide panel session; the shell decides no permission and writes no TCC value. `permissions-onboarding.close-onboarding` → `dismiss`, which also writes the completion flag. `permissions-onboarding.guide-close` → `dismiss`: closes the guide panel, restores the remembered route and re-shows the main panel when the guide hid it. `permissions-onboarding.permissions-apply` → `host:relaunch`: terminates and relaunches Anton-CU so the Screen Recording grant takes effect; visible and enabled only in the Screen Recording phase. `permissions-onboarding.guide-app-drag` → `drag` (local `NSDraggingSource` session with the bundle file URL, below macOS 27.3 only; no wire call). |
| Shell state | The card's two-step status (`idle` / `checked` / `applied`); the result fields `variant` and `pane` from the latest `permissions.guide` reply; the returned origin route; the `onboarding.completed` flag. The guide panel session state in `Permissions/PermissionGuideModel`: phase (`accessibility` / `screen_recording` / `done`), variant, pane, `isUserStarted`, `isVisible`, the latest `PermissionSnapshot`, the Done-hold task and `lastError`; the panel frame/tracker state in `SettingsWindowTracker` (owner PID/bundle id match and `kCGWindowBounds` only; no window title). The guide panel is shown only by an explicit user action (`grant-permissions`, the card's `settings-accessibility-toggle`, or the Accessibility → Screen Recording transition while the guide is active and visible); nothing opens at launch. |
| Persistence | `onboarding.completed` (Bool) in the shell's `UserDefaults` domain — gap `G-13` in [`UI-GAP-REGISTER.md`](UI-GAP-REGISTER.md): written when the card is applied **or** dismissed, so the first-run auto-open happens once per install. Nothing else; permission truth is never cached across launches and the guide session is memory-only. |

**Amended decision — the guide-panel refresh (2026-12-31).** The earlier RT63 restriction that Swift
carries no `Timer`, no sleep-driven poll and no TCC probe of its own
(`../epic-task-sheets/RE6-menu-bar-app.md` RT63) is replaced for the guide panel only. The service remains the permission probe authority: the shell reads
its probe result through the immediate `permissions.ensure{needs_ax:false, needs_screen:false}`
request (no `timeout_ms`, so the service's `wait_satisfied` is true on the first probe
and the 240 s waiter is never entered). While the **guide panel** is visible, `PermissionGuideModel`
in `Permissions/` refreshes that probe every 0.5 s using an injected sleep/task seam, stops on hide,
close and Done, and advances the phase Accessibility → Screen Recording → Done (opening the next
required pane once on the Accessibility grant when the guide is user-started and visible). The 0.5 s
/ 240 s service waiter still exists for callers that ask for it. `Onboarding/` still contains no
`Timer` or sleep loop; the guide-panel refresh lives only in `Permissions/PermissionGuideModel` and
runs only while the panel is visible.

### 3.4 `04-browser-bridge` — Browser bridge (22 controls)

| Item | Binding |
|---|---|
| Reads | None. The bridge is excluded (RD-10), so `browser-bridge.bridge-state-*` are shell constants: `not-installed` is rendered unconditionally unless a future bridge writes a local file (Q11, `RE6-O4` fallback (a): no file read, no poll). `browser-bridge.check-updates` reads the update state. |
| Writes | `browser-bridge.check-updates` → `update.check`. `browser-bridge.open-safari-settings` → `host:open-safari` (opens Safari; no service call). `browser-bridge.copy-safari-setup` → clipboard (five setup steps). `browser-bridge.copy-safaridriver-enable` → `copy:safaridriver-enable`: copies exactly `/usr/bin/safaridriver --enable` to the clipboard; no Terminal open, no execution, no `sudo`. Every install/verify/connect/pin/retry/pick control is disabled and performs nothing (`install-extension`, `continue-verification`, `pin-extension`, `reinstall-extension`, `retry-connection`, `local-service-address`, `choose-chrome`, `choose-edge`). |
| Shell state | Selected browser (presentation only), advanced section expanded, copy success/error for `copy-safari-setup` and `copy-safaridriver-enable`. |
| Persistence | None. `browser-bridge.local-service-address` shows `Not available in this build` as a frozen placeholder; no listener exists to address. |

### 3.5 `05-agent-connections` — Agent connections (16 controls)

| Item | Binding |
|---|---|
| Reads | `status.get.agents` → `agent-connections.agents-detected` / `agent-connections.agents-none`, the rows `agent-connections.agent-claude`, `agent-connections.agent-codex`, `agent-connections.agent-gemini`, `agent-connections.agent-kimi`, `agent-connections.agent-other`, and each row's enabled/installed flags. |
| Writes | `agent-connections.rescan-agents` → re-issue `status.get` with `{"refresh_agents": true}` to force fresh detection (no dedicated op, §2.1). The four copy buttons `toggle-agent-*` → `copy:*` only: clipboard and reveal. `agent-connections.copy-mcp-command` and `agent-connections.copy-mcp-json` → clipboard. `agent-connections.check-updates` → `update.check`. |
| Shell state | Which agent's setup block is revealed; per-button copy state (`idle` / `copied` / `error`). |
| Persistence | None. This route never writes a third-party config; the only writer is `panel-dashboard.toggle-safari-mcp` through `mcp.safari.set` (RD-15, Q12). |

### 3.6 `06-recording-hud` — Recording HUD (7 controls)

| Item | Binding |
|---|---|
| Reads | `recording.status` → `recording-hud.recording-hud` (present only while live) and the session start time. `recording.status` is read at launch, on panel open and after each HUD action that changes service state (`stop-recording` / `confirm-discard`) — never per tick or on a background poll (`RT85`, §5). A session started by a consented MCP request is first seen on the next `recording.status` read. `recording-hud.recording-timer` is computed **locally** from that start time, once per second on the shell's clock; there is no per-tick `recording.status`. |
| Writes | `recording-hud.stop-recording` → `recording.stop{session_id}`. `recording-hud.confirm-discard` → `recording.discard{session_id, confirm:true}`. `recording-hud.discard-recording` opens the confirmation (shell only). `recording-hud.cancel-discard` closes it. `recording-hud.hud-grip` drags the window. Start is host-only (§2). |
| Shell state | HUD position; discard-confirm open; the timer origin and its tick. |
| Persistence | The HUD origin persists in the shell's `UserDefaults` under `recordingHud.origin.x` and `recordingHud.origin.y` (written after nudge, grip drag and content fit; restored on launch clamped to the visible frame, else anchored bottom-centre; RE12 `RT165`). No frame, no screenshot, no path, no session content is stored by the shell. |

### 3.7 `07-operation-preview` — Operation preview (8 controls)

| Item | Binding |
|---|---|
| Reads | `preview.get{session_id?}` while the window is visible, at 1 Hz (§5, the refresh rule this document owns). A frame → `operation-preview.preview-state-live`; no live session → `operation-preview.preview-state-waiting`; unavailable, or a frame that fails to decode → `operation-preview.preview-state-unavailable`. A missing frame is never rendered as the previous image. `operation-preview.preview-paused` is the paused secondary card and reads only the retried paused frame. |
| Writes | `operation-preview.preview-retry` and `operation-preview.preview-retry-paused` → exactly one `preview.get` each. `operation-preview.preview-close` → `dismiss`; the frame is dropped. |
| Shell state | Preview position; the current frame, in memory; the waiting/live/unavailable selector. |
| Persistence | None. The window position is session-only view state. **Frames are never written**, not to disk, not to a cache, not to `UserDefaults` (`R-46`, RD-8). |

### 3.8 `08-settings-updates` — Settings & updates (10 controls)

| Item | Binding |
|---|---|
| Reads | `settings.get` → `settings-updates.toggle-launch-at-login` (effective `launch_at_login`; the shell ignores the retained `menu_bar_icon` field — there is no icon chooser); `status.get` → `settings-updates.provenance-row` (version, `runtime_version`) and the permission context; `update.check` → `settings-updates.update-state` (`checking`, then `available` or `up-to-date`) and the cached update payload; `update.prepare` → `settings-updates.update-state` (`verifying`, then `available` with `staged:true`); the `anton-cu update` helper's one-line JSON → `settings-updates.update-state` (`applying`, then `up-to-date`, `failed`, or the blocked `state.update.blocked-recording` / `state.update.blocked-operation` value). `settings-updates.choose-language` reads the shell's own available localizations (`Bundle.main.localizations` minus `Base`, unique) and stored language preference, not the service. |
| Writes | `settings-updates.toggle-launch-at-login` → `settings.set{launch_at_login}`. `settings-updates.choose-language` → `host:set-language` (shell `UserDefaults` only, never the service). `settings-updates.settings-check-updates` is one three-press control (§2.1): press 1 sends `update.check` while `idle` / `up-to-date`; press 2 sends `update.prepare` with the cached payload once the reply is `available` and not staged; press 3 spawns the short-lived `anton-cu update` helper (`UpdateHelperRunner`, no wire op) once `staged` is true. There is no second control. `settings-updates.open-security` → `nav:security`. The three privacy rows are static copy. |
| Shell state | The available localizations and the selected language. The update presentation state: cached `pendingUpdate` payload, the `staged` flag, the three-press label variant (`check` / `download` / `apply`), the `update-state` badge value and any blocked copy key (`state.update.blocked-recording` / `state.update.blocked-operation`), the per-request busy flag, and `writeError`. |
| Persistence | Language preference is shell-local in `UserDefaults` key `language` (BCP-47 string), written by `choose-language` via `host:set-language`; it never crosses the socket. `settings.json` is service-owned; the shell reads it through `settings.get` and writes it only through `settings.set`. The update presentation state is memory-only: a successful apply clears the cached payload and `staged`, and a new `update.check` replaces them. |

### 3.9 `09-security-local-only` — Security & privacy (12 controls)

| Item | Binding |
|---|---|
| Reads | `status.get.permissions` (`{state, accessibility, screen_recording, input_monitoring}`, no `full_disk_access`) → `security-local-only.permission-accessibility`, `security-local-only.permission-screen-recording`, `security-local-only.permission-input-monitoring`. The posture rows (`security-row-telemetry`, `security-row-cloud`, `security-row-loopback`, `security-row-remote`, `security-row-recording`, `bridge-loopback`, `bridge-token`, `bridge-cloud`) are static copy: the shell has no live network value to render, by construction. |
| Writes | None. No row mutates state; grant actions stay on `02` and `03`. |
| Shell state | None. |
| Persistence | None. |

## 4. Shell-owned state and persistence

The table below is the shell-owned state; everything else on every screen is a service value.

| State | Lives in | Set by | Cleared by | Note |
|---|---|---|---|---|
| Route stack and current route | `Panel/Presenter` + `Panel/Navigation`, memory | `nav:*` actions, panel open | Panel close | Root is `01-panel-dashboard`; HUD and preview are floating surfaces and are **not** on the stack (`R-82`) |
| Remembered back destination | `Panel/Navigation`, memory | Each route push; a raising route when the onboarding card opens | Return | One destination, not a history: `03` returns to the route that raised it |
| Per-route height | `Panel/Route`, constants | The frozen heights in [`UI-GEOMETRY.md`](UI-GEOMETRY.md) §3, pinned by the `U-46` fixture | — | Q7 and `RE6-O1`. The registry has no height field and no op provides one |
| HUD position | `UserDefaults` — `recordingHud.origin.x` / `recordingHud.origin.y` (Double, screen origin) | `recording-hud.hud-grip` drag, arrow nudge (8 pt, Shift 1 pt) and content fit | — | Persisted across launches (RE12 `RT165`); restored clamped to the visible frame via `RecordingHudGeometry.clamped` (anchor size), else anchored bottom-centre. No frame, screenshot or session content is stored |
| Preview position | `NSPanel` frame, memory | Window drag | App quit | Same rule; the frame itself is never persisted |
| `onboarding.completed` | `UserDefaults` — `onboarding.completed` (Bool) | `permissions-onboarding.permissions-finish` reaching `applied`, or `permissions-onboarding.close-onboarding` dismissing the card | — | Gap `G-13`; it gates the once-per-install auto-open and never suppresses a missing-permission row elsewhere |
| Language preference | `UserDefaults` — `language` (BCP-47 String) | `settings-updates.choose-language` via `host:set-language` | User selecting English | Shell-local only and never sent to the service; the picker is hidden unless more than one localization is available |
| Safari setup dialog and copy state | Shell memory | `open-safari-setup`, or `toggle-safari-mcp` turning on while automation is not already `Enabled` | `close-safari-setup`, or `safari-setup-done` (which opens the Restart Safari dialog) | Three steps, Open Safari Settings and the copy-only optional command; `copy-safaridriver-enable` copies the literal `/usr/bin/safaridriver --enable` and never opens Terminal; not persisted |
| Restart-pending note | Shell memory + `launchDate` baseline | `host:safari-setup-done` (local, after the Safari setup dialog closes; not a wire error code) | `dismiss-restart-safari`, `host:relaunch-check` on Check Again, or relaunch | Survives a panel reopen, not an app relaunch; Check Again re-reads the launch date and never probes |
| Update presentation | Shell memory | `update.check` reply (cached payload + `available`/`up-to-date`), `update.prepare` reply (additive `staged:true`), and the `anton-cu update` helper's one-line JSON (`ok`/`error_code`) | A successful apply, or a new `update.check` that returns `up-to-date` / a new payload | The one `settings-check-updates` control walks three presses (check → download/prepare → apply); a live recording or in-flight operation blocks apply via `update_blocked_recording` / `update_blocked_operation` and the shell shows the blocked copy while keeping the staged update |
| Guide session and panel tracking | Shell memory — `Permissions/PermissionGuideModel` state and `SettingsWindowTracker` | Explicit user action: `grant-permissions`, the card's `settings-accessibility-toggle`, or the Accessibility → Screen Recording transition while the guide is user-started and visible; `grant-permissions` probes first and short-circuits when both required permissions are already granted (nothing opens) | `guide-close`, the 1 s Done hold when both required permissions are granted, or panel hide | Phase (`accessibility` / `screen_recording` / `done`), variant, pane, latest probe snapshot, `isUserStarted`, `isVisible`; the panel docks 16 pt left or right of the System Settings window (whichever side has more room inside the visible frame, top-aligned, never below; owner/bundle id + `kCGWindowBounds` only, never `kCGWindowName`) at ~30 Hz while visible, with a centred main-screen fallback. Nothing is persisted; close restores the remembered route and re-shows the main panel when the guide hid it |

Rules for persistence:

- The defaults domain is the app's own (`io.github.mbuckaway.anton-cu`). `onboarding.completed`,
  `language`, `recordingHud.origin.x` and `recordingHud.origin.y` are the keys this document freezes;
  adding another is a change to this table.
- **The shell must never write the service state directory.** No `FileManager` write under
  `~/Library/Application Support/AntonCU/`, in any mode, for any reason — including "repairing" a
  malformed `settings.json`, `desktop-access.json` or `agent-setup.json`. A malformed file is a
  service-side typed error, rendered by the shell.
- No token, window title, clipboard content, recording path or preview bytes are logged or persisted.
- View state that is not in this table (busy flags, expanded sections, copy confirmations) is
  memory-only and is expected to reset.

## 5. Event model

There are no events. Every value the UI shows is a reply to a request it made (`../DESIGN.md` §6.6).
The rules below are the whole behaviour.

| Rule | Detail |
|---|---|
| No callbacks, no subscriptions | The protocol has no push channel. A surface that needs new data asks again. A service-initiated panel open is **not** implemented in this epic (`RE6-O6` fallback (a)): the panel opens on the status item and on the shell's own actions. |
| Lazy connect | One `actor UDSClient` connects on the first request: panel open, the one-shot launch or panel-open HUD `recording.status` read, a HUD action, or the preview opening (`R-93`). No connection is opened speculatively and no polling loop runs while a surface is hidden. |
| `status.get` only while visible | On panel open and after each action that can change status. Never on a timer, never while the panel is hidden, never on app launch in the background. |
| No poll while hidden | Closing the panel ends the read loop. Reconnection attempts stop with it. No idle keepalive, no heartbeat, no `status.get` "just in case". The only hidden-surface request is the one-shot HUD `recording.status` read at launch, never a periodic poll. |
| Reconnect with bounded backoff | A dropped connection fails every outstanding request with `disconnected`, then retries with exponential backoff capped at a small ceiling, and only on behalf of a visible surface. An in-flight request is **not** resent automatically; the user's action is the retry (`../DESIGN.md` §7.2). |
| HUD discovery is request-driven | `recording.status` is read at launch, on panel open and after each HUD action (`stop-recording` / `confirm-discard`); never per tick, never on a background poll. A session started by a consented MCP request (host-only start, §2) is first seen on the next `recording.status` read because the protocol has no push channel (`RT85`). |
| HUD timer is local | One tick per second on the shell's clock, computed from the returned start time. `recording.status` is never called per tick (`RT85`). |
| Preview refresh is 1 Hz while visible | `preview.get` once per second while `07` is on screen; this is the freshness rule for `preview.get`, so it lives here, and [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) owns the surface's focus and visibility behaviour. It stops on close, on hide, and while `unavailable` is showing; `preview-retry` is the only way back. Target values and the shell implementation are recorded in [`../ARCHITECTURE.md`](../ARCHITECTURE.md) RD-39. |
| Permission probe is immediate; guide panel refreshes every 0.5 s while visible | The shell sends `permissions.ensure{needs_ax:false, needs_screen:false}` (no `timeout_ms`), which the service answers on the first probe instead of entering its 0.5 s / 240 s waiter. The card and the onboarding flow read that reply. While the **guide panel** is visible, `Permissions/PermissionGuideModel` repeats the immediate probe every 0.5 s on an injected sleep/task seam; the refresh stops on hide, close and Done and never runs while the panel is hidden. The service remains the probe authority; the shell never decides a grant. |
| Safari probe is user-initiated | `mcp.safari.check` runs only from `panel-dashboard.check-safari-automation`, never on open, never after a write while the restart dialog is pending. It is the FDA-free safaridriver session probe; the shell never opens Terminal, never runs `--enable` and never reads the WebDriver plist. |
| Update checks are user-initiated | `update.check` runs only from a `check-updates` control, `update.prepare` only from the second press of `settings-updates.settings-check-updates` (§2.1), and the `anton-cu update` helper only from its third press. There is no startup check and no background poll (`R-01`, `R-105`, RD-7). |
| One request in flight per control | A control disables itself until its reply or its typed failure arrives; the second click is not queued. |

## 6. Error codes → user-facing behaviour

The service's `error_code` is a stable machine discriminator (`../DESIGN.md` §7.1). The shell maps it
to a typed Swift `enum …: Error`, never string-matches prose, and renders copy from the deck.

| `error_code` | Reachable from a shell request? | Shell behaviour | Required copy key | Rendered at |
|---|---|---|---|---|
| `unauthorized` | Yes — handshake token or peer-signature refusal | Do not retry; the connection is unusable. Drop the socket, show the transport state, and keep every control disabled until a reconnect succeeds | `error.unauthorized` | Panel surface; no dedicated control exists (see §6.2) |
| `invalid_request` | Yes — unknown op or malformed arg (the service still rejects a `menu_bar_icon` value, but the shell never sends one) | Revert the control to its last **service** value; show the inline error; keep the surface usable | `error.invalid_request` | The acting control: `settings-updates.toggle-launch-at-login`, `panel-dashboard.toggle-safari-mcp` |
| `deadline_exceeded` | Possible — a service-side deadline on a long op | Revert; offer the surface's retry affordance; never auto-retry | `error.deadline_exceeded` | The acting control; `operation-preview.preview-retry` for `preview.get` |
| `disconnected` | Yes — close, over-cap frame, or a short/invalid frame length | Fail all outstanding requests, revert every optimistic control, show the transport state, start bounded backoff | `error.disconnected` | Panel surface / HUD / preview as a whole; the HUD and preview keep running locally without service data |
| `desktop_access_denied` | No — tool tier only (`invoke`) | Defensive mapping: revert the acting control and show the policy message; the shell must never produce it | `error.desktop_access_denied` | `panel-dashboard.toggle-computer-apps`, `computer-apps.toggle-desktop-access` |
| `approval_required` | No — tool tier only | Defensive mapping: revert and show the policy message; render exactly like `desktop_access_denied` for the user, distinct in the log | `error.approval_required` | Same as above |
| `cancelled` | Yes — a `cancel` or a service-side teardown of the request | Return the control to idle with no error chrome; a cancellation the user caused is not a failure | `error.cancelled` | The acting control |
| `update_signature_mismatch`, `update_checksum_mismatch`, `update_download_failed`, `update_staging_failed`, `update_apply_failed`, `update_schema_unreadable`, `update_not_prepared` | Yes — a `state:"failed"` reply from `update.check` / `update.prepare`, or the `anton-cu update` helper's one-line JSON | Render `failed` and keep the previous version; a failed prepare retains the cached payload so the next press retries `update.prepare` without re-checking; never retry automatically | `error.unexpected` | `settings-updates.update-state`, `settings-updates.settings-check-updates` |
| `update_blocked_recording` / `update_blocked_operation` | Yes — the `anton-cu update` helper's one-line JSON | Keep the staged update and the enabled `Apply update` label, change nothing on disk, and show the blocked sentence on the badge | `state.update.blocked-recording` / `state.update.blocked-operation` (not `error.<code>`) | `settings-updates.update-state` |
| Any other code | — | Never print the raw code. Show the generic failure with the same revert behaviour, and log the code without user content | `error.unexpected` | The acting control |

`mcp.safari.set` conflicts are **not** a transport error: `conflict` is a per-agent ownership state
returned with a diff, and the shell refuses that agent while the others proceed. It renders through
the Safari MCP status family — `panel-dashboard.safari-mcp-status` with badge `state.agent.conflict`
and the sentence `error.conflict` — so it is listed in the deck's error table but never in the
transport table above.

### 6.1 The copy deck's error keys

[`UI-COPY-DECK.md`](UI-COPY-DECK.md) §6 owns every user-visible string. None of the strings above is a
control label, so none is a `copyKey` in `mockups/src/screens/control-spec.json` and none is covered by
the generated registry; the keys are `error.<wire code>` with the code spelling unchanged (RD-5A). The
table below is the closed list this document requires, and it is the cross-reference the deck cites in
its §6 — an implementer never invents an error key mid-task.

| Key | Where used | Note |
|---|---|---|
| `error.unauthorized` | Transport state | Names the local connection only; never mentions a token value |
| `error.invalid_request` | Inline, acting control | One string, no per-field variants |
| `error.deadline_exceeded` | Inline, acting control | — |
| `error.disconnected` | Transport state | Must not imply data left the Mac |
| `error.desktop_access_denied` | Desktop-access controls | Names the toggle the user can change |
| `error.approval_required` | Defensive | Same user-facing shape as `desktop_access_denied` |
| `error.cancelled` | Acting control | Not an error surface; no icon, no colour |
| `error.conflict` | Safari MCP status | Ownership conflict, not a failure; the diff is the user's next view |
| `error.unexpected` | Acting control | The only place a code may be ellipsised into copy |

The registry's copy-key coverage check walks control `copyKey` values only, so these keys are additive
to the deck and do not change `docs/ui-control-registry.json`. The documented update error codes map
to `error.unexpected` except `update_blocked_recording` / `update_blocked_operation`, which map to the
existing `state.update.blocked-recording` / `state.update.blocked-operation` copy in
[`UI-COPY-DECK.md`](UI-COPY-DECK.md) §4.2; no `error.update_*` key exists.

### 6.2 Residual control gaps this map exposes

1. **No frozen control carries the transport state.** A disconnected or unauthorized service has no
   registered row on any screen, and the deck's `error.unauthorized` / `error.disconnected` rows both
   promise a **Reconnect** action that the registry has no control for. Reconnect is not a control: it
   is **reopen the panel**. Closing the panel drops the socket (§5), and the first request from the
   reopened surface reconnects under bounded backoff. Until the contract owner registers a control
   (the additive path in `../UI-CONTRACT.md` §7), transport errors render as each affected control's
   own unavailable state plus a VoiceOver announcement ([`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md)). Do not
   smuggle a banner or button id in as a "container".
2. **An ownership conflict has no control of its own.** The diff returned by `mcp.safari.set` renders
   inside `panel-dashboard.safari-mcp-status`, the row that already carries each agent's
   `absent` / `equivalent` / `conflict` state (§6, above). No diff pane, sheet or button id is added;
   that row is the user's next view.
3. **`rescan-agents` has no dedicated op.** It re-issues `status.get` with `{"refresh_agents": true}`
   to force fresh detection and re-renders the detected list; ordinary `status.get` reads use the
   service's cached per-host report and never poll. Recorded as open, not worked around in Swift.
   (`update.prepare` was the other half of this item; it is resolved by the multi-state
   `settings-updates.settings-check-updates` control in §2.1.)
4. **`recording.start` has no control and must not get one.** It is listed here because it is the one
   op whose UI absence is deliberate: the HUD appears as a consequence of a consented start, so an
   implementer looking for the "start button" has to find this note before inventing one.

Items 1–3 are `tech-lead-ui` decisions, alongside `RE6-O4` and `RE6-O6` in
`../epic-task-sheets/RE6-menu-bar-app.md` §12. Item 4 is a prohibition, not a gap.

## 7. The SwiftUI/Rust boundary

| Rule | Shape |
|---|---|
| One transport actor | Exactly one `actor UDSClient` (`apps/AntonCU/Sources/AntonCU/UDSClient.swift`): connect, frame, correlate by `id`, decode, bounded-backoff reconnect. No second socket, no second protocol, no per-view client. |
| Views on the main actor | All views, windows and view models are main-actor isolated. The UI never blocks on the socket; a read happens in the actor and arrives as a value (`../DESIGN.md` §3.4). |
| No optimistic UI | A toggle or button shows its new value only from the service's reply. The one exception is a drag, which is pure geometry. |
| Revert on typed error | On any non-`ok` reply the control returns to its last service value and the error copy appears. A switch never stays flipped because the write failed. |
| Typed errors only | `error_code` → a Swift error enum. No string matching, no matching on `error` prose, no "if it contains …". |
| No unsafe idioms | No force unwrap (`!`), `try!`, `as!`, `fatalError`, or `preconditionFailure` on a user-reachable path. Errors are typed values. |
| No platform capability in the shell | No `AXUIElement`, `AXIsProcessTrusted`, `CGEventPost`, `CGDirectDisplay`, `SCStream`, `NSXPCConnection`, `URLSession`, `NWListener`, `NWConnection`. `RT68` and gate step 9 grep for these; a hit fails CI. The guide panel's only platform calls are the read-only settings-window tracking (`CGWindowListCopyWindowInfo` — owner PID plus `NSRunningApplication.bundleIdentifier == "com.apple.systempreferences"` and `kCGWindowBounds` only; `kCGWindowName` is never read) and the app-bundle drag (`NSDraggingSource` / `NSPasteboardItem` `.fileURL`, `NSWorkspace.shared.icon(forFile:)`), plus `NSWorkspace.shared.openApplication(createsNewApplicationInstance:)` and `NSApplication.shared.terminate(nil)` for `host:relaunch`. The static scan bans window-title reads, `Timer`/`scheduledTimer`/`asyncAfter` and forbidden path/override tokens in `Permissions/`, and keeps the `Onboarding/` no-Timer invariant. |
| No third-party dependency | No Swift package is added for networking, snapshots or a webview. |
| 3,000-line budget (design goal) | Production Swift sources (`apps/AntonCU/Sources` + `Packages/ShellKit/Sources`; tests excluded) target about 3,000 lines — a design goal recorded in RD-3/RD-26/O-10, tracked in review, not asserted by tests or CI. A feature that would blow the budget is a service capability, not a shell shortcut. |
| One identifier helper | `anton-cu.<screen>.<testid>` is spelled in exactly one place (`Route.swift`), so a control id can never drift from `docs/ui-control-registry.json`. |
| Snapshot, not pixel | Route snapshots pin the rendered `identifier\|role` structure at the fixture size (roles from the independent registry) and assert the measured layout bounds/ordering at run time; frame points are host-specific and never byte-pinned across OS/Xcode versions. No pixel goldens, no snapshot library (`../DESIGN.md` §8.3). |

Every value on every screen comes from an admin op or from the table in §4. If a designer asks for a
value that is neither, the answer is a service op, not a Swift computation.

## 8. What the UI must never do

1. **Never write TCC.** No `AXIsProcessTrusted` shortcut, no TCC database access, no "grant" call. The
   four grant-related controls open a System Settings pane and then re-read a value.
2. **Never run `/usr/bin/safaridriver --enable`**, never open Terminal, and never use `sudo`. Safari
   automation is enabled by the user in Safari Settings (advanced/developer checkbox); the optional
   `--enable` command is copy-only (`copy:safaridriver-enable` on `01` and `04`) for the user to paste
   into Terminal themselves. Anton-CU never reads or writes WebDriver's plist; `mcp.safari.check` is
   a user-initiated `safaridriver` session probe only (RD-16 revised: zero-FDA design).
3. **Never wrap, spawn, proxy or bundle Apple's Safari MCP server.** `safari-setup-steps`,
   `copy-safari-setup`, `safari-automation-steps` and the copy buttons point at
   `/usr/bin/safaridriver --mcp`; nothing in the shell executes it, and no shell action opens
   Terminal.
4. **Never open a listener or a connection of its own.** One UDS client, one socket path. No TCP, no
   loopback, no WebSocket, no `NWListener`/`NWConnection`, no `URLSession`.
5. **Never poll in the background.** No `status.get` while the panel is hidden, no startup check, no
   update poll, no preview refresh after the preview closes, no HUD timer that asks the service.
6. **Never store a screenshot or a preview frame** — not on disk, not in `UserDefaults`, not in a
   cache, not in a log. Frames are memory-only and dropped on close (`R-46`).
7. **Never write the service state directory**, including "fixing" a malformed file. Settings and
   desktop access go through `settings.set` and `desktop_access.set`; the agent journal belongs to the
   service, and the WebDriver plist is neither read nor written by Anton-CU.
8. **Never write a third-party agent config.** The per-agent connect switches are copy-only; the only
   writer is `panel-dashboard.toggle-safari-mcp` through `mcp.safari.set` (RD-15, Q12).
9. **Never decide a permission, select the permissions guide variant or pane, parse an observation,
   or infer a service state** from a file, a process list, or a window title. The service answers; the
   shell draws (`R-90`, `R-94`). The guide tracker's `CGWindowListCopyWindowInfo` read is for window
   owner and bounds docking only and never feeds a permission or variant decision.
10. **Never log the token, a window title, clipboard content, a recording path or preview bytes.**
11. **Never prompt for or grant a permission.** No prompt API, no private API, no `TCC.db` read or
    write, no `tccutil`, no `osascript`, no `sudo`; the user performs every grant in System Settings.
    The guide only shows instructions, opens the pane the service selected, and refreshes the service's
    probe result while the guide panel is visible. Below macOS 27.3 the guide offers the draggable app
    row; on macOS 27.3 and later it offers `+` → **Choose App** guidance and no drag affordance, and
    never instructs the broad machine-wide override.
