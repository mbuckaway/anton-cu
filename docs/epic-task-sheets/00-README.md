# Epic task sheets — index and status board

> **2027-01-01 RE13 closeout note (supersession note).** `RE12` and `RE13` are **DONE**, the
> register (`RT148`–`RT176`) is exhausted, and **`v1.0.0` is released**. This supersedes the
> "uncommitted; **not merged and not released**" wording in the reconciliation note below and the
> `IN PROGRESS` / `PENDING` status wording in the rows and status paragraphs below; the history is
> not rewritten. PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP parity,
> zero-FDA Safari) squash-merged as `d04a299` with PR-head CI run `53161907436` green — registry
> **9 screens / 136 controls / 312 copy keys**; PR #57 `chore(release): bump version to 1.0.0`
> merged as `e107aa3` with PR CI run `53164319860` green (`RT174` DONE); `main` CI run
> **`53166668150`** on `e107aa3` is fully green (`Lint and static checks`, `Tests and coverage`,
> `Swift shell`, `UI registry`, `TCC integration`, `Gate success` — the earlier `d04a299` push run
> `53164147546` had the TCC lane fail on the sleeping display, `no display`, with the harness grant
> intact; `e107aa3` is green with the display awake and no pipeline change). Annotated tag
> `v1.0.0` on `e107aa3` ran `Release` run **`53168611630`** all-green (`Release guard`, `Build and
> sign`, `Publish release`, `Round-trip verify`, `Release success`); the release is non-prerelease
> with exactly four assets — `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
> `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`),
> `anton-cu-1.0.0-arm64.pkg` (2,978,393 B, sha256
> `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`), `SHA256SUMS` (182 B) and
> `SHA256SUMS.minisig` (305 B) — `RT175` DONE. Cask PR #58 (`chore/cask-1.0.0`) squash-merged as
> `d15837d`; `main:Casks/anton-cu.rb` reads `version "1.0.0"` with the published `.pkg` sha256, and
> the post-release local smoke passed (`minisign -Vm`, `shasum -a 256 -c`, `spctl` on DMG and PKG,
> `pkgutil --check-signature`, mounted-app `--version` = 1.0.0). `RT176` is the closeout PR on
> `topic/re13-rt176-1-0-0-records` (branch; PR number not yet assigned). **Residual owner-run items,
> kept open and not claimed done:** the clean-host Homebrew install smoke of 1.0.0 (needs
> admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4). Every
> other register row is complete (`RT148`–`RT161` and `RT163`–`RT176` DONE; `RT162` open
> owner-run). All `topic/*` and `chore/cask-*` branches are pruned.

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and status blocks below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any status block in this file says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS); verification hooks `ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark`, `ANTON_CU_CAPTURE_WINDOW=<png path>`, only visible `NSPanel` surfaces captured, `showPermissionGuideForVerification` verification-only. The CLI mirrors the MCP tool names as kebab-case subcommands (24 release = 20 invoke + 4 recording / 25 with `--features cu-service/debug-tap`), adds `session` (stdin loop over one persistent UDS connection), global `--deadline-ms` (default 180000), `--attachment-dir` and `--json`, recording consent by TTY prompt or `--consent`; `get_app_state` reports `screenshot: W×H px`; MCP tool results carry the additive `attachments` array (including `data_base64`) when the UDS reply returns attachments; no `KIMI_CU_*` environment variables remain, update staging prefix `anton-cu-upgrade-`, `debug_tap` prefix `/tmp/anton-cu-pidtap-`, `scripts/uds-probe.sh` defaults `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead); the branch is not merged or released. Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **2026-12-31 zero-FDA update (supersession note).** Owner approved the mockup changes and the
> zero-Full-Disk-Access Safari setup revision landed in the uncommitted working tree on
> `topic/permission-guide` (not merged, not released). Full Disk Access is removed from the product:
> no FDA probe, no `needs_fda`, no `full_disk_access` field; `cu-macos::webdriver` (plist
> read/backup/write) deleted; `mcp.safari.enable` removed (frozen admin ops **16 = 11 + 5**:
> `mcp.safari.get`/`set`/`check`); `webdriver_plist_denied` and `safari_restart_required` removed;
> `mcp.safari.check` is FDA-free (explicit free loopback port, `GET /status`, `POST /session`;
> stderr not-configured/`--enable`/auth or `Allow remote automation` gate → disabled, session id →
> enabled, timeout/other → unknown; never reads the plist). Safari automation is user-enabled in
> Safari Settings ▸ Advanced ▸ Show features for web developers + Developer ▸ Allow remote
> automation and external agents, quit/reopen Safari; optional copy-only
> `/usr/bin/safaridriver --enable` pasted by the user in Terminal (Anton-CU never opens Terminal,
> never runs `--enable`, no `sudo`/credentials). Dashboard gets `safari-setup-dialog` (via
> `open-safari-setup`/toggle, `safari-automation-steps`, `open-safari-settings`,
> `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`, `safari-setup-done` →
> Restart Safari dialog); Browser bridge Safari card adds `open-safari-settings`,
> `safari-driver-optional`, `copy-safaridriver-enable`, 5 steps; screens 02/03/09 have no FDA
> row/control/note. Registry: **9 screens, 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7,
> 07=8, 08=11, 09=12), **319 copy keys**; measurements 02 560×683, 03 card 430×293 / guide 430×366,
> 04 scroll 701, 09 560×695 fits. `RD-16` and `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121`
> amended in place. **`PR-16`/`RT161` superseded/closed; `RT162` remains the one open owner-run
> Safari Settings checkbox verification; earlier UI review findings (guide docking side, duplicate
> dialogs, Accessibility copy, 27.4 Settings pane naming) remain open. Do NOT implement Full Disk
> Access or `mcp.safari.enable` — the register rows below are historical where they mention them.**
> Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests; SwiftLint and
> SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK; `measure-mockups
> --check` 22 measurements match. Full record: `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA
> round).

Single-writer artifact. One sheet per epic; each sheet is paired 1:1 with its execution prompt in
`docs/execution-prompts/`.

| # | Sheet | Epic | Phase | Milestone | Status | Topic branch |
|---|---|---|---|---|---|---|
| 1 | [RE1-walking-skeleton.md](RE1-walking-skeleton.md) | RE1 Walking skeleton | 0–1 | M1 | DONE — merged via PR #14 | `main` (branch deleted) |
| 2 | [RE2-observation-plane.md](RE2-observation-plane.md) | RE2 Observation plane | 2 | M2 | DONE — PR #15 | `topic/re2-observation-plane` (branch deleted) |
| 3 | [RE3-screenshots.md](RE3-screenshots.md) | RE3 Screenshots | 3 | M3 | DONE — PR #18 (squash, 1be4b58) | `main` (branch deleted) |
| 4 | [RE4-input-plane.md](RE4-input-plane.md) | RE4 Input plane | 4 | M4 | DONE — PR #21 | `main` (branch deleted) |
| 5 | [RE5-control-surfaces.md](RE5-control-surfaces.md) | RE5 Control surfaces | 5 | M5 | DONE — PR #24 (squash 30b2c6d) | `main` (branch deleted) |
| 6 | [RE6-menu-bar-app.md](RE6-menu-bar-app.md) | RE6 Menu-bar app + onboarding | 6 | M6 | DONE — PR #25 (squash 9649e73) | `main` (branch deleted) |
| 7 | [RE7-lifecycle-install.md](RE7-lifecycle-install.md) | RE7 Lifecycle & install | 7 | M7 | DONE — PR #27 (squash 3cb17a8) | `main` (branch deleted) |
| 8 | [RE8-record-replay.md](RE8-record-replay.md) | RE8 Record/replay | 8 | M8 | DONE — PR #29 (squash b6ffa50) | `main` (branch deleted) |
| 9 | [RE9-distribution-update.md](RE9-distribution-update.md) | RE9 Distribution & update | 9 | M9 | DONE — PR #31 (squash 68391f9) | `main` (branch deleted) |
| 10 | [RE10-parity-hardening.md](RE10-parity-hardening.md) | RE10 Parity closure & 1.0 | 10 | M10 | DONE — merged via PR #33 (squash e6e56aa; branch deleted) (144 match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures; 4,769 Rust tests; 92.11% lines / 90.58% branches; Swift 28 app / 236 ShellKit) | `main` (branch deleted) |
| 11 | [RE11-ui-contract-conformance.md](RE11-ui-contract-conformance.md) | RE11 UI contract conformance | 6–10 (continuous) | M10 | DONE — PR #35 (squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch deleted) | `main` (branch deleted) |
| 12 | [RE12-conformance-closure.md](RE12-conformance-closure.md) | RE12 Conformance closure | 0–10 (completion plan Phases 0–5) | M10 | **DONE (2027-01-01; `RT162` remains the one owner-run residual)** — `RT148` and `RT150`–`RT154` DONE — merged with PR #37 (squash `90be0fc`, `topic/re12-plan-registration`); `RT149` DONE — merged via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted); `RT156`–`RT159` DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`); `RT155` DONE — merged with PR #39 (squash `edfed53`, branch `topic/re12-tcc-integration`); PR #40 (squash `142493e`) deflakes `DashboardRestartTests.hideDuringAwaitStopsSecondRequest`; `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`; first green `main` lane run `52227710399` on `edfed53`, 2026-12-28; run `52232432635` on `6ae4d01`; `O-13`/`OPEN-7` closed); `RT160` and `RT164`–`RT171` DONE in the closeout PR (`PR #42`, branch `topic/re12-rt160-rt171-closeout`); `RT161` superseded/closed 2026-12-31 by the zero-FDA Safari setup design, `RT162` (owner-run Safari Settings checkbox verification) remains open | `topic/re12-plan-registration` (PR #37, `RT148` and `RT150`–`RT154`); `topic/re12-shellkit-fake-server-race` (merged via PR #36, branch deleted); `topic/re12-tcc-lane` (PR #38, merged); `topic/re12-tcc-integration` (PR #39, merged); `topic/re12-rt163-closeout` (PR #41, merged); `topic/re12-rt160-rt171-closeout` (`PR #42`, `RT160`, `RT164`–`RT171`) |
| 13 | [RE13-release-0-9-0-1-0-0.md](RE13-release-0-9-0-1-0-0.md) | RE13 0.9.0 → 1.0.0 releases | 9–10 (completion plan Phases 6–7) | M10 | **DONE (2027-01-01; `RT172`–`RT176` complete, `v1.0.0` released via run `53168611630`, cask `d15837d`, clean-host Homebrew smoke still owner-run)** — `RT172` DONE — merged with PR #43 (squash `5eec573`); `RT173` DONE — release `v0.9.2` (tag on `151e749`, `Release` run `52420555404` fully green, four assets, cask PR #49 merged `e683af1`; records in the `topic/re13-rt173-records` records PR; owner Homebrew/install smoke pending owner acceptance; `v0.9.0`/`v0.9.1` marked pre-release by the fix-forward chain); `RT174`–`RT176` PENDING on the owner's tag go-ahead | `topic/re13-rt172-version-0-9-0` (PR #43, merged); `topic/re13-rt173-version-0-9-2` (PR #48, merged); `topic/re13-rt173-records` (records PR); `chore/cask-0.9.2` (PR #49, merged `e683af1`); `chore/cask-0.9.1` (PR #46, closed) |

## ID namespace (frozen)

| Prefix | Owner document |
|---|---|
| `RD-1`..`RD-33` (+`2A`/`4A`/`5A`) | `docs/ARCHITECTURE.md` §1.1 |
| `R-01`..`R-121` (+`R-108A`), `RFR-1`..`RFR-13`, `U-01`..`U-54` (+`U-50A`..`U-50F`), `D-01`..`D-37`, `B-1`..`B-11`, `F-1`..`F-10` | `docs/REQUIREMENTS.md`, `docs/PARITY.md` |
| `RE1`..`RE13`, `RT01`..`RT176`, `M0`..`M10`, `PR-1`..`PR-n` | `docs/PROJECTPLAN.md` (`RE12`–`RE13` and `RT148`–`RT176` appended 2026-12-27 by the completion plan, no renumbering; `RE12-conformance-closure.md`, `RE13-release-0-9-0-1-0-0.md`) |
| `Q1`..`Q15` | `docs/DESIGN.md` |
| `O-1`..`O-18`, `SIGN-1` | `docs/CI-AND-RELEASE.md` |
| `G-n` | **Scoped per document**, not global: each runbook and task sheet numbers its own gotchas, so `G-1` differs by file. Cite doc-qualified (`docs/runbooks/local-development.md` G-1). |
| `OPEN-n` | **Scoped per document**, not global: a per-epic open item, numbered in its own sheet. Cite doc-qualified (`RE5` sheet `OPEN-3`), never as a bare global id. |

## Status board

Dependencies are defined once in `docs/PROJECTPLAN.md` §2.2.

| Epic | Depends on | Status | Branch / PR |
|---|---|---|---|
| RE1 | Phase-0 spike records (`docs/spikes/`) | DONE | `main` (PR #14, branch deleted) |
| RE2 | `RE1` | DONE — PR #15 | `topic/re2-observation-plane` (branch deleted) |
| RE3 | `RE2` | DONE — PR #18 (squash, 1be4b58) | `main` (branch deleted) |
| RE4 | `RE2`, `RE3` | DONE — PR #21 | `main` (branch deleted) |
| RE5 | `RE1`–`RE4` | DONE — PR #24 (squash 30b2c6d) | `main` (branch deleted) |
| RE6 | `RE5` | DONE — PR #25 (squash 9649e73) | `main` (branch deleted) |
| RE7 | `RE6` | DONE — PR #27 (squash 3cb17a8) | `main` (branch deleted) |
| RE8 | `RE4`, `RE5`, `RE6` | DONE — PR #29 (squash b6ffa50) | `main` (branch deleted) |
| RE9 | `RE7`, `RE8` | DONE — PR #31 (squash 68391f9) | `main` (branch deleted) |
| RE10 | `RE1`–`RE9` | DONE — merged via PR #33 (squash e6e56aa; branch deleted) (144 match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures; 4,769 Rust tests; 92.11% lines / 90.58% branches; Swift 28 app / 236 ShellKit) | `main` (branch deleted) |
| RE11 | `RE6`, `RE10` | DONE — PR #35 (squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch deleted) | `main` (branch deleted) |
| RE12 | `RE1`–`RE11` | **DONE (2027-01-01; `RT162` remains the one owner-run residual)** — `RT148` and `RT150`–`RT154` DONE — merged with PR #37 (squash `90be0fc`, `topic/re12-plan-registration`); `RT149` DONE — merged via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted) ([PR #36](https://github.com/mbuckaway/anton-cu/pull/36)); `RT156`–`RT159` DONE — merged with PR #38 (squash `9c2bc79`, branch `topic/re12-tcc-lane`); `RT155` DONE — merged with PR #39 (squash `edfed53`, branch `topic/re12-tcc-integration`); PR #40 (squash `142493e`) deflakes `DashboardRestartTests.hideDuringAwaitStopsSecondRequest`; `RT163` DONE — merged with PR #41 (squash `6ae4d01`, branch `topic/re12-rt163-closeout`; first green `main` lane run `52227710399` on `edfed53`, 2026-12-28; run `52232432635` on `6ae4d01`; `O-13`/`OPEN-7` closed); `RT160` and `RT164`–`RT171` DONE in the closeout PR (`PR #42`, branch `topic/re12-rt160-rt171-closeout`); `RT161` superseded/closed 2026-12-31 by the zero-FDA Safari setup design, `RT162` (owner-run Safari Settings checkbox verification) remains open | `topic/re12-plan-registration` (PR #37, `RT148` and `RT150`–`RT154`); `topic/re12-shellkit-fake-server-race` merged via PR #36 (branch deleted); `topic/re12-tcc-lane` (PR #38, merged); `topic/re12-tcc-integration` (PR #39, merged); `topic/re12-rt163-closeout` (PR #41, merged); `topic/re12-rt160-rt171-closeout` (`PR #42`, `RT160`, `RT164`–`RT171`) |
| RE13 | `RE12` | **DONE (2027-01-01; `RT172`–`RT176` complete, `v1.0.0` released via run `53168611630`, cask `d15837d`, clean-host Homebrew smoke still owner-run)** — `RT172` DONE (PR #43, squash `5eec573`); `RT173` DONE — release `v0.9.2` (tag on `151e749`, `Release` run `52420555404` fully green, four assets, cask PR #49 merged `e683af1`; records in the `topic/re13-rt173-records` records PR; owner Homebrew/install smoke pending owner acceptance; `v0.9.0`/`v0.9.1` marked pre-release by the fix-forward chain); `RT174`–`RT176` PENDING on the owner's tag go-ahead | `topic/re13-rt172-version-0-9-0` (PR #43, merged); `topic/re13-rt173-version-0-9-2` (PR #48, merged); `topic/re13-rt173-records` (records PR); `chore/cask-0.9.2` (PR #49, merged `e683af1`); `chore/cask-0.9.1` (PR #46, closed) |

Remediation 2026-12-18: [PR #23](https://github.com/mbuckaway/anton-cu/pull/23) merged (`8d8780e`, squash)
lands the RE1–RE4 audit remediation (RT51 peer gate landed, binding enforcement, delivery seams,
fixture/doc corrections); RE1–RE4 remain DONE. RE5 is DONE on `topic/re5-control-surfaces`
(RT48–RT58 landed; RT51 and RT53 fully landed; PR pending) — superseded 2026-12-20: RE5 merged via
PR #24 (squash `30b2c6d`; branch deleted).

Status 2026-12-19: RE5 merged to `main` via [PR #24](https://github.com/mbuckaway/anton-cu/pull/24)
(squash `30b2c6d`; branch deleted). RE6 is IN PROGRESS on `topic/re6-menu-bar-app` (all 19 tasks
landed; PR pending). Audit remediation folded into RE6: RT112, `anton-cu mcp` wiring,
`in12`/`in13`/`in17` downgraded to unverified with `U-51`/`U-52`/`U-53`,
`list_apps`/`get_window_state`/`capture` limitations, and the localisation Gate L1 deck-key
extraction fix plus `error.*` keys.

Status 2026-12-20: RE6 — Menu-bar app and onboarding is DONE, merged to `main` via
[PR #25](https://github.com/mbuckaway/anton-cu/pull/25) (squash `9649e73`; branch
`topic/re6-menu-bar-app` deleted; all 19 tasks landed; 3,445 Rust tests, 92.65% lines / 91.70%
branches, 45 fixtures; Swift 7 app / 161 ShellKit / 18 snapshot tests; production Swift 3,003
lines, design goal). The remediation facts above remain as recorded; the next epic is RE7 —
Lifecycle & install.

Status 2026-12-20: RE7 — Lifecycle & install is DONE, merged to `main` via
[PR #27](https://github.com/mbuckaway/anton-cu/pull/27) (squash `3cb17a8`; branch
`topic/re7-lifecycle-install` deleted; all seven tasks `RT69`–`RT74`, `RT116` landed; 3,733 Rust
tests, 92.83% lines / 91.48% branches, 45 fixtures; Swift 7 app / 181 ShellKit tests; parity rows
`uds26`, `uds27`, `uds32`, `ui12`, `ui13`, `ui14`, `up08`, `up09` green; `OPEN-7` remains — the
`anton-tcc-arm64` `tcc-integration` lane is planned/not present and is release-blocking per
`CI-AND-RELEASE.md` §8, not a merge blocker). Superseded 2026-12-28: `OPEN-7` is resolved — the
`tcc-integration` lane landed (PR #39, squash `edfed53`) and the first green `main` lane run is
**`52227710399`** on `edfed53`; see the 2026-12-28 entry. The next epic is RE8 — Record/replay.

## Supersession notes

`RD-20` adopts the macOS 27.3 (build 26C60) arm64 golden host with macOS 14 as the deployment floor
and supersedes the macOS 14 golden-host recipe wording in the completed RE1 and RE2 historical sheets
(`RE1-walking-skeleton.md`, `RE2-observation-plane.md`) and their paired execution prompts. Their
history is not rewritten and both statuses remain **DONE**.

Dated supersession notes (2026-12-19), without rewriting the historical sheets:

- **RE1 evidence-record numbering and `hello.methods` count.** The RE1 sheet/prompt cite evidence
  records 10–17, but the records actually present are 10–16 and 18; `hello.methods` is 21 names at
  this revision (20 default methods plus `debug_tap`, RD-19/D-22).
- **RE3 "What remains for RE3: nothing" and gate 7.6.** The sheet's "nothing remains" statement
  contradicts its own documented limitations; the historical gate-7.6 grep expecting 1 file to
  mention `response_too_large` now counts 3 after the RE5 dispatch
  (`crates/cu-core/src/uds/dispatch.rs`).
- **RE6 sheet/prompt line-budget command.** Superseded 2026-12-20: the ~3,000-line budget is a design
  goal, not a gate — the CI/local-gate assert and `LineBudgetTests` were removed. It still counts
  production Swift sources only (`apps/AntonCU/Sources` + `apps/AntonCU/Packages/ShellKit/Sources`;
  tests excluded; RD-3/RD-26/O-10).
- **3,000-line budget removed from tests and CI across the docs (2026-12-20).** The ~3,000-line
  Swift budget is a design goal tracked in review, not a hard gate, and is not asserted by tests, CI
  or the local gate; active gate commands and merge-gate assertions were removed across the plan set,
  task sheets, prompts and runbooks (design goal only).
- **RE5 sheet/prompt "PR pending" state.** Historical: RE5 merged via PR #24 (squash `30b2c6d`;
  branch deleted).

Status 2026-12-21: RE8 — Record/replay is IN PROGRESS on `topic/re8-record-replay` (all 12 tasks
`RT75`–`RT86` landed; PR pending). Landed: the RE8 recording modules (`cu-core::record`,
`cu-service::recording`, `cu-macos::record`, the recording MCP tools, and the ShellKit HUD); six
recording fixtures (U-37/U-38/U-40 captured 2026-12-21; U-39/U-41/U-42 captured 2026-12-14), 48
fixtures total; parity rows flipped — `PARITY.md` §8 `Rec/**Total**` reads `14 match · 4 fixed ·
0 mismatch · 0 unverified` (U-37…U-42 closed) and §2 `MCP/recording` stays `match`; gate tests
`rec01`–`rec14` and `rec16`–`rec18` (Rust default nextest; `rec01`/`rec02` are grant-free
integration tests in the default count), `mcp05_recording_tools_and_consent`, and the ShellKit Swift
tests `rec15_hud_controls` / `ui06_recording_hud_route`. OPEN dispositions: OPEN-1 (a)
`cu-core/src/record/` + `cu-service::mcp`; OPEN-2 one `cu-macos/src/record.rs`; OPEN-3 settled;
OPEN-4 `recording_limit_s`; OPEN-5 minimal `recording.status` + `consent_source`; OPEN-6
suppress-and-count fail-closed; OPEN-7 settled. OPEN-7 is carried from RE7: no `anton-tcc-arm64`
runner and no `tcc-integration` job in `ci.yml`; real-permission tests are release-blocking per
`CI-AND-RELEASE.md` §8, not a merge gate. Superseded 2026-12-28: `OPEN-7` is resolved (runner
`markmacmini-2` registered and online since 2026-12-27; lane landed PR #39, squash `edfed53`; first
green `main` lane run **`52227710399`** on `edfed53`). The next epic is RE9 — Distribution & update.

Status 2026-12-22: RE8 — Record/replay is DONE, merged to main via
[PR #29](https://github.com/mbuckaway/anton-cu/pull/29) (squash `b6ffa50`; branch
`topic/re8-record-replay` deleted; all 12 tasks `RT75`–`RT86` landed; 4,276 Rust tests, 92.24%
lines / 91.12% branches, 48 fixtures; Swift 200 ShellKit / 22 app tests; CI run `50906671106`
green including `Gate success`; `Rec/**Total**` 14 match · 4 fixed · 0 mismatch · 0 unverified;
`OPEN-7` remains — the `anton-tcc-arm64` `tcc-integration` lane is planned/not present and
release-blocking per `CI-AND-RELEASE.md` §8, not a merge blocker (superseded 2026-12-28: `OPEN-7`
resolved — first green `main` lane run **`52227710399`** on `edfed53`); the same PR removed the CI docs
gate and `scripts/check-docs.sh`, moved `ui-registry`/`gate` to `macos-15`, and made `core-linux`
optional). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
`core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only
(no docs/rustdoc step).

Status 2026-12-22: **RE9 — Distribution & update is IN PROGRESS on `topic/re9-distribution-update`
(not DONE; PR pending; not merged).** RT87–RT96 and appended RT122–RT133 are implemented in code.
RT124 release-rehearsal evidence is recorded (`workflow_dispatch`, `publish:false` run 51185494085, green); the tag-driven CI path has not been exercised (no tag cut). The new
release guard makes the branch dispatchable with `publish:false` (it skips only the `origin/main`
ancestor check for that rehearsal, while tag/version, `Gate success` on the dispatched commit and
tag immutability still apply); the rehearsal was run on the branch (run 51185494085, green). RT131
recovered `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`) and closed `U-48` (`up04` is
`match`). RT132/RT133 add the Homebrew cask install channel (`Casks/anton-cu.rb`) and README
`## Install` section (`R-108A`, owner direction 2026-12-22); distribution is GitHub-only. RT128
(Rec/MCP audit fold, including `fixtures/kimicu-0.7.10/recording/golden-row.jsonl`) is implemented
and green, so `Rec/**`/`MCP/recording` stay `match`. `U-54` is closed by
`up10_update_ui_states` (present and green in `cu-service::functional`); `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is
release-blocking, not a merge gate (superseded 2026-12-28: `OPEN-7` resolved — lane landed PR #39,
squash `edfed53`; first green `main` lane run **`52227710399`** on `edfed53`). There is no docs gate: `ci.yml` has no docs job;
`ui-registry`/`gate` run on `macos-15`; `core-linux` is optional/informational. Superseded
2026-12-23: RE9 merged to `main` via PR #31 (squash `68391f9`; branch deleted); see the 2026-12-23
entry below. The 2026-12-27 CI trim (RD-41) removed the `cargo doc` step from `lint` and the
optional `core-linux` job; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no
docs/rustdoc step).

Status 2026-12-23: **RE9 — Distribution & update is DONE**, merged to main via
[PR #31](https://github.com/mbuckaway/anton-cu/pull/31) (squash `68391f9`; branch
`topic/re9-distribution-update` deleted; all 22 tasks `RT87`–`RT96` + appended `RT122`–`RT133`
landed; 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268) / 90.75% branches
(4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227 ShellKit tests; CI run
51187486466 green on `c21283c` including `Gate success`; parity gate summary 177 rows — 138 match ·
28 fixed · 0 mismatch · 11 unverified, the 11 residual rows belong to Tools/Result/Input and are
owned by RE10; `U-48` closed by RT131, `U-54` closed by `up10_update_ui_states`, update matrix 0
unverified; RT124 rehearsal `workflow_dispatch` `publish:false` run 51185494085 green with
publish/round-trip skipped and the tag-driven CI path not exercised (no tag cut); `OPEN-7` remains —
the `anton-tcc-arm64` `tcc-integration` lane is planned/not present and release-blocking per
`CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: `OPEN-7` resolved — first green
`main` lane run **`52227710399`** on `edfed53`); distribution is GitHub-only with four release assets
(`.dmg`, required `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), `Casks/anton-cu.rb` and README
`## Install`; no docs gate, `ui-registry`/`gate` on `macos-15`, `core-linux` optional/informational).
Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional `core-linux` job are
removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no docs/rustdoc
step).
The next epic is RE10 — Parity closure and 1.0 hardening (the 11 residual unverified rows are RE10's
audit scope). Superseded: RE10 merged via PR #33 (squash `e6e56aa`; branch deleted); see the
2026-12-24 entries below.

Status 2026-12-24 (superseded — see the merged entry below): **RE10 — Parity closure and 1.0 hardening is IN PROGRESS on
`topic/re10-parity-hardening` (implemented in code; PR pending; not merged).** RT97–RT106 and
appended RT134–RT147 (14 tasks) are implemented; RT99–RT103 audit reports `docs/spikes/19`–`23` are
committed; RT105 rehearsal `docs/spikes/24-rollback-rehearsal.md` is PASS (N 0.1.0 → N+1 0.1.1
apply, forced-failure rollback restores the previous bundle and restarts the agent with typed
`update_apply_failed`, interrupted recording marked `interrupted`, uninstall/reinstall, side-by-side
with KimiCU, cleanup; three defects found and fixed). `docs/PARITY.md` §Gate summary is 177 rows —
**144 match · 33 fixed · 0 mismatch · 0 unverified**; 57 fixtures; RD-27…RD-33 and D-26…D-36 are
registered; 110/110 active requirements (`R-01`…`R-121` plus `R-108A`; `R-47`/`R-76` excluded by
design) are cited by green tests. Local gate 2026-12-24: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`);
coverage 92.11% lines (30357/32958) / 90.58% branches (4248/4690), only `src/main.rs` excluded;
Swift 28 app / 236 ShellKit tests; `swiftformat --lint` 0/87; `swiftlint --strict` 0 violations;
`cargo deny check`, `cargo machete`, `cargo hack check --rust-version --workspace`, `cargo doc`
pass; release-binary unsigned-override `strings`/`nm` = 0; no `debug_tap` markers in the default
release binary; `todo!`/`unimplemented!`/`#[ignore]` scans clean. The cutover record is published in
`STATUS.md`; the tag-driven GitHub release round-trip remains unexercised until the 1.0 tag
(four assets, no ZIP, GitHub-only, Homebrew cask); the 1.0 version bump is its own PR per
`CI-AND-RELEASE.md` §4.4. `Gate success` has not run on the branch yet. Next after merge: the
RE9/RE10 mark-done flow; RE11 remains. Superseded 2026-12-24: RE10 merged via PR #33 (squash
`e6e56aa`; branch deleted); see the 2026-12-24 merged entry below. The 2026-12-27 CI trim (RD-41)
removed the `cargo doc` step from `lint` and the optional `core-linux` job; `ci.yml` jobs are
`lint`, `test`, `swift`, `ui-registry`, `gate` only (no docs/rustdoc step).

Status 2026-12-24: **RE10 — Parity closure and 1.0 hardening is DONE**, merged to `main` via
[PR #33](https://github.com/mbuckaway/anton-cu/pull/33) "RE10: parity closure and 1.0 hardening
(RT97–RT106, RT134–RT147)" (squash `e6e56aa`; branch `topic/re10-parity-hardening` deleted, remote
and local; PR head `41398ce`; PR-head CI run `51523835574` `Gate success` green; RT97–RT106 plus
appended RT134–RT147 landed). Verification: 4,769 Rust tests passed, 0 skipped (default profile) and
4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`); coverage 92.11% lines
(30357/32958) / 90.58% branches (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236
ShellKit tests; 57 fixtures; `docs/PARITY.md` §Gate summary 177 rows — 144 match · 33 fixed ·
0 mismatch · 0 unverified; D-01…D-37; RD-1…RD-33; RT105 rollback rehearsal PASS
(`docs/spikes/24-rollback-rehearsal.md`). Post-merge `main` CI run
[51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and static
checks`, `Swift shell` and `UI registry` are green, `Tests and coverage` completed `success` (run
`51648846780` conclusion), and `Core on Linux arm64` fails by design
(optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
`core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only
(no docs/rustdoc step). Residuals remain: the tag-driven GitHub release round-trip is unexercised
until the 1.0 tag; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane planned/absent;
release-blocking per `docs/CI-AND-RELEASE.md` §8, not a merge gate — superseded 2026-12-28:
`OPEN-7` resolved, first green `main` lane run **`52227710399`** on `edfed53`); the 1.0 version bump remains
its own PR
(`docs/CI-AND-RELEASE.md` §4.4). The remaining epic is RE11 — UI contract conformance on
`topic/re11-ui-contract-conformance` (not started) — superseded 2026-12-26: RE11 is DONE, merged via
PR #35 (squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch deleted); the post-merge
`main` run `52055812800` on `240b4ab` was red on the ShellKit `FakeRuntimeServer` fd-reuse race,
fixed by `RT149` (PR #36, squash `86cb91e`, green `main` run `52124309141`).

Status 2026-12-26: **RE11 — UI contract conformance is DONE**, merged via PR #35 (squash `240b4ab`;
branch `topic/re11-ui-contract-conformance` deleted; RT117, RT119, RT120, RT121 landed; RT118
removed; PR-head run `52054322360`). The epic register is exhausted — no PENDING epic remains. Next
is the separate 1.0 version-bump PR and the `v1.0.0` tag. Superseded 2026-12-27: the completion plan
extends the register with RE12 (Conformance closure, IN PROGRESS) and RE13 (0.9.0 → 1.0.0 releases,
PENDING) — the register is no longer exhausted and the release path is the v0.9.0 rehearsal release
then v1.0.0; see the 2026-12-27 entry below.

Status 2026-12-27: **the register is extended — RE12 Conformance closure is IN PROGRESS and RE13
0.9.0 → 1.0.0 releases is PENDING.** The approved completion plan registers 29 appended tasks,
`RT148`–`RT176`: RE12 owns `RT148`–`RT171` (24 tasks; depends on `RE1`–`RE11`) and RE13 owns
`RT172`–`RT176` (5 tasks; depends on `RE12`). No existing id was renumbered, renamed or reused; the
ID-namespace row above now carries `RE1`..`RE13` and `RT01`..`RT176`. Context: post-merge `main` CI
run `52055812800` on `240b4ab` is red (ShellKit `FakeRuntimeServer` fd-reuse race, `RT149`), and the
2026-12-27 audit found a dropped RE3 → RE8 preview-frame hand-off (`RT150`), dropped/documented gaps
(`RT151`–`RT154`), never-run live proofs and the release-blocking `OPEN-7`/`O-13` TCC lane
(`RT155`–`RT160`, `RT163`), open UI decisions (`RC-05`, `RC-06`, `RE6-O4`, `PR-16`, `OPEN-1`;
`RT161`, `RT162`, `RT164`–`RT166`), stale docs and repo hygiene (`RT167`–`RT171`), and the
unexercised tag-driven release path `O-18` (RE13 `RT172`–`RT176`). Owner decisions (2026-12-27):
build the `tcc-integration` lane on `anton-tcc-arm64` (not a waiver); cut a real `v0.9.0` rehearsal
release first, then `v1.0.0`; fix every gap (RD only when the source bytes are unrecoverable);
register a Quit entry point (`RC-05`, the 121st control after the 1.0 UI lock at `240b4ab`);
keep the HUD arrow-key nudge and persist its origin (`RC-06`); accept fallback (a) for `RE6-O4`
(browser route always renders `not-installed`, no file read, no poll); add an MIT `LICENSE`; fix the
Homebrew docs to the explicit-URL tap form only. Status at writing: `RT148` (plan registration) is
on `topic/re12-plan-registration` (PR #37 open); `RT149` (ShellKit fake-server race and HUD timer
flake) was awaiting merge in [PR #36](https://github.com/mbuckaway/anton-cu/pull/36) on
`topic/re12-shellkit-fake-server-race`; superseded later on 2026-12-27: `RT149` is DONE — merged via
PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted;
post-merge `main` CI run `52124309141` green). RE12 is **IN PROGRESS** (`RT148` and `RT150`–`RT154`
DONE — merged with PR #37; `RT155`–`RT171` pending — superseded 2026-12-28: `RT155` DONE (PR #39,
squash `edfed53`), `RT156`–`RT159` DONE (PR #38, squash `9c2bc79`), `RT163` DONE (PR #41,
first green `main` lane run `52227710399` on `edfed53`; `O-13`/`OPEN-7` closed), `RT160`–`RT162` and
`RT164`–`RT171` pending; see the 2026-12-28 entry) and RE13 is **PENDING** (needs RE12; the lane is
landed and green on `main`, and a green lane run on the tagged commit is still required). On 2026-12-27 the CI trim
(RD-41) rides in PR #37: the `cargo doc` step is removed from `lint` and the optional `core-linux`
job is removed, so `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no
docs/rustdoc step, no `core-linux` job) and the required check remains exactly `Gate success`; the
host readiness probe passed (`capture-conformance` `status: ok`; `input-conformance` `overall: ok`,
`accessibility` + `screen_recording` true; signing keychain unlocked). Details:
`docs/PROJECTPLAN.md` §2.1/§2.2/§7.3/§7.4, [RE12-conformance-closure.md](RE12-conformance-closure.md),
[RE13-release-0-9-0-1-0-0.md](RE13-release-0-9-0-1-0-0.md) and their paired prompts.

Status 2026-12-28: **RE12 — Conformance closure remains IN PROGRESS; `RT148`–`RT160` and
`RT163`–`RT171` are DONE (`RT160` and `RT164`–`RT171` in the closeout PR `PR #42`,
branch `topic/re12-rt160-rt171-closeout`), `RT161`/`RT162` are PENDING owner-run (superseded
2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162`
remains open owner-run), and the TCC lane is green on `main`.** PR #36 (`RT149`) merged as squash `86cb91e` (green `main` run `52124309141`);
the failed run `52055812800` on `240b4ab` is superseded by green `main` runs `52124309141`
(`86cb91e`) and `52168596690` (`90be0fc`). PR #38 (`RT156`–`RT159`) merged to `main`
as squash `9c2bc79`; PR #39 (`RT155`, the `tcc-integration` lane in `.github/workflows/ci.yml`)
merged as squash `edfed53`; PR #40 (deflake of
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest`, with `FakeRuntimeServer` gaining an
optional `adminReplyGate`; flake observed on PR #39 run `52222681677` at
`DashboardRestartTests.swift:108`) merged as squash `142493e`; PR #37 (`RT148` and `RT150`–`RT154`)
is squash `90be0fc`. The self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64,
anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
`actions.runner.mbuckaway.anton-cu.markmacmini-2`) has been registered and online since 2026-12-27.
The first green lane run on `main` is CI run **`52227710399`** (push, head `edfed53`, 2026-12-28):
jobs `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` all succeeded
(lane steps T0–T7); the pre-merge validation `workflow_dispatch` run `52222684623` on branch head
`c9bb2b9` was green including the lane. `RT163` is DONE — merged with PR #41 (squash `6ae4d01`,
2026-12-28; branch `topic/re12-rt163-closeout`; green `main` run `52232432635` on `6ae4d01`);
`O-13` and `OPEN-7` are resolved/closed. `RT160` and `RT164`–`RT171` are DONE in the closeout PR
(`PR #42`): RT06 closed by disposition, Quit control at 121 controls (`RT164`), HUD
origin persistence (`RT165`), `RE6-O4` fallback (a) closed (`RT166`), MIT `LICENSE` + `license =
"MIT"` + MIT SPDX headers on 400 files (`RT167`), Homebrew docs fixed (`RT168`), docs truth sweep
(`RT169`), `fixtures/conformance/` vectors + `conformance_vectors_round_trip` (`RT170`), `.gitignore`
secret patterns + stale-ref prune (`RT171`); verification on the branch: 4,914 Rust tests default /
4,961 feature-on, 92.12% lines / 90.70% branches, Swift 34 app / 256 ShellKit tests, 58 manifest
fixtures + 8 conformance vectors. `RT161` (`PR-16`) and `RT162` (`OPEN-1`) remain PENDING
owner-run (the agent session lacks Full Disk Access; procedures in `docs/runbooks/safari-automation.md`;
rows in `docs/ui/UI-GAP-REGISTER.md` §4) — superseded 2026-12-31: `PR-16`/`RT161` closed as
superseded by the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari
Settings checkbox verification. This supersedes the
`OPEN-7` remains / planned-lane wording in the 2026-12-20 (RE7), 2026-12-22 (RE8/RE9), 2026-12-23
(RE9) and 2026-12-24 (RE10) entries; those dated records remain as history. `RE13` remains
**PENDING** (needs `RE12` exit); the release
checklist still requires a green `tcc-integration` lane run on the tagged commit.

Status 2026-12-29: **RE13 Phase 6 (`RT172`/`RT173`) is DONE via fix-forward to `v0.9.2`; Phase 7
(`RT174`–`RT176`) is PENDING on the owner's tag go-ahead; `RE13` remains IN PROGRESS.** `RT172`
(0.9.0 version bump) merged via PR #43 (squash `5eec573`, branch `topic/re13-rt172-version-0-9-0`).
`RT173` is DONE — release `v0.9.2`: the `0.9.2` patch bump merged via PR #48 (squash `151e749`,
branch `topic/re13-rt173-version-0-9-2`; `main` CI run `52418503537` green: `Gate success` +
`tcc-integration`); tag `v0.9.2` on `151e749` ran `Release` run **`52420555404`** fully green
(`guard`, `build-sign`, `publish`, `round-trip`, `Release success`); release `v0.9.2` is
non-prerelease with exactly four assets (`anton-cu-0.9.2-arm64.dmg` sha256
`f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`, `anton-cu-0.9.2-arm64.pkg`
sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`, `SHA256SUMS`,
`SHA256SUMS.minisig`); local verification of the v0.9.2 assets passed (`minisign`, `shasum`, `spctl`
DMG/PKG, `pkgutil` notarization trusted, mounted-DMG binary `--version` = `0.9.2`); cask PR #49
(`chore/cask-0.9.2`, head `12ce5426`, CI run `52421926405` `action_required` on the bot-opened PR,
approved, `Gate success` green) was squash-merged `e683af1` and `main:Casks/anton-cu.rb` reads
`version "0.9.2"` sha256 `2d34f007…` matching `SHA256SUMS`; records are in the
`topic/re13-rt173-records` records PR. Pre-release fix-forward history (never re-tagged): tag
`v0.9.0` on `5eec573` ran `Release` run `52403917163` (`guard`/`build-sign` green, `publish`
failed on a `gh release view --jq -r` invocation bug, `round-trip` skipped; `v0.9.0` marked
pre-release; fix PR #44, squash `76b0823`); `0.9.1` bump PR #45 (squash `ed7fcd0`), tag `v0.9.1`
ran `Release` run `52412061483` (`publish` failed at cask PR creation until the repo setting
`can_approve_pull_request_reviews: true` was enabled with default workflow permissions left at
read; attempt 2 `publish` green, cask PR #46 closed and branch deleted; `round-trip` then failed on
`gh release download` without `--repo` after `cd`; `v0.9.1` marked pre-release; fix PR #47, squash
`3d5a6ba`). The owner Homebrew/install smoke is NOT yet run — pending owner acceptance (the owner
installs and tests 0.9.2 next; pkg/cask install needs admin). `RT161`/`RT162` remain PENDING
owner-run at that revision (superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the
zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari Settings checkbox
verification); `RT174`–`RT176` (1.0.0) remain PENDING. The 2026-12-27 and 2026-12-28 entries above are preserved as history.

Status 2026-12-31 (zero-FDA Safari setup revision, uncommitted working tree on `topic/permission-guide`,
owner-approved mockups; not merged and not released): registry **9 screens, 137 controls** (01=35,
02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**; frozen admin ops **16
(11 + 5)** — `mcp.safari.enable` removed, `mcp.safari.get`/`set`/`check` remain; `PR-16`/`RT161`
closed as superseded by the zero-FDA design; `RT162` remains the one open owner-run Safari Settings
checkbox verification; earlier UI review findings (guide docking side, duplicate dialogs,
Accessibility copy, 27.4 Settings pane naming) remain open. Verification: workspace tests pass;
ShellKit 359 tests / 57 suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry
--check` 137 controls + copy keys OK; `measure-mockups --check` 22 measurements match. `RE12`
remains IN PROGRESS (only `RT162` open); `RE13` remains IN PROGRESS (`RT174`–`RT176` 1.0.0 PENDING
owner tag go-ahead). See `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA round).

Status 2027-01-01 (`topic/permission-guide` working tree, uncommitted on top of `f9f400d`; not
merged and not released): the Anton identity, the four permission-guide review closures, own-code
UI capture and CLI/MCP parity landed. Registry **9 screens, 136 controls** (01=35, 02=9, 03=17,
04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) — superseding the
137 controls / 319 copy keys above. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus
five copy keys) is removed; `menu_bar_icon` stays in the `settings.get`/`settings.set` contract and
is ignored by the shell; screens 08/09 render no Proposal block while their `origin: proposal`
provenance stays. Route geometry: 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367
floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278
preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the
approved mockup panel heights (the earlier 08 560×714 / 09 560×695 figures are superseded;
`fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the new geometry, manifest sha256
`e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`, `scripts/fixtures-verify.sh`
OK 58 fixtures). Permission guide: one floating guide panel (the onboarding card is the separate
first-run surface) docked 16 pt left or right of the System Settings window inside that screen's
`visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings
is absent; `beginPermissionGuide` probes first and short-circuits when both permissions are already
granted; the next pane opens on a user-started Accessibility → Screen Recording transition;
macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording**
with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings
the 2026-12-31 note listed as open are **closed**; Full Disk Access stays removed. UI capture is
own-code (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay`
fallback; no `/usr/sbin/screencapture`) via `scripts/capture-app.sh` and
`scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6
REVIEW, overall PASS). CLI: per-tool kebab-case subcommands mirroring the MCP tool names (24 in the
release build = 20 invoke + 4 recording; 25 with `--features cu-service/debug-tap`), `session`,
global `--deadline-ms` (default 180000), `--attachment-dir`, `--json`, recording consent by TTY
prompt or `--consent`; `get_app_state` reports `screenshot: W×H px`; MCP results carry the additive
`attachments` array; no `KIMI_CU_*` environment variables remain, update staging prefix
`anton-cu-upgrade-`, `debug_tap` prefix `/tmp/anton-cu-pidtap-`, `scripts/uds-probe.sh` defaults
`~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`. Verification: Swift 60 app
/ 397 ShellKit tests pass; Swift coverage last verified at 94.56% line before the final capture
edits and Rust tests/coverage before the final naming edits (final gate runs pending); mockup
Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK;
`measure-mockups --check` 22 measurements match. `RE12` remains IN PROGRESS (only `RT162` — the
owner-run Safari Settings checkbox verification — open); `RE13` remains IN PROGRESS (`RT174`–`RT176`
1.0.0 PENDING owner tag go-ahead). See `docs/REVIEW-FINDINGS.md` 2027-01-01.

Status 2027-01-01 (RE13 release `v1.0.0` and register closeout): **`RE12` and `RE13` are DONE, the
register (`RT148`–`RT176`) is exhausted, and `v1.0.0` is released** — superseding the `IN
PROGRESS`/`PENDING` wording in the 2026-12-31 and 2027-01-01 entries above and the "not merged and
not released" wording of the 2027-01-01 reconciliation note. PR #56 (permission guide, Anton
identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari) squash-merged `d04a299` (PR-head CI
run `53161907436` green; registry **9 screens / 136 controls / 312 copy keys**); PR #57
`chore(release): bump version to 1.0.0` squash-merged `e107aa3` (PR CI run `53164319860` green;
`RT174` DONE); `main` CI run **`53166668150`** on `e107aa3` is fully green (`Lint and static
checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate success` —
the earlier `d04a299` push run `53164147546` had the TCC lane fail on the sleeping display, `no
display`, harness grant intact; `e107aa3` is green with the display awake and no pipeline change).
Annotated tag `v1.0.0` on `e107aa3` ran `Release` run **`53168611630`** all-green (`Release guard`,
`Build and sign`, `Publish release`, `Round-trip verify`, `Release success`) with a non-prerelease
release carrying exactly four assets: `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
(2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
`SHA256SUMS` (182 B) and `SHA256SUMS.minisig` (305 B) — `RT175` DONE; cask PR #58
(`chore/cask-1.0.0`) squash-merged `d15837d` with `Casks/anton-cu.rb` at `version "1.0.0"` and the
PKG sha256; the post-release local smoke passed (`minisign`, `shasum`, `spctl` DMG/PKG, `pkgutil`,
mounted app 1.0.0). `RT176` is the closeout PR on `topic/re13-rt176-1-0-0-records` (PR number not
yet assigned). **Residual owner-run items, kept open and NOT claimed done:** the clean-host
Homebrew install smoke of 1.0.0 (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox
verification on macOS 27.4). Every other register row is complete (`RT148`–`RT161` and
`RT163`–`RT176` DONE; `RT162` open owner-run), and the topic branches are pruned.
