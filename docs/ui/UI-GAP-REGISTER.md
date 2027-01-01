# Anton-CU UI gap register

**Status:** frozen. This register closes the thirteen points the previous UI contract left unfrozen:
nine id-level gaps (`G-01`–`G-09`), two route entries the shell was told to invent (`G-10`,
`G-11`), the host-owned chrome that existed only in prose (`G-12`), and the one behaviour the prose
deferred (`G-13`). Every decision below is already in the source of truth,
[`../../mockups/src/screens/control-spec.json`](../../mockups/src/screens/control-spec.json), and in
the generated [`UI-INVENTORY.md`](UI-INVENTORY.md). This document records *why* each id exists, so a
later reader does not relitigate it.

The rule for reading the tables: an id is **registered** (it has a screen-scoped control row and an
`anton-cu.<id>` accessibility identifier) or **host-owned** (it is chrome, outside the per-screen
registry). There is no third state. A control may be disabled or hidden at runtime; it never loses
its id.

## 1. The thirteen gaps

| Gap | Gap as observed | Observed id(s) | Decision | Closure | Evidence | Gate |
|---|---|---|---|---|---|---|
| `G-01` | The dashboard's agent-connections entry is rendered but unregistered. | `open-agent-connections` | Promote. It is a real navigation control, not copy. | Registered on `01` (row 19), `nav:agent-connections`, copy `panel.open-agent-connections`. | `01-panel-dashboard.tsx`; §6 row 1. | A, C |
| `G-02` | The dashboard renders agent rows but registers only their switches. | `agent-claude`, `agent-codex`, `agent-gemini`, `agent-kimi` | Promote the four containers on `01`, reusing the ids already frozen on `05`. The row is the snapshot-asserted container; the switch is its child. | Registered on `01` rows 11, 13, 15, 17, interleaved with their `toggle-agent-*` switches. | `01-panel-dashboard.tsx:182,190,198,206`; `components/ui.tsx:252` (`agent-<name>`); §6 row 2. | A, C |
| `G-03` | The Computer apps Screen Recording row is rendered but unregistered; only its button is. | `permission-screen-recording` | Promote the row, as Accessiblity and Input Monitoring already are. | Registered on `02` (row 5), display-only, states `Granted` / `Missing`. | `02-computer-apps.tsx:96`; §6 row 3. | A, C |
| `G-04` | The shared local-only line is a registered id on `01` and an unregistered one on `02` and `04`. | `security-line` | Promote per screen. One shared component, three screen-scoped ids; never chrome. | Registered on `02` (row 10) and `04` (row 18); `01` row 2 unchanged. Copy differs per route. | `components/ui.tsx:275-288`; `02-computer-apps.tsx:167`; `04-browser-bridge.tsx`; §6 rows 4 and 9. | A, B, C |
| `G-05` | The onboarding card's permission rows are unregistered. | `onboarding-permission-accessibility`, `onboarding-permission-screen-recording` | Promote both. (The earlier optional Full Disk Access row, `onboarding-permission-full-disk-access`, was removed by the zero-FDA Safari setup revision on 2026-12-31; see §2.) | Registered on `03` rows 4 and 5; the card reports the two promptable TCC permissions, Accessibility and Screen Recording, with no Full Disk Access row. | `03-permissions-onboarding.tsx:60,67`; §6 rows 5–6; flow 5.2 step 3. | A, C |
| `G-06` | Each route footer invented its own update id. | `check-updates-browser` (04), `check-updates-agents` (05) | One id everywhere: `check-updates`. The ghost ids are deleted from the markup, not aliased. Net +2 registrations of an existing name. | Registered on `04` (row 19) and `05` (row 16); `01` row 26 and `02` row 11 already had it. | `04-browser-bridge.tsx:51`; `05-agent-connections.tsx:52`; §6 rows 7 and 10. | A, C |
| `G-07` | The paused secondary preview's container is unregistered, and §5.4 told the shell to reuse the live window's ids. | `preview-paused` | Register the container. Aliasing two surfaces to one id makes the paused card indistinguishable from the live preview in a snapshot. | Registered on `07` (row 8), after `preview-retry-paused`; supersedes §5.4 item 4. | `07-operation-preview.tsx:173`; §6 row 11. | A, C |
| `G-08` | The About/provenance row is unregistered. | `provenance-row` | Promote. It is the version string the update story needs on screen. | Registered on `08` (row 10), between `privacy-loopback` and `open-security`, display-only. | `08-settings-updates.tsx:169`; §6 row 12. | A, C |
| `G-09` | The Computer apps route has no registered root control, unlike every other route. | `computer-apps` | Register the route root. | Registered on `02` row 1, copy `computer-apps.title`. | `02-computer-apps.tsx:21`; §4.2 table omitted it. | A, C |
| `G-10` | No registered control opens `02` or `04` from the dashboard; the shell was told to invent row activation. | `open-computer-apps`, `open-browser-bridge` | Two trailing icon buttons on the rows they open; no hidden gesture, no invented activation. | Registered on `01` rows 4 and 6, `nav:computer-apps` and `nav:browser-bridge`. | `01-panel-dashboard.tsx`; §5.1 step 3; §6 "Other route-entry gaps". | A, C |
| `G-11` | `09` has no navigation control at all, so the route was reachable only from tests. | `open-security` | One row inside the `08` Privacy card. Not a tenth screen, not a tab, not a menu-bar item. | Registered on `08` row 11, `nav:security`, copy `settings.open-security`. | `08-settings-updates.tsx:155`; §5.5 item 1; §6 "Security & privacy (09)". | A, B, C |
| `G-12` | Shared chrome (menu bar, back, theme toggle, status item, recording start, floating HUD and preview hosting) was described only in prose. | `menu-bar`, `panel-back`, `toggle-theme`, `status-item` | Declare host-owned chrome in the spec, so the shell has one written answer for each surface it must not register per screen. | `control-spec.json` → `chrome[]`: `chrome.menu-bar`, `chrome.panel-back`, `chrome.toggle-theme`, `chrome.status-item`, `chrome.recording-start`, `chrome.hud-host`, `chrome.preview-host`. | `control-spec.json` chrome section; `components/ui.tsx`; `App.tsx`; §5.3 item 1 (no start control); §5.1 items 4–5. | A, B |
| `G-13` | Whether the onboarding card opens by itself on first launch was an explicitly open design question. | none (behaviour, no control) | Auto-open **once per install**, after first launch, when a required permission is missing. The auto-open shows the **card only** — it never opens System Settings or the guide panel at launch (2026-12-31). The completion flag is `onboarding.completed` in `UserDefaults` (bundle domain), written when the card is applied **or** dismissed. Manual entry stays `grant-permissions`. | Declared host-owned behaviour: flow 5.2 step 0 and the behaviour document; no control, no id, no `onboarding-open`. The guide panel is shown only on explicit user action. | §5.2 entry-points paragraph; flow 5.2; `OnboardingRouteTests` injects the flag. | E, F |

`chrome.panel-back` covers the shared back affordance on every pushed route; `chrome.toggle-theme` is
gallery review chrome and must never exist in the shell; `chrome.status-item` is the `NSStatusItem`
whose click toggles the panel; `chrome.recording-start` exists so nobody invents a `start-recording`
id; `chrome.hud-host` and `chrome.preview-host` are why `06` and `07` are floating surfaces and not
entries in the route stack.

### Why a mockup-only id was a gap

None of the id families in [`../UI-CONTRACT.md`](../UI-CONTRACT.md) §6 was cosmetic. An id that
exists in the markup but not in the registry cannot be snapshot-asserted, cannot be found by an
accessibility audit, and cannot be cited by a data-map row. The shell then either invents a different
id — breaking the snapshot before it is written — or ships the surface unasserted. The previous
contract recorded the divergence and told the shell to guess at the entry control; this freeze
removes the guess.

Three of the thirteen resolve the other way, and that is deliberate: `G-12` (chrome) and `G-13`
(first-run behaviour) have no per-screen control to add, and the recording-start absence inside
`G-12` is a *prohibition*, not an omission. Writing them down as chrome entries and a behaviour rule
is the closure; adding an id there would be the defect.

The origins stay honest. Of the 19 new rows, fourteen are `structure` — the layout is recovered, the
copy is design — and five are `proposal`: `security-line` on `02` and on `04`, `provenance-row`,
`open-security` and `choose-language` on `08`. `choose-language` is a proposal addition, not one of
the thirteen gaps; §2 counts it so the delta reconciles to 120. None is `evidence`, and `G-13` is a
design decision in the same sense: the card's contents are recovered, the first-run rule is not. Do
not describe it as recovered behaviour.

## 2. Count delta

| Screen | Registered now | Added | Closed by |
|---|---|---|---|
| `01-panel-dashboard` | 26 | +7 | `G-01`, `G-02` (×4), `G-10` (×2) |
| `02-computer-apps` | 11 | +3 | `G-03`, `G-04`, `G-09` |
| `03-permissions-onboarding` | 9 | +2 | `G-05` (×2) |
| `04-browser-bridge` | 19 | +2 | `G-04`, `G-06` |
| `05-agent-connections` | 16 | +1 | `G-06` |
| `06-recording-hud` | 7 | 0 | — |
| `07-operation-preview` | 8 | +1 | `G-07` |
| `08-settings-updates` | 11 | +3 | `G-08`, `G-11`, language picker |
| `09-security-local-only` | 13 | 0 | — |
| **Total** | **120** | **+19** | **101 → 120** |

**2026-12-28:** RE12 `RT164` adds the additive 121st control `panel-dashboard.quit` on `01`
(`01` now has 27 controls); the freeze delta above is kept as history at the 1.0 lock.

**2026-12-31 (permission guide):** the oracle-style permission guide adds nine additive controls on
`03-permissions-onboarding` — `guide-close`, `guide-step-accessibility`, `guide-step-screen-recording`,
`guide-step-done`, `guide-hint`, `guide-app-drag`, `guide-app-choose`, `guide-status`,
`permissions-apply` — so `03` goes from 9 to 18 controls and the registry from 121 to **130
controls** (9 screens). `CopyKeys.all.count` was **318** at that change; the deck and the generated
catalog agreed (Gate L1 empty diff). The guide changes no pre-existing id, adds no admin op
(`admin_version` stays 1), and is guidance only — no prompt, no private API, no `TCC.db`, no `sudo`.
The mockup, registry, inventory, measurements, screenshots, snapshots and the UI documents move
together. Counts below supersede this entry.

**2026-12-31 (zero-FDA Safari setup revision):** Safari automation is now user-enabled in Safari
Settings with no TCC permission and no WebDriver-plist read or write. The revision removes four Full
Disk Access controls — `computer-apps.permission-full-disk-access`,
`computer-apps.open-full-disk-access-settings`,
`permissions-onboarding.onboarding-permission-full-disk-access` and
`security-local-only.permission-full-disk-access` — and adds eleven Safari setup controls: eight on
`01-panel-dashboard` after `check-safari-automation` (`open-safari-setup`, `safari-setup-dialog`,
`close-safari-setup`, `safari-setup-done`, `safari-automation-steps`, `open-safari-settings`,
`safari-driver-optional`, `copy-safaridriver-enable`) and three on `04-browser-bridge`
(`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`, placed after
`safari-setup-steps` around the existing `copy-safari-setup`). The registry became 9 screens, 137
controls (superseded: see the Anton identity entry below) and `CopyKeys.all.count` became 319 (the
revision adds twelve keys and removes eleven); the deck and the generated catalog agree.
`mcp.safari.enable` is removed, leaving 16 frozen admin ops; the error codes
`webdriver_plist_denied` and `safari_restart_required` are removed; `toggle-safari-mcp` sends
`mcp.safari.set` only; the Restart Safari dialog opens locally from `safari-setup-done`;
`permissions.ensure` takes `{needs_ax, needs_screen, timeout_ms?}` and replies `{ok, accessibility,
screen_recording, input_monitoring:"not_required"}` (no `full_disk_access`);
`status.get.permissions` and `permissions.guide.permissions` drop `full_disk_access`. Anton-CU never
opens Terminal, never runs `/usr/bin/safaridriver --enable`, and never uses `sudo`; the optional
command is copy-only. `PR-16` is closed as superseded (§4). The mockup, registry, inventory,
measurements (02 9 controls 560 × 683 fit; 03 card 430 × 293; 04 22 controls 560 × 736 scroll 701;
09 12 controls 560 × 695 fit), screenshots, snapshots and the UI documents move together. (The
measurements in that dated line are historical; the 2027-01-01 reconciliation below carries the
current geometry.)

**2027-01-01 (Anton identity revision):** the Anton mark replaces the earlier iconography on the
app icon, panel logo, status item, guide app row and drag source, and screens `08`/`09` render no
visible Proposal tag or note (their `origin: proposal` metadata remains in the registry). The
`choose-menu-bar-icon` control on `08` and its five menu-bar-icon copy keys are removed, the three
Proposal keys (`settings.proposal.tag`, `settings.proposal.note`, `security.proposal.note`) are
removed, and `onboarding.guide.screen-recording` is added. The registry is **9 screens, 136
controls**: `01` 35, `02` 9, `03` 17, `04` 22, `05` 16, `06` 7, `07` 8, `08` 10, `09` 12.
`CopyKeys.all.count` is **312**; the deck and the generated catalog agree (Gate L1 empty diff). The
wire `menu_bar_icon` field is retained server-side and ignored by the shell. The route geometry is
reconciled to the measured mockups: 02 560 × 683, 03 card 430 × 337 / guide 430 × 366, 04 560 × 736
(frozen hidden-px policy 25; mockup scroll 701/612), 08 560 × 639, 09 560 × 676; only 01, 04 and 05
overflow and scroll.

The 19 added registrations split into **12 new-side registrations and 7 cross-screen testid
reuses**:

- **New side (12):** `open-computer-apps`, `open-browser-bridge`, `open-agent-connections`,
  `computer-apps`, `onboarding-permission-accessibility`,
  `onboarding-permission-screen-recording`, `check-updates` on `04`, `check-updates` on `05`,
  `preview-paused`, `choose-language`, `provenance-row`, `open-security`.
- **Reuses (7):** `agent-claude`, `agent-codex`, `agent-gemini`, `agent-kimi` on `01` (already on
  `05`); `security-line` on `02` and on `04` (already on `01`); `permission-screen-recording` on
  `02` (already on `09`).

`check-updates` is the only name counted twice on the new side — it is one testid registered on two
more screens (`G-06`, net +2), so the 12 entries are 11 distinct testids. Fourteen testid names now
appear on more than one screen (`security-line` on three; `check-updates` on four). Screen-scoping
keeps the full ids distinct, so the reuses are not collisions; §2 of the contract is corrected from
"may appear on two screens" to "may appear on several".

### Registered order on the changed screens

Order is part of the contract — the shell renders in registry order and a reviewer diffs the
inventory top to bottom — so each new row has a fixed place, not just a fixed name.

| Screen | Row | Registered id | Why that position |
|---|---|---|---|
| `01` | 4 | `open-computer-apps` | directly after `toggle-computer-apps`, the row whose route it opens |
| `01` | 6 | `open-browser-bridge` | directly after `toggle-browser-connection` |
| `01` | 11 | `agent-claude` | row/switch pairs interleaved, as the panel renders them |
| `01` | 13 | `agent-codex` | same |
| `01` | 15 | `agent-gemini` | same |
| `01` | 17 | `agent-kimi` | same |
| `01` | 19 | `open-agent-connections` | after the four agent pairs, before the Safari-restart dialog |
| `02` | 1 | `computer-apps` | route root first, as on every other route |
| `02` | 5 | `permission-screen-recording` | after `open-accessibility-settings`, before `open-screen-recording-settings` |
| `02` | 10 | `security-line` | after the permission rows, before the footer |
| `04` | 18 | `security-line` | after the advanced controls, before the footer |
| `04` | 19 | `check-updates` | footer, last |
| `05` | 16 | `check-updates` | footer, last |
| `07` | 8 | `preview-paused` | after `preview-retry-paused`; the container `G-07` registers |
| `08` | 4 (now 3) | `choose-language` | immediately after `choose-menu-bar-icon`, before `settings-check-updates` at the 1.0 lock; after the 2027-01-01 removal of the icon chooser it sits directly after `toggle-launch-at-login` |
| `08` | 10 | `provenance-row` | between `privacy-loopback` and `open-security` |
| `08` | 11 | `open-security` | last, the Privacy card's exit to `09` |

## 3. Contract defects corrected alongside

The freeze surfaced prose that described the old, 101-control registry. These are corrections to
existing text, not new decisions.

| Defect | Was | Now |
|---|---|---|
| §4.1 order and coverage | 19 rows; the four agent switches grouped together; no route-entry controls. | 26 rows at the freeze in exactly the spec order: `security-line` second, the two nav buttons directly after the rows they open (4 and 6), the four `agent-*` / `toggle-agent-*` pairs interleaved (11–18). Current count: 35 rows after the quit and zero-FDA Safari setup additions. |
| §4.2 coverage | 8 rows; the route root and the Screen Recording row absent. | 11 rows at the freeze (`computer-apps` first); now 9 rows after the 2026-12-31 zero-FDA Safari setup revision removed the two Full Disk Access controls. |
| §4.4 / §4.5 coverage | 17 and 15 rows; the footer update row absent from both. | 19 and 16 rows at the freeze, `check-updates` last on each; `04` is now 22 rows after the three Safari setup additions. |
| §4.9 coverage | 12 rows; `permission-full-disk-access` registered but missing from the table. | 13 rows at the freeze, the Full Disk Access row between `permission-input-monitoring` and `bridge-loopback`; now 12 rows after the 2026-12-31 zero-FDA Safari setup revision removed that control. |
| §5.4 item 4 | "Its container (`preview-paused`) is not in the frozen registry; the shell may reuse the preview window's identifiers." | `preview-paused` is registered; the shell must use it and must not alias the live preview. |
| §6 shared-chrome row | Listed `security-line` among unregistered shared chrome. | Removed from that row; it is per-screen on `01`, `02` and `04` (`G-04`). The row keeps `menu-bar` and `panel-back`. |
| §0 "machine-checked"; §2 schema | "The contract is machine-checked", schema `version: 1`. | Machine-checked for spec → JSON → inventory only; the prose and the mockup markup are not scanned, which is how §6 drifted. Schema is `version: 2`. |
| `RE6` task sheet | RT59 prerequisite 4 (`registry.ts` as source, `version: 1`, 101 controls); RT61 nineteen, RT62 eight, RT63 seven, RT64 15, RT65 17 plus "19 tasks / 101 controls" and "route 04 still owns 17 ids"; RT66 "eight and twelve"; RT67 seven and "`preview-paused` … is not added". | 26 / 11 / 9 / 19 / 16 / 7 / 8 / 11 / 13 at the 1.0 lock (121 after RE12 `RT164` adds `panel-dashboard.quit` on `01`, 2026-12-28; 130 after the 2026-12-31 permission guide adds nine controls on `03`, which then had 18; 137 after the 2026-12-31 zero-FDA Safari setup revision, when the split was 35 / 9 / 17 / 22 / 16 / 7 / 8 / 11 / 12; **35 / 9 / 17 / 22 / 16 / 7 / 8 / 10 / 12 = 136** after the 2027-01-01 Anton identity revision removes `choose-menu-bar-icon` on `08`); source is `control-spec.json`, schema 2. The task count is unchanged (19: RT59–RT68, RT107–RT115), and the `14 capability keys` figure in RT62 is a service capability count, not a UI count, so it stands. |
| Protocol runbook §1.4 | 11 admin ops. | 16: adds `settings.get`, `settings.set`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, matching [`../ARCHITECTURE.md`](../ARCHITECTURE.md) §4.2. `mcp.safari.enable` was removed by the 2026-12-31 zero-FDA Safari setup revision (the count was 17 before it). |

## 4. Residual open items (not gaps)

These rows are residuals, not gaps: none leaves a control unregistered or blocks the freeze. The
control-shaped residuals in the subsection at the end of this section are a separate class: they are
decisions or cross-links, not unresolved values.

**2026-12-27 owner decisions.** All four rows moved on 2026-12-27: `RE6-O4` is closed by accepting
fallback (a); `OPEN-1` and `PR-16` each carry a recorded owner-run test-and-decide spike (RE12
`RT162` and `RT161`); the two control-shaped residuals `RC-05` and `RC-06` are decided and scheduled
for implementation (`RT164`, `RT165`). Each row keeps the earlier wording where it still explains
the item.

**2026-12-28 closeout.** `RE6-O4` fallback (a) is recorded closed by RE12 `RT166`; `RC-05` and
`RC-06` are implemented by `RT164` and `RT165` and marked resolved below. `OPEN-1` and `PR-16`
remain owner-blocked: the spike procedures are prepared in `docs/runbooks/safari-automation.md`, but
the agent session lacks Full Disk Access (`ls ~/Library/WebDriver` and the Safari container prefs
return Operation not permitted), so the owner must run both spikes; no decision is recorded yet and
the ids, states and copy were unchanged at that point. Kept as history.

**2026-12-31 zero-FDA supersession.** `PR-16` is **closed as superseded**: the zero-FDA Safari setup
design removes the Full Disk Access probe, the WebDriver-plist write, the four Full Disk Access
controls and the `webdriver_plist_denied` error code, so the launch-agent-child grant no longer sits
on the product path. `OPEN-1` is updated below: the Developer-features prerequisite is user-performed
in Safari Settings and stays copy-only; no probe, no control, no state. The former owner-run
`RT162`/`RT161` spikes are no longer on the product path. The reviewer findings that were not part of
this revision (guide-panel docking, duplicate dialogs and guide copy) remain as previously recorded
and were **not** changed here. `UI-D-13` stays a v1 non-goal and `RE6-O4` stays closed by fallback
(a); `OPEN-1` is the one remaining Safari residual.

| Item | What stays open | Why it is not a gap here | Tracked by |
|---|---|---|---|
| `UI-D-13` | The synthetic cursor overlay and a second detail window are **v1 non-goals**. | There is no cursor warp (RD-6), so the shell draws no cursor at all; the preview is one floating window and the paused surface is a card inside it (`preview-paused`). Neither is a control to register. | `UI-D-13`; [`../DESIGN.md`](../DESIGN.md) §1 non-goals; RD-6. |
| `OPEN-1` | Safari's Developer-features prerequisite — Settings ▸ Advanced ▸ Show features for web developers must be on before automation can be enabled. Anton-CU cannot detect the Developer-features sub-setting separately. | It stays copy in `safari-automation-steps` (the Dashboard setup dialog's three steps) and `safari-setup-steps` (the Browser bridge card's five steps); no probe of the checkbox, no control, no state. The FDA-free `mcp.safari.check` classifies `disabled` only when safaridriver confirms the not-enabled state (not-configured / `--enable` / auth stderr or the Allow-remote-automation gate); a timeout or other failure renders `Unknown`, never `Disabled`. | Safari automation runbook; RT65 acceptance. **Updated 2026-12-31 (zero-FDA design):** the plist-write path that made the old owner-run RT162 spike relevant is gone; the user toggles the Settings checkbox themselves and Anton-CU only guides them. Earlier wording kept as history: decision pending the RE12 `RT162` spike (2026-12-27), owner-blocked (2026-12-28) on Full Disk Access. |
| `PR-16` | **Closed (2026-12-31) as superseded** by the zero-FDA Safari setup design: there is no Full Disk Access grant to prove and no Safari plist write to perform. | Full Disk Access is not a UI concept in the product: the `permission-full-disk-access` and `open-full-disk-access-settings` controls, the onboarding Full Disk Access row, `mcp.safari.enable`, `webdriver_plist_denied` and `safari_restart_required` are removed. Safari automation is enabled by the user in Safari Settings; the optional `/usr/bin/safaridriver --enable` command is copy-only, pasted by the user in Terminal; Anton-CU never opens Terminal, never runs `--enable` and never uses `sudo`. The `mcp.safari.check` probe is FDA-free and never reads the WebDriver plist. | `PR-16`; RT115/RT116 closed by the 2026-12-31 zero-FDA revision. Earlier wording kept as history: decision pending the RE12 `RT161` spike (2026-12-27), owner-blocked (2026-12-28) on Full Disk Access. |
| `RE6-O4` | What feeds the browser route (Q11): the bridge-status source while the bridge is excluded (`docs/epic-task-sheets/RE6-menu-bar-app.md:1191`). | The bridge is excluded (RD-10): no path for a status file exists, and the route needs no new control — the four connection states render from the resolver. | **Closed (2026-12-27; recorded closed by RE12 `RT166` 2026-12-28): fallback (a) accepted** — render `not-installed` unconditionally, read no file, no poll; the resolver stays one function so a future RD can supply a path without touching the view. The earlier "preview frame shape" description here was a mislabel (the preview frame producer is RE12 `RT150`); this row and `docs/UI-CONTRACT.md` §6 are corrected here, and RE12 `RT166` records the closure in the RE6 sheet §12/prompt and fixes the remaining mislabel in the RE11 sheet. |

`UI-D-13` is the UI decision identifier recorded in this register (the plan uses UI-D-13 for the same
non-goal); bare `D-13` is the PARITY divergence id owned by [`../PARITY.md`](../PARITY.md) (the UDS
peer-gate divergence, RD-2, row `uds21`), so the two never collide. It is not an R or RD identifier.

The difference is what each item blocks. A gap left an *id* ambiguous, so an implementer could not
write the view. These items leave a *value* or a *behaviour* to a recorded decision while the ids,
states and copy stay fixed: `RE6-O4` closed without a new control (fallback (a)), `RC-05` and
`RC-06` are resolved (RT164, RT165), `PR-16` is closed as superseded by the zero-FDA Safari setup
design (2026-12-31), and `OPEN-1` remains copy-only inside `safari-automation-steps` and
`safari-setup-steps`.

### Residual control gaps

The thirteen gaps left ids ambiguous. These residuals are the other shape: places where a reviewer
might expect a control and the frozen registry deliberately has none. Every row is either a
**decision** (do not add an id) or a **cross-link** to the document that owns the answer; the
resolved rows (`RC-03`, `RC-05`, `RC-06` and `RC-07`) are recorded against ids that already exist
or, for `RC-05`, the added registered control.

| Id | Residual | Status | Tracked by |
|---|---|---|---|
| `RC-01` | Transport state (`disconnected`, `unauthorized`) and Reconnect | **Decision:** no control. Reconnect is **reopen the panel** — closing it drops the socket, and the first request from the reopened surface reconnects under bounded backoff; errors render per control plus a VoiceOver announcement. | Cross-link: [`UI-DATA-MAP.md`](UI-DATA-MAP.md) §6.2 item 1. |
| `RC-02` | Safari ownership conflict diff | **Decision:** no control. The diff renders inside `panel-dashboard.safari-mcp-status`, which already carries each agent's `absent` / `equivalent` / `conflict` state. | Cross-link: [`UI-DATA-MAP.md`](UI-DATA-MAP.md) §6 and §6.2 item 2. |
| `RC-03` | Update download/apply | **Resolved:** `settings-updates.settings-check-updates` is the single three-press multi-state action (Check for updates → Download update → Apply update): press 1 sends `update.check`, press 2 (`update.prepare`) is the download press, and press 3 (the local `anton-cu update` helper) is the apply press, so no separate download or apply control exists. | Cross-link: [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §4.1; [`UI-DATA-MAP.md`](UI-DATA-MAP.md) §2.1 and §3.8. |
| `RC-04` | Restart-Safari and Safari-setup dialog close X | **Decision:** not a frozen control. The restart dialog's three buttons are the contract; the Safari setup dialog has the registered `close-safari-setup`. The shell must not add a silent extra close control. | Cross-link: [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §10 item 4. |
| `RC-05` | Quit reachability | **Resolved (RT164, 2026-12-28):** the dashboard footer carries the additive control `panel-dashboard.quit` (`quit`) on `01`, appended after `check-updates` and the 121st control; a11y id `anton-cu.panel-dashboard.quit`, role `button`, kind `button`, mockup action `host:quit`, copy key `panel.quit`, VoiceOver label `Quit Anton-CU` (`a11yLabelKey` `panel.quit`; the identifier is not spoken). `HostActions.quit()` calls `NSApplication.shared.terminate(nil)`, injected into `DashboardModel` (default `HostActions.quit`); `DashboardModel.handle("quit")` calls it, and `DashboardView` dispatches `quit` through the model. Copy key `panel.quit` is in `CopyKeys.swift` and the en catalog (`CopyKeys.all.count` 313 at that change; 318 after the 2026-12-31 permission guide; 319 after the zero-FDA Safari setup revision; **312** after the 2027-01-01 Anton identity revision); the registry was 9 screens / 121 controls (`01` has 27; 130 after the permission guide; 137 after the zero-FDA Safari setup revision; now **136** with `01` at 35, `03` at 17, `08` at 10, `09` at 12); the snapshot golden `01-panel-dashboard.txt` is updated; `RouteRegistryTests`, `RegistryDriftTests`, `AppShellTests`, `LocalisationTests` and `DashboardRouteTests` cover it; not an interception of `⌘Q`. Earlier wording (kept as history): open decision because `⌘Q` is menu-only and the accessory app is almost never active, so a keyboard-only user cannot quit; then decided 2026-12-27 for implementation in RT164. | Cross-link: [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §10 item 1; [`../UI-CONTRACT.md`](../UI-CONTRACT.md) §6; RE12 `RT164`. |
| `RC-06` | `hud-grip` keyboard move | **Resolved (RT165, 2026-12-28):** the arrow nudge is kept (8 pt per press, 1 pt with Shift) **and** the HUD origin persists across launches. `RecordingHudWindow` takes an injected `UserDefaults` (default `.standard`) and stores the origin under `recordingHud.origin.x` / `recordingHud.origin.y`; on init it restores the saved origin clamped to the visible frame via `RecordingHudGeometry.clamped` (anchor size), else anchors bottom-centre. The origin is persisted after nudge, `dragGrip` and `fitContent`; `RecordingHudOriginPersistenceTests` adds 6 tests. Earlier wording (kept as history): open decision because the arrow nudge is this document set's choice, not recovered behaviour; if rejected, the HUD position must persist instead; then decided 2026-12-27 for implementation in RT165. | Cross-link: [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §10 item 2; RE12 `RT165`. |
| `RC-07` | Accessibility mirror | **Resolved:** `settings-accessibility-toggle` is a button (role `button`, action `host:system-settings`) that opens Settings rather than flipping a grant, so no second switch exists. | Cross-link: [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) §10 item 3; [`UI-DATA-MAP.md`](UI-DATA-MAP.md) §3.3. |
| `RC-08` | App-menu copy keys (**Settings…**, **Close Window**, **Quit Anton-CU**) | **Decision:** host chrome, not per-screen controls. If a menu item needs a copy key it is recorded here, never as a control. | Cross-link: [`../UI-CONTRACT.md`](../UI-CONTRACT.md) §1. |

### macOS 27.3 permission flow — resolved by RD-21 and RD-22, Q15 re-resolved (spike 28)

The macOS 27.3 permission-flow follow-up was closed by RD-21 and RD-22, and Q15 was re-resolved on
2026-12-31 by spike 28 (`../spikes/28-settings-deep-links-macos-27-4.md`). Below macOS 27.3 the guide
opens Privacy & Security → Accessibility; on macOS 27.3 and later the service returns variant
`system_app_protection_override` and pane `system_app_protection_override` (`override_pane_verified:
true`) and the shell opens
`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` (Screen
Recording: `…PrivacySecurity.extension?Privacy_ScreenCapture`), the deep link that measured reports
confirm lands on the System & App Protection Override pane on 27.3+. The legacy
`x-apple.systempreferences:com.apple.preference.security?…` URL and the `privacy_and_security_root`
pane are fallbacks only. The copy directs the user to System & App Protection Override via `+` →
**Choose App**, select Anton-CU, and enable it. The per-app Choose App scope is the supported grant
path; the broad machine-wide override is never instructed or relied on as a product path. The
onboarding copy and guide carry OS variants selected by the service and rendered by the shell
(`UI-COPY-DECK.md` §5.3; `UI-BEHAVIOUR.md` §3.3), and the shell decides no permission. No pre-existing
control id changes; the permission guide adds nine additive controls on `03` (registry 130 controls,
`CopyKeys` 318 at that change), adds no admin op, and keeps `admin_version` 1. The public trust probe
does not report grant scope, so no scope-probe API is invented. The later zero-FDA Safari setup
revision (2026-12-31) brought the registry to 137 controls and `CopyKeys` to 319; the 2027-01-01
Anton identity revision brings them to **136 controls** and **312 keys**, and the 27.4 pane copy
names System & App Protection Override and Screen & System Audio Recording. `permissions.guide`
keeps the same three pane tokens plus screen_recording and the `permissions` object is `{state,
accessibility, screen_recording, input_monitoring}` (no `full_disk_access`; panes: accessibility,
system_app_protection_override, privacy_and_security_root, screen_recording).

### Permission guide implementation — reconciled (2026-12-31)

The oracle-style permission guide is implemented, not an open gap. It adds the floating
non-activating guide panel (`Permissions/PermissionGuidePanel`, `PermissionGuideView`,
`PermissionGuideModel`), the Settings-window tracker (`SettingsWindowTracker`: owner PID whose
`NSRunningApplication.bundleIdentifier == "com.apple.systempreferences"`, `kCGWindowBounds` only,
never `kCGWindowName`), and the app drag source (`AppDragSourceView`: `NSDraggingSource`, bundle
file URL, 48 × 48 icon, copy/link/generic mask; below macOS 27.3 only, with a pure `+` → Choose App
row on macOS 27.3+ and no drag affordance). Decisions recorded here:

- **G-13 first-run behaviour** is unchanged in kind: auto-open **once per install** shows the card
  only. Neither System Settings nor the guide panel opens at launch; the guide panel appears only on
  an explicit user action (`grant-permissions`, the card's `settings-accessibility-toggle`, or the
  Accessibility → Screen Recording transition while the guide is user-started and visible).
- **Guide-only boundary:** the user performs every grant; the shell never prompts, never uses a
  private API, `TCC.db`, `tccutil`, `osascript` or `sudo`, and never adds Anton-CU to a permission
  list itself. A user-facing guide start probes first and short-circuits when both required
  permissions are already granted (nothing opens).
- **Live refresh amendment:** the earlier RT63 restriction on Swift timers/sleep/probe is replaced for
  the guide panel only — the 0.5 s refresh runs in `Permissions/PermissionGuideModel` only while the
  panel is visible and calls the immediate `permissions.ensure{needs_ax:false, needs_screen:false}`
  probe; the service remains the probe authority and `Onboarding/` still carries no
  `Timer` or sleep loop (`UI-DATA-MAP.md` §3.3).
- **Relaunch semantics:** Screen Recording `permissions-apply` (Finish & apply) terminates and
  relaunches Anton-CU so the grant takes effect on the new instance.
- **Residuals:** the thirteen original gaps stay closed; `PR-16` was later closed as superseded by
  the 2026-12-31 zero-FDA Safari setup revision, `OPEN-1` remains copy-only, `UI-D-13` stays a v1
  non-goal, and `RE6-O4` stays closed by fallback (a). No new residual control gap is opened by the
  guide: the nine guide controls are additive frozen controls on `03`, and no close affordance,
  path-copy control or machine-wide override instruction is added. The separate Safari setup
  revision on 2026-12-31 adds the copy-only `copy-safaridriver-enable` on `01`/`04`; it never opens
  Terminal or runs the command, and adds no machine-wide override instruction.

## 5. How each closure is gated

| Gate | Command | What it proves | What it does not prove |
|---|---|---|---|
| **A** registry | `node scripts/gen-ui-registry.mjs --check` | Spec → `docs/ui-control-registry.json` → `UI-INVENTORY.md` agree; ids unique; roles, owners, origins and copy keys valid. | Nothing about the mockup markup. |
| **B** docs | review (RE11); no automated check | Relative links resolve (so this register and the inventory are reachable); gate A passes; every cited RD/RFR/RE/RT id is defined once and cited; no orphan id. | Nothing about pixels or about prose that names an id without linking it; this is a review check, not a script. |
| **C** screenshots | `bash scripts/capture-mockups.sh` | 18 screenshots (9 screens × light and dark), zero console errors: the control is on the screen it is registered on. | It does not read ids; it proves the surface renders. |
| **D** measurement | `node scripts/measure-mockups.mjs --check` | Per-route rects match [`ui-measurements.json`](ui-measurements.json). | Nothing about ids. |
| **E** markup review | `grep` of `data-testid` / `testId` per screen against the inventory | The markup id equals the registered id — the check §6 used to be. | Not automated; this is the residual weakness gate A leaves open. |
| **F** behaviour | `OnboardingRouteTests` with the flag injected; the Swift snapshot suite once `apps/AntonCU` lands | `G-13` opens once, not twice; every registered id is snapshot-asserted. | Not a registry check; it is a Swift test. |

Per gap: `G-01`–`G-11` are gated by **A + C**; `G-04` and `G-11` also by **B** (their rows are
cross-screen and their entry point is cited); `G-12` by **A + B** (the chrome table is generated by A
and rendered by the inventory this register links, which B resolves; `gen-ui-registry.mjs:168-180`
rejects a chrome id that is not `chrome.*` or is duplicated); `G-13` by **E + F** only. Rows added to
the panel routes `01`, `02`, `03`, `04`, `05` and `08` change rendered height, so **D** must
re-measure before a geometry value is frozen; **C** must pass before a screenshot in
`mockups/screenshots/` is treated as current.

### Change set for one control

A control is frozen only when all seven artifacts move in one change:

1. `control-spec.json` — the row, with its role, kind, owner, origin, default, states,
   `visibleWhen`, `enabledWhen`, action and `copyKey`, at its registered position.
2. The mockup component — `data-testid` (or the `testId` prop) equal to the spec testid, on the
   screen the row names.
3. `node scripts/gen-ui-registry.mjs --write` — the registry JSON and the inventory row.
4. `docs/ui/UI-COPY-DECK.md` — the `copyKey` with context and any plural rule.
5. `docs/ui/UI-DATA-MAP.md` — the op or local source that feeds it, or "display-only".
6. `docs/ui/UI-GEOMETRY.md` plus `node scripts/measure-mockups.mjs --write` — when the row changes
   height.
7. `mockups/screenshots/` — re-captured for the affected screens.

Then gates A, B, C and D. Anything short of that is a proposal, not a frozen control.

Two limits worth stating plainly, because they are how the previous contract rotted:

1. Gate A is a *spec* check. It cannot see a mockup that renders an id the spec never mentions. The
   §6 table stayed invisible to CI for exactly that reason; the remedy is gate E at review time.
2. Gate A also checks copy-key coverage once [`UI-COPY-DECK.md`](UI-COPY-DECK.md) is present
   (`gen-ui-registry.mjs:358-370` skips that half only when the deck is absent). The deck is present
   and all 19 new `copyKey`s resolve, so a control added without its deck entry now fails gate A
   immediately instead of shipping an unkeyed string.

## 6. Do not reopen

- **Hidden or disabled at runtime keeps its id.** State lives in the control's value, never in a new
  identifier. `safari-automation-status` renders `Not verified` / `Checking…` / `Disabled` /
  `Enabled` / `Unknown` under one id; `install-extension` stays `install-extension` while disabled.
- **Adding is additive.** A new control needs a spec entry, a `copyKey`, a regenerated inventory row
  and its gates; it does not touch an existing id.
- **Renaming or removing is a contract break.** It needs a version note, a snapshot update and a
  JSON `version` bump if the shell must migrate. `check-updates-browser` and `check-updates-agents`
  are deleted and must not return; `security-line` is a per-screen control, not chrome. The four
  Full Disk Access controls removed by the 2026-12-31 zero-FDA Safari setup revision
  (`computer-apps.permission-full-disk-access`, `computer-apps.open-full-disk-access-settings`,
  `permissions-onboarding.onboarding-permission-full-disk-access`,
  `security-local-only.permission-full-disk-access`) are removed and must not return. The menu-bar
  icon chooser (`08`'s `choose-menu-bar-icon`) is removed too and must not return; the Anton mark is
  the single identity and the wire `menu_bar_icon` field is retained server-side and ignored.
- **Some ids are absent on purpose.** There is no `start-recording` (recording starts from a
  consented action — `chrome.recording-start`), no `onboarding-open` (the card is opened by
  `grant-permissions` or the `G-13` first-run rule), no tenth screen, no control that mutates
  state on `09`, no Full Disk Access control, no menu-bar icon chooser (`choose-menu-bar-icon` is
  removed; the Anton mark is the fixed identity and the wire `menu_bar_icon` field is retained
  server-side and ignored), and no Terminal-open control anywhere. The guide panel is host-owned
  behaviour opened by explicit user action; its controls are the nine additive `03` rows, and there
  is no separate copy-path control on the guide and no machine-wide override instruction. The Safari
  setup dialog and Browser bridge card carry the copy-only `copy-safaridriver-enable`; neither opens
  Terminal nor runs `/usr/bin/safaridriver --enable`. Screens `08` and `09` keep `origin: proposal`
  metadata but render no visible Proposal tag or note.
