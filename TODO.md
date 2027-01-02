# TODO — Anton-CU

## Delivery
- Released (2027-01-02): **`v1.0.4`** — the current release. PR #70 (`fix(mcp): return the MCP
  CallToolResult envelope from tools/call`, squash `c329e4e`); bump PR #71 (squash `da9f693`); tag
  `v1.0.4` → Release run `53240960169` fully green (four assets); cask PR #72 squash `2487d4f`. Local
  install stopped the 1.0.3 service, the Kimi-spawned `anton-cu mcp` processes and a legacy `KimiCU`
  process, installed 1.0.4 and restarted the service; raw stdio and the Kimi Code
  `mcp__anton-cu__list_apps` / `list_windows` calls returned real output. Remaining owner-run items:
  clean-host Homebrew install smoke and `RT162`.
- Release prep (2027-01-02): **`v1.0.4`** — fixes the MCP `tools/call` result envelope. Kimi Code
  loaded the 24 tools after the MCP config change but rendered `Tool output is empty.` because
  `anton-cu mcp` returned the bare tool payload; PR #70 (`fix(mcp): return the MCP CallToolResult
  envelope from tools/call`, squash `c329e4e`) wraps every `tools/call` payload as
  `{"content":[{"type":"text","text":<payload JSON>}],"isError":<ok == false>}`, updates the
  result/server/recording/client/functional/integration tests, the MCP docs, and restores the
  v1.0.1–v1.0.3 release records closed with PR #69. Version bump `1.0.3` → `1.0.4` on
  `topic/re13-version-1-0-4`; next tag `v1.0.4`, cask merge, local install verification, the live
  Kimi Code MCP call, and the v1.0.4 release record.
- Released (2027-01-02): **`v1.0.3`** — the current release. PR #66 (`fix(pkg): stop running
  Anton-CU and legacy KimiCU processes on install`, squash `e4edd14`); bump PR #67 (squash
  `500cc76`); tag `v1.0.3` → Release run `53225394621` fully green (four assets); cask PR #68 squash
  `dbde88e`. Local install of the published PKG stopped a running 1.0.1 service and a legacy
  `KimiCU` `kimi-cu mcp` process, installed 1.0.3, linked `/usr/local/bin/anton-cu` and restarted
  the service; the Kimi Code MCP config now declares `anton-cu` instead of the removed `kimi-cu`
  plugin. Remaining owner-run items: clean-host Homebrew install smoke and `RT162`.
- Release prep (2027-01-01): **`v1.0.3`** — fixes the "old install still running" defect found on
  the `v1.0.2` local install (legacy `KimiCU` 0.7.10 `kimi-cu mcp` processes survived the upgrade).
  PR #66 (`fix(pkg): stop running Anton-CU and legacy KimiCU processes on install`, squash
  `e4edd14`) adds the component `preinstall` (stops running Anton-CU/legacy KimiCU processes:
  SIGTERM, 5 s wait, SIGKILL, ancestor-safe), repeats the stop and adds the service kickstart in
  `postinstall`, and enforces both via `assert_pkg_stop_running`, `assert_pkg_cli_link`,
  `verify-release-artifacts.sh pkg` and `release-negative.sh` case (h); the same PR de-flaked the
  ShellKit socket timeouts. Version bump `1.0.2` → `1.0.3` on `topic/re13-version-1-0-3`; next tag
  `v1.0.3`, cask merge, local install verification, the Kimi Code MCP config move to `anton-cu`,
  and the release records.
- Release prep (2027-01-01, history): **`v1.0.2`** — fixes the v1.0.1 packaging defect. `v1.0.1` shipped
  (PR #55 `c0e310c`, PR #60 `bf21daf`, bump PR #61 `696acbc`, Release run `53199333640`, cask PR
  #62 `4b0b76f`) but its PKG postinstall sat at product-level `Scripts/` and never ran under
  `installer -pkg`. PR #63 (`fix(pkg): embed the CLI postinstall script in the component
  package`, squash `4a5a3fc`) moves the script into the component (`pkgbuild --scripts` +
  `packaging/pkg-distribution.xml` + `productbuild --distribution`), updates
  `assert_pkg_cli_link` / `verify-release-artifacts.sh pkg` / `release-negative.sh` case (h), and
  fixes the NSApplication init in `AppVerificationTests`. Local prototype install confirmed
  `/usr/local/bin/anton-cu` is created. Version bump `1.0.1` → `1.0.2` on
  `topic/re13-version-1-0-2`; next tag `v1.0.2`, cask merge, local install verification and the
  release records.
- Release prep (2027-01-01, history; v1.0.1 shipped with the product-level postinstall defect
  fixed in v1.0.2): **`v1.0.1`** — PR #55 (`fix(release): sign nested Mach-Os with the app
  bundle identifier`) merged `c0e310c`; PR #60 (`feat(pkg): link the bundled CLI as
  /usr/local/bin/anton-cu`) merged `bf21daf` (PKG `packaging/pkg-scripts/postinstall` symlink,
  enforced by `assert_pkg_cli_link`, `verify-release-artifacts.sh pkg` and `release-negative.sh`
  case (h)). Version bump `1.0.0` → `1.0.1` on `topic/re13-version-1-0-1`; next tag `v1.0.1`, then
  cask merge, local install verification and the release records.
- Released (2027-01-01): **`v1.0.0`** — PR #56 (permission guide, Anton identity, own-code capture,
  CLI/MCP parity, zero-FDA Safari automation; 9 screens / 136 controls / 312 copy keys; own-code
  `WindowCapture.swift` with no `screencapture`; live visual conformance 14 PASS / 6 REVIEW overall
  PASS; CLI 24 release / 25 feature-on tool subcommands plus `session`; MCP additive `attachments`;
  `get_app_state` screenshot dimensions) merged to `main` via squash `d04a299`, PR-head CI run
  `53161907436` green including `Gate success`; PR #57 bumped `0.9.3` → `1.0.0` (squash `e107aa3`;
  PR CI run `53164319860` green; `RT174` DONE); post-merge `main` CI run `53166668150` on `e107aa3`
  fully green — `Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC
  integration`, `Gate success` (the earlier push run `53164147546` on `d04a299` failed `TCC
  integration` at `capture-conformance.sh` only because the display was asleep, `no display`; a
  signed local run with `caffeinate -u` returned `status: ok`, display 2048×857; the `e107aa3` lane
  passed with the display awake; no pipeline change). Tag `v1.0.0` (annotated, on `e107aa3`, pushed
  2027-01-01) ran `Release` run `53168611630` fully green (`Release guard` → `Build and sign` →
  `Publish release` → `Round-trip verify` → `Release success`; `RT175` DONE); release `v1.0.0` is
  non-prerelease with exactly four assets — `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
  `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
  (2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
  `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B). Cask PR #58 (`chore/cask-1.0.0`; CI run
  `53170216242` `action_required` → approved → green) squash-merged as `d15837d`; `Casks/anton-cu.rb`
  reads `version "1.0.0"` with sha256 `7d1d46e0…` matching the `.pkg`. Post-release smoke (local,
  2027-01-01): all four assets downloaded; `shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm
  SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` verified; DMG `spctl --assess --type
  open` accepted (Notarized Developer ID, Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)); PKG
  `pkgutil --check-signature` notarization trusted (Developer ID Installer: MARK BUCKAWAY
  (XYXZZT45G4), expires 2027-12-22) and `spctl --assess --type install` accepted; mounted DMG app
  `CFBundleShortVersionString` `1.0.0`, `anton-cu --version` `1.0.0`, `codesign` flags
  `0x10000(runtime)`. Recorded verification at the merged revision: Rust 4,908 default / 4,955
  feature-on tests, 92.11% lines / 90.66% branches; Swift 60 app / 399 ShellKit tests, Swift
  coverage gate ≥90%; fixtures 58; Gate L1 312=312. **RE12/RE13 DONE; `RT174`–`RT176` DONE; the epic
  register is exhausted.** `RT176` closeout is the records PR on `topic/re13-rt176-1-0-0-records`
  (PR number not yet assigned). Residual owner-run items (not done): the clean-host Homebrew install
  smoke of `1.0.0` (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification
  on macOS 27.4).
- Release (2027-01-01): PR #56 (permission guide, Anton identity, own-code capture, CLI/MCP parity,
  zero-FDA Safari automation) merged to `main` via squash `d04a299`; PR-head CI run `53161907436`
  green (`Gate success`). `topic/re13-rt174-version-1-0-0` is the `0.9.3` → `1.0.0` version-bump
  PR (`RT174`). Next: the v1.0.0 tag and Release run (`RT175`), then the `RT176` closeout. The
  branch-state entries below describe the pre-merge working tree and are history. Superseded
  2027-01-01: the bump merged as PR #57 (squash `e107aa3`), tag `v1.0.0` ran `Release` run
  `53168611630` fully green, cask PR #58 squash `d15837d`, and `RT174`–`RT176` are DONE — see the
  `Released (2027-01-01)` entry above.
- Current work (2027-01-01): **permission guide, Anton identity, CLI/MCP parity and own-code capture
  on branch `topic/permission-guide`** (branch tip `f9f400d` plus uncommitted working tree; Phases
  0–5 complete; **not merged and not released**). The UI registry is **9 screens, 136 controls**
  (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=10, 09=12) and **312 copy keys** (English
  only), superseding the 137/319 zero-FDA snapshot below; screen 08 and 09 render no visible
  Proposal tag or policy line (`origin: proposal` metadata stays in the registry); the menu-bar
  icon chooser `choose-menu-bar-icon` and its five copy keys are removed (the `menu_bar_icon` wire
  field is retained and ignored by the shell); the Anton mark is used on the app icon, panel logo,
  status item, guide row and drag source. Permission guide: one floating guide docked left or
  right of System Settings within the screen `visibleFrame` (16 pt gap, top-aligned, never below;
  centered fallback), 27.4 pane titles **System & App Protection Override** and **Screen & System
  Audio Recording**, probe-first short-circuit when both permissions are granted, user-started
  Accessibility → Screen Recording transition, first-run card only. Full Disk Access is removed
  (no FDA probe/`needs_fda`/`full_disk_access`; `mcp.safari.check` FDA-free; Safari automation
  user-enabled in Safari Settings; copy-only `/usr/bin/safaridriver --enable` guidance; the app
  never opens Terminal, never runs `--enable`, no `sudo`). UI review findings closed on this branch:
  guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane naming. Own-code
  capture: `WindowCapture.swift` (CALayer render with `cacheDisplay` fallback; no
  `/usr/sbin/screencapture`, no subprocess), verification hooks (`ANTON_CU_UI_PREVIEW`,
  `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`,
  `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark`, `ANTON_CU_CAPTURE_WINDOW`);
  the `ANTON_CU_UI_GUIDE=1` hook uses the verification-only `showPermissionGuideForVerification`
  path (no probe, no Settings pane). Scripts: `scripts/capture-app.sh` captures every route/theme
  into `build/ui-captures/` (`<slug>-<theme>.png`, `03-card-<theme>.png`, `03-guide-<theme>.png`);
  `scripts/visual-conformance.sh` runs capture-app then `scripts/compare-ui-captures.swift` →
  `build/ui-captures/report.md`; latest live comparison **14 PASS (deltas 11.1–19.9), 6 REVIEW,
  overall PASS**. Service-backed guide data needs a Developer ID-signed app (service app-identity
  peer gate); unsigned local builds still capture non-service panels. Route geometry
  (`Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04
  560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08
  560×639, 09 560×676; only 01, 04 and 05 overflow. Fixture `ui/panel-navigation.json` updated;
  manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`;
  `scripts/fixtures-verify.sh` OK (58 fixtures); `gen-ui-registry --check` 9 screens / 136 controls
  and copy keys OK; `measure-mockups --check` 22 measurements match; `compare-ui-captures.swift
  --self-test` PASS; mockup Vitest 32 tests pass. CLI: per-tool kebab-case subcommands mirroring
  the MCP tool names (24 in release: 20 invoke + 4 recording; 25 with
  `--features cu-service/debug-tap`), plus `session`, `service`, `mcp`, `update`; global
  `--deadline-ms` (default 180000), `--attachment-dir`, `--json`; recording consent via TTY prompt
  or `--consent`; `get_app_state` reports `screenshot: W×H px`; MCP tool results carry additive
  `attachments` (including `data_base64`) when UDS returns attachments; `scripts/uds-probe.sh`
  defaults fixed to `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`;
  no `KIMI_CU_*` environment variables (only `ANTON_CU_*`), update staging prefix
  `anton-cu-upgrade-`, `debug_tap` prefix `/tmp/anton-cu-pidtap-`. Recorded branch verification:
  Rust workspace tests pass (default and feature-on); Swift 60 app / 397 ShellKit tests pass.
  Open: `RT162` (owner-run Safari Settings checkbox verification on 27.4); Swift view/glue
  coverage baselines; branch not merged/released; `RT174`–`RT176` (`1.0.0`) pending owner tag
  go-ahead. Superseded 2027-01-01: the branch merged to `main` via PR #56 (squash `d04a299`) and
  shipped in `v1.0.0`; `RT174`–`RT176` are DONE (see the `Released (2027-01-01)` entry above).
- Prior (2026-12-31): **zero-FDA Safari setup revision on branch `topic/permission-guide`**
  (uncommitted working tree on top of `8d486e8`; owner-approved mockups; **not merged and not
  released**). Full Disk Access is removed from the product: no FDA probe, no `needs_fda`, no
  `full_disk_access` field in `status.get.permissions` / `permissions.guide` / `permissions.ensure`
  (payload `{state, accessibility, screen_recording, input_monitoring:"not_required"}`; ensure reply
  `{ok, accessibility, screen_recording, input_monitoring}`); `crates/cu-macos/src/webdriver.rs`
  (plist read/backup/write) deleted; `mcp.safari.enable` removed — frozen admin ops **16 = 11 + 5**
  (Safari ops `mcp.safari.get`/`set`/`check`); error codes `webdriver_plist_denied` and
  `safari_restart_required` removed. `mcp.safari.check` is FDA-free: explicit free loopback port,
  `GET /status`, `POST /session`; startup stderr not-configured/`--enable`/authentication or the
  `Allow remote automation` gate → `disabled`; session id → `enabled`; timeout/other → `unknown`;
  never reads `~/Library/WebDriver/com.apple.Safari.plist` or Safari's container preferences.
  Safari automation is user-enabled in Safari Settings ▸ Advanced ▸ Show features for web
  developers, then Developer ▸ Allow remote automation and external agents, quit Safari fully
  (⌘Q) and reopen; optional fallback is the copy-only `/usr/bin/safaridriver --enable` pasted by
  the user into Terminal (Anton-CU never opens Terminal, never runs `--enable`, never uses `sudo`,
  never asks for or stores credentials). Dashboard: `safari-setup-dialog` via `open-safari-setup`
  / toggle with `safari-automation-steps`, `open-safari-settings`, `safari-driver-optional`,
  `copy-safaridriver-enable`, `close-safari-setup`, `safari-setup-done` → Restart Safari dialog;
  Browser bridge Safari card adds `open-safari-settings`, `safari-driver-optional`,
  `copy-safaridriver-enable`, 5 steps; screens 02/03/09 have no FDA row/control/note
  (`computer-apps.note.safari-automation` replaces the FDA note, `onboarding.note.permissions`
  drops FDA, `panel.restart-safari-dialog.body` updated). `scripts/enable-safari-mcp.sh` rewritten
  no-FDA (explicit-port probe; interactive `enable` can run `/usr/bin/safaridriver --enable`; no
  plist read/write). `RD-16` and `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place.
  Registry: **9 screens, 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11,
  09=12), **319 copy keys**; measurements 02 560×683, 03 card 430×293 / guide 430×366, 04 scroll
  701, 09 560×695 fits. Tests: workspace tests pass; ShellKit **359 tests / 57 suites**; app **35
  tests**; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 9 screens / 137 controls +
  copy keys OK; `measure-mockups --check` 22 measurements match. `PR-16`/`RT161` superseded/closed;
  `RT162` (owner-run Safari Settings checkbox verification on 27.4) remains open; earlier UI
  review findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane
  naming) remain open — not part of this change. Superseded 2027-01-01: those four findings are
  closed on this branch; registry is 9 screens / 136 controls / 312 copy keys (see the current
  work entry above).
- Prior (2026-12-31): **permission guide implemented on branch `topic/permission-guide`**
  (Phases 0–4 committed; Phase 5 docs reconciliation; **not merged and not released**). Oracle-style
  guidance-only flow: modern System Settings deep links per `docs/spikes/28-settings-deep-links-macos-27-4.md`
  (`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
  for Accessibility below 27.3 and the System & App Protection Override pane on 27.3+;
  `…PrivacySecurity.extension?Privacy_ScreenCapture` for Screen Recording; legacy only as fallback;
  `privacy_and_security_root` only as fallback), `override_pane_verified: true` with pane
  `system_app_protection_override` on 27.3+; non-activating floating guide panel with Settings
  window tracking (`SettingsWindowTracker`: owner PID/bundle id `com.apple.systempreferences` and
  `kCGWindowBounds` only, never `kCGWindowName`), live 0.5 s immediate probe
  (`permissions.ensure{needs_ax:false, needs_screen:false}` — the `needs_fda:true` probe shape was
  removed later that day by the zero-FDA revision), draggable app row
  below 27.3 / `+ → Choose App` guidance on 27.3+, and Finish & apply relaunch; the first-run
  launch shows the onboarding card only and never opens System Settings; no TCC prompt API,
  programmatic grant, `TCC.db`, `sudo`, private API or Bypass System Protections. Runbook rules 3
  and 4 and G-4 carry the explicit guide-transition amendment (user-started, visible guide may
  open the next required pane Accessibility → Screen Recording; never at launch / card-only /
  hidden). Counts at that revision: 130 controls (route 03 = 18), `CopyKeys` 318 (superseded by
  the zero-FDA revision: 137 / 319). Tests at that revision: Rust 4,916
  pass; ShellKit 355; app 35; `gen-ui-registry --check` 130 controls; `fixtures-verify` 58;
  mockup captures 9×2. Known pre-existing Swift coverage baselines remain for Presenter/App/
  PanelHostController view-and-glue files (no new exclusions claimed).
- Current work (2026-12-30, v0.9.3 released): **`topic/ui-mockup-rebuild`** merged via PR #51
  (squash `21f9e75`): design-system tokens/assets/components, `NSStatusItem` + `NSPanel` host,
  floating onboarding and preview surfaces, nine rebuilt screens, the listed functional fixes,
  design-system tests, `scripts/visual-conformance.sh` and the app icon. The `0.9.3` version bump
  merged via PR #52 (squash `ff79291`); tag `v0.9.3` ran Release run `52894564334` fully green and
  published the four assets; cask PR #53 (`chore/cask-0.9.3`) squash-merged `eb365a6`; 0.9.3
  installed locally via the `mbuckaway/anton-cu` Homebrew tap.
- Release work (2026-12-29): **RE13 — 0.9.0 → 1.0.0 releases is IN PROGRESS**.
  `RT172`/`RT173` are DONE via fix-forward to `v0.9.2`: PR #42 (squash `fe22af9`; `RT160`,
  `RT164`–`RT171`) merged to `main`; PR #43 (squash `5eec573`) bumped the workspace to `0.9.0`;
  tag `v0.9.0` on `5eec573` triggered `Release` run `52403917163`: `guard` and `build-sign` green,
  the four assets uploaded, then `publish` failed on the asset-set assertion's
  `gh release view ... --jq -r` invocation (`round-trip` skipped); `v0.9.0` marked pre-release per
  `CI-AND-RELEASE.md` §10; pipeline fix PR #44 (squash `76b0823`). PR #45 (squash `ed7fcd0`)
  bumped to `0.9.1`; tag `v0.9.1` triggered `Release` run `52412061483`: `guard`/`build-sign`
  green, `publish` failed at cask PR creation (`GitHub Actions is not permitted to create or
  approve pull requests`) until repo setting `can_approve_pull_request_reviews: true` was enabled
  (default workflow permissions stay read); attempt 2 `publish` green (cask PR #46, closed as
  superseded) then `round-trip` failed on a missing `--repo` in `gh release download`; `v0.9.1`
  marked pre-release; pipeline fix PR #47 (squash `3d5a6ba`). PR #48 (squash `151e749`) bumped
  `0.9.2`; `main` CI run `52418503537` green (`Gate` + `tcc-integration`); tag `v0.9.2` on
  `151e749` triggered `Release` run `52420555404` fully green (`guard` → `build-sign` → `publish`
  → `round-trip` → `Release success`); release `v0.9.2` is non-prerelease with exactly four assets
  (`anton-cu-0.9.2-arm64.dmg`, `anton-cu-0.9.2-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`);
  cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`; bot-PR CI run `52421926405` approved, `Gate
  success` green) squash-merged as `e683af1`, `Casks/anton-cu.rb` at `0.9.2`; post-merge `main` CI
  run `52424170106` on `e683af1` green (`Gate success` + `TCC integration`). Local verification
  passed (`minisign -Vm` verified; `shasum` both OK; `spctl`/`pkgutil` notarization trusted;
  mounted DMG app/binary `0.9.2`, hardened runtime). **Next: owner installs and tests `0.9.2`**
  (cask/PKG install needs admin); `RT161`/`RT162` on hold until the owner has installed and
  verified the app; `RT174`–`RT176` (`1.0.0`) PENDING owner tag go-ahead. Superseded 2026-12-31:
  the zero-FDA Safari setup revision closes/supersedes `PR-16`/`RT161`; `RT162` remains the one open
  owner-run Safari Settings checkbox verification; registry 137 controls / 319 keys / 16 admin ops.
- Prior (2026-12-28): **RE12 Conformance closure is IN PROGRESS** — the `tcc-integration`
  lane is live on the self-hosted `anton-tcc-arm64` runner `markmacmini-2` (registered and online
  since 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; v2.339.1 at
  `~/actions-runner`; user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) and
  green on `main`. Landed: PR #36 (squash `86cb91e`; `RT149`), PR #37 (squash `90be0fc`; `RT148`
  plan registration, RD-41 CI trim, `RT150`–`RT154` gap closures), PR #38 (squash `9c2bc79`;
  `RT156`–`RT159` golden-host live conformance proofs), PR #39 (squash `edfed53`; `RT155`
  `tcc-integration` lane on `anton-tcc-arm64`), PR #40 (squash `142493e`;
  `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` deflaked, `FakeRuntimeServer`
  `adminReplyGate` timing race), and PR #41 (squash `6ae4d01`; `RT163` runner registration + first
  green lane run). This closeout branch `topic/re12-rt160-rt171-closeout` (`PR #42`)
  lands `RT160` and `RT164`–`RT171` DONE; `RT161`/`RT162` remain PENDING owner-run (superseded
  2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design; `RT162`
  remains open owner-run).
  Pre-merge validation: `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` green
  including the lane. Green `main` lane runs: CI run `52227710399` (push, head `edfed53`) and run
  `52232432635` (push, head `6ae4d01`) — `lint`, `test`, `swift`, `ui-registry`, `Gate success` and
  TCC integration all success (steps T0–T7); the failed run `52055812800` on `240b4ab` is superseded
  by green runs `52124309141` (`86cb91e`) and `52168596690` (`90be0fc`). `O-13` and `OPEN-7` are
  RESOLVED/CLOSED. `ci.yml` jobs remain `lint`, `test`, `swift`, `ui-registry`, `gate`, plus the
  non-gate `tcc-integration` lane on push/`workflow_dispatch`. Verification on this branch: 4,914
  Rust tests default / 4,961 feature-on, coverage 92.12% lines / 90.70% branches, Swift 34 app /
  256 ShellKit tests, 58 manifest fixtures + 8 `fixtures/conformance/` vectors. `RT167` MIT
  `LICENSE` (`Cargo.toml` `license = "MIT"`, MIT SPDX headers on 400 files), `RT168` Homebrew docs
  fixed (explicit-URL tap only), `RT170` conformance vectors + `conformance_vectors_round_trip`.
  RE12 is IN PROGRESS (remaining `RT161`/`RT162` PENDING owner-run — superseded 2026-12-31:
  `RT161` closed as superseded, `RT162` remains open owner-run); RE13 0.9.0 → 1.0.0 releases is
  PENDING (`docs/PROJECTPLAN.md` §7.4).
- Prior (2026-12-27): **RE12 Conformance closure is IN PROGRESS** — `RT149` (ShellKit
  fake-server fd-reuse race and HUD timer flake) is DONE, merged via PR #36 (squash `86cb91e`,
  2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted); post-merge `main` CI run
  `52124309141` green. `RT148` (plan registration) is on `topic/re12-plan-registration` (PR #37
  open), with the 2026-12-27 CI trim (RD-41) riding in the same PR: the `cargo doc` step is removed
  from `lint` and the optional `core-linux` job is removed, so `ci.yml` jobs are `lint`, `test`,
  `swift`, `ui-registry`, `gate` only (no docs/rustdoc step, no `core-linux` job) and the required
  check remains exactly `Gate success`. Host readiness probe passed: `capture-conformance`
  `status: ok`; `input-conformance` `overall: ok`, `accessibility` + `screen_recording` true;
  signing keychain unlocked. RE12 is IN PROGRESS (`RT150`–`RT171` pending) — superseded 2026-12-28:
  PR #37 merged as `90be0fc`; `RT148`–`RT159` and `RT163` are DONE (see the 2026-12-28 current-work
  entry above); RE13 0.9.0 → 1.0.0 releases is PENDING (`docs/PROJECTPLAN.md` §7.4).
- Branch: `main` (RE11 — UI contract conformance merged via PR #35, squash `240b4ab`, 2026-12-26; branch
  `topic/re11-ui-contract-conformance` deleted; RE10 — Parity closure and 1.0 hardening merged via
  PR #33, squash `e6e56aa`,
  merged 2026-12-24; branch `topic/re10-parity-hardening` deleted; RE9 — Distribution & update
  merged via PR #31, squash `68391f9`, branch `topic/re9-distribution-update` deleted; RE8 —
  Record/replay merged via PR #29, squash `b6ffa50`,
  branch `topic/re8-record-replay` deleted; RE7 — Lifecycle & install merged via PR #27, squash
  `3cb17a8`; RE6 merged via PR #25, squash `9649e73`; RE5 merged via PR #24, squash `30b2c6d`;
  RE4 merged via PR #21; RE3 merged via PR #18, squash `1be4b58`; RE2 merged via PR #15; RE1/RE2
  remediation merged via PR #17; RE1 merged via PR #14; branches deleted). Working branch: `main` —
  **RE11 — UI contract conformance is DONE** (merged via PR #35, squash `240b4ab`, 2026-12-26;
  PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; post-merge `main`
  run `52055812800` red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by `RT149`, PR #36
  squash `86cb91e`, green run `52124309141`); the epic register is exhausted (all RE1..RE11
  DONE); the next step is the separate 1.0 version-bump PR and the `v1.0.0` tag (superseded
  2026-12-27: RE12/RE13 registered; the release path is the v0.9.0 rehearsal release then v1.0.0 —
  see the 2026-12-28 current-work entry above).
- Prior (2026-12-27): **RE11 — UI contract conformance is DONE** (merged via PR #35, squash `240b4ab`,
  2026-12-26; PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance` deleted);
  the epic register is exhausted (all RE1..RE11
  DONE); the next step is the separate 1.0 version-bump PR and the `v1.0.0` tag. Prior: **RE10 —
  Parity closure and 1.0 hardening is DONE** (merged to `main` via PR #33
  ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33)), squash `e6e56aa`,
  merged 2026-12-24; branch `topic/re10-parity-hardening` deleted; PR head `41398ce` with PR-head CI
  run 51523835574 `Gate success` green). RT97–RT106 and appended RT134–RT147 (14 tasks) landed;
  RT99–RT103 audit reports `docs/spikes/19`–`23` are committed; RT105 rehearsal is PASS
  (`docs/spikes/24-rollback-rehearsal.md`); `PARITY.md` §Gate summary is 177 rows — 144 match · 33
  fixed · 0 mismatch · 0 unverified; 57 fixtures; verification: 4,769 Rust tests passed, 0 skipped
  (default) and 4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`); coverage
  92.11% lines (30357/32958) / 90.58% branches (4248/4690), only `src/main.rs` excluded; Swift 28
  app / 236 ShellKit tests; D-01…D-37; RD-1…RD-33. Post-merge `main` CI run
  [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and static
  checks`, `Swift shell`, `UI registry` green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
  (optional/informational job, never a merge gate).
  Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional `core-linux` job
  are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no
  docs/rustdoc step).
  Honest residuals: the tag-driven GitHub release round-trip is unexercised until the 1.0 tag;
  `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is planned/absent and release-blocking per
  `docs/CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: the lane landed in PR #39,
  squash `edfed53`, and is green on `main` in run `52227710399`; `O-13`/`OPEN-7` closed); the 1.0
  version bump remains its own PR (`docs/CI-AND-RELEASE.md` §4.4).
- Prior: RE9 — Distribution & update is DONE (merged to `main` via PR #31, squash `68391f9`;
  branch `topic/re9-distribution-update` deleted; 4,622 Rust tests, 92.20% lines / 90.75% branches,
  49 fixtures; Swift 23 app / 227 ShellKit; CI run `51187486466` green on `c21283c` including
  `Gate success`; `Update/**Total**` 7 match · 3 fixed · 0 mismatch · 0 unverified; RT124 rehearsal
  run 51185494085 green with publish/round-trip skipped; distribution GitHub-only); RE8 — Record/
  replay DONE (PR #29, squash `b6ffa50`; 4,276 Rust tests, 92.24% lines / 91.12% branches, 48
  fixtures; Swift 200 ShellKit / 22 app tests; `Rec/**Total**` 14 match · 4 fixed · 0 mismatch · 0
  unverified); RE7 DONE (PR #27, `3cb17a8`); RE6 DONE (PR #25, `9649e73`); RE5 DONE (PR #24,
  `30b2c6d`); RE4 DONE (PR #21); RE3 DONE (PR #18, `1be4b58`); RE2 DONE (PR #15); RE1 DONE (PR #14).
- Prior: `topic/epic-prompt-gaps` / PR https://github.com/mbuckaway/anton-cu/pull/13; PR
  https://github.com/mbuckaway/anton-cu/pull/11 (UI contract, diagrams).

## Done — RE9 distribution & update (PR #31 squash `68391f9`)
- [x] **RE9 is DONE** — merged to `main` via PR #31 (squash `68391f9`; branch
      `topic/re9-distribution-update` deleted). RT87–RT96 and appended RT122–RT133 landed: release
      assembly/signing/notarization (`scripts/release-macos.sh`, `--assemble-only`, `--verify-app`,
      `--sign`, `--bundle-version`, XcodeGen 2.49.1 archive path), `scripts/release-negative.sh`,
      release workflow hardening and `release-success` gating, update engine/helper/fence
      (`cu-core::update`, `cu-service::update`, `anton-cu update`), `settings.get`/`settings.set`,
      `update.check`/`update.prepare` (additive `staged:true`), route-08 three-press alignment and
      first-run registration, the recording/maintenance activity lease with additive
      `ANTON_CU_RECORDING_MAINTENANCE_FD`, `Casks/anton-cu.rb`, and README `## Install` (`R-108A`).
- [x] Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268)
      / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227
      ShellKit tests; CI run `51187486466` green on `c21283c` including `Gate success`.
- [x] RT124 release-rehearsal evidence recorded: run 51185494085 (`workflow_dispatch`, `publish:false`, `topic/re9-distribution-update`) — guard and build-sign green, publish/round-trip skipped, `Release success` green; tag-driven CI path not yet exercised (no tag cut).
- [x] RT131 closed `U-48` via `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `up04` is `match`.
- [x] `U-54` is closed by `up10_update_ui_states` (present and green in `cu-service::functional`);
      RT128's named Rec/MCP tests are verified green; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is release-blocking, not a merge
      gate (superseded 2026-12-28: the lane landed in PR #39, squash `edfed53`, and is green on
      `main` in run `52227710399`; `O-13`/`OPEN-7` closed); there is no docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`;
      `core-linux` optional/informational); distribution is GitHub-only. Superseded 2026-12-27
      (RD-41): the `cargo doc` step in `lint` and the optional `core-linux` job are removed;
      `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no docs/rustdoc step).

## Done — RE10 parity closure and 1.0 hardening (PR #33 squash `e6e56aa`)
- [x] **RE10 is DONE** — merged to `main` via PR #33
      ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33); squash-merged
      2026-12-24, squash commit `e6e56aa`; branch `topic/re10-parity-hardening` deleted). RT97–RT106
      and appended RT134–RT147 (14 tasks) landed.
- [x] Verification at merge: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0
      skipped (feature-on, `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) /
      90.58% branches (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests;
      57 fixtures; `docs/PARITY.md` §Gate summary 177 rows — 144 match · 33 fixed · 0 mismatch · 0
      unverified; D-01…D-37; RD-1…RD-33; RT105 rollback rehearsal PASS
      (`docs/spikes/24-rollback-rehearsal.md`). PR head `41398ce` with PR-head CI run 51523835574
      `Gate success` green.
- [x] Post-merge `main` CI run
      [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and
      static checks`, `Swift shell`, `UI registry` green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
      (optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
      `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`,
      `gate` only (no docs/rustdoc step).
- [x] Honest residuals: the tag-driven GitHub release round-trip is unexercised until the 1.0 tag;
      `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is planned/absent and release-blocking per
      `docs/CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: the lane landed in
      PR #39, squash `edfed53`, and is green on `main` in run `52227710399`; `O-13`/`OPEN-7`
      closed); the 1.0 version bump remains its own PR
      (`docs/CI-AND-RELEASE.md` §4.4). Next: RE11 — UI contract conformance
      (`topic/re11-ui-contract-conformance`, not started) — superseded 2026-12-26: **RE11 — UI
      contract conformance is DONE** (merged via PR #35, squash `240b4ab`, 2026-12-26; PR-head run
      `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; post-merge `main` run
      `52055812800` red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by `RT149`,
      PR #36 squash `86cb91e`, green run `52124309141`).
- [x] RT97 — `debug_tap` release-gated (RD-19/D-22); new cu-service
      `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool`; cu-macos `MacDebugTap`
      tests; `in18_debug_tap_availability` green at `crates/cu-core/tests/integration/in.rs:67`.
- [x] RT98 — blocking divergences resolved; D-26–D-29 minted (update matrix); B-1/B-5/B-8 recorded.
- [x] RT99 — UDS/result audit `docs/spikes/19-parity-audit-uds-result.md`; `U-12`/`U-13`/`U-14`/
      `U-16`/`U-18`/`U-19` closed to `match`.
- [x] RT100 — observation/screenshot audit `docs/spikes/20-parity-audit-observation-screenshot.md`;
      matrices 5–6 restated.
- [x] RT101 — input audit + five seams `docs/spikes/21-parity-audit-input.md` and
      `docs/spikes/26-input-seam-recovery.md`; RD-29…RD-33 / D-32…D-36; `U-31`/`U-33`/`U-51`/`U-52`/
      `U-53` closed as `fixed`.
- [x] RT102 — recording audit `docs/spikes/22-parity-audit-recording.md`; matrix 8 0 unverified.
- [x] RT103 — UI/update audit `docs/spikes/23-parity-audit-ui-update.md`; Swift 28 app / 236
      ShellKit; matrices 9–10 restated.
- [x] RT104 — 1.0 dependency sweep: `cargo deny`, `cargo machete`, `cargo hack`, 90/90 coverage,
      UI-registry drift, unsigned-override `strings`/`nm` = 0; pins in `CI-AND-RELEASE.md` §2.2.
- [x] RT105 — rollback rehearsal PASS `docs/spikes/24-rollback-rehearsal.md` (N 0.1.0 → N+1 0.1.1
      apply; rollback restores bundle/restarts agent/typed `update_apply_failed`; interrupted
      recording `interrupted`; uninstall/reinstall; side-by-side with KimiCU; cleanup; three defects
      fixed).
- [x] RT106 — cutover record in `STATUS.md` `## Cutover record (1.0)`; README/STATUS shipped state.
- [x] RT134 — launch-agent failure surfacing (`.notFound` fresh-install register; `.requiresApproval`/`.failed`; copy key).
- [x] RT135 — update-state + update-matrix closure (`up04`/`up10`/`up07`/`launchd`).
- [x] RT136 — fence single-lease mutual exclusion (RD-28/D-31).
- [x] RT137 — PARITY recording selectors/`consentSource`/`recorderBundleID` (D-30).
- [x] RT138 — protocol-compatibility G-14.
- [x] RT139 — release workflow hardening.
- [x] RT140 — release docs reconciliation.
- [x] RT141 — settings read path + admin comments + widened stale-identifier scan.
- [x] RT142 — README Install + mockups runbook (four assets, checksum files, Xcode pin).
- [x] RT143 — golden-host drift RD-27 (`docs/spikes/25-golden-host-drift.md`) + RD-28; RE9 exit boxes.
- [x] RT144 — PARITY `up10` rationale + D-26–D-29 disposition.
- [x] RT145 — carry-over sweep (paired PROJECTPLAN/sheet/prompt; 110 count; jq alignment; OPEN
      dispositions; STATUS/TODO shipped state).
- [x] RT146 — four match-row limitation closures (`list_apps`, `ERROR_ENCODE`,
      `ShareableContentCache`, `BoundedScreenshot`).
- [x] RT147 — release shell-script hardening (Developer ID type asserts; `--verify-app` plist reads).

## RE12 conformance closure — lane and runner (2026-12-28)
- [x] `RT155` — `tcc-integration` lane on `anton-tcc-arm64` landed via PR #39 (squash `edfed53`);
      non-gate lane on push/`workflow_dispatch`, `Gate success` unchanged.
- [x] Runner registration — self-hosted runner `markmacmini-2` online since 2026-12-27 (labels
      `self-hosted, macOS, ARM64, anton-tcc-arm64`; v2.339.1 at `~/actions-runner`; user
      LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`).
- [x] `RT163` — runner registration + first green lane run: pre-merge `workflow_dispatch` run
      `52222684623` on branch head `c9bb2b9` green including the lane; first green lane run on
      `main` is CI run `52227710399` (push, head `edfed53`): `lint`, `test`, `swift`, `ui-registry`,
      `Gate success` and TCC integration all success (steps T0–T7). Closeout in `PR #41`
      (`topic/re12-rt163-closeout`).
- [x] `O-13`/`OPEN-7` — RESOLVED/CLOSED (lane live on `anton-tcc-arm64`, green on `main` run
      `52227710399`).
- [x] `RT148` plan registration, RD-41 CI trim, `RT150`–`RT154` gap closures — PR #37 (squash
      `90be0fc`); `RT156`–`RT159` golden-host live conformance proofs — PR #38 (squash `9c2bc79`);
      `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` deflaked — PR #40 (squash
      `142493e`, `FakeRuntimeServer` `adminReplyGate` timing race); `RT163` closeout — PR #41
      (squash `6ae4d01`, branch `topic/re12-rt163-closeout`; green runs `52227710399` on `edfed53`
      and `52232432635` on `6ae4d01`); the failed run `52055812800` on `240b4ab` is superseded by
      green runs `52124309141` (`86cb91e`) and `52168596690` (`90be0fc`).
- [x] `RT160` — golden-host RT06 closed by disposition (`docs/spikes/15-golden-host.md` §RT160
      resolution / closeout; host macOS 27.4 build 26D5036l arm64, native 3440x1440 display,
      synthetic targets provisioned per run; `docs/spikes/00-README.md` row 15 updated).
- [x] `RT164` — Quit control (121 controls at that revision; 01 dashboard 27; `CopyKeys` 313 then;
      superseded 2026-12-31: 130 controls / `CopyKeys` 318 at the permission-guide revision, then
      **137 controls / `CopyKeys` 319** at the zero-FDA Safari setup revision on `topic/permission-guide`;
      control `quit`, a11y `anton-cu.panel-dashboard.quit`, role button,
      action `host:quit`, copyKey `panel.quit`, VoiceOver label `Quit Anton-CU`).
- [x] `RT165` — HUD origin persisted in `UserDefaults` (`recordingHud.origin.x` /
      `recordingHud.origin.y`), restored clamped.
- [x] `RT166` — `RE6-O4` fallback (a) closed; `preview frame shape` mislabels corrected.
- [x] `RT167` — MIT `LICENSE`, `Cargo.toml` `license = "MIT"`, MIT SPDX headers (400 files).
- [x] `RT168` — Homebrew docs fixed (explicit-URL tap only; the shorthand needs a
      `homebrew-anton-cu` repo that does not exist).
- [x] `RT169` — docs truth sweep (this closeout PR) plus comment-only code-comment corrections.
- [x] `RT170` — eight derived vectors in `fixtures/conformance/` + `conformance_vectors_round_trip`
      (`crates/cu-core/tests/functional/conformance.rs`; `cu-core` functional count 24), cited from
      `docs/runbooks/protocol-compatibility.md`.
- [x] `RT171` — `.gitignore` defense-in-depth patterns (`*.p12`, `*.p8`, `*.pem`, `.env`, `.env.*`)
      added; stale remote-tracking refs pruned.
- [x] `RT161` (`PR-16`) — **superseded/closed 2026-12-31** by the zero-FDA Safari setup design
      (no Full Disk Access grant to prove, no Safari plist write to perform; the earlier owner-run
      FDA spike is no longer on the product path). Historical status: PENDING owner-run (the agent
      session lacked Full Disk Access; procedure in `docs/runbooks/safari-automation.md`; rows in
      `docs/ui/UI-GAP-REGISTER.md` §4).
- [ ] Remaining RE12 task: `RT162` (`OPEN-1`) **REMAINS OPEN owner-run** (the one remaining Safari
      manual check; updated 2026-12-31 zero-FDA revision: owner verifies on Safari 27.4 that Safari
      Settings ▸ Advanced ▸ Show features for web developers + Developer ▸ Allow remote automation
      and external agents, quit/reopen Safari, then the FDA-free probe yields `Enabled`, and whether
      Show features is a strict prerequisite; `OPEN-1` stays copy-only in `safari-automation-steps` /
      `safari-setup-steps` and `docs/ui/UI-GAP-REGISTER.md` §4; no FDA and no plist write involved).
      RE13 — 0.9.0 → 1.0.0 releases: `RT172`/`RT173` DONE via `v0.9.2`/`v0.9.3`;
      `RT174`–`RT176` PENDING. Superseded 2027-01-01: RE13 DONE — `RT174` PR #57 (squash
      `e107aa3`), `RT175` tag `v1.0.0` (`Release` run `53168611630` fully green, four assets), cask
      PR #58 (squash `d15837d`), `RT176` closeout (this records PR on
      `topic/re13-rt176-1-0-0-records`); `RT162` remains the one open RE12 owner-run task.

## RE13 releases — 0.9.2 fix-forward (2026-12-29)
- [x] `RT172` — version bumps: PR #43 (squash `5eec573`) bumped `0.9.0`; PR #45 (squash `ed7fcd0`)
      bumped `0.9.1`; PR #48 (squash `151e749`) bumped `0.9.2`; `main` CI run `52418503537` green
      (`Gate` + `tcc-integration`).
- [x] `RT173` — tag `v0.9.2` on `151e749` ran `Release` run `52420555404` fully green (`guard` →
      `build-sign` → `publish` → `round-trip` → `Release success`); release `v0.9.2` is
      non-prerelease with exactly four assets — `anton-cu-0.9.2-arm64.dmg` (2,773,305 B, sha256
      `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`), `anton-cu-0.9.2-arm64.pkg`
      (2,235,629 B, sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`),
      `SHA256SUMS`, `SHA256SUMS.minisig`.
- [x] Cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`; bot-PR CI run `52421926405` was
      `action_required` and approved, `Gate success` green) squash-merged as `e683af1`;
      `Casks/anton-cu.rb` on `main` reads `version "0.9.2"` with sha256 `2d34f007...` matching
      `SHA256SUMS`; post-merge `main` CI run `52424170106` on `e683af1` green (`Gate success` +
      `TCC integration`).
- [x] Verification — `minisign -Vm` verified; `shasum` both OK; `spctl` DMG accepted Notarized
      Developer ID / Developer ID Application; `pkgutil` notarization trusted / Developer ID
      Installer; `spctl` PKG accepted; mounted DMG app `CFBundleShortVersionString` `0.9.2` and
      binary `--version` `0.9.2`, hardened runtime; pre-tag checks passed (6 secrets, 2 vars;
      signing keychain certs G2 not affected; `asc` account check still lists 2 legacy affected
      certs not used by signing).
- [x] Records — status/plan/TODO/README/review-findings updated in the records PR (branch
      `topic/re13-rt173-records`).
- [ ] Owner install/Homebrew smoke — PENDING: owner installs and tests `0.9.2` next (cask/PKG
      install needs admin; clean host or fresh user for the explicit-URL Homebrew smoke).
- [x] `RT161` (`PR-16`) — superseded/closed 2026-12-31 by the zero-FDA Safari setup design (no FDA
      grant or Safari plist write remains).
- [ ] `RT162` (`OPEN-1`) — REMAINS OPEN owner-run: verify the Safari Settings checkbox path on
      Safari 27.4 (Advanced ▸ Show features for web developers; Developer ▸ Allow remote automation
      and external agents; quit/reopen Safari; FDA-free probe → `Enabled`) and whether Show features
      is a strict prerequisite; copy-only `safari-automation-steps` / `safari-setup-steps`.
- [x] `RT174`–`RT176` (`1.0.0` bump PR, `v1.0.0` tag and release, closeout) — **DONE 2027-01-01**
      (supersedes the PENDING owner-tag-go-ahead state): `RT174` PR #57 `chore(release): bump
      version to 1.0.0` (`topic/re13-rt174-version-1-0-0`) merged via squash `e107aa3`, PR CI run
      `53164319860` green; post-merge `main` CI run `53166668150` on `e107aa3` fully green (`Lint
      and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`,
      `Gate success`); `RT175` annotated tag `v1.0.0` on `e107aa3` (pushed 2027-01-01) ran `Release`
      run `53168611630` — `Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`,
      `Release success` all success; release `v1.0.0` non-prerelease with exactly four assets —
      `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
      `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
      (2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
      `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B); cask PR #58 (`chore/cask-1.0.0`; CI run
      `53170216242` `action_required` → approved → green) squash-merged as `d15837d`, `Casks/anton-cu.rb`
      at `version "1.0.0"` with sha256 matching the `.pkg`; post-release smoke passed (`shasum -c`
      OK, `minisign -Vm` verified, DMG `spctl --assess --type open` accepted Notarized Developer ID
      / Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), PKG `pkgutil --check-signature`
      notarization trusted Developer ID Installer expires 2027-12-22 and `spctl --assess --type
      install` accepted, mounted DMG app `1.0.0`, `anton-cu --version` `1.0.0`, `codesign`
      `flags=0x10000(runtime)`); `RT176` closeout is this records PR on
      `topic/re13-rt176-1-0-0-records` (PR number not yet assigned). RE13 DONE; register exhausted.
- [ ] Owner-run residuals (not done): clean-host Homebrew install smoke of `1.0.0` (needs
      admin/owner); `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).

## Next
- [x] Open PR #33 for `topic/re10-parity-hardening`, wait for `Gate success`, merge, then mark RE10
      DONE (mark-done PR after merge): PR #33 opened
      (https://github.com/mbuckaway/anton-cu/pull/33); PR head `41398ce` with PR-head CI run
      51523835574 `Gate success` green; squash-merged to `main` on 2026-12-24 (`e6e56aa`; branch
      `topic/re10-parity-hardening` deleted); RE10 marked DONE. Post-merge `main` CI run
      [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and
      static checks`, `Swift shell`, `UI registry` green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
      (optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
      `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`,
      `gate` only (no docs/rustdoc step).
- [x] RE10 — Parity closure and 1.0 hardening: DONE — merged to `main` via PR #33 (squash `e6e56aa`,
      2026-12-24; branch deleted; RT97–RT106 + appended RT134–RT147 landed; PARITY §Gate summary 144
      match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures; RT105 rehearsal PASS; 4,769 default
      + 4,816 feature-on Rust tests, 92.11% lines / 90.58% branches; Swift 28 app / 236 ShellKit;
      D-01…D-37; RD-1…RD-33; honest residuals: tag-driven release round-trip unexercised until the
      1.0 tag, `OPEN-7` release-blocking per `CI-AND-RELEASE.md` §8 (superseded 2026-12-28: lane
      landed in PR #39, squash `edfed53`, green on `main` run `52227710399`; `O-13`/`OPEN-7`
      closed), 1.0 version bump its own PR per §4.4).
- [x] RE11 — UI contract conformance: DONE — merged via PR #35 (squash `240b4ab`, 2026-12-26;
      PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; post-merge
      `main` run `52055812800` red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by
      `RT149`, PR #36 squash `86cb91e`, green run `52124309141`); the epic register is exhausted
      (all RE1..RE11 DONE).
- [x] Next: owner installs and tests `0.9.x` (cask/PKG install needs admin); then RE13 — the
      `v1.0.0` bump PR, `v1.0.0` tag and closeout (`RT174`–`RT176`; `docs/PROJECTPLAN.md` §7.4;
      `docs/CI-AND-RELEASE.md` §4.4, §5.1) — pending owner tag go-ahead. `RT162` remains open
      owner-run (Safari Settings checkbox verification on 27.4); `RT161` is superseded/closed.
      Superseded 2027-01-01: `RT174`–`RT176` DONE — bump PR #57 (squash `e107aa3`), tag `v1.0.0`
      (`Release` run `53168611630` fully green, four assets), cask PR #58 (squash `d15837d`),
      `RT176` closeout; `RT162` remains open owner-run.
- [x] Zero-FDA Safari setup revision (`topic/permission-guide` working tree, 2026-12-31; not
      merged/released) — awaiting PR/merge and owner verification; the prior UI review findings
      (guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane naming) remain
      open and are not part of this change. Superseded 2027-01-01: merged via PR #56 (squash
      `d04a299`), shipped in `v1.0.0`; the four UI review findings are closed on that branch.
- [ ] Owner-run residuals (not done): clean-host Homebrew install smoke of `1.0.0` (needs
      admin/owner); `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).

## Non-goals — do not implement

- Telemetry / analytics / event upload. The original protocol is documented in
  `telemetry/DATA-SENT.md` (summary) and `telemetry/PROTOCOL.md` (full protocol) for a
  separate program only. Do not add it to the rewrite.

## Resolved — fine-grained permissions (user-requested, 2026-12-15)
- [x] Resolved by `RD-21` and `RD-22`: on macOS 27.3 app-control grants use Privacy & Security → System
      & App Protection Override with `+` → **Choose App** per-app scoping for the signed app (below
      27.3 the guide opens Accessibility); the broad machine-wide override is forbidden as a product
      path. Implementation is tracked in RE6 `RT63` (OS-aware onboarding copy and guide variant) and
      RE7 `RT71` (service guide routing, golden-host pane verification and `Q15` fallback;
      superseded 2026-12-31: Q15 re-resolved with the modern `Privacy_Accessibility` extension deep
      link) — see
      `docs/runbooks/permissions-and-tcc.md` §1a and `docs/ui/UI-GAP-REGISTER.md` §4.

## Remediation — `topic/re1-re2-remediation` (2026-12-16) — merged via PR #17
- [x] 2026-12-16 supermoon audit (39 items); remediation phases 1–4 are done and merged via PR #17
      (`2ef6490`; branch deleted).
- [x] RD-23/D-23 typed render errors (`RenderError::NegativeOffset`/`NegativeLimit`), fixture
      `target_divergence` + manifest hash, RE2 RT20/RT22 wording, PARITY `ax09`/`ax16` `fixed`.
- [x] RT11A shared response cap `prepare` + envelope hydration; `uds06` `match`, U-02 retired;
      parity counts before RE3 baseline: 120 match / 25 fixed / 32 unverified; spike 14 U-02 resolved.
- [x] CI-1 Swift line-budget fix (all scans exclude `*/.build/*`); PARITY selector check documented
      in `docs/CI-AND-RELEASE.md` §9 and runbook §3; 945 tests, 34 fixtures verified (31 at PR #17
      merge plus three RE3 static screenshot fixtures on `topic/re3-screenshots`).
- [x] PR #17 opened and squash-merged; branch `topic/re1-re2-remediation` deleted.

## P0 — finish decompilation
- [x] Ghidra working (40-min deadline + checkpoint); decompiled `run` / `_run` / `runRecorded` / `runAdmitted` / `ToolName.init`.
- [x] Recover the `dispatch` (0x10040927c) jump table: `u16` table at `0x10056bc10`, ×4 from `0x10040bb9c`;
      `ToolName.rawValue` table at `0x10056bec0`, ×4 from `0x10040e03c`. Map saved to `artifacts/tool-dispatch-table.json`.
- [x] Decompile `ServiceHandler.performWithContext` (`0x1002e3b20`): JSON parse, caller identity,
      `ObservationContextWire`, `recording_task_id`, 180 s default deadline, cancellation, `toolRunner`,
      and the `control_panel.open` / `control_panel.open_bu` pseudo-tools. Notes:
      `docs/re/notes/service-handler.md`.
- [x] Decompile all 18 `ToolRouter` handlers of the historical 0.7.6 build (r2ghidra). Notes in
      `docs/re/notes/<tool>.md`, pseudocode in `docs/re/pdg/<tool>.c`; 0.7.10 adds three
      system-state tools (`RT17A`).
- [x] Decompile `AxSnapshot.renderAppState` (`0x10005cf44`) → `docs/re/ghidra/ax-renderAppState.c` (72k chars).
- [x] Extract `renderAppState` behaviour (`docs/re/notes/render-app-state-behavior.md`) and decompile
      `renderNodePage` (`0x10005fb98`).
- [x] Decompile `Screenshot.capture` (`0x100204524`): `CGPreflightScreenCaptureAccess` gate, no retry,
      `CaptureProgress` stages, ~73-byte `CaptureResult`.
- [x] Decompile `RuntimeSocketServer.start` (`0x1002ca0b8`) + initializer (`0x1002ca31c`):
      15 s watchdog, `listenFD` at `+0x20`, accept source `+0x48`, watchdog `+0x50`, stderr bind line.
- [x] Recover constants: 180 s request deadline; 10 s capture cap; 0.2 s AX messaging timeout;
      2.0 s AXValue readback / 0.1 s poll; 1.2 s type-text redelivery pause; 0.8 s scroll settle;
      0.05 s drag settle; 2.0 pt drag tolerance; 10 default drag steps; 0.999 on-screen warning;
      0.002 occlusion threshold; 60 s snapshot TTL; `AxNode` 192 B; window record 56 B; `OkResult` 321 B.

## P0b — remaining decompilation
- [x] `RuntimeSocketServer` accept/watchdog sources (`0x1002cbae8`, `0x1002cb104`, `0x1002cb2ec`)
      and `RuntimeSocketConnection` handle/read/init/send/deadline/interruption/close.
- [x] `RuntimePeerPolicy.fromEnvironment` / `peerAuditToken`; `PermissionFlow.ensure`;
      `BurstContextPolicy.decide` / `ttlMilliseconds`; `ScreenshotAnchorStore.anchor`.
- [x] `LiveAXProvider.attrs`, `AXTree.buildNodes`, `SystemAXReader.read`, `ToolName.allCases`.
- [x] `ToolExecutionGate` admission (`0x1002ef360`) and its shared `$defer` epilogue (`0x1002ef4f8`).
- [x] `ObservedSnapshotStore.entry/snapshot/readPage` (60 s page TTL, pinned action target).
- [x] `PendingEditorWrites.assess` / `isReplay` (Decision ladder, Operation layout).
- [x] `ContextMenuRecovery` init/start/stop/maintain (2.5 s, annotated-session tap, AXRaise restore).
- [x] `RuntimeMenuOwners` register/resolve/remove (72-char token, no TTL, removed on close).
- [x] Confirm the two pseudo-tool strings: both are exact 21/18-byte literals in `__cstring`
      and are handled identically; `open_bu` appears to be a source-level alias.
- [x] Static-vs-dynamic check: the live 0.7.10 `hello` over the UDS socket returned 21 methods in
      enum order, 14 capabilities, `requires_approval_token=false`, and `service_identity` =
      binary SHA-256 (`30185f52…7398`); `tools/list` returned the 21-tool catalog. Recorded in
      `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json` and `artifacts/kimicu-uds-protocol.json`.

## P0c — 0.7.10 re-pin (RT16A/RT17A)
- [x] Oracle re-pinned to KimiCU 0.7.10
      (sha256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`); captures pinned in
      `fixtures/kimicu-0.7.10/` with per-fixture hashes in `manifest.json`.
- [x] `RT16A` added to `RE1` (oracle re-pin and 21-tool contract); `RT17A` added to `RE2` for the
      three system-state tools (`subscribe_system_state`, `get_system_state`,
      `unsubscribe_system_state`); their handlers land in `RT17A`.

## P0d — 0.7.10 privacy/control-surface captures (2026-12-14)
- [x] B-8 / RD-17 recording privacy recovered: disposition encoding, 14-rule redactor table, secure-input no-text rule; fixtures `recording/{disposition-map,redactor,secure-input}.json`; RE8 pins the target tests — `rec07` → `RT79`, `rec09` → `RT80`, `rec10` → `RT80`.
- [x] B-1 / RD-18 MCP observation-state tracker recovered: 128 entries keyed by Surface, oldest-revision eviction, session-scoped; fixture `mcp/observation-state-bound.json`; RE5 `RT55` test pending.
- [x] B-5 / RD-19 / D-22 `debug_tap` release-disabled behind the `debug-tap` feature with no env override; fixture `input/debug-tap-availability.json`; `in18` fixed, U-34 retired, RT97 implements.
- [x] `uds05`/`uds10` capture tests read their fixtures; both rows `match`; U-01/U-03 retired.
- [x] O-4/O-5/O-7 closed: SwiftLint 0.65.1 + SwiftFormat 0.64.7 checksum-verified in `ci.yml`; Xcode/Node image defaults printed; branch protection `Gate success` strict, 0 approvals, enforce_admins true, no force pushes/deletions.

## P1 — protocol + tool schemas
- [x] Re-pinned the full 21-tool JSON schema to the 0.7.10 build → `artifacts/tool-schemas.json`
      (keys `schemas`, `native`, `aliases`); the original 18-tool extraction from `__cstring`
      `0x10058ca60` (28,852 bytes) is historical.
- [x] Cross-check against `codeact/domains/computer-use` + `uds.mjs` handshake gates — the bundled
      client gates (`hello.ok === true`, protocol, version `1`, non-empty `session_id`,
      `observation_context` UUID, negotiated `observation_contexts`/`snapshot_binding`/
      `supports_cancellation`) are recorded at `docs/KIMICU-HOW-IT-WORKS.md:158-163` and matched by
      the target client gates at `docs/runbooks/protocol-compatibility.md:157-159`; exercised by
      the eight round-trip vectors under `fixtures/conformance/` (RE12 `RT170`).
- [x] Write conformance vectors (hello/invoke/cancel/responses) for a compatible client — done in
      RE12 `RT170`: `fixtures/conformance/` (`hello-request.json`, `hello-reply.json`,
      `invoke-request.json`, `invoke-reply.json`, `invoke-error-reply.json`, `cancel-request.json`,
      `cancel-reply.json`, `error-reply.json`, `README.md`), derived from
      `artifacts/kimicu-uds-protocol.json` and `fixtures/kimicu-0.7.10/uds/`; round-trip test
      `conformance_vectors_round_trip` in `crates/cu-core/tests/functional/conformance.rs`, cited
      from `docs/runbooks/protocol-compatibility.md:157-159` and
      `docs/KIMICU-HOW-IT-WORKS.md:158-163`.

## P2 — build the stack (decided)
- [x] Stack decided: Rust service (`cu-core` / `cu-macos` / `cu-service`) + SwiftUI macOS shell.
- [x] Scaffold `cu-core` (protocol/MCP/state), `cu-macos` (platform seam), `cu-service` (daemon/MCP)
      and the Swift package skeleton on `topic/re1-walking-skeleton` (RE1 complete; merged to `main`
      via PR #14).
- [x] Record the hard constraints: TCC identity, private APIs, SMAppService,
      `ProcessType=Interactive` timing sensitivity — recorded in `docs/KIMICU-HOW-IT-WORKS.md:17-28`
      (launch agent, `SMAppService`, `ProcessType = Interactive`), `:486-500` (TCC identity,
      hardened runtime, private APIs) and `docs/runbooks/protocol-compatibility.md` rules 10–11
      (peer identity, loopback-only transport), with the target decisions `RD-20`–`RD-22` in
      `docs/ARCHITECTURE.md` §1.1 and `docs/runbooks/permissions-and-tcc.md`.
- [x] Hard constraint: no telemetry, analytics, or event upload of any kind — recorded as RD-7 and
      in `docs/KIMICU-HOW-IT-WORKS.md:461-463,505-506`, `telemetry/README.md`, `docs/PARITY.md`
      §Exclusions and `docs/runbooks/protocol-compatibility.md` rule 11; enforced by the package
      and test scans (`docs/ARCHITECTURE.md` §7.2).
- [x] Close RE1: PR #14 merged (squash); `Gate success` green; branch deleted.
- [x] RE2 observation plane: DONE — PR #15 merged (squash; branch `topic/re2-observation-plane`
      deleted). All 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed (746 tests green, 30 fixtures
      verified at merge; 945 tests and 34 fixtures verified on `main` after PR #17 and the RE3
      Phase 0 fixtures; coverage at merge 96.58% lines / 95.31% branches (4560/618); the golden-host
      ENTRY/bootstrap record is in `docs/spikes/17-observation-plane.md`, and real-AX conformance
      remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job; superseded
      2026-12-27/28: `RT157` real-AX conformance PASS, the lane landed in PR #39 (squash
      `edfed53`) and is green on `main` in run `52227710399`); `Gate success` green on the PR head.
- [x] RE3 Phase 0 fixtures/evidence landed on `topic/re3-screenshots`: three static 0.7.10
      screenshot fixtures captured and hashed (`screenshots/jpeg-encode.json`, `pixel-payload.json`,
      `lease-pool.json`); grant transition recorded in `docs/spikes/05-screencapturekit.md`; PARITY §6
      baseline correction applied.
- [x] RE3 — Screenshots and attachments: DONE — merged to `main` via PR #18 (squash, `1be4b58`;
      branch `topic/re3-screenshots` deleted). Landed: `cu-core/src/screenshot.rs` + `Capture` seam;
      `cu-macos/src/capture/*` with ScreenCaptureKit ObjC wrappers and ImageIO/CoreGraphics bindings
      in the single `ffi.rs`
      unsafe module; `cu-core/src/attachment.rs` five keys + RD-12 `sha256` over decoded bytes;
      RT33 observation capture wiring (primary + max 3 extras; `mode: "ax"` attaches nothing);
      RT34 memory-only `PreviewStore` and `preview.get` in `cu-service/src/admin.rs`. Verification
      on the merged branch: 1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) /
      92.12% branches (958/1040); 34 fixtures verified; 13/13 `shot::shot*` selectors plus
      `rt33_observation_attachments` and `rt34_preview_frame_store` in the default run.
      Golden-host real-SCK conformance executed 2026-12-17 and GREEN with the signed temp bundle
      `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4),
      hardened runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok;
      display 2048x857, `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`;
      subregion 320x200, `byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window
      989x646, `byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; all `status: ok`;
      evidence in `docs/spikes/05-screencapturekit.md`. Auth-dialog masking remains proven by the
      TCC-free seam/fixture test `shot06` (no live auth dialog used); the `tcc-integration` GitHub
      job remains planned/not present (O-13; superseded 2026-12-28: the lane landed in PR #39,
      squash `edfed53`, and is green on `main` in run `52227710399`; `O-13`/`OPEN-7` closed); the
      leased-window path still tracks the pool lease
      around single-shot `SCScreenshotManager` (not full leased `SCStream`); `PreviewStore` is
      shared across connections but the RT34 fake-session seam remains until RE8; the admin gate
      seam remains RE5 `RT53`. CI on PR #18 was green (all 8 checks passed including `Gate success`);
      branch `topic/re3-screenshots` deleted locally and on the remote.

## Done — RE4 input plane (merged via PR #21)
- [x] 15 tasks (`RT35`–`RT47` + `RT35A` + `RT47A`) landed on `topic/re4-input-plane`: input
      substrate (pid-scoped `CGEventPostToPid`, SkyLight bundle, signed keyboard), `OkResult` +
      `res01`/`res02` (RT35A), preflight + `ToolFailure` + pending-writes ladder (RT36), the ten
      input tools and service handlers, context-menu recovery, burst context (RT37–RT47), and the
      `activate_window::Result.effect` slot with the `PARITY.md` path-cell correction (RT47A).
- [x] Verification on the branch: 1871 tests passed, 0 skipped in the default nextest profile;
      coverage 92.78% lines (12876/13878) / 90.88% branches (1685/1854); 17 present `in::` +
      3 `res::` (`res01`, `res02`, `res06`) gate tests; 3 epic fixtures authored
      (`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`).
      `U-15`, `U-36` and `U-50` closed.
- [x] Honest limitation: 6 runtime-fixture-gated selectors/rows (`in04`, `in07`, `in10`, `in14`,
      `in16`, `in19`; `U-29`–`U-33`, `U-35`) were absent/`unverified` with `BLOCKING:` until a live
      TCC grant / Computer-app access captured the golden-host fixtures; no fixture invented.
      `in19` effect bytes were not observed on the wire; the later captures closed the runtime rows
      except `in10`/`in16` (`U-31`/`U-33`).
- [x] RE4 DONE — merged to `main` via PR #21; branch `topic/re4-input-plane` deleted.

## Open items (updated 2026-12-24)
- [x] Blocking: B-7 resolved 2026-12-14 (0.7.10 re-disassembly: depth 63, `nodes` +0x50; fixtures
      captured); B-10 resolved (doc set and fixture tree committed).
- [x] Parity: **closed** by RE10 — `docs/PARITY.md` §Gate summary reads 177 rows — 144 match · 33
      fixed · 0 mismatch · 0 unverified; 57 fixtures verify; `U-31`/`U-33`/`U-51`/`U-52`/`U-53`
      closed as `fixed` (RD-29…RD-33 / D-32…D-36); `U-12`/`U-13`/`U-14`/`U-16`/`U-18`/`U-19` closed
      to `match`; the earlier `in10`/`in16` limitation is superseded by the five production seams.
- [x] CI: O-1, O-2, O-3, O-6 and O-10 closed — nightly `nightly-2026-12-01`, tool pins, SHA-pinned
      actions (`checkout`, `install-action`) and MSRV `1.85` are in `ci.yml`/`Cargo.toml`/
      `rust-toolchain.toml` (`docs/CI-AND-RELEASE.md` §2.2, §11). The ~3,000-line production Swift
      budget is a design goal only (RD-3/RD-26/O-10): it is tracked in review and asserted nowhere
      in `ci.yml`, `Cargo.toml`, `rust-toolchain.toml`, tests or the local gate.
- [x] CI: O-9 and O-14 are closed by RE9 (`O-9` guard commit-count `CFBundleVersion`; `O-14` pinned
      XcodeGen 2.49.1 archive path in `release.yml`/`scripts/release-macos.sh`), and `O-16` records
      the removed docs gate; the 2026-12-27 CI trim (RD-41) removed the `cargo doc` step from
      `lint` and the optional `core-linux` job, so `ci.yml` jobs are `lint`, `test`, `swift`,
      `ui-registry`, `gate` only (no docs/rustdoc step; `ui-registry`/`gate` run on `macos-15`).
      `SIGN-1` is resolved (2026-12-17) with the six signing
      secrets, both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`,
      `DEVELOPER_ID_INSTALLER_IDENTITY`) and the combined `.p12`, and the `minisign` pin (`O-5`) is
      closed at CLI 2.0.1 (`sha256
      ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`). **PKG is now a required
      release asset per owner direction 2026-12-17**: the four assets are `.dmg`, `.pkg`,
      `SHA256SUMS` (two lines) and `SHA256SUMS.minisig`. `OPEN-7` (`anton-tcc-arm64`
      `tcc-integration` lane) remains release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate
      — superseded 2026-12-28: the lane landed in PR #39 (squash `edfed53`) and is green on
      `main` in run `52227710399`; `O-13`/`OPEN-7` closed.
- [x] RE9: merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update`
      deleted). RT124 release-rehearsal evidence recorded: run 51185494085 green; RT131 closed
      `U-48` via `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `U-54` is closed by
      `up10_update_ui_states` (present and green in `cu-service::functional`); RT128's named Rec/MCP
      parity tests are green (4,622 Rust tests, 0 skipped, 92.20% lines / 90.75% branches, 49
      fixtures), so `Rec/**`/`MCP/recording` stay `match`; parity gate summary 177 rows — 138
      match · 28 fixed · 0 mismatch · 11 unverified, the 11 residual rows owned by RE10; distribution
      is GitHub-only.
- [x] RE10: DONE — merged to `main` via PR #33
      (https://github.com/mbuckaway/anton-cu/pull/33; squash-merged 2026-12-24, squash commit
      `e6e56aa`; branch `topic/re10-parity-hardening` deleted; PR head `41398ce` with PR-head CI run
      51523835574 `Gate success` green). RT97–RT106 and appended RT134–RT147 landed;
      RT99–RT103 audit reports `docs/spikes/19`–`23` committed; RT105 rollback rehearsal PASS
      (`docs/spikes/24-rollback-rehearsal.md`); `PARITY.md` §Gate summary 177 rows — 144 match · 33
      fixed · 0 mismatch · 0 unverified; 57 fixtures; 4,769 Rust tests passed, 0 skipped (default)
      and 4,816 passed, 0 skipped (feature-on); 92.11% lines (30357/32958) / 90.58% branches
      (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit; D-01…D-37; RD-1…RD-33.
      Post-merge `main` CI run
      [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and
      static checks`, `Swift shell`, `UI registry` green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
      (optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
      `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`,
      `gate` only (no docs/rustdoc step). Honest residuals: `OPEN-7` (`anton-tcc-arm64`
      `tcc-integration` lane) is planned/absent and release-blocking per
      `docs/CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: the lane landed in
      PR #39, squash `edfed53`, and is green on `main` in run `52227710399`; `O-13`/`OPEN-7`
      closed); the tag-driven
      release round-trip is unexercised until the 1.0 tag (`O-18`); the 1.0 version bump remains its
      own PR (`docs/CI-AND-RELEASE.md` §4.4). Next: RE11 — UI contract conformance
      (`topic/re11-ui-contract-conformance`, not started) — superseded 2026-12-26: **RE11 — UI
      contract conformance is DONE** (merged via PR #35, squash `240b4ab`, 2026-12-26; PR-head run
      `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; post-merge `main` run
      `52055812800` red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by `RT149`,
      PR #36 squash `86cb91e`, green run `52124309141`).

## UI contract (mockups → Mac app)
- [x] Control spec at **136 controls** over nine screens: 01=35, 02=9, 03=17, 04=22, 05=16, 06=7,
      07=8, 08=10, 09=12 (`mockups/src/screens/control-spec.json`; `CopyKeys` **312**, English only;
      the Anton identity revision on `topic/permission-guide` removed the `choose-menu-bar-icon`
      control and five menu-bar-icon keys, removed the visible Proposal tags/notes on 08/09 while
      keeping `origin: proposal` metadata, and added the Screen Recording guide-title key
      `onboarding.guide.screen-recording`, superseding the 137-control / 319-key zero-FDA snapshot,
      the 130-control permission-guide snapshot and the earlier 120-control snapshot).
- [x] Generated `docs/ui-control-registry.json` and `docs/ui/UI-INVENTORY.md` from the spec.
- [x] `docs/ui/` build contract written: the ten-document set (README, UI-INVENTORY, UI-DATA-MAP,
      UI-BEHAVIOUR, UI-DESIGN-SYSTEM, UI-COPY-DECK, UI-GEOMETRY, UI-LOCALISATION, UI-GAP-REGISTER,
      UI-PLATFORM-SEAM).
- [x] Mockup geometry measured (`docs/ui/ui-measurements.json`, `scripts/measure-mockups.mjs`).
- [x] Runbook written: `docs/runbooks/mockups-to-mac-app.md` (frozen mockups → signed Mac app).
- [x] UI docs referenced from architecture, design, project plan and every epic sheet/prompt; RE11
      conformance epic added (`RT117`, `RT119`–`RT121`; `RT118` removed 2026-12-21); references are
      verified by review (no automated docs check).
- [x] Epic-prompt gap closure: gate commands, entry conditions, writer ownership, counts and the
      Safari containment rule aligned; PR #13.
- [x] Residual open UI items: `docs/ui/UI-GAP-REGISTER.md` §4 is dispositioned — `RC-05` closed by
      RE12 `RT164` (Quit control, 121 controls at that revision; superseded 2026-12-31: 130 controls
      / 318 keys at the permission-guide revision, then 137 controls / 319 keys at the zero-FDA
      Safari setup revision on `topic/permission-guide`), `RC-06` closed by `RT165` (HUD origin
      persisted), `RE6-O4` closed by `RT166` (fallback (a)); `PR-16` is closed as superseded
      (2026-12-31 zero-FDA design) and `RT161` is superseded; `OPEN-1` (`RT162`) remains the one
      open Safari residual, copy-only in `safari-automation-steps` / `safari-setup-steps`, pending
      the owner-run Safari Settings checkbox verification on 27.4 (no FDA and no plist write
      involved). Earlier UI review findings (guide docking side, duplicate dialogs, Accessibility
      copy, 27.4 Settings pane naming) are closed 2027-01-01 on `topic/permission-guide` (see
      `docs/REVIEW-FINDINGS.md` 2027-01-01 round). No product-code decision remains open.
