> Paste everything below the rule into the executing agent.

---

# RE6 — Menu-bar app and onboarding (Phase 6): execution prompt

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this prompt says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier "four routes overflow" (09 4 px) and 08 560×714 / 09 560×695 figures are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **2026-12-31 zero-FDA update (supersession note).** Owner approved the mockup changes and the
> zero-Full-Disk-Access Safari setup revision landed in the uncommitted working tree on
> `topic/permission-guide` (not merged, not released). Full Disk Access is removed from the product
> — no FDA probe, no `needs_fda`, no `full_disk_access` field; `cu-macos::webdriver` deleted;
> `mcp.safari.enable` removed (frozen admin ops **16 = 11 + 5**: `mcp.safari.get`/`set`/`check`);
> `webdriver_plist_denied` and `safari_restart_required` removed; `mcp.safari.check` is FDA-free
> (explicit free loopback port, `GET /status`, `POST /session`; stderr not-configured/`--enable`/
> auth or `Allow remote automation` gate → disabled, session id → enabled, timeout/other → unknown;
> never reads the plist). Safari automation is user-enabled in Safari Settings ▸ Advanced ▸ Show
> features for web developers + Developer ▸ Allow remote automation and external agents,
> quit/reopen Safari; optional copy-only `/usr/bin/safaridriver --enable` pasted by the user in
> Terminal (Anton-CU never opens Terminal, never runs `--enable`, no `sudo`/credentials). Dashboard:
> `safari-setup-dialog` via `open-safari-setup`/toggle (`safari-automation-steps`,
> `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`,
> `close-safari-setup`, `safari-setup-done` → Restart Safari dialog); Browser bridge Safari card
> adds `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`, 5 steps;
> screens 02/03/09 have no FDA row/control/note. Registry: **9 screens, 137 controls** (01=35, 02=9,
> 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**. `RD-16` and
> `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place; `PR-16`/`RT161` superseded/closed;
> `RT162` remains the one open owner-run Safari Settings checkbox verification; earlier UI review
> findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane naming)
> remain open. Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests;
> SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK;
> `measure-mockups --check` 22 measurements match. **Do NOT implement Full Disk Access, the plist
> write, `mcp.safari.enable` or `webdriver_plist_denied`; the RT115/FDA wording below is
> superseded/closed.** See `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA round).

You are the executing agent for **`RE6`**, Phase 6 of the Anton-CU port. `tdd-swift-writer` owns the
Swift shell under `apps/AntonCU`: one `LSUIElement` accessory, one menu-bar status item, nine UI
surfaces (six panel routes plus the onboarding card, HUD and preview), the operation preview, the
agent-connections and browser-bridge presentation, the settings and security proposal routes, and the
route snapshot suite; it also owns the Swift halves of `RT111`, `RT113` and `RT115`. `tdd-rust-writer`
owns `RT107`–`RT115`: the agent-configuration adapters, the `mcp.safari.*` admin ops and the
`safari_automation`/`webdriver` service work. Neither writer owns the recording HUD's live behaviour
(`RT85`), the TCC runtime (`RT71`), or packaging and signing (`RT87`–`RT90`).

**Why it matters.** The shell is the only surface a user touches. It is also the place where the port
can quietly drift into a second engine: the design forbids tool logic, observation parsing, permission
decisions and state-directory writes in Swift (RD-3, `R-90`, `R-94`). A route that decides instead of
drawing is a defect even when it looks right, and the ~3,000-line Swift budget is a design goal tracked in review (not a gate) that keeps the drift visible.

**1:1 pairing.** This prompt is the pair of `docs/epic-task-sheets/RE6-menu-bar-app.md` (same epic,
same nineteen tasks `RT59`–`RT68` and `RT107`–`RT115`, same trace `RFR-11`/`RFR-13`, same gate). If the
two ever differ, the sheet and the plan set win; fix the pair in one pass — do not fork the scope.

**Mandates you carry from the first line.**

- **Method:** strict TDD, tests first, Red → Green → Refactor → validate, for every task. No test is
  skipped, filtered out or `#if DEBUG`-guarded.
- **Writers:** `tdd-swift-writer` owns `RT59`–`RT68` and the Swift halves of `RT111`, `RT113` and
  `RT115`; `tdd-rust-writer` owns `RT107`–`RT115`. PR fixes by `pr-fix-swift-writer` for the Swift
  files. One writer at a time inside `apps/AntonCU` — it is one compile unit.
- **Coverage:** the workspace Rust floor is **90% line and 90% branch, non-zero counts, never excluded
  beyond `src/main.rs`, never lowered, never vacuous**; it must stay green because the gate runs it.
  The Swift shell is exempt from that Rust floor (`PROJECTPLAN.md` §5.1; `DESIGN.md` §8.2) and its
  required proof is the route snapshot suite; the ~3,000-line budget is a design goal tracked in
  review (not a gate); no Swift coverage threshold is
  added, because CI measures none (`CI-AND-RELEASE.md` §4.1 step 9).
- **Runtime:** Swift 6.4.2, `arm64-apple-macos14.0` (proved in `docs/spikes/02-ui-shell-boundary.md`),
  one main actor plus one `UDSClient` actor, no async runtime, no polling while the panel is hidden.

## Read first (in order)

0. **`docs/epic-task-sheets/RE6-menu-bar-app.md`** — your 1:1 task sheet: the nineteen task blocks,
   the `RFR-11`/`RFR-13` trace table, the `RE6-O1`–`RE6-O6` open questions and the Phase 6 exit
   conditions.
1. **Repo orientation:** `README.md`, `STATUS.md`. (`AGENTS.md` does not exist in this revision; if one
   is added before you execute, read it first.)
2. **`docs/PROJECTPLAN.md`** — §2.1–§2.2 (`RE6` row, deliverables, depends-on `RE5`), §3 Phase 6
   (Owner/Entry/Prove/Exit), §4 `### RE6` (`RT59`–`RT68`), §5.1–§5.2 (test tiers, merge gate), §5.6–§5.7
   (engineering standards, WBS map), §6 (`PR-1`, `PR-6`, `PR-7`, `PR-13`, `PR-14`, `PR-15`), §7.3–§7.4.
3. **`docs/ARCHITECTURE.md`** — §1.1 (`RD-1`, `RD-3`, `RD-4A`, `RD-10`, `RD-11`, `RD-20`, `RD-21`,
   `RD-22`), §3 (containers and shell lifecycle), §4.1–§4.3 (Swift components and the nine surfaces),
   §5.3–§5.4 (state, retention), §6 Flow 5 (panel route lifecycle), §7.5 (operator gate).
4. **`docs/DESIGN.md`** — §3.4 (async boundary), §4.2 (boundary rules), §5.1–§5.4, §6.4–§6.6
   (admin ops including the additive `permissions.guide` result variant, settings/desktop-access
   shapes, no callbacks), §7.1–§7.2, §8.1–§8.3 (tiers, coverage, fixtures), §10 (rejected
   alternatives), §11 (`Q7`, `Q11`, `Q12`, `Q15`). There is no `docs/CODE_STRUCTURE.md` in this
   revision; the layout is `DESIGN.md` §3.1–§3.2 and `ARCHITECTURE.md` §4.1.
5. **`docs/PARITY.md`** — §9 (rows `ui01`–`ui14`), Gate summary, Divergences (`D-09`, `D-21`),
   Unverified register (`U-46`), Findings (`F-1`, `F-7`), Capture and promotion procedure.
6. **`docs/UI-CONTRACT.md`** — §2 (identifier scheme), §3 (nine screens, 121 controls after RE12 `RT164`, 2026-12-28; 120 at the 1.0 lock), §4 (control counts; the ordered table is `docs/ui/UI-INVENTORY.md`),
   §5 (flows), §6 (contract status), §7 (change process); and **`docs/ui-control-registry.json`**
   (generated; read it as the a11y oracle, never hand-edit it — regenerate with
   `node scripts/gen-ui-registry.mjs --write`).
7. **The frozen UI oracle:** `mockups/src/screens/control-spec.json` (121 controls after RE12 `RT164`, 2026-12-28; 120 at the 1.0 lock; the generated
   registry is the schema-2 contract);
   `mockups/README.md`; `mockups/src/screens/registry.ts`;
   `mockups/src/screens/01-panel-dashboard.tsx`, `02-computer-apps.tsx`,
   `03-permissions-onboarding.tsx`, `04-browser-bridge.tsx`, `05-agent-connections.tsx`,
   `06-recording-hud.tsx`, `07-operation-preview.tsx`, `08-settings-updates.tsx`,
   `09-security-local-only.tsx`; `mockups/src/components/ui.tsx`; `mockups/src/styles.css`;
   `mockups/screenshots/` (18 PNGs, light and dark).
8. **`docs/ANTON-CU-DESIGN-AND-FLOW.md`** — §4.4 (menu-bar app and control panel), §4.5 (permissions and
   desktop access), §11 (updating), §13 (security and privacy model).
9. **`docs/source-inventory.md:477-497`** — panel routes and states, `ControlPanelPresenter`,
   `ControlPanelWindow`, `PanelNavigation._bodyHeights` (values not recovered).
10. **Source-oracle evidence for the shell:** `docs/re/notes/permissions-ensure.md`;
    `docs/re/notes/service-handler.md:50-92,184` (`control_panel.open`, `control_panel.open_bu`);
    `docs/re/data/rea-demangled.txt:4040-4053`; `docs/re/data/rea-dispatch.json`.
11. **Runbooks:** `docs/runbooks/permissions-and-tcc.md` (Status: Target RE6/RE7 — §1a macOS 27.3
    System and App Protection Override, `+` → Choose App per-app scoping, responsible-process
    attribution, never Bypass System Protections; exact System Settings panes, probe/ensure/guide,
    the Screen-Recording relaunch, "the app requests; the service does not prompt"; §4 G-11);
    `docs/runbooks/safari-automation.md` (the zero-FDA Safari Settings enable path, the five probe
    states, the FDA-free `mcp.safari.check`, the copy-only optional `--enable` and the Restart-Safari
    rule — the old plist/relaunch/FDA recipe is superseded 2026-12-31); `docs/runbooks/local-development.md` (§3 local
    gate, G-2 for `swiftlint --strict`).
12. **`docs/CI-AND-RELEASE.md`** — §2.2 (tool pins; Xcode, `swiftformat`, `swiftlint` are `OPEN: RE1`),
    §3.1 (jobs; `swift`, `ui-registry`, `gate`), §4.1–§4.5 (gate, PR contents, branch protection),
    §11 (`O-5`, `O-10` = Swift line-budget design goal, `O-12`).
13. **`docs/spikes/02-ui-shell-boundary.md`** — PASS; `MenuBarExtra` `.window` style, `Settings` scene,
    `@main App`, Swift 6.4.2, macOS 14 deployment target. **`docs/spikes/15-golden-host.md`** and
    **`docs/spikes/17-observation-plane.md`** — the RD-20 adopted macOS 27.3 (build 26C60) arm64
    golden host, the signed harness launched via LaunchServices, and the legacy Accessibility pane
    split on macOS 27.3.
14. **Standards:** `~/.agents/standards/CODINGSTANDARDS-SWIFT.md` (SW-1..SW-14; SW-13 line gate),
    `~/.agents/standards/CODINGSTANDARDS-RUST.md` (for `RT107`–`RT115`),
    `~/.agents/standards/CODINGSTANDARDS-UX.md`, `~/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md`.
15. **Rules and writer authority:** `~/.agents/rules/global-hard-rules.md`,
    `~/.agents/rules/coding-guidelines.md`, `~/.agents/agents/senior-software-developer.md`,
    `~/.agents/agents/tdd-swift-writer.md`, `~/.agents/agents/tdd-rust-writer.md`.
16. **Source-oracle tests: none exist.** The source is a shipped binary with no test suite
    (`PARITY.md` Findings `F-7`, Gap 2); the oracle for this epic is the frozen UI registry plus the
    mockups and the TCC runbook. Do not claim a source-side test and do not invent one.

### UI contract (read first)

Read these before the first edit. The ten documents below are the frozen UI build contract. RE6 is the
UI implementation epic and reads all ten; each mission task below names the ones that govern its
state, copy or geometry. RE11 verifies these references by review; there is no automated docs gate
(removed 2026-12-21).

| Document | Purpose |
|---|---|
| `docs/ui/README.md` | index and authority order, document map, naming rules and security posture |
| `docs/ui/UI-INVENTORY.md` | every control's id, role, states, visibility and copy key; generated, never hand-edited |
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores, and what it must never write; the additive `permissions.guide` result variant (pane and copy variant) bound to the shell guide surface, while the shell decides no permission |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints and announcements; §3.3 and §10 OS-aware guide routing and the toggle opening the service-returned pane |
| `docs/ui/UI-DESIGN-SYSTEM.md` | colour, typography, spacing, radii, materials, the icon map and motion |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with its stable key, context and plural rules; the OS-variant onboarding copy and accessibility labels (below macOS 27.3 legacy Accessibility pane; macOS 27.3 and later `+` → Choose App per-app scoping; never Bypass System Protections) |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height and scroll policy |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting, and extensible localisation (English ships; the language picker appears when more than one localization is present) |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed gaps, their decisions and the residual open items; the §4 macOS 27.3 permission-flow follow-up closed by RD-21/RD-22 with the control ids unchanged (121 after RE12 `RT164`, 2026-12-28) |
| `docs/ui/UI-PLATFORM-SEAM.md` | the portable-versus-macOS-only seam row by row |

## Mission

**Outcome.** A user opens the panel from the menu-bar status item, sees the dashboard, reaches every
frozen route and returns with Back, completes the two-step permission onboarding with the OS-aware
guide variant returned by the service (legacy Accessibility pane below macOS 27.3; `+` → **Choose
App** under Privacy and Security → System and App Protection Override on macOS 27.3 and later; never
Bypass System Protections) and lands back on the route that raised it, sees the operation preview in
waiting/live/unavailable, and can read a presentation-only browser route and a read-only security
posture. Every frozen test id is an accessibility identifier, the snapshot suite pins all nine routes,
and the shell stays within the ~3,000-line design goal tracked in review (not a gate) with no tool or observation logic.

**Deliverables, in order.**

1. **`RT59` — Shell skeleton and navigation core** (`RFR-11`, `ui10_presenter_and_status_item`;
   `R-80`, `R-82`, `R-90`, `R-93`). Acceptance: click toggles the panel with no dropdown; a fake service
   drives status; reconnects use bounded backoff; no tool logic and no service-state write; the
   ~3,000-line design goal is tracked in review (not a gate); `chrome.*` ids are host-owned and never registered per route, and `chrome.toggle-theme`
   never exists as a screen control (`G-12`).

   **UI contract:** `docs/ui/UI-BEHAVIOUR.md` (panel focus and keyboard behaviour);
   `docs/ui/UI-GEOMETRY.md` §5 (panel sizing, anchoring and non-activation);
   `docs/ui/UI-PLATFORM-SEAM.md` (the status item is macOS-only).
2. **`RT60` — Route registry and frozen identity** (`ui01`–`ui11` identity,
   `ui11_route_stack_heights`; `R-80`, `R-81`, `R-87`, `R-92`). Acceptance: every frozen id across the nine routes (120 at the 1.0 lock, 121 after RE12 `RT164`, 2026-12-28) is an accessibility identifier; the nine titles match the registry and route 04 is **"Browser bridge"**
   (`F-1`); the registry is generated, never hand-edited; the identity tests pass; the `U-46` fixture
   `fixtures/kimicu-0.7.10/ui/panel-navigation.json` records the case names and heights, and its SHA-256
   is entered in `fixtures/kimicu-0.7.10/manifest.json` for `scripts/fixtures-verify.sh`.

   **UI contract:** `docs/ui/UI-INVENTORY.md` (frozen ids, roles and copy keys);
   `docs/ui/UI-GEOMETRY.md` (per-route height); `docs/ui/UI-LOCALISATION.md` (copy-key and plural rules).
3. **`RT61` — Dashboard route** (`ui01_panel_dashboard`; `R-83`). Acceptance: twenty-six frozen controls at the 1.0 lock (27 after RE12 `RT164` adds `quit`, 2026-12-28);
   the security line renders the loopback/no-cloud copy; `status.get` is requested on open and after an
   action, never while hidden.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` (`status.get` and the shell-never-writes rule);
   `docs/ui/UI-COPY-DECK.md` (dashboard strings); `docs/ui/UI-DESIGN-SYSTEM.md` (dashboard tokens and
   icons).
4. **`RT62` — Computer apps route** (`ui02_computer_apps`, `ui12_desktop_access_toggle`; `R-84`,
   `R-73`, `R-94`). Acceptance: the toggle reflects the service truth and renders a typed write error;
   the shell never decides a permission; no unregistered id.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` (`desktop_access.set` binding);
   `docs/ui/UI-COPY-DECK.md` (warning and permission-row copy);
   `docs/ui/UI-GAP-REGISTER.md` (the Computer apps route-root and permission-row decisions).
5. **`RT63` — Onboarding route** (`RFR-11`: `ui03_permissions_onboarding`,
   `ui13_permission_guidance` — shell half; `R-70`, `R-72` amended by RD-21/RD-22, `R-82`). Acceptance (tests first, Red → Green →
   Refactor, owner `tdd-swift-writer`, frozen control ids): `ui03_permissions_onboarding` is green and
   `ui13_permission_guidance` is listed in the PR with its RE7 half named; the 0.5 s/240 s waiter is
   rendered, not reimplemented (no `Timer`, no sleep loop in Swift); the OS-aware guide variant and
   pane come from the service via `permissions.guide` and the shell renders them — below macOS 27.3
   the legacy Accessibility pane, on macOS 27.3 and later Privacy and Security → System and App
   Protection Override with `+` → **Choose App** for the signed Anton-CU app (per-app scoping), never
   instructing, requesting or requiring Bypass System Protections; the guide returns to its origin
   and a missing permission is named without a crash; `G-13` auto-opens the card once per install when
   a required permission is missing, dismissal writes `onboarding.completed` to `UserDefaults`, and a
   second launch does not open it. `DESIGN.md` Q15: no invented pane URL or scope-probe API.

   **UI contract:** `docs/ui/UI-BEHAVIOUR.md` §3.3 and §10 (focus, VoiceOver and OS-aware guide
   routing for the card); `docs/ui/UI-COPY-DECK.md` (OS-variant permission copy and accessibility
   labels, never Bypass wording); `docs/ui/UI-DATA-MAP.md` (`permissions.guide` variant binding);
   `docs/ui/UI-GEOMETRY.md` (card size); `docs/ui/UI-GAP-REGISTER.md` §4 (closed by RD-21/RD-22, control
   ids unchanged; 121 after RE12 `RT164`, 2026-12-28).
6. **`RT64` — Agent connections route** (`ui05_agent_connections`; `R-74`, `R-86`). Acceptance: the
   copied block matches the shipped front-end invocation; the connect switch is copy-only and never
   writes config (Q12, amended by RD-15: the Dashboard `Use Safari MCP` toggle is the only writer).

   **UI contract:** `docs/ui/UI-INVENTORY.md` (agent rows and ids); `docs/ui/UI-COPY-DECK.md`
   (copied block and labels); `docs/ui/UI-DATA-MAP.md` (copy-only, never writes config).
7. **`RT65` — Browser bridge route, presentation only** (`ui04_browser_bridge_presentation_only`;
   `R-85`). Acceptance: 19 route-04 controls, including the display-only Safari setup card
   (`safari-support`, `safari-setup-steps`, `copy-safari-setup`) that points at Apple's
   `safaridriver --mcp` and is not wrapped by Anton-CU; the card has four steps (developer features,
   **Allow remote automation and external agents**, the `--mcp` client entry, then quit Safari fully
   with Cmd+Q and reopen it once after enabling); a static test proves no install, poll,
   WebSocket or network call; the browser route always renders `not-installed`, reads no bridge status
   file and never polls (fallback (a), closed by RE12 `RT166`, 2026-12-28).

   **UI contract:** `docs/ui/UI-INVENTORY.md` (19 route-04 controls); `docs/ui/UI-COPY-DECK.md`
   (Safari setup card copy); `docs/ui/UI-GAP-REGISTER.md` (the route-entry, security-line and
   update-id decisions).
8. **`RT66` — Proposal routes** (`ui08_settings_updates`, `ui09_security_local_only`; `R-89`).
   Acceptance: the six update states render; the security screen is read-only and cites no live network
   state; route 09 is reachable; the language picker (`choose-language`) is visible only when more than
   one localization is present, hidden with English only, and persists the choice shell-locally via
   `host:set-language`.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` (`update.check` and status bindings);
   `docs/ui/UI-COPY-DECK.md` (the six update states).
9. **`RT67` — Operation preview route** (`ui07_operation_preview`; `R-88`, `R-46`). Acceptance: a
   missing frame renders `unavailable`, not a stale image; retry issues one request and does not poll;
   the paused surface uses the registered `preview-paused` container and never aliases the live preview.

   **UI contract:** `docs/ui/UI-GEOMETRY.md` (preview size and clamping);
   `docs/ui/UI-DATA-MAP.md` (`preview.get`); `docs/ui/UI-COPY-DECK.md` (preview states and the
   local-only caption); `docs/ui/UI-DESIGN-SYSTEM.md` (preview materials).
10. **`RT68` — Shell snapshot suite and contract gates** (`ui01`–`ui09` snapshots including
    `ui06_recording_hud_route`, drift, static scan; `R-91`, `R-92`). Acceptance: nine
    structure snapshots green on the macOS runner (rendered `identifier|role` lines from the
    independent registry compared byte-for-byte at the fixture size; frames measured from the
    rendered rows asserted at run time inside the frozen route bounds and ordering, never
    byte-pinned across OS/Xcode versions — `docs/DESIGN.md` §8.3); a changed id fails both the snapshot and the registry check; the
    ~3,000-line budget is a design goal tracked in review (not a gate); a static check finds no tool or observation logic; animation uses only
    the `Motion` tokens of `docs/ui/UI-DESIGN-SYSTEM.md` §6 behind an `accessibilityReduceMotion` gate,
    and a static test fails on a numeric animation duration outside the tokens; `chrome.*` ids stay
    host-owned and `chrome.toggle-theme` is never a screen control.

    **UI contract:** `docs/ui/UI-INVENTORY.md` (id set); `docs/ui/UI-BEHAVIOUR.md` (a11y assertions);
    `docs/ui/UI-DESIGN-SYSTEM.md` (snapshot structure); `docs/ui/UI-LOCALISATION.md` (copy-key drift).
11. **`RT107` — Agent registry, detection and ownership resolution** (`agentconfig::detect_and_resolve`;
    `R-116`). Port the source's three detection signals (Claude Code, Codex, Gemini) and add Kimi Code
    as a fourth. Acceptance: the three ported signals still detect their hosts; an absent host is
    skipped; a differing user entry is `conflict` and never rewritten.

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (detected-agent state);
    `docs/ui/UI-INVENTORY.md` (the agent rows and ids).
12. **`RT108` — Claude Code adapter** (`agentconfig::claude_code`; `R-117`, `R-118`). Acceptance:
    `claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`; remove only when `get`
    matches what Anton-CU wrote.

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (toggle state); `docs/ui/UI-COPY-DECK.md`
    (conflict and refusal copy).
13. **`RT109` — Codex adapter** (`agentconfig::codex`; `R-117`, `R-118`). Acceptance: `toml_edit` keeps
    unrelated content; `enabled = false` is the soft off.

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (toggle state); `docs/ui/UI-COPY-DECK.md` (soft-off copy).
14. **`RT110` — Gemini adapter** (`agentconfig::gemini`; `R-117`, `R-118`). Acceptance: JSONC comments
    preserved; no `type` field; an untrusted folder is refused with no partial write.

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (toggle state); `docs/ui/UI-COPY-DECK.md`
    (untrusted-folder refusal).
15. **`RT111` — Dashboard toggle, admin surface and status line** (`mcp.safari.get`/`set`, the two
    `ui01` ids; `R-116`, `R-119`). Acceptance: off by default; off writes nothing; the status names both
    Safari pane labels.

    **UI contract:** `docs/ui/UI-INVENTORY.md` (the two `ui01` ids);
    `docs/ui/UI-DATA-MAP.md` (`mcp.safari.get`/`set`); `docs/ui/UI-COPY-DECK.md` (status line).
16. **`RT112` — Journal, rollback, conflict and Q12 acceptance** (`agentconfig::journal_rollback_conflict`;
    `R-118`, `R-119`). Acceptance: a read-back mismatch rolls back; a conflict leaves the user file
    untouched; the journal is 0600 with no secrets.

    **UI contract:** `docs/ui/UI-COPY-DECK.md` (conflict diff and refusal);
    `docs/ui/UI-GAP-REGISTER.md` (the conflict-diff display decision, `RC-02`).
17. **`RT113` — Safari automation probe** (`safari_automation::probe`, `mcp.safari.check`,
    the two `ui01` automation ids; `R-120`). Acceptance (amended 2026-12-31 zero-FDA): the probe is
    FDA-free and never reads the WebDriver plist or Safari container prefs; startup stderr
    not-configured/`--enable`/authentication or the `Allow remote automation` gate renders
    `Disabled`; a session id renders `Enabled`; a timeout renders `Unknown`, never `Disabled` (a
    running Safari can accept the request and stall ~30 s); the probe uses an explicit free loopback
    port, deletes the session, always terminates the driver and never runs `safaridriver --enable`;
    the status is independent of the toggle. (Superseded: the missing/`false` plist hint rendering
    `Not verified`.)

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (`mcp.safari.check`);
    `docs/ui/UI-COPY-DECK.md` (the five status strings).
18. **`RT114` — Kimi Code adapter** (`agentconfig::kimi_code`, `agent-kimi` / `toggle-agent-kimi`;
    `R-117`, `R-74`). Acceptance: only `$KIMI_CODE_HOME/mcp.json` or `~/.kimi-code/mcp.json` is written;
    the merge emits no `type`/`transport` and preserves every sibling server; an unparsable or untrusted
    file is refused with no partial write; the UI says to start a new Kimi Code session.

    **UI contract:** `docs/ui/UI-DATA-MAP.md` (Kimi Code row state);
    `docs/ui/UI-COPY-DECK.md` (new-session instruction).
19. **`RT115` — Safari setup dialog and Restart dialog** — **superseded 2026-12-31 by the zero-FDA
    Safari setup design (do NOT implement `webdriver::write_and_restart_state`, `mcp.safari.enable`,
    Full Disk Access or `webdriver_plist_denied`).** Current scope: the local Dashboard
    `safari-setup-dialog` (`open-safari-setup`/toggle, `safari-automation-steps`,
    `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`,
    `close-safari-setup`, `safari-setup-done` → local Restart Safari dialog; `R-119`, `R-121`); the
    Browser bridge Safari card adds `open-safari-settings`, `safari-driver-optional`,
    `copy-safaridriver-enable` and 5 steps; `toggle-safari-mcp` calls `mcp.safari.set` only.
    Acceptance: the setup dialog shows the 3 manual Safari Settings steps and the optional copy-only
    `/usr/bin/safaridriver --enable`; `copy-safaridriver-enable` copies the literal and never opens
    Terminal or runs the command; `safari-setup-done` opens the local Restart Safari dialog (Later /
    Check Again / Open Safari; Check Again reads the launch date only); Anton-CU never quits Safari
    itself, never uses `sudo`, and no plist is read or written. `scripts/enable-safari-mcp.sh` is
    rewritten no-FDA (explicit-port probe; interactive `enable` can run `/usr/bin/safaridriver
    --enable`; no plist read/write).

    **UI contract:** `docs/ui/UI-COPY-DECK.md` (dialog buttons); `docs/ui/UI-BEHAVIOUR.md` (dialog
    focus); `docs/ui/UI-PLATFORM-SEAM.md` (no Full Disk Access; the optional command is copy-only).

**Task acceptance — required negative/error matrix.** Every route test includes at least one refusal,
absence or failure path; a route with no negative case is not done (sheet §4).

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

**Epic exit.** Phase 6 Exit (`docs/PROJECTPLAN.md` §3 Phase 6): nine route snapshot tests green; every
frozen test id an accessibility identifier; one accessory app with one status item, no Dock icon, no
dropdown; the browser route performs no install/poll/WebSocket/network call; onboarding completes two
steps, renders the OS-aware guide variant from `permissions.guide` (legacy Accessibility pane below
macOS 27.3; `+` → **Choose App** under Privacy and Security → System and App Protection Override on
macOS 27.3 and later; never Bypass System Protections, RD-21/RD-22) and returns; the ~3,000-line
design goal is tracked in review (not a gate) and the shell has no tool or observation logic; `U-46` is
closed by `RT60`/`RT68`; the `Use Safari MCP` toggle is off by default, writes only detected agents
through the adapters, refuses conflicts with a diff, and never overwrites a user entry (`RT107`–`RT115`);
updated 2026-12-31 (zero-FDA revision): the toggle calls `mcp.safari.set` only and opens the local
`safari-setup-dialog` when automation is not enabled; there is no Safari plist write, no Full Disk
Access probe and no `mcp.safari.enable`; `safari-setup-done` opens the Restart Safari dialog locally
(`RT115` updated/superseded); the `Safari automation` line reports the five states from a
user-initiated FDA-free probe and never shows a missing value as off (`RT113`). RE11 verifies that this prompt cites all ten `docs/ui/` contract
documents by review; there is no automated docs gate (removed 2026-12-21).

**Entry condition.** Phase 5 Exit has passed and `Gate success` is green on `main`; `apps/AntonCU`
exists from RE1 and builds for `arm64-apple-macos14.0`; `docs/spikes/02-ui-shell-boundary.md` is PASS;
`mockups/src/screens/control-spec.json` is frozen and `node scripts/gen-ui-registry.mjs --check` exits 0. If
any of these is false, stop and report it — do not create the missing upstream artifact inside this
epic.

## Rules of engagement

- **Plan mode first.** Before the first edit, write a plan containing: the nine-route table (route →
  Swift file → parity test name), the `U-46` fixture measurement method, the snapshot file names and
  format, the exact list of OPEN resolutions you intend (with the option each one takes), and the
  order in which `RT59`–`RT68` and `RT107`–`RT113` will land. Land `RT59`→`RT60` first: the presenter
  and the route enum are prerequisites for every view; land `RT107` before the four adapters, land
  `RT114` after `RT110`, and land `RT113`/`RT115` after `RT111` so the automation line and the restart
  dialog sit beside the toggle they must not be confused with.
- **Topic branch:** `topic/re6-menu-bar-app`, cut from `main` after Phase 5 Exit. One PR for the epic;
  squash-merge; delete the branch; never commit to `main`.
- **Per-task agent tag.** `RT59`–`RT68` carry `Agent: tdd-swift-writer`; `RT107`–`RT115` carry
  `Agent: tdd-rust-writer`, with the Swift halves of `RT111`, `RT113` and `RT115` tagged to
  `tdd-swift-writer` in the task log. Keep one writer inside `apps/AntonCU` at a time. Parallelism is
  allowed only across disjoint units — here, a Rust crate while the Swift writer works; never two
  writers in the same Swift file.
- **`OPEN:` handling.** The sheet's §12 lists `RE6-O1`–`RE6-O6`. `RE6-O1` (route heights and case
  names), `RE6-O2` (PARITY §9 paths and the `ui13` split), `RE6-O3` (the `open-security` entry),
  `RE6-O5` (the MCP JSON block shape) and `RE6-O6` (no service push channel) are **resolved**:
  heights come from the measured mockups and `docs/ui/UI-GEOMETRY.md`; `RE6-O2` is resolved by option
  (a) as recorded in the sheet §12 (2026-12-26): every `RFR-11` Swift shell parity row (`ui01`–`ui13`,
  with `ui12`'s toggle integrated across `ComputerAppsView.swift` and `cu-core/src/access.rs`) cites its
  Swift file under `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/`, while the Rust-only `ui14` row
  cites `cu-core/src/access.rs::DesktopAccessFile`; tests live in
  `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/`, and `ui13` keeps its integration half with
  `RT71`; `open-security` is registered on `08-settings-updates` so no control id is minted here;
  `RE6-O5` is resolved by option (a) as recorded in the sheet §12 (2026-12-26): one generic block
  built from `Bundle.main.bundleURL`, landed as `AgentConnectionsModel.mcpBlock` in `AgentsView.swift`;
  and the panel opens only from the status item and the shell's own actions. **`RE6-O4` is closed
  (RE12 `RT166`, 2026-12-28; owner decision 2026-12-27): fallback (a)** — the browser route always
  renders `not-installed`, reads no bridge status file, and never polls (RD-10; sheet §12). All six
  `RE6-O1`–`RE6-O6` are resolved; an OPEN is never closed by silence.
- **`BLOCKING:` handling.** If a decision or dependency cannot be resolved from the repo (for example
  `scripts/fixtures-verify.sh` is absent, so Phase 0 Exit is not proved), stop, leave the branch green at
  the last completed task, and report the exact line — never guess, stub or park it.
- **Do not invent APIs.** Mirror the platform and the source names exactly: `MenuBarExtra` with
  `.menuBarExtraStyle(.window)` (spike 02), `NSPanel`, `NSHostingView`, `NSWorkspace.shared.open`,
  `NSPasteboard`, `Bundle.main.bundleURL`; the wire stays snake_case (RD-5A); the admin op names are
  exactly those in `ARCHITECTURE.md` §4.2; every control id and a11y string is copied verbatim from
  `mockups/src/screens/control-spec.json` / `docs/ui-control-registry.json`. No invented control id, no
  invented route, no invented admin op, no invented state name. The guide variant and pane come from
  the service via `permissions.guide`; invent no System and App Protection Override deep link and no
  scope-probe API (`DESIGN.md` Q15), and never instruct, request or require Bypass System Protections
  (RD-21/RD-22).
- **Change control.** A scope change updates `docs/PROJECTPLAN.md` and the design decision list in the
  same PR. No new `RT` id is minted: a genuinely new task would take a letter suffix on the affected
  task with the next free trace number only if a new `RFR` were ever added — no existing id is
  renumbered.

## Development standards

- **Toolchain.** Swift 6.4.2, arm64 only; the RD-20 adopted golden host is macOS 27.3 (build 26C60),
  arm64, while macOS 14 remains the deployment floor. The package declares `platforms: [.macOS(.v14)]` and CI
  builds it with `swift build --package-path apps/AntonCU --arch arm64` (`CI-AND-RELEASE.md` §4.1
  step 9); the macOS-14 floor is the one the spike proved with `-target arm64-apple-macos14.0`. The
  exact Xcode build, `swiftformat` and `swiftlint` versions are `OPEN: RE1`; read them from
  `.github/workflows/ci.yml` and quote them — never guess a version (`CI-AND-RELEASE.md` §2.2).
- **Formatting and lint.** `swiftformat --lint apps/AntonCU` and
  `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU` must be clean; `--strict` makes a warning fatal. A
  `// swiftlint:disable` needs a one-line reason (`local-development.md` G-2).
- **No unsafe idioms.** No force unwrap (`!`), no `try!`, no `as!`, no `fatalError`, no
  `preconditionFailure` on a user-reachable path. Errors are typed `enum …: Error` values mapped from
  the service's `error_code`; never string-match error prose.
- **Panics.** The Rust rule is `#![forbid(unsafe_code)]`, no `unwrap`/`expect`/`panic` in library code;
  its Swift equivalent here is the ban above. A crash on a missing permission, a nil frame or a dropped
  socket is a defect.
- **Async boundary.** One main actor for views and windows, one `UDSClient` actor for the socket, UI
  never blocks on the socket (`DESIGN.md` §3.4). No `Timer` or `DispatchQueue` loop for service state;
  view-model clocks are injected so tests are deterministic.
- **Presentation only.** No `AXUIElement`, `AXIsProcessTrusted`, `CGEventPost`, `CGDirectDisplay`,
  `SCStream`, `NSXPCConnection`, `URLSession`, `NWListener`, `NWConnection` in `apps/AntonCU` (RD-3,
  RD-7, `R-90`, `R-115`). Probe and TCC waits are the service's admin ops (`RT71`, RE7); the shell
  renders the service-returned `permissions.guide` variant and pane, decides no permission, never
  instructs, requests or requires Bypass System Protections (RD-21/RD-22), and invents no System and
  App Protection Override deep link or scope-probe API (`DESIGN.md` Q15).
- **No service-state write.** No `FileManager` write under
  `~/Library/Application Support/AntonCU/`; launch-at-login and the menu-bar icon go through
  `settings.get`/`settings.set` (RD-4A, `R-94`). View state may use `UserDefaults`; service state may
  not.
- **Dependencies.** No third-party Swift package. If one is ever required: library first, an exact pin,
  promoted on first use, and an RD recorded in `ARCHITECTURE.md` in the same PR. Rejected here: a
  snapshot/pixel-testing library (pixels are host-specific, `DESIGN.md` §8.3), any networking library
  or framework, an in-process engine, a second protocol, a webview.
- **TDD placement and naming.** Tests live in `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/`; a parity row's
  `target_tests` name (`ui01_panel_dashboard`, …) is the exact Swift test function name; `swift test`
  runs the whole target unfiltered, so the name is visible in the gate output. The PARITY selector
  `-P <tier>: ui::<name>` is a Rust nextest filter; for Swift the binding is the function name plus the
  unfiltered run.
- **Security.** Never log a token, a user-content string, a window title or clipboard content; the
  preview frame is memory-only and dropped on close (`R-46`). The client reads `runtime.token` only to
  complete `hello`; it is never copied into a view, a log or an error message.
- **Copyright.** Match the header convention RE1 establishes for `apps/AntonCU`; do not invent a new
  one.

## Validation gate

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

**Gate notes.** The block is copied verbatim from `docs/CI-AND-RELEASE.md` §4.1; a defect in the
canonical block is fixed in that document's own PR, never in this prompt. `scripts/fixtures-verify.sh` is
Phase 0's artifact and exists by Phase 6; if it is absent, stop with `BLOCKING: scripts/fixtures-verify.sh
absent — Phase 0 Exit not proved`. App assembly/signing runs only in release.yml build-sign (RE9); the
merge gate does not call release-macos.sh, so step 9 has no assembly line for this epic to protect. The
`cargo` steps run because the workspace exists from RE1; a Rust failure is an upstream regression, not
something to fix by touching a crate in this epic.

## Definition of done

- All nineteen tasks are done, each with its named test in the suite and green; the PR lists every
  `RT59`–`RT68` and `RT107`–`RT115` with its test name and evidence.
- Every parity row this epic owns reads `match`, each citing its fixture and its test:
  `ui01_panel_dashboard`, `ui02_computer_apps`, `ui03_permissions_onboarding`, `ui05_agent_connections`,
  `ui07_operation_preview`, `ui08_settings_updates`, `ui09_security_local_only`,
  `ui10_presenter_and_status_item`, `ui11_route_stack_heights`; `ui04`
  reads `fixed` citing `D-09`/RD-10. `ui06_recording_hud_route`'s identity/layout is pinned here; its
  floating-pill behaviour is `RT85`'s in RE8 and the PR says so. `ui11` moves
  `unverified → match` only with the `U-46` fixture committed and the test green.
  `ui13_permission_guidance`'s shell half is proven here, including the OS-aware guide variant
  rendered from `permissions.guide` (RD-21/RD-22, never Bypass System Protections); its integration
  half is `RT71`'s and the PR says so. `ui14_desktop_access_file` is `RT72`'s and is not claimed.
  `ui12_desktop_access_toggle` is rendered here by `RT62`, but its row flips `unverified → match` in RE7
  with `RT72`; this epic does not claim the flip.
- The Rust workspace coverage floor is green: **90% line and 90% branch, non-zero counts, never
  excluded beyond `src/main.rs`, never lowered, never vacuous**. The Swift suite reports a non-zero
  test count (nine snapshots plus identity, drift and static tests).
- The full §7 gate is green, including the epic-specific assertions.
- The three UI doc gates are green: `node scripts/gen-ui-registry.mjs --check`,
  `bash scripts/capture-mockups.sh` (18 screenshots, zero console errors)
  and `node scripts/measure-mockups.mjs --check`.
- `apps/AntonCU/README.md`, if RE1 created one, lists the nine routes and the local build/test commands;
  no new README is invented otherwise.
- No `BLOCKING:` line is open; every `OPEN:` (`RE6-O1`–`RE6-O6`) is resolved with its choice, evidence
  and any contract update in the PR.
- No deferred-work marker, `FIXME`, `fatalError`, `try!`, force unwrap or disabled lint remains in the
  merged shell; `swiftlint --strict` is the proof.

## Finish

Hand back, in this order:

1. **Branch and PR:** `topic/re6-menu-bar-app` and the PR link; the head SHA that was green and the
   `Gate success` check URL for it — a green claim without the URL is not evidence.
2. **Pinned toolchain:** the Rust nightly date (`nightly-2026-12-01`), the Swift version (6.4.2), and
   the Xcode/`swiftformat`/`swiftlint` versions quoted from `.github/workflows/ci.yml` (each is
   `OPEN: RE1` — if the workflow does not pin one, report that, do not guess).
3. **Stable seams:** the nine route cases, the a11y helper, `UDSClient`'s public surface, and the
   snapshot format — the things subsequent epics (`RT85` HUD, `RT95` update UI) build on without
   changing an id.
4. **Parity evidence:** per row, the fixture path plus the test name and its result; the `ui11` flip
   and the `U-46` fixture hash; `ui13`'s split, `ui12`'s RE7 ownership and `ui14`'s non-ownership stated.
5. **Coverage:** the line and branch percentages with their raw counts from
   `target/coverage-summary.json`; a percentage without its counts is not evidence, and a non-zero test
   count for the Swift suite.
6. **OPEN decisions:** `RE6-O1`, `RE6-O2`, `RE6-O3`, `RE6-O4`, `RE6-O5` and `RE6-O6` as resolved with
   their decided option (the `RE6-O2` and `RE6-O5` dispositions are recorded in sheet §12); `RE6-O4`
   is closed by fallback (a) (RE12 `RT166`, 2026-12-28; owner decision 2026-12-27): render
   `not-installed` unconditionally, read no bridge status file, no poll (sheet §12).
7. **Or,** if you had to stop: the exact `BLOCKING:` line, the last green commit, and what remains
   untouched. Nothing is parked.
