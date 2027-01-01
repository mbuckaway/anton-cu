# RE6 — Menu-bar app and onboarding — task sheet

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the `PR-15`-era "four routes overflow" claim (01 84 px, 04 25 px, 05 243 px, 09 4 px) and the earlier 08 560×714 / 09 560×695 figures are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **2026-12-31 zero-FDA update (supersession note).** Owner approved the mockup changes and the
> zero-Full-Disk-Access Safari setup revision landed in the uncommitted working tree on
> `topic/permission-guide` (not merged, not released). What changed relative to the historical
> acceptance criteria below: Full Disk Access is removed from the product — no FDA probe, no
> `needs_fda`, no `full_disk_access` field; `cu-macos::webdriver` (plist read/backup/write) deleted;
> `mcp.safari.enable` removed (frozen admin ops **16 = 11 + 5**: `mcp.safari.get`/`set`/`check`);
> `webdriver_plist_denied` and `safari_restart_required` removed; `mcp.safari.check` is FDA-free
> (explicit free loopback port, `GET /status`, `POST /session`; stderr not-configured/`--enable`/
> auth or `Allow remote automation` gate → disabled, session id → enabled, timeout/other → unknown;
> never reads the plist). Safari automation is user-enabled in Safari Settings ▸ Advanced ▸ Show
> features for web developers + Developer ▸ Allow remote automation and external agents,
> quit/reopen Safari; optional copy-only `/usr/bin/safaridriver --enable` pasted by the user in
> Terminal (Anton-CU never opens Terminal, never runs `--enable`, no `sudo`/credentials). Dashboard
> gets `safari-setup-dialog` via `open-safari-setup`/toggle with `safari-automation-steps`,
> `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`,
> `safari-setup-done` → Restart Safari dialog; Browser bridge Safari card adds `open-safari-settings`,
> `safari-driver-optional`, `copy-safaridriver-enable` and 5 steps; screens 02/03/09 have no FDA
> row/control/note (`computer-apps.note.safari-automation` replaces the FDA note,
> `onboarding.note.permissions` drops FDA, `panel.restart-safari-dialog.body` updated). Registry:
> **9 screens, 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319
> copy keys**; measurements 02 560×683, 03 card 430×293 / guide 430×366, 04 scroll 701, 09 560×695
> fits. `RD-16` and `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place; `PR-16`/`RT161`
> closed as superseded; `RT162` remains the one open owner-run Safari Settings checkbox
> verification; earlier UI review findings (guide docking side, duplicate dialogs, Accessibility
> copy, 27.4 Settings pane naming) remain open. Verification: workspace tests pass; ShellKit 359
> tests / 57 suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137
> controls + copy keys OK; `measure-mockups --check` 22 measurements match. **Rows below that
> require Full Disk Access, `needs_fda`, `full_disk_access`, `mcp.safari.enable`,
> `webdriver_plist_denied` or the FDA controls are superseded/closed — do NOT implement them.** See
> `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA round).

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE6` — Menu-bar app and onboarding | 6 | `M6` | L (19 tasks, `RT59`–`RT68`, `RT107`–`RT115`) | `tech-lead-ui` (epic owner); writers `tdd-swift-writer` (the Swift shell writer) and `tdd-rust-writer` (the agent MCP configuration adapters) | DONE — merged via PR #25 (squash 9649e73; branch deleted) | `main` (branch deleted) | `docs/PROJECTPLAN.md` §2.1–§2.2, §3 Phase 6, §4 RE6 (`RT59`–`RT68`, `RT107`–`RT115`), §5.1–§5.2, §5.6–§5.7, §6, §7.3–§7.4; `docs/PARITY.md` §9 + Gate summary + Divergences + Unverified register; `docs/ARCHITECTURE.md` RD-1, RD-3, RD-4A, RD-10, RD-11, RD-15, RD-16, RD-20, RD-21, RD-22, §4.3, §6 Flow 5–6; `docs/DESIGN.md` Q7, Q11, Q12, Q15, §3.4, §4.2, §6.4–§6.6, §8.1–§8.3; `docs/UI-CONTRACT.md`; `mockups/README.md`; `docs/CI-AND-RELEASE.md` §3.1, §4.1–§4.5, §11 (O-5, O-10, O-12); `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.4–§4.5, §13; `docs/runbooks/permissions-and-tcc.md` (§1a, §4 G-11), `docs/runbooks/safari-automation.md`; `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md` |

---

## 1 Objective & outcome

**Outcome.** A user operates Anton-CU from the menu bar. One `LSUIElement` accessory shows one status
item; a click opens the control panel at Dashboard; the panel carries exactly the nine frozen routes
with Back, remembered destinations, frozen titles and frozen test ids, plus the floating onboarding
card with its OS-aware permission guide variant (legacy Accessibility pane below macOS 27.3; `+` →
**Choose App** under Privacy and Security → System and App Protection Override on macOS 27.3 and
later; never Bypass System Protections) and the operation preview; the browser route is presentation
only. A Swift snapshot suite pins every route's identifiers, and the ~3,000-line Swift budget is a
design goal tracked in review (not a gate) that keeps the shell thin.

**What this epic owns (exact paths).**

| Path | Kind | Ownership |
|---|---|---|
| `apps/AntonCU/Package.swift` | Swift package manifest (created by RE1; edited only if this epic must add a test target) | `tdd-swift-writer` |
| `apps/AntonCU/Sources/AntonCU/App.swift` | app entry, accessory activation, `MenuBarExtra` | `tdd-swift-writer` |
| `apps/AntonCU/Sources/AntonCU/StatusItem.swift` | one status item, panel toggle, no dropdown | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/UDSClient.swift` | one actor: connect, correlate, bounded-backoff reconnect | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/` (`Presenter`, `PanelWindow`, `Navigation`, `DashboardView`, `ComputerAppsView`, `AgentsView`, `BrowserBridgeView`, `SettingsView`, `SecurityView`) and `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift` | panel, route stack, nine route views | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Onboarding/OnboardingCard.swift` | floating permission card and guide | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewWindow.swift` | floating operation preview | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/` | route snapshots, a11y assertions, registry drift, static scans | `tdd-swift-writer` |
| `docs/ui-control-registry.json` | generated control registry (never hand-edited) | generated by `node scripts/gen-ui-registry.mjs --write` |
| `fixtures/kimicu-0.7.10/ui/panel-navigation.json` | per-route width/height and route-case fixture (`U-46`) | `tdd-swift-writer`; manifest entry by the epic owner |

**Path convention.** `docs/ARCHITECTURE.md` §4.1 fixes the Swift component names (`App`,
`StatusItem`, `Panel`, `Routes`, `Onboarding`, `HUD`, `Preview`, `UDSClient`); SwiftPM fixes
`Sources/` and `Tests/`. The file names above are this epic's target layout. If RE1's `Package.swift`
names the executable target differently, keep the component file names and change only the directory
prefix in the PR — never the component names.

**Non-goals.**

- No live recording HUD behaviour: the HUD's Stop/Discard semantics and its binding to
  `recording.status` are `RT85` (RE8, `R-87`, `rec15_hud_controls`). This epic lands the HUD route
  identity and its snapshot only (the split is stated in §3 `RT68` and §4).
- No launch agent, no TCC runtime, no mode-correct state, no install lifecycle — `RT69`–`RT74` (RE7).
- No update engine, no fencing, no packaging, no signing — `RT87`–`RT95` (RE9).
- No Rust changes outside the `RT107`–`RT115` modules named in the scope guard below; no
  `.github/workflows/` change; no `deny.toml`, coverage-floor or exclusion change
  (`docs/CI-AND-RELEASE.md` §4.4).
- No browser-bridge functionality: no extension, installer, relay, WebSocket, poll or network call
  (RD-10; `D-09`).
- No mockup visual redesign and no control-spec change: the route-entry controls
  `open-computer-apps`, `open-browser-bridge`, `open-agent-connections` and `open-security` are already
  registered, so no additive id is minted here (`docs/UI-CONTRACT.md` §7).
- No pixel goldens and no third-party snapshot library (see §4).

**Addendum.** `RT107`–`RT115` are appended after `RT68` for the `Use Safari MCP` agent-configuration
writer, the added Kimi Code signal, and the Safari automation write and probe (`RD-15`, `RD-16`,
`RFR-13`, `R-120`, `R-121`); the original ten tasks `RT59`–`RT68` are unchanged and no existing id was
renumbered. Detection itself is ported from the source, not appended as a new mechanism.

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

The ten documents below are the frozen UI build contract (`docs/PROJECTPLAN.md` §2.3). RE6 is the UI
implementation epic and cites all ten. RE11 (`RT117`, `RT119`–`RT121`) keeps this block true; RE11 verifies
every epic's references by review, and there is no automated docs gate (removed 2026-12-21).

| Document | What it governs |
|---|---|
| `docs/ui/README.md` | the index and authority order, document map, naming rules and non-negotiable security posture |
| `docs/ui/UI-INVENTORY.md` | every control's id, role, states, visibility and copy key; generated from the control spec and never hand-edited |
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores, and what it must never write; the additive `permissions.guide` result variant (pane and copy variant) bound to the shell guide surface, while the shell decides no permission |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints and announcements; §3.3 and §10 OS-aware guide routing and the toggle opening the service-returned pane |
| `docs/ui/UI-DESIGN-SYSTEM.md` | colour, typography, spacing, radii, materials, the icon map and motion |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with its stable key, context and plural rules; the OS-variant onboarding copy and accessibility labels (below macOS 27.3 legacy Accessibility pane; macOS 27.3 and later `+` → Choose App per-app scoping; never Bypass System Protections) |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height and scroll policy |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting, and extensible localisation (English ships; the language picker appears when more than one localization is present) |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed gaps, their decisions and the residual open items; the §4 macOS 27.3 permission-flow follow-up closed by RD-21/RD-22 with the control ids unchanged (121 after RE12 `RT164`, 2026-12-28) |
| `docs/ui/UI-PLATFORM-SEAM.md` | the portable-versus-macOS-only seam row by row |

True before the first task starts:

1. **Phase 5 Exit passed** (`docs/PROJECTPLAN.md` §3 Phase 5): `uds01`–`uds33` and `mcp01`–`mcp07`
   are green; the admin tier from `RT53` is reachable from the app identity, including
   `status.get`, `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`,
   `desktop_access.set`, `preview.get`, `update.check` (`docs/ARCHITECTURE.md` §4.2). The
   `permissions.guide` result carries the OS-aware guide variant and pane (RD-21); the shell renders
   it and decides no permission. The shell needs every one of these ops; a missing op is an upstream
   defect, not a shell workaround.
2. **`apps/AntonCU` exists from RE1** and builds for `arm64-apple-macos14.0`; the `swift` job in
   `.github/workflows/ci.yml` is green on `main`. Step 9 is the Swift build/test/format/lint; the
   ~3,000-line budget is a design goal tracked in review, not a CI gate; app assembly/signing runs only in release.yml build-sign (RE9); the merge gate
   does not call release-macos.sh (`docs/CI-AND-RELEASE.md` §3.1, §4.1). RE6 does not author that
   script (it is `RT87`, RE9); it must not break it.
3. **Spike 02 passed** (`docs/spikes/02-ui-shell-boundary.md`): `MenuBarExtra` (`menuBarExtraStyle
   (.window)`), the `Settings` scene and the `@main App` shape type-check at macOS 14.0 on Swift 6.4.2.
4. **The UI registry is frozen and in sync**: `mockups/src/screens/control-spec.json` is the source of
   truth; `docs/ui-control-registry.json` is generated (`version: 2` — the schema-2 contract — nine
   screens; 120 at this epic's revision, 121 after RE12 `RT164` adds `panel-dashboard.quit`, 2026-12-28)
   and `node scripts/gen-ui-registry.mjs --check` exits 0.
5. **The oracle pin holds**: `docs/PARITY.md` revision `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`
   and the UI contract are the evidence set; no fixture from the source binary is claimed (the source
   has no test suite — `PARITY.md` Findings F-7).
6. **The ~3,000-line Swift budget is a design goal tracked in review (not a gate)** (production Swift
   sources only — `apps/AntonCU/Sources` + `apps/AntonCU/Packages/ShellKit/Sources`; tests excluded;
   RD-3/RD-26/O-10); no line-count command is asserted.

**Scope guards — this epic must not touch:**

- `crates/**` except the modules `RT107`–`RT115` land (`cu-core::agentconfig`, `cu-macos::agentconfig`,
  `cu-macos::safari_automation`, `cu-macos::webdriver`) and their tests; no other crate change, and the
  Swift shell still speaks the wire only (RD-3, `R-111`).
- `.github/workflows/**`, `deny.toml`, the coverage floor or its exclusion regex
  (`docs/CI-AND-RELEASE.md` §4.4).
- `mockups/src/screens/01-…09-*.tsx`, `mockups/src/components/ui.tsx`, `mockups/src/styles.css`
  (design references; the ids, not the pixels, are the contract — `docs/UI-CONTRACT.md` §1).
- `docs/ARCHITECTURE.md`, `docs/PARITY.md`, `docs/REQUIREMENTS.md` (no renumbering, no id edits).
- The recording HUD's behaviour (`RT85`), the TCC runtime (`RT71`), packaging (`RT87`).
- Any service-state write from Swift: the shell never writes the state directory (`R-90`, `R-94`).

## 3 Task breakdown

All ten shell tasks are Swift (`[PORT]`, one `[TEST]`) and trace to `RFR-11`; the seven appended agent
MCP configuration and Safari automation tasks (`RT107`–`RT115`) are Rust service work plus the four
dashboard controls, and trace to `RFR-13`. Each task commits its named failing test first in `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/`
(or `crates/*/tests/` for the Rust tasks), then makes it pass, then refactors, then runs the §7 gate.

### RT59 — Shell skeleton and navigation core [PORT]

**Build.** `App.swift` (`@main`, accessory activation, `MenuBarExtra` with
`.menuBarExtraStyle(.window)` — the shape proven in `docs/spikes/02-ui-shell-boundary.md`),
`StatusItem.swift` (one item, click toggles the panel, **no `NSMenu`**), `Panel/Presenter.swift`,
`Panel/PanelWindow.swift` (self-sizing `NSPanel`, non-activating, anchored under the status item),
`Panel/Navigation.swift` (route stack, Back, remembered destination), `UDSClient.swift` (one actor:
lazy connect, request correlation by `id`, reconnect with bounded backoff, no poll while hidden).
No route holds business state; no tool logic; no state-directory write.

**Dev-steps.**

- **Red:** `PresenterTests` (`ui10_presenter_and_status_item`): one status item, no menu, a click
  toggles the panel, the panel opens at Dashboard, the remembered destination is restored after the
  guide returns; `UDSClientTests`: fake service drives status, a dropped connection reconnects with
  bounded backoff and never polls while the panel is hidden. The route-height half of `ui11` is
  `RT60`'s test, because `RT60` commits the fixture it reads.
- **Green:** the minimal presenter, window, stack and client that satisfy those tests.
- **Refactor:** one navigation type, one presenter, one client actor; no duplication between routes.
- **Validate:** `swift test --package-path apps/AntonCU`, `swiftformat --lint apps/AntonCU`,
  `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU`, then the §7 gate.

**Acceptance.**

1. A click toggles the panel and there is no dropdown menu (no `NSMenu` attached to the status item);
   the app asserts accessory activation at runtime (`.accessory`, no Dock icon), and the bundle-level
   `LSUIElement` key is `RT87`'s assembly assert, not a shell edit.
2. A fake service drives the rendered status; the view never owns service truth.
3. Reconnect uses bounded backoff; there is no request while the panel is hidden.
4. The shell has no tool logic and no service-state write.
5. The ~3,000-line Swift budget is a design goal tracked in review (not a gate; production Swift sources — app `Sources` + `Packages/ShellKit/Sources`; tests excluded; RD-3/RD-26/O-10).
6. `chrome.*` ids are host-owned and never registered per route; `chrome.toggle-theme` never exists in
   the shell (`G-12`, `docs/ui/UI-GAP-REGISTER.md`).

**RFR-trace.** `RFR-11` — `ui10_presenter_and_status_item`; requirements `R-80`, `R-82`, `R-90`,
`R-93`; the stack/Back/remembered-destination behaviour it lands is proved by
`ui11_route_stack_heights` in `RT60`, which owns the `U-46` fixture (see §12 RE6-O1).

**Agent.** `tdd-swift-writer`.

### RT60 — Route registry and frozen identity [PORT]

**Build.** `Panel/Route.swift`: the nine route cases named by the frozen slugs (`01-panel-dashboard`
… `09-security-local-only`), the nine titles from `mockups/src/screens/control-spec.json`, the per-route
width/height read from `fixtures/kimicu-0.7.10/ui/panel-navigation.json`, and the accessibility helper
`anton-cu.<screen>.<testid>` (`docs/UI-CONTRACT.md` §2). Commit the fixture. Regenerate
`docs/ui-control-registry.json` with `node scripts/gen-ui-registry.mjs --write` if it has drifted;
**never hand-edit it**; the tests read it as the a11y oracle.

Note: the spec carries slugs, titles and test ids; it carries no height field (`control-spec.json`).
The heights and the route-case names are the `U-46` fixture's content, resolved per §12 RE6-O1 — not a
value recalled from memory.

**Dev-steps.**

- **Red:** `RouteRegistryTests`: nine cases in registry order; titles equal the registry; route `04` is
  **"Browser bridge"** (`F-1`); every control's a11y identifier equals `anton-cu.<id>` from
  `docs/ui-control-registry.json`; the case names, widths and heights equal the fixture.
- **Green:** the enum, the title table, the height table and the helper.
- **Refactor:** the a11y helper is the only place the `anton-cu.` prefix is spelled.
- **Validate:** `node scripts/gen-ui-registry.mjs --check`, then the §7 gate.

**Acceptance.**

1. Every frozen test id across the nine routes (120 at this epic's revision; 121 after RE12 `RT164`, 2026-12-28) exists as an accessibility identifier.
2. The nine titles match the registry; route `04` is **"Browser bridge"** (`F-1`).
3. The registry is generated, never hand-edited (`node scripts/gen-ui-registry.mjs --check` exits 0).
4. `ui01`–`ui11` route identity tests pass (identity half: slug, title, a11y prefix).
5. The `U-46` fixture records the case names and per-route heights, and `ui11_route_stack_heights`
   reads them.

**RFR-trace.** `RFR-11` — `ui01`–`ui11` (identity assertions), `ui11_route_stack_heights`;
requirements `R-80`, `R-81`, `R-87`, `R-92`; closes `U-46` with the fixture.

**Agent.** `tdd-swift-writer`.

### RT61 — Dashboard route [PORT]

**Build.** `Panel/DashboardView.swift` with exactly the registered controls of
`docs/UI-CONTRACT.md` §3 row 01 (`docs/ui/UI-INVENTORY.md` §01) — twenty-six at this epic's revision,
27 after RE12 `RT164` adds `quit` (2026-12-28): `panel-dashboard`, `security-line`, `toggle-computer-apps`,
`open-computer-apps`, `toggle-browser-connection`, `open-browser-bridge`, `toggle-safari-mcp`,
`safari-mcp-status`, `safari-automation-status`, `check-safari-automation`, `agent-claude`,
`toggle-agent-claude`, `agent-codex`, `toggle-agent-codex`, `agent-gemini`, `toggle-agent-gemini`,
`agent-kimi`, `toggle-agent-kimi`, `open-agent-connections`, `restart-safari-dialog`,
`dismiss-restart-safari`, `check-safari-restart`, `open-safari`, `grant-permissions`, `open-settings`,
`check-updates` (the two Safari MCP ids bind in
`RT111`, the two automation ids in `RT113`, the Kimi switch in `RT114`, and the four dialog ids in
`RT115`). Rows: Computer apps, Browser bridge, the `Use Safari MCP` toggle with its status line, the
independent `Safari automation` line, four detected agents, a permissions-required row, version/update
footer. `status.get` is requested on panel open and after an action.

**Dev-steps.**

- **Red:** `DashboardRouteTests` (`ui01_panel_dashboard`): twenty-six controls at this epic's revision (27 after RE12 `RT164`, 2026-12-28) with the frozen a11y ids; the
  security line reads "Local only — nothing leaves this Mac."; four agent rows render from the fake
  status; `status.get` is issued once on open and once after an action, and zero times while hidden.
- **Green:** the view and its view model, fed by `status.get` plus `mcp.safari.get` and the last `mcp.safari.check`; `status.get.update` is a hard-coded placeholder the shell never binds, and the update badge/state follows `update.check`.
- **Refactor:** row and switch components are shared with `RT62`/`RT64` by control id, not by copy.
- **Validate:** the §7 gate.

**Acceptance.**

1. `ui01_panel_dashboard` is green.
2. The security line renders the loopback/no-cloud posture with the frozen copy.
3. `status.get` is requested on open and after an action, never while hidden.
4. A service-disconnected status renders a typed "unavailable" state, not a crash or a stale count.

**RFR-trace.** `RFR-11` — `ui01_panel_dashboard`; requirement `R-83`.

**Agent.** `tdd-swift-writer`.

### RT62 — Computer apps route [PORT]

**Build (historical; amended 2026-12-31 zero-FDA revision: nine registered controls on route 02, no
Full Disk Access row/control/note).** `Panel/ComputerAppsView.swift` with the registered controls of
`UI-CONTRACT.md` §3 row 02,
the route root `computer-apps` first; the desktop-access toggle writes through `desktop_access.set` and
re-reads `status.get`; the Accessibility / Screen Recording / Input Monitoring rows
render service values; the Safari automation note (`computer-apps.note.safari-automation`) states
that Safari automation needs no TCC permission and no Full Disk Access; the capability list
renders the 14 capability keys from `hello`/`status.get`; the warning states that off blocks new
requests but lets an in-progress operation finish. `permission-screen-recording` and `security-line`
are registered on this route (`UI-CONTRACT.md` §3 row 02, §6). Superseded 2026-12-31: the Full Disk
Access row and its `?Privacy_AllFiles` button are removed.

**Dev-steps.**

- **Red:** `ComputerAppsRouteTests` (`ui02_computer_apps`): eleven controls; the warning copy; permission
  rows render granted/missing/advisory from the fake service; `ui12_desktop_access_toggle`: the toggle
  reflects service truth, a typed write error is rendered and the toggle reverts (no optimistic state).
- **Green:** the view, the toggle action, the error rendering.
- **Refactor:** the permission row is one component used by the dashboard and the security route.
- **Validate:** the §7 gate.

**Acceptance.**

1. `ui02_computer_apps` and `ui12_desktop_access_toggle` are green.
2. The toggle reflects the service truth and renders a typed write error.
3. The shell never decides a permission; every value is the service's.
4. No unregistered id is introduced.

**RFR-trace.** `RFR-11` — `ui02_computer_apps`, `ui12_desktop_access_toggle`; requirements `R-84`,
`R-73`, `R-94`; `D-21`/RD-14 semantics are the service's.

**Agent.** `tdd-swift-writer`.

### RT63 — Onboarding route [PORT]

**Build.** `Onboarding/OnboardingCard.swift`: the floating card (not a route entry), the OS-aware
System Settings guide, the drag-the-app hint, the two-step "I've turned it on" → "Finish & apply", the
Screen-Recording relaunch hint, and the return to the route that raised it. The card calls
`permissions.guide` / `permissions.ensure` and **renders** the service-returned guide variant and pane:
below macOS 27.3 the guide opens the legacy Accessibility pane
(`x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`); on macOS 27.3 and
later it opens Privacy and Security → System and App Protection Override and instructs `+` → **Choose
App** for the signed Anton-CU app (per-app scoping, RD-21/RD-22). The shell never instructs, requests
or requires Bypass System Protections and invents no pane URL or scope-probe API (`DESIGN.md` Q15).
It **renders** the service's 0.5 s/240 s waiter result and never runs a timer of its own. No TCC write,
no probe implemented in Swift, and the frozen control ids stay unchanged (121 after RE12 `RT164`, 2026-12-28; 130 after the permission guide, then **17 on route 03** in the 2026-12-31 zero-FDA revision, which also removes the guide-only Full Disk Access row and the `permissions.ensure{needs_fda}` probe; `onboarding.note.permissions` drops FDA, registry 137 controls / 319 keys).

**Dev-steps (Red → Green → Refactor → validate, tests first).**

- **Red:** author `OnboardingRouteTests` (`ui03_permissions_onboarding`) first and observe the named
  failure locally: nine controls; step 1 advances `idle → checked`; step 2 completes
  `checked → applied`; `close-onboarding` dismisses without changing permission state; the relaunch
  hint appears only for Screen Recording; the origin route is restored; the first-run auto-open fires only while `onboarding.completed` is false,
  (superseded 2026-12-31: the guide-only Full Disk Access row is removed; route 03 has 17 controls and no FDA note)
  dismissal writes the flag, and a second launch with the flag set does not open; the guide renders
  the service-returned variant — the legacy Accessibility pane below macOS 27.3 and the System and App
  Protection Override `+` → **Choose App** instruction on macOS 27.3 and later — and never contains
  Bypass System Protections wording. The guide-return test asserts the presenter's remembered
  destination. Do not commit red.
- **Green:** the card, the two-step state machine (view state only), the OS-aware guide variant
  rendering and the return; the shell renders the `permissions.guide` variant and reproduces no
  permission logic or scope probe.
- **Refactor:** the card takes a typed permission snapshot and a service-returned guide variant; it
  formats, it does not decide.
- **Validate:** `swift test --package-path apps/AntonCU`, `swiftformat --lint apps/AntonCU`,
  `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU`, then the §7 gate.

**Acceptance.**

1. Tests first (Red → Green → Refactor): `ui03_permissions_onboarding` is green;
   `ui13_permission_guidance` is listed in the PR with its RE7 half named (see §12 RE6-O2 — `RT71`
   owns the integration half); the frozen control ids are unchanged (121 after RE12 `RT164`, 2026-12-28) and no control id is minted.
2. The 0.5 s/240 s waiter is rendered, not reimplemented: no `Timer`, no sleep loop in Swift.
3. OS-aware onboarding guide and copy per RD-21/RD-22: the guide variant and pane come from the
   service via `permissions.guide` and the shell renders them; below macOS 27.3 the guide opens the
   legacy Accessibility pane, on macOS 27.3 and later it opens Privacy and Security → System and App
   Protection Override and instructs `+` → **Choose App** for the signed Anton-CU app (per-app
   scoping); the shell and copy never instruct, request or require Bypass System Protections.
4. The guide returns to its origin route; a missing permission is named in the card and does not
   crash the app.
5. `G-13`: the card auto-opens once per install when a required permission is missing, the flag is
   `onboarding.completed` in `UserDefaults`, dismissal writes the flag, and a second launch does not
   open the card.

**RFR-trace.** `RFR-11` — `ui03_permissions_onboarding`, `ui13_permission_guidance` (co-owned with
`RT71`); requirements `R-70`, `R-72` (amended by RD-21/RD-22), `R-82`; decisions `RD-21`, `RD-22`,
`DESIGN.md` Q15.

**Agent.** `tdd-swift-writer`.

### RT64 — Agent connections route [PORT]

**Build.** `Panel/AgentsView.swift` with the 16 registered controls of `UI-CONTRACT.md` §3 row 05;
Detected/None only (no detecting/failed states); four per-agent rows (Claude Code, Codex, Gemini, Kimi
Code); per-agent switches are copy-only (Q12, amended by RD-15) and reveal the MCP setup block, the
Kimi Code config block and the restart hint, with the footer update row (`check-updates`) last;
the copyable block is the shipped front-end invocation
(`<bundle>/Contents/MacOS/anton-cu mcp`) derived from `Bundle.main.bundleURL`, never hardcoded; copy
success and clipboard-error states. The only writer of third-party agent config is the Dashboard's
`Use Safari MCP` toggle through the `mcp.safari.get`/`mcp.safari.set` admin ops
(`RT107`–`RT115`); this view never writes a config file.

**Dev-steps.**

- **Red:** `AgentConnectionsRouteTests` (`ui05_agent_connections`): 16 controls; Detected/None; the
  copy command equals `<bundle>/Contents/MacOS/anton-cu mcp`; the JSON block contains `["mcp"]` as the
  argument (see §12 RE6-O5); the Kimi block shows `mcpServers["safari-mcp"]` with no `type`/`transport`
  and names `~/.kimi-code/mcp.json`; a clipboard failure renders the error state; the switch writes
  nothing.
- **Green:** the rows, the copy actions and the states.
- **Refactor:** one copy control shared by both copy buttons.
- **Validate:** the §7 gate.

**Acceptance.**

1. `ui05_agent_connections` is green.
2. The copied block matches the shipped front-end invocation.
3. The connect switch is copy-only (Q12, amended by RD-15) and never edits third-party config; the
   only writer is the Dashboard `Use Safari MCP` toggle through `mcp.safari.set` (`RT107`–`RT115`).
4. A static assertion proves no `FileManager` write and no third-party config path in this view.

**RFR-trace.** `RFR-11` — `ui05_agent_connections`; requirements `R-74`, `R-86`; Q12.

**Agent.** `tdd-swift-writer`.

### RT65 — Browser bridge route, presentation only [PORT]

**Build.** `Panel/BrowserBridgeView.swift` with the 19 registered controls of `UI-CONTRACT.md` §3 row 04;
the four states (Not installed / Verifying / Connected / Failed), the Chrome/Edge picker, the advanced
section, the loopback/authenticated `security-line` and the footer `check-updates` row. Every control that would install, verify, connect, pin,
retry or pick is disabled/display-only. **Superseded 2026-12-28 (RE12 `RT166`; owner decision
2026-12-27):** the route always renders `not-installed`, reads no bridge status file, and never polls
(§12 RE6-O4, fallback (a)); the earlier "local file if one exists" wording is history and is not a
permitted read.

The Safari setup card (`safari-support`, `safari-setup-steps`, `copy-safari-setup`) is display-only
and informational: it points at Apple's `safaridriver --mcp` (Safari 27+) and installs nothing. Its
four steps are: turn on Settings ▸ Advanced ▸ Show features for web developers; turn on Settings ▸
Developer ▸ Allow remote automation and external agents; point the MCP client at
`/usr/bin/safaridriver --mcp`; quit Safari fully (Cmd+Q) and reopen it once after enabling. The
step count does not change the control count (19 tasks; 120 at this epic's revision, 121 after RE12 `RT164`, 2026-12-28), and route 04 still owns 19 ids.
Anton-CU now performs the write itself (RD-16), so the card reads as the pane the value belongs to
rather than an instruction to edit it by hand. Anton-CU does not wrap, proxy,
or bundle Apple's Safari MCP server; only the copy control touches the clipboard.

**Dev-steps.**

- **Red:** `BrowserBridgeRouteTests` (`ui04_browser_bridge_presentation_only`): 19 controls; the four
  states render; every action control is disabled; the route performs no install, poll, WebSocket or
  network call; the status resolver always returns `not-installed` and reads no file (fallback (a)).
- **Green:** the view and the resolver.
- **Refactor:** one state view with a frozen id per state.
- **Validate:** the §7 gate (including the static scan).

**Acceptance.**

1. `ui04_browser_bridge_presentation_only` is green.
2. A static test proves no install, poll, WebSocket or network call in the shell.
3. The route reads no bridge status file and always renders `not-installed` (fallback (a); superseded 2026-12-28 by RE12 `RT166`).
4. No new id beyond the registered route-04 controls (the three additive Safari ids `safari-support`,
   `safari-setup-steps`, `copy-safari-setup` among them), and no new state name.

**RFR-trace.** `RFR-11` — `ui04_browser_bridge_presentation_only` (`fixed`, `D-09`/RD-10);
requirement `R-85`; Q11.

**Agent.** `tdd-swift-writer`.

### RT66 — Proposal routes [PORT]

**Build.** `Panel/SettingsView.swift` and `Panel/SecurityView.swift` with the eleven and thirteen
registered controls of `UI-CONTRACT.md` §3 rows 08 and 09 (reconciled 2027-01-01: route 08 has **ten** controls — the `choose-menu-bar-icon` chooser and its five copy keys are removed, and `menu_bar_icon` stays in the `settings.get`/`settings.set` contract but is ignored by the shell — and route 09 has **twelve**, with no FDA row, no Proposal block and no visible policy line; the registry is 9 screens / 136 controls / 312 copy keys). Settings: launch at login and menu-bar icon via
`settings.get`/`settings.set` (never a direct write), the conditional language picker
(`choose-language`, shown only when more than one localization is present and persisted shell-locally
through `host:set-language`), user-initiated update check, the six update states (checking / available /
verifying / applying / failed / up to date), About, the three privacy rows, the provenance row
(`provenance-row`) and the `open-security` entry control. Security: read-only
posture rows, the four permission rows (including `permission-screen-recording` and
`permission-full-disk-access`), bridge posture rows; no control
mutates state.

**Dev-steps.**

- **Red:** `SettingsRouteTests` (`ui08_settings_updates`): eleven controls; six update states render
  from injected state; `settings.set` is the only write path; the menu-bar icon value is validated
  against the shell's allow-list and an unknown value falls back to the default with a reported state;
  `choose-language` is hidden with English only and appears when more than one localization is present.
  `SecurityRouteTests` (`ui09_security_local_only`): thirteen controls; every row is read-only; no live
  network value is rendered.
- **Green:** both views and their view models.
- **Refactor:** the privacy row and permission row are shared components.
- **Validate:** the §7 gate.

**Acceptance.**

1. `ui08_settings_updates` and `ui09_security_local_only` are green.
2. The six update states render.
3. The security screen is read-only and cites no live network state.
4. Route `09` is reachable through the registered `open-security` control on `08` (§12 RE6-O3).
5. The language picker (`choose-language`) is visible only when more than one localization is
   present, hidden with English only, and persists the choice shell-locally through
   `host:set-language`.

**RFR-trace.** `RFR-11` — `ui08_settings_updates`, `ui09_security_local_only`; requirement `R-89`.

**Agent.** `tdd-swift-writer`.

### RT67 — Operation preview route [PORT]

**Build.** `Preview/PreviewWindow.swift`: floating, top-right stack, draggable, capped; waiting / live /
unavailable; the paused secondary preview; retry; the local-only caption. Frames come from the
`preview.get` admin op and are held in view memory only; a missing frame renders `unavailable`, never a
stale image. `preview-retry-paused` and its container `preview-paused` are registered for the paused
surface (`UI-CONTRACT.md` §5.4); the shell uses `preview-paused` and does not alias the live preview.

**Dev-steps.**

- **Red:** `PreviewRouteTests` (`ui07_operation_preview`): eight controls; the three states; a nil
  frame renders `unavailable`; retry issues exactly one `preview.get` request and does not poll; the
  image is dropped when the preview closes.
- **Green:** the window, the state machine and the retry.
- **Refactor:** one state view with a frozen id per state.
- **Validate:** the §7 gate.

**Acceptance.**

1. `ui07_operation_preview` is green.
2. A missing frame renders `unavailable`, not a stale image.
3. Retry issues one request and does not poll.
4. The preview never becomes the panel's route entry (it is a floating surface).

**RFR-trace.** `RFR-11` — `ui07_operation_preview`; requirements `R-88`, `R-46`.

**Agent.** `tdd-swift-writer`.

### RT68 — Shell snapshot suite and contract gates [TEST]

**Build.** `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/RouteSnapshotTests.swift`: one snapshot per route (nine),
the accessibility-id assertions, the UI-registry drift check, the three UI doc gates
(`node scripts/gen-ui-registry.mjs --check`,
`bash scripts/capture-mockups.sh` — 18 screenshots, 9 screens × light and dark, zero console errors —
and `node scripts/measure-mockups.mjs --check`), the static shell scan
and the motion scan (no numeric animation duration outside the `Motion` tokens of
`docs/ui/UI-DESIGN-SYSTEM.md` §6; every transition gated on `accessibilityReduceMotion`). Snapshot
policy (§4): a deterministic, colour-free structural snapshot — render the
route in an `NSHostingView` at the fixture width/height, force layout, walk the accessibility tree and
compare the rendered `identifier|role` structure lines byte-for-byte with
`apps/AntonCU/Packages/ShellKit/Tests/__Snapshots__/<slug>.txt` (roles from the independent
registry), while frames measured from the rendered rows are asserted at run time inside the frozen
route bounds and ordering (host-specific frame points are not byte-pinned across OS/Xcode versions;
`docs/DESIGN.md` §8.3). No pixels, no third-party library.

**Dev-steps.**

- **Red:** the nine snapshots fail before the views exist and are committed as goldens only from the
  reviewed view; the drift test reads `docs/ui-control-registry.json` (located from `#filePath`) and
  fails on any added, removed or renamed id, and fails when the Swift a11y constants and the JSON
  diverge; there is no line-budget test (the ~3,000-line Swift budget is a design goal tracked in
  review, not a gate; RD-3/RD-26/O-10); the static test
  fails on any token in the shell scan list; the three UI doc gates exit 0.
- **Green:** goldens committed for all nine routes, including `ui06_recording_hud_route` (the HUD
  surface's identity/layout half; `RT85` binds live state in RE8 and must not change an id).
- **Refactor:** one snapshot helper, one id walker, one source scanner.
- **Validate:** `swift test --package-path apps/AntonCU --filter RouteSnapshotTests`,
  `node scripts/gen-ui-registry.mjs --check`,
  `bash scripts/capture-mockups.sh` (18 screenshots, zero console errors) and
  `node scripts/measure-mockups.mjs --check`, then the §7 gate.

**Acceptance.**

1. Every route snapshot is green on the macOS runner (nine; `swift test` unfiltered still runs them).
2. A changed test id fails both the snapshot and the registry check, and the three UI doc gates
   (`gen-ui-registry --check`, `capture-mockups` — 18 screenshots, zero console errors —
   and `measure-mockups --check`) are green.
3. The ~3,000-line Swift budget is a design goal tracked in review (not a gate) over production Swift sources only (RD-3/RD-26/O-10).
4. A static check finds no tool or observation logic in Swift and forbids a numeric animation duration
   outside the `Motion` tokens (`docs/ui/UI-DESIGN-SYSTEM.md` §6); every transition is gated on
   `accessibilityReduceMotion` (§6.1).
5. A skipped or filtered-out test is a failure, not a pass.
6. `chrome.*` ids stay host-owned and are never registered per route; `chrome.toggle-theme` is never a
   screen control (`G-12`).

**RFR-trace.** `RFR-11` — the nine route snapshots (`ui01`–`ui09`, including
`ui06_recording_hud_route`), `ui11_route_stack_heights`, registry drift; requirements `R-91`, `R-92`.

**Agent.** `tdd-swift-writer`.

### RT107 — Agent registry, detection and ownership resolution [PORT]

**Build.** `cu-core::agentconfig` contract plus `cu-macos::agentconfig` host/CLI detection. Detection is
**ported**: the source already found Claude Code, Codex and Gemini and the panel already reported them
(`R-83`; `docs/source-inventory.md:484`). Keep those three signals and add Kimi Code as a fourth — host
path `$KIMI_CODE_HOME` from the service's environment else `~/.kimi-code`, signal `bin/kimi` or `kimi` on
`PATH`, with `/Applications/Kimi.app` explicitly not a signal. One resolver then returns, per detected
agent, the host path, the adapter kind and the ownership of an existing `safari-mcp` entry: `absent`,
`equivalent` or `conflict` (the ownership half is the RD-15 addition). Exposed through the
`mcp.safari.get` admin op.

**Dev-steps.**

- **Red:** `AgentConfigRegistryTests` (`agentconfig::detect_and_resolve`): a fake host tree detects all
  four agents; an absent host is skipped and creates no file; an entry with different `command`/`args`
  is `conflict`; an identical entry is `equivalent`; no prompt is issued.
- **Green:** the detection and classification.
- **Refactor:** one `AgentHost` value shared by the four adapters.
- **Validate:** the §7 gate.

**Acceptance.**

1. `agentconfig::detect_and_resolve` is red first and green.
2. An absent agent is skipped; no file or directory is created for it.
3. A user entry that differs is `conflict` and is never rewritten.
4. Detection reads only the documented CLI/file signals and never prompts.

**RFR-trace.** `RFR-13`; requirement `R-116`; `RD-15`.

**Agent.** `tdd-rust-writer`.

### RT108 — Claude Code adapter [PORT]

**Build.** `cu-core::agentconfig::claude`: detect with `claude mcp get safari-mcp`; write with
`claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`; disable with `get` → compare
`command`/`args` → `claude mcp remove --scope user safari-mcp`.

**Dev-steps.**

- **Red:** `AgentConfigClaudeTests` (`agentconfig::claude_code`): a fake CLI records `add`; `get`
  reports the entry; remove runs only when the entry matches what Anton-CU wrote; a missing CLI reports
  an error and leaves the agent copy-only; a differing entry is a conflict with a diff.
- **Green:** the adapter.
- **Refactor:** one CLI runner shared by detect/write/remove.
- **Validate:** the §7 gate.

**Acceptance.**

1. `agentconfig::claude_code` is red first and green.
2. The write is exactly `claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`.
3. Remove runs only when `get` matches what Anton-CU wrote.
4. A missing CLI reports and falls back to copy-only.

**RFR-trace.** `RFR-13`; requirements `R-117`, `R-118`; `RD-15`.

**Agent.** `tdd-rust-writer`.

### RT109 — Codex adapter [PORT]

**Build.** `cu-core::agentconfig::codex` with `toml_edit`: read and write `~/.codex/config.toml`,
creating `[mcp_servers.safari-mcp]` with `command = "/usr/bin/safaridriver"` and `args = ["--mcp"]`;
`enabled = false` is the soft off.

**Dev-steps.**

- **Red:** `AgentConfigCodexTests` (`agentconfig::codex`): unrelated tables, keys and comments survive;
  soft off sets `enabled = false` without deleting the table; the table is removed only when it matches
  what Anton-CU wrote; a differing entry is a conflict.
- **Green:** the adapter.
- **Refactor:** one TOML load/save helper with the backup and read-back steps.
- **Validate:** the §7 gate.

**Acceptance.**

1. `agentconfig::codex` is red first and green.
2. Unrelated TOML content and comments are preserved.
3. `enabled = false` is a soft off; the table is removed only when it is ours.
4. A conflict is refused with a diff.

**RFR-trace.** `RFR-13`; requirements `R-117`, `R-118`; `RD-15`.

**Agent.** `tdd-rust-writer`.

### RT110 — Gemini adapter [PORT]

**Build.** `cu-core::agentconfig::gemini`: a comment-preserving JSONC reader/writer for
`~/.gemini/settings.json`; set `mcpServers["safari-mcp"] = { command, args }` with **no** `type` field.

**Dev-steps.**

- **Red:** `AgentConfigGeminiTests` (`agentconfig::gemini`): comments and unrelated keys survive; the
  emitted object has `command`/`args` and no `type`; an untrusted folder (symlink, foreign owner,
  group/world-writable) is refused with no partial write.
- **Green:** the adapter.
- **Refactor:** one JSONC round-trip helper.
- **Validate:** the §7 gate.

**Acceptance.**

1. `agentconfig::gemini` is red first and green.
2. Comments and unrelated keys are preserved; no `type` key is emitted.
3. An untrusted `~/.gemini` is refused with no partial write.
4. Removal is limited to an entry that matches what Anton-CU wrote.

**RFR-trace.** `RFR-13`; requirements `R-117`, `R-118`; `RD-15`.

**Agent.** `tdd-rust-writer`.

### RT111 — Dashboard toggle, admin surface and status line [PORT]

**Build.** The Dashboard `toggle-safari-mcp` / `safari-mcp-status` controls (off by default), and the
`mcp.safari.get` / `mcp.safari.set` admin ops. On sends `enabled:true`; off removes only entries
Anton-CU wrote. The status line names the configured agents and the Safari enablement pane.

**Dev-steps.**

- **Red:** `SafariMcpToggleTests` (`mcp.safari.get`/`set` + the two `ui01` ids): the toggle is off by
  default; off writes nothing; on calls `set` once; a conflict renders the diff and refuses; the status
  names Settings ▸ Advanced ▸ Show features for web developers and Settings ▸ Developer ▸ Allow remote
  automation.
- **Green:** the ops and the Swift binding.
- **Refactor:** one status formatter shared by on/off.
- **Validate:** the §7 gate and the `ui01` snapshot.

**Acceptance.**

1. `mcp.safari.get` and `mcp.safari.set` are app-identity only; the shell never writes a config file.
2. The toggle is off by default and off writes nothing.
3. The status names both Safari pane labels and the configured agents.
4. The `ui01` snapshot is green for `toggle-safari-mcp` and `safari-mcp-status`.

**RFR-trace.** `RFR-13`; requirements `R-116`, `R-119`; `RD-15`; `RFR-11` for the two frozen ids.

**Agent.** `tdd-rust-writer` (ops/adapters); `tdd-swift-writer` for the two dashboard controls.

### RT112 — Journal, rollback, conflict and Q12 acceptance [TEST]

**Build.** The `agentconfig::journal_rollback_conflict` suite: journal at
`~/Library/Application Support/AntonCU/agent-setup.json` (0600, no secrets), backup + atomic write +
read-back + rollback, conflict diff, and removal-only-if-ours; plus the Q12 acceptance assertions.

**Dev-steps.**

- **Red:** a forced read-back mismatch must roll back byte-for-byte; a conflict must leave the user file
  untouched and report a diff; the journal must contain no token or secret; the Q12 amendment must hold
  (per-agent switches copy-only; the toggle the only writer).
- **Green:** the journal, rollback and refusal paths.
- **Refactor:** one journal writer shared by all adapters.
- **Validate:** the §7 gate.

**Acceptance.**

1. A forced read-back mismatch rolls back byte-for-byte.
2. A conflict leaves the user file untouched and reports a diff.
3. The journal is 0600 and holds no token, secret or user content.
4. The Q12 amendment and the §12 failure states are asserted; `RFR-13` tests are green.

**RFR-trace.** `RFR-13`; requirements `R-118`, `R-119`; `RD-15`; `DESIGN.md` Q12/§6.4A.

**Agent.** `tdd-rust-writer`.

### RT113 — Safari automation probe [PORT]

**Build (amended 2026-12-31 zero-FDA revision).** The `mcp.safari.check` admin op and the Dashboard `safari-automation-status` /
`check-safari-automation` controls. The probe is user-initiated only and FDA-free: on user action spawn
`/usr/bin/safaridriver -p <free explicit loopback port>`, poll `GET /status`, `POST /session` with
`{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}`, and classify `Disabled` (startup stderr
not-configured/`--enable`/authentication or `session not created` with message matching
`/Allow remote automation/i`), `Enabled` (a session id) or `Unknown` (timeout or anything else), then
`DELETE /session/{id}` and terminate the driver. States: `Not verified`, `Checking…`, `Disabled`,
`Enabled`, `Unknown`; `Not verified` is only the initial no-check state; it never reads
`~/Library/WebDriver/com.apple.Safari.plist` or Safari's container preferences.

**Historical recipe (superseded 2026-12-31).** The former plist-write enable path (write
`AllowRemoteAutomation = true`, quit Safari fully, reopen, probe) is removed by the zero-FDA Safari
setup design; there is no service write and no Full Disk Access. Safari automation is user-enabled in
Safari Settings ▸ Advanced ▸ Show features for web developers + Developer ▸ Allow remote automation
and external agents, quit/reopen Safari; the optional `/usr/bin/safaridriver --enable` is copy-only.
A running Safari can accept `POST /session` and then time out after ~30 s — that is `Unknown`, never
`Disabled` (`docs/runbooks/safari-automation.md`).

**Dev-steps.**

- **Red (updated 2026-12-31):** `safari_automation::probe` plus the `ui01` snapshot assertion: a
  stubbed not-configured/`--enable`/authentication stderr or `session not created` body carrying the
  Allow-remote-automation message renders `Disabled`; a session id renders `Enabled`; a timeout
  renders `Unknown`; the probe never reads the plist; the button is disabled while `Checking…`.
  (Historical: a missing/`false` plist hint rendered `Not verified` — removed with the plist read.)
- **Green:** the op, the probe-process supervision and the view binding.
- **Refactor:** one classifier for the three outcomes; one process guard shared by both probe paths.
- **Validate:** the §7 gate and the `ui01` snapshot.

**Acceptance.**

1. `safari_automation::probe` is red first and green.
2. Updated 2026-12-31: the probe is FDA-free and never reads the plist; startup stderr
   not-configured/`--enable`/auth or the Allow-remote-automation gate renders `Disabled`, a session id
   renders `Enabled`, and a timeout renders `Unknown`, never `Disabled`. (Superseded: a missing/`false`
   plist value rendered `Not verified`.)
3. Updated 2026-12-31: the UI copy and the runbook name the Safari Settings recipe and the optional
   copy-only `--enable`; there is no service Safari write (`RT115`'s plist write/`mcp.safari.enable` is
   superseded). The enabled path deletes the session and always terminates the driver; the probe's
   disabled path is side-effect free; `--enable` is never executed and no Safari container preference
   is read.
4. The status is independent of the `Use Safari MCP` toggle.
5. The `ui01` snapshot is green for `safari-automation-status` and `check-safari-automation`.

**Agent.** `tdd-rust-writer` (the probe op); `tdd-swift-writer` for the two dashboard controls.

### RT114 — Kimi Code adapter [PORT]

**Build.** `cu-macos::agentconfig` Kimi adapter and the `agent-kimi` / `toggle-agent-kimi` binding.
Resolve `$KIMI_CODE_HOME` from the service's environment, else `~/.kimi-code`; detect `bin/kimi` or
`kimi` on `PATH` and confirm with `kimi --version`. Merge
`mcpServers["safari-mcp"] = { command: "/usr/bin/safaridriver", args: ["--mcp"] }` into the user-scope
`mcp.json` with **no** `type` and **no** `transport` (stdio is inferred from `command`), preserving
every sibling server and top-level key. Fail closed on an unparsable file (comments, trailing commas,
BOM) or an untrusted directory. Disable removes only an entry that still matches ours.

**Dev-steps.**

- **Red:** `agentconfig::kimi_code`: the real `mcp.json` shape round-trips with all siblings intact; a
  conflicting entry yields a diff and a refusal; a comment, trailing comma or BOM is refused, not
  reformatted; an untrusted directory (symlink, foreign owner, group/world-writable) is refused with no
  partial write; `/Applications/Kimi.app` and the unscoped npm package are not signals.
- **Green:** detection, the merge, the read-back and the removal rule.
- **Refactor:** share the atomic-write helper with the Gemini and Codex adapters.
- **Validate:** the §7 gate and the `agentconfig` suite.

**Acceptance.**

1. `agentconfig::kimi_code` is red first and green.
2. Only the user-scope file is written; project-level `.kimi-code/mcp.json` and `.mcp.json` are untouched.
3. No `type`/`transport` key is emitted and no sibling entry is lost.
4. An unparsable or untrusted file is refused with no partial write.
5. The UI states that Kimi reads the file at session start, so start a new session or restart Kimi Code.

**Agent.** `tdd-rust-writer`.

### RT115 — Safari setup dialog and Restart dialog [PORT] — superseded 2026-12-31

**Historical build (superseded/closed by the zero-FDA Safari setup design; do NOT implement the plist
write or `mcp.safari.enable`).** The former `mcp.safari.enable` admin op + `cu-macos::webdriver`
plist write under Full Disk Access are removed; `webdriver.rs`, `webdriver_plist_denied` and
`safari_restart_required` no longer exist.

**Current build (zero-FDA replacement).** The local Dashboard `safari-setup-dialog` opened by
`open-safari-setup` or the `toggle-safari-mcp` toggle when automation is not enabled:
`safari-automation-steps` (Safari ▸ Settings ▸ Advanced ▸ Show features for web developers; Safari ▸
Settings ▸ Developer ▸ Allow remote automation and external agents; quit Safari fully (⌘Q) and
reopen), `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable` (copies the
literal `/usr/bin/safaridriver --enable` only — never opens Terminal, never runs the command),
`close-safari-setup`, and `safari-setup-done` (closes setup and opens the local Restart Safari dialog
with Later / Check Again / Open Safari; Check Again reads `NSRunningApplication.launchDate` only,
never probes). The Browser bridge Safari card adds `open-safari-settings`, `safari-driver-optional`,
`copy-safaridriver-enable` and 5 steps. `toggle-safari-mcp` sends `mcp.safari.set` only.
`scripts/enable-safari-mcp.sh` is rewritten no-FDA (explicit-port probe; interactive `enable` can run
`/usr/bin/safaridriver --enable` in the user's terminal; no plist read/write). Requirements `R-119`,
`R-121`; `RD-16` (zero-FDA amended).

**Historical dev-steps/acceptance (superseded 2026-12-31; none of the FDA/plist-write acceptance holds
any more).** Kept as history: `webdriver::write_and_restart_state` red-first, `EPERM` →
`webdriver_plist_denied`, plist backup/atomic write/read-back/rollback.

**Current dev-steps/acceptance (zero-FDA).**

- **Red:** local dialog state machine assertions (`DashboardSafariSetupTests` etc.): `open-safari-setup`
  and the toggle open `safari-setup-dialog` when automation is not enabled; `safari-setup-done`
  closes it and opens `restart-safari-dialog` locally; `copy-safaridriver-enable` copies the literal
  and never opens Terminal; Check Again reads the launch date only; no plist access.
- **Acceptance:** `safari-setup-dialog` carries the 3 steps, `open-safari-settings`,
  `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`, `safari-setup-done`; the
  Browser bridge Safari card has its 3 added controls and 5 steps; `copy-safaridriver-enable` copies
  `/usr/bin/safaridriver --enable` only; `--enable` is never executed and `sudo` appears nowhere in
  product code; the dialog offers Later / Check Again / Open Safari and never quits Safari itself.

**Agent.** `tdd-swift-writer` (dialog); `shell-code-writer` (`scripts/enable-safari-mcp.sh` no-FDA
rewrite).

**RFR-trace.** `RFR-13`; requirement `R-120`; `RD-15`; `RFR-11` for the two frozen ids.

**Agent.** `tdd-rust-writer` (op and probe); `tdd-swift-writer` for the two dashboard controls.

### Epic RFR-trace

| Task | Gate test(s) | Requirements | Trace | Status at 2026-12-11 |
|---|---|---|---|---|
| `RT59` | `ui10_presenter_and_status_item`, `ui11_route_stack_heights` | `R-80`, `R-82`, `R-90`, `R-93` | `RFR-11` | Obligation — no test exists |
| `RT60` | identity half of `ui01`–`ui11`; registry drift | `R-80`, `R-81`, `R-87`, `R-92` | `RFR-11` | Obligation; `U-46` open |
| `RT61` | `ui01_panel_dashboard` | `R-83` | `RFR-11` | Obligation — no test exists |
| `RT62` | `ui02_computer_apps`, `ui12_desktop_access_toggle` | `R-84`, `R-73`, `R-94` | `RFR-11` | Obligation — no test exists |
| `RT63` | `ui03_permissions_onboarding`, `ui13_permission_guidance` (RE7 half) | `R-70`, `R-72` (amended by RD-21/RD-22), `R-82` | `RFR-11` | Obligation; `ui13` co-owned |
| `RT64` | `ui05_agent_connections` | `R-74`, `R-86` | `RFR-11` | Obligation — no test exists |
| `RT65` | `ui04_browser_bridge_presentation_only` | `R-85` | `RFR-11` | Obligation; row is `fixed` (`D-09`) |
| `RT66` | `ui08_settings_updates`, `ui09_security_local_only` | `R-89` | `RFR-11` | Obligation — no test exists |
| `RT67` | `ui07_operation_preview` | `R-88`, `R-46` | `RFR-11` | Obligation — no test exists |
| `RT107` | `agentconfig::detect_and_resolve` | `R-116` | `RFR-13` | Obligation — detection ported from `ui05`; ownership classification added |
| `RT108` | `agentconfig::claude_code` | `R-117`, `R-118` | `RFR-13` | Obligation — design addition |
| `RT109` | `agentconfig::codex` | `R-117`, `R-118` | `RFR-13` | Obligation — design addition |
| `RT110` | `agentconfig::gemini` | `R-117`, `R-118` | `RFR-13` | Obligation — design addition |
| `RT111` | `ui01` Safari ids; `mcp.safari.get`/`set` | `R-116`, `R-119` | `RFR-13` | Obligation — design addition |
| `RT112` | `agentconfig::journal_rollback_conflict` | `R-118`, `R-119` | `RFR-13` | Obligation — design addition |
| `RT113` | `safari_automation::probe`; `ui01` automation ids | `R-120` | `RFR-13` | Obligation — design addition |
| `RT114` | `agentconfig::kimi_code`; `ui05` Kimi ids | `R-117`, `R-74` | `RFR-13` | Obligation — design addition |
| `RT115` | `safari-setup-dialog` / `restart-safari-dialog` local state; `ui01` dialog ids; Browser bridge card ids | `R-119`, `R-121` | `RFR-13` | Superseded 2026-12-31 by zero-FDA Safari setup (no `webdriver::write_and_restart_state`, no `mcp.safari.enable`) |
| `RT68` | nine route snapshots, `ui11` fixture, drift, static scan | `R-91`, `R-92` | `RFR-11` | Obligation — no test exists |

## 4 TDD protocol

**Test-first order.** Red → Green → Refactor → validate, per task, in `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/`.
The first commit of a task contains the failing test only. No test is `@Test`/`XCTSkip`-skipped, no
test is filtered out of the default `swift test` run, and a test guarded by `#if DEBUG` is a gate
failure (`docs/PROJECTPLAN.md` §5.1; `docs/CI-AND-RELEASE.md` §4.3).

**Test naming.** A parity row's `target_tests` name (`ui01_panel_dashboard`, …) is the exact Swift test
function name; `swift test --package-path apps/AntonCU/Packages/ShellKit` runs the ShellKit tests
(the route snapshot suite included) unfiltered in gate step 9, so the name is discoverable in the gate
output. The PARITY selector convention `-P <tier>: ui::<name>` is a Rust nextest filter; for the Swift
suite the binding is the function name plus the unfiltered ShellKit run.

**Fixture sourcing from the pinned oracle.**

| Fixture | Source | Capture rule |
|---|---|---|
| `fixtures/kimicu-0.7.10/ui/panel-navigation.json` | `mockups/src/screens/control-spec.json`, `docs/ui/UI-GEOMETRY.md` (`docs/ui/ui-measurements.json`), `mockups/src/styles.css`, `mockups/screenshots/*.png`, `docs/source-inventory.md:494-497` | Measure the panel at the mockup's fixed canvas; record width/height per route and the nine case names; SHA-256 in `manifest.json`; `scripts/fixtures-verify.sh` offline |
| `apps/AntonCU/Packages/ShellKit/Tests/__Snapshots__/<slug>.txt` | The reviewed route view | Committed only from a reviewed build; structure and bounds, never pixels (`docs/DESIGN.md` §8.3) |

The a11y oracle is `docs/ui-control-registry.json` itself (generated from `control-spec.json`); it is read by
the drift test, never copied into a second hand-maintained fixture.

The source binary is not an oracle for layout: route heights and case names are not recovered (Gap 48,
`U-46`), so the mockup measurements plus Q7's "the shell owns layout" rule decide, and the fixture
records the decision. No fixture contains user data.

**Required negative/error matrix.** Every route test includes at least one refusal, absence or failure
path:

| Route | Negative case | Required result |
|---|---|---|
| `01` | service disconnected | typed unavailable state; no crash; no request while hidden |
| `02` | `desktop_access.set` write error | typed error rendered; toggle reverts to service truth |
| `03` | permission still missing at Finish | named missing permission; no crash; card stays open |
| `04` | no status file | `not-installed`; zero network calls |
| `05` | clipboard failure | error state; no partial success |
| `07` | nil frame | `unavailable`; no stale image |
| `08` | update check fails | `failed` state; no retry loop |
| `09` | any row | read-only; no mutation path |
| `06` (snapshot) | — | identity/layout only; no live behaviour claimed |
| shell | shell scan token present | the static test fails the build |

**Coverage.** The workspace Rust floor is unchanged and repeated verbatim: **90% line and 90% branch,
non-zero counts, never excluded beyond `src/main.rs`, never lowered, never vacuous**
(`docs/CI-AND-RELEASE.md` §4.1 step 5). The Swift shell is exempt from that Rust floor
(`docs/PROJECTPLAN.md` §5.1; `docs/DESIGN.md` §8.2); its required proof is the route snapshot suite;
the ~3,000-line budget is a design goal tracked in review, not a gate. No Swift coverage threshold is claimed or gated, because the required `swift` job
runs `swift test` with no coverage step (`docs/CI-AND-RELEASE.md` §4.1 step 9); adding one is a CI
change requiring an RD and is not made here. The Swift suite must report a non-zero test count (nine
snapshots plus the identity/drift/static tests) — a suite that runs nothing is red.

## 5 CI updates

**None.** RE6 adds no workflow, job, step or required context.

| Existing job | Step | What RE6 relies on |
|---|---|---|
| `swift` (`Swift shell`) | gate step 9 | `swift build`, `swift test` (runs `RT68`'s suite), `swiftformat --lint`, `swiftlint --strict`, the `NWListener`/`NWConnection` scan. App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh |
| `ui-registry` (`UI registry`) | gate step 10 | `node scripts/gen-ui-registry.mjs --check` |
| `gate` (`Gate success`) | aggregator | the only required context |

The gate jobs (`lint`, `test`, `swift`, `ui-registry`, `gate`) run on `macos-15`; `core-linux` on
`ubuntu-24.04-arm` is optional and informational (not a `needs:` of `gate`; its failure does not
block). The required context remains exactly **`Gate success`** (`docs/CI-AND-RELEASE.md` §4.1, §4.5). No
trigger-level `paths:` filter and no new `continue-on-error` is added; a skipped `swift` job is red.

## 6 Coding standards

**Read.**

- `~/.agents/standards/CODINGSTANDARDS-SWIFT.md` — SW-1..SW-14; SW-13 is the line gate.
- `~/.agents/standards/CODINGSTANDARDS-RUST.md` — the Rust standards that bind `RT107`–`RT115`.
- `~/.agents/standards/CODINGSTANDARDS-UX.md` — content-keyed read-over for user-facing UI
  (`~/.agents/skills/plan-create/references/language-matrix.md`).
- `~/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md` — PR body, README and any user-facing prose.
- `~/.agents/rules/coding-guidelines.md`; `~/.agents/agents/senior-software-developer.md`;
  `~/.agents/agents/tdd-swift-writer.md` and `~/.agents/agents/tdd-rust-writer.md` (writer authority).
- `docs/runbooks/permissions-and-tcc.md` — the app/TCC boundary, §1a (macOS 27.3 System and App
  Protection Override, `+` → Choose App per-app scoping, responsible-process attribution) and the
  exact System Settings URLs.
- `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md` — the RD-20 adopted
  macOS 27.3 (build 26C60) arm64 golden host, the signed harness launched via LaunchServices, and the
  legacy Accessibility pane split on macOS 27.3.

**Rules that bind this epic.**

- **Format and lint.** `swiftformat --lint apps/AntonCU` and `swiftlint lint --strict --path
  apps/AntonCU` are gate steps; `--strict` makes a warning fatal. A `// swiftlint:disable` needs a
  one-line reason (`docs/runbooks/local-development.md` G-2).
- **No unsafe Swift idioms in view/model code:** no force unwrap (`!`), no `try!`, no `as!`, no
  `fatalError`, no `preconditionFailure` on user-reachable paths. Errors are typed `enum …: Error`
  values mapped from the service's `error_code`; never string-match error prose.
- **Async boundary.** One main actor for all views and windows; one `actor UDSClient` for the socket;
  the UI never blocks on the socket (`docs/DESIGN.md` §3.4). No `DispatchQueue` polling loop, no
  `Timer` for service state; the only clock is the injected view-model clock.
- **Presentation only.** No `AXUIElement`, `AXIsProcessTrusted`, `CGEventPost`, `CGDirectDisplay`,
  `SCStream`, `NSXPCConnection`, `URLSession`, `NWListener`, `NWConnection` in `apps/AntonCU`
  (`R-90`, `R-115`, RD-3, RD-7; enforced by `RT68` and gate step 9). The shell renders the
  service-returned `permissions.guide` variant and pane; it never decides a permission, never
  instructs, requests or requires Bypass System Protections (RD-21/RD-22), and invents no System and
  App Protection Override deep link or scope-probe API (`DESIGN.md` Q15).
- **No direct state write.** No `FileManager` write under
  `~/Library/Application Support/AntonCU/`; launch-at-login and the menu-bar icon go through
  `settings.get`/`settings.set` (`R-94`, RD-4A). View state may live in `UserDefaults`; service state
  may not.
- **Dependencies.** No third-party Swift package is added. If one is ever needed it is pinned exactly,
  promoted on first use, and recorded as an RD; a floating branch is not a pin
  (`docs/CI-AND-RELEASE.md` §2.2).
- **Rejected.** A snapshot/pixel-testing library (rejected: pixels are host-specific — `DESIGN.md`
  §8.3 — and a dependency needs an RD); any networking library or framework; an in-process engine or a
  second protocol; a webview.
- **Toolchain.** Swift 6.4.2 per `docs/spikes/02-ui-shell-boundary.md`; the package declares
  `platforms: [.macOS(.v14)]` and CI builds it with `swift build --package-path apps/AntonCU --arch
  arm64` (`CI-AND-RELEASE.md` §4.1 step 9), which is the macOS-14 floor proved by the spike's
  `-target arm64-apple-macos14.0`; the exact Xcode build, `swiftformat` and `swiftlint` versions are
  `OPEN: RE1` and are read from `.github/workflows/ci.yml`, never guessed (`CI-AND-RELEASE.md` §2.2).
- **Copyright.** Match the header convention RE1 establishes for `apps/AntonCU`; do not invent a new
  one.
- **Security.** No token, user content, window title or clipboard content is logged; the preview image
  is memory-only and dropped on close (`R-46`).

## 7 Validation required

Run from the repository root. The block is `docs/CI-AND-RELEASE.md` §4.1, copied command-for-command;
**all must exit 0**.

```sh
# 1. Format
cargo fmt --check

# 2. Lints (warnings are errors)
cargo clippy --all-targets --locked -- -D warnings

# 3. Docs (warnings are errors; deps are not ours to fix)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4. Tests, and a non-zero test count
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# 5. Coverage: >=90% line AND >=90% branch, non-zero counts, one documented exclusion
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU          # app-hosted tests (Gate L2, AppShellTests)
swift test --package-path apps/AntonCU/Packages/ShellKit   # O-14 ShellKit tests + route snapshot suite (DESIGN.md §8.2)
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
# RD-7 static scan (O-12): the shell is a UDS client. A Network.framework listener or connection means
# the shell has grown its own transport, which the design forbids.
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]   # the scan saw a non-empty source set
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget (RD-3/RD-26/O-10) is a design goal tracked in review, not a CI gate
# (updated 2026-12-20). No line-count assertion runs here.
# The ShellKit run above covers the route snapshot suite (O-14). Until RE9 wires the XcodeGen
# archive, the SwiftPM commands are the live gate.

# 10. Generated UI registry drift
node scripts/gen-ui-registry.mjs --check
```

**Epic-specific assertions (RE6).**

```sh
# The nine-route snapshot suite must run by name (O-14 ShellKit package; a skipped test is a failure).
swift test --package-path apps/AntonCU/Packages/ShellKit --filter RouteSnapshotTests

# The shell carries no tool, observation, TCC or network surface (RD-3, RD-7, R-90, R-115).
if grep -RInE --include='*.swift' \
  'AXUIElement|AXIsProcessTrusted|CGEventPost|CGDirectDisplay|SCStream|NSXPCConnection|URLSession|NWListener|NWConnection' \
  apps/AntonCU; then
  echo "FAIL: the shell contains tool, observation, TCC or network logic"; exit 1
fi

# The UI doc gates: the registry is checked in the block above; these two prove the
# mockup surfaces still render and measure. The capture is 9 screens x light and dark = 18 screenshots
# with zero console errors.
bash scripts/capture-mockups.sh
node scripts/measure-mockups.mjs --check

# The U-46 fixture and its manifest hash are present and verified offline.
scripts/fixtures-verify.sh

# The generated registry is unchanged by this PR; regenerate with --write, never hand-edit.
git diff --exit-code docs/ui-control-registry.json
```

The registry's integrity is proved by gate step 10 (`node scripts/gen-ui-registry.mjs --check`), which
already runs in the block above; a hand edit or an unregenerated change fails there.

**Gate note.** The block above is copied verbatim from `docs/CI-AND-RELEASE.md` §4.1; any defect in the
canonical block is fixed in that document's own PR, never in this epic's copy. `scripts/fixtures-verify.sh`
is Phase 0's artifact and exists by Phase 6 (Phase 0 Exit); if it is absent the epic stops with
`BLOCKING: scripts/fixtures-verify.sh absent — Phase 0 Exit not proved`. App assembly/signing runs only
in release.yml build-sign (RE9); the merge gate does not call release-macos.sh, so step 9 carries no
assembly line for RE6 to protect.

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-swift-writer` (the Swift shell writer) | `RT59`–`RT68`; the two dashboard controls each in `RT111` and `RT113`; the Restart dialog in `RT115` |
| `tdd-rust-writer` | `RT107`–`RT115` (the `cu-core::agentconfig` / `cu-macos` detection, adapters and `webdriver` write) |
| `pr-fix-swift-writer` | PR-fix rounds on the same files after review |
| `docs-writer` | none — `docs/UI-CONTRACT.md` already carries the controls (120 at this epic's revision; 121 after RE12 `RT164`, 2026-12-28) and the entry controls |
| `tdd-typescript-writer` | none — `control-spec.json` is unchanged; the entry controls are already registered |
| `config-writer` | none — `docs/ui-control-registry.json` is generated, never edited |

**Owner split.** `.swift` → `tdd-swift-writer`; `.rs` inside the `RT107`–`RT115` modules →
`tdd-rust-writer`; `docs/ui-control-registry.json` → generated by
`node scripts/gen-ui-registry.mjs --write`; `mockups/src/screens/control-spec.json` → unchanged in this
epic; `docs/UI-CONTRACT.md` → unchanged in this epic; all other docs →
the epic owner (`tech-lead-ui`).

**Sequential-writer rule.** One writer at a time inside `apps/AntonCU` — the package is one compile
unit, so two writers must never edit it concurrently. Parallelism is allowed only across disjoint
units (here: a docs-only file while the Swift writer works), and never across two tasks that touch the
same Swift file.

## 9 PR & merge

- **Branch:** `topic/re6-menu-bar-app`, cut from `main` after Phase 5 Exit.
- **One PR per epic.** Squash-merge; delete the branch. No commit lands on `main` directly.
- **PR body must carry:** the `RT59`–`RT68` and `RT107`–`RT115` lists with each task's test evidence; the nine snapshot names
  and the `swift test` summary; the line count; the measured `swift test` test count; the fixture paths
  and SHA-256 values; the `node scripts/gen-ui-registry.mjs --check` result; the `Gate success` check URL
  on the PR head and the Rust coverage line and branch percentages with their raw counts; the `RFR-11`
  rows this epic flips (`ui01`–`ui11`, except `ui06` whose behaviour is `RT85`'s in RE8; `ui04` stays
  `fixed`/`D-09`; `ui11` moves `unverified → match` with `U-46`; `ui13`'s shell half is proven and its
  integration half is recorded as `RT71`'s; `ui12` is rendered here but flips in RE7 with `RT72`); every
  OPEN resolution with its evidence; a statement that `.github/workflows/`, `deny.toml`, the coverage
  floor and the exclusion regex are untouched.
- **Green-check policy:** `Gate success` green on the PR head and the branch up to date with `main`
  (strict required check) — `docs/CI-AND-RELEASE.md` §4.4–§4.5. A green aggregator with a skipped
  `swift` job is a failure, not a pass.
- **No version bump** in this PR; a version bump is its own PR (`docs/CI-AND-RELEASE.md` §4.4).
- **No `BLOCKING:` line** may be open at merge. An OPEN is closed by the chosen option, the evidence and
  the contract update in the same PR.

## 10 Deployment steps

**Nothing deploys.** RE6 produces source, tests, one generated registry and one fixture; no artifact
reaches a user machine. The app is first assembled, signed and distributed in RE9 (`RT87`–`RT90`); RE6
must not create packaging, a `.dmg`, or a release workflow.

Repo-artifact ordering (all in the one PR):

1. The `U-46` fixture and its `manifest.json` SHA-256 entry.
2. The generated registry (`--write`) only; the control spec and `UI-CONTRACT.md` are unchanged (the
   entry controls are already registered).
3. The Swift sources and the snapshot goldens.
4. The PR body's evidence table.

## 11 Exit criteria

Phase 6 Exit (`docs/PROJECTPLAN.md` §3 Phase 6) restated as checkable conditions:

1. Nine route snapshot tests are green on the macOS runner — `01-panel-dashboard` …
   `09-security-local-only`, including `ui06_recording_hud_route`.
2. Every frozen test id is an accessibility identifier; `node scripts/gen-ui-registry.mjs --check`
   exits 0 and the Swift id set equals `docs/ui-control-registry.json`. The three UI doc gates are green:
   `gen-ui-registry.mjs --check`, `capture-mockups.sh` (18 screenshots, zero console
   errors) and `measure-mockups.mjs --check`. RE11 verifies that
   this sheet cites all ten `docs/ui/` contract documents by review; there is no automated docs gate (removed 2026-12-21).
3. The presenter is one accessory app with one status item: no Dock icon (activation policy assertion)
   and no dropdown menu.
4. The browser route performs no install, poll, WebSocket or network call (static assertion green).
5. The onboarding flow completes two steps, renders the OS-aware guide variant from
   `permissions.guide` (legacy Accessibility pane below macOS 27.3; `+` → **Choose App** under
   Privacy and Security → System and App Protection Override on macOS 27.3 and later; never Bypass
   System Protections, RD-21/RD-22) and returns to the raising route (`ui03` green).
6. The static scan finds no tool or observation logic; the ~3,000-line Swift budget is a design goal tracked in review (not a gate; production Swift sources; RD-3/RD-26/O-10).
7. `U-46` is answered by `RT60`/`RT68` (route heights from `docs/ui/UI-GEOMETRY.md`, case names the
   frozen slugs, not memory) and closes when `fixtures/kimicu-0.7.10/ui/panel-navigation.json` lands;
   `ui11_route_stack_heights` is green and `RT103` re-runs it.
8. `Gate success` is green on the PR head. Every `RFR-11` row this epic owns reads `match`, except
   `ui04` (`fixed`, `D-09`) and `ui06` (its route identity is pinned here; its floating-pill behaviour
   is `RT85`'s in RE8); `ui11` moves `unverified → match` with `U-46`; `ui13`'s shell half is proven
   here and its integration half is `RT71`'s (RE7); no row this epic owns is `mismatch`.
9. The `Use Safari MCP` toggle is off by default and is the only third-party config writer (`RFR-13`,
   `RD-15`); `RT107`–`RT115` are green, a user entry is never overwritten, and the journal is 0600 with
   no secrets. Updated 2026-12-31 (zero-FDA revision): the toggle calls `mcp.safari.set` only and,
   when automation is not enabled, opens the local `safari-setup-dialog`; there is no service Safari
   write, no `mcp.safari.enable`, no plist read/write and no Full Disk Access probe (`RD-16`;
   `R-121`). `safari-setup-done` opens the Restart Safari dialog locally rather than probing (`R-121`).
   The `Safari automation` line reports `Not verified` / `Checking…` / `Disabled` / `Enabled` /
   `Unknown` from a user-initiated FDA-free probe, stays separate from the toggle, and never renders
   a missing value or a failed handshake as "off" (`R-120`).
10. `ui12_desktop_access_toggle` is rendered here by `RT62`, but its parity row flips
    `unverified → match` in RE7 with `RT72`; RE6 does not claim the flip.

**Status at 2026-12-11: not met — plan stage.** `apps/AntonCU` does not exist, `fixtures/` does not
exist, `docs/spikes/` holds no `RT01`–`RT08` evidence record, and no test has run. Every criterion
above is an obligation, not a result.

**Supersession (2026-12-19).** RD-26 records the user-approved line-budget change: the ~3,000-line
budget counts production Swift sources only (`apps/AntonCU/Sources` +
`apps/AntonCU/Packages/ShellKit/Sources`; tests excluded), superseding the earlier
`apps/AntonCU/**/*.swift` scan in this sheet and its paired prompt. The O-14 RE6 half landed on
`topic/re6-menu-bar-app`: `apps/AntonCU/project.yml`, the `Packages/ShellKit` layout and
`Sources/AntonCU/Resources/Localizable.xcstrings`; `xcodegen generate` was not run locally (XcodeGen
2.49.1 is not installed), validated by AppShellTests facts and review; RE9 owns the archive, `dist/`
copy, signing and CI wiring. Gate step 9 runs both SwiftPM test invocations — the app package and the
ShellKit package (route snapshot suite) — in the live gate.

**Superseded 2026-12-20: the ~3,000-line budget is a design goal, not a gate — the CI/local-gate assert and `LineBudgetTests` were removed.**

**Status (2026-12-20): DONE — merged via PR #25 (squash `9649e73`; branch deleted).** All 19 tasks landed; verification at merge: 3,445 Rust tests, coverage 92.65% lines / 91.70% branches, 45 fixtures; Swift 7 app / 161 ShellKit / 18 snapshot tests; production Swift 3,003 lines (design goal, RD-3/RD-26/O-10).

## 12 Open questions & risks

### Open questions

**RE6-O1 — Route heights and route-case names (`U-46`).**
**Resolved (Q7).** Route heights come from the measured mockups, frozen in
`docs/ui/UI-GEOMETRY.md` over the machine-checked `docs/ui/ui-measurements.json`; the route-case
names are the frozen slugs (`01-panel-dashboard` … `09-security-local-only`). `control-spec.json`
carries slugs, titles and test ids but no height field (Gap 48), so no height is read from it or
recalled from memory. `RT60` writes the values into
`fixtures/kimicu-0.7.10/ui/panel-navigation.json`; `U-46` closes when that fixture lands, and
`RT103` (RE10) re-runs it. Owner: `tech-lead-ui` (`apps/AntonCU`). History: the options were (a)
measure the panel height per route from the committed mockup components,
`mockups/src/styles.css` and `mockups/screenshots/*.png`, commit the fixture, and use the frozen
slugs as the case names; (b) add an explicit height field to the spec, regenerate the JSON and
update `UI-CONTRACT.md` under its §7 change process. Option (a) was taken.

**RE6-O2 — PARITY §9 paths and the `ui13` split.**
OPEN: How should the Swift shell's parity rows cite their implementation, when every `RFR-11` row's
`target_impl` is written as `apps/AntonCU/src/panel/*.rs` and `apps/AntonCU/src/permissions.rs` for a
Swift shell (`PARITY.md` §9)? — options: (a) keep the row's identity and test name fixed, map each row
to the Swift file that implements it, and record the path correction in the PR; (b) edit `PARITY.md`
in the same PR to correct the paths — evidence: RD-3 and `CI-AND-RELEASE.md` §4.1 step 9 build a Swift
package at `apps/AntonCU`; `PARITY.md` `target_tests` names (`ui01_panel_dashboard`, …) are the frozen
binding. Related: `ui13_permission_guidance` is an integration-tier test (`-P integration`) of the
service waiter that `RT71` (RE7) implements; `RT63` proves the shell half with `ui03`.
Owner: `tech-lead-ui` with the parity reviewer. Fallback: option (a); no id, test name or row is
renamed; the PR states that `ui13`'s integration half lands with `RT71` and is not faked in Swift.
**Disposition (2026-12-26): resolved by option (a)** as recorded in `docs/PARITY.md:499`: every
`RFR-11` Swift shell parity row (`ui01`–`ui13`, with `ui12`'s toggle integrated across
`ComputerAppsView.swift` and `cu-core/src/access.rs`) cites its Swift file under
`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/`, while the Rust-only `ui14` row cites
`cu-core/src/access.rs::DesktopAccessFile`; route and snapshot tests live in
`apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/` with the frozen test names unchanged, and
`ui13_permission_guidance` keeps its integration half with `RT71` (RE7).

**RE6-O3 — Entry point for the security route.**
**Resolved.** The contract registers `open-security` on `08-settings-updates` (`UI-CONTRACT.md` §5.5
item 1, §3 row 08), so this epic mints no id: route `09` is reachable from the Settings screen and
returns with Back. Route `02`'s dashboard entry is the registered `open-computer-apps` control; the
row keeps its existing switch id (`UI-CONTRACT.md` §5.1 item 3). Owner: `tech-lead-ui` (contract
change reviewed with the UI owner).

**RE6-O4 — What feeds the browser route (Q11).**
**Disposition (2026-12-28; owner decision 2026-12-27): closed — fallback (a)**, recorded by RE12
`RT166`. The browser route always renders `not-installed`, reads no bridge status file, and never
polls (RD-10); the resolver stays one function so a future RD can supply a path without touching the
view. History (the question as posed): What is the bridge-status source while the bridge is excluded? —
options: (a) render `not-installed` unconditionally and read no file; (b) read a local status file if
a future bridge ever writes one — evidence: `docs/DESIGN.md` Q11 and `docs/PROJECTPLAN.md` §7.3 name
both options; RD-10 and `D-09` forbid install, poll, WebSocket and network calls; no path for such a
file exists anywhere in the repo.
Owner: `tech-lead-ui`. Fallback: option (a) — no invented path, no file read, no poll; the resolver is
a single function so a future RD can supply a path without touching the view.

**RE6-O5 — MCP JSON block shape.**
OPEN: What exactly does `copy-mcp-json` copy, given that no document defines a per-host MCP config
schema? — options: (a) one generic block derived from the running bundle, for example
`{"command": "<bundle>/Contents/MacOS/anton-cu", "args": ["mcp"]}`, identical text on all rows;
(b) per-host schemas (needs an RD and per-host fixtures) — evidence: `docs/ARCHITECTURE.md` §3 fixes
the invocation `anton-cu mcp`; `docs/CI-AND-RELEASE.md` §5.2 fixes the in-bundle path
`Contents/MacOS/anton-cu`; `docs/DESIGN.md` Q12 (amended by RD-15) keeps the per-agent switches
copy-only, makes the `Use Safari MCP` toggle the only writer, and names no per-host schema for this
copy block.
Owner: `tech-lead-ui`. Fallback: option (a); the command string is computed from
`Bundle.main.bundleURL`, never hardcoded to `/Applications`, and the test asserts the exact text.
**Disposition (2026-12-26): resolved by option (a)** — the landed generic block is
`AgentConnectionsModel.mcpBlock` at
`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/AgentsView.swift:44-46`
(`{"command":"<bundle>/Contents/MacOS/anton-cu","args":["mcp"]}`), built from `mcpCommand`
(`AgentsView.swift:40-42`) via `bundleURL` (`Bundle.main.bundleURL` by default) and copied
identically by `handle(_:)` for `copy-mcp-json` and the four `toggle-agent-*` rows
(`AgentsView.swift:83-88`).

**RE6-O6 — Service-initiated panel open.**
**Resolved (option a): no push channel.** The protocol has no server callbacks
(`docs/DESIGN.md` §6.6), and the source's main-queue hop was in-process, so the panel opens on the
status item and on the shell's own actions only. A service-initiated open is **not implemented**;
no RE6 task invents a notification or a poll. The two `control_panel.*` pseudo-tools keep their exact
literals and one-reply contract (`RT29`, RE2) without a UI effect. Evidence: RD-2 forbids a second
control transport; `docs/UI-CONTRACT.md` §5.1 item 2 records the same. Owner: `tech-lead-ui` with
`tech-lead-core`.

**Agent MCP configuration failure states (RD-15; resolved, not open).**

- **Agent absent.** Detection (`RT107`) skips the agent: no config file is created, no directory is
  touched, and the status line names only the detected agents. An absent agent is never a conflict and
  never a refusal for the others.
- **Conflict.** An existing `safari-mcp` entry whose `command`/`args` differ is never overwritten,
  renamed or merged. `RT112` shows the diff, refuses that agent, and leaves the user file byte-identical;
  the other detected agents still proceed. The journal records the refusal.
- **Untrusted Gemini folder.** If `~/.gemini` or its `settings.json` is a symlink, is not owned by the
  user, or is group/world-writable, `RT110` refuses the write and reports it; there is no partial write
  and no fallback to a different path.
- **Untrusted or unparsable Kimi folder.** If `~/.kimi-code` is a symlink, not owned by the user or
  group/world-writable, or if `mcp.json` carries comments, trailing commas or a BOM, `RT114` refuses and
  reports; Kimi would fail to read that file too, so it is never "fixed" by re-serialising.
- **Safari automation not enabled.** Superseded 2026-12-31 (zero-FDA): there is no Full Disk Access
  probe, no `webdriver_plist_denied` and no Safari write. When automation is not enabled, the shell
  opens `safari-setup-dialog` with the manual Safari Settings steps and the optional copy-only
  `/usr/bin/safaridriver --enable`; the agent configuration still proceeds. The FDA-free
  `mcp.safari.check` reports `Disabled`/`Enabled`/`Unknown`.
- **Safari still running.** After the user confirms `safari-setup-done`, the local Restart Safari
  dialog opens, never a probe; Check Again reads the launch date only. Anton-CU does not quit Safari
  itself and never runs `safaridriver --enable`.

### Risks

| ID | Risk | Mitigation |
|---|---|---|
| `PR-1` | `ui11` stays `unverified` at Phase 6 Exit because `U-46` is not closed | `RT60` commits the fixture and `RT68` proves `ui11`; the epic does not declare Exit with an unnamed unverified row |
| `PR-6` | The Swift shell grows into business logic or past the ~3,000-line design goal | `LSUIElement` + UDS-only review; `RT68`'s static scan and the ~3,000-line design goal tracked in review (not a gate); every value comes from an admin op |
| `PR-7` | Browser-bridge scope creep (installer, poll, WebSocket) | `RT65`'s static test and `D-09`/RD-10; no bridge dependency, no status path unless RE6-O4 resolves to a file |
| `PR-13` | A green `Gate success` with the `swift` job skipped or empty | No `paths:`, no `continue-on-error`; the suite must report a non-zero test count; aggregator names the job |
| `PR-14` | Snapshot drift as the OS or Xcode changes rendering | Structure-and-bounds snapshots, not pixels (`DESIGN.md` §8.3); fixed fixture sizes; re-capture only with the fixture in the same PR |
| `PR-15` | Sizing optimism: a route task spans more than one surface | One route per task, ≤5 acceptance criteria, one writer; a split appends a letter suffix to the affected task and takes the next free trace number only if a new `RFR` were ever added — no existing id is renumbered |
| — | SwiftUI exposes accessibility elements lazily, so a snapshot can miss an off-screen control | Three routes overflow the frozen height (`01` 84 px, `04` 25 px, `05` 243 px; `02`, `08` (560×639) and `09` (560×676) fit — `Route.swift`, `docs/ui/ui-measurements.json`; superseded 2027-01-01: the earlier four-route reading counted `09` at 4 px and `08`/`09` at 714/695), so the walker scrolls each control into view before asserting it; the exact id set is asserted and a missing id fails rather than being skipped |
| — | Route `09` has no entry control, so it is unreachable outside the snapshot suite | Resolved (`RE6-O3`): `open-security` is already registered on `08-settings-updates` (`UI-CONTRACT.md` §3 row 08), so this epic mints no id and the registry is unchanged; `RT66` renders the row and `RT68`'s drift test proves the JSON and the Swift constants agree |
