<!-- GENERATED FILE — do not edit. Source: mockups/src/screens/control-spec.json.
     Regenerate with: node scripts/gen-ui-registry.mjs --write -->

# Anton-CU UI control inventory

This is the complete, ordered control inventory for the SwiftUI shell. It is generated from
`mockups/src/screens/control-spec.json`; the machine-readable form is
[`../ui-control-registry.json`](../ui-control-registry.json). The narrative contract is
[`UI-CONTRACT.md`](../UI-CONTRACT.md); behaviour, copy, geometry and data binding live in the
sibling documents linked from [`README.md`](README.md).

9 screens, **137 controls**. Roles are VoiceOver roles; owners are
`screen` (the route renders it) or `host` (the shell or a floating surface owns it).

| Screen | Route | Surface | Controls |
|---|---|---|---|
| Menu-bar panel | `01-panel-dashboard` | panel | 35 |
| Computer apps | `02-computer-apps` | route | 9 |
| Permissions onboarding | `03-permissions-onboarding` | floating | 17 |
| Browser bridge | `04-browser-bridge` | route | 22 |
| Agent connections | `05-agent-connections` | route | 16 |
| Recording HUD | `06-recording-hud` | hud | 7 |
| Operation preview | `07-operation-preview` | preview | 8 |
| Settings & updates | `08-settings-updates` | route | 11 |
| Security & privacy | `09-security-local-only` | route | 12 |

## 01 — Menu-bar panel

Route `#/01-panel-dashboard` · surface `panel` · origin **structure** · 35 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | panel-dashboard.panel-dashboard | `panel-dashboard` | `anton-cu.panel-dashboard.panel-dashboard` | group | panel | screen | structure | — | — | — | — | `none` | `panel.dashboard` |
| 2 | panel-dashboard.security-line | `security-line` | `anton-cu.panel-dashboard.security-line` | status | text | screen | proposal | Local only — nothing leaves this Mac. | — | — | — | `none` | `panel.security-line` |
| 3 | panel-dashboard.toggle-computer-apps | `toggle-computer-apps` | `anton-cu.panel-dashboard.toggle-computer-apps` | switch | switch | screen | structure | true | on, off | — | — | `desktop_access.set` | `panel.computer-apps` |
| 4 | panel-dashboard.open-computer-apps | `open-computer-apps` | `anton-cu.panel-dashboard.open-computer-apps` | link | link | screen | structure | — | — | — | — | `nav:computer-apps` | `panel.open-computer-apps` |
| 5 | panel-dashboard.toggle-browser-connection | `toggle-browser-connection` | `anton-cu.panel-dashboard.toggle-browser-connection` | status | badge | screen | structure | Not set up | not-set-up, connected | — | — | `none` | `panel.browser-connection` |
| 6 | panel-dashboard.open-browser-bridge | `open-browser-bridge` | `anton-cu.panel-dashboard.open-browser-bridge` | link | link | screen | structure | — | — | — | — | `nav:browser-bridge` | `panel.open-browser-bridge` |
| 7 | panel-dashboard.toggle-safari-mcp | `toggle-safari-mcp` | `anton-cu.panel-dashboard.toggle-safari-mcp` | switch | switch | screen | structure | false | off, on | — | not-checking | `mcp.safari.set` | `panel.safari-mcp` |
| 8 | panel-dashboard.safari-mcp-status | `safari-mcp-status` | `anton-cu.panel-dashboard.safari-mcp-status` | status | text | screen | structure | Off — no agent configuration is written. | off, on | — | — | `none` | `panel.safari-mcp-status` |
| 9 | panel-dashboard.safari-automation-status | `safari-automation-status` | `anton-cu.panel-dashboard.safari-automation-status` | status | badge | screen | structure | Not verified | Not verified, Checking…, Disabled, Enabled, Unknown | — | — | `none` | `panel.safari-automation` |
| 10 | panel-dashboard.check-safari-automation | `check-safari-automation` | `anton-cu.panel-dashboard.check-safari-automation` | button | button | screen | structure | — | idle, checking | — | status-not-checking | `mcp.safari.check` | `panel.check-safari-automation` |
| 11 | panel-dashboard.open-safari-setup | `open-safari-setup` | `anton-cu.panel-dashboard.open-safari-setup` | button | button | screen | proposal | — | — | — | — | `host:open-safari-setup` | `panel.open-safari-setup` |
| 12 | panel-dashboard.safari-setup-dialog | `safari-setup-dialog` | `anton-cu.panel-dashboard.safari-setup-dialog` | dialog | dialog | screen | proposal | — | open, closed | safari-setup-open | — | `none` | `panel.safari-setup-dialog` |
| 13 | panel-dashboard.close-safari-setup | `close-safari-setup` | `anton-cu.panel-dashboard.close-safari-setup` | button | button | screen | proposal | — | — | safari-setup-open | — | `dismiss` | `panel.close-safari-setup` |
| 14 | panel-dashboard.safari-setup-done | `safari-setup-done` | `anton-cu.panel-dashboard.safari-setup-done` | button | button | screen | proposal | — | — | safari-setup-open | — | `host:safari-setup-done` | `panel.safari-setup-done` |
| 15 | panel-dashboard.safari-automation-steps | `safari-automation-steps` | `anton-cu.panel-dashboard.safari-automation-steps` | list | list | screen | proposal | — | — | safari-setup-open | — | `none` | `panel.safari-automation-steps` |
| 16 | panel-dashboard.open-safari-settings | `open-safari-settings` | `anton-cu.panel-dashboard.open-safari-settings` | button | button | screen | proposal | — | — | safari-setup-open | — | `host:open-safari` | `panel.open-safari-settings` |
| 17 | panel-dashboard.safari-driver-optional | `safari-driver-optional` | `anton-cu.panel-dashboard.safari-driver-optional` | status | text | screen | proposal | — | — | safari-setup-open | — | `none` | `panel.safari-driver-optional` |
| 18 | panel-dashboard.copy-safaridriver-enable | `copy-safaridriver-enable` | `anton-cu.panel-dashboard.copy-safaridriver-enable` | button | button | screen | proposal | — | idle, copied, error | safari-setup-open | — | `copy:safaridriver-enable` | `panel.copy-safaridriver-enable` |
| 19 | panel-dashboard.agent-claude | `agent-claude` | `anton-cu.panel-dashboard.agent-claude` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `panel.agent-claude` |
| 20 | panel-dashboard.toggle-agent-claude | `toggle-agent-claude` | `anton-cu.panel-dashboard.toggle-agent-claude` | button | row | screen | port | — | idle, copied, error | — | — | `copy:claude` | `panel.toggle-claude` |
| 21 | panel-dashboard.agent-codex | `agent-codex` | `anton-cu.panel-dashboard.agent-codex` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `panel.agent-codex` |
| 22 | panel-dashboard.toggle-agent-codex | `toggle-agent-codex` | `anton-cu.panel-dashboard.toggle-agent-codex` | button | row | screen | port | — | idle, copied, error | — | — | `copy:codex` | `panel.toggle-codex` |
| 23 | panel-dashboard.agent-gemini | `agent-gemini` | `anton-cu.panel-dashboard.agent-gemini` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `panel.agent-gemini` |
| 24 | panel-dashboard.toggle-agent-gemini | `toggle-agent-gemini` | `anton-cu.panel-dashboard.toggle-agent-gemini` | button | row | screen | port | — | idle, copied, error | — | — | `copy:gemini` | `panel.toggle-gemini` |
| 25 | panel-dashboard.agent-kimi | `agent-kimi` | `anton-cu.panel-dashboard.agent-kimi` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `panel.agent-kimi` |
| 26 | panel-dashboard.toggle-agent-kimi | `toggle-agent-kimi` | `anton-cu.panel-dashboard.toggle-agent-kimi` | button | row | screen | port | — | idle, copied, error | — | — | `copy:kimi` | `panel.toggle-kimi` |
| 27 | panel-dashboard.open-agent-connections | `open-agent-connections` | `anton-cu.panel-dashboard.open-agent-connections` | link | link | screen | structure | — | — | — | — | `nav:agent-connections` | `panel.open-agent-connections` |
| 28 | panel-dashboard.restart-safari-dialog | `restart-safari-dialog` | `anton-cu.panel-dashboard.restart-safari-dialog` | dialog | dialog | screen | structure | — | closed, open | safari-restart-pending | — | `none` | `panel.restart-safari-dialog` |
| 29 | panel-dashboard.dismiss-restart-safari | `dismiss-restart-safari` | `anton-cu.panel-dashboard.dismiss-restart-safari` | button | button | screen | structure | — | — | dialog-open | — | `dismiss` | `panel.dismiss-restart-safari` |
| 30 | panel-dashboard.check-safari-restart | `check-safari-restart` | `anton-cu.panel-dashboard.check-safari-restart` | button | button | screen | structure | — | — | dialog-open | — | `host:relaunch-check` | `panel.check-safari-restart` |
| 31 | panel-dashboard.open-safari | `open-safari` | `anton-cu.panel-dashboard.open-safari` | button | button | screen | structure | — | — | dialog-open | — | `host:open-safari` | `panel.open-safari` |
| 32 | panel-dashboard.grant-permissions | `grant-permissions` | `anton-cu.panel-dashboard.grant-permissions` | button | button | screen | structure | — | — | — | — | `nav:onboarding` | `panel.grant-permissions` |
| 33 | panel-dashboard.open-settings | `open-settings` | `anton-cu.panel-dashboard.open-settings` | button | icon-button | screen | structure | — | — | — | — | `nav:settings` | `panel.open-settings` |
| 34 | panel-dashboard.check-updates | `check-updates` | `anton-cu.panel-dashboard.check-updates` | button | button | screen | structure | — | idle, checking, available, up-to-date, failed | — | update-not-applying | `update.check` | `panel.check-updates` |
| 35 | panel-dashboard.quit | `quit` | `anton-cu.panel-dashboard.quit` | button | button | screen | proposal | — | — | — | — | `host:quit` | `panel.quit` |

## 02 — Computer apps

Route `#/02-computer-apps` · surface `route` · origin **structure** · 9 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | computer-apps.computer-apps | `computer-apps` | `anton-cu.computer-apps.computer-apps` | group | panel | screen | structure | — | — | — | — | `none` | `computer-apps.title` |
| 2 | computer-apps.toggle-desktop-access | `toggle-desktop-access` | `anton-cu.computer-apps.toggle-desktop-access` | switch | switch | screen | structure | true | on, off | — | — | `desktop_access.set` | `computer-apps.desktop-access` |
| 3 | computer-apps.permission-accessibility | `permission-accessibility` | `anton-cu.computer-apps.permission-accessibility` | status | status-row | screen | structure | Granted | Granted, Missing | — | — | `none` | `computer-apps.permission-accessibility` |
| 4 | computer-apps.open-accessibility-settings | `open-accessibility-settings` | `anton-cu.computer-apps.open-accessibility-settings` | button | button | screen | structure | — | — | — | — | `open:accessibility` | `computer-apps.open-accessibility` |
| 5 | computer-apps.permission-screen-recording | `permission-screen-recording` | `anton-cu.computer-apps.permission-screen-recording` | status | status-row | screen | structure | Missing | Granted, Missing | — | — | `none` | `computer-apps.permission-screen-recording` |
| 6 | computer-apps.open-screen-recording-settings | `open-screen-recording-settings` | `anton-cu.computer-apps.open-screen-recording-settings` | button | button | screen | structure | — | — | — | — | `open:screen-recording` | `computer-apps.open-screen-recording` |
| 7 | computer-apps.permission-input-monitoring | `permission-input-monitoring` | `anton-cu.computer-apps.permission-input-monitoring` | status | status-row | screen | structure | Not required | Not required, Granted, Missing | — | — | `none` | `computer-apps.permission-input-monitoring` |
| 8 | computer-apps.security-line | `security-line` | `anton-cu.computer-apps.security-line` | status | text | screen | proposal | Screens and app content stay on this Mac. | — | — | — | `none` | `computer-apps.security-line` |
| 9 | computer-apps.check-updates | `check-updates` | `anton-cu.computer-apps.check-updates` | button | button | screen | structure | — | idle, checking, available, up-to-date, failed | — | update-not-applying | `update.check` | `computer-apps.check-updates` |

## 03 — Permissions onboarding

Route `#/03-permissions-onboarding` · surface `floating` · origin **structure** · 17 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | permissions-onboarding.onboarding-card | `onboarding-card` | `anton-cu.permissions-onboarding.onboarding-card` | group | card | screen | structure | — | open, closed | — | — | `none` | `onboarding.card` |
| 2 | permissions-onboarding.onboarding-guide | `onboarding-guide` | `anton-cu.permissions-onboarding.onboarding-guide` | group | panel | screen | structure | — | visible, hidden | — | — | `none` | `onboarding.guide` |
| 3 | permissions-onboarding.close-onboarding | `close-onboarding` | `anton-cu.permissions-onboarding.close-onboarding` | button | icon-button | screen | structure | — | — | — | — | `dismiss` | `onboarding.close` |
| 4 | permissions-onboarding.onboarding-permission-accessibility | `onboarding-permission-accessibility` | `anton-cu.permissions-onboarding.onboarding-permission-accessibility` | status | status-row | screen | structure | Granted | Granted, Missing | — | — | `none` | `onboarding.accessibility` |
| 5 | permissions-onboarding.onboarding-permission-screen-recording | `onboarding-permission-screen-recording` | `anton-cu.permissions-onboarding.onboarding-permission-screen-recording` | status | status-row | screen | structure | Needs action | Granted, Missing, Needs action | — | — | `none` | `onboarding.screen-recording` |
| 6 | permissions-onboarding.settings-accessibility-toggle | `settings-accessibility-toggle` | `anton-cu.permissions-onboarding.settings-accessibility-toggle` | button | row | host | structure | Granted | Granted, Missing | — | — | `host:system-settings` | `onboarding.settings-toggle` |
| 7 | permissions-onboarding.permissions-turned-on | `permissions-turned-on` | `anton-cu.permissions-onboarding.permissions-turned-on` | button | button | screen | structure | — | idle, checked | — | step-idle | `permissions.ensure` | `onboarding.turned-on` |
| 8 | permissions-onboarding.permissions-finish | `permissions-finish` | `anton-cu.permissions-onboarding.permissions-finish` | button | button | screen | structure | — | checked, applied | — | step-checked | `permissions.finish` | `onboarding.finish` |
| 9 | permissions-onboarding.guide-close | `guide-close` | `anton-cu.permissions-onboarding.guide-close` | button | icon-button | screen | structure | — | — | — | — | `dismiss` | `onboarding.close` |
| 10 | permissions-onboarding.guide-step-accessibility | `guide-step-accessibility` | `anton-cu.permissions-onboarding.guide-step-accessibility` | status | step | screen | structure | current | pending, current, complete | — | — | `none` | `onboarding.accessibility` |
| 11 | permissions-onboarding.guide-step-screen-recording | `guide-step-screen-recording` | `anton-cu.permissions-onboarding.guide-step-screen-recording` | status | step | screen | structure | pending | pending, current, complete | — | — | `none` | `onboarding.screen-recording` |
| 12 | permissions-onboarding.guide-step-done | `guide-step-done` | `anton-cu.permissions-onboarding.guide-step-done` | status | step | screen | structure | pending | pending, current, complete | — | — | `none` | `onboarding.guide.done` |
| 13 | permissions-onboarding.guide-hint | `guide-hint` | `anton-cu.permissions-onboarding.guide-hint` | status | text | screen | structure | In the Accessibility list, turn on the switch for Anton-CU. If it isn't listed, drag Anton-CU into the list, then turn it on. | accessibility, screen-recording, done | — | — | `none` | `onboarding.guide.hint` |
| 14 | permissions-onboarding.guide-app-drag | `guide-app-drag` | `anton-cu.permissions-onboarding.guide-app-drag` | button | drag-row | screen | structure | — | — | legacy-phase-not-done | — | `drag` | `onboarding.guide.drag` |
| 15 | permissions-onboarding.guide-app-choose | `guide-app-choose` | `anton-cu.permissions-onboarding.guide-app-choose` | status | row | screen | structure | — | — | modern-phase-not-done | — | `none` | `onboarding.guide.drag` |
| 16 | permissions-onboarding.guide-status | `guide-status` | `anton-cu.permissions-onboarding.guide-status` | status | text | screen | structure | Waiting for the Accessibility switch to be turned on. | accessibility-waiting, accessibility-on, screen-recording-waiting, screen-recording-on, done | — | — | `none` | `onboarding.guide.status.waiting` |
| 17 | permissions-onboarding.permissions-apply | `permissions-apply` | `anton-cu.permissions-onboarding.permissions-apply` | button | button | screen | structure | — | — | phase-screen-recording | phase-screen-recording | `host:relaunch` | `onboarding.finish` |

## 04 — Browser bridge

Route `#/04-browser-bridge` · surface `route` · origin **structure** · 22 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | browser-bridge.browser-bridge | `browser-bridge` | `anton-cu.browser-bridge.browser-bridge` | group | panel | screen | structure | — | not-installed, verifying, connected, failed | — | — | `none` | `browser-bridge.title` |
| 2 | browser-bridge.bridge-state-not-installed | `bridge-state-not-installed` | `anton-cu.browser-bridge.bridge-state-not-installed` | status | segment | screen | structure | active | active, inactive | — | — | `state:not-installed` | `browser-bridge.state.not-installed` |
| 3 | browser-bridge.bridge-state-verifying | `bridge-state-verifying` | `anton-cu.browser-bridge.bridge-state-verifying` | status | segment | screen | structure | inactive | active, inactive | — | — | `state:verifying` | `browser-bridge.state.verifying` |
| 4 | browser-bridge.bridge-state-connected | `bridge-state-connected` | `anton-cu.browser-bridge.bridge-state-connected` | status | segment | screen | structure | inactive | active, inactive | — | — | `state:connected` | `browser-bridge.state.connected` |
| 5 | browser-bridge.bridge-state-failed | `bridge-state-failed` | `anton-cu.browser-bridge.bridge-state-failed` | status | segment | screen | structure | inactive | active, inactive | — | — | `state:failed` | `browser-bridge.state.failed` |
| 6 | browser-bridge.choose-chrome | `choose-chrome` | `anton-cu.browser-bridge.choose-chrome` | button | button | screen | structure | — | selected, unselected | — | state-not-installed | `none` | `browser-bridge.choose-chrome` |
| 7 | browser-bridge.choose-edge | `choose-edge` | `anton-cu.browser-bridge.choose-edge` | button | button | screen | structure | — | selected, unselected | — | state-not-installed | `none` | `browser-bridge.choose-edge` |
| 8 | browser-bridge.install-extension | `install-extension` | `anton-cu.browser-bridge.install-extension` | button | button | screen | structure | — | — | state-not-installed | display-only | `none` | `browser-bridge.install` |
| 9 | browser-bridge.safari-support | `safari-support` | `anton-cu.browser-bridge.safari-support` | status | card | screen | structure | — | — | — | — | `none` | `browser-bridge.safari-support` |
| 10 | browser-bridge.safari-setup-steps | `safari-setup-steps` | `anton-cu.browser-bridge.safari-setup-steps` | list | list | screen | structure | — | — | — | — | `none` | `browser-bridge.safari-steps` |
| 11 | browser-bridge.open-safari-settings | `open-safari-settings` | `anton-cu.browser-bridge.open-safari-settings` | button | button | screen | proposal | — | — | — | — | `host:open-safari` | `browser-bridge.open-safari-settings` |
| 12 | browser-bridge.copy-safari-setup | `copy-safari-setup` | `anton-cu.browser-bridge.copy-safari-setup` | button | button | screen | structure | — | idle, copied, error | — | — | `copy:safari-setup` | `browser-bridge.copy-safari` |
| 13 | browser-bridge.safari-driver-optional | `safari-driver-optional` | `anton-cu.browser-bridge.safari-driver-optional` | status | text | screen | proposal | — | — | — | — | `none` | `browser-bridge.safari-driver-optional` |
| 14 | browser-bridge.copy-safaridriver-enable | `copy-safaridriver-enable` | `anton-cu.browser-bridge.copy-safaridriver-enable` | button | button | screen | proposal | — | idle, copied, error | — | — | `copy:safaridriver-enable` | `browser-bridge.copy-safaridriver-enable` |
| 15 | browser-bridge.continue-verification | `continue-verification` | `anton-cu.browser-bridge.continue-verification` | button | button | screen | structure | — | — | state-verifying | display-only | `none` | `browser-bridge.continue` |
| 16 | browser-bridge.pin-extension | `pin-extension` | `anton-cu.browser-bridge.pin-extension` | button | button | screen | structure | — | — | state-connected | display-only | `none` | `browser-bridge.pin` |
| 17 | browser-bridge.reinstall-extension | `reinstall-extension` | `anton-cu.browser-bridge.reinstall-extension` | button | button | screen | structure | — | — | state-failed | display-only | `none` | `browser-bridge.reinstall` |
| 18 | browser-bridge.retry-connection | `retry-connection` | `anton-cu.browser-bridge.retry-connection` | button | button | screen | structure | — | — | state-failed | display-only | `none` | `browser-bridge.retry` |
| 19 | browser-bridge.open-advanced-settings | `open-advanced-settings` | `anton-cu.browser-bridge.open-advanced-settings` | button | button | screen | structure | — | — | state-connected | display-only | `none` | `browser-bridge.advanced` |
| 20 | browser-bridge.local-service-address | `local-service-address` | `anton-cu.browser-bridge.local-service-address` | status | text | screen | structure | Not available in this build | — | — | — | `none` | `browser-bridge.address` |
| 21 | browser-bridge.security-line | `security-line` | `anton-cu.browser-bridge.security-line` | status | text | screen | proposal | No browser bridge is built in this release. | — | — | — | `none` | `browser-bridge.security-line` |
| 22 | browser-bridge.check-updates | `check-updates` | `anton-cu.browser-bridge.check-updates` | button | button | screen | structure | — | idle, checking, available, up-to-date, failed | — | update-not-applying | `update.check` | `browser-bridge.check-updates` |

## 05 — Agent connections

Route `#/05-agent-connections` · surface `route` · origin **structure** · 16 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | agent-connections.agent-connections | `agent-connections` | `anton-cu.agent-connections.agent-connections` | group | panel | screen | structure | — | — | — | — | `none` | `agents.title` |
| 2 | agent-connections.agents-detected | `agents-detected` | `anton-cu.agent-connections.agents-detected` | status | group | screen | structure | — | detected, none | — | — | `none` | `agents.detected` |
| 3 | agent-connections.agents-none | `agents-none` | `anton-cu.agent-connections.agents-none` | status | group | screen | structure | — | detected, none | — | — | `none` | `agents.none` |
| 4 | agent-connections.agent-claude | `agent-claude` | `anton-cu.agent-connections.agent-claude` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `agents.agent-claude` |
| 5 | agent-connections.agent-codex | `agent-codex` | `anton-cu.agent-connections.agent-codex` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `agents.agent-codex` |
| 6 | agent-connections.agent-gemini | `agent-gemini` | `anton-cu.agent-connections.agent-gemini` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `agents.agent-gemini` |
| 7 | agent-connections.agent-kimi | `agent-kimi` | `anton-cu.agent-connections.agent-kimi` | row | row | screen | structure | — | enabled, installed | — | — | `none` | `agents.agent-kimi` |
| 8 | agent-connections.agent-other | `agent-other` | `anton-cu.agent-connections.agent-other` | row | row | screen | structure | — | installed, not-detected | — | — | `none` | `agents.agent-other` |
| 9 | agent-connections.toggle-agent-claude | `toggle-agent-claude` | `anton-cu.agent-connections.toggle-agent-claude` | button | row | screen | port | — | idle, copied, error | — | — | `copy:claude` | `agents.toggle-claude` |
| 10 | agent-connections.toggle-agent-codex | `toggle-agent-codex` | `anton-cu.agent-connections.toggle-agent-codex` | button | row | screen | port | — | idle, copied, error | — | — | `copy:codex` | `agents.toggle-codex` |
| 11 | agent-connections.toggle-agent-gemini | `toggle-agent-gemini` | `anton-cu.agent-connections.toggle-agent-gemini` | button | row | screen | port | — | idle, copied, error | — | — | `copy:gemini` | `agents.toggle-gemini` |
| 12 | agent-connections.toggle-agent-kimi | `toggle-agent-kimi` | `anton-cu.agent-connections.toggle-agent-kimi` | button | row | screen | port | — | idle, copied, error | — | — | `copy:kimi` | `agents.toggle-kimi` |
| 13 | agent-connections.rescan-agents | `rescan-agents` | `anton-cu.agent-connections.rescan-agents` | button | button | screen | structure | — | — | view-none | — | `rescan` | `agents.rescan` |
| 14 | agent-connections.copy-mcp-command | `copy-mcp-command` | `anton-cu.agent-connections.copy-mcp-command` | button | button | screen | structure | — | idle, copied, error | — | — | `copy:mcp-command` | `agents.copy-command` |
| 15 | agent-connections.copy-mcp-json | `copy-mcp-json` | `anton-cu.agent-connections.copy-mcp-json` | button | button | screen | structure | — | idle, copied, error | — | — | `copy:mcp-json` | `agents.copy-json` |
| 16 | agent-connections.check-updates | `check-updates` | `anton-cu.agent-connections.check-updates` | button | button | screen | structure | — | idle, checking, available, up-to-date, failed | — | update-not-applying | `update.check` | `agents.check-updates` |

## 06 — Recording HUD

Route `#/06-recording-hud` · surface `hud` · origin **structure** · 7 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | recording-hud.recording-hud | `recording-hud` | `anton-cu.recording-hud.recording-hud` | group | panel | screen | structure | — | recording, discard-confirm | — | — | `none` | `recording.hud` |
| 2 | recording-hud.hud-grip | `hud-grip` | `anton-cu.recording-hud.hud-grip` | button | icon-button | screen | structure | — | — | — | — | `drag` | `recording.grip` |
| 3 | recording-hud.recording-timer | `recording-timer` | `anton-cu.recording-hud.recording-timer` | status | text | screen | structure | 00:00 | running, stopped | — | — | `none` | `recording.timer` |
| 4 | recording-hud.stop-recording | `stop-recording` | `anton-cu.recording-hud.stop-recording` | button | icon-button | screen | structure | — | — | — | — | `recording.stop` | `recording.stop` |
| 5 | recording-hud.discard-recording | `discard-recording` | `anton-cu.recording-hud.discard-recording` | button | icon-button | screen | structure | — | — | — | — | `recording.discard` | `recording.discard` |
| 6 | recording-hud.cancel-discard | `cancel-discard` | `anton-cu.recording-hud.cancel-discard` | button | button | screen | structure | — | — | confirm-open | — | `dismiss` | `recording.cancel-discard` |
| 7 | recording-hud.confirm-discard | `confirm-discard` | `anton-cu.recording-hud.confirm-discard` | button | button | screen | structure | — | — | confirm-open | — | `recording.discard.confirm` | `recording.confirm-discard` |

## 07 — Operation preview

Route `#/07-operation-preview` · surface `preview` · origin **structure** · 8 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | operation-preview.preview-window | `preview-window` | `anton-cu.operation-preview.preview-window` | group | panel | screen | structure | — | waiting, live, unavailable | — | — | `none` | `preview.window` |
| 2 | operation-preview.preview-close | `preview-close` | `anton-cu.operation-preview.preview-close` | button | icon-button | screen | structure | — | — | — | — | `dismiss` | `preview.close` |
| 3 | operation-preview.preview-state-waiting | `preview-state-waiting` | `anton-cu.operation-preview.preview-state-waiting` | status | segment | screen | structure | active | active, inactive | — | — | `state:waiting` | `preview.state.waiting` |
| 4 | operation-preview.preview-state-live | `preview-state-live` | `anton-cu.operation-preview.preview-state-live` | status | segment | screen | structure | inactive | active, inactive | — | — | `state:live` | `preview.state.live` |
| 5 | operation-preview.preview-state-unavailable | `preview-state-unavailable` | `anton-cu.operation-preview.preview-state-unavailable` | status | segment | screen | structure | inactive | active, inactive | — | — | `state:unavailable` | `preview.state.unavailable` |
| 6 | operation-preview.preview-retry | `preview-retry` | `anton-cu.operation-preview.preview-retry` | button | button | screen | structure | — | — | state-unavailable | — | `preview.get` | `preview.retry` |
| 7 | operation-preview.preview-retry-paused | `preview-retry-paused` | `anton-cu.operation-preview.preview-retry-paused` | button | button | screen | structure | — | — | paused-visible | — | `preview.get` | `preview.retry-paused` |
| 8 | operation-preview.preview-paused | `preview-paused` | `anton-cu.operation-preview.preview-paused` | group | panel | screen | structure | — | visible, hidden | — | — | `none` | `preview.paused` |

## 08 — Settings & updates

Route `#/08-settings-updates` · surface `route` · origin **proposal** · 11 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | settings-updates.settings-updates | `settings-updates` | `anton-cu.settings-updates.settings-updates` | group | panel | screen | proposal | — | — | — | — | `none` | `settings.title` |
| 2 | settings-updates.toggle-launch-at-login | `toggle-launch-at-login` | `anton-cu.settings-updates.toggle-launch-at-login` | switch | switch | screen | proposal | true | on, off | — | — | `settings.set` | `settings.launch-at-login` |
| 3 | settings-updates.choose-menu-bar-icon | `choose-menu-bar-icon` | `anton-cu.settings-updates.choose-menu-bar-icon` | button | button | screen | proposal | shield | a-mark, shield, grid | — | — | `settings.set` | `settings.menu-bar-icon` |
| 4 | settings-updates.choose-language | `choose-language` | `anton-cu.settings-updates.choose-language` | button | button | screen | proposal | en | — | multiple-localizations | — | `host:set-language` | `settings.language` |
| 5 | settings-updates.settings-check-updates | `settings-check-updates` | `anton-cu.settings-updates.settings-check-updates` | button | button | screen | proposal | — | idle, checking, available, verifying, applying, failed, up-to-date | — | activity-idle | `update.check` | `settings.check-updates` |
| 6 | settings-updates.update-state | `update-state` | `anton-cu.settings-updates.update-state` | status | badge | screen | proposal | Up to date | checking, available, verifying, applying, failed, up-to-date | — | — | `none` | `settings.update-state` |
| 7 | settings-updates.privacy-telemetry | `privacy-telemetry` | `anton-cu.settings-updates.privacy-telemetry` | status | status-row | screen | proposal | None, by design | — | — | — | `none` | `settings.privacy-telemetry` |
| 8 | settings-updates.privacy-cloud | `privacy-cloud` | `anton-cu.settings-updates.privacy-cloud` | status | status-row | screen | proposal | None | — | — | — | `none` | `settings.privacy-cloud` |
| 9 | settings-updates.privacy-loopback | `privacy-loopback` | `anton-cu.settings-updates.privacy-loopback` | status | status-row | screen | proposal | Loopback only | — | — | — | `none` | `settings.privacy-loopback` |
| 10 | settings-updates.provenance-row | `provenance-row` | `anton-cu.settings-updates.provenance-row` | status | status-row | screen | proposal | Provenance: original 0.7.6 study | — | — | — | `none` | `settings.provenance` |
| 11 | settings-updates.open-security | `open-security` | `anton-cu.settings-updates.open-security` | link | link | screen | proposal | — | — | — | — | `nav:security` | `settings.open-security` |

## 09 — Security & privacy

Route `#/09-security-local-only` · surface `route` · origin **proposal** · 12 controls.

| # | Control | testid | a11y | Role | Kind | Owner | Origin | Default | States | Visible when | Enabled when | Action | Copy key |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | security-local-only.security-local-only | `security-local-only` | `anton-cu.security-local-only.security-local-only` | group | panel | screen | proposal | — | — | — | — | `none` | `security.title` |
| 2 | security-local-only.security-row-telemetry | `security-row-telemetry` | `anton-cu.security-local-only.security-row-telemetry` | status | status-row | screen | proposal | No telemetry | — | — | — | `none` | `security.telemetry` |
| 3 | security-local-only.security-row-cloud | `security-row-cloud` | `anton-cu.security-local-only.security-row-cloud` | status | status-row | screen | proposal | No cloud services | — | — | — | `none` | `security.cloud` |
| 4 | security-local-only.security-row-loopback | `security-row-loopback` | `anton-cu.security-local-only.security-row-loopback` | status | status-row | screen | proposal | Loopback only | — | — | — | `none` | `security.loopback` |
| 5 | security-local-only.security-row-remote | `security-row-remote` | `anton-cu.security-local-only.security-row-remote` | status | status-row | screen | proposal | No remote clients | — | — | — | `none` | `security.remote` |
| 6 | security-local-only.security-row-recording | `security-row-recording` | `anton-cu.security-local-only.security-row-recording` | status | status-row | screen | proposal | Opt-in, local only | — | — | — | `none` | `security.recording` |
| 7 | security-local-only.permission-accessibility | `permission-accessibility` | `anton-cu.security-local-only.permission-accessibility` | status | status-row | screen | proposal | Granted | Granted, Missing | — | — | `none` | `security.permission-accessibility` |
| 8 | security-local-only.permission-screen-recording | `permission-screen-recording` | `anton-cu.security-local-only.permission-screen-recording` | status | status-row | screen | proposal | Missing | Granted, Missing | — | — | `none` | `security.permission-screen-recording` |
| 9 | security-local-only.permission-input-monitoring | `permission-input-monitoring` | `anton-cu.security-local-only.permission-input-monitoring` | status | status-row | screen | proposal | Not required | Not required, Granted, Missing | — | — | `none` | `security.permission-input-monitoring` |
| 10 | security-local-only.bridge-loopback | `bridge-loopback` | `anton-cu.security-local-only.bridge-loopback` | status | status-row | screen | proposal | Loopback only | — | — | — | `none` | `security.bridge-loopback` |
| 11 | security-local-only.bridge-token | `bridge-token` | `anton-cu.security-local-only.bridge-token` | status | status-row | screen | proposal | Per-install token | — | — | — | `none` | `security.bridge-token` |
| 12 | security-local-only.bridge-cloud | `bridge-cloud` | `anton-cu.security-local-only.bridge-cloud` | status | status-row | screen | proposal | No cloud side panel | — | — | — | `none` | `security.bridge-cloud` |

## Shared chrome and host-owned surfaces

These are not per-screen controls; they have no screen-scoped id.

| Id | Owner | Note |
|---|---|---|
| `chrome.menu-bar` | host | Mockup/gallery menu bar only; the shell uses the real macOS menu bar. No dropdown. |
| `chrome.panel-back` | host | Shared back affordance on pushed routes; one shell implementation. |
| `chrome.toggle-theme` | host | Gallery review-bar control; never exists in the shell. |
| `chrome.status-item` | host | NSStatusItem; click toggles the panel. Outside the per-screen registry. |
| `chrome.recording-start` | host | Consented MCP request or host action starts a session; no panel control. |
| `chrome.hud-host` | host | Floating HUD hosting; not a route. |
| `chrome.preview-host` | host | Floating preview stack hosting; not a route. |
