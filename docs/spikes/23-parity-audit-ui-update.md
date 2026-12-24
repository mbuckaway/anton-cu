# 23-parity-audit-ui-update

**Probe:** RE10 `RT103` — UI/update parity audit, with `RT134` launch-agent failure surfacing validated in the same run.
**Status:** PASS — `U-46` and `U-48` are green, `U-49` stays retired under RD-14/D-21, matrices 9 and 10 reconcile with the gate summary, and the update-state binding now matches the design.
**Run:** 2026-12-23 on the RE10 branch.
**Evidence kind:** committed fixtures `ui/panel-navigation.json` (SHA-256 `96ce1c203368270d1e5d342b29d4a2afad3d260cdc26b8a38e2944a2cf3631ef`) and `update/state-schemas.json` (SHA-256 `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`).

## Commands and results

| Command | Result |
|---|---|
| `swift test --package-path apps/AntonCU/Packages/ShellKit --filter 'AgentRegistrarTests\|DashboardRouteTests\|RouteRegistryTests'` | PASS — 23 tests in 3 suites |
| `cargo nextest run --locked -E 'test(up04_update_state_schemas) or test(up10_update_ui_states) or test(ui12_desktop_access_toggle)'` | PASS — 3 tests; `up04_update_state_schemas` (cu-service::functional), `up10_update_ui_states` (cu-service::functional), `ui12_desktop_access_toggle` (cu-service::integration) |
| `swift test --package-path apps/AntonCU` | PASS — 24 tests in 3 suites |
| `swift test --package-path apps/AntonCU/Packages/ShellKit` | PASS — 229 tests in 39 suites |
| `swift build -c release --package-path apps/AntonCU --arch arm64` | PASS |
| `swiftformat --lint apps/AntonCU` | PASS — 0/87 files require formatting |
| `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU` | PASS — 0 violations |
| `node scripts/gen-ui-registry.mjs --check` | PASS — 9 screens, 120 controls; copy keys OK |

Key tests in the run:

- `RouteRegistryTests.ui11_route_stack_heights` — route enum cases, body heights, overflow and back-destination behaviour green against `ui/panel-navigation.json`.
- `crates/cu-service/tests/integration/ui.rs::ui12_desktop_access_toggle` — `desktop_access.set` writes the versioned `desktop-access.json` envelope with mode `0600` (`mode & 0o777 == 0o600`), `status.get` reports `{"state":"available","enabled":false}`, and the disabled state blocks desktop-driving tools while observation stays available. The ShellKit functional route test `ComputerAppsRouteTests.ui12_desktop_access_toggle` is also green in the 229-test suite.
- `crates/cu-service/tests/functional/up.rs::up04_update_state_schemas` — pinned `update-state`, `auto-upgrade-status`, `update-recovery`, `helper_identity` and legacy schemas from `update/state-schemas.json`.
- `crates/cu-service/tests/functional/up.rs::up10_update_ui_states` — six update states, blocked-copy keys and the dashboard/footer identifiers; stays green after the binding fix.
- `DashboardRouteTests.dashboardIgnoresStatusUpdate`, `DashboardRouteTests.checkUpdatesConsumesReply`, `DashboardRouteTests.checkUpdatesFailure`, `DashboardRouteTests.dashboardFooter`.
- `AgentRegistrarTests.registersWhenNotRegistered`, `AgentRegistrarTests.surfacesNonRegisteredStatus`, `AgentRegistrarTests.registrationFailureSkipsKickstart`, `AgentRegistrarTests.noNoticeWhenRegistered`, `AgentRegistrarTests.nonRegisteredNotice`.
- `AppShellTests.firstLaunchRegistersAgent`, `AppShellTests.launchAgentFailureSurfaced`, `AppShellTests.catalogMatchesDeck`; `LocalisationTests.everyDeckKeyResolves`, `LocalisationTests.gateL0ReleaseLocaleScope`, `LocalisationTests.gateL1CatalogKeysMatchDeck` (L0/L1/L2 copy gates green with the new key).

## U-row confirmation

- **U-46 — Closed.** `ui/panel-navigation.json` and `RouteRegistryTests.ui11_route_stack_heights` are green; `ui11` is `match`.
- **U-48 — Closed.** `update/state-schemas.json` and `up04_update_state_schemas` are green; `up04` is `match`. Unobserved evidence is carried as opaque JSON values under D-26, not guessed.
- **U-49 — Retired under RD-14/D-21.** The target freezes the versioned `desktop-access.json` envelope; `ui12_desktop_access_toggle` proves the `0600` mode and the enabled/disabled semantics. No fixture gate is required.

## Update-state binding decision (UI-DATA-MAP vs DashboardModel/ControlSpec)

The authority order in `docs/ui/UI-DATA-MAP.md` puts the wire contract (`docs/DESIGN.md`) first. `docs/DESIGN.md` and `docs/ui/UI-DATA-MAP.md` both state that `status.get` carries `update` as a hard-coded `{"state":"unknown"}` placeholder and that the shell's update state comes from `update.check`, `update.prepare` and the `anton-cu update` helper, never from `status.get`. The landed RE9 code instead parsed `status.get.update.state` in `StatusSnapshot` and wrote it into the dashboard badge/footer.

**Decision:** fix the code to match the design, not the document to match the placeholder read.

- `ControlSpec.swift`: removed `StatusSnapshot.updateState` and the `json["update"]?["state"]` read.
- `DashboardModel.swift`: removed the `updateBadgeState` extension and the `refreshStatus` assignment; the dashboard badge/footer starts `up-to-date` and changes only on the `update.check` reply (`checkUpdates`), retaining that result after a status refresh.
- `DashboardRouteTests.swift`: replaced the status-binding table with `dashboardIgnoresStatusUpdate` (every placeholder state leaves the badge/footer `up-to-date`) and made `checkUpdatesConsumesReply` prove a later `status.get` with a different update state does not overwrite the `update.check` result.
- `docs/ui/UI-DATA-MAP.md` lines 59 and 148 now state the real dashboard binding (starts `up-to-date`, follows `update.check`) and keep the settings route on `update.check`/`update.prepare`/helper; `docs/DESIGN.md` and `docs/ARCHITECTURE.md` already match.

## RC-03 fix

`docs/ui/UI-GAP-REGISTER.md` `RC-03` now records the three-press split: press 1 `update.check`, press 2 `update.prepare` (download), press 3 the local `anton-cu update` helper (apply); no separate download or apply control exists. This matches `UI-BEHAVIOUR.md` §4.1 and `UI-DATA-MAP.md` §2.1/§3.8.

## Matrix totals

| Matrix | Rows | match | fixed | mismatch | unverified |
|---|---:|---:|---:|---:|---:|
| 9 — UI routes / states | 14 | 12 | 2 | 0 | 0 |
| 10 — Update / install path | 10 | 7 | 3 | 0 | 0 |

These totals reconcile with `docs/PARITY.md` §Gate summary and its matrix table: matrix 9 fixed = D-09, D-21; matrix 10 fixed = D-11, D-12, D-15; both matrices have zero `mismatch` and zero `unverified`. The overall gate summary remains 177 rows · 138 `match` · 28 `fixed` · 0 `mismatch` · 11 `unverified`; none of the 11 unverified rows is in matrices 9 or 10.

**Closing note (2026-12-24):** the `11 unverified` figure above is the pre-hardening snapshot; the final RE10 gate summary is 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified` (177 rows, 57 fixtures).

## RT134 validation (same run)

`AgentLaunchRegistrar.registerOnLaunch()` now returns `AgentRegistrationStatus` (`.registered`, `.requiresApproval`, `.notFound`, `.failed`), and `AgentLaunchNotice` maps every non-registered outcome to `state.launch-agent.unregistered` (announced through `AccessibilityAnnouncement.post` and logged by `App.swift`). The `.registered` path keeps the existing register-and-kickstart behaviour. The new key is in `Localizable.xcstrings`, `CopyKeys`, `UI-COPY-DECK.md` §4.9 and the deck key count is 312; L0/L1/L2 copy tests are green.
