# Execution prompts — index

> **2027-01-01 RE13 closeout note (supersession note).** `RE12` and `RE13` are **DONE**, the
> register (`RT148`–`RT176`) is exhausted, and **`v1.0.0` is released**. This supersedes the
> "uncommitted; **not merged and not released**" wording in the reconciliation note below, the
> `IN PROGRESS` / `PENDING` wording in the notes below, and the `RT162` / `RT174`–`RT176` open
> wording in the 2027-01-01 note at the foot of this file; the history is not rewritten. PR #56
> (permission guide, Anton identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari)
> squash-merged as `d04a299` with PR-head CI run `53161907436` green — registry **9 screens / 136
> controls / 312 copy keys**; PR #57 `chore(release): bump version to 1.0.0` merged as `e107aa3`
> with PR CI run `53164319860` green (`RT174` DONE); `main` CI run **`53166668150`** on `e107aa3`
> is fully green (`Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`,
> `TCC integration`, `Gate success` — the earlier `d04a299` push run `53164147546` had the TCC lane
> fail on the sleeping display, `no display`, with the harness grant intact; `e107aa3` is green
> with the display awake and no pipeline change). Annotated tag `v1.0.0` on `e107aa3` ran `Release`
> run **`53168611630`** all-green (`Release guard`, `Build and sign`, `Publish release`,
> `Round-trip verify`, `Release success`); the release is non-prerelease with exactly four assets —
> `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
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
> owner-run); the `Depends on` columns below are unchanged (`RE12`: `RE1`–`RE11`; `RE13`: `RE12` —
> all DONE). All `topic/*` and `chore/cask-*` branches are pruned.

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this file says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release = 20 invoke + 4 recording / 25 with `--features cu-service/debug-tap`), adds `session` (stdin loop over one persistent UDS connection), global `--deadline-ms` (default 180000), `--attachment-dir` and `--json`, recording consent by TTY prompt or `--consent`; `get_app_state` reports `screenshot: W×H px`; MCP tool results carry the additive `attachments` array (including `data_base64`) when the UDS reply returns attachments; no `KIMI_CU_*` environment variables remain, update staging prefix `anton-cu-upgrade-`, `debug_tap` prefix `/tmp/anton-cu-pidtap-`, `scripts/uds-probe.sh` defaults `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead); the branch is not merged or released. Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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
> Access or `mcp.safari.enable` — prompts below are historical where they mention them.**
> Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests; SwiftLint and
> SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK; `measure-mockups
> --check` 22 measurements match. Full record: `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA
> round).

Single-writer artifact. One self-contained paste-and-run prompt per epic, paired 1:1 with its task
sheet in `docs/epic-task-sheets/`. Load a prompt into the matching writer agent named inside it
(`tdd-rust-writer` for Rust, `tdd-swift-writer` for the SwiftUI shell, `shell-code-writer` for
probes/scripts, `config-writer` for workflow/config).

Dependencies are defined once in `docs/PROJECTPLAN.md` §2.2.

| Prompt | Epic | Phase | Owns | Tasks | Depends on |
|---|---|---|---|---|---|
| [RE1-walking-skeleton.md](RE1-walking-skeleton.md) | RE1 | 0–1 | workspace, protocol, service, UDS hello/invoke, `list_apps` | RT01–RT16, RT16A | Phase-0 spike records (`docs/spikes/`) |
| [RE2-observation-plane.md](RE2-observation-plane.md) | RE2 | 2 | AX capture/render/snapshot store, window/app tools | RT17–RT28, RT17A | `RE1` |
| [RE3-screenshots.md](RE3-screenshots.md) | RE3 | 3 | ScreenCaptureKit, attachments, preview | RT29–RT34 | `RE2` |
| [RE4-input-plane.md](RE4-input-plane.md) | RE4 | 4 | click/type/key/scroll/drag/set/select/secondary/paste | RT35–RT47, RT35A, RT47A | `RE2`, `RE3` |
| [RE5-control-surfaces.md](RE5-control-surfaces.md) | RE5 | 5 | full UDS, MCP stdio, peer validation, approval | RT48–RT58 | `RE1`–`RE4` |
| [RE6-menu-bar-app.md](RE6-menu-bar-app.md) | RE6 | 6 | SwiftUI shell, panel routes, onboarding | RT59–RT68, RT107–RT115 | `RE5` |
| [RE7-lifecycle-install.md](RE7-lifecycle-install.md) | RE7 | 7 | launch agent, TCC, state, install/uninstall | RT69–RT74, RT116 | `RE6` |
| [RE8-record-replay.md](RE8-record-replay.md) | RE8 | 8 | consent, sources, filter/redact, HUD, storage | RT75–RT86 | `RE4`, `RE5`, `RE6` |
| [RE9-distribution-update.md](RE9-distribution-update.md) | RE9 | 9 | signed/notarized release, update path | RT87–RT96, RT122–RT133 | `RE7`, `RE8` |
| [RE10-parity-hardening.md](RE10-parity-hardening.md) | RE10 | 10 | parity closure, hardening, 1.0 | RT97–RT106, RT134–RT147 | `RE1`–`RE9` |
| [RE11-ui-contract-conformance.md](RE11-ui-contract-conformance.md) | RE11 | 6–10 (continuous) | UI doc trace matrix, conformance audit, index upkeep, 1.0 lock | RT117, RT119–RT121 | `RE6`, `RE10` |
| [RE12-conformance-closure.md](RE12-conformance-closure.md) | RE12 | 0–10 (completion plan 0–5) | green `main` (ShellKit race), gap closures, `tcc-integration` lane + live proofs, UI decisions (RC-05, RC-06), RE6-O4, MIT licence, Homebrew docs, truth sweep, conformance vectors, repo hygiene | RT148–RT171 | `RE1`–`RE11` |
| [RE13-release-0-9-0-1-0-0.md](RE13-release-0-9-0-1-0-0.md) | RE13 | 9–10 (completion plan 6–7) | 0.9.0 and 1.0.0 version bumps, tags, release runs, cask PRs, Homebrew smoke, closeout | RT172–RT176 | `RE12` |

## Sequencing

Dependencies are honored strictly; a dependency cycle is resolved in explicit passes, never by
weakening a gate. Phase 0 (the `docs/spikes/` evidence set) is an entry condition for RE1: the epic
verifies the spike record and stops with `BLOCKING:` if it is missing — it does not fabricate a pass.

## Supersession note

`RD-20` adopts the macOS 27.3 (build 26C60) arm64 golden host with macOS 14 as the deployment floor
and supersedes the macOS 14 golden-host recipe wording in the completed RE1 and RE2 historical
prompts (`RE1-walking-skeleton.md`, `RE2-observation-plane.md`). Their paired sheets keep their
**DONE** statuses and their history is not rewritten.

Dated supersession note (2026-12-27): the prompt index is extended with RE12 Conformance closure
(`RE12-conformance-closure.md`, RT148–RT171, depends on `RE1`–`RE11`, IN PROGRESS — `RT149` DONE,
merged via PR #36, squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race`
deleted, post-merge `main` CI run `52124309141` green; `RT148` registration on
`topic/re12-plan-registration`, PR #37 open) and RE13 0.9.0 → 1.0.0
releases (`RE13-release-0-9-0-1-0-0.md`, RT172–RT176, depends on `RE12`, PENDING). The 2026-12-27
CI trim (RD-41) rides in PR #37: the `cargo doc` step is removed from `lint` and the optional
`core-linux` job is removed, so `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate`
only (no docs/rustdoc step, no `core-linux` job) and the required check remains exactly
`Gate success`. Host readiness probe passed (`capture-conformance` `status: ok`;
`input-conformance` `overall: ok`, `accessibility` + `screen_recording` true; signing keychain
unlocked). The rows' `Depends on` mirror `docs/PROJECTPLAN.md` §2.2; the earlier
prompts and their DONE statuses are untouched. The dated completion-plan register is in
`docs/PROJECTPLAN.md` §7.4 (2026-12-27) and the paired board is
`docs/epic-task-sheets/00-README.md`.

Dated supersession note (2026-12-28): `RE12` `RT163` closeout — runner `markmacmini-2` is registered
and online since 2026-12-27 (`anton-tcc-arm64` label); the `tcc-integration` job landed in
`.github/workflows/ci.yml` via PR #39 (squash `edfed53`); the first green lane run on `main` is CI
run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), with pre-merge
`workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) green including the lane. `O-13`
and `OPEN-7` are RESOLVED/CLOSED; `RT155`–`RT159` and `RT163` are DONE (PR #38 squash `9c2bc79`,
PR #39 squash `edfed53`; PR #40 squash `142493e` deflaked `DashboardRestartTests`), the remaining
`RT160`–`RT171` are PENDING, and `RE13` remains PENDING. The 2026-12-27 note and the earlier pending
wording are the historical record.

Dated supersession note (2026-12-29): `RE13` `RT172` and `RT173` are DONE via fix-forward to
**`v0.9.2`**, and release `v0.9.2` is published. `RT172` is DONE — 0.9.0 version bump merged with
PR #43 (squash `5eec573`, branch `topic/re13-rt172-version-0-9-0`). `RT173` is DONE — tag
`v0.9.2` on `151e749` ran `Release` run `52420555404` fully green (`guard` → `build-sign` →
`publish` → `round-trip` → `Release success`) with exactly four assets
(`anton-cu-0.9.2-arm64.dmg`, `anton-cu-0.9.2-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`;
`.pkg` sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`, `.dmg` sha256
`f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`); the `0.9.2` bump PR #48
(squash `151e749`) had green `main` CI run `52418503537` (`Gate success` + `tcc-integration`);
cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`, CI run `52421926405` `action_required` approved)
was squash-merged `e683af1` with `main:Casks/anton-cu.rb` = `version "0.9.2"` sha256 `2d34f007…`
matching `SHA256SUMS`; records are in the `topic/re13-rt173-records` records PR. History preserved:
tag `v0.9.0` on `5eec573` ran `Release` run `52403917163` (`guard`/`build-sign` green, `publish`
failed on a `gh release view --jq -r` invocation bug, `round-trip` skipped; `v0.9.0` marked
pre-release; fix PR #44, squash `76b0823`); `0.9.1` bump PR #45 (squash `ed7fcd0`), tag `v0.9.1`
ran `Release` run `52412061483` (`publish` failed at cask PR creation until the repo setting
`can_approve_pull_request_reviews: true` was enabled with default workflow permissions left at
read; attempt 2 `publish` green, cask PR #46 closed and branch deleted; `round-trip` then failed on
`gh release download` without `--repo` after `cd`; `v0.9.1` marked pre-release; fix PR #47, squash
`3d5a6ba`). Local verification of the v0.9.2 assets passed (`minisign`, `shasum`, `spctl` on
DMG/PKG, `pkgutil` notarization trusted, mounted-DMG binary `--version` = `0.9.2`). The owner
Homebrew/install smoke is NOT yet run — pending owner acceptance (the owner installs and tests
0.9.2 next; pkg/cask install needs admin). `RE12` `RT161`/`RT162` remain PENDING owner-run at that revision (superseded 2026-12-31: `PR-16`/
`RT161` closed as superseded by the zero-FDA Safari setup design; `RT162` remains the one open
owner-run Safari Settings checkbox verification); `RE13` `RT174`–`RT176` (1.0.0) remain PENDING on
the owner's tag go-ahead. The 2026-12-27 and 2026-12-28 notes above are the historical record.

Dated supersession note (2026-12-31): the zero-FDA Safari setup revision (uncommitted working tree on
`topic/permission-guide`, owner-approved mockups; not merged, not released) removes Full Disk Access
from the product — no FDA probe/`needs_fda`/`full_disk_access`/`webdriver.rs`/`mcp.safari.enable`/
`webdriver_plist_denied`/`safari_restart_required`; frozen admin ops **16 (11 + 5)**; `mcp.safari.check`
is FDA-free (explicit free port, `GET /status`, `POST /session`, never reads the plist); Safari
automation is user-enabled in Safari Settings with the Dashboard `safari-setup-dialog`, optional
copy-only `/usr/bin/safaridriver --enable`, and the local Restart Safari dialog; registry **137
controls / 319 copy keys** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12). `PR-16`/
`RT161` are closed as superseded; `RT162` remains the one open owner-run Safari Settings checkbox
verification; earlier UI review findings (guide docking side, duplicate dialogs, Accessibility copy,
27.4 Settings pane naming) remain open. Verification: workspace tests pass; ShellKit 359 tests / 57
suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy
keys OK; `measure-mockups --check` 22 measurements match. This note supersedes FDA/`needs_fda`/
`mcp.safari.enable`/`webdriver_plist_denied`/`PR-16`/`RT161`/130-control/318-key wording in the
prompts below; implement no FDA probe, plist write, or `mcp.safari.enable`.

Dated supersession note (2027-01-01): the `topic/permission-guide` working tree adds the Anton
identity, the four permission-guide review closures, own-code UI capture and CLI/MCP parity (still
uncommitted; not merged, not released). Registry **9 screens, 136 controls** (01=35, 02=9, 03=17,
04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) — superseding the
137 controls / 319 copy keys above; `choose-menu-bar-icon` and five copy keys are removed,
`menu_bar_icon` stays server-side and is ignored by the shell, and screens 08/09 render no Proposal
block (`origin: proposal` provenance kept). Geometry: 02 560×683, 03 430×367 floating, 04/05
560×736 overflowing (25 / 243 px), 08 560×639, 09 560×676 — only routes 01 (84 hidden px), 04 and
05 overflow. Permission guide: one floating guide panel beside System Settings (16 pt left/right,
clamped inside `visibleFrame`, never below), probe-first, macOS 27.4 panes **System & App
Protection Override** / **Screen & System Audio Recording**; the four earlier UI review findings
are closed; Full Disk Access stays removed. UI capture is own-code (`WindowCapture.swift`; no
`/usr/sbin/screencapture`) via `scripts/capture-app.sh` and `scripts/visual-conformance.sh`
(14 PASS / 6 REVIEW, overall PASS). CLI: per-tool kebab-case subcommands (24 release / 25 with
`--features cu-service/debug-tap`), `session`, `--deadline-ms`, `--attachment-dir`, `--json`;
MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables. Verification: Swift
60 app / 397 ShellKit tests pass; Swift coverage last verified at 94.56% line before the final
capture edits and Rust tests/coverage before the final naming edits (final gate runs pending);
mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK;
`measure-mockups --check` 22 measurements match; `fixtures-verify.sh` OK (58 fixtures). Open:
`RT162` (owner-run Safari Settings checkbox verification), `RT174`–`RT176` (1.0.0, owner tag
go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

Dated supersession note (2027-01-01, RE13 closeout): **`RE12` and `RE13` are DONE; the register is
exhausted; `v1.0.0` is released.** PR #56 (permission guide, Anton identity, own-code UI capture,
CLI/MCP parity, zero-FDA Safari; 9 screens / 136 controls / 312 copy keys) is squash `d04a299`
(PR-head CI run `53161907436` green); PR #57 `chore(release): bump version to 1.0.0` is squash
`e107aa3` (PR CI run `53164319860` green; `RT174` DONE); `main` CI run `53166668150` on `e107aa3`
is fully green including `TCC integration` and `Gate success` (the `d04a299` push run `53164147546`
TCC lane failure was a sleeping display, `no display`, harness grant intact — no pipeline change).
Annotated tag `v1.0.0` on `e107aa3` ran `Release` run **`53168611630`** all-green (`Release
guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success`) with a
non-prerelease release carrying four assets (`anton-cu-1.0.0-arm64.dmg` sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`, `anton-cu-1.0.0-arm64.pkg`
sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`, `SHA256SUMS`,
`SHA256SUMS.minisig`); cask PR #58 (`chore/cask-1.0.0`) squash-merged `d15837d` with
`Casks/anton-cu.rb` at `version "1.0.0"` + the PKG sha256; post-release local smoke passed
(`minisign`, `shasum`, `spctl` DMG/PKG, `pkgutil`, mounted app 1.0.0). `RT176` closeout is the PR
on `topic/re13-rt176-1-0-0-records`. Residual owner-run, kept open: the clean-host Homebrew install
smoke of 1.0.0 (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on
macOS 27.4). Topic branches are pruned. The 2027-01-01 note above and the earlier `IN PROGRESS` /
`PENDING` wording are the historical record.
