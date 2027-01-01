# Anton-CU UI copy deck

**Status:** frozen with the UI contract. **Scope:** every user-visible string in the nine routes,
the floating surfaces (onboarding card, recording HUD, operation preview) and the shared chrome.
**Language:** English (United States) is the only language shipped in this project; additional
languages are supported by catalog resources and a language picker appears automatically when more
than one localization is available; French is likely first but out of scope.

This deck is the single source for the Swift shell's string catalog (`Localizable.xcstrings`). The
catalog is generated from it, never hand-edited in Xcode. Every `copyKey` in
[`../../mockups/src/screens/control-spec.json`](../../mockups/src/screens/control-spec.json) appears
here verbatim, and:

```sh
node scripts/gen-ui-registry.mjs --check   # fails, listing the key, if any copyKey is missing here
```

Authority order is the one in [`README.md`](README.md): `ARCHITECTURE.md`, `DESIGN.md`,
`REQUIREMENTS.md`, [`../UI-CONTRACT.md`](../UI-CONTRACT.md) and the generated
[`../ui-control-registry.json`](../ui-control-registry.json), then this directory's documents, then
the mockups. Where a mockup and the contract disagree, the contract wins and the row says so. Where
neither shows a string, the row is marked **design copy** — a decision, not recovered evidence.

This deck does not create controls. There are **136 registered controls** and **131 control copy
keys** (120 at the 1.0 lock; RE12 `RT164` adds `panel-dashboard.quit` with `panel.quit`, 2026-12-28;
the permission guide adds nine controls on screen 03, 2026-12-31, reusing existing keys; the Safari
setup revision, 2026-12-31, removes four permission controls and adds eleven Safari setup controls;
the Anton identity revision removes the `choose-menu-bar-icon` control and five menu-bar-icon keys,
the three Proposal keys (`settings.proposal.tag`, `settings.proposal.note`, `security.proposal.note`),
and adds the Screen Recording guide-title key `onboarding.guide.screen-recording`, leaving
**312 copy keys** in total); every other key below is chrome, section, state, error or
accessibility-label copy attached to a control that already exists.

## 1. How to read a row

| Column | Meaning |
|---|---|
| **Key** | The frozen `copyKey` from the spec, or a deck-only key for non-control copy. Lowercase, digits, dots and hyphens only. Never rename a key; never derive a key from an accessibility id. |
| **English value** | The exact string the shell renders. ` / ` separates state, OS or guide variants of the same key, in the order the states are listed. |
| **Where it renders** | The control id or surface, plus the role the string plays. |
| **Interp.** | Placeholders and plural behaviour. `—` means the string has no variable part. |

**design copy** marks a string with no mockup source; **superseded** marks mockup copy this port must
not render; **(annotation)** marks a mockup review caption that never ships.

## 2. Tone rules

| Rule | Applied |
|---|---|
| Plain, calm, factual. Present tense. The app speaks as "Anton-CU", to "you". | "The request ran out of time and stopped.", not "Oops, we hit a snag." |
| No marketing, no adjectives of quality, no benefit-selling. | "Click, type, and scroll in app interfaces." Not "supercharge your Mac." |
| No exclamation marks anywhere, including errors and empty states. | "Could not connect." |
| Never claim a capability the app does not have. | No install, verify, connect or poll wording for the browser bridge (RD-10); no "quits Safari for you"; no "grants the permission"; no background update check. |
| Local-only statements must stay literally true of the path they describe. | "Local only — nothing leaves this Mac" may sit under the panel, never next to the update download (which is the one egress). |
| Never use "cloud", "sync" or "telemetry" as a feature name. They appear only as the object of a negation, as the mockups already do. | "No telemetry", "No cloud services", "No cloud side panel". Never "Cloud sync", "Sync your settings", "Telemetry settings". |
| Name the user's action, not the system's internals. A typed error is described by what the user can see and do. | "Enable Screen Recording for Anton-CU in System Settings." Not "TCC kTCCServiceScreenCapture denied". |
| Say what is true when state is unknown. Never guess a state. | "Not verified", "Unknown". Never "Off" for an unprobed Safari setting. |
| Contractions are allowed; the mockups use them. | "You can't recover this recording after discarding it.", "I've turned it on". |
| Sentence case for buttons, rows, headings and badge values. Product names and protocol names keep their own casing. | "Grant permissions", "Check Again" (frozen label), "Claude Code", "ANTON-CU-UDS-1". |
| Oxford comma in three-item lists. | "Keystrokes, clicks, window content, and supported page content" *(mockup)*. |
| Ellipsis is the single character `…`, no space before it. | "Checking…", "Waiting for live frames…". |
| Em dash spaced ` — `; middle dot ` · ` between metadata fragments. | "Local only — nothing leaves this Mac", "Recording · local only", "v0.1.0-dev · MIT · local". |
| Keyboard and menu paths use glyphs. | "Safari ▸ Quit Safari (⌘Q)". The mockup's `Cmd+Q` is acceptable only inside copied plain text, which stays verbatim. |
| Numbers and units: hyphenate a compound modifier, keep digits. | "30-minute limit", "about 0.5 s", "~30 s" (internal notes only, not UI copy). |

**Spelling: American English.** The mockups contain neither "authorisation" nor "authorization" —
they use "Authentication", "authenticated" and "Configure" only. `ANTON-CU-DESIGN-AND-FLOW.md:153`
uses "authorization", and the wire vocabulary is American. So: "authorization", "localize",
"behavior", "license", "center". The prose in `docs/` uses British spellings such as "localisation";
that is document prose, not UI copy, and this deck does not retro-fit it.

## 3. Control copy — one row per `copyKey`

131 rows, in spec order. The value matches the mockup where the mockup renders one; where the
control renders nothing on its own, the value is the label or accessibility name the mockup supplies
(the switch `label`, `aria-label` or `title`). The eight per-agent buttons share one visible label,
`Copy setup`, and are told apart by the agent row they sit in, so the label is fixed copy here rather
than a runtime join.

| Key | English value | Where it renders | Interp. |
|---|---|---|---|
| `panel.dashboard` | Anton-CU | `panel-dashboard` · panel heading and panel accessibility label | — |
| `panel.security-line` | Local only — nothing leaves this Mac | `security-line` · line under the heading. The mockup has no final full stop; the spec `default` carries one, and this deck follows the mockup | — |
| `panel.computer-apps` | Computer apps | `toggle-computer-apps` · row title and switch label | — |
| `panel.open-computer-apps` | Open Computer apps | `open-computer-apps` · chevron link `aria-label` and tooltip | — |
| `panel.browser-connection` | Browser bridge | `toggle-browser-connection` · row title and status badge. The badge reports `state.connection.not-set-up` or `state.connection.connected`; it is read, never pressed | — |
| `panel.open-browser-bridge` | Open Browser bridge | `open-browser-bridge` · chevron link `aria-label` and tooltip | — |
| `panel.safari-mcp` | Use Safari MCP | `toggle-safari-mcp` · row title and switch label | — |
| `panel.safari-mcp-status` | Off — no agent configuration is written. / Added to Claude Code, Codex, Gemini and Kimi Code. Safari automation is enabled in Safari Settings; restart Safari when prompted. | `safari-mcp-status` · status line, off state / on state | — |
| `panel.safari-automation` | Safari automation | `safari-automation-status` · label before the state badge; the accessibility value is composed as `Safari automation: <state>` from §4.1 | State value from §4.1 |
| `panel.check-safari-automation` | Check status / Checking… | `check-safari-automation` · button label idle / while checking (disabled) | — |
| `panel.open-safari-setup` | Set up | `open-safari-setup` · button beside Check status; opens the Safari setup dialog | — |
| `panel.safari-setup-dialog` | Enable Safari automation | `safari-setup-dialog` · dialog title; visible when `safari-setup-open` | — |
| `panel.close-safari-setup` | Close | `close-safari-setup` · dialog button | — |
| `panel.safari-setup-done` | I've enabled it | `safari-setup-done` · dialog primary button | — |
| `panel.safari-automation-steps` | Open Settings ▸ Advanced and turn on Show features for web developers. / Open Settings ▸ Developer and turn on Allow remote automation and external agents. / Quit Safari fully (Cmd+Q) and reopen it once after enabling. | `safari-automation-steps` · the three ordered steps, one key with three numbered variants | Paths and commands are literal, never localised |
| `panel.open-safari-settings` | Open Safari Settings | `open-safari-settings` · dialog button; opens Safari's Settings pane | — |
| `panel.safari-driver-optional` | Optional: if Safari's checkbox doesn't stick, paste `/usr/bin/safaridriver --enable` into Terminal and enter your administrator password. Anton-CU never opens Terminal for you. | `safari-driver-optional` · optional hint under the dialog steps; copy-only, Anton-CU never opens Terminal | Command is a literal, never localised |
| `panel.copy-safaridriver-enable` | Copy command / Copied | `copy-safaridriver-enable` · button idle / after copy; copies the optional command only | — |
| `panel.agent-claude` | Claude Code | `agent-claude` · agent row title and the group label that names the row's `Copy setup` button | — |
| `panel.toggle-claude` | Copy setup / Copied / Could not copy | `toggle-agent-claude` · row button idle / after copy / clipboard failure. Copies that agent's MCP setup and writes no configuration | — |
| `panel.agent-codex` | Codex | `agent-codex` · agent row title | — |
| `panel.toggle-codex` | Copy setup / Copied / Could not copy | `toggle-agent-codex` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `panel.agent-gemini` | Gemini | `agent-gemini` · agent row title | — |
| `panel.toggle-gemini` | Copy setup / Copied / Could not copy | `toggle-agent-gemini` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `panel.agent-kimi` | Kimi Code | `agent-kimi` · agent row title | — |
| `panel.toggle-kimi` | Copy setup / Copied / Could not copy | `toggle-agent-kimi` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `panel.open-agent-connections` | Set up | `open-agent-connections` · link beside the send-setup note | — |
| `panel.restart-safari-dialog` | Restart Safari to finish enabling Safari automation | `restart-safari-dialog` · dialog title; body in §5.1 | — |
| `panel.dismiss-restart-safari` | Later | `dismiss-restart-safari` · dialog button | — |
| `panel.check-safari-restart` | Check Again | `check-safari-restart` · dialog button. Frozen capitalisation, unlike `Check status` | — |
| `panel.open-safari` | Open Safari | `open-safari` · dialog button | — |
| `panel.grant-permissions` | Grant permissions | `grant-permissions` · primary button | — |
| `panel.open-settings` | Settings | `open-settings` · gear button `aria-label` and tooltip | — |
| `panel.check-updates` | Check for updates | `check-updates` · footer button | — |
| `panel.quit` | Quit Anton-CU | `quit` · footer button and VoiceOver label | — |
| `computer-apps.title` | Computer apps | `computer-apps` · panel heading and accessibility label | — |
| `computer-apps.desktop-access` | Desktop access | `toggle-desktop-access` · row title and switch label | — |
| `computer-apps.permission-accessibility` | Accessibility | `permission-accessibility` · row title; grant state is a badge from §4.5 | — |
| `computer-apps.open-accessibility` | Open Settings | `open-accessibility-settings` · row button | — |
| `computer-apps.permission-screen-recording` | Screen Recording | `permission-screen-recording` · row title | — |
| `computer-apps.open-screen-recording` | Open Settings | `open-screen-recording-settings` · row button | — |
| `computer-apps.permission-input-monitoring` | Input Monitoring | `permission-input-monitoring` · row title | — |
| `computer-apps.security-line` | Screens and app content stay on this Mac | `security-line` (shared component, scope `computer-apps`) | — |
| `computer-apps.check-updates` | Check for updates | `check-updates` · footer button | — |
| `onboarding.card` | Enable Anton-CU Computer Use | `onboarding-card` · card title | — |
| `onboarding.guide` | System Settings · Privacy & Security · Accessibility / System Settings · Privacy & Security · System & App Protection Override | `onboarding-guide` · guide title bar in the Accessibility phase, below macOS 27.3 / macOS 27.3 and later (the service returns the variant; §5.3). Pane names come from macOS, not from this catalog; the Screen Recording phase uses `onboarding.guide.screen-recording` | — |
| `onboarding.guide.screen-recording` | System Settings · Privacy & Security · Screen Recording / System Settings · Privacy & Security · Screen & System Audio Recording | `onboarding-guide` · guide title bar in the Screen Recording phase, below macOS 27.3 / macOS 27.3 and later; matches the pane the guide opens on macOS 27.4 | — |
| `onboarding.close` | Close | `close-onboarding` and `guide-close` · icon button `aria-label` and tooltip | — |
| `onboarding.accessibility` | Accessibility | `onboarding-permission-accessibility` · row title; `guide-step-accessibility` · guide step indicator label | — |
| `onboarding.screen-recording` | Screen Recording | `onboarding-permission-screen-recording` · row title; `guide-step-screen-recording` · guide step indicator label | — |
| `onboarding.settings-toggle` | Allow Anton-CU in Accessibility / Add Anton-CU in System & App Protection Override | `settings-accessibility-toggle` · button label, below macOS 27.3 / macOS 27.3 and later; opens the service-returned guide pane in System Settings | — |
| `onboarding.turned-on` | I've turned it on | `permissions-turned-on` · step 1 button | — |
| `onboarding.finish` | Finish & apply | `permissions-finish` · step 2 primary button; `permissions-apply` · guide apply/relaunch primary button | — |
| `onboarding.guide.done` | Done | `guide-step-done` · guide step indicator label and Done phase | — |
| `onboarding.guide.hint` | In the Accessibility list, turn on the switch for Anton-CU. If it isn't listed, drag Anton-CU into the list, then turn it on. / In System Settings ▸ Privacy & Security ▸ System & App Protection Override, click +, choose Choose App…, select Anton-CU, and approve the request. | `guide-hint` · guide body row in the Accessibility phase, below macOS 27.3 / macOS 27.3 and later; the Screen Recording phase uses `onboarding.guide.screen-recording.hint` | — |
| `onboarding.guide.drag` | Drag Anton-CU into the Accessibility list above, then turn on its switch. / Use + → Choose App… in System & App Protection Override to select Anton-CU and approve the request. | `guide-app-drag` below macOS 27.3 / `guide-app-choose` on macOS 27.3 and later · hint under the app row and the row's accessibility label; the mockup also renders the `+ → Choose App…` badge from `onboarding.guide.choose-app` | — |
| `onboarding.guide.status.waiting` | Waiting for the Accessibility switch to be turned on. / Waiting for Anton-CU to be allowed in System Settings ▸ Privacy & Security ▸ System & App Protection Override. | `guide-status` · guide status line while polling in the Accessibility phase, below macOS 27.3 / macOS 27.3 and later; the Screen Recording phase uses `onboarding.guide.screen-recording.waiting`, and `onboarding.guide.status.on` carries the granted state | — |
| `browser-bridge.title` | Browser bridge | `browser-bridge` · panel heading and accessibility label | — |
| `browser-bridge.state.not-installed` | Not installed | `bridge-state-not-installed` · segment label and observed state | — |
| `browser-bridge.state.verifying` | Verifying | `bridge-state-verifying` · segment label and observed state | — |
| `browser-bridge.state.connected` | Connected | `bridge-state-connected` · segment label and observed state | — |
| `browser-bridge.state.failed` | Failed | `bridge-state-failed` · segment label and observed state | — |
| `browser-bridge.choose-chrome` | Chrome | `choose-chrome` · browser pick; local selection only, writes nothing | — |
| `browser-bridge.choose-edge` | Microsoft Edge | `choose-edge` · browser pick; local selection only, writes nothing | — |
| `browser-bridge.install` | Install from GitHub Releases | `install-extension` · disabled button label in this port | — |
| `browser-bridge.safari-support` | Safari | `safari-support` · card row title; subtitle and badge in §5.4 | — |
| `browser-bridge.safari-steps` | In Safari, open Settings ▸ Advanced and turn on Show features for web developers. / Open Settings ▸ Developer and turn on Allow remote automation and external agents. / Point your MCP client at `/usr/bin/safaridriver --mcp` (e.g. `claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp`). / Quit Safari fully (`Cmd+Q`) and reopen it once after enabling. / Optional: if the checkbox doesn't stick, run `/usr/bin/safaridriver --enable` in Terminal (it asks for your administrator password). | `safari-setup-steps` · the five ordered steps, one key with five numbered variants | Paths and commands are literal, never localised |
| `browser-bridge.open-safari-settings` | Open Safari Settings | `open-safari-settings` · card button; opens Safari's Settings pane | — |
| `browser-bridge.copy-safari` | Copy setup steps / Copied | `copy-safari-setup` · button idle / after copy | — |
| `browser-bridge.safari-driver-optional` | Optional: if Safari's Developer checkbox doesn't stick, paste this command into Terminal and enter your administrator password: | `safari-driver-optional` · optional hint under the card buttons; copy-only, Anton-CU never opens Terminal | — |
| `browser-bridge.copy-safaridriver-enable` | Copy command / Copied | `copy-safaridriver-enable` · button idle / after copy; copies the optional command only | — |
| `browser-bridge.continue` | Continue | `continue-verification` · disabled button label in this port | — |
| `browser-bridge.pin` | Pin to toolbar / Pinned to toolbar | `pin-extension` · button off / on, display-only | — |
| `browser-bridge.reinstall` | Reinstall | `reinstall-extension` · disabled button label in this port | — |
| `browser-bridge.retry` | Retry | `retry-connection` · display-only button | — |
| `browser-bridge.advanced` | Open advanced settings | `open-advanced-settings` · button | — |
| `browser-bridge.address` | Not available in this build | `local-service-address` · static status line in the Advanced card, under the row title `Local service address`. Not a field and not a focus stop; no address is exposed because no bridge is built. The mockup's field value `ws://127.0.0.1:10086/ws` is superseded | — |
| `browser-bridge.security-line` | No browser bridge, extension or loopback service is built in this release | `security-line` (shared component, scope `browser-bridge`). Replaces the mockup's old loopback/token line, which claimed a listener and a token this build does not ship; the spec default carries the short form | — |
| `browser-bridge.check-updates` | Check for updates | `check-updates` · footer button | — |
| `agents.title` | Agent connections | `agent-connections` · panel heading and accessibility label | — |
| `agents.detected` | Detected | `agents-detected` · segment label and observed state | — |
| `agents.none` | None | `agents-none` · segment label and observed state | — |
| `agents.agent-claude` | Claude Code | `agent-claude` · row title | — |
| `agents.agent-codex` | Codex | `agent-codex` · row title | — |
| `agents.agent-gemini` | Gemini | `agent-gemini` · row title | — |
| `agents.agent-kimi` | Kimi Code | `agent-kimi` · row title | — |
| `agents.agent-other` | Other agent | `agent-other` · row title for any unlisted MCP client | — |
| `agents.toggle-claude` | Copy setup / Copied / Could not copy | `toggle-agent-claude` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `agents.toggle-codex` | Copy setup / Copied / Could not copy | `toggle-agent-codex` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `agents.toggle-gemini` | Copy setup / Copied / Could not copy | `toggle-agent-gemini` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `agents.toggle-kimi` | Copy setup / Copied / Could not copy | `toggle-agent-kimi` · row button idle / after copy / clipboard failure. Writes no configuration | — |
| `agents.rescan` | Rescan | `rescan-agents` · empty-state button | — |
| `agents.copy-command` | Copy command / Copied | `copy-mcp-command` · button idle / after copy | — |
| `agents.copy-json` | Copy JSON / Copied | `copy-mcp-json` · button idle / after copy | — |
| `agents.check-updates` | Check for updates | `check-updates` · footer button | — |
| `recording.hud` | Recording · local only | `recording-hud` · pill label; accessibility label is `Recording controls` (`recording.hud.a11y`, §5.6) | — |
| `recording.grip` | Move recording controls | `hud-grip` · drag-handle `aria-label` | — |
| `recording.timer` | %@ | `recording-timer` · elapsed time, always built as `mm:ss` (mockup `04:12`); see §7 | Elapsed components |
| `recording.stop` | Stop recording | `stop-recording` · icon button `aria-label` | — |
| `recording.discard` | Discard recording | `discard-recording` · icon button `aria-label` | — |
| `recording.cancel-discard` | Keep recording | `cancel-discard` · confirmation button | — |
| `recording.confirm-discard` | Discard recording | `confirm-discard` · destructive confirmation button | — |
| `preview.window` | Safari — %@ | `preview-window` · toolbar title. The mockup shows `Safari — Example`; the mockup's suffix is sample data and the argument is the target window title | `%@` = window title |
| `preview.close` | Close preview | `preview-close` · icon button `aria-label` | — |
| `preview.state.waiting` | Waiting | `preview-state-waiting` · segment label and observed state; canvas copy in §5.7 | — |
| `preview.state.live` | Live | `preview-state-live` · segment label and observed state | — |
| `preview.state.unavailable` | Unavailable | `preview-state-unavailable` · segment label and observed state | — |
| `preview.retry` | Retry | `preview-retry` · button in the unavailable canvas | — |
| `preview.retry-paused` | Retry | `preview-retry-paused` · button in the paused preview | — |
| `preview.paused` | Paused | `preview-paused` · toolbar tag; the title is `Safari — Paused` and the canvas copy is in §5.7 | — |
| `settings.title` | Settings & About | `settings-updates` · panel heading and accessibility label | — |
| `settings.launch-at-login` | Launch at login | `toggle-launch-at-login` · row title and switch label | — |
| `settings.language` | Choose | `choose-language` · button label; accessibility label in §5.8 | — |
| `settings.check-updates` | Check for updates / Download update / Apply update | `settings-check-updates` · the route's single multi-state action, one label per step in that order (§4.2). Never a second control for download or apply | — |
| `settings.update-state` | Up to date · v%@ | `update-state` · badge; base value `Up to date`, version appended as ` · v%@`. Other states in §4.2 | `%@` = version string |
| `settings.privacy-telemetry` | None, by design | `privacy-telemetry` · row value | — |
| `settings.privacy-cloud` | None | `privacy-cloud` · row value | — |
| `settings.privacy-loopback` | Loopback only | `privacy-loopback` · row value | — |
| `settings.provenance` | Provenance: original 0.7.6 study | `provenance-row` · About row leading text; trailing build string in §5.8 | — |
| `settings.open-security` | Security & privacy | `open-security` · row title; accessibility label `Open Security & privacy` | — |
| `security.title` | Security & privacy | `security-local-only` · panel heading and accessibility label | — |
| `security.telemetry` | No telemetry | `security-row-telemetry` · posture row title, read-only | — |
| `security.cloud` | No cloud services | `security-row-cloud` · posture row title | — |
| `security.loopback` | Loopback only | `security-row-loopback` · posture row title | — |
| `security.remote` | No remote clients | `security-row-remote` · posture row title | — |
| `security.recording` | Recording is opt-in | `security-row-recording` · posture row title | — |
| `security.permission-accessibility` | Accessibility | `permission-accessibility` · permission row title | — |
| `security.permission-screen-recording` | Screen Recording | `permission-screen-recording` · permission row title | — |
| `security.permission-input-monitoring` | Input Monitoring | `permission-input-monitoring` · permission row title | — |
| `security.bridge-loopback` | Loopback only | `bridge-loopback` · posture row title | — |
| `security.bridge-token` | Per-install token | `bridge-token` · posture row title | — |
| `security.bridge-cloud` | No cloud side panel | `bridge-cloud` · posture row title | — |

## 4. State copy

Badge and status values are separate from their row labels: a row keeps its title, and the badge
carries the value. No state value is appended to a control identifier.

### 4.1 Safari automation

| Key | English value | When |
|---|---|---|
| `state.safari-automation.not-verified` | Not verified | Default. No probe has run, or the plist or hint is missing |
| `state.safari-automation.checking` | Checking… | During `mcp.safari.check`; the check control is disabled |
| `state.safari-automation.disabled` | Disabled | The probe completed and automation is off |
| `state.safari-automation.enabled` | Enabled | The probe completed and a session was created |
| `state.safari-automation.unknown` | Unknown | Timeout or failed handshake. Shown instead of Disabled, never as "off" |
| `panel.safari-automation.side-effect` | Checking opens a brief Safari automation window when it is enabled. | Hint under the line (contract wording) |

### 4.2 Update

`settings-check-updates` is the single action for the whole three-press sequence: its key holds
three labels in order — `Check for updates` → `Download update` → `Apply update` — and the label
follows the update state and the staged flag. Press 1 sends `update.check`; the `available` reply
caches the payload and the label becomes `Download update`. Press 2 sends `update.prepare`;
`verifying` covers the signature, SHA-256 and staging checks, and the reply's additive
`{"ok":true,"state":"available","staged":true}` moves the label to `Apply update`. Press 3 spawns
the short-lived `anton-cu update` helper and renders `applying`. No second control downloads or
applies. A live recording or an in-flight operation does not disable the button; it reports one of
the blocked sentences below from the helper instead of applying, keeps the staged update, and
leaves the button on `Apply update`, so each sentence names the one control the route actually has.

| Key | English value | When |
|---|---|---|
| `state.update.checking` | Checking for updates… | User-initiated `update.check` running |
| `state.update.available` | Update available | A newer release was found and verified (`update.check`); the payload is cached and the button label becomes `Download update` |
| `state.update.verifying` | Verifying download | `update.prepare` is checking `SHA256SUMS`, the release signature and the per-asset digest and staging the app; the additive `staged:true` reply moves the button label to `Apply update` |
| `state.update.applying` | Applying update | Third press spawned the `anton-cu update` helper: the service is stopped, backed up and replaced, restarted and health-checked |
| `state.update.failed` | Update failed | Check, download/signature, staging or apply failed; the previous version keeps running. A failed prepare keeps the cached payload, so the next press retries `update.prepare` without re-checking |
| `state.update.up-to-date` | Up to date | No newer release (or apply succeeded); also the footer value on screens 01, 02, 04 and 05 |
| `state.update.blocked-recording` | Recording in progress. Stop the recording, then choose Apply update. | Apply helper returned `update_blocked_recording`; the staged update is kept and the button stays `Apply update` **(design copy)** |
| `state.update.blocked-operation` | An operation is in progress. Choose Apply update when it finishes. | Apply helper returned `update_blocked_operation`; the staged update is kept and the button stays `Apply update` **(design copy)** |

The other documented update error codes (`update_signature_mismatch`, `update_checksum_mismatch`,
`update_download_failed`, `update_staging_failed`, `update_apply_failed`, `update_schema_unreadable`,
`update_not_prepared`) render as `failed` with `error.unexpected`; the raw code is never shown. The
update-state badge announces each `state.update.*` value using the existing copy above
(`UI-BEHAVIOUR.md` §6.3); there are no separate announcement strings.

### 4.3 Browser bridge

| Key | English value | When |
|---|---|---|
| `browser-bridge.state.not-installed` | Not installed | Observed state; display-only |
| `browser-bridge.state.verifying` | Verifying | Observed state; display-only |
| `browser-bridge.state.connected` | Connected | Observed state; display-only |
| `browser-bridge.state.failed` | Failed | Observed state; display-only |
| `state.bridge.presentation` | No bridge is included in this build. These are the states it would report. | Replacement for the mockup's install wording **(design copy)**; see §5.4 |

### 4.4 Recording

| Key | English value | When |
|---|---|---|
| `state.recording.active` | Recording · local only | HUD pill while a session runs (`recording.hud`) |
| `state.recording.discard-confirm` | Discard this recording? | Confirmation title while the HUD is in `discard-confirm` |
| `state.recording.interrupted` | Recording interrupted | Session ended by quit or rollback; never shown as complete **(design copy)** |

### 4.5 Permission

| Key | English value | When |
|---|---|---|
| `state.permission.granted` | Granted | The permission is present |
| `state.permission.missing` | Missing | Promptable permission absent |
| `state.permission.needs-action` | Needs action | Promptable permission absent and needing user action; the row or guide points to the pane |
| `state.permission.not-required` | Not required | Advisory permission (Input Monitoring) not needed by the core path |

The macOS 27.3+ onboarding guide copy variants are in §5.3.

### 4.6 Per-agent entry state

Ownership classification from `mcp.safari.get`, shown beside an agent when `Use Safari MCP` is on. It is
not the row state: an agent row is `enabled` or `installed`, and `agent-other` is `installed` or
`not-detected`. The three ownership values below belong to the `safari-mcp` entry, which only the
`Use Safari MCP` switch writes (RD-15); the row's `Copy setup` button never touches it.

| Key | English value | When |
|---|---|---|
| `state.agent.absent` | Not configured | No `safari-mcp` entry for this agent |
| `state.agent.equivalent` | Configured | Same `command` and `args`; adopted, not rewritten |
| `state.agent.conflict` | Existing entry not changed | Another entry occupies the name; a diff is shown and the write is refused |
| `panel.agent.badge.enabled` | Enabled | Agent row state `enabled` (`AgentRow` badge) |

### 4.7 Switch and capability badges

| Key | English value | When |
|---|---|---|
| `state.switch.on` | On | Computer apps, Use Safari MCP, Desktop access |
| `state.switch.off` | Off | Same toggles, off |
| `state.connection.connected` | Connected | Browser bridge row badge, connected |
| `state.connection.not-set-up` | Not set up | Browser bridge row badge, not configured |
| `state.capability.included` | Included | Capability rows on 02 |
| `state.capability.opt-in` | Opt-in | Recording capability row on 02 |
| `state.agent.not-detected` | Not detected | The "other agent" row |

### 4.8 Accessibility labels and hints

Five labels have no visible text of their own to inherit, so each is its own key. The value is what
VoiceOver speaks; none of these strings is drawn as visible copy.

| Key | English value | Where it renders |
|---|---|---|
| `panel.safari-mcp-status.a11y` | Safari MCP status | `safari-mcp-status` · label before the status value; the value stays in `panel.safari-mcp-status` |
| `settings.update-state.a11y` | Update status | `update-state` · label before the badge value; the value stays in `settings.update-state` |
| `recording.timer.a11y` | Elapsed time | `recording-timer` · label before the timer value; the value stays in `recording.timer` |
| `onboarding.finish.a11y` | Finish & apply | `permissions-finish` · the step-2 button's spoken label, the same words as its visible label in `onboarding.finish` |
| `onboarding.settings.a11y` | System Settings · Privacy & Security · Accessibility / System Settings · Privacy & Security · System & App Protection Override | `onboarding-guide` · spoken label of the Settings destination the guide shows, below macOS 27.3 / macOS 27.3 and later; the visible title is `onboarding.guide` |

Hints are not listed one by one here. Every hint is the short sentence in
[`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §6.2, and its key is `hint.<screen>.<testid>` — the screen token
from the control id, then its test id — when the catalog lands with RE6. A control that shows `—` in
that table gets no hint key; a hint that is reworded there changes its key's value and nothing else.

### 4.9 Launch agent

| Key | English value | When |
|---|---|---|
| `state.launch-agent.unregistered` | The background service is not enabled. Allow Anton-CU in Login Items & Extensions, then reopen the app. | Logged at launch and surfaced in the dashboard panel (visible text and VoiceOver announcement when the panel opens) when `AgentLaunchRegistrar.registerOnLaunch()` returns `.requiresApproval` or `.failed` (including a `register()` failure from `.notRegistered` or `.notFound`); `.enabled` and `.registered` stay silent |

## 5. Per-screen non-control copy

Panel titles and the `.title` control keys are in §3; this section covers everything around them.
`(annotation)` marks mockup review captions that never ship.

### 5.1 `01-panel-dashboard`

| Key | English value | Where |
|---|---|---|
| `panel.subtitle` | Local desktop control | Under the panel heading |
| `panel.row.computer-apps.subtitle` | Let Anton-CU operate apps on this Mac. | Row subtitle |
| `panel.row.browser-bridge.subtitle` | Presentation only — no connection is started. | Row subtitle |
| `panel.row.safari-mcp.subtitle` | Configure Safari MCP for the agents below. | Row subtitle |
| `panel.safari-mcp.note` | Safari automation is enabled in Safari Settings; no extra permission is needed. | Hint under the automation line. Safari automation setup is manual: the Set up dialog lists the steps, Open Safari Settings opens the pane, and Anton-CU never opens Terminal |
| `panel.section.automatic-connection` | Automatic connection | Section title |
| `panel.agent.detail.restart` | Enabled. Restart your agent to use it. | Claude Code, Codex, Gemini rows, state `enabled` |
| `panel.agent.detail.installed` | Installed on this Mac | Same rows, state `installed` |
| `panel.agent.detail.kimi-session` | Enabled. Start a new session to use it. | Kimi Code row, state `enabled` |
| `panel.agent.detail.kimi-installed` | Installed on this Mac — `~/.kimi-code/mcp.json` | Kimi Code row, state `installed`; the path is a literal, never localised |
| `panel.note.send-setup` | Send the MCP setup instructions to another agent. | Note under the agent card |
| `panel.section.permissions` | Permissions | Section title |
| `panel.permissions.title` | Permissions required | Card heading |
| `panel.permissions.summary` | Accessibility and Screen Recording are granted. / Screen Recording is missing. Accessibility is granted. / Accessibility is missing. Screen Recording is granted. / Accessibility and Screen Recording are missing. / Checking permissions… / Permissions could not be checked. | Card subtitle; variants in order: both granted / Screen Recording missing / Accessibility missing / both missing / loading / unavailable |
| `panel.permissions.note` | Screen capture stays on this Mac. | Note under the card |
| `panel.restart-safari-dialog.body` | Safari only reads the new setting when it starts. In Safari, choose Safari ▸ Quit Safari (⌘Q), then open Safari again. | Dialog body |
| `common.footer.version` | v%@ | Version footer, left, on 01, 02, 04 and 05. `%@` is the version string, e.g. `v0.1.0-dev` |
| `panel.empty.agents` | No agents detected | Automatic connection section when none is present **(design copy)** |

The footer's right-hand state is `state.update.up-to-date` (§4.2); the footer has no copy of its own
for it, and the separator between version and state is the middle dot from §2.

### 5.2 `02-computer-apps`

| Key | English value | Where |
|---|---|---|
| `computer-apps.subtitle` | Let Anton-CU operate apps on this Mac. | Under the panel heading |
| `computer-apps.desktop-access.subtitle` | Allow agents to observe and act on this Mac. | Desktop access row subtitle |
| `computer-apps.warning.desktop-access` | Turning this off blocks new computer requests; an operation already in progress finishes safely. | Warning card |
| `computer-apps.section.permissions` | Permissions | Section title |
| `computer-apps.permission.accessibility.subtitle` | Click, type, and scroll in app interfaces. | Row subtitle |
| `computer-apps.permission.screen-recording.subtitle` | Read the screen to identify where to act. | Row subtitle |
| `computer-apps.permission.input-monitoring.subtitle` | Only needed by listeners that observe global input. | Row subtitle |
| `computer-apps.note.safari-automation` | Safari automation (Safari MCP) needs no TCC permission — enable it in Safari Settings from the Dashboard. | Note under the permissions card |
| `computer-apps.section.capabilities` | What this enables | Section title |
| `computer-apps.capability.observation` | Observation | Row title |
| `computer-apps.capability.observation.subtitle` | Read app interfaces and window content. | Row subtitle |
| `computer-apps.capability.input` | Input | Row title |
| `computer-apps.capability.input.subtitle` | Click, type, and scroll in apps. | Row subtitle |
| `computer-apps.capability.screenshots` | Screenshots | Row title |
| `computer-apps.capability.screenshots.subtitle` | See the screen when a task needs it. | Row subtitle |
| `computer-apps.capability.recording` | Recording | Row title |
| `computer-apps.capability.recording.subtitle` | Capture a session for replay. Off until you start it. | Row subtitle |

### 5.3 `03-permissions-onboarding`

| Key | English value | Where |
|---|---|---|
| `onboarding.subtitle` | Your AI assistant operates your Mac in the background — only when you start a task. | Card subtitle |
| `onboarding.accessibility.subtitle` | Access app interfaces to click, type, and scroll | Row subtitle (no full stop in the mockup) |
| `onboarding.screen-recording.subtitle` | Read the screen to identify where to act | Row subtitle |
| `onboarding.note.permissions` | Turning on Screen Recording may require relaunching Anton-CU. / Turning on Screen Recording may require relaunching Anton-CU. To allow app control, use System Settings ▸ Privacy & Security ▸ System & App Protection Override: click +, choose Choose App…, select Anton-CU, and approve the request. | Note under the permission card, below macOS 27.3 / macOS 27.3 and later |
| `onboarding.step-1` | Step 1 | Label above the first button |
| `onboarding.step-2` | Step 2 | Label above the second button |
| `onboarding.result.checked` | Accessibility granted. If Screen Recording still needs action, enable it, then finish. | Success line after step 1 |
| `onboarding.result.applied` | Permissions applied. Anton-CU can now operate apps on this Mac. | Success line after step 2; names what is now possible |
| `onboarding.guide.status.on` | Accessibility is on. / Anton-CU is allowed in System Settings ▸ Privacy & Security ▸ System & App Protection Override. | `guide-status` · guide status line granted state, below macOS 27.3 / macOS 27.3 and later |
| `onboarding.caption.card` | Card — the onboarding prompt explains the benefit and advances through two steps. | (annotation) gallery caption, not shipped |
| `onboarding.guide.choose-app` | + → Choose App… | `guide-app-choose` badge on macOS 27.3 and later naming the Settings add-app control |
| `onboarding.guide.screen-recording.hint` | In the Screen Recording list, turn on the switch for Anton-CU. If it isn't listed, drag Anton-CU into the list, then turn it on. Then choose Finish & apply to relaunch Anton-CU. / In System Settings ▸ Privacy & Security ▸ Screen & System Audio Recording, click + (Add), select Anton-CU, and turn it on. Then choose Finish & apply to relaunch Anton-CU. | `guide-hint` · guide body row in the Screen Recording phase, below macOS 27.3 / macOS 27.3 and later |
| `onboarding.guide.screen-recording.on` | Screen Recording is on. Choose Finish & apply to relaunch Anton-CU. / Screen & System Audio Recording is on. Choose Finish & apply to relaunch Anton-CU. | `guide-status` · guide status line in the Screen Recording phase once granted, below macOS 27.3 / macOS 27.3 and later |
| `onboarding.guide.screen-recording.waiting` | Waiting for the Screen Recording switch to be turned on. / Waiting for Anton-CU to be enabled in Screen & System Audio Recording. | `guide-status` · guide status line while polling in the Screen Recording phase, below macOS 27.3 / macOS 27.3 and later |
| `onboarding.caption.guide` | Permission guide — docked 16 pt beside System Settings (left or right), never below; shown alone while a permission is missing. Preview `?variant=legacy` and `?phase=accessibility\|screen-recording-on\|done`. | (annotation) gallery caption, not shipped |

**macOS 27.3+ guide variants.** The ` / ` order in the onboarding rows in §3 and above is **below
macOS 27.3 / macOS 27.3 and later**. The service selects the guide variant and pane with the additive
`permissions.guide` result; the shell renders the matching variant, decides no permission and adds no
control, copy key or state name. On macOS 27.3 and later the guide names System Settings ▸ Privacy &
Security ▸ System & App Protection Override and directs the user through `+` → **Choose App** to select
Anton-CU and enable it; the 27.4 pane names are **System & App Protection Override** and **Screen &
System Audio Recording** (the Screen Recording guide title carries the matching
`onboarding.guide.screen-recording` variant). The broad machine-wide override is never instructed, requested or mentioned as
a user path (RD-21, RD-22). The two gallery annotations are mockup captions and are not shipped.

### 5.4 `04-browser-bridge`

The mockup's install, verify, connect and retry paragraphs describe a capability this port does not
have (RD-10). They are quoted here as **superseded** and must not be rendered. The visible copy on
this route says what the route is: a presentation of states, plus the Safari pointer card. No browser
bridge, extension or loopback service is built in this release: the route can still show the
`verifying`, `connected` and `failed` states as state views, but the cards that narrate installing,
verifying or connecting (`browser-bridge.verify.*`, `browser-bridge.connected.*`,
`browser-bridge.failed.*`) are superseded, because there is no installer, verifier or connection
behind them.

| Key | English value | Where |
|---|---|---|
| `browser-bridge.subtitle` | Optional. No bridge is built in this release. | Under the panel heading |
| `browser-bridge.segment.a11y` | Browser bridge state | Segment group `aria-label` |
| `browser-bridge.state.not-installed.body` | Connect to let your local agent control your browser. | **Superseded** (mockup); claims a bridge that does not exist |
| `browser-bridge.install.note` | The installer verifies SHA256SUMS and the release signature. No store, no CDN, no background auto-update. | **Superseded** (mockup); there is no installer |
| `browser-bridge.safari-support.subtitle` | Apple's Safari MCP server | Card row subtitle |
| `browser-bridge.safari-support.badge` | Setup required | Card badge |
| `browser-bridge.safari-support.note` | Safari 27+ is supported by Apple's Safari MCP server. Anton-CU does not wrap or bundle it — this is a pointer only. | Card body |
| `browser-bridge.safari-support.isolation` | Runs in an isolated automation window. It does not access your logged-in tabs, saved passwords, or normal-session cookies. | Card body, under the steps |
| `browser-bridge.verify.step` | Step %1$lld of %2$lld | Verifying view. Superseded in this port; kept for a future bridge |
| `browser-bridge.verify.badge` | In progress | Verifying view badge |
| `browser-bridge.verify.progress.a11y` | Installation progress | Progress bar `aria-label` |
| `browser-bridge.verify.row.download` | Download and verify | Verifying row; subtitle `SHA256SUMS and the release signature match.`, badge `Done` |
| `browser-bridge.verify.row.load` | Load the unpacked extension | Verifying row; subtitle `Drives the browser's own extensions page.`, badge `Current` |
| `browser-bridge.verify.row.service` | Check the local service | Verifying row; subtitle `Polls the bridge status endpoint.`, badge `Pending` |
| `browser-bridge.verify.row.profile` | Cross-check the browser profile | Verifying row; subtitle `Confirms the installed-extension record.`, badge `Pending` |
| `browser-bridge.connected.extension` | Extension | Connected row; subtitle `v0.1.0`, badge `Connected` |
| `browser-bridge.connected.service` | Local service | Connected row; subtitle `127.0.0.1:10086`, badge `Running` |
| `browser-bridge.connected.auth` | Authentication | Connected row; subtitle `Per-install token`, badge `Active` |
| `browser-bridge.connected.summary` | Installed and connected. | Status line under the card |
| `browser-bridge.failed.title` | Could not connect | Failure card title |
| `browser-bridge.failed.body` | Make sure the extension is enabled, then try again. | Failure card subtitle |
| `browser-bridge.section.advanced` | Advanced | Section title |
| `browser-bridge.address.help` | The browser bridge is not built in this release. No listener or address is exposed. | Help under the static address line |

Safari setup on this route is manual: the five ordered steps describe Safari's settings, `Open Safari Settings` opens Safari's Settings pane, and the fifth, optional step is a copy-only `/usr/bin/safaridriver --enable` command — Anton-CU never opens Terminal or runs it for the user.

### 5.5 `05-agent-connections`

| Key | English value | Where |
|---|---|---|
| `agents.subtitle` | Give a local agent access to Anton-CU. | Under the panel heading |
| `agents.segment.a11y` | Agent detection state | Segment group `aria-label` |
| `agents.section.detected` | Detected agents | Section title |
| `agents.agent-other.subtitle` | Use the MCP setup below for any other MCP client. | Other-agent row subtitle |
| `agents.note.restart` | After you add the MCP setup to an AI assistant, quit and reopen it, then tell it what you want to do. | Note under the detected-agents card |
| `agents.empty.title` | No supported local agents detected | Empty state title |
| `agents.empty.body` | Install a supported agent, then reopen this panel. | Empty state subtitle |
| `agents.section.mcp-setup` | MCP setup | Section title |
| `agents.mcp-setup.intro` | Copy the MCP setup instructions below, send them to your agent, and ask it to complete the connection. | Card intro |
| `agents.copy-error` | Could not copy. Select the text and copy it manually. | Clipboard failure under either copy button |
| `agents.mcp-setup.note` | The MCP front-end talks to the local service over the authenticated local socket. Nothing leaves this Mac. | Card footnote |
| `agents.section.kimi` | Kimi Code | Section title |
| `agents.kimi.body` | Kimi Code reads its user-level config at session start. Anton-CU merges one entry into the existing `mcpServers` object and leaves every other server untouched. | Card body; `mcpServers` is a literal |
| `agents.kimi.note` | No `type` and no `transport`: Kimi Code infers stdio from `command`. Start a new Kimi Code session, or restart it, after the entry is written. | Card footnote; key names are literals |

### 5.6 `06-recording-hud`

| Key | English value | Where |
|---|---|---|
| `recording.hud.a11y` | Recording controls | HUD group accessibility label |
| `recording.consent.title` | Consent | Consent card heading |
| `recording.consent.body` | Recording is opt-in. Keystrokes, clicks, window content, and supported page content stay on this Mac. | Consent card body |
| `recording.consent.limit` | 30-minute limit | Consent card line |
| `recording.consent.filters` | Filters: excluded apps, blocked sites, private windows | Consent card line |
| `recording.discard-confirm.body` | You can't recover this recording after discarding it. | Confirmation body |

There is no start control and no start copy. Recording begins from an explicit user action or a
consented MCP request; the HUD is a consequence (contract §5.3).

### 5.7 `07-operation-preview`

| Key | English value | Where |
|---|---|---|
| `preview.state.a11y` | Preview state | Segment group `aria-label` |
| `preview.waiting` | Waiting for live frames… | Canvas, waiting state |
| `preview.unavailable` | Preview unavailable. Retry. | Canvas, unavailable state; the `Retry` button repeats the verb |
| `preview.paused.body` | Preview paused. Retry. | Paused preview canvas |
| `preview.card.title` | Local preview | Caption card heading |
| `preview.card.body` | The preview is local. Frames never leave this Mac. | Caption card body |
| `preview.card.stack` | Preview stack: top-right, capped, draggable. | (annotation) mockup caption; not shipped |

### 5.8 `08-settings-updates` — Anton-CU addition (`origin: proposal`)

| Key | English value | Where |
|---|---|---|
| `settings.subtitle` | Anton-CU %@ | Under the panel heading; `%@` is the version string |
| `settings.section.general` | General | Section title |
| `settings.section.updates` | Updates | Section title |
| `settings.section.privacy` | Privacy | Section title |
| `settings.section.about` | About | Section title |
| `settings.launch-at-login.subtitle` | Start the menu-bar app when you sign in. | Row subtitle |
| `settings.language.title` | Language | Row title |
| `settings.language.subtitle` | Language used by Anton-CU. Appears when more than one language is available. | Row subtitle |
| `settings.language.value` | English | Current language beside button |
| `settings.language.a11y` | Choose language | Button accessibility label |
| `settings.updates.note` | Anton-CU never checks in the background. Downloads happen only when you ask. | Note above the update row |
| `settings.updates.row` | Software update | Row title; the state badge follows it |
| `settings.updates.verify-note` | Release assets are verified against SHA256SUMS and the release signature. | Note under the update row |
| `settings.privacy.telemetry.subtitle` | No analytics, crash reporting, or usage data. | Row subtitle |
| `settings.privacy.cloud.subtitle` | No accounts, gateways, or hosted relays. | Row subtitle |
| `settings.privacy.loopback.subtitle` | No wildcard bind and no LAN discovery. | Row subtitle |
| `settings.privacy.security.subtitle` | Local-only posture, permissions and bridge authentication. | Security row subtitle |
| `settings.privacy.security.a11y` | Open Security & privacy | Chevron button accessibility label |
| `settings.about.build` | v%@ · MIT · local | About row trailing string; version interpolated |

### 5.9 `09-security-local-only` — Anton-CU addition (`origin: proposal`)

| Key | English value | Where |
|---|---|---|
| `security.subtitle` | Local only by design. | Under the panel heading |
| `security.section.posture` | Local-only posture | Section title |
| `security.all-local.title` | All local | Card heading |
| `security.all-local.body` | Nothing about you, this Mac, your apps, or your actions leaves this machine. | Card body |
| `security.section.permissions` | Permissions | Section title |
| `security.section.bridge` | Browser bridge | Section title |
| `security.badge.yes` | Yes | Posture row value (read-only) |
| `security.permission.accessibility.subtitle` | App interfaces, input, and observation. | Row subtitle |
| `security.permission.screen-recording.subtitle` | Screen and window capture. | Row subtitle |
| `security.permission.input-monitoring.subtitle` | Not needed by the core tool path. | Row subtitle |
| `security.bridge.not-built` | No browser bridge, extension or loopback service is built in this release. | Section note under the Browser bridge rows. The three row titles (`security.bridge-loopback`, `security.bridge-token`, `security.bridge-cloud`) state the intended posture and nothing more; none carries a subtitle that claims a listener, an extension or a token |

**Design-addition policy copy.** Screens 08 and 09 are Anton-CU design additions and are read-only
(their `origin: proposal` metadata stays in the registry; they render no visible Proposal tag or
policy line). Do not state or imply that either screen was recovered from the original app, and do
not add a control that mutates permissions, starts a listener or opens a network path. The security
route's rows read only; grant actions stay on 02 and 03.

## 6. Error codes → user-facing sentences

The wire code is never shown. The shell maps every typed failure to a sentence plus the one action
the user can take. All sentences below are **design copy** (the mockups show no error surfaces) and
follow §2. Keys are `error.<wire code>` with the code spelling unchanged. Every key in the closed
list of [`UI-DATA-MAP.md`](UI-DATA-MAP.md) §6.1 appears here; `error.conflict` is the one addition,
because the ownership refusal needs its own sentence. These keys are additive to the control set and
are never control `copyKey` values.

| Code (wire) | Key | English sentence | Next action shown |
|---|---|---|---|
| `unauthorized` | `error.unauthorized` | Anton-CU could not authenticate this request. Reopen the panel, then try again. | Reopen the panel |
| `invalid_request` | `error.invalid_request` | The request was not valid, so nothing ran. Check it and send it again. | — |
| `deadline_exceeded` | `error.deadline_exceeded` | The request ran out of time and stopped. If input already started, look at the screen before you retry. | — |
| `disconnected` | `error.disconnected` | The connection to the local service closed. Nothing else was sent. Reopen the panel, then try again. | Reopen the panel |
| `desktop_access_denied` | `error.desktop_access_denied` | Desktop access is off, so the request was refused. Turn on Desktop access in Computer apps, then try again. | Open Computer apps |
| `approval_required` | `error.approval_required` | This request needs your approval before it can run. Approve it, then try again. | — |
| `cancelled` | `error.cancelled` | The request was cancelled. Look at the current screen before you send another one. | — |
| `conflict` | `error.conflict` | An existing Safari MCP entry is different from the one Anton-CU would write, so nothing was changed. The Safari MCP status names the agent; the entry you have is left as it is. | Open Safari MCP status |
| any other code | `error.unexpected` | Something went wrong, so the request did not run. Check the current state and try again. | — |

`conflict` is not a transport failure: it is the per-agent ownership state from `mcp.safari.set`,
returned with a diff. It renders through the Safari MCP status family (`panel.safari-mcp-status`,
badge `state.agent.conflict`), which is where the next action takes the reader, and uses
`error.conflict` only for the sentence. Every other code the
shell cannot reach — `duplicate_request`, `request_not_found`, `invalid_menu_owner`, `stale_window`,
`native_sheet_guard`, `ax_window_move`, `unverifiable`, `response_too_large` — maps to
`error.unexpected`; the raw code is logged, never printed. Those codes get their own sentences only
if a shell surface ever becomes able to reach them.

Rules for the map:

- One sentence, or two short ones; the second names the next action.
- Never expose the code, the syscall, the TCC service name or a path in the sentence. Paths belong in
  the action (the pane name), not the diagnosis.
- Never offer a retry that the design forbids: Safari automation setup is manual and guided; the
  optional `/usr/bin/safaridriver --enable` command is copy-only, and the app never opens Terminal
  or runs `sudo`.
- A denied permission is never a crash and never a modal error; the row reports the missing
  permission and the sentence explains the consequence.
- A cancellation the user caused returns the control to idle with no error chrome; the sentence above
  is for a service-side teardown, where silence would look like a failure.

## 7. Interpolation, plurals, formats

| Kind | Form | Rule |
|---|---|---|
| Single string argument | `%@` | One argument, never built by concatenation. `"Safari — %@"` is one key, not `"Safari" + " — " + title`. |
| Two or more arguments | `%1$@`, `%2$lld` | Positional from the first argument, so the sentence order is explicit and an argument cannot shift silently. |
| Count of agents or apps | `%lld` with plural variations | English has `one` and `other` only. Zero uses `other`, and the zero case is the empty state, not a plural row. |
| Version string | `v%@` | Argument is the bundle version (`0.1.0-dev`). The `v` is part of the copy; the digits are not part of the text. |
| Elapsed time | `%@` rendered as `mm:ss` | Built from minutes and seconds, zero-padded (`04:12`). Capped by the 30-minute limit, so there is no hour form. Never a sentence, never a plural. |
| Date | pass a `Date`, do not interpolate a formatted string | The shell formats with `.formatted(date:time:)`; if a date must sit inside a sentence, use `%@` and the app's date style. |
| Percent | `%%` | Literal percent sign in a format string. |
| Path, command, key name | `%@` or a literal segment | Never localised, never reflowed. If it sits inside a sentence, it is a separate argument. |

Plural keys. No current control renders a count, so these are **reserved design copy**: define them
in the catalog now so a later count surface cannot invent its own wording.

| Key | one | other |
|---|---|---|
| `agents.count` | %lld agent detected | %lld agents detected |
| `apps.count` | %lld app | %lld apps |

The zero case is never a plural row: it is the empty state (`agents.empty.title`, `panel.empty.agents`).
A date is not a plural either; the reserved date key is `common.date` = `%@`, filled with the app's date
style and never with a hand-built `yyyy-MM-dd` string.

## 8. Strings that are never localised

| Class | Examples | Why |
|---|---|---|
| Control ids and accessibility ids | `anton-cu.panel-dashboard.toggle-safari-mcp`, `panel-dashboard.check-updates` | Stable test and VoiceOver handles. They never enter the catalog and never become keys. |
| Wire error codes and typed keys | `unauthorized`, `desktop_access_denied`, `conflict` | Protocol values (RD-5A). The user-facing sentence is the keyed copy. |
| Tool names, admin op names, protocol name | `mcp.safari.set`, `desktop_access.set`, `permissions.ensure`, `ANTON-CU-UDS-1` | Wire vocabulary. |
| Paths and executables | `/usr/bin/safaridriver`, `~/Library/WebDriver/com.apple.Safari.plist`, `~/.kimi-code/mcp.json`, `/Applications/AntonCU.app/Contents/MacOS/anton-cu` | Literal filesystem locations. |
| Commands and config keys | `safaridriver --mcp`, `claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp`, `/usr/bin/safaridriver --enable`, `mcpServers`, `type`, `transport`, `SHA256SUMS` | Copied and pasted verbatim. |
| Addresses and literals | `127.0.0.1`, `ws://127.0.0.1:10086/ws`, `0600`, `0.7.6` | Values, not prose. |
| Product and protocol names | Anton-CU, `anton-cu`, `AntonCU`, `AntonCU.app`, Claude Code, Codex, Gemini, Kimi Code, Safari, Chrome, Microsoft Edge | Brand and bundle names; never localised, never cased differently. |
| Menu and key glyphs inside a literal | `Cmd+Q` in copied setup text | The copied text must match what the user sees in Safari. |

Product names are never localised and never replaced with a different product name.

## 9. Catalog wiring and checks

1. The Swift shell ships one `Localizable.xcstrings` with `en` as the only localization in this
   project; adding another language adds a `localizations` table for the same keys, needs no
   Swift/key/deck change, and makes the picker appear automatically when more than one localization
   is available. French is likely first; out of scope. This deck is the review surface; the catalog
   is the build artifact.
2. Keys are the catalog keys verbatim, including dots and hyphens. Developer-facing comments in the
   catalog carry this deck's "Where it renders" column. Identifiers, paths and wire values are never
   keys; where one appears inside a rendered string it is a literal segment or a `%@` argument, and
   the key comment says so.
3. Run `node scripts/gen-ui-registry.mjs --check` before every commit. It fails with a list of
   missing keys if a `copyKey` in the spec has no row here, so adding a control is a two-file change:
   the spec, then this deck.
4. Adding copy is additive. Changing a rendered English value is a copy change, not a contract
   change; changing a key, a control id or a state name is a contract break and needs a version note
   (contract §7). Gate L1 (`docs/ui/UI-LOCALISATION.md` §8) extracts every key table in this deck (keys contain a dot) plus the §6 `error.*` keys (**312 keys** at this revision: the Safari setup revision adds twelve keys and removes eleven, and the Anton identity revision removes the menu-bar-icon and Proposal keys and adds `onboarding.guide.screen-recording`).

**Change process.** Change the spec first if the control list changes, then this deck, then regenerate
the registry. Where a mockup string asserts a capability the app does not have — the browser-bridge
install and verify paragraphs in §5.4 — the deck lists it as superseded and the shell renders the
contract wording instead. Never edit a mockup to make this deck true.
