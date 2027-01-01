# Anton-CU UI mockups

React 19 + TypeScript + Vite mockups for the Anton-CU control surface. They are **design review
artifacts**, not production UI code: the product is a Rust service plus a SwiftUI shell, and these
screens exist to settle layout, states, copy, and the local-only security posture before
implementation.

The design they illustrate is [`../docs/ANTON-CU-DESIGN-AND-FLOW.md`](../docs/ANTON-CU-DESIGN-AND-FLOW.md).
The screen structure is grounded in the reverse-engineering evidence (the original app's panel
routes, onboarding phases, recording HUD, operation preview, and browser-bridge states). Where
the evidence is silent, the screen is an Anton-CU design addition (`origin: proposal` in the spec)
and the gap is listed below. The original app was not launched to capture screenshots; the binary's
strings, assets, and Swift metadata supplied the structure.

## Run

```bash
cd mockups
npm install
npm run dev          # http://localhost:5173
```

Production-style preview, tests and the screenshot gate:

```bash
npm run typecheck
npm run build
npm test             # Vitest + coverage: 90% branch floor
../scripts/capture-mockups.sh
```

The capture script serves `dist/` on `127.0.0.1:8766`, captures every screen in both themes with
`playwright-cli`, and fails if any screen reports a browser console error. Screenshots land in
`screenshots/`.

## Routes and themes

The app uses hash routing so every screen and theme is a deterministic URL:

```
#/01-panel-dashboard?theme=light
#/04-browser-bridge?theme=dark
```

`#/` (or no hash) is the gallery. The fixed canvas is **1280×800**; window screens render a
macOS-like desktop with a menu-bar strip, and the control panel is anchored under the menu-bar
item. Floating surfaces (recording HUD, operation preview) sit directly on the desktop.

Theme is a `data-theme` attribute on `<html>`, driven by the URL or the system preference. The
review bar at the bottom of every screen provides Gallery / Prev / Next / theme.

`#/08-settings-updates?theme=light&languages=en,fr` previews the >1 localization state (the
conditional `choose-language` row appears); the default `languages=en` omits the row.

## Screens

The nine screens carry **136 registered controls** in total (01=35, 02=9, 03=17, 04=22, 05=16,
06=7, 07=8, 08=10, 09=12), with **312 copy keys** in the copy deck. The ordered source of truth is
[`src/screens/control-spec.json`](src/screens/control-spec.json); `src/screens/registry.ts`
binds each spec slug to its component and derives the `testIds` from it. [`../docs/ui/`](../docs/ui/)
is the generated Mac-app build contract over the same spec.

| # | Route | Screen | States shown | Origin |
|---|---|---|---|---|
| 01 | `01-panel-dashboard` | Menu-bar panel | computer apps on/off with route chevrons (`open-computer-apps`, `open-browser-bridge`); browser bridge not set up; **Use Safari MCP** toggle off/on with per-agent status (Claude Code, Codex, Gemini, Kimi Code); Safari automation status with Check status (`check-safari-automation`) and Set up (`open-safari-setup`) opening the Safari setup dialog (`safari-setup-dialog`): three steps (`safari-automation-steps`), Open Safari Settings (`open-safari-settings`), optional copy-only safaridriver command (`safari-driver-optional`, `copy-safaridriver-enable`), Close (`close-safari-setup`) / I've enabled it (`safari-setup-done`); four detected agents; agent-connections link (`open-agent-connections`); Restart-Safari dialog open/closed (Later / Check Again / Open Safari); permissions required only when a required permission is missing (`?permissions=granted` hides the section); local-only `security-line`; update check (`check-updates`) | evidence-backed structure |
| 02 | `02-computer-apps` | Computer apps | route root (`computer-apps`); desktop access on; warning; Accessibility granted / Screen Recording missing (`permission-screen-recording`) / Input Monitoring not required; Safari-automation note (needs no TCC permission — enable it in Safari Settings from the Dashboard); capability list; local-only `security-line`; update check (`check-updates`) | evidence-backed |
| 03 | `03-permissions-onboarding` | Permissions onboarding | **separate states**: first-run card alone, and a single guide panel docked 16 pt beside a System Settings frame (left/right, never below); card owns its permission rows and steps; guide owns the title bar, close (`guide-close`), `settings-accessibility-toggle`, step indicator Accessibility → Screen Recording → Done, phase hint, draggable app row below macOS 27.3 (`guide-app-drag`) or `+ → Choose App…` row on macOS 27.3+ (`guide-app-choose`), live status, and Finish & apply; default modern 27.4 copy (System & App Protection Override / Screen & System Audio Recording); preview `?variant=legacy` and `?phase=accessibility\|screen-recording-on\|done` | evidence-backed |
| 04 | `04-browser-bridge` | Browser bridge | Not installed / Verifying / Connected / Failed; browser picker; static install/verify/pin copy; display-only Safari setup card (five steps, Open Safari Settings, optional copy-only safaridriver command); advanced loopback copy; local-only `security-line`; update check (`check-updates`) | evidence-backed structure; presentation only (RD-10) |
| 05 | `05-agent-connections` | Agent connections | Detected / None; per-agent Copy setup buttons; copyable MCP stdio setup; Kimi Code config block; update check (`check-updates`) | evidence-backed structure |
| 06 | `06-recording-hud` | Recording HUD | floating pill with timer, Stop, Discard; discard confirmation; consent and limits; starting a session is host/MCP-only, so the HUD has no start control | evidence-backed |
| 07 | `07-operation-preview` | Operation preview | Waiting / Live / Unavailable; paused secondary preview (`preview-paused`); local-only caption | evidence-backed structure |
| 08 | `08-settings-updates` | Settings & updates | general settings (Anton mark fixed as identity; no menu-bar icon chooser); conditional language picker (`choose-language`, visible when >1 localization; route accepts `?languages=en,fr` preview hook); user-initiated update check; privacy status; provenance row (`provenance-row`); link to Security & privacy (`open-security`); no visible Proposal tag/note | Anton-CU design addition (`origin: proposal` metadata) |
| 09 | `09-security-local-only` | Security & privacy | local-only posture, permissions, browser-bridge authentication; no visible Proposal tag/note | Anton-CU design addition (`origin: proposal` metadata) |

Screens `08` and `09` are additions. The original UI has no established settings route or
security view; they exist because the design requires a visible local-only posture and a
user-initiated update story. Everything else follows the observed panel vocabulary.

Route 04's frozen title is `Browser bridge` (per the route registry). The route is
**presentation only** — layout, states, copy and test ids, with no install, download, status
poll, WebSocket or network call; the browser bridge itself is excluded (RD-10).

Below the Chrome/Edge picker, route 04 shows a separate display-only **Safari — Setup required**
card (`safari-support`, `safari-setup-steps`, `open-safari-settings`, `copy-safari-setup`,
`safari-driver-optional`, `copy-safaridriver-enable`). It is a pointer to Apple's Safari MCP server
(`safaridriver --mcp`, Safari 27+), not an Anton-CU install — it is not a third browser-install
tile and Anton-CU does not wrap, proxy, or bundle Apple's server. The card lists **five steps**:
turn on Settings ▸ Advanced ▸ Show features for web developers; turn on Settings ▸ Developer ▸
Allow remote automation and external agents; point the MCP client at `/usr/bin/safaridriver --mcp`;
quit Safari fully (Cmd+Q) and reopen it once after enabling; and, optionally, if the checkbox
doesn't stick, run `/usr/bin/safaridriver --enable` in Terminal (it asks for your administrator
password). The fifth step is optional and copy-only — Anton-CU never opens Terminal or runs it for
you. Safari automation setup is manual: the Dashboard's Set up dialog (`open-safari-setup`,
`safari-setup-dialog`) lists the same steps with Open Safari Settings and the optional command, and
the Restart-Safari dialog on route 01 carries the relaunch instruction.

## Test ids

Every control carries a `data-testid`. The set is defined in `src/screens/control-spec.json` —
136 controls across the nine screens — and `src/screens/registry.ts` derives each screen's
`testIds` from it. The ids mirror the frozen `Action` / widget names for the Mac-app port
(`anton-cu.<screen>.<testid>`), so a mockup assertion maps to a real control later.

Highlights:

- Panel: `panel-dashboard`, `open-settings`, `panel-back`
- Panel route entries: `open-computer-apps`, `open-browser-bridge`, `open-agent-connections`
- Panel rows: `check-updates`, `security-line`
- Computer apps: `computer-apps`, `toggle-desktop-access`, `permission-accessibility`,
  `permission-screen-recording`, `open-screen-recording-settings`
- Onboarding: `onboarding-card`, `onboarding-guide`, `onboarding-permission-accessibility`,
  `onboarding-permission-screen-recording`,
  `settings-accessibility-toggle`, `permissions-turned-on`, `permissions-finish`, `guide-close`,
  `guide-step-accessibility`, `guide-step-screen-recording`, `guide-step-done`, `guide-hint`,
  `guide-app-drag`, `guide-app-choose`, `guide-status`, `permissions-apply`
- Browser bridge: `install-extension`, `bridge-state-connected`, `pin-extension`,
  `safari-support`, `safari-setup-steps`, `open-safari-settings`, `copy-safari-setup`,
  `safari-driver-optional`, `copy-safaridriver-enable`, `local-service-address`, `security-line`,
  `check-updates`
- Agents: `toggle-agent-claude`, `toggle-agent-kimi`, `copy-mcp-command`, `copy-mcp-json`,
  `check-updates`
- Safari setup: `toggle-safari-mcp`, `safari-automation-status`, `check-safari-automation`,
  `open-safari-setup`, `safari-setup-dialog`, `safari-automation-steps`, `open-safari-settings`,
  `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`, `safari-setup-done`,
  `restart-safari-dialog`, `check-safari-restart`
- Recording: `recording-hud`, `stop-recording`, `confirm-discard` (start is host/MCP-only;
  `chrome.recording-start` is not a panel control)
- Preview: `preview-window`, `preview-retry`, `preview-paused`
- Settings: `settings-check-updates`, `privacy-telemetry`, `provenance-row`, `open-security`,
  `choose-language` (visible when >1 localization)
- Security: `security-row-telemetry`, `security-row-loopback`, `bridge-token`

## Evidence and gaps

Grounded in the reverse-engineering record:

- the panel-as-menu model, route stack with back navigation, and per-route height;
- the dashboard rows (Computer apps, Browser bridge), agent connection section, permission
  status row, version footer, and settings gear;
- onboarding phases, the two TCC permission rows, drag-the-app, System Settings docking, and
  Finish & apply;
- browser-bridge states, verification against both the local service and the browser profile,
  enable/pin, and the advanced local address;
- the recording HUD (timer, Stop, Discard, drag handle, 30-minute limit);
- the operation preview (floating, top-right stack, waiting/live/unavailable retry states);
- the design-token vocabulary (background, glass surface, labels, separators, fills, primary,
  positive, danger, radii, spacing).

Design decisions (not reconstructed facts):

- exact window sizes, palette values, type scale, corner radii;
- the full settings route and the security screen (Anton-CU design additions);
- the first-run sequence and whether onboarding opens automatically;
- the menu-bar dropdown contents — the original evidence indicates there is no separate menu;
  clicking the status item opens the panel;
- the final update UX wording and release-asset naming.

Screens `08` and `09` keep `origin: proposal` in the registry as provenance metadata; they render
no visible Proposal tag or policy line. The Anton mark is the single identity in the menu bar,
panel header, guide app row, and app-icon slot.

## Layout

```
mockups/
  index.html
  package.json
  package-lock.json
  tsconfig.json
  vite.config.ts
  screenshots/            NN-slug-light.png, NN-slug-dark.png
  src/
    main.tsx
    App.tsx               hash routing, gallery, review bar
    tokens.css            light/dark design tokens
    styles.css            base, panel, controls, HUD, preview, gallery
    components/
      icons.tsx           inline SVG icon set
      ui.tsx              Panel, Row, Switch, Badge, Button, StatusRow, ...
    screens/
      control-spec.json   ordered screens + controls — single source of truth
      registry.ts         binds spec slugs to components; derives testIds from the spec
      01-panel-dashboard.tsx … 09-security-local-only.tsx
```

## Rules

- No **Kimi product** branding, copy, logos, or assets: the product in these screens is Anton-CU.
  Third-party agent names (Claude Code, Codex, Gemini, Kimi Code) are permitted as detected-agent
  labels — initials only, no logos, no assets.
- No external assets, fonts, scripts, or CDNs; icons are inline SVG.
- No telemetry, analytics, cloud, or remote-service affordance is shown as a feature.
- Local-only claims must stay truthful to the design: loopback only, no remote clients, recording
  opt-in, updates user-initiated, and the browser bridge excluded (RD-10).
