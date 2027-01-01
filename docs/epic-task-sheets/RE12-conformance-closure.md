# RE12 — Conformance closure (Phases 0–5)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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
> screens 02/03/09 have no FDA row/control/note. Registry **9 screens, 137 controls** (01=35, 02=9,
> 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**; measurements 02 560×683, 03
> card 430×293 / guide 430×366, 04 scroll 701, 09 560×695 fits. `RD-16` and
> `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place. **`PR-16`/`RT161` are
> superseded/closed; `RT162` (owner-run Safari Settings checkbox verification on 27.4) remains the
> one open owner-run Safari check; earlier UI review findings (guide docking side, duplicate
> dialogs, Accessibility copy, 27.4 Settings pane naming) remain open. Do NOT implement Full Disk
> Access, the plist write, `mcp.safari.enable` or `webdriver_plist_denied`; the RT161/FDA gates and
> criteria below are superseded/closed.** Verification: workspace tests pass; ShellKit 359 tests /
> 57 suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls
> + copy keys OK; `measure-mockups --check` 22 measurements match. See `docs/REVIEW-FINDINGS.md`
> 2026-12-31 (zero-FDA round).

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE12` — Conformance closure | `0–5` (completion-plan Phases 0–5; `docs/PROJECTPLAN.md` §3, registered by `RT148`) | No milestone of its own; closes the residual open items and lands the live `tcc-integration` lane before `RE13` | L (24 tasks: `RT148`–`RT171`) | `main session` (Phase 0 de-risk, Phase 4 lane/PR coordination, PRs) and `owner` (host commands, grants, runner registration); writers: `tdd-swift-writer`, `tdd-rust-writer`, `tdd-typescript-writer`, `shell-code-writer`, `config-writer`, direct edit | **DONE (2027-01-01; `RT148`–`RT171` complete, with `RT162` remaining the one owner-run residual)** — `RT148` **DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27)** (registration artifact set on `topic/re12-plan-registration`); `RT149` **DONE — merged via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted)**; `RT150`, `RT151`, `RT152`, `RT153`, `RT154` **DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27)**; `RT156` **DONE — merged with PR #38 (squash `9c2bc79`)** (branch `topic/re12-tcc-lane`); `RT157` **DONE — merged with PR #38 (squash `9c2bc79`)** (branch `topic/re12-tcc-lane`); `RT158` **DONE — merged with PR #38 (squash `9c2bc79`)** (branch `topic/re12-tcc-lane`); `RT159` **DONE — merged with PR #38 (squash `9c2bc79`)** (branch `topic/re12-tcc-lane`); `RT155` **DONE — merged with PR #39 (squash `edfed53`)** (branch `topic/re12-tcc-integration`); PR #40 (squash `142493e`) deflakes `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer` gained an optional `adminReplyGate`; flake observed on PR #39 run `52222681677` at `DashboardRestartTests.swift:108`); `RT163` **DONE — merged with PR #41 (squash `6ae4d01`)** (branch `topic/re12-rt163-closeout`; self-hosted runner `markmacmini-2` registered and online since 2026-12-27 with labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`; first green lane run on `main` **`52227710399`** (push, head `edfed53`, 2026-12-28) with `lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration` all success (lane steps T0–T7); pre-merge validation `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including the lane; `O-13`/`OPEN-7` resolved/closed); `RT160` **DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`)** (golden-host RT06 closed by disposition in `docs/spikes/15-golden-host.md`; host macOS 27.4 26D5036l, native 3440x1440, synthetic targets provisioned per run; RE1 Phase 0 checkbox ticked); `RT164`–`RT171` **DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`)** (121 controls / 313 copy keys, `panel-dashboard.quit`; HUD origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`y`; RE6-O4 fallback (a) closed; MIT `LICENSE` + SPDX headers in 400 source files; Homebrew explicit-URL docs; truth sweep; 8 conformance vectors; `.gitignore` secret patterns); `RT161`, `RT162` pending at that revision — superseded 2026-12-31 (zero-FDA Safari setup revision on `topic/permission-guide`, uncommitted, owner-approved mockups): `PR-16`/`RT161` closed as superseded by the zero-FDA design, `RT162` remains the one open owner-run Safari Settings checkbox verification; registry **137 controls / 319 copy keys** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), frozen admin ops **16 (11 + 5)**; Phase 4 complete except `RT162`, Phase 5 complete pending merge | `topic/re12-plan-registration` (registration, PR #37 — `RT148` and `RT150`–`RT154`); `topic/re12-tcc-lane` (`RT156`, `RT157`, `RT158`, `RT159`, RE12 TCC-lane PR #38, squash `9c2bc79`); `topic/re12-tcc-integration` (`RT155`, RE12 TCC-integration PR #39, squash `edfed53`); `topic/re12-rt163-closeout` (`RT163`, closeout PR #41, squash `6ae4d01`); `topic/re12-rt160-rt171-closeout` (`RT160`, `RT164`–`RT171`, PR #42); `RT149`: merged via PR #36, branch `topic/re12-shellkit-fake-server-race` deleted | Approved completion plan dated 2026-12-27 (single source of truth); `docs/PROJECTPLAN.md` §1–§5, §7.3–§7.4 (RE12/RE13 rows added by `RT148`); `docs/ARCHITECTURE.md` §1.1 (`RD-34`–`RD-42`); `docs/CI-AND-RELEASE.md` §2.1, §3.1, §4.1, §4.3–§4.4, §5.1, §8–§9, §11; `docs/DESIGN.md` §6.5; `docs/PARITY.md`; `docs/ui/UI-GAP-REGISTER.md` §4; `docs/REVIEW-FINDINGS.md` |

**Shared defaults (restated in full; the executing agent applies these without reading the plan).**

- **Method:** strict TDD, tests first. Every code task is Red → Green → Refactor → validate; the named
  failing test is committed before the implementation. A docs task's "test" is the failing reference
  walk or stale-fact list, recorded before the correction that makes it pass.
- **Writer:** `tdd-rust-writer` for `.rs`; `tdd-swift-writer` for `.swift`; `tdd-typescript-writer`
  for `.ts`/`.tsx`; `shell-code-writer` for `.sh`; `config-writer` for `.toml`/`.yml`/`.json`; direct
  direct edit for documentation. PR review fixes land through the matching `pr-fix-*`
  writer or the same owner role for Markdown; no new writer is invented.
- **Coverage:** 90% line **and** 90% branch for the Rust workspace, with non-zero raw counts, never
  excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite.
  Swift line coverage is **≥ 90% on every touched ShellKit/app file** (`swift test
  --enable-code-coverage` + `xcrun xccov view --report`); the route snapshot suite is the shell's
  measure and the ~3,000-line budget stays a design goal tracked in review, not a gate.
- **Oracle:** the pinned KimiCU 0.7.10 binary (SHA-256
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`), the four committed artifacts
  under `artifacts/`, `fixtures/kimicu-0.7.10/`, and the frozen UI contract
  (`mockups/src/screens/control-spec.json`, schema 2, generated into `docs/ui-control-registry.json`
  and `docs/ui/UI-INVENTORY.md`). Never `main`, a branch, a date, or "latest".
- **Fixtures:** captured from the pin, committed under `fixtures/kimicu-0.7.10/<area>/`, hashed in
  `fixtures/kimicu-0.7.10/manifest.json`, compared with snapshots or exact asserts; conformance
  vectors under `fixtures/conformance/` (`RT170`). No source byte is invented; an unrecoverable
  source detail is an `RD` with a rationale.
- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV = `[workspace.package] rust-version`
  (1.85); branch coverage on the pinned dated nightly `nightly-2026-12-01`; Swift/Xcode per
  `docs/CI-AND-RELEASE.md` §2.2 (Xcode 16.4, Swift 6.1.2); Node at the exact major/minor pinned in
  `ci.yml`. A floating channel is not a pin.
- **Panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic`
  in library code; typed errors only.
- **Dependencies:** library first, exact pins, promote on first use. Rejected crates, repeated in
  full: any HTTP server crate, any telemetry/analytics/event-upload crate, any crate that opens a
  TCP or UDP listener, any async runtime, and any crate that would resolve to a browser-bridge relay
  or a playback engine (`RD-7`, `RD-10`).
- **Branch / PR / merge:** `topic/re12-*` branch per task group, cut from `main`; `RT148` DONE —
  merged with PR #37 (squash `90be0fc`, 2026-12-27, `topic/re12-plan-registration`); `RT149` DONE —
  merged via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race`
  deleted); `RT150`–`RT154` DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27);
  `RT156`–`RT159` DONE — merged with PR #38 (squash `9c2bc79`); `RT155` DONE — merged with PR #39
  (squash `edfed53`); `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch
  `topic/re12-rt163-closeout`); `RT160` and `RT164`–`RT171` DONE — merged with PR #42
  (branch `topic/re12-rt160-rt171-closeout`); `RT161`/`RT162` pending at that revision — superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162` remains the one open owner-run Safari Settings checkbox verification;
  PR #40 (squash `142493e`) is the ShellKit deflake
  (`DashboardRestartTests.hideDuringAwaitStopsSecondRequest`). One PR
  per task (or a paired PR for `RT151`+`RT152`); squash-merge; delete the branch (local and remote);
  the required context is exactly `Gate success`; no commit to `main`.
- **Deferral:** not allowed; `BLOCKING:` instead.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in
  the same PR; ids append at the next free number and are never renumbered. Version bumps happen only
  in their own `RE13` PRs; no version bump occurs in `RE12`.

**Owner decisions taken 2026-12-27 (with the owner, via AskUserQuestion; restated in full).**

1. **OPEN-7 / TCC lane:** register the self-hosted runner on the arm64 Mac and build the lane (not a
   waiver).
2. **Release rehearsal:** cut a real **v0.9.0** release first (`0.1.0` → `0.9.0` via its own PR, tag,
   full release path), then bump `0.9.0` → `1.0.0` via its own PR and tag **v1.0.0** (the release
   tasks are `RE13`, `RT172`–`RT176`).
3. **Gap scope:** fix every gap; mint an `RD` only where the source bytes are genuinely
   unrecoverable.
4. **RC-05:** register a Quit entry point (new control + copy key + a11y label + docs + mockups +
   snapshots) — the 121st control.
5. **RC-06:** keep the arrow-key nudge **and** persist the HUD origin across launches.
6. **RE6-O4:** accept fallback (a) (browser route always renders `not-installed`, no file read, no
   poll) and close it; fix the three mislabelled descriptions.
7. **LICENSE:** add an MIT `LICENSE` and set `Cargo.toml` `license = "MIT"`.
8. **Homebrew:** fix the docs (explicit-URL tap form only; drop the three-part shorthand claim).

**Recorded host-readiness blocker (Phase 0.2).** The signing keychain
`~/traillens-signing/.work/build.keychain-db` is **locked** (`codesign` fails with
`errSecInternalComponent`) and was added to the user search list. The **owner must unlock it before
the Phase 4 live proofs** (`RT155`–`RT159`) and before local pre-tag signing checks in `RE13`. This
is a `BLOCKING:` for Phase 4 only: Phases 1–3 and 5 proceed. **Resolved:** the keychain was unlocked
and the live proofs ran on 2026-12-27; the lane landed and the first green `main` lane run is
**`52227710399`** on `edfed53` (2026-12-28), closing `O-13`/`OPEN-7` (see §12).

---

## 1 Objective & outcome

**Outcome.** The completion plan's Phases 0–5 land: `main` is green again (the post-RE11 `main` CI
run **52055812800** at `240b4ab` was red from a ShellKit test-harness race; `RT149` is DONE — merged
via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted);
post-merge `main` CI run `52124309141` is green and the post-merge `main` CI run `52168596690` on
the PR #37 squash `90be0fc` is green); the dropped functional gaps are fixed (`preview` frame producer never wired;
`screenshots_for` swallowing capture errors; `list_apps` advertising usage flags it ignores; AX
Electron/CEF heuristic); the release-blocking `OPEN-7`/`O-13` TCC lane (`tcc-integration` on `anton-tcc-arm64`)
is built, green on the arm64 Mac (`markmacmini-2`) with live grant-dependent proofs, and its first
green `main` run is **`52227710399`** on `edfed53` (2026-12-28), closing `O-13`/`OPEN-7`; every open
UI decision is
resolved and implemented (RC-05 Quit control, RC-06 HUD nudge + persisted origin, RE6-O4
disposition; `PR-16`/`RT161` closed as superseded by the 2026-12-31 zero-FDA Safari setup design and `OPEN-1` stays copy-only with `RT162` the one open owner-run Safari check); and the documentation is honest (every
contradiction/stale statement fixed, MIT licence, working Homebrew docs). `RE13` then cuts the
v0.9.0 rehearsal and v1.0.0 releases.

**Status 2026-12-28 (branch `topic/re12-rt160-rt171-closeout`, PR #42):** `RT160` and
`RT164`–`RT171` are DONE, so Phase 5 is complete pending this PR's merge and Phase 4 is complete
except the two owner-run spikes `RT161`/`RT162` (superseded 2026-12-31: `PR-16`/`RT161` closed as
superseded by the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari
Settings checkbox verification). `RT160` closes golden-host RT06 by disposition in
`docs/spikes/15-golden-host.md` (host macOS 27.4 26D5036l, native 3440x1440, synthetic targets
provisioned per run; the RE1 Phase 0 checkbox is ticked). `RT164` lands the RC-05 Quit control
(**121 controls**, route 01 dashboard **27**, `CopyKeys.all.count == 313`, `panel-dashboard.quit`,
role `button`, action `host:quit`, copyKey `panel.quit`, VoiceOver label `Quit Anton-CU`,
`HostActions.quit`/`NSApplication` terminate, registry regenerated, snapshot golden updated, mockup
build + `measure-mockups --check` OK). `RT165` persists the HUD origin to `UserDefaults` keys
`recordingHud.origin.x`/`recordingHud.origin.y`, restored clamped to the visible frame; nudge, drag
and `fitContent` persist; 6 new tests, app tests **34**. `RT166` closes RE6-O4 fallback (a) and
corrects the preview-frame-shape mislabels (`UI-GAP-REGISTER`, `UI-CONTRACT`, RE11 sheet). `RT167`
adds the MIT `LICENSE` (© 2026 Mark Buckaway), `Cargo.toml` `[workspace.package] license = "MIT"`
and moves the SPDX headers in 400 source files from `LicenseRef-Proprietary` to `MIT` (`cargo deny
check` green). `RT168` fixes the Homebrew docs to the explicit-URL tap only (`brew tap
mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew
install --cask anton-cu`; the shorthand needs a `homebrew-anton-cu` repo that does not exist).
`RT169` sweeps docs truth and fixes stale comments in `lifecycle.rs`/`dispatch.rs`/`admin.rs`
(Swift app **34** tests, ShellKit **256**, Rust **4914** default / **4961** feature-on, coverage
**92.12%** lines / **90.70%** branches). `RT170` adds `fixtures/conformance/` (8 vectors +
`README.md`, functional test `conformance::conformance_vectors_round_trip`, `cu-core` functional
count **24**, cited from `protocol-compatibility.md`). `RT171` adds `.gitignore` entries `*.p12`,
`*.p8`, `*.pem`, `.env`, `.env.*`, prunes the stale refs and notes it in the release-signing
runbook. `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design (no FDA grant or plist
write remains); `RT162` remains the one open owner-run Safari Settings checkbox verification on 27.4
(no FDA involved; `OPEN-1` stays copy-only in `safari-automation-steps` / `safari-setup-steps`). The
2026-12-28 owner-block status (`ls ~/Library/WebDriver`/container prefs `Operation not permitted`) is
kept as history. `RE13` `RT172`–`RT176` remain PENDING and need the owner's tag go-ahead
*(superseded 2027-01-01: `RE13` is DONE — `RT172`–`RT176` complete, `v1.0.0` released via `Release`
run `53168611630` with cask PR #58 merged `d15837d`; `RE12` is DONE and closed with `RT162` as the
one owner-run residual; the register `RT148`–`RT176` is exhausted and topic branches are pruned)*.

**What this epic owns (exact paths).**

| Path | What RE12 changes | Owner |
|---|---|---|
| `docs/epic-task-sheets/RE12-conformance-closure.md`, `docs/execution-prompts/RE12-conformance-closure.md` | this pair (registration, `RT148`) | direct edit |
| `docs/epic-task-sheets/RE13-release-0-9-0-1-0-0.md`, `docs/execution-prompts/RE13-release-0-9-0-1-0-0.md` | the paired RE13 artifacts (`RT148`) | direct edit |
| `docs/PROJECTPLAN.md` | §1–§4, §7.3, §7.4 registration of `RE12`/`RE13` (`RT148`); truth sweep (`RT169`) | direct edit |
| `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md` | RE12/RE13 rows, `Depends on`, `RT148`–`RT176` namespace, status board | direct edit |
| `.github/workflows/ci.yml` | the `tcc-integration` lane (`RT155`; `RD-34`) — the only new CI job | `config-writer` |
| `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/FakeRuntimeServer.swift`, `FakeRuntimeServerLifecycleTests.swift`, `TestEnvironment.swift`, `RecordingHudControlsTests.swift` | fake-server lifecycle race and HUD tick scheduler (`RT149`) | `tdd-swift-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/HUD/RecordingHudModel.swift` | injectable tick scheduler (`RT149`) | `tdd-swift-writer` |
| `crates/cu-service/src/recording.rs`, `crates/cu-service/src/admin.rs` | preview frame producer wiring (`RT150`) | `tdd-rust-writer` |
| `crates/cu-core/src/tools/get_app_state.rs`, `list_apps.rs`, `descriptions.rs`, `crates/cu-core/src/attachment.rs` | capture-error propagation, usage flags, clipboard restore (`RT151`, `RT152`, `RT154`) | `tdd-rust-writer` |
| `crates/cu-macos/src/ax/chromium.rs` | framework-based Electron/CEF classification (`RT153`) | `tdd-rust-writer` |
| `crates/cu-macos/examples/tcc_reidentity_probe.rs`, `examples/ax_conformance.rs` | live probe examples (`RT156`, `RT157`) | `tdd-rust-writer` |
| `scripts/tcc-reidentity-conformance.sh`, `scripts/ax-conformance.sh`, `scripts/signed-peer-conformance.sh`, `scripts/capture-conformance.sh` or `scripts/auth-mask-conformance.sh` | live conformance scripts (`RT156`–`RT159`) | `shell-code-writer` |
| `fixtures/conformance/` | client conformance vectors (`RT170`) | `config-writer` + `tdd-rust-writer` |
| `mockups/src/screens/control-spec.json`, `mockups/src/screens/01-panel-dashboard.tsx` | RC-05 Quit control (`RT164`) | `config-writer` / `tdd-typescript-writer` |
| `docs/ui-control-registry.json`, `docs/ui/UI-INVENTORY.md`, `docs/UI-CONTRACT.md`, `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-DATA-MAP.md`, `docs/ui/UI-GAP-REGISTER.md`, `docs/ui/UI-GEOMETRY.md`, `docs/ui/ui-measurements.json` | UI decisions and counts (`RT164`–`RT166`) | direct edit / `config-writer` |
| `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/CopyKeys.swift`, `Panel/DashboardView.swift`, `apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings`, `apps/AntonCU/Sources/AntonCU/RecordingHudWindow.swift`, `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/RouteRegistryTests.swift`, `RegistryDriftTests.swift`, `SnapshotSupport.swift`, `RouteSnapshotTests` goldens, `apps/AntonCU/Tests/AntonCUTests/AppShellTests.swift`, `LocalisationTests.swift` | RC-05 and RC-06 shell work (`RT164`, `RT165`) | `tdd-swift-writer` |
| `LICENSE` | MIT licence (`RT167`) | direct edit |
| `Cargo.toml` | `license = "MIT"` (`RT167`) | `config-writer` |
| `README.md`, `STATUS.md`, `TODO.md`, `docs/runbooks/*.md`, `docs/spikes/*.md`, `docs/spikes/00-README.md`, `docs/REVIEW-FINDINGS.md`, `docs/REQUIREMENTS.md`, `docs/CI-AND-RELEASE.md`, `docs/ARCHITECTURE.md` | docs truth sweep and decisions (`RT148`, `RT160`–`RT162`, `RT166`, `RT168`, `RT169`) | direct edit |
| `.gitignore` | defense-in-depth secret patterns (`RT171`) | `config-writer` |

**Verified starting state (2026-12-27).** `RE1`–`RE11` are DONE on
`docs/epic-task-sheets/00-README.md` (`:8-18`); PR #35 merged as `240b4ab` with PR #35 run
**52054322360**; no git tags and no GitHub releases exist (`git tag -l` empty, `gh release list`
empty). Post-merge `main` CI run **52055812800** at `240b4ab` is red: `Swift shell` failed on
`UDSClientInvokeTests.swift:92` "maps a reply with no value to a malformed-frame error" (got
`ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)` from a stale `FakeRuntimeServer`). Root cause
is an fd-reuse race in `FakeRuntimeServer.swift:140-150,152-154` (the thief is
`UDSClientTransportTests.missingToken` at `UDSClientTransportTests.swift:87-100`); local
reproduction during the 2026-12-27 audit showed two cross-server contamination failures in 260
full-suite `swift test --skip-build` runs. The secondary flake is
`RecordingHudControlsTests.swift:196-197` (the `now:` seam already exists at
`HUD/RecordingHudModel.swift:57,80-92`; the flake is the real `Task.sleep` display-timer loop at
`:123-137`). Versions are `0.1.0` (`Cargo.toml:13`; member pins `crates/cu-macos/Cargo.toml:23,37`,
`crates/cu-service/Cargo.toml:26,27,35`; `Cargo.lock:100,113,131`; `project.yml:38`). There is no
`LICENSE`; `Cargo.toml:18` is `LicenseRef-Proprietary`; `deny.toml:12-13` already allows `MIT`. The
control count is 120 (`docs/ui/UI-INVENTORY.md:12`); `RT164` makes it 121. `asc` v7.12.0 is at
`/opt/homebrew/bin/asc`; `minisign` 2.0.1 is at `/opt/homebrew/bin/minisign`; `~/traillens-signing/`
exists, with the keychain locked (see the recorded blocker above). Every acceptance below is an
obligation to verify, not a present result.

**Non-goals.**

- Do not add an automated docs gate (never), add any CI job beyond the `tcc-integration` lane, add
  `paths:` filters, or add telemetry/analytics/cloud upload (the Anton-CU service and shell ship
  none, `RD-7`; the tracked `telemetry/` reference docs and decompiled pseudocode are analysis
  material for the original KimiCU and are never compiled or linked). The optional `core-linux` job
  was removed by the 2026-12-27 CI trim (`RD-41`); at that trim `ci.yml` had `lint`, `test`, `swift`,
  `ui-registry` and `gate` only, with no `continue-on-error` anywhere (superseded 2026-12-27: `RT155`
  added the `tcc-integration` lane, so `ci.yml` now carries those five jobs plus `tcc-integration`,
  still with no `continue-on-error` anywhere).
- Do not add CJK/Chinese to docs or code; do not re-tag a published release; do not bump the
  version in a non-bump PR; do not commit `docs/re/`/`dist/`/signing material.
- Do not edit `TCC.db`, use `tccutil`, Bypass System Protections, or print signing key material.
- Do not invent source bytes: an unrecoverable source detail is an `RD` naming its target
  behaviour, never a guess.
- Do not rename, alias or renumber any `RT`/`RD`/`D`/`R`/`U`/`RC`/`OPEN`/`PR-`/`O-` id; additions
  append at the next free number.
- The Mac app is the scope; Windows/Linux stay out of scope (records kept platform-portable).
- `RE13` release tasks (`RT172`–`RT176`) are not part of this sheet; they live in
  `docs/epic-task-sheets/RE13-release-0-9-0-1-0-0.md`.

**Addendum.** None. `RT148`–`RT171` are the completion plan's `RE12` task set; no letter-suffixed
task was added and no existing id was renumbered.

---

## 2 Prerequisites & entry criteria

**Entry conditions (all must be true before the task that needs them starts).**

1. **`RE1`–`RE11` are DONE** on `main` at `240b4ab`; PR #35 merged with run `52054322360`; no git tag
   and no GitHub release exists.
2. **`RT148` registration merged** (Phase 1) before any other `RE12` task lands: the four plan files
   exist, both `00-README.md` boards carry `RE12`/`RE13` with `Depends on`, and `docs/PROJECTPLAN.md`
   §7.3 lists zero `OPEN` questions. `RT149` is DONE — merged via PR #36 (squash `86cb91e`,
   2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted; post-merge `main` CI run
   `52124309141` queued at the time of writing — record its conclusion when it completes).
3. **Phase 0 exit (de-risk):** the red `FakeRuntimeServerLifecycleTests` test fails with the
   predicted cross-server reply and its failing log is recorded; both conformance probes
   (`capture-conformance.sh`, `input-conformance.sh`) report ok on this arm64 Mac (or the host
   blocker is recorded and Phase 4 is held while Phases 1–3 proceed).
4. **Phase 4 entry (host readiness):** the owner has unlocked
   `~/traillens-signing/.work/build.keychain-db` (currently locked; `codesign`
   `errSecInternalComponent`), `security find-identity -v -p codesigning` shows
   `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, the harness grant is present
   (`~/Applications/Anton CU Harness.app`; System & App Protection Override -> Choose App), and the
   self-hosted runner `anton-tcc-arm64` is registered (`RT163`) before the lane run is expected
   green. This is a `BLOCKING:` for Phase 4 only. **Status 2026-12-27:** the runner is registered and
   online — self-hosted `markmacmini-2`, labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner
   v2.339.1 at `~/actions-runner` as the user LaunchAgent
   `actions.runner.mbuckaway.anton-cu.markmacmini-2`, verified online via `gh api
   repos/mbuckaway/anton-cu/actions/runners` (registered 2026-12-27). **Status 2026-12-28:** the
   first green lane run on `main` is **`52227710399`** (push, head `edfed53`, 2026-12-28): jobs
   `lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration` all success (lane steps
   T0–T7); the pre-merge validation `workflow_dispatch` run `52222684623` on branch head `c9bb2b9`
   was green including the lane; `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch
   `topic/re12-rt163-closeout`); `O-13`/`OPEN-7` resolved/closed.
5. **`RT164` (RC-05) entry:** the 1.0 UI-lock commit (`240b4ab`, PR #35) remains named in the freeze
   note; RC-05 adds the 121st control after the lock through the dated freeze-note addendum recorded
   by `RT148`, with the registry, inventory, copy deck, geometry measurement, mockups and snapshots
   all moved together.
6. **`RT167` entry:** `deny.toml:12-13` already allows `MIT`; `Cargo.toml:18` is
   `LicenseRef-Proprietary` with the RE1-LICENCE note to replace.
7. **`RT155` entry:** `docs/CI-AND-RELEASE.md` §2.1/§3.1 already sanction the non-PR `if:` on the
   non-gate lane (`CI-AND-RELEASE.md:277-278`); `RD-34` is registered in `ARCHITECTURE.md` in the
   same PR (the workflow-change RD required by §4.4). **Status 2026-12-28:** `RT155` is DONE — merged
   with PR #39 (squash `edfed53`, branch `topic/re12-tcc-integration`); the `tcc-integration` job is
   in `ci.yml` and `RD-34` is recorded in `docs/ARCHITECTURE.md` (registered by `RT148`); the first
   green `main` lane run is **`52227710399`** on `edfed53` (2026-12-28).
8. **No other PR is editing the shared docs tables** (`docs/PROJECTPLAN.md` §4/§7.3, both
   `00-README.md` boards) while `RT148`/`RT169` lands.
9. **`RE13` starts only after `RE12` exits:** every `RT148`–`RT171` merged with `Gate success`, the
   `tcc-integration` lane green on `main`, and the owner's go-ahead obtained before any `v*` tag.
   The lane half is satisfied: first green `main` lane run **`52227710399`** on `edfed53`
   (2026-12-28); `RT160` and `RT164`–`RT171` are DONE — merged with PR #42 (branch
   `topic/re12-rt160-rt171-closeout`); `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design and `RT162` remains the
   one open owner-run Safari Settings checkbox verification; the owner's go-ahead for `RE13`
   `RT172`–`RT176` remains (no tag yet).

**Scope guards (what this epic must not touch).**

- Do not add an automated docs check, the CI `docs` job (`Docs gate`) or `scripts/check-docs.sh`.
- Do not add a workflow job beyond `tcc-integration`; no new required context, no trigger-level
  `paths:`/`paths-ignore:` filter, no `continue-on-error`. `ci.yml` stays `lint`, `test`, `swift`,
  `ui-registry` and `gate` only (`RD-41`: the 2026-12-27 CI trim removed the optional `core-linux`
  job and the `cargo doc` step), plus the sanctioned `tcc-integration` lane that landed 2026-12-27
  (`RT155`, PR #39, squash `edfed53`, branch `topic/re12-tcc-integration`); no other job is added.
- Do not change `deny.toml`'s bans, the coverage floor, the `src/main.rs` exclusion or the
  required-context list.
- Do not rename a control id, route slug or title, copy key, test id, or frozen `D`/`RD`/`R`/`U` id;
  no source id is aliased.
- Do not edit the pinned binary or `artifacts/`; do not invent a source byte or a conformance pass.
- Do not commit `docs/re/`, `dist/`, `.p12`/`.p8`/`.pem` or any signing material or secret.
- Do not make `list_apps`, `screenshots_for`, AX inspection or preview framing call a new network /
  telemetry surface; `RD-7` and `RD-10` stay binding.

### 2.1 UI contract references

`RE12` changes the UI contract in `RT164`–`RT166` (RC-05, RC-06, RE6-O4 label fixes). Each document
below is the authority for the clause named; registration in `docs/PROJECTPLAN.md` §2.3 and the
matching reference blocks are completed by `RT148`.

| Document | What it governs |
|---|---|
| `docs/ui/README.md` | index, authority order, naming rules, the non-negotiable security posture |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, action, copy key (generated; 120 -> 121 at `RT164`) |
| `docs/ui/UI-DATA-MAP.md` | service operation / shell-state bindings, including `host:quit` and the HUD persistence table (`:178` unchanged) |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, VoiceOver labels and announcements (`§10` items 1–2) |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with a stable key, including `panel.quit` and the Safari setup copy |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview geometry; the panel height check after the Quit control |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting |
| `docs/ui/UI-GAP-REGISTER.md` | closed gaps and the §4 residual items (`RC-05`, `RC-06`, `RE6-O4`, `OPEN-1`; `PR-16` closed as superseded 2026-12-31) |

`docs/UI-CONTRACT.md` carries the route/control counts (§3 row 01 = 27, §5.1, §6) and the
description fixed at `:275`. RE11 owns the references; RE12 edits the content in the task that owns
each decision.

---

## 3 Task breakdown

### 3.1 Task table

| RT | Phase | Title | Kind | Owner writer | Proof / test name | Files |
|---|---|---|---|---|---|---|
| `RT148` | 1 | Register `RE12`/`RE13` in the plan document set | DOC | direct edit (docs; no code writer) | Four plan files exist; both boards carry `RE12`/`RE13`; `PROJECTPLAN.md` §7.3 zero `OPEN`; docs-only PR green on `Gate success` | `docs/PROJECTPLAN.md`, both `RE12`/`RE13` sheet+prompt pairs, both `00-README.md`, `docs/UI-CONTRACT.md`, `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-GAP-REGISTER.md`, `docs/CI-AND-RELEASE.md`, `docs/ARCHITECTURE.md` |
| `RT149` | 0, 2 | ShellKit fake-server lifecycle race + HUD display-timer flake (restore green `main`) | PORT | `tdd-swift-writer` | `FakeRuntimeServerLifecycleTests.swift` `a stopped server never accepts another server's connection`; injected HUD tick-scheduler test (`RecordingHudControlsTests.swift`); 100 consecutive local ShellKit full-suite runs; Swift line coverage ≥ 90% on touched files | `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/FakeRuntimeServer.swift`, `FakeRuntimeServerLifecycleTests.swift`, `TestEnvironment.swift`, `RecordingHudControlsTests.swift`, `Sources/ShellKit/HUD/RecordingHudModel.swift` |
| `RT150` | 3 | Preview frame producer wiring | PORT | `tdd-rust-writer` | Functional test through real `RecordingCoordinator` + real `PreviewStore` + `test-platform` `Capture` fake (`preview.get` `live` + decodable JPEG; stop `unavailable`; clear paths; failure mapping; no capture on `preview.get`; cap); `rt34_preview_frame_store` | `crates/cu-service/src/recording.rs`, `crates/cu-service/src/admin.rs`, `docs/DESIGN.md` §6.5, `docs/ARCHITECTURE.md`, `docs/PARITY.md`, RE3/RE8 sheet addenda |
| `RT151` | 3 | `screenshots_for` `CaptureError` propagation | PORT | `tdd-rust-writer` | Functional tests: primary capture failure and extra-window failure each produce the typed outcome; no silent swallow; 10 s cap and ≤ 3 extras unchanged | `crates/cu-core/src/tools/get_app_state.rs:741,768`, `docs/ARCHITECTURE.md` (`RD-35`), `docs/PARITY.md:415,420` |
| `RT152` | 3 | `list_apps` `include_usage`/`sort_by_usage` | PORT | `tdd-rust-writer` | Functional seam-backed tests: omitted/`false` never reads usage; `true` adds `last_used_date`/`use_count` when available; sort order; requires `include_usage=true`; description byte-for-byte | `crates/cu-core/src/tools/list_apps.rs`, `crates/cu-core/src/tools/descriptions.rs`, `crates/cu-macos` seam, `docs/ARCHITECTURE.md` (`RD-36`), `docs/PARITY.md` |
| `RT153` | 3 | AX framework inspection (Electron/CEF) | PORT | `tdd-rust-writer` | Functional seam-backed fixture tests: `Contents/Frameworks` inspection; existing `is_electron`/`has_cef`/`has_chromium_input_surface` unchanged for fixture apps | `crates/cu-macos/src/ax/chromium.rs`, `docs/ARCHITECTURE.md` (`RD-37`), `docs/PARITY.md:381-383` |
| `RT154` | 3 | Documented-limitations disposition sweep | PORT | `tdd-rust-writer` | Per item: red test + implementation or `RD` (`RD-38` clipboard; `U-25` live probe; `RD-39` route 07 timings; `RD-40` `permissions.guide`; `U-29`/`U-32` re-capture or confirm; `RD-29`–`RD-33` frozen) | `crates/cu-core/src/attachment.rs`, `docs/DESIGN.md:349,448,787`, `docs/PARITY.md:393,435,445,519,731`, `docs/ARCHITECTURE.md` §1.1 |
| `RT155` | 4 | `tcc-integration` lane in `ci.yml` (**DONE — merged with PR #39, squash `edfed53`**, branch `topic/re12-tcc-integration`) | INFRA | `config-writer` | Job `tcc-integration` (`TCC integration`): `runs-on: anton-tcc-arm64` (self-hosted runner `markmacmini-2`, labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, online 2026-12-27), non-PR `if:`, frozen selector with non-zero count assert, live capture + input steps, `RT156`–`RT159` steps; `RD-34` recorded; first green `main` lane run `52227710399` on `edfed53` (2026-12-28, steps T0–T7) | `.github/workflows/ci.yml`, `docs/CI-AND-RELEASE.md` §2.1/§3.1/§4.3, `docs/runbooks/permissions-and-tcc.md`, `docs/ARCHITECTURE.md` |
| `RT156` | 4 | Real-TCC re-identity proof (**DONE — merged with PR #38, squash `9c2bc79`**, branch `topic/re12-tcc-lane`) | TEST | `tdd-rust-writer` + `shell-code-writer` | Red-first Rust test for the pure assertion; `tcc_reidentity_probe` example + `scripts/tcc-reidentity-conformance.sh` exit 0 only on the exact granted/re-signed JSON relation; `HOST GRANT MISSING` pre-flight | `crates/cu-macos/examples/tcc_reidentity_probe.rs`, `scripts/tcc-reidentity-conformance.sh`, `docs/runbooks/permissions-and-tcc.md`, RE7 sheet |
| `RT157` | 4 | Real-AX conformance (**DONE — merged with PR #38, squash `9c2bc79`**, branch `topic/re12-tcc-lane`) | TEST | `tdd-rust-writer` + `shell-code-writer` | Red-first Rust test for the pure bounds check; `ax_conformance` example + `scripts/ax-conformance.sh` exit 0 only when every bound passes; ENTRY -> PASS run id in `docs/spikes/17-observation-plane.md` | `crates/cu-macos/examples/ax_conformance.rs`, `scripts/ax-conformance.sh`, `docs/spikes/17-observation-plane.md`, `docs/PARITY.md` AX rows |
| `RT158` | 4 | Live masked-auth-dialog proof (**DONE — merged with PR #38, squash `9c2bc79`**, branch `topic/re12-tcc-lane`) | TEST | `shell-code-writer` | `scripts/capture-conformance.sh` extension or `scripts/auth-mask-conformance.sh` exit 0 only on `{"auth_dialog_masked": true}` with non-blank control capture | `scripts/capture-conformance.sh` or `scripts/auth-mask-conformance.sh`, `docs/spikes/05-screencapturekit.md`, `docs/PARITY.md` shot rows |
| `RT159` | 4 | Real signed-peer positive proof (**DONE — merged with PR #38, squash `9c2bc79`**, branch `topic/re12-tcc-lane`) | TEST | `shell-code-writer` + `tdd-rust-writer` | `scripts/signed-peer-conformance.sh` exit 0 only on `{"signedPeer":"accepted","unsignedPeer":"rejected"}`; wired into the lane unconditionally | `scripts/signed-peer-conformance.sh` (+ companion client if needed), `docs/PROJECTPLAN.md:745`, `docs/REVIEW-FINDINGS.md` |
| `RT160` | 4 | Golden-host RT06 closeout (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; RT06 closed by disposition in `docs/spikes/15-golden-host.md`, host macOS 27.4 26D5036l, native 3440x1440, synthetic targets provisioned per run; RE1 Phase 0 checkbox ticked) | DOC | direct edit + `main session`/`owner` | Host-preparation items (fixed display scaling, synthetic-app provisioning) resolved or dispositioned on the adopted host; RE1 box ticked/clarified | `docs/spikes/15-golden-host.md`, `docs/spikes/00-README.md`, `docs/epic-task-sheets/RE1-walking-skeleton.md:1164-1166` |
| `RT161` | 4 | `PR-16` spike (Full Disk Access reaches the launch-agent child) — **SUPERSEDED/CLOSED 2026-12-31** by the zero-FDA Safari setup design: no FDA grant to prove, no Safari plist write to perform. Historical status: PENDING owner-run, owner-blocked 2026-12-28 | TEST | none (closed); `PR-16` closed as superseded in `docs/ui/UI-GAP-REGISTER.md`, `docs/PROJECTPLAN.md` §7.3, `docs/REVIEW-FINDINGS.md`, `docs/runbooks/safari-automation.md` | No FDA spike is run; do not implement an FDA probe, plist write or `mcp.safari.enable` | `docs/ui/UI-GAP-REGISTER.md` §4, `docs/PROJECTPLAN.md` §7.3, `docs/REVIEW-FINDINGS.md` 2026-12-31, `docs/runbooks/safari-automation.md` |
| `RT162` | 4 | `OPEN-1` spike (Safari Developer-features toggle) — **REMAINS OPEN (owner-run; the one remaining manual Safari check)**, updated 2026-12-31 zero-FDA revision: verify on Safari 27.4 that Safari Settings ▸ Advanced ▸ Show features for web developers + Developer ▸ Allow remote automation and external agents, quit/reopen Safari, then the FDA-free probe yields `Enabled`, and whether Show features is a strict prerequisite; no FDA and no plist write involved | TEST | `owner`-run; `config-writer` for copy deck / control-spec; direct edit | Owner-run result recorded; copy-only `safari-automation-steps` / `safari-setup-steps`, `UI-COPY-DECK.md`, Safari runbook and §7.3 updated; `OPEN-1` stays copy-only (no probe/control/state) | `mockups/src/screens/control-spec.json`, `docs/ui/UI-COPY-DECK.md`, `docs/runbooks/safari-automation.md`, `docs/PROJECTPLAN.md` §7.3, `docs/ui/UI-GAP-REGISTER.md` §4 |
| `RT163` | 4 | Runner registration + first green lane run (**DONE — merged with PR #41, squash `6ae4d01`**, branch `topic/re12-rt163-closeout`; first green `main` lane run `52227710399` on `edfed53`, 2026-12-28; `O-13`/`OPEN-7` closed) | INFRA | `main session` + `owner` | `gh api repos/mbuckaway/anton-cu/actions/runners` shows the runner online; lane triggered on `main`, green, run id recorded (`52227710399`; validation run `52222684623` on branch head `c9bb2b9`) | `docs/CI-AND-RELEASE.md` §2.1/§3.1/§7/§8/§11, `STATUS.md`, `TODO.md`, `README.md`, `PROJECTPLAN.md`, spikes 05/06/17/25 |
| `RT164` | 5 | RC-05 Quit entry point (121st control) (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; 121 controls, 01 dashboard 27, 313 copy keys, `panel-dashboard.quit` role `button` action `host:quit` copyKey `panel.quit`; registry regenerated, snapshot golden updated, mockup build + `measure-mockups --check` OK) | PORT | `tdd-typescript-writer` (TSX), `tdd-swift-writer` (Swift), `config-writer` (JSON), direct edit | `RouteRegistryTests` 121 controls + a11y id `anton-cu.panel-dashboard.quit` + VoiceOver label `Quit Anton-CU` + `CopyKeys.all.count == 313`; `RegistryDriftTests` 121; `AppShellTests`/`LocalisationTests` 313; snapshot goldens; `gen-ui-registry --check` reports 121 | `mockups/src/screens/control-spec.json`, `mockups/src/screens/01-panel-dashboard.tsx`, `CopyKeys.swift`, `Localizable.xcstrings`, `DashboardView.swift`, `RouteRegistryTests.swift`, `RegistryDriftTests.swift`, `SnapshotSupport.swift`, `RouteSnapshotTests` goldens, `AppShellTests.swift`, `LocalisationTests.swift`, UI docs, `docs/ui-control-registry.json`, `docs/ui/UI-INVENTORY.md` |
| `RT165` | 5 | RC-06 HUD origin persistence + arrow nudge (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`y`, restored clamped to the visible frame, nudge/drag/fitContent persist; 6 new tests, app tests 34) | PORT | `tdd-swift-writer` | Red tests: origin persists to `UserDefaults` and restores clamped to visible frame on relaunch; arrow nudge works and updates persisted origin | `apps/AntonCU/Sources/AntonCU/RecordingHudWindow.swift`, `docs/ui/UI-BEHAVIOUR.md` §10 item 2, `docs/ui/UI-DATA-MAP.md`, `docs/ui/UI-GAP-REGISTER.md` |
| `RT166` | 5 | RE6-O4 disposition + label fixes (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; fallback (a) closed, preview-frame-shape mislabels corrected in UI-GAP-REGISTER, UI-CONTRACT and the RE11 sheet) | DOC | direct edit | Fallback (a) recorded closed in RE6 sheet §12 and prompt; three mislabels fixed; `UI-DATA-MAP.md:178` unchanged | `docs/epic-task-sheets/RE6-menu-bar-app.md`, `docs/execution-prompts/RE6-menu-bar-app.md`, `docs/ui/UI-GAP-REGISTER.md:146`, `docs/UI-CONTRACT.md:275`, `docs/epic-task-sheets/RE11-ui-contract-conformance.md:615` |
| `RT167` | 5 | MIT `LICENSE` (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; MIT `LICENSE` © 2026 Mark Buckaway, `[workspace.package] license = "MIT"`, SPDX headers in 400 source files changed from `LicenseRef-Proprietary` to `MIT`, `cargo deny check` green) | INFRA | `config-writer` + direct edit | `LICENSE` (MIT, © 2026 Mark Buckaway); `Cargo.toml` `license = "MIT"`; `cargo deny check licenses` green; README licence section; recorded in `REQUIREMENTS.md`/`REVIEW-FINDINGS.md` | `LICENSE`, `Cargo.toml:18`, `README.md`, `docs/REQUIREMENTS.md`, `docs/REVIEW-FINDINGS.md` |
| `RT168` | 5 | Homebrew docs fix (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; explicit-URL tap only: `brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask anton-cu`) | DOC | direct edit | README §Install -> Homebrew and release runbook document only the explicit-URL form; three-part shorthand claim removed; explains the missing `homebrew-anton-cu` repo | `README.md`, `docs/runbooks/release-signing.md:590-598` |
| `RT169` | 5 | Docs truth sweep (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; docs truth sweep + stale comment fixes in `lifecycle.rs`/`dispatch.rs`/`admin.rs`; Swift app 34 tests, ShellKit 256, Rust 4914 default / 4961 feature-on, coverage 92.12% lines / 90.70% branches) | DOC | direct edit (+ `tdd-rust-writer` comment-only for two `.rs` files) | Every listed stale/contradictory statement corrected; failed run 52055812800, RT149 green run, PR #35 squash `240b4ab` and run `52054322360` recorded; stale comments fixed; Swift/Rust tests stay green | `docs/PARITY.md`, `docs/runbooks/protocol-compatibility.md`, `docs/runbooks/local-development.md`, `docs/PROJECTPLAN.md`, `STATUS.md`, `TODO.md`, `docs/epic-task-sheets/00-README.md`, `docs/REVIEW-FINDINGS.md`, `docs/spikes/00-README.md`, `docs/epic-task-sheets/RE3-screenshots.md`, `RE8-record-replay.md`, `RE11` exit evidence, `crates/cu-core/src/lifecycle.rs:6-7,27`, `dispatch.rs:70,369` |
| `RT170` | 5 | Client conformance vectors (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; `fixtures/conformance/` 8 vectors + `README.md`, functional test `conformance::conformance_vectors_round_trip`, `cu-core` functional count 24, cited from `protocol-compatibility.md`) | TEST | `tdd-rust-writer` + `config-writer` | Codec round-trip functional test over `fixtures/conformance/` vectors for `hello`, `invoke`, `cancel` and reply shapes; cited from `protocol-compatibility.md`; `TODO.md:241-242` closed | `fixtures/conformance/`, codec test, `docs/runbooks/protocol-compatibility.md`, `TODO.md` |
| `RT171` | 5 | Repo hygiene (**DONE — merged with PR #42**, branch `topic/re12-rt160-rt171-closeout`; `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`, stale refs pruned, release-signing runbook note) | INFRA | `main session` + `config-writer` | `git fetch --prune` drops both stale refs; `.gitignore` carries `*.p12`, `*.p8`, `*.pem`, `.env`, `.env.*` after confirming no tracked file matches; note in release runbook | `.gitignore`, `docs/runbooks/release-signing.md` |

### 3.2 Phase / owner / exit mapping

| Phase | Tasks | Owner | Measurable Exit (completion plan) |
|---|---|---|---|
| 0 — De-risk: prove the ShellKit race and confirm the arm64 lane host | 0.1 (`RT149` red half); 0.2 host readiness | `main session` + `owner` (host commands) + `tdd-swift-writer` | **0.3:** the red lifecycle test fails with the predicted cross-server reply and its failing log is recorded; both conformance probes report ok on this host (or the host blocker is recorded and Phase 4 is held). |
| 1 — Register `RE12` and `RE13` in the plan document set | `RT148` | direct edit (docs; no code writer) | **1.2:** the four new plan files exist, both boards carry `RE12`/`RE13` with `Depends on`, `PROJECTPLAN.md` §7.3 lists zero `OPEN` questions, and the docs-only PR is merged with `Gate success` green. |
| 2 — Restore a green `main`: fix the ShellKit fake-server race | `RT149` | `tdd-swift-writer` (PR by `main session`) | **2.4:** post-merge `main` CI run on the merge commit is green (`Gate success` = success, `Swift shell` = success); the ShellKit full suite passes 100 consecutive local runs; Swift line coverage ≥ 90% on every touched ShellKit file (`swift test --enable-code-coverage` + `xcrun xccov view --report`). `RT149` merged via PR #36 as squash `86cb91e` (2026-12-27; branch `topic/re12-shellkit-fake-server-race` deleted); post-merge `main` CI run `52124309141` was queued at the time of writing — record its conclusion and verify `Gate success`/`Swift shell` green when it completes. |
| 3 — Close the dropped and documented functional gaps | `RT150`–`RT154` | `tdd-rust-writer` (tests first; `mockall` `#[automock]` doubles; unit + functional categories) | **3.7:** `preview.get` serves a live decodable frame from a real recording session (functional test green; `rt34_preview_frame_store` and the new coordinator test green); `screenshots_for` no longer swallows errors (typed test green + `PARITY.md` row updated); `list_apps` honours both flags (tests green + row updated); Electron/CEF classification is framework-based (tests green + rows updated); every `RT154` item is implemented or `RD`-frozen with a citation; Rust coverage ≥ 90% line AND ≥ 90% branch, default and feature-on suites green. |
| 4 — Live conformance on Mac ARM: the TCC lane | `RT155`–`RT163` | `config-writer` (`ci.yml`), `tdd-rust-writer` (examples), `shell-code-writer` (scripts), `main session` + `owner` (runner, host proofs, docs) | **4.11:** a `tcc-integration` run on `main` is green with a recorded run id and all six live-proof steps pass (capture, input, TCC re-identity, real AX, masked auth dialog, signed peer); `O-13`/`OPEN-7` are closed in every doc; `PR-16` is closed as superseded (2026-12-31 zero-FDA design) and `OPEN-1` stays copy-only pending the owner-run `RT162` checkbox verification; RT06 is closed or precisely frozen. **Status 2026-12-31:** `PR-16`/`RT161` superseded/closed by the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari Settings checkbox verification on 27.4. **Status 2026-12-28:** the `tcc-integration` lane landed (`RT155`, PR #39, squash `edfed53`) and its first green `main` run is **`52227710399`** on `edfed53` (2026-12-28), with all six live-proof steps passing (lane steps T0–T7) and `O-13`/`OPEN-7` closed (`RT163` DONE — merged with PR #41, squash `6ae4d01`, branch `topic/re12-rt163-closeout`); `RT160` DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`): RT06 closed by disposition in `docs/spikes/15-golden-host.md` (host macOS 27.4 26D5036l, native 3440x1440, synthetic targets provisioned per run; RE1 Phase 0 checkbox ticked); `RT161`/`RT162` were PENDING owner-run at that revision; superseded 2026-12-31 — `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162` remains open owner-run. Phase 4 is complete except `RT162`. |
| 5 — UI decisions, licence, repository and documentation truth | `RT164`–`RT171` | `tdd-typescript-writer` (mockups), `tdd-swift-writer` (shell), `tdd-rust-writer` (vectors test), `config-writer` (JSON/manifests), direct edit (docs) | **5.10:** `node scripts/gen-ui-registry.mjs --check` reports 121 controls with `panel-dashboard.quit` present; `RouteRegistryTests` asserts 121 + the a11y id + VoiceOver label + `CopyKeys.all.count == 313` green; `RegistryDriftTests` 121 green; the other 312 -> 313 assertions green; `measure-mockups.mjs --check` and the mockup build green; `UI-GAP-REGISTER.md` §4 has zero open rows (`RC-05`, `RC-06`, `RE6-O4`, `PR-16` closed; `OPEN-1` stays copy-only and `RT162` is the one open owner-run Safari Settings checkbox check; 2026-12-31 zero-FDA revision: registry **137 controls / 319 copy keys**); `LICENSE` is MIT and `cargo deny check licenses` green; README Homebrew section carries only commands that work; the truth sweep is merged; the conformance-vector test is green; no stale `topic/*` remote refs remain. **Status 2026-12-28:** `RT164`–`RT171` DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`): 121 controls / 313 copy keys with `panel-dashboard.quit`; `measure-mockups.mjs --check` and the mockup build green; HUD origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`y` (6 new tests, app tests 34); MIT `LICENSE` + `Cargo.toml` `[workspace.package] license = "MIT"` + SPDX headers in 400 source files; Homebrew docs explicit-URL only; truth sweep and 8 conformance vectors land (Swift app 34 tests, ShellKit 256, Rust 4914 default / 4961 feature-on, coverage 92.12% lines / 90.70% branches); `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`; `UI-GAP-REGISTER.md` §4 closed for `RC-05`, `RC-06`, `RE6-O4`, while `OPEN-1`/`PR-16` await the owner-run spikes. Phase 5 is complete pending this PR's merge. |

### 3.3 Task detail (from the completion plan)

**`RT148` — Register `RE12` and `RE13` in the plan document set [DOC] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Extend `docs/PROJECTPLAN.md`: §1 status; §2.1 rows `RE12`/`RE13`; §2.2 deliverables and `Depends on`;
§2.3 dated freeze-note addendum (RC-05 adds a control after the 1.0 UI lock; the lock commit stays
`240b4ab`); §4 task breakdown `RT148`–`RT176`; §7.3 decisions (`Q9` → RESOLVED D-17/RD-8, `Q11` →
RESOLVED fallback (a) with `RE6-O4` closed, `Q15` already resolved, Safari-toggle → `RT162`, FDA →
`RT161` — superseded 2026-12-31: `RT161`/`PR-16` closed as superseded, `RT162` remains open owner-run); §7.4 dated 2026-12-27 entry with the audit outcome and owner decisions 1–8. Write the two
epic sheets and two prompts (12-section template). Update both `00-README.md` boards (rows,
`Depends on`, `RT148`–`RT176` namespace row). Record decisions in `docs/UI-CONTRACT.md`,
`docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-GAP-REGISTER.md` (`RC-05`/`RC-06`/`RE6-O4`),
`docs/CI-AND-RELEASE.md` (0.9.0 rehearsal in §4.4/§5/§8; `OPEN-7` lane plan), and
`docs/ARCHITECTURE.md` (`RD-34` workflow change for the lane per `CI-AND-RELEASE.md` §4.4). No
code, no UI count changed here.

**`RT149` — ShellKit fake-server lifecycle race + HUD display-timer flake [PORT] — DONE — merged via
PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted).**
Red half (Phase 0.1): add an internal `serveGate: DispatchSemaphore?` seam and
`FakeRuntimeServerLifecycleTests.swift` test `a stopped server never accepts another server's
connection`: park `serve()` before `accept()`; call `stop()`; create a second `FakeRuntimeServer` on
a fresh `TestEnvironment` (Darwin allocates the lowest free fd, so it takes the closed fd number);
release the first gate; connect a client to the second server and assert the reply is the second
server's `.missingValue` -> `.malformedFrame`. Against unmodified `FakeRuntimeServer` the test must
FAIL with `ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)` from the stale server; record the
failing output. Green half (Phase 2.1): `serve()` owns closing `listenFD` (`defer`); `stop()` only
sets a lock-protected `isStopped` flag and signals (no `shutdown`/`close`); `serve()` waits for a
pending connection with `poll(listenFD, POLLIN, 20)` while checking the flag, calls the blocking
`accept()` only after `poll` reports a real connection, and returns without accepting when stopped;
keep `.hang` (`stopSignal`) working. Correct the misleading comment at `TestEnvironment.swift:15-16`
(keep the full UUID). Keep the existing `UDSClientInvokeTests`, `UDSClientTransportTests` and
`UDSClientHandshakeTests` suites green. Phase 2.2: red test first, inject the tick scheduler into
`HUD/RecordingHudModel.swift` `startDisplayTimer` (replace the un-injected `Task.sleep(for:
interval)` with an injectable sleeper/tick driver; the `now:` seam already exists) and assert
`displayTickCount` advances via the injected ticks with no real sleep; keep
`RecordingHudControlsTests.swift:196-197` deterministic. Phase 2.3: run the gates, wait for `Gate
success`, squash-merge, delete the branch, record the post-merge `main` CI run id.

**Verification record (2026-12-27).** Red-first: the lifecycle test failed against the unmodified
server with `ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)`. After the fix the ShellKit full
suite ran 150 + 200 consecutive clean runs (350 clean runs); the first 100-run loop had one failure
at run 81 whose log was truncated and which overlapped a branch checkout / concurrent doc edits —
not reproduced in 350 later runs. Swift line coverage of the touched `HUD/RecordingHudModel.swift`
= 91.67% (180 lines). PR #36 squash-merged to `main` on 2026-12-27 as `86cb91e`
(`RE12 RT149: fix ShellKit fake-server fd-reuse race and HUD timer flake (#36)`); branch
`topic/re12-shellkit-fake-server-race` deleted (remote and local). Post-merge `main` CI run
`52124309141` was queued/in progress at the time of writing (not claimed green; record its
conclusion when it completes). **Superseded 2026-12-28:** a second ShellKit flake —
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (hide-during-status.get) — was fixed in
PR #40 (squash `142493e`): `FakeRuntimeServer` gained an optional `adminReplyGate`; the flake was
observed on PR #39 run `52222681677` at `DashboardRestartTests.swift:108`. The post-merge `main` CI
run `52124309141` is green (§11).

**`RT150` — Preview frame producer wiring [PORT] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Red tests first (functional, through the real `RecordingCoordinator` + real `PreviewStore` with the
repo's `test-platform` `Capture` fake): session start -> `preview.get` returns `live` + a decodable
JPEG frame; stop -> `unavailable`; limit expiry/shutdown/recovery clear the frame; a capture failure
leaves the prior frame or `unavailable` per the frozen state mapping; `preview.get` never captures;
cap respected. Implement: thread the shared `PreviewStore` + the capture seam into
`crates/cu-service/src/recording.rs` (`start_session` on live start, bounded 1 Hz frame capture
while live, `end_session` on every stop path), replace `admin.rs:1651`'s stale comment. The
live-proof disposition is two halves: the capture half of the chain is the production
ScreenCaptureKit path proven live by `scripts/capture-conformance.sh` in the lane; the
coordinator -> store -> `preview.get` half is proven by the functional test above; record the
disposition in `docs/DESIGN.md` §6.5. Update `docs/DESIGN.md` §6.5, `docs/ARCHITECTURE.md`,
`docs/PARITY.md` notes, and the RE3/RE8 sheet addenda (the dropped RE3 -> RE8 hand-off).

**`RT151` — `screenshots_for` `CaptureError` propagation [PORT] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Red tests first (unit, `crates/cu-core/src/tools/get_app_state/tests.rs`): a primary capture failure
and an extra-window failure each produce the typed outcome chosen from the source notes; no silent
swallow; the 10 s cap and ≤ 3 extras stay unchanged. Implemented: `screenshots_for` returns
`std::result::Result<(Vec<Attachment>, bool, usize), Box<Result>>`; both callers (`run_ax` Full mode
and `image_result`) propagate `Err(result) => return *result` (also covering `get_window_state` via
delegation); a primary or extra-window `CaptureError` returns `Result::failure(error.to_string())`
(`ok:false`, defaults plus `error`), stopping at the first failing window and publishing no snapshot;
`CaptureError` Display stays verbatim (`Message`/`Crop`) and `PermissionDenied` maps to
`"screen recording permission denied"`; no `error_code`, `screenshot_error_code` or recovery is
invented; `Mode::Ax` is unchanged. Minted `RD-35` and `PARITY.md` `D-38`; the `Shot/attachment`
(`shot09`) row flips to `fixed` and the gate summary totals become 143 `match` · 34 `fixed`
(177 rows). New tests: `test_get_app_state_screenshots_for_capture_seam_ok_and_error_paths`,
`test_get_app_state_screenshots_for_message_error_uses_display_text`,
`test_get_app_state_screenshots_for_crop_error_uses_display_text`,
`test_get_app_state_screenshots_for_permission_denied_uses_display_text`,
`test_get_app_state_full_mode_primary_capture_failure_returns_failure_without_publish`,
`test_get_app_state_full_mode_extra_capture_failure_returns_failure_without_publish`,
`test_get_app_state_image_mode_capture_failure_returns_failure`.

**`RT152` — `list_apps` `include_usage`/`sort_by_usage` [PORT] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Red tests first (unit, seam-backed): omitted/`false` never reads usage metadata;
`include_usage=true` adds `last_used_date`/`use_count` "when available" and omits absent keys;
`sort_by_usage=true` sorts `use_count` descending, then `last_used_date` descending, missing
metadata last, with a stable full tie; `sort_by_usage` without `include_usage` is a no-op with
default order — matching the live description (`descriptions.rs:13`) byte-for-byte (unchanged).
Implemented: `cu-core::platform::AppUsage` and the default `ProcessAndWindows::app_usage` seam
(`None`); `AppEntry` gains `last_used_date`/`use_count` (`skip_serializing_if = "Option::is_none"`,
old four-key payload unchanged) plus `with_usage`; `list_apps::run` stamps usage only when
`include_usage` and sorts with the stable `compare_usage` comparator only when
`include_usage && sort_by_usage`; `cu-macos` reads Spotlight `kMDItemLastUsedDate`/`kMDItemUseCount`
synchronously through `NSMetadataItem` behind the injectable `UsageMetadataSource` trait, resolves
the bundle path from a running app `bundleURL` or the installed roots, and formats
`last_used_date` as ISO 8601 UTC seconds (`2026-12-27T12:34:56Z`). Minted `RD-36` (0.7.10 symbol
citations, unrecovered source date format, no-op `sort_by_usage` without `include_usage`, read-only
Spotlight fallback omits keys) and updated the `PARITY.md` `list_apps` row. New tests:
`test_list_apps_run_omitted_usage_never_reads_usage`,
`test_list_apps_run_include_usage_false_never_reads_usage`,
`test_list_apps_run_sort_by_usage_without_include_usage_is_noop`,
`test_list_apps_run_include_usage_stamps_last_used_date_and_use_count`,
`test_list_apps_run_include_usage_missing_metadata_omits_keys`,
`test_list_apps_run_include_usage_stamps_only_present_field`,
`test_list_apps_run_include_usage_queries_each_entry`,
`test_list_apps_compare_usage_orders_use_count_descending`,
`test_list_apps_compare_usage_orders_some_use_count_before_none`,
`test_list_apps_compare_usage_breaks_tie_on_last_used_date_descending`,
`test_list_apps_compare_usage_dates_descending_when_use_count_absent`,
`test_list_apps_compare_usage_orders_some_date_before_none`,
`test_list_apps_compare_usage_orders_missing_metadata_after_present`,
`test_list_apps_compare_usage_missing_metadata_both_returns_equal`,
`test_list_apps_compare_usage_full_tie_returns_equal`,
`test_list_apps_run_sort_by_usage_orders_usage_and_missing_last`,
`test_list_apps_run_sort_by_usage_is_stable_on_full_tie`;
platform tests `test_platform_app_usage_default_returns_none`,
`test_platform_app_entry_new_leaves_usage_none`,
`test_platform_app_entry_with_usage_serializes_six_keys`,
`test_platform_app_entry_with_usage_omits_absent_keys`,
`test_platform_app_entry_deserializes_old_payload_without_usage`,
`test_platform_app_usage_mock_returns_configured_usage`; macOS seam tests
`test_apps_mac_apps_app_usage_delegates_to_usage_source`,
`test_apps_mac_apps_app_usage_returns_none_when_source_returns_none`,
`test_apps_spotlight_usage_metadata_returns_none_for_missing_bundle`,
`test_apps_spotlight_usage_metadata_returns_none_for_unindexed_bundle`,
`test_apps_format_last_used_date_returns_iso8601_utc_seconds`,
`test_apps_usage_from_parts_returns_none_when_both_absent`,
`test_apps_usage_from_parts_maps_both_fields`,
`test_apps_usage_from_parts_maps_a_single_field`,
`test_apps_installed_bundle_path_finds_matching_bundle`,
`test_apps_installed_bundle_path_returns_none_for_missing_bundle`,
`test_apps_installed_bundle_path_skips_missing_root`,
`test_apps_installed_bundle_path_skips_non_app_child`,
`test_apps_running_bundle_path_from_returns_matching_path`,
`test_apps_running_bundle_path_from_skips_match_without_path`,
`test_apps_running_bundle_path_from_returns_none_for_missing_bundle`.

**`RT153` — AX framework inspection [PORT] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Red tests first (functional, seam-backed fixtures): Electron/CEF classification comes from
inspecting the app bundle's `Contents/Frameworks` (an injectable host seam) rather than
bundle-id/display-name markers; existing `is_electron`/`has_cef`/`has_chromium_input_surface`
results unchanged for the fixture apps. Implement in `crates/cu-macos/src/ax/chromium.rs`, remove
the "Target heuristic OPEN" comments, mint `RD-37`, update `PARITY.md:381-383`. If
`describe_node`'s exact format is unrecoverable, mint its RD and keep the documented heuristic.
**Landed:** `inspect_bundle_frameworks` and the `BundleInfoSource` host seam in `crates/cu-macos/src/ax/chromium.rs`, wired through `classify_app_pid` into `LiveObservation`, `input/set_value`, `input/type_text` and `input/scroll`; fixture `fixtures/kimicu-0.7.10/ax/bundle-frameworks.json` (manifest row `ax10`, tests `-P functional: ax::ax10_bundle_frameworks` and the `ax::chromium::tests` unit set); **RD-37** minted and **RD-42** mints the frozen `describe_node` heuristic; `PARITY.md:381-383` updated.

**`RT154` — Documented-limitations disposition sweep [PORT] — DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27).**
Each item is either a red test + implementation, or an RD with a rationale — never invented bytes:
clipboard non-text refusal + pending clipboard restore (`DESIGN.md:349`) -> implement or `RD-38`;
`U-25` prior-snapshot/index usability -> run the live probe on the granted host, record the result,
close or RD (`PARITY.md:393,731`); preview route 07 stack limit / first-frame / idle timings ->
`RD-39` with recorded target values (`PARITY.md:519`); `permissions.guide` scope visibility ->
`RD-40` accepted public-API constraint (`DESIGN.md:448,787`); `U-29`/`U-32` fixture caveats ->
re-capture with the missing evidence where the host allows, else confirm the caveat; confirm
`RD-29`…`RD-33` remain frozen (no change).
**Landed:** clipboard non-text refusal and pending shutdown restore wired through the `cu-service`
lifecycle `ClipboardRestoreHook`, frozen under **RD-38 / D-39** (`crates/cu-macos/src/input/paste_deliver.rs`, `crates/cu-service/src/lifecycle.rs`, `crates/cu-service/src/main.rs`; `paste_deliver::tests` and `lifecycle::tests`); preview route 07 1 Hz refresh implemented in the shell (`Preview/PreviewRefresh.swift`, `PreviewWindow.swift`) with the stack/refresh/no-timeout targets frozen under **RD-39** (`PreviewRefreshLoopTests`, `PreviewRefreshRetryTests`, `PreviewRouteTests`, `PreviewLifecycleReviewTests`); **RD-40** mints the `permissions.guide` grant-scope acceptance (public probes return Boolean only; no scope field/probe API/admin op; `privacy_and_security_root` fallback); `U-25` prior-snapshot/index usability stays `null`/unresolved with the 2026-12-27 host state and owner-run prerequisite recorded in `docs/spikes/17-observation-plane.md` and `PARITY.md:393,735` (no value guessed; proven skip/no-publish contract unchanged); `U-29`/`U-32` fixture caveats confirmed 2026-12-27 in `PARITY.md:435,445` and `docs/spikes/06-input-injection.md` (owner-run re-capture prerequisite recorded); `RD-29`–`RD-33` confirmed frozen unchanged; `docs/ARCHITECTURE.md` §1.1, `docs/DESIGN.md`, `docs/PARITY.md` and `docs/runbooks/permissions-and-tcc.md` §1a updated.

**`RT155` — `tcc-integration` job in `.github/workflows/ci.yml` [INFRA] — DONE — merged with PR #39 (squash `edfed53`, branch `topic/re12-tcc-integration`).**
`.github/workflows/ci.yml` gains the `tcc-integration` job (name `TCC integration`; commit
`044605b` on `topic/re12-tcc-integration`): `runs-on: anton-tcc-arm64`, `if: github.event_name !=
'pull_request'` (sanctioned at `CI-AND-RELEASE.md:277-278`; the lane is not a `needs:` of `gate`,
not a required context, no `continue-on-error`, no `paths:` filter), `timeout-minutes: 60`, job env
`DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`;
pinned `actions/checkout` (v7.0.1) and `taiki-e/install-action` (v2.91.1) with
`cargo-nextest@0.9.152`. Steps: T1 frozen selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` with a
count assert `== 17` then `cargo nextest run --locked`; T2 `scripts/capture-conformance.sh --output
…` + `status: ok`; T3 `bash scripts/input-conformance.sh --timeout-ms 2000 --output …` + `overall:
ok`, `accessibility: true`, `screen_recording: true`; T4 `scripts/tcc-reidentity-conformance.sh
--output …` + `verdict == "PASS"` with granted harness `true`/`true` and resigned copy
`false`/`false`; T5 `scripts/ax-conformance.sh --output …` + `status: ok`; T6
`scripts/auth-mask-conformance.sh --output …` + `auth_dialog_masked: true`; T7
`scripts/signed-peer-conformance.sh --output …` + `signedPeer: accepted`, `unsignedPeer: rejected`.
The self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; runner
v2.339.1 at `~/actions-runner` as the user LaunchAgent
`actions.runner.mbuckaway.anton-cu.markmacmini-2`) was registered 2026-12-27 and verified online via
`gh api repos/mbuckaway/anton-cu/actions/runners`. `RD-34` is recorded in `docs/ARCHITECTURE.md`
(registered by `RT148`); the §4.4 workflow-change reviewer note applies to PR #39. **Superseded
2026-12-28:** PR #39 merged to `main` as squash `edfed53`; the pre-merge validation
`workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including the lane, and
the first green lane run on `main` is **`52227710399`** (push, head `edfed53`, 2026-12-28) with
`lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration` all success (lane steps
T0–T7); `O-13`/`OPEN-7` are resolved and `RT163` is DONE — merged with PR #41 (branch
`topic/re12-rt163-closeout`); PR #40 (squash `142493e`) deflaked
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer` optional
`adminReplyGate`; flake seen on PR #39 run `52222681677` at `DashboardRestartTests.swift:108`).
Docs scope (per the plan): `CI-AND-RELEASE.md`
§2.1/§3.1/§4.3, `docs/runbooks/permissions-and-tcc.md` §1b + a new lane-host setup section
(keychain unlock, LaunchServices launch, Choose App grant, relaunch, verify commands; never edit
`TCC.db`); the docs' "17 grant-dependent rows" wording is corrected to what the lane actually
proves (the `in::` rows are TCC-free; the lane's live proofs are the conformance
scripts/examples).

**`RT156` — Real-TCC re-identity proof [TEST] — DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`).**
Red-first unit tests for the pure verdict landed first and failed to compile; then the helper and
runner landed. `crates/cu-macos/src/permissions/reidentity.rs`
(`cu_macos::permissions::reidentity`; unit tests `permissions::reidentity::tests::test_reidentity_*`,
8 tests) classifies the granted-harness and resigned-copy probe results: `PASS` only when the
granted harness reports `{accessibility:true,screen_recording:true}` and the resigned copy reports
`{false,false}`; `HOST_GRANT_MISSING` whenever the granted harness reports false for either probe
(never a silent pass); `FAIL` for any other relation such as an inherited grant.
`crates/cu-macos/examples/tcc_reidentity_probe.rs` runs the two non-prompting probes
(`PermissionRuntime::system().probe()`) and prints one JSON object with `accessibility`,
`screen_recording`, its own `bundle_id` and `cdhash` when it runs inside a bundle (absent values are
null and never fail the probe), and `status`. `scripts/tcc-reidentity-conformance.sh` builds the
example, signs bundle A `ca.buckaway.anton-cu.harness` with the Developer ID identity and hardened
runtime, launches it via LaunchServices, copies it to bundle B with the same bundle id re-signed ad
hoc (`codesign --force --sign -`) so the CDHash and designated requirement differ, launches B via
LaunchServices, and writes the combined JSON to `--output`; it exits 0 only on `PASS` and exits
non-zero with `HOST GRANT MISSING` when the granted harness lacks either grant. Golden-host run
2026-12-27: `scripts/tcc-reidentity-conformance.sh --output /tmp/tcc-reidentity-conformance.json`
exited 0 with granted harness `{accessibility:true,screen_recording:true}` (CDHash
`2644c69f803c89b682ac013cca88b7fe7b710900`) and resigned copy
`{accessibility:false,screen_recording:false}` (CDHash `39f87fb88898c76a1cd82060efd8e9072cc67bcf`),
`verdict: PASS`, `status: ok`; recorded in `docs/runbooks/permissions-and-tcc.md` §1c and the RE7
sheet `OPEN-7` note. No TCC prompt, `TCC.db` edit or `sudo` was used; the mechanism is an example
binary plus script, never a nextest selector or `#[ignore]` test. The result is a host-run record,
not a CI run id (recorded while the `RT155` lane was pending; superseded 2026-12-28: `RT155`
merged with PR #39 (squash `edfed53`); the first green lane run on `main` is **`52227710399`** on
`edfed53` (2026-12-28) with the lane steps green; `O-13`/`OPEN-7` closed; `RT163` DONE — merged
with PR #41, branch `topic/re12-rt163-closeout`).

**`RT157` — Real-AX conformance [TEST] — DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`).**
Red-first unit tests for the pure bounds check landed first and failed to compile; then the bounds
module and runner landed. `crates/cu-macos/src/ax/conformance.rs` (`cu_macos::ax::conformance`; unit
tests `ax::conformance::tests::test_ax_conformance_*`, 28 tests) checks depth ≤ 63 (`MAX_DEPTH`),
pagination `offset` 0…4000 / `limit` 1…1000 with a non-empty `snapshot_id` required when
`offset > 0`, serialized `nodes` count ≤ 4000 (`MAX_NODES`), serialized payload ≤ 8 MiB
(`cu_core::uds::frame::MAX_BODY`) and the `nodes` shape per
`fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (`NODES_OFFSET` 0x50, 0x78 / 0xa0), each
returning a typed `BoundCheck`. `crates/cu-macos/examples/ax_conformance.rs` +
`scripts/ax-conformance.sh` build and launch the synthetic AppKit target `scripts/ax-target.m`,
sign the temporary bundle `ca.buckaway.anton-cu.harness` and capture one live AX tree through
`MacApps` (`LiveObservation::system` / `ObservationProvider::capture_snapshot`); the runner prints
only counts, depths, sizes, per-bound results and a status. Golden-host run 2026-12-27:
`scripts/ax-conformance.sh --output /tmp/ax-conformance.json` exited 0 with `status: ok`,
`node_count: 60`, `max_depth: 6`, `payload_bytes: 4438` and all seven bounds passed; ENTRY -> PASS
recorded in `docs/spikes/17-observation-plane.md` (Real-AX conformance record) and the `PARITY.md`
AX rows. The result is a host-run record, not a CI run id (recorded while the `RT155` lane was
pending; superseded 2026-12-28: `RT155` merged with PR #39 (squash `edfed53`); the first green
lane run on `main` is **`52227710399`** on `edfed53` (2026-12-28) with the lane steps green;
`O-13`/`OPEN-7` closed; `RT163` DONE — merged with PR #41, branch
`topic/re12-rt163-closeout`).

**`RT158` — Live masked-auth-dialog proof [TEST] — DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`).**
`scripts/auth-mask-conformance.sh` signs a temporary bundle `ca.buckaway.anton-cu.harness`
(`DEVELOPER_ID_APPLICATION_IDENTITY`, `--options runtime`, `open -n -W`, `--output PATH`) and
launches `crates/cu-macos/examples/auth_mask_conformance.rs`. The example checks the non-prompting
Screen Recording preflight, spawns `osascript -e 'do shell script "true" with administrator
privileges'`, locates the new `com.apple.SecurityAgent` / `com.apple.LocalAuthentication.UIAgent`
window from the Quartz window list
(`cu_macos::capture::conformance::auth_dialog_windows_on_screen`), captures the dialog-only window
and a control display capture through `cu_macos::capture::capture`, decodes the dialog JPEG through
the ImageIO helper `ffi::decode_jpeg_rgba` and evaluates the pure checks `auth_dialog_masked` /
`max_channel_variance` in `crates/cu-macos/src/capture/conformance.rs` (unit tests
`capture::conformance::tests::test_conformance_*` and
`ffi::tests::test_ffi_decode_jpeg_rgba_*`). The trigger `osascript` child is killed on drop before
exit; the JSON carries counts, flags, variance and `fnv1a64` only and never prints or stores image
bytes. Exit 0 only on `{"auth_dialog_masked": true}` with the masked region constant (variance
0.0), the control capture non-blank and the dialog-only window `is_blank: true`. Golden-host run
2026-12-27: `DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY
(XYXZZT45G4)" scripts/auth-mask-conformance.sh --output /tmp/auth-mask-conformance.json` exited 0
with dialog bundle `com.apple.SecurityAgent`, dialog capture `260x400`, `byte_length` 2553,
`is_blank: true`, `masked_region_variance: 0.0`, `fnv1a64=96fda60f1ac45afa`; control display
capture `2048x857`, `byte_length` 31386, `is_blank: false`, `fnv1a64=2b6dd746dbb1f8cd`; recorded in
`docs/spikes/05-screencapturekit.md` and the `PARITY.md` shot rows (`Shot/mask`, `Shot/**Total**`).
No TCC prompt, `TCC.db` edit or `sudo` was used. The result is a host-run record, not a CI run id
(recorded while the `RT155` lane was pending; superseded 2026-12-28: `RT155` merged with PR #39
(squash `edfed53`); the first green lane run on `main` is **`52227710399`** on `edfed53`
(2026-12-28) with the lane steps green; `O-13`/`OPEN-7` closed; `RT163` DONE — merged with
PR #41, branch `topic/re12-rt163-closeout`).

**`RT159` — Real signed-peer positive proof [TEST] — DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`).**
`scripts/signed-peer-conformance.sh` builds the release `anton-cu` service binary (release binary
carries no `ANTON_CU_ALLOW_UNSIGNED_PEERS` string), signs a temp service copy and signs a temp
client bundle `io.github.mbuckaway.anton-cu` with `DEVELOPER_ID_APPLICATION_IDENTITY` and the
hardened runtime, serves a temp `ANTON_CU_DATA_DIR`, launches the signed client
(`crates/cu-macos/examples/signed_peer_client.rs`) via LaunchServices to perform the
`ANTON-CU-UDS-1` `hello` handshake and a `preview.get` admin-tier check, and runs an ad-hoc no-team
unsigned client copy directly. The service copy is signed standalone (outside any `.app`) so the
temp run never triggers the bundled-app `BootstrapHook` launch-agent registration; arm64 refuses
to execute a fully unsigned Mach-O, so the unsigned client carries only an ad-hoc signature with no
Developer ID team and the peer gate treats it as an unsigned same-user peer. Exit 0 only on
`{"signedPeer":"accepted","unsignedPeer":"rejected"}`;
the script never prints the runtime token or key material and cleans up the temp service process,
bundles and data directory. Golden-host run 2026-12-27:
`DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"
scripts/signed-peer-conformance.sh --output /tmp/signed-peer-conformance.json` exited 0 with
`signedPeer: accepted`, `unsignedPeer: rejected`, `signedPeerTier: admin`,
`signedPeerBundleId: io.github.mbuckaway.anton-cu`,
`signedPeerCdhash: 28e8866bd4e9c6661ea37f65ad01036f1db4d53c`, `unsignedRejectLogCount: 1` (server
logged `rejected peer identity` and closed the unsigned client with no hello reply); recorded in
`docs/PROJECTPLAN.md` (§3 Phase 5 Entry/Exit, RT51 state, §7.3 peer-policy entry), the `PARITY.md`
`UDS/peer` rows and `docs/REVIEW-FINDINGS.md`. Wired into the lane unconditionally; the result is
a host-run record, not a CI run id (recorded while the `RT155` lane was pending; superseded
2026-12-28: `RT155` merged with PR #39 (squash `edfed53`); the first green lane run on `main` is
**`52227710399`** on `edfed53` (2026-12-28) with the lane steps green; `O-13`/`OPEN-7` closed;
`RT163` DONE — merged with PR #41, branch `topic/re12-rt163-closeout`).

**`RT160` — Golden-host RT06 closeout [DOC] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Resolve or disposition the host-preparation items (fixed display scaling, synthetic-app
provisioning) on the adopted host; update `docs/spikes/15-golden-host.md`, `docs/spikes/00-README.md`
and tick/clarify the RE1 box (`docs/epic-task-sheets/RE1-walking-skeleton.md:1164-1166`).
**Outcome (2026-12-28):** RT06 is closed by disposition in `docs/spikes/15-golden-host.md`; the host
is macOS 27.4 (26D5036l) with a native 3440x1440 display, synthetic targets are provisioned per run,
`docs/spikes/00-README.md` is updated, and the RE1 Phase 0 checkbox
(`docs/epic-task-sheets/RE1-walking-skeleton.md:1164-1166`) is ticked with the 2026-12-28 `RT160`
clarification.

**`RT161` — `PR-16` spike [TEST] — SUPERSEDED/CLOSED 2026-12-31 (no owner-run spike needed).**
The zero-FDA Safari setup design removes the Full Disk Access probe, the Safari plist write and
`mcp.safari.enable`; there is no grant to prove, so the historical owner-run spike (whether FDA
reaches the launch-agent child and survives update) is moot. `PR-16` is closed as superseded in
`docs/ui/UI-GAP-REGISTER.md` §4, `docs/PROJECTPLAN.md` §7.3, `docs/REVIEW-FINDINGS.md` and
`docs/runbooks/safari-automation.md`. Historical status 2026-12-28: not run, owner-blocked on Full
Disk Access. Do not implement an FDA probe, plist write or `mcp.safari.enable`.

**`RT162` — `OPEN-1` spike [TEST] — REMAINS OPEN (owner-run; the one remaining manual Safari check).**
Updated 2026-12-31 zero-FDA revision: with the plist-write path gone and no Full Disk Access
involved, the owner verifies on Safari 27.4 that Safari Settings ▸ Advanced ▸ Show features for web
developers + Developer ▸ Allow remote automation and external agents, quit Safari fully (⌘Q) and
reopen, then the FDA-free probe (`mcp.safari.check` / `bash scripts/enable-safari-mcp.sh test`)
reports `Enabled`; record whether Show features is a strict prerequisite and whether
`~/Library/WebDriver` is created; if the wording needs change update the copy-only
`safari-automation-steps` / `safari-setup-steps` (`config-writer` for the copy deck / control-spec),
`docs/ui/UI-COPY-DECK.md`, the Safari runbook and §7.3. `OPEN-1` stays copy-only (no probe of the
checkbox, no control, no state). **Status 2026-12-28 (history):** not run, owner-blocked on Full Disk
Access.

**`RT163` — Runner registration + first green lane run [INFRA] — DONE — merged with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`).**
Runner registration: the self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64,
anton-tcc-arm64`; runner v2.339.1 at `~/actions-runner` as the user LaunchAgent
`actions.runner.mbuckaway.anton-cu.markmacmini-2`) was registered 2026-12-27 and has been online
since, verified via `gh api repos/mbuckaway/anton-cu/actions/runners`. **First green lane run on
`main`:** CI run **`52227710399`** (push, head `edfed53`, 2026-12-28): jobs `lint`, `test`, `swift`,
`ui-registry`, `Gate success` and `TCC integration` all success (lane steps T0–T7). Pre-merge
validation `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including the
lane. `O-13` and `OPEN-7` are resolved/closed. PR #40 (squash `142493e`) deflaked the second
ShellKit flake `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer`
gained an optional `adminReplyGate`; flake observed on PR #39 run `52222681677` at
`DashboardRestartTests.swift:108`). The closeout flips `O-13`/`OPEN-7` in `CI-AND-RELEASE.md` (§2.1,
§3.1, §7, §8, §11), `permissions-and-tcc.md`, `STATUS.md`, `TODO.md`, `README.md`, `PROJECTPLAN.md`,
spikes 05/06/17/25, with the run ids. **Post-merge:** PR #41 merged as squash `6ae4d01`; the
post-merge `main` run **`52232432635`** is green.

**`RT164` — RC-05 Quit entry point (the 121st control) [PORT] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Red tests first: update `apps/AntonCU/Packages/ShellKit/Tests/ShellKitTests/RouteRegistryTests.swift`
to assert total controls == 121, the new a11y id `anton-cu.panel-dashboard.quit`, and
`CopyKeys.all.count == 313` (`RouteRegistryTests.swift:121`), and add a functional test that the
control's role/action/copy key match and the VoiceOver label is `Quit Anton-CU` (no identifier
spoken); update `RegistryDriftTests.swift:27` to `total == 121` and add the Quit control to the
dashboard's `SnapshotSupport.swift` `RouteControls` surface (built from `DashboardModel.controls`),
regenerating the route snapshot goldens; update the other 312 -> 313 assertions
(`AppShellTests.swift:100`, `LocalisationTests.swift:44,162`). Then add the control to
`mockups/src/screens/control-spec.json` + `01-panel-dashboard.tsx` (`config-writer` for the JSON,
`tdd-typescript-writer` for the TSX) with `role: button`, `action: host:quit`, `copyKey:
panel.quit`; add the `panel.quit` key to `CopyKeys.swift` and the `en` catalog
`apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings`; implement the shell button in
`DashboardView.swift` (`tdd-swift-writer`); regenerate `docs/ui-control-registry.json` and
`docs/ui/UI-INVENTORY.md` (`node scripts/gen-ui-registry.mjs`); update `docs/UI-CONTRACT.md` (§3
row 01 = 27, §5.1, §6), `docs/ui/UI-BEHAVIOUR.md` (§10 item 1 resolved; keyboard table),
`docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-DATA-MAP.md` (`host:quit`), `docs/ui/UI-GAP-REGISTER.md`
(`RC-05` resolved), `README.md`/boards counts (120 -> 121), the freeze-note addendum; build mockups
+ `measure-mockups.mjs --check` (panel height check). The 1.0 UI-lock commit stays `240b4ab`.
**Outcome (2026-12-28):** landed — the registry reports **121 controls** (route 01 dashboard **27**)
with `panel-dashboard.quit` (role `button`, action `host:quit`, copyKey `panel.quit`),
`CopyKeys.all.count == 313`, the VoiceOver label `Quit Anton-CU`, `HostActions.quit`/`NSApplication`
terminate, the registry regenerated, the route snapshot golden updated, and the mockup build plus
`measure-mockups.mjs --check` OK.

**`RT165` — RC-06 HUD [PORT] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Red tests first (`tdd-swift-writer`): HUD origin persists to the shell's `UserDefaults` and restores
clamped to the visible frame on relaunch; arrow nudge still works and updates the persisted origin.
Implement in `apps/AntonCU/Sources/AntonCU/RecordingHudWindow.swift`; update
`docs/ui/UI-BEHAVIOUR.md` §10 item 2, `docs/ui/UI-DATA-MAP.md` persistence table,
`docs/ui/UI-GAP-REGISTER.md` `RC-06` resolved.
**Outcome (2026-12-28):** landed — the HUD origin is persisted to `UserDefaults` keys
`recordingHud.origin.x`/`recordingHud.origin.y` and restored clamped to the visible frame; nudge,
drag and `fitContent` persist; 6 new tests; app tests **34**.

**`RT166` — RE6-O4 disposition + label fixes [DOC] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Direct edit: record fallback (a) as closed in `RE6-menu-bar-app.md` §12 and the RE6 prompt; fix the
"preview frame shape" mislabels at `docs/ui/UI-GAP-REGISTER.md:146`, `docs/UI-CONTRACT.md:275`,
`docs/epic-task-sheets/RE11-ui-contract-conformance.md:615`; `docs/ui/UI-DATA-MAP.md:178`
unchanged.
**Outcome (2026-12-28):** landed — RE6-O4 fallback (a) is closed; the preview-frame-shape mislabels
are corrected in `docs/ui/UI-GAP-REGISTER.md`, `docs/UI-CONTRACT.md` and the RE11 sheet;
`docs/ui/UI-DATA-MAP.md:178` unchanged.

**`RT167` — MIT `LICENSE` [INFRA] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
`config-writer` for `Cargo.toml`, direct edit for `LICENSE`/README: add `LICENSE` (MIT, © 2026 Mark
Buckaway), set `Cargo.toml` `license = "MIT"` (replace the RE1-LICENCE note); confirm `cargo deny
check licenses` green (`deny.toml` already allows MIT); README licence section; record resolved in
`REQUIREMENTS.md`/`REVIEW-FINDINGS.md`.
**Outcome (2026-12-28):** landed — MIT `LICENSE` (© 2026 Mark Buckaway); `Cargo.toml`
`[workspace.package] license = "MIT"`; the SPDX headers in 400 source files changed from
`LicenseRef-Proprietary` to `MIT`; `cargo deny check` green.

**`RT168` — Homebrew docs fix [DOC] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Direct edit: remove the three-part shorthand claim from `README.md` §Install -> Homebrew and
`docs/runbooks/release-signing.md:590-598`; document only the explicit-URL form (`brew tap
mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust`, `brew install --cask
anton-cu`, upgrade/uninstall); state why the shorthand needs a `homebrew-anton-cu` repo that does
not exist.
**Outcome (2026-12-28):** landed — the Homebrew docs carry only the explicit-URL tap form (`brew tap
mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew
install --cask anton-cu`); the three-part shorthand is dropped because it needs a
`homebrew-anton-cu` repo that does not exist.

**`RT169` — Docs truth sweep [DOC] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Direct edit: fix every contradiction/stale statement listed in the plan's "Verified state" —
`PARITY.md:175,179,183,231`; `protocol-compatibility.md:215-217` and `:7`;
`local-development.md:8`; `PARITY.md:581`; `PROJECTPLAN.md:9,281,723,750-753,765`; stale "Tests and
coverage still running" text; record the failed run **52055812800** and the `RT149` green run; RE11
squash `240b4ab`, merge date, PR #35 run **52054322360**; `STATUS.md:603` (26 -> 28), `TODO.md:106`
(229 -> 236), `:232`, `:91,355`; `STATUS.md:585`, `00-README.md:204`, `REVIEW-FINDINGS.md:221`;
`docs/spikes/00-README.md` rows 03/06/07 + record 17; `TODO.md:241,249-251,373` dispositions;
stale code comments `lifecycle.rs:6-7,27`, `dispatch.rs:70,369` (a `tdd-rust-writer` comment-only
change for those two files — tests stay green); RE3/RE8 sheet addenda; RE11 exit-criterion-6
evidence.
**Outcome (2026-12-28):** landed — the docs truth sweep and the stale comment fixes in
`crates/cu-service/src/lifecycle.rs`, `dispatch.rs` and `admin.rs`; recorded counts: Swift app
**34** tests, ShellKit **256**, Rust **4914** default / **4961** feature-on, coverage **92.12%**
lines / **90.70%** branches.

**`RT170` — Conformance vectors [TEST] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
Red test first (`tdd-rust-writer`): a codec round-trip functional test over `fixtures/conformance/`
vectors for `hello`, `invoke`, `cancel` and reply shapes (derived from
`artifacts/kimicu-uds-protocol.json` and `fixtures/kimicu-0.7.10/uds/`; `config-writer` authors the
fixture JSON); cite them from `docs/runbooks/protocol-compatibility.md` (direct edit); close
`TODO.md:242` and `:241` (cite `KIMICU-HOW-IT-WORKS.md:158-163` + `protocol-compatibility.md:157-159`).
**Outcome (2026-12-28):** landed — `fixtures/conformance/` carries **8 vectors** plus `README.md`;
the functional test `conformance::conformance_vectors_round_trip` is green; `cu-core` functional
count **24**; the vectors are cited from `docs/runbooks/protocol-compatibility.md`.

**`RT171` — Repo hygiene [INFRA] — DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`).**
`main session` + `config-writer`: `git fetch --prune` (drops the two stale remote-tracking refs
`origin/topic/re10-mark-done` and `origin/topic/re11-ui-contract-conformance`); add
defense-in-depth `.gitignore` entries (`*.p12`, `*.p8`, `*.pem`, `.env`, `.env.*`) after confirming
no tracked file matches; note in `docs/runbooks/release-signing.md`. The optional `core-linux` job
was removed by the 2026-12-27 CI trim (`RD-41`); at that trim `ci.yml` had `lint`, `test`, `swift`,
`ui-registry` and `gate` only, with no `continue-on-error` anywhere (superseded 2026-12-27: `RT155`
added the `tcc-integration` lane, so `ci.yml` now carries those five jobs plus `tcc-integration`,
still with no `continue-on-error` anywhere).
**Outcome (2026-12-28):** landed — `.gitignore` carries `*.p12`, `*.p8`, `*.pem`, `.env` and
`.env.*`, the stale refs are pruned, and the note is in `docs/runbooks/release-signing.md`.

---

## 4 TDD protocol

**Order.** Execute the completion plan's Phases 0–5 in order; each phase's Exit gates the next.
Within each phase: `RT148` (registration) → `RT149` (green `main`) → `RT150`–`RT154` (gaps) →
`RT155`–`RT163` (TCC lane) → `RT164`–`RT171` (UI decisions, licence, docs truth). `RT151`+`RT152`
may share one paired PR; every other task lands its own PR (or the small groups named in §9).
Phase 4's live proofs wait for the host-readiness blocker to clear; Phases 1–3 and 5 proceed
while it is open.

**Red first.** Every code task commits its named failing test before the implementation; a phase
never claims a result from prose. `RT149`'s red test is the `serveGate` sequence in Phase 0.1; the
test fails against unmodified `FakeRuntimeServer` with the predicted cross-server reply. `RT150`–
`RT154` use functional tests through the real seams (`RecordingCoordinator` + `PreviewStore` +
`test-platform` `Capture` fake; `mockall` `#[automock]` doubles for the core seams); the unit and
functional categories named in the plan are part of the proof. `RT156`, `RT157` and `RT170` carry
red-first Rust tests for their pure assertions/round trips before the example or fixture lands.

**Live proofs are exact.** Each live proof exits 0 only on its stated relation:
`RT156` on `{"grantedHarness":{"accessibility":true,"screen_recording":true},"resignedCopy":{"accessibility":false,"screen_recording":false}}`
with a non-zero `HOST GRANT MISSING` when the host grant is absent; `RT157` on every AX bound; `RT158`
on `{"auth_dialog_masked": true}` with a non-blank control capture; `RT159` on
`{"signedPeer":"accepted","unsignedPeer":"rejected"}` and wired into the lane unconditionally. A
missing grant is a red proof, never a skip; no proof test is `#[ignore]`d or filtered out.

**Coverage.** Rust stays **90% line and 90% branch** with non-zero raw counts, `src/main.rs` the
only exclusion, measured by `docs/CI-AND-RELEASE.md` §9 (default and `cu-service/debug-tap`
feature-on suites). Swift line coverage is **≥ 90% on every touched ShellKit/app file** measured by
`swift test --enable-code-coverage` + `xcrun xccov view --report`. `RT164` updates the route
registry and drift assertions to **121 controls** and **313 copy keys**; the registry check is the
oracle, never a hand-kept count.

**Audit independence.** No self-asserting round trip; a live proof quotes the run id and output
relation; docs tasks record the files inspected and the command or diff used.

---

## 5 CI updates

| Workflow | Job | Change this epic makes | Required context |
|---|---|---|---|
| `.github/workflows/ci.yml` | `tcc-integration` (job name `TCC integration`) | **new** (`RT155`, `RD-34`); landed 2026-12-27 in PR #39 (squash `edfed53`, branch `topic/re12-tcc-integration`, commit `044605b` before merge); PR #40 (squash `142493e`) deflaked `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer` optional `adminReplyGate`); `runs-on: anton-tcc-arm64` (self-hosted runner `markmacmini-2`, labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner v2.339.1 at `~/actions-runner`, user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`, registered 2026-12-27, online per `gh api repos/mbuckaway/anton-cu/actions/runners`); `if: github.event_name != 'pull_request'`; `timeout-minutes: 60`; job env `DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`; not a `needs:` of `gate`, not a required context, no `continue-on-error`, no `paths:` filter; frozen selector `cargo nextest run --locked -E 'test(/in(01\|0[4-9]\|1[0-7]\|19\|21)_/)'` with a count assert `== 17`; live capture (`status: ok`), input (`overall: ok`, `accessibility: true`, `screen_recording: true`), TCC re-identity (`verdict: PASS` relation), real-AX (`status: ok`), masked-auth-dialog (`auth_dialog_masked: true`) and signed-peer (`signedPeer: accepted`, `unsignedPeer: rejected`) steps | not a required context; release-blocking through `CI-AND-RELEASE.md` §8; first green `main` lane run **`52227710399`** on `edfed53` (2026-12-28, all jobs success, lane steps T0–T7); `O-13`/`OPEN-7` closed; `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`) |
| `.github/workflows/ci.yml` | `gate` (job name `Gate success`) | unchanged; remains the only required context and the only aggregator | the required context |
| `.github/workflows/ci.yml` | `core-linux` | **removed** by the 2026-12-27 CI trim (`RD-41`); at that trim `ci.yml` had `lint`, `test`, `swift`, `ui-registry` and `gate` only, with no `continue-on-error` anywhere (superseded 2026-12-27: `RT155` landed the `tcc-integration` lane, so `ci.yml` now carries those five jobs plus `tcc-integration`, still with no `continue-on-error` anywhere) | not a required context |
| `.github/workflows/release.yml` | `guard` / `build-sign` / `publish` / `round-trip` / `success` | unchanged in `RE12`; exercised as-is by `RE13` | release path only |

No docs job, no docs gate, no `scripts/check-docs.sh`, no trigger-level `paths:`/`paths-ignore:`,
no new workflow. `tcc-integration` is the only new job in this epic; `RD-34` is recorded in
`docs/ARCHITECTURE.md` and a reviewer note in the PR per `CI-AND-RELEASE.md` §4.4.

---

## 6 Coding standards

**Files to read (before code).** Always-list from `~/.agents/standards/`:
`CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLECODE.md`, `CODINGSTANDARDS-SIMPLELANG.md`;
plus per-extension `CODINGSTANDARDS-RUST.md` (`.rs`), `CODINGSTANDARDS-SWIFT.md` (`.swift`),
`CODINGSTANDARDS-SHELL.md` (`.sh`), `CODINGSTANDARDS-TYPESCRIPT.md` (`.ts`/`.tsx`). The repo's own
`docs/CI-AND-RELEASE.md` §9 gate and `docs/PROJECTPLAN.md` §5 apply.

**Lint and unsafe.** rustfmt, clippy `-D warnings` (default and `cu-service/debug-tap`), rustdoc
`-D warnings`; `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`, no `unwrap`/`expect`/`panic`
in library code; `swiftformat --lint`, `swiftlint --strict`; `bash -n` for shell scripts; no
`todo!()`/`unimplemented!()`.

**Async boundary.** No async runtime; the service is synchronous; the Swift HUD display timer is
injected as a tick scheduler (`RT149`), never a real sleep in tests.

**Dependencies.** None added by this epic's code tasks except a read-only Spotlight metadata path
behind a `cu-macos` seam (`RT152`), which uses existing platform APIs; no HTTP server, telemetry /
analytics / upload, TCP/UDP listener, async runtime, browser-bridge relay or playback-engine crate
(`RD-7`, `RD-10`). `deny.toml` `[bans]` and `clippy.toml` disallowed types stay unchanged.

**Clocks and crypto.** No new listener; the only egress is the user-initiated verified GitHub
Releases download; recording stays local-only; the 1800 s limit stays on the monotonic clock
(`Q9` → RESOLVED D-17/RD-8, recorded by `RT148`); the debug-tap and token rules are unchanged.

**Docs.** Relative links resolve; every cited id is defined once and cited elsewhere; tables are in
ascending order; no id is invented or renumbered; no CJK/Chinese. Every path, flag and command
traces to the plan or the repo; an unverified detail is an `OPEN:` in §12, never a guess.

**Copyright.** Every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`; the
RE12 pair carries `<!-- Copyright (c) 2026. All rights reserved. -->`.

---

## 7 Validation required

Run from the repository root. Every command must exit 0 — the full `docs/CI-AND-RELEASE.md` §9
local gate, summarised here:

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
cargo nextest list --locked --workspace --features cu-service/debug-tap --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked --workspace --features cu-service/debug-tap
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6-8: supply chain + MSRV
cargo deny check
cargo machete
cargo hack check --rust-version --workspace

# 9: Swift shell (two SwiftPM test runs, both required: app package + ShellKit/route snapshots)
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

**Swift coverage per task.** For every task touching Swift (`RT149`, `RT164`, `RT165`):

```sh
swift test --package-path apps/AntonCU/Packages/ShellKit --enable-code-coverage
xcrun xccov view --report <the produced .xcresult or profdata report>
```

Every touched ShellKit/app file must show **≥ 90% line coverage**. `RT149` additionally runs the
ShellKit full suite **100 consecutive local runs** with zero failures; its record: 150 + 200
consecutive clean runs after the fix (the first 100-run loop had one failure at run 81, log
truncated, overlapping a branch checkout / concurrent doc edits, not reproduced in 350 later runs)
and `HUD/RecordingHudModel.swift` at 91.67% line coverage (180 lines).

**UI gates.** `node scripts/gen-ui-registry.mjs --check` must exit 0 and, from `RT164`, report
**121 controls** with `panel-dashboard.quit` present; `RouteRegistryTests` asserts 121 controls, the
a11y id `anton-cu.panel-dashboard.quit`, the VoiceOver label `Quit Anton-CU` and
`CopyKeys.all.count == 313`; `RegistryDriftTests` asserts 121; `AppShellTests.swift:100` and
`LocalisationTests.swift:44,162` assert 313 keys; the route snapshot goldens are regenerated. Then:

```sh
(cd mockups && npm run typecheck && npm run build)
node scripts/measure-mockups.mjs --check
```

**Local-only fixtures/PARITY checks** (when the fixture tree or manifest changes):

```sh
bash scripts/fixtures-verify.sh
bash scripts/fixtures-verify-selftest.sh
```

**Live proof assertions (Phase 4, on the arm64 lane host).** Each exits 0 only on its relation:

```sh
DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
  scripts/capture-conformance.sh --output /tmp/re3-capture-conformance.json
DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
  bash scripts/input-conformance.sh --timeout-ms 2000
scripts/tcc-reidentity-conformance.sh
scripts/ax-conformance.sh --output /tmp/ax-conformance.json
scripts/signed-peer-conformance.sh
```

`capture-conformance.sh` asserts `status: ok`; `input-conformance.sh` asserts `overall: ok`,
`accessibility: true`, `screen_recording: true`; the masked-auth-dialog proof asserts
`{"auth_dialog_masked": true}`. The host-readiness prerequisite is the unlocked
`~/traillens-signing/.work/build.keychain-db`; until the owner unlocks it, Phase 4 is held with the
recorded `BLOCKING:` and no live proof is claimed green. **Cleared:** the keychain is unlocked and
the live proofs ran on 2026-12-27; the first green `main` lane run is **`52227710399`** on `edfed53`
(2026-12-28).

**PR and post-merge.** Every PR is green on `Gate success` on its head commit with the branch up to
date with `main`; after squash-merge the post-merge `main` `Gate success` (and, from Phase 4, the
`tcc-integration` lane) is green on the merge commit. First green `main` lane run:
**`52227710399`** (push, head `edfed53`, 2026-12-28), all jobs success including `TCC integration`
(lane steps T0–T7). Rules never violated: no docs gate, no new CI
job beyond `tcc-integration`, no `paths:` filters, `ci.yml` trimmed to `lint`, `test`, `swift`,
`ui-registry`, `gate` only (`RD-41`; no `continue-on-error` anywhere) plus the sanctioned
`tcc-integration` lane landed 2026-12-27 by `RT155` (PR #39, squash `edfed53`, branch
`topic/re12-tcc-integration`),
version bumps only in their own `RE13` PRs, no CJK, no telemetry, no AI attribution.

All commands in this section must exit 0.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-swift-writer` | `RT149`, `RT164` (shell), `RT165` (`RT161` copy/UI change superseded 2026-12-31) |
| `tdd-rust-writer` | `RT150`–`RT154`, `RT156`, `RT157`, `RT159` companion client if needed, `RT169` comment-only (`lifecycle.rs`, `dispatch.rs`), `RT170` |
| `tdd-typescript-writer` | `RT164` (`01-panel-dashboard.tsx`) |
| `shell-code-writer` | `RT156`–`RT159` scripts |
| `config-writer` | `RT155` (`ci.yml`), `RT164` JSON, `RT167` `Cargo.toml`, `RT170` fixture JSON, `RT171` `.gitignore`, `RT162` copy deck/control-spec |
| direct edit | `RT148`, `RT148`-owned UI decisions and docs updates, `RT160`–`RT162` docs, `RT163` closeout, `RT164`–`RT166` UI docs, `RT167` `LICENSE`/README, `RT168`, `RT169` |
| `main session` + `owner` | Phase 0 host de-risk, `RT155`/`RT163` lane setup and runner registration, `RT162` owner-run Safari Settings checkbox check (`RT161` superseded 2026-12-31), PR merge and status board |

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`; `.ts`/`.tsx` →
`tdd-typescript-writer`; `.sh` → `shell-code-writer`; `.toml`/`.yml`/`.json` → `config-writer`;
docs → direct edit/direct edit. PR fixes land through the matching `pr-fix-*` writer or the same
owner role. One writer per file at a time; no two tasks write the same file in parallel.

**Sequential-writer rule.** Phase order is strict: `RT148` before other tasks land; `RT149` merges
to restore green `main` before Phase 3 PRs depend on it; Phase 4 live proofs depend on Phase 0 and
the unlocked keychain; `RT164` updates the registry, shell and docs in one PR; `RT169`/`RT171` land
last once the measured results exist.

---

## 9 PR & merge

- **Branches:** `topic/re12-plan-registration` (`RT148` and `RT150`–`RT154`, DONE — merged with
  PR #37, squash `90be0fc`); `topic/re12-shellkit-fake-server-race` (`RT149`, PR #36, merged as
  squash `86cb91e` 2026-12-27, branch deleted); `topic/re12-tcc-lane` (`RT156`–`RT159`, DONE —
  merged with PR #38, squash `9c2bc79`); `topic/re12-tcc-integration` (`RT155`, DONE — merged with
  PR #39, squash `edfed53`); `topic/re12-rt163-closeout` (`RT163`, PR #41, squash `6ae4d01`);
  `topic/re12-rt160-rt171-closeout` (`RT160`, `RT164`–`RT171`, PR #42); PR #40
  (squash `142493e`) is the ShellKit deflake (`DashboardRestartTests.hideDuringAwaitStopsSecondRequest`);
  further `topic/re12-*` branches per task group, cut from `origin/main`.
- **One PR per task** (or a paired PR for `RT151`+`RT152`), except `RT148`'s registration PR which
  carries the four plan files and the decision records. `RT155` and each Phase 4 task land on their
  own PRs or the lane PR named in the PR body; `RT155` landed on `topic/re12-tcc-integration`
  (PR #39, squash `edfed53`); no PR mixes a version bump (none in `RE12`).
- **PR body:** task checklist with each `RTnn`; the named red test or live proof; the gates run and
  their results; `Gate success` run URL; `OPEN:`/`BLOCKING:` decisions with evidence; for `RT155`,
  the `RD-34` reference and reviewer note (workflow change per `CI-AND-RELEASE.md` §4.4); for
  `RT164`, the 121-control registry count and the updated assertions; for docs tasks, files
  inspected and command/diff used.
- **Green policy:** the required context is exactly `Gate success`, green on the PR head with the
  branch up to date with `main`. No bypass, no admin merge, no skipped job.
- **Merge:** squash-merge; delete the branch after the PR (local and remote). No commit is pushed to
  `main`; no tag is created by any `RE12` PR. `Cargo.toml:13` stays `0.1.0` until `RE13` `RT172`.

---

## 10 Deployment steps

`RE12` deploys nothing; it changes code, CI, docs and a tcc-integration lane. Ordering:

1. **Phase 0 de-risk** on the arm64 Mac: record the red `RT149` lifecycle test; run the two host
   probes; record the host-readiness blocker until the owner unlocks the signing keychain.
2. **Phase 1** `RT148` registration PR merges (docs-only, `Gate success` green); both boards carry
   `RE12`/`RE13`.
3. **Phase 2** `RT149` merged via PR #36 (squash `86cb91e`, 2026-12-27; branch
   `topic/re12-shellkit-fake-server-race` deleted); the post-merge `main` CI run `52124309141` is
   green (recorded in §11; replaces the red run `52055812800`).
4. **Phase 3** `RT150`–`RT154` merged with PR #37 (squash `90be0fc`, 2026-12-27; post-merge `main`
   CI run `52168596690` green), each with the regression tests and docs/RD rows; `main` stays green.
5. **Phase 4** after the owner unlocks `~/traillens-signing/.work/build.keychain-db` and grants the
   harness: `RT155` landed the `tcc-integration` lane 2026-12-27 (DONE — merged with PR #39, squash
   `edfed53`, branch `topic/re12-tcc-integration`); `RT156`–`RT159` live proofs are wired (DONE —
   merged with PR #38, squash `9c2bc79`, branch `topic/re12-tcc-lane`); the owner installed the
   `anton-tcc-arm64` runner (`RT163`: self-hosted `markmacmini-2`, labels `self-hosted, macOS,
   ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
   `actions.runner.mbuckaway.anton-cu.markmacmini-2`, registered and online since 2026-12-27);
   `RT163` is DONE — merged with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`): pre-merge
   validation `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including
   the lane, and the first green lane run on `main` is CI run **`52227710399`** (push, head
   `edfed53`, 2026-12-28) with `lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration`
   all success (lane steps T0–T7); `O-13`/`OPEN-7` are resolved/closed; PR #40 (squash `142493e`)
   deflaked `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer` optional
   `adminReplyGate`; flake observed on PR #39 run `52222681677` at
   `DashboardRestartTests.swift:108`); `RT160` is DONE — merged with PR #42 (branch
   `topic/re12-rt160-rt171-closeout`; RT06 closed by disposition in `docs/spikes/15-golden-host.md`,
   RE1 Phase 0 checkbox ticked); `RT161`/`RT162` were PENDING owner-run at that revision; superseded 2026-12-31 — `PR-16`/`RT161`
   closed as superseded by the zero-FDA Safari setup design, `RT162` remains the one open owner-run
   Safari Settings checkbox verification.
6. **Phase 5** `RT164`–`RT171` DONE — merged with PR #42 (branch
   `topic/re12-rt160-rt171-closeout`): registry reports **121 controls** / **313 copy keys**;
   UI-GAP-REGISTER §4 has zero open rows for `RC-05`, `RC-06`, `RE6-O4` (`PR-16` closed as superseded
   2026-12-31, `OPEN-1` copy-only with `RT162` the one open owner-run check); `LICENSE` is MIT with SPDX headers in 400 source files; README/Homebrew docs
   use the explicit-URL form only; the truth sweep and **8** conformance vectors land; repo hygiene
   done (`.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`, stale refs pruned). Phase 5 is complete
   pending this PR's merge.
7. **Hand-off to `RE13`:** `RE12` exits; `RE13` `RT172` bumps `0.1.0` -> `0.9.0` in its own PR and
   `RT173` tags `v0.9.0` with the owner's go-ahead.

**Owner-only steps (main session gives exact commands when each is reached).**

1. **Unlock the signing keychain (before Phase 4 live proofs):**
   `~/traillens-signing/.work/build.keychain-db` is currently locked (`codesign`
   `errSecInternalComponent`) and was added to the user search list; unlock it and confirm
   `security find-identity -v -p codesigning` shows
   `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`. Never print key material.
2. **Harness grant (`RT155`–`RT159`):** launch `~/Applications/Anton CU Harness.app` via `open -n`
   (LaunchServices); System Settings -> Privacy & Security -> System & App Protection Override ->
   `+` -> Choose App -> select the harness -> enable; grant Screen Recording; relaunch. Never
   Bypass System Protections; never edit `TCC.db`.
3. **Self-hosted runner (`RT163`):** on this arm64 Mac (logged-in GUI session, daily-use user):
   download the GitHub Actions runner tarball; `./config.sh --url
   https://github.com/mbuckaway/anton-cu --token <registration-token> --labels anton-tcc-arm64
   --name <host>`; `./svc.sh install <user> && ./svc.sh start` (user LaunchAgent, no sudo); confirm
   `gh api repos/mbuckaway/anton-cu/actions/runners` shows it online. The short-lived
   registration token is generated with `gh api -X POST …/actions/runners/registration-token` and
   handed only to the config step. **Status 2026-12-28:** done — the self-hosted runner
   `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at
   `~/actions-runner`; user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) was
   registered 2026-12-27 and has been online since, verified via `gh api
   repos/mbuckaway/anton-cu/actions/runners`; the first green lane run on `main` is **`52227710399`**
   on `edfed53` (2026-12-28); `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch
   `topic/re12-rt163-closeout`); `O-13`/`OPEN-7` closed.
4. **Safari Settings / auth-dialog checks (`RT158`, `RT162`):** `RT158` already passed live. For
   `RT162` (owner-run, no FDA): toggle Safari ▸ Settings ▸ Advanced ▸ Show features for web
   developers and Developer ▸ Allow remote automation and external agents, quit Safari fully (⌘Q),
   reopen, and run the FDA-free probe; paste back the observed result. `RT161`/Full Disk Access is
   superseded/closed — do not grant or test FDA.

---

## 11 Exit criteria

`RE12` exits when:

1. `RT148`–`RT171` are all merged on `main` with `Gate success`; `RT149` (DONE — merged via PR #36,
   squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted) restored a
   green post-merge `main` (failed run `52055812800` superseded by the recorded green post-merge
   run — run `52124309141` was queued at the time of writing; record its conclusion). **Status
   2026-12-28:** `RT148`–`RT160` and `RT163`–`RT171` are DONE (`RT163` merged with PR #41, squash
   `6ae4d01`; `RT160` and `RT164`–`RT171` merged with PR #42, branch
   `topic/re12-rt160-rt171-closeout`, pending that PR's merge); at that revision the two owner-run spikes
   `RT161`/`RT162` remained PENDING (superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by
   the zero-FDA Safari setup design, `RT162` remains open owner-run).
2. `preview.get` serves a live decodable frame from a real recording session and the functional
   test is green; `screenshots_for` propagates typed capture errors (`RD-35` and rows updated);
   `list_apps` honours `include_usage`/`sort_by_usage` exactly as its description states (`RD-36`);
   Electron/CEF classification is framework-based (`RD-37`); every `RT154` item is implemented or
   RD-frozen with a citation (`RD-38`–`RD-40`); Rust coverage ≥ 90% line AND ≥ 90% branch, default
   and feature-on suites green.
3. A `tcc-integration` run on `main` is green with a recorded run id and all six live-proof steps
   pass (capture, input, TCC re-identity, real AX, masked auth dialog, signed peer);
   `O-13`/`OPEN-7` are closed in every doc; `PR-16` is closed as superseded (2026-12-31 zero-FDA
   design) and `OPEN-1` stays copy-only pending the owner-run `RT162` verification; RT06 is closed or precisely frozen. **Status 2026-12-28:** the lane is in
   `ci.yml` (`RT155` DONE — merged with PR #39, squash `edfed53`, branch `topic/re12-tcc-integration`)
   and the runner `markmacmini-2` is registered and online since 2026-12-27 (labels `self-hosted,
   macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
   `actions.runner.mbuckaway.anton-cu.markmacmini-2`); the first green lane run on `main` is
   **`52227710399`** (push, head `edfed53`, 2026-12-28) with all six live-proof steps passing (lane
   steps T0–T7), and the pre-merge validation `workflow_dispatch` run `52222684623` on branch head
   `c9bb2b9` was green including the lane; `O-13`/`OPEN-7` are resolved/closed (`RT163` DONE —
   merged with PR #41, branch `topic/re12-rt163-closeout`); PR #40 (squash `142493e`)
   deflaked `DashboardRestartTests.hideDuringAwaitStopsSecondRequest`. `RT160` is DONE — merged
   with PR #42 (branch `topic/re12-rt160-rt171-closeout`): RT06 is closed by disposition
   in `docs/spikes/15-golden-host.md` (host macOS 27.4 26D5036l, native 3440x1440, synthetic targets
   provisioned per run; RE1 Phase 0 checkbox ticked). The criterion's remaining owner-run item is `RT162` (`OPEN-1`, Safari Settings checkbox
   verification); `PR-16`/`RT161` are superseded/closed 2026-12-31 by the zero-FDA Safari setup
   design (the earlier Full Disk Access owner-block is historical).
4. the registry gate is **137 controls / 319 copy keys** at the 2026-12-31 zero-FDA Safari setup
   revision (121 controls / 313 copy keys at the historical 2026-12-28 revision):
   `node scripts/gen-ui-registry.mjs --check` reports 9 screens, 137 controls with
   `panel-dashboard.quit` and the Safari setup controls present; `RouteRegistryTests` /
   `RegistryDriftTests` assert 137 (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12) and
   `CopyKeys.all.count == 319`; `measure-mockups.mjs --check` (22 measurements) and the mockup build
   green; Swift line coverage ≥ 90% on every touched ShellKit/app file; `UI-GAP-REGISTER.md` §4 has
   zero open rows (`RC-05`, `RC-06`, `RE6-O4` closed; `PR-16` closed as superseded; `OPEN-1`
   copy-only pending `RT162`). Historical 2026-12-28: 121 controls, 313 copy keys. **Status 2026-12-28:** `RT164` DONE — merged with PR
   #42 (branch `topic/re12-rt160-rt171-closeout`): 121 controls, 01 dashboard 27, 313
   copy keys, `panel-dashboard.quit`, `HostActions.quit`/`NSApplication` terminate, registry
   regenerated, snapshot golden updated, mockup build + `measure-mockups --check` OK; `RT165` DONE —
   HUD origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`y`, restored clamped to the
   visible frame, nudge/drag/fitContent persist (6 new tests, app tests 34); `RT166` DONE — RE6-O4
   fallback (a) closed and the preview-frame-shape mislabels corrected; `UI-GAP-REGISTER.md` §4 is
   closed for `RC-05`, `RC-06`, `RE6-O4`; superseded 2026-12-31: `PR-16` closed as superseded by the
   zero-FDA Safari setup design, `OPEN-1` copy-only with `RT162` the one open owner-run check;
   registry 137 controls / 319 copy keys.
5. `LICENSE` is MIT and `cargo deny check licenses` green; README Homebrew section carries only
   commands that work; the truth sweep is merged; the conformance-vector test is green; no stale
   `topic/*` remote refs remain; `PROJECTPLAN.md` §7.3 lists zero `OPEN` questions. **Status
   2026-12-28:** `RT167`–`RT171` DONE — merged with PR #42 (branch
   `topic/re12-rt160-rt171-closeout`): `LICENSE` MIT (© 2026 Mark Buckaway), `Cargo.toml`
   `[workspace.package] license = "MIT"`, SPDX headers in 400 source files (`LicenseRef-Proprietary`
   → `MIT`), `cargo deny check` green; Homebrew docs explicit-URL only; truth sweep + stale comments
   in `lifecycle.rs`/`dispatch.rs`/`admin.rs` (Swift app 34 tests, ShellKit 256, Rust 4914 default /
   4961 feature-on, coverage 92.12% lines / 90.70% branches); `fixtures/conformance/` 8 vectors +
   `README.md` (`conformance::conformance_vectors_round_trip`, `cu-core` functional count 24);
   `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*` and stale refs pruned.
6. Both `00-README.md` boards mark `RE12` with its final status and the `RE13` row/dependency; no
   `BLOCKING:` line is open; no forbidden change exists (no docs gate, no CI job beyond
   `tcc-integration`, no `paths:` filters, `ci.yml` trimmed to `lint`, `test`, `swift`,
   `ui-registry`, `gate` only (`RD-41`; no `continue-on-error` anywhere) plus the sanctioned
   `tcc-integration` lane (landed 2026-12-27 by `RT155`, PR #39, squash `edfed53`), no CJK, no telemetry, no
   version bump in `RE12`, no re-tag).

**Status at 2026-12-27: IN PROGRESS.** `RT148` registration artifact set and `RT150`–`RT154` are
DONE — merged with PR #37 (squash `90be0fc`, 2026-12-27, `topic/re12-plan-registration`; post-merge
`main` CI run `52168596690` green); `RT149` is DONE — merged via PR #36
(squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted; post-merge
`main` CI run `52124309141` green); `RT156`,
`RT157`, `RT158` and `RT159` are DONE — merged with PR #38 (branch
`topic/re12-tcc-lane`, the RE12 TCC-lane PR #38; golden-host real-TCC re-identity run PASS 2026-12-27,
real-AX run PASS 2026-12-27, masked-auth-dialog run PASS 2026-12-27 and signed-peer run PASS
2026-12-27); `RT155` is DONE — merged with PR #39 (branch `topic/re12-tcc-integration`; the
`tcc-integration` lane was added to `.github/workflows/ci.yml` in commit `044605b`; a
`workflow_dispatch` run on the PR branch, run id `52219464684`, was in progress at the time of
writing and its result is not claimed); the self-hosted runner `markmacmini-2` (labels
`self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at `~/actions-runner`; user
LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) was registered 2026-12-27 and
verified online via `gh api repos/mbuckaway/anton-cu/actions/runners`; `RT160`–`RT171` are PENDING
(including `RT163`, the first green `main` lane run + `O-13`/`OPEN-7` closeout). `main` at `240b4ab` was red from post-merge CI run `52055812800`; the failed run is
superseded by `86cb91e` (run `52124309141` green) and `90be0fc` (run `52168596690` green). The
host-readiness blocker (`~/traillens-signing/.work/build.keychain-db` locked) gates Phase 4's live
proofs. Every acceptance above is an obligation to verify, not a present result.

**Status at 2026-12-28: IN PROGRESS.** `RT156`–`RT159` are DONE — merged with PR #38 (squash
`9c2bc79`, branch `topic/re12-tcc-lane`); `RT155` is DONE — merged with PR #39 (squash `edfed53`,
branch `topic/re12-tcc-integration`); `RT163` is DONE — merged with PR #41 (branch
`topic/re12-rt163-closeout`): the self-hosted runner `markmacmini-2` is registered and online since
2026-12-27 (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`,
LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`), the first green lane run on `main`
is **`52227710399`** (push, head `edfed53`, 2026-12-28) with `lint`/`test`/`swift`/`ui-registry`/
`Gate success`/`TCC integration` all success (lane steps T0–T7), and the pre-merge validation
`workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including the lane;
`O-13` and `OPEN-7` are resolved/closed. PR #40 (squash `142493e`) fixed the second ShellKit flake
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest` (`FakeRuntimeServer` gained an optional
`adminReplyGate`; flake observed on PR #39 run `52222681677` at `DashboardRestartTests.swift:108`).
`RT160`–`RT162` and `RT164`–`RT171` remain PENDING *(superseded by the `RT160`–`RT171` closeout
status below: only `RT161`/`RT162` remain PENDING; further superseded 2026-12-31: `RT161`/`PR-16`
closed as superseded, `RT162` remains open owner-run)*. The 2026-12-27 status above is preserved as
history; the keychain blocker and the lane-pending state it records are superseded.

**Status at 2026-12-28 (RT160–RT171 closeout): IN PROGRESS pending merge.** *(superseded by the 2027-01-01 DONE status at the foot of this file: `RE12` closed, `RT162` the one owner-run residual, `v1.0.0` released via `Release` run `53168611630`)* `RT160` is DONE —
merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`): golden-host RT06 is closed
by disposition in `docs/spikes/15-golden-host.md` (host macOS 27.4 26D5036l, native 3440x1440,
synthetic targets provisioned per run; the RE1 Phase 0 checkbox is ticked). `RT163` is DONE — merged
with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`; post-merge `main` run
`52232432635` green). `RT164`–`RT171` are DONE — merged
with PR #42 (branch `topic/re12-rt160-rt171-closeout`): RC-05 Quit entry point (121
controls, 01 dashboard 27, 313 copy keys, `panel-dashboard.quit`, role `button`, action `host:quit`,
copyKey `panel.quit`, VoiceOver label `Quit Anton-CU`, `HostActions.quit`/`NSApplication` terminate;
registry regenerated, snapshot golden updated, mockup build + `measure-mockups --check` OK); RC-06
HUD origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`recordingHud.origin.y` and
restored clamped to the visible frame, nudge/drag/fitContent persist (6 new tests, app tests 34);
RE6-O4 fallback (a) closed and the preview-frame-shape mislabels corrected; MIT `LICENSE` (© 2026
Mark Buckaway) + `Cargo.toml` `[workspace.package] license = "MIT"` + SPDX headers in 400 source
files moved from `LicenseRef-Proprietary` to `MIT` (`cargo deny check` green); Homebrew docs
explicit-URL only; truth sweep + stale comments in `lifecycle.rs`/`dispatch.rs`/`admin.rs`;
`fixtures/conformance/` 8 vectors + `README.md` with functional test
`conformance::conformance_vectors_round_trip` (`cu-core` functional count 24); `.gitignore`
`*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`, stale refs pruned, release-signing runbook note. Test and
coverage record: Swift app 34 tests, ShellKit 256, Rust 4914 default / 4961 feature-on, coverage
92.12% lines / 90.70% branches. `RT161` and `RT162` were PENDING owner-run spikes at that revision; superseded 2026-12-31:
`PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162` remains the one
open owner-run Safari Settings checkbox verification (no FDA involved); registry 137 controls /
319 copy keys. Phase 4 is complete except `RT162`; Phase 5 is complete pending this
PR's merge; `RE13` `RT172`–`RT176` remain PENDING and need the owner's tag go-ahead. The earlier
status paragraphs are preserved as history.

---

## 12 Open questions & risks

### Open questions

- **OPEN: none.** The eight owner decisions dated 2026-12-27 settle every open question this epic
  faced: the TCC lane is built (not waived); the gap scope is to fix every gap with an RD only
  where source bytes are unrecoverable; RC-05 adds the Quit entry point; RC-06 keeps the nudge and
  persists the HUD origin; RE6-O4 accepts fallback (a) and closes; LICENSE is MIT; Homebrew docs
  are fixed; release rehearsal is v0.9.0 then v1.0.0 (`RE13`).
- **OPEN item dispositions carried into `RT148` (not questions for execution):** `Q9` → RESOLVED
  D-17/RD-8 (1800 s on the monotonic clock); `Q11` → RESOLVED fallback (a) with `RE6-O4` closed;
  `Q15` is resolved with the modern `Privacy_Accessibility` extension deep link (2026-12-31
  re-resolution, `override_pane_verified: true`, pane `system_app_protection_override` on 27.3+);
  Safari Developer-features toggle → `RT162` (remains open owner-run, copy-only `OPEN-1`); Full Disk
  Access reach → `RT161` (SUPERSEDED/CLOSED 2026-12-31 with `PR-16` by the zero-FDA Safari setup
  design — no FDA probe or plist write). `RT148` records these in
  `docs/PROJECTPLAN.md` §7.3 so it lists zero `OPEN` questions.

### Blocking

- **Host-readiness blocker (recorded Phase 0.2; Phase 4 only) — RESOLVED 2026-12-28.** The signing
  keychain `~/traillens-signing/.work/build.keychain-db` was locked (`codesign`
  `errSecInternalComponent`) and was added to the user search list; the owner unlocked it, the
  harness grant was in place and the Phase 4 live proofs (`RT155`–`RT159`) ran 2026-12-27. The lane
  landed (PR #39, squash `edfed53`) and its first green `main` run is **`52227710399`** on `edfed53`
  (2026-12-28), closing `O-13`/`OPEN-7`; `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch
  `topic/re12-rt163-closeout`). The self-hosted runner `markmacmini-2` (labels `self-hosted, macOS,
  ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2`) is registered and online since 2026-12-27; PR
  #40 (squash `142493e`) deflaked `DashboardRestartTests.hideDuringAwaitStopsSecondRequest`. No
  `BLOCKING:` is open; owner-only steps (tag pushes) remain scheduled; `RT160` and `RT164`–`RT171`
  are DONE — merged with PR #42 (branch `topic/re12-rt160-rt171-closeout`); `RT161`/`RT162` were pending owner-run at that revision; superseded 2026-12-31 — `PR-16`/`RT161`
  closed as superseded by the zero-FDA Safari setup design, `RT162` remains the one open owner-run
  Safari Settings checkbox verification; not an open `BLOCKING:` line.
  If a prerequisite in §2 is false at execution, stop at the last completed task, leave the branch
  green, and report the exact missing state — do not fabricate a pass.

### Risks

- **The lane needs an Aqua GUI session.** A headless daemon cannot run LaunchServices/TCC; a host
  update may reset grants. Mitigation: the lane runs only on a logged-in GUI host, and a red/absent
  lane on the tagged commit blocks release (`CI-AND-RELEASE.md` §8); restore grants and re-run. The
  runner `markmacmini-2` is installed as the user LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2` (registered 2026-12-27, online via `gh api
  repos/mbuckaway/anton-cu/actions/runners`); the first green `main` lane run is **`52227710399`**
  on `edfed53` (2026-12-28).
- **A host grant is absent at proof time.** Mitigation: `RT156` pre-flight exits non-zero with
  `HOST GRANT MISSING`; the proof never masquerades as the expected relation.
- **Unrecoverable source detail** (`list_apps` usage metadata, AX framework inspection, clipboard
  restore, `describe_node` format). Mitigation: mint the RD named in the task and freeze the target
  behaviour; never invent bytes.
- **RC-05 changes the frozen UI contract after the 1.0 lock.** Mitigation: the registry, inventory,
  copy deck, geometry measurement, mockups and snapshots move together in one PR; the registry
  check enforces it; the freeze-note addendum keeps the lock commit named.
- **The red lifecycle test depends on Darwin's lowest-free-fd reuse.** Mitigation: the gated
  `serveGate` sequence (park -> stop -> second server -> release -> assert `.malformedFrame`); the
  fix itself (serve owns close, stop only signals) is independent of fd reuse.
- **A flake rate is mistaken for a committed artifact.** Mitigation: the 2026-12-27 audit's local
  loop (two failures in 260 runs) is context; the committed reproduction is Phase 0.1/2.1. `RT149`'s
  record states the first 100-run loop had one failure at run 81 (log truncated; overlapped a
  branch checkout and concurrent doc edits), not reproduced in 350 later clean runs (150 + 200). A
  second ShellKit flake (`DashboardRestartTests.hideDuringAwaitStopsSecondRequest`) was fixed in PR
  #40 (squash `142493e`; `FakeRuntimeServer` optional `adminReplyGate`; observed on PR #39 run
  `52222681677` at `DashboardRestartTests.swift:108`).
- **`Core on Linux arm64` is assumed to still be a CI job.** Mitigation: the optional job was
  removed by the 2026-12-27 CI trim (`RD-41`); at that trim `ci.yml` had `lint`, `test`, `swift`,
  `ui-registry` and `gate` only, with no `continue-on-error` anywhere (superseded 2026-12-27:
  `RT155` added the `tcc-integration` lane, so `ci.yml` now carries those five jobs plus
  `tcc-integration`, still with no `continue-on-error` anywhere).
- **A live proof is skipped and reported as green.** Mitigation: exact exit-0-only assertions, no
  `#[ignore]`, no filter, run id and output relation recorded.
- **An owner-run check is mistaken for a decided item.** Mitigation: `RT162` (`OPEN-1`) stays open
  until the owner runs the documented Safari Settings checkbox verification on 27.4
  (`docs/runbooks/safari-automation.md`) and records the observed result; no decision is claimed
  without it. `RT161` (`PR-16`) is superseded/closed 2026-12-31 by the zero-FDA Safari setup design
  (no FDA probe, no plist write, no owner-run FDA spike).

---

**Status at 2027-01-01: DONE — `RE12` is closed; `RT162` remains the one owner-run residual.**

`RT148`–`RT171` are all DONE or closed: `RT148`, `RT150`–`RT154` (PR #37, squash `90be0fc`),
`RT149` (PR #36, squash `86cb91e`), `RT155` (PR #39, squash `edfed53`), `RT156`–`RT159` (PR #38,
squash `9c2bc79`), `RT160` and `RT164`–`RT171` (PR #42, branch
`topic/re12-rt160-rt171-closeout`), `RT163` (PR #41, squash `6ae4d01`), `RT161` superseded/closed
by the zero-FDA Safari setup design. The remaining `RE12` work landed after this sheet's last
status paragraph and rides the RE13 release: PR #56 (permission guide, Anton identity, own-code UI
capture, CLI/MCP parity, zero-FDA Safari) merged as squash `d04a299` with PR-head CI run
`53161907436` green — the registry was **9 screens / 136 controls / 312 copy keys** at that point
(01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=10, 09=12), superseding the 137/319 counts above;
the earlier UI review findings were closed and the macOS 27.4 permission panes are **System & App
Protection Override** and **Screen & System Audio Recording**. PR #57 `chore(release): bump version
to 1.0.0` merged as `e107aa3` (PR CI run `53164319860` green); `main` CI run `53166668150` is fully
green including `TCC integration` and `Gate success` (the `d04a299` push run `53164147546` TCC lane
failure was a sleeping display, `no display`, harness grant intact — no pipeline change). The
`v1.0.0` release is the release-bearing proof that `RE12`'s exit facts held at the tagged commit:
annotated tag `v1.0.0` on `e107aa3`, `Release` run **`53168611630`** all-green (`Release guard`,
`Build and sign`, `Publish release`, `Round-trip verify`, `Release success`), non-prerelease with
exactly four assets (`anton-cu-1.0.0-arm64.dmg` sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`, `anton-cu-1.0.0-arm64.pkg`
sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`, `SHA256SUMS`,
`SHA256SUMS.minisig`), cask PR #58 (`chore/cask-1.0.0`) squash-merged `d15837d`, and the
post-release local smoke passing (`minisign`, `shasum`, `spctl` on DMG/PKG, `pkgutil`, mounted app
1.0.0). **Still open and NOT claimed done:** `RT162` — the owner-run Safari Settings checkbox
verification on macOS 27.4 (copy-only `OPEN-1`; no FDA involved) — and the owner-run clean-host
Homebrew install smoke of 1.0.0, both needing the owner/admin. `RE13` is DONE (`RT172`–`RT176`
complete) and the register `RT148`–`RT176` is exhausted; topic branches are pruned. The
2026-12-27 and 2026-12-28 status paragraphs above are preserved as history.
