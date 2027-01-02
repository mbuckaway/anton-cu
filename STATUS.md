# Status — Anton-CU

> Provenance: **historical** — statements labelled "historical" describe the original `KimiCU` 0.7.6
> study. The porting oracle is KimiCU **0.7.10** (sha256
> `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`); captures are pinned under
> `fixtures/kimicu-0.7.10/`. The product being built is **Anton-CU**.

Updated: 2027-01-01

## Phase
**2027-01-02 — `v1.0.4` is released and installed locally; Kimi Code MCP tools return real output:**
PR #70 (squash `c329e4e`) merged the MCP `tools/call` `CallToolResult` envelope fix and restored the
v1.0.1–v1.0.3 release records closed with PR #69; bump PR #71 (squash `da9f693`); post-merge `main`
CI run `53239015688` fully green including `TCC integration`; tag `v1.0.4` on `da9f693` → Release run
`53240960169` fully green with exactly four assets; cask PR #72 squash `2487d4f`
(`Casks/anton-cu.rb` at 1.0.4). Local install of the published PKG (2027-01-01 EST) stopped the 1.0.3
service (pid 28266), three Kimi-spawned `anton-cu mcp` processes and a legacy `KimiCU` `kimi-cu mcp`
process, installed 1.0.4 to `/Applications`, linked `/usr/local/bin/anton-cu`, restarted the launchd
service (pid 79788). Live raw-stdio check: `initialize` → `anton-cu` 1.0.4, 24 tools, `tools/call
list_apps` → `content` + `isError:false`, `get_system_state` bad args → `isError:true`, unknown tool →
`-32602`. Kimi Code reconnected (new `/usr/local/bin/anton-cu mcp` pid 79820) and
`mcp__anton-cu__list_apps` / `mcp__anton-cu__list_windows` returned real output. Homebrew reconciled
to 1.0.4 (`brew list --cask --versions anton-cu` → `anton-cu 1.0.4`; not outdated). **Residuals: the
clean-host Homebrew install smoke (owner-run) and `RT162` (Safari Settings checkbox verification on
27.4); the epic register is exhausted.** Records: `docs/CI-AND-RELEASE.md` §5.11 and §8 (v1.0.4
release record).

**2027-01-02 — `v1.0.4` release preparation:** PR #70 (`fix(mcp): return the MCP CallToolResult
envelope from tools/call`, squash `c329e4e`) made `anton-cu mcp` return the MCP `CallToolResult`
(`content` one `text` block holding the payload JSON, `isError` for `ok:false`) so Kimi Code and
other MCP hosts render tool results, restored the v1.0.1–v1.0.3 release records closed with PR #69,
and updated the MCP docs (`protocol-compatibility.md` §1.6/§1.7/§1.9, `ARCHITECTURE.md` Flow 2,
`DESIGN.md`, `PARITY.md`, README). The `1.0.3` → `1.0.4` version bump is its own PR
(`topic/re13-version-1-0-4`). **Next: the `v1.0.4` tag and Release run, cask PR, local install
verification, the live Kimi Code MCP call, and the v1.0.4 release record.**

**2027-01-02 — MCP `tools/call` `CallToolResult` envelope (`topic/mcp-call-tool-result-envelope`):**
Kimi Code loaded the 24 `anton-cu` MCP tools after the restart but every call rendered `Tool output is
empty.` because the `mcp` stdio front-end returned the raw tool payload as the JSON-RPC `result` (no
`content` array). `crates/cu-service/src/mcp/result.rs::call_tool_result` now wraps the payload as
`{"content":[{"type":"text","text":<compact payload JSON>}],"isError":<payload.ok == false>}`;
`ToolReply::into_mcp_result` folds attachments into the payload and wraps it, and the malformed
arguments / recording consent-denied returns in `server.rs` and `recording.rs` are wrapped too.
Unknown tool (`-32602`) and transport refusals (`-32000`) stay JSON-RPC errors. The oracle KimiCU
0.7.10 returns `content` + `isError` as well (its text blocks are free-form lines; Anton-CU puts the
payload JSON in the text block). Tests updated across the result/server/recording/client unit suites,
functional `mcp02`/`mcp03`/`mcp05` and integration `mcp07`/`cli05`; docs updated in
`protocol-compatibility.md` §1.6/§1.7/§1.9, `ARCHITECTURE.md` Flow 2, `DESIGN.md`, `PARITY.md` and
README. The v1.0.1–v1.0.3 release records closed with PR #69 are restored in the same branch.
**Next: merge, bump to `v1.0.4`, tag/Release/cask, local install verification and the live Kimi Code
MCP call.**

**2027-01-02 — `v1.0.3` is released and installed locally:** PR #66 (squash `e4edd14`) merged the
component `preinstall` (stops any running Anton-CU or legacy KimiCU process) and the `postinstall`
stop + service kickstart, plus the ShellKit socket-timeout de-flake; bump PR #67 (squash `500cc76`);
tag `v1.0.3` on `500cc76` → Release run `53225394621` fully green with exactly four assets; cask PR
#68 squash `dbde88e` (`Casks/anton-cu.rb` at 1.0.3). Post-merge `main` CI runs `53222931305` and
`53225383719` are fully green including `TCC integration`. Local install of the published PKG
(2027-01-01 EST) stopped a running 1.0.1 service and a legacy `KimiCU` `kimi-cu mcp` process,
installed 1.0.3 to `/Applications`, linked `/usr/local/bin/anton-cu`, and restarted the launchd
service on the new binary; `anton-cu list-apps`, `list-windows --app Finder` and the `anton-cu mcp`
stdio handshake (`anton-cu` 1.0.3, 24 tools) all succeeded. Kimi Code on this host now declares
`anton-cu` in `~/.kimi-code/mcp.json`; the legacy `kimi-cu` managed plugin was removed from
`installed.json` and backed up. **Residuals: the clean-host Homebrew install smoke (owner-run) and
`RT162` (Safari Settings checkbox verification on 27.4); the epic register is exhausted.** Records:
`docs/CI-AND-RELEASE.md` §5.11 and §8 (v1.0.3 release record).

**2027-01-01 — `v1.0.3` release preparation:** `v1.0.2` was released (bump PR #64 `6dbf314`, Release
run `53213664705`, cask PR #65 `d4a1709`), but its local install still left the legacy `KimiCU`
0.7.10 install running. PR #66 (`fix(pkg): stop running Anton-CU and legacy KimiCU processes on
install`, squash `e4edd14`) adds the component `preinstall` that stops any running Anton-CU or
legacy KimiCU process and extends `postinstall` to repeat the stop and kickstart the service; the
same PR de-flaked the ShellKit socket timeouts (2 s / 10 s / 5 s → 15 s / 30 s / 30 s). The
`1.0.2` → `1.0.3` version bump is its own PR (`topic/re13-version-1-0-3`). **Next: the `v1.0.3`
tag and Release run, cask PR, local install verification (proving the preinstall stops the old
service), the Kimi Code MCP config move from `kimi-cu` to `anton-cu`, and the release records.**

**2027-01-01 — installer stops pre-upgrade binaries (`topic/pkg-scripts-stop-running`):** a local
install of `v1.0.2` found a very old `KimiCU` 0.7.10 install still running (`kimi-cu mcp` processes)
after the upgrade. The component package now carries `packaging/pkg-scripts/preinstall`, which stops
any running Anton-CU or legacy KimiCU process (matched on `/AntonCU.app/Contents/MacOS/`,
`/usr/local/bin/anton-cu`, `KimiCU.app/Contents/MacOS/`, `KimiCU.staging-` and the process names
`AntonCU`, `kimi-cu`, `KimiCU`; SIGTERM, 5 s wait, then SIGKILL; never signals itself or its
ancestor chain), and `packaging/pkg-scripts/postinstall` repeats the stop after the payload lands,
links the CLI and kickstarts `gui/<console-uid>/io.github.mbuckaway.anton-cu.service` so the new
binary serves immediately. `assert_pkg_stop_running`, the `launchctl kickstart` assertion in
`assert_pkg_cli_link`, `verify-release-artifacts.sh pkg` and `release-negative.sh` case (h) enforce
both scripts. The same branch de-flaked the ShellKit socket timeouts: two of three `Swift shell`
runs on the hosted `macos-15` runner failed with `adminRequestCount == 0` /
`AdminError.disconnected` because the 2 s / 10 s client budgets and the fake server's 5 s
`SO_RCVTIMEO` are exceeded by 399 tests starting in parallel on a slow runner (reproduced locally
by running the suite under 64 CPU spinners: 31 issues). Raised to 15 s / 30 s / 30 s (hang guards,
not performance assertions). **Next: merge, cut `v1.0.3`, verify the local install, and fix the
Kimi Code MCP config.**

**2027-01-01 — `v1.0.2` release preparation (fixes the v1.0.1 PKG postinstall defect):** `v1.0.1`
was released (PR #55 `c0e310c`, PR #60 `bf21daf`, bump PR #61 `696acbc`, Release run `53199333640`,
cask PR #62 `4b0b76f`), but the local install verification showed the PKG postinstall script never
ran: `productbuild --component … --scripts` had placed it at the product-level `Scripts/`, which
`installer -pkg` does not execute, so `/usr/local/bin/anton-cu` was not created. PR #63
(`fix(pkg): embed the CLI postinstall script in the component package`, squash `4a5a3fc`) builds
the component with `pkgbuild --component … --scripts packaging/pkg-scripts`, renders
`packaging/pkg-distribution.xml` (`<scripts><postinstall …/></scripts>` in the component
`PackageInfo`) and wraps it with `productbuild --distribution`; `assert_pkg_cli_link`,
`verify-release-artifacts.sh pkg` and `release-negative.sh` case (h) assert the component script and
declaration; a local prototype install confirmed the postinstall creates
`/usr/local/bin/anton-cu -> /Applications/AntonCU.app/Contents/MacOS/anton-cu`. PR #63 also
initialised `NSApplication` in `AppVerificationTests.hooksApplyAppearanceSynchronously` (fixes a
parallel-order NSApp trap). The `1.0.1` → `1.0.2` version bump is its own PR
(`topic/re13-version-1-0-2`). **Next: the v1.0.2 tag and Release run, cask PR, local install
verification, and the release records update.**

**2027-01-01 — `v1.0.1` release preparation (history; v1.0.1 shipped with the product-level
postinstall defect fixed in v1.0.2):** PR #55 (`fix(release): sign nested Mach-Os with the
app bundle identifier`) merged to `main` as `c0e310c`, and PR #60 (`feat(pkg): link the bundled CLI
as /usr/local/bin/anton-cu`) merged as `bf21daf`: the installer PKG now embeds
`packaging/pkg-scripts/postinstall`, which links `/usr/local/bin/anton-cu` to
`/Applications/AntonCU.app/Contents/MacOS/anton-cu`; `assert_pkg_cli_link` and
`verify-release-artifacts.sh pkg` enforce the script in `build-sign` and `round-trip`, and
`release-negative.sh` case (h) rejects a missing/wrong script. The `1.0.0` → `1.0.1` version bump is
its own PR (`topic/re13-version-1-0-1`). **Next: the v1.0.1 tag and Release run, cask PR, local
install verification, and the records update.**

**2027-01-01 — `v1.0.0` is released; RE12/RE13 are DONE, `RT174`–`RT176` DONE, and the epic
register is exhausted** (supersedes the `RE12`/`RE13` "IN PROGRESS" status and the
`v0.9.2`/`v0.9.3` release state below). PR #56 merged the permission guide, the Anton identity,
own-code UI capture, the CLI/MCP parity and the zero-FDA Safari automation to `main` via squash
`d04a299` (PR-head CI run `53161907436` green including `Gate success`; 9 screens / 136 controls /
312 copy keys; route geometry 02 560×683, 08 560×639, 09 560×676 with only 01/04/05 overflowing;
own-code `WindowCapture.swift` with no `screencapture`; `scripts/capture-app.sh` +
`scripts/visual-conformance.sh` + `scripts/compare-ui-captures.swift`, live run 14 PASS / 6 REVIEW
overall PASS; CLI 24 release / 25 feature-on tool subcommands plus `session`; MCP additive
`attachments`; `get_app_state` screenshot dimensions). PR #57 bumped `0.9.3` → `1.0.0` (squash
`e107aa3`; PR CI run `53164319860` green; `RT174` DONE). Post-merge `main` CI run `53166668150` on
`e107aa3` is fully green — `Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI
registry`, `TCC integration` and `Gate success` all success; the earlier push run `53164147546` on
`d04a299` failed `TCC integration` at `capture-conformance.sh` because the display was asleep (`no
display`), not a grant problem — a signed local run with `caffeinate -u` returned `status: ok`
(display 2048×857) and the `e107aa3` lane passed with the display awake; no pipeline change. Tag
`v1.0.0` (annotated, on `e107aa3`, pushed 2027-01-01) ran `Release` run `53168611630` fully green
(`Release guard` → `Build and sign` → `Publish release` → `Round-trip verify` → `Release success`);
release `v1.0.0` is non-prerelease with exactly four assets — `anton-cu-1.0.0-arm64.dmg`
(3,371,738 B, sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`),
`anton-cu-1.0.0-arm64.pkg` (2,978,393 B, sha256
`7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`), `SHA256SUMS` (182 B), and
`SHA256SUMS.minisig` (305 B) (`RT175` DONE). Cask PR #58 (`chore/cask-1.0.0`; CI run `53170216242`
`action_required` → approved → green) squash-merged as `d15837d`; `Casks/anton-cu.rb` reads
`version "1.0.0"` with sha256 `7d1d46e0…` matching the `.pkg`. Post-release smoke (local,
2027-01-01): all four assets downloaded; `shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm SHA256SUMS
-x SHA256SUMS.minisig -p packaging/minisign.pub` verified; DMG `spctl --assess --type open`
accepted (Notarized Developer ID, Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)); PKG
`pkgutil --check-signature` notarization trusted (Developer ID Installer: MARK BUCKAWAY
(XYXZZT45G4), expires 2027-12-22) and `spctl --assess --type install` accepted; mounted DMG app
`CFBundleShortVersionString` `1.0.0`, `anton-cu --version` `1.0.0`, `codesign` flags
`0x10000(runtime)`. Recorded verification at the merged revision: Rust 4,908 default / 4,955
feature-on tests, coverage 92.11% lines / 90.66% branches; Swift 60 app / 399 ShellKit tests
(Swift coverage gate ≥90%); 58 fixtures; Gate L1 312=312. `RT176` closeout is the records PR on
`topic/re13-rt176-1-0-0-records` (PR number not yet assigned). **RE12 DONE** (`RT161`
superseded/closed; `RT162` the one owner-run residual), **RE13 DONE** (`RT172`/`RT173` via `v0.9.2`
and `v0.9.3`, `RT174` bump PR #57 `e107aa3`, `RT175` tag/Release run `53168611630`, `RT176`
closeout). Residual owner-run items (not done): the clean-host Homebrew install smoke of `1.0.0`
(needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).

**RE12 — Conformance closure is IN PROGRESS** (registered 2026-12-27; `RT148`–`RT160` and
`RT163`–`RT171` DONE — `RT160` and `RT164`–`RT171` merged in PR #42, squash `fe22af9`; `RT161`
superseded/closed 2026-12-31 by the zero-FDA Safari setup design, `RT162` (owner-run Safari Settings
checkbox verification) remains open); **RE13 — 0.9.0 → 1.0.0
releases is IN PROGRESS** — `RT172`/`RT173` DONE via fix-forward to `v0.9.2`: `main` `151e749`
(PR #48) tagged `v0.9.2` ran `Release` run `52420555404` fully green (`guard` → `build-sign` →
`publish` → `round-trip` → `Release success`); release `v0.9.2` is non-prerelease with exactly four
assets (`anton-cu-0.9.2-arm64.dmg`, `anton-cu-0.9.2-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`);
cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`) squash-merged as `e683af1`, `Casks/anton-cu.rb`
at `0.9.2`. History: tag `v0.9.0` on `5eec573` (PR #43, bump RT172) ran `Release` run `52403917163`:
`guard` and `build-sign` green, four assets uploaded, then `publish` failed on a pipeline `--jq`
invocation bug (round-trip skipped; `v0.9.0` marked pre-release per `CI-AND-RELEASE.md` §10); fix
PR #44 (squash `76b0823`). Tag `v0.9.1` on `ed7fcd0` (PR #45) ran `Release` run `52412061483`:
`guard`/`build-sign` green, `publish` green on attempt 2 after enabling GitHub Actions PR creation
(cask PR #46, closed) but `round-trip` failed on a missing `--repo` in `gh release download`
(`v0.9.1` marked pre-release); fix PR #47 (squash `3d5a6ba`). PR #48 (squash `151e749`) bumped
`0.9.2`. **2026-12-30:** the mockup UI rebuild merged via PR #51 (squash `21f9e75`) and shipped as
**`v0.9.3`**: PR #52 (squash `ff79291`) bumped `0.9.2` → `0.9.3`; post-merge `main` CI run
`52892214619` green including `TCC integration`; tag `v0.9.3` on `ff79291` ran Release run
`52894564334` fully green (`Release guard` → `Build and sign` → `Publish release` → `Round-trip
verify` → `Release success`); release `v0.9.3` is non-prerelease with exactly four assets
(`anton-cu-0.9.3-arm64.dmg`, `anton-cu-0.9.3-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`);
cask PR #53 (`chore/cask-0.9.3`) squash-merged as `eb365a6`, `Casks/anton-cu.rb` at `0.9.3`;
0.9.3 installed locally from the tap. **2027-01-01 — the permission-guide, Anton identity,
own-code capture and CLI/MCP-parity branch merged to `main` via PR #56 (squash `d04a299`); the
`0.9.3` → `1.0.0` version bump is its own PR (`topic/re13-rt174-version-1-0-0`, `RT174`).**
**Next: the v1.0.0 tag and Release run (`RT175`), then the `RT176` closeout; the "not merged and
not released" notes below describe the pre-merge working tree and are history.** Superseded
2027-01-01: `v1.0.0` is released (`Release` run `53168611630`), the `1.0.0` bump merged as PR #57
(squash `e107aa3`) and the cask PR #58 as `d15837d`; `RT174`–`RT176` are DONE (see the release entry
at the top of this section).
**2026-12-31 — permission guide implemented on branch `topic/permission-guide` (Phases 0–4
committed; Phase 5 docs reconciliation; not merged and not released).** Oracle-style guidance-only
permission flow: modern System Settings deep links per `docs/spikes/28-settings-deep-links-macos-27-4.md`
(`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
for Accessibility below 27.3 and the System & App Protection Override pane on 27.3+;
`…PrivacySecurity.extension?Privacy_ScreenCapture` for Screen Recording; legacy and
`privacy_and_security_root` only as fallbacks); `override_pane_verified: true` with pane
`system_app_protection_override` on 27.3+; non-activating floating guide panel with
`SettingsWindowTracker` (owner PID/bundle id `com.apple.systempreferences` and `kCGWindowBounds`
only, never `kCGWindowName`), live 0.5 s immediate probe (`permissions.ensure{needs_ax:false,
needs_screen:false}` — the permission-guide revision's `needs_fda:true` was removed later that day
by the zero-FDA revision), draggable app row below 27.3 / `+ → Choose App` on 27.3+, and Finish &
apply relaunch; first-run launch shows the onboarding card only and never opens System Settings; no
TCC prompt API, programmatic grant, `TCC.db`, `sudo`, private API or Bypass System Protections.
Runbook rules 3 and 4 and G-4 record the explicit guide-transition amendment (user-started, visible
guide may open the next required pane Accessibility → Screen Recording; never at launch /
card-only / hidden). Counts at that revision: 130 controls (route 03 = **18**), `CopyKeys` **318**
(superseded by the zero-FDA revision below: **137 controls / 319 keys**); Rust 4,916 / ShellKit 355 /
app 35 tests passed; `gen-ui-registry --check` 130 controls; `fixtures-verify` 58; mockup captures
9×2. **2026-12-31 — zero-FDA Safari setup revision (owner-approved mockups; uncommitted working tree
on `topic/permission-guide`, not merged and not released).** Full Disk Access is removed from the
product: no FDA probe, no `needs_fda`, no `full_disk_access` field; `cu-macos::webdriver` (plist
read/backup/write) deleted; `mcp.safari.enable` removed — frozen admin ops **16 (11 + 5)**, Safari
ops `mcp.safari.get`/`set`/`check`; error codes `webdriver_plist_denied` and
`safari_restart_required` removed. `mcp.safari.check` is FDA-free (explicit free loopback port,
`GET /status`, `POST /session`; startup stderr not-configured/`--enable`/authentication or
`Allow remote automation` gate → disabled; session id → enabled; timeout/other → unknown; never
reads `~/Library/WebDriver/com.apple.Safari.plist`). Safari automation is user-enabled in Safari
Settings ▸ Advanced ▸ Show features for web developers + Developer ▸ Allow remote automation and
external agents, quit/reopen Safari; optional copy-only `/usr/bin/safaridriver --enable` pasted by
the user in Terminal (Anton-CU never opens Terminal, never runs `--enable`, no `sudo`/credentials).
Dashboard gets `safari-setup-dialog` (via `open-safari-setup`/toggle, `safari-automation-steps`,
`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`,
`close-safari-setup`, `safari-setup-done` → Restart Safari dialog); Browser bridge Safari card adds
`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`, 5 steps; screens
02/03/09 have no FDA row/control/note (`computer-apps.note.safari-automation` replaces the note,
`onboarding.note.permissions` drops FDA, `panel.restart-safari-dialog.body` updated).
`scripts/enable-safari-mcp.sh` rewritten no-FDA (explicit-port probe; interactive `enable` can run
`/usr/bin/safaridriver --enable`; no plist read/write). `RD-16` and
`R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place. Registry: **9 screens, 137 controls**
(01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**; measurements
02 560×683, 03 card 430×293 / guide 430×366, 04 scroll 701, 09 560×695 fits. Tests: workspace tests
pass; ShellKit **359 tests / 57 suites**; app **35 tests**; SwiftLint and SwiftFormat clean;
`gen-ui-registry --check` 9 screens / 137 controls + copy keys OK; `measure-mockups --check` 22
measurements match. `PR-16`/`RT161` superseded/closed; `RT162` (owner-run Safari Settings checkbox
verification on 27.4) remains open; earlier UI review findings (guide docking side, duplicate
dialogs, Accessibility copy, 27.4 Settings pane naming) remain open (not part of this change).
The `tcc-integration` lane is live on the
self-hosted `anton-tcc-arm64` runner `markmacmini-2` (online since 2026-12-27) and green on `main`
(CI run `52227710399`, push, head `edfed53`; PR #39 squash `edfed53`); `RT163` merged in `PR #41`
(squash `6ae4d01`; green `main` run `52232432635`); `O-13` and `OPEN-7` are
RESOLVED/CLOSED. Prior: **RE11 — UI contract conformance is DONE** (merged via PR #35, squash
`240b4ab`, 2026-12-26; PR-head run `52054322360`; branch
`topic/re11-ui-contract-conformance` deleted); the epic register was exhausted through RE1..RE11
before RE12/RE13 were registered (2026-12-27). **RE10 — Parity closure and 1.0 hardening is DONE** (merged
to `main` via PR #33
([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33)), squash `e6e56aa`,
2026-12-24; branch `topic/re10-parity-hardening` deleted; PR head `41398ce` with CI run 51523835574
`Gate success` green). See `## Cutover record (1.0)` below and the dated 2026-12-24 entry in
`docs/PROJECTPLAN.md` §7.4.

**2027-01-01 — `topic/permission-guide` branch state (Phases 0–5 complete; branch tip `f9f400d`
plus uncommitted working tree; not merged and not released).** The branch closes the four UI
review findings left open on 2026-12-31 and lands the Anton identity, own-code UI capture, and
CLI/MCP parity. Permission guide: a single floating guide docked 16 pt left or right of System
Settings inside the screen `visibleFrame` (top-aligned, never below; centered fallback); macOS
27.4 pane titles **System & App Protection Override** and **Screen & System Audio Recording**;
probe-first short-circuit when both required permissions are granted; user-started Accessibility →
Screen Recording transition; first-run launch shows the onboarding card only; the verification-only
`showPermissionGuideForVerification` path shows the guide without probing or opening Settings.
Full Disk Access is removed from the product (no FDA probe or `full_disk_access` field;
`mcp.safari.check` FDA-free; Safari automation user-enabled in Safari Settings; copy-only
`/usr/bin/safaridriver --enable` guidance; the app never opens Terminal, never runs `--enable`, no
`sudo`). Anton identity: Anton mark on the app icon, panel logo, status item, guide row and drag
source; screens 08/09 render no visible Proposal tag or policy line (`origin: proposal` metadata
kept); menu-bar icon chooser `choose-menu-bar-icon` removed and the `menu_bar_icon` wire field
retained/ignored. UI registry: **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16,
06=7, 07=8, 08=10, 09=12), **312 copy keys** (English only; superseding 137/319). Route geometry
(`Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04
560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08
560×639, 09 560×676; only 01, 04 and 05 overflow. Fixture `ui/panel-navigation.json` updated;
manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`;
`scripts/fixtures-verify.sh` OK (58 fixtures); `gen-ui-registry --check` OK; `measure-mockups
--check` 22 measurements match. Own-code capture: `WindowCapture.swift` in-process (`CALayer`
render, `cacheDisplay` fallback; no `/usr/sbin/screencapture`, no subprocess); verification hooks
`ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`,
`ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark`,
`ANTON_CU_CAPTURE_WINDOW`; `scripts/capture-app.sh` → `build/ui-captures/`;
`scripts/visual-conformance.sh` then `scripts/compare-ui-captures.swift` →
`build/ui-captures/report.md` (png/jpg/jpeg, Retina normalization, route 03 card/guide split,
route 07 top-left preview crop review-only, `--self-test`); latest live comparison **14 PASS
(deltas 11.1–19.9), 6 REVIEW, overall PASS**; service-backed guide data needs a Developer
ID-signed app (app-identity peer gate), unsigned local builds still capture non-service panels.
CLI: per-tool kebab-case subcommands mirroring the MCP tool names (24 in release: 20 invoke + 4
recording; 25 with `--features cu-service/debug-tap`), plus `session`, `service`, `mcp`, `update`;
global `--deadline-ms` (default 180000), `--attachment-dir`, `--json`; recording consent via TTY
prompt or `--consent`; `get_app_state` reports `screenshot: W×H px`; MCP tool results carry
additive `attachments` (including `data_base64`) when UDS returns attachments; `scripts/uds-probe.sh`
defaults fixed to `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`; no
`KIMI_CU_*` environment variables remain; update staging prefix `anton-cu-upgrade-`; `debug_tap`
prefix `/tmp/anton-cu-pidtap-`. Recorded branch verification: Rust workspace tests pass (default
and feature-on); Swift 60 app / 397 ShellKit tests pass; mockup Vitest passes. Open: `RT162`
(owner-run Safari Settings checkbox verification on 27.4); Swift view/glue coverage baselines
remain; branch not merged/released; `RT174`–`RT176` (`1.0.0`) pending owner tag go-ahead.
Superseded 2027-01-01: the branch merged to `main` via PR #56 (squash `d04a299`) and shipped in
`v1.0.0`; `RT174`–`RT176` are DONE, and the only open items are `RT162` and the owner-run
clean-host Homebrew install smoke of `1.0.0`.

Building **Anton-CU**: a Rust service (`cu-core`, `cu-macos`, `cu-service`) with a SwiftUI macOS
shell (`apps/AntonCU`). Architecture recovery and function-level decompilation are complete; the
0.7.10 recording-privacy, observation-state and `debug_tap` evidence was captured on 2026-12-14 and
feeds that build. **RE9 — Distribution & update is DONE** (merged to `main` via PR #31, squash
`68391f9`; branch `topic/re9-distribution-update` deleted; RT87–RT96 and RT122–RT133 landed; RT124
rehearsal recorded: run [51185494085](https://github.com/mbuckaway/anton-cu/actions/runs/51185494085)
green; CI run `51187486466` green on `c21283c` including `Gate success`). RE1 and RE2 are merged on
`main`; RE2 — Observation plane is **DONE** (merged via
PR #15, squash; branch `topic/re2-observation-plane` deleted; all 13 tasks landed). **RE1/RE2 audit
remediation is DONE** (merged via PR #17, squash; branch `topic/re1-re2-remediation` deleted): the
2026-12-16 supermoon audit (39 items) remediation phases 1–4 are on `main` — 945 tests in the
default nextest profile, 34 fixtures verified, RD-23/D-23 and RT11A added, CI-1 Swift line-budget
fix applied. **RE3 — Screenshots and attachments is DONE** (merged to `main` via PR #18, squash,
`1be4b58`; branch `topic/re3-screenshots` deleted): Phase 0 fixtures/evidence and RT29–RT34 are
complete — `cu-core` screenshot/attachment modules plus the `Capture` seam, `cu-macos::capture` with
ScreenCaptureKit/ImageIO bindings in the single `ffi` module, RT33 observation attachment wiring
(primary plus at most three extras), and the RT34 memory-only preview store with `preview.get`.
Verification on the merged branch: 1082 tests passed, 0 skipped; coverage 92.73% lines
(7184/7747) / 92.12% branches (958/1040); 34 fixtures verified; PARITY §6 reads 13/13 rows
(12 match + 1 fixed, `shot11`/`D-19`) with U-26/U-27/U-28 closed. **Golden-host real-SCK
conformance was executed 2026-12-17 and is GREEN** using the signed temp bundle
`ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened
runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok; display
2048x857 (`byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`); subregion 320x200
(`byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`); window 989x646 (`byte_length`
82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`); all `status: ok`; evidence and commands in
`docs/spikes/05-screencapturekit.md`. Auth-dialog masking remains proven by the TCC-free
seam/fixture test `shot06` (no live auth dialog used); the `tcc-integration` GitHub job remains
planned/not present (`O-13`) — superseded 2026-12-28: the lane landed in PR #39 (squash `edfed53`)
on the self-hosted `anton-tcc-arm64` runner `markmacmini-2` and is green on `main` in CI run
`52227710399`; `O-13`/`OPEN-7` closed. PR #18 merged to `main` via squash `1be4b58` with CI green on all 8
checks including `Gate success`; no RE3 work remains. **RE4 — Input plane is DONE** (merged to
`main` via PR #21; branch `topic/re4-input-plane` deleted; all 15 tasks `RT35`–`RT47` + `RT35A` +
`RT47A` landed). The 2026-12-15 documentation roll-in records the adopted golden host (`RD-20`)
and the macOS 27.3 permission decisions (`RD-21`, `RD-22`).

## Cutover record (1.0)

> **Status (2026-12-24): MERGED and DONE — PR #33
> ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33)), squash-merged to `main`
> on 2026-12-24 (2026-12-24T19:00:57Z), squash commit `e6e56aa`; branch
> `topic/re10-parity-hardening` deleted.** This is the product-level cutover record for RE10
> (OPEN-5 disposition: no separate `docs/CUTOVER.md`). It records the merged facts; every remaining
> release step below is explicitly marked as planned until the 1.0 tag is cut. **Superseded
> 2027-01-01: the 1.0 tag is cut — `v1.0.0` is released (annotated tag on `e107aa3`, `Release` run
> `53168611630` fully green, four assets; `O-18` closed, `RT174`–`RT176` DONE).**

**Parity gate summary.** `docs/PARITY.md` §Gate summary reads verbatim: "Ten matrices, 177 rows:
**144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`**." Every `fixed` row carries an `RD-n`, a
`D-nn` entry and a target regression test; all 57 fixtures verify (`bash scripts/fixtures-verify.sh`).
Matrix totals: 1) 36: 24/12/0/0 · 2) 7: 5/2/0/0 · 3) 28: 28/0/0/0 · 4) 8: 7/1/0/0 · 5) 19: 17/2/0/0 ·
6) 13: 12/1/0/0 · 7) 24: 18/6/0/0 · 8) 18: 14/4/0/0 · 9) 14: 12/2/0/0 · 10) 10: 7/3/0/0.

**RD / divergence index.** RD register `RD-1`…`RD-33` (`docs/ARCHITECTURE.md` §1.1); divergence
register `D-01`…`D-37` (`docs/PARITY.md` §Divergences). New in RE10: **RD-27** (golden-host drift
macOS 27.4 / 26D5036g over RD-20's 27.3 / 26C60; evidence `docs/spikes/25-golden-host-drift.md`),
**RD-28** (single-lease mutual exclusion, **D-31**), **RD-29…RD-33** (five input seams
U-31/U-33/U-51/U-52/U-53 with **D-32…D-36**; evidence `docs/spikes/26-input-seam-recovery.md` and
`docs/spikes/21-parity-audit-input.md`). D entries new in RE10: **D-26…D-29** (update matrix, RT98),
**D-30** (`recorderBundleID`, RT137), **D-31** (single-lease mutual exclusion, RT136), **D-32…D-36**
(five input seams, RT101). Existing key pointers retained: RD-17/D-22 (recording privacy and
`debug_tap` gate), RD-19/D-22 (`debug_tap` release gate), RD-20 (golden host), RD-21/RD-22 (macOS
27.3+ grant path), RD-23/D-23 (typed render errors), RD-24/D-24 (UDS deadline), RD-25/D-25
(approval policy), RD-26 (Swift line budget); D-01…D-25 unchanged; no id renumbered. Audit and
rehearsal records: `docs/spikes/19`–`26` (`19`–`23` audits, `24` rollback rehearsal PASS, `25`
golden-host drift, `26` input-seam recovery).

**Requirement coverage.** 110/110 active requirements are cited by at least one green test:
`R-01`…`R-121` plus `R-108A` (mapped to RE9 `RT132`/`RT133`); the two retired rows `R-47` and `R-76`
are excluded by design (`docs/REQUIREMENTS.md:205`; `docs/PROJECTPLAN.md` §5.7). No orphan or
multi-parent task.

**Release and rollback state.**

- RT105 rollback rehearsal: **PASS** — `docs/spikes/24-rollback-rehearsal.md` records the full host
  run: N 0.1.0 → N+1 0.1.1 apply via the real admin UDS + `anton-cu update`; forced-failure
  rollback restores the previous bundle, restarts the agent, reports typed `update_apply_failed`,
  keeps state intact and marks the interrupted recording `interrupted` (never `complete`);
  uninstall removes the agent and reinstall re-bootstraps it; side-by-side with KimiCU shares no
  bundle, label, socket, token, state directory or recordings root; cleanup. Three defects were
  found and fixed (fresh-install `notFound` registration, `BundleProgram`/`launchctl` and modern
  `bootout` code, post-bootout `kickstart` fallback to SMAppService register).
- Tag-driven GitHub release round-trip: **planned/unexercised until the 1.0 tag**
  (`docs/CI-AND-RELEASE.md` §11 O-18; RT124 `publish:false` rehearsal run 51185494085 proved
  `guard`/`build-sign` only). At the 1.0 tag `release.yml` runs `guard` → `build-sign` → `publish` →
  `round-trip` → `success`, publishing exactly four assets: `anton-cu-<version>-arm64.dmg`,
  `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`; no
  distribution `.zip`. Distribution is GitHub-only (GitHub Actions, `gh`, GitHub Releases, Homebrew
  cask `Casks/anton-cu.rb`). Superseded 2026-12-29: the tag-driven round-trip ran green on `v0.9.2`
  (`Release` run `52420555404`, fully green `guard` → `build-sign` → `publish` → `round-trip` →
  `Release success`, four assets on the non-prerelease release); `O-18` closes at the `v1.0.0` tag
  per `RT176`.
- `OPEN-7`: the `anton-tcc-arm64` `tcc-integration` lane was planned/not present, release-blocking
  per `docs/CI-AND-RELEASE.md` §8, not a merge gate — superseded 2026-12-28: the lane landed in
  PR #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since
  2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`) and is green on `main` (CI run
  `52227710399`, push, head `edfed53`); `O-13` and `OPEN-7` are RESOLVED/CLOSED. The lane remains
  a non-gate lane (not a `needs:` of `gate`).
- `SIGN-1` resolved (six signing secrets, both identity variables, combined `.p12`).

**1.0 release notes.** Release notes are generated from commit history at the tag
(`docs/CI-AND-RELEASE.md` §5.7: subjects since the previous tag on the tagged commit's history), so
the cutover record and the `README.md`/`STATUS.md` corrections must be in the history before the
tag. The 1.0 version bump is its own merged PR (`docs/CI-AND-RELEASE.md` §4.4) — not part of this
epic and never at tag time. Planned release step: after the 1.0 version bump PR lands, tag
`v1.0.0` on `origin/main`; `release.yml` publishes and round-trips the four assets. The tag-driven
GitHub release round-trip remains unexercised until that tag. Superseded 2026-12-29: exercised
green on `v0.9.2` (`Release` run `52420555404`); it runs again at the `v1.0.0` tag.

**Verification (local gate 2026-12-24 and PR #33 CI).** 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on, `--features cu-service/debug-tap`);
coverage 92.11% lines (30357/32958) / 90.58% branches (4248/4690), only `src/main.rs` excluded, on
`nightly-2026-12-01`; Swift 28 app / 236 ShellKit tests; `swiftformat --lint` 0/87;
`swiftlint --strict` 0 violations; `cargo deny check`, `cargo machete`,
`cargo hack check --rust-version --workspace`, `cargo doc` pass; 57 fixtures verify; UI
registry/copy keys OK; release-binary unsigned-override `strings`/`nm` = 0; no `debug_tap`
tap/feature markers in the default release binary; `todo!`/`unimplemented!`/`#[ignore]` scans clean.
PR head commit `41398ce` with PR-head CI run 51523835574 `Gate success` green; PR #33
squash-merged to `main` on 2026-12-24 (2026-12-24T19:00:57Z; squash commit `e6e56aa`; branch
`topic/re10-parity-hardening` deleted). Post-merge `main` CI run
[51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and static
checks`, `Swift shell` and `UI registry` are green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
(optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step was removed from `lint` and the optional
`core-linux` job was removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only
(no docs/rustdoc step, no `core-linux` job); the required check remains exactly `Gate success`.

## Current status (updated 2027-01-01)

- **2027-01-01 — `v1.0.0` released; RE12/RE13 DONE; `RT174`–`RT176` DONE; register exhausted.**
  PR #56 (permission guide, Anton identity, own-code capture, CLI/MCP parity, zero-FDA Safari
  automation) merged to `main` via squash `d04a299` (PR-head CI run `53161907436` green including
  `Gate success`); PR #57 bumped `0.9.3` → `1.0.0` (squash `e107aa3`; PR CI run `53164319860`
  green; `RT174` DONE); post-merge `main` CI run `53166668150` on `e107aa3` fully green (`Lint and
  static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate
  success` — the earlier push run `53164147546` on `d04a299` failed `TCC integration` only because
  the display was asleep, `no display`; a signed local run with `caffeinate -u` returned
  `status: ok`); tag `v1.0.0` (annotated, on `e107aa3`, pushed 2027-01-01) ran `Release` run
  `53168611630` fully green (`Release guard` → `Build and sign` → `Publish release` → `Round-trip
  verify` → `Release success`; `RT175` DONE); release `v1.0.0` is non-prerelease with exactly four
  assets — `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
  `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
  (2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
  `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B); cask PR #58 (`chore/cask-1.0.0`; CI run
  `53170216242` `action_required` → approved → green) squash-merged as `d15837d`, `Casks/anton-cu.rb`
  at `version "1.0.0"` with sha256 matching the `.pkg`. Post-release smoke (local): all four assets
  downloaded; `shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm` verified; DMG `spctl --assess --type
  open` accepted (Notarized Developer ID / Developer ID Application: MARK BUCKAWAY (XYXZZT45G4));
  PKG notarization trusted (Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4), expires
  2027-12-22) and `spctl --assess --type install` accepted; mounted DMG app
  `CFBundleShortVersionString` `1.0.0`, `anton-cu --version` `1.0.0`, `codesign` flags
  `0x10000(runtime)`. Recorded verification at the merged revision: Rust 4,908 default / 4,955
  feature-on tests, 92.11% lines / 90.66% branches; Swift 60 app / 399 ShellKit tests (coverage gate
  ≥90%); fixtures 58; Gate L1 312=312. The full record is the release entry at the top of
  `## Phase`. Residual owner-run items (not done): the clean-host Homebrew install smoke of `1.0.0`
  (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).
- **2027-01-01 — permission guide, Anton identity, CLI/MCP parity and own-code capture on
  `topic/permission-guide` (Phases 0–5 complete; branch tip `f9f400d` plus uncommitted working
  tree; not merged and not released; superseded 2027-01-01: merged via PR #56, squash `d04a299`,
  and shipped in `v1.0.0`).** The `## Phase` entry above carries the full record: guide
  docking side and macOS 27.4 pane naming, probe-first short-circuit, the verification-only guide
  path, the zero-FDA Safari setup, the Anton identity, UI registry **9 screens / 136 controls /
  312 copy keys** (English only; superseding 137/319), route heights (01 420×736 overflows 84; 02
  560×683; 03 430×367; 04 560×736 overflows 25; 05 560×736 overflows 243; 06 319×42; 07 320×278;
  08 560×639; 09 560×676), own-code capture with live visual conformance **14 PASS / 6 REVIEW,
  overall PASS**, and the per-tool CLI. Open: `RT162` (owner-run Safari Settings checkbox
  verification on 27.4); Swift view/glue coverage baselines; branch not merged/released;
  `RT174`–`RT176` (`1.0.0`) pending owner tag go-ahead — superseded 2027-01-01: `RT174`–`RT176`
  DONE and `v1.0.0` released.
- **2026-12-31 (counts superseded 2027-01-01 by the entry above: 136 controls / 312 copy keys) —
  zero-FDA Safari setup revision on `topic/permission-guide` (uncommitted working
  tree on top of `8d486e8`; owner-approved mockups; not merged and not released).** Full Disk
  Access is removed from the product: no FDA probe, no `needs_fda`, no `full_disk_access` field;
  `cu-macos::webdriver` (plist read/backup/write) deleted; `mcp.safari.enable` removed (frozen admin
  ops **16 = 11 + 5**: `mcp.safari.get`/`set`/`check`); `webdriver_plist_denied` and
  `safari_restart_required` removed. `mcp.safari.check` is FDA-free (explicit free loopback port,
  `GET /status`, `POST /session`; stderr not-configured/`--enable`/authentication or
  `Allow remote automation` gate → disabled, session id → enabled, timeout/other → unknown; never
  reads `~/Library/WebDriver/com.apple.Safari.plist`). Safari automation is user-enabled in Safari
  Settings ▸ Advanced ▸ Show features for web developers, then Developer ▸ Allow remote automation
  and external agents, quit Safari fully (⌘Q) and reopen; optional copy-only
  `/usr/bin/safaridriver --enable` pasted by the user in Terminal (Anton-CU never opens Terminal,
  never runs `--enable`, no `sudo`/credentials). Dashboard `safari-setup-dialog` via
  `open-safari-setup`/toggle with `safari-automation-steps`, `open-safari-settings`,
  `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`, `safari-setup-done` →
  Restart Safari dialog; Browser bridge Safari card adds `open-safari-settings`,
  `safari-driver-optional`, `copy-safaridriver-enable`, 5 steps; screens 02/03/09 have no FDA
  row/control/note (`computer-apps.note.safari-automation` replaces the note,
  `onboarding.note.permissions` drops FDA, `panel.restart-safari-dialog.body` updated).
  `scripts/enable-safari-mcp.sh` rewritten no-FDA (explicit-port probe; interactive `enable` can
  run `/usr/bin/safaridriver --enable`; no plist read/write). `RD-16` and
  `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place. Registry: **9 screens, 137
  controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**;
  measurements 02 560×683, 03 card 430×293 / guide 430×366, 04 scroll 701, 09 560×695 fits. Tests:
  workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests; SwiftLint and SwiftFormat
  clean; `gen-ui-registry --check` 9 screens / 137 controls + copy keys OK; `measure-mockups --check`
  22 measurements match. `PR-16`/`RT161` superseded/closed; `RT162` (owner-run Safari Settings
  checkbox verification on 27.4) remains open; earlier UI review findings (guide docking side,
  duplicate dialogs, Accessibility copy, 27.4 Settings pane naming) remain open — not part of this
  change. Review record: `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA round).
- **2026-12-29 — UI mockup rebuild in progress on `topic/ui-mockup-rebuild`.** The placeholder
  `ControlsListView` shell was replaced with the `DesignSystem` components, the AppKit
  `NSStatusItem` + `NSPanel` host, floating onboarding/preview surfaces, and rebuilt route views for
  all nine screens. Fixed the literal `v%@` footer, first-run onboarding retry, dashboard Copy
  setup, browser Chrome/Edge selection, agent state segments, status-item icon wiring, and panel
  anchoring. Verification is on the branch: ShellKit 261 tests, app 34 tests, design-system
  icon/asset checks, and `scripts/visual-conformance.sh` against the mockup screenshots (all panel
  surfaces PASS; preview state difference recorded REVIEW). The branch awaits its PR, CI, and
  owner install verification; `0.9.3` is a separate version-bump PR.
- **2026-12-29 — RE13 `RT172`/`RT173` DONE; `v0.9.2` released; owner install smoke pending.**
  `RT172` (version bumps) and `RT173` (tag, release run, cask PR, local verification) completed via
  fix-forward to `v0.9.2` (never a re-tag). Incident chain: PR #43 (squash `5eec573`) bumped
  `0.9.0`; tag `v0.9.0` on `5eec573` ran `Release` run `52403917163` — `guard`/`build-sign` green,
  four assets uploaded, then `publish` failed on a `gh release view ... --jq -r` invocation bug
  (`round-trip` skipped; `v0.9.0` marked pre-release per `CI-AND-RELEASE.md` §10); fix PR #44
  (squash `76b0823`). PR #45 (squash `ed7fcd0`) bumped `0.9.1`; tag `v0.9.1` on `ed7fcd0` ran
  `Release` run `52412061483` — `publish` failed at cask PR creation (`GitHub Actions is not
  permitted to create or approve pull requests`); repo setting `can_approve_pull_request_reviews:
  true` enabled (default workflow permissions stay read), attempt 2 `publish` green (cask PR #46)
  then `round-trip` failed on `gh release download` without `--repo` after `cd`; `v0.9.1` marked
  pre-release; PR #46 closed and its branch deleted; fix PR #47 (squash `3d5a6ba`). PR #48
  (squash `151e749`) bumped `0.9.2`; `main` CI run `52418503537` green (`Gate` +
  `tcc-integration`); tag `v0.9.2` on `151e749` ran `Release` run `52420555404` fully green
  (`guard` → `build-sign` → `publish` → `round-trip` → `Release success`): release `v0.9.2` is
  non-prerelease with exactly four assets — `anton-cu-0.9.2-arm64.dmg` (2,773,305 B, sha256
  `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`), `anton-cu-0.9.2-arm64.pkg`
  (2,235,629 B, sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`),
  `SHA256SUMS`, `SHA256SUMS.minisig`. Cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`) was
  `action_required` (bot-opened PR; CI run `52421926405`) and approved, `Gate success` green;
  squash-merged as `e683af1`; post-merge `main` CI run `52424170106` on `e683af1` is green
  (`Gate success` and `TCC integration` success); `main` `Casks/anton-cu.rb` reads
  `version "0.9.2"` and sha256 `2d34f007...` matching `SHA256SUMS`. Local verification passed:
  `minisign -Vm` verified,
  `shasum` both OK, `spctl` DMG accepted Notarized Developer ID / Developer ID Application,
  `pkgutil` notarization trusted / Developer ID Installer, `spctl` PKG accepted, mounted DMG app
  `CFBundleShortVersionString` `0.9.2` and binary `--version` `0.9.2`, hardened runtime. Pre-tag
  checks passed (6 secrets, 2 vars; signing keychain certs G2 not affected; `asc` account check
  still lists 2 legacy affected certs not used by signing). **Owner install/Homebrew smoke is
  pending** (owner installs/tests `0.9.2` next; cask/PKG install needs admin); `RT161`/`RT162`
  are on hold until the app is installed and verified by the owner; `RT174`–`RT176` (`1.0.0`)
  PENDING owner tag go-ahead. Supersedes the "next: tag `v0.9.2`" text in the 2026-12-28 entries.
  Superseded 2026-12-31: the zero-FDA Safari setup revision (uncommitted on `topic/permission-guide`)
  closes/supersedes `PR-16`/`RT161`; `RT162` remains the one open owner-run Safari Settings checkbox
  verification; registry 137 controls / 319 keys / 16 admin ops. Superseded 2027-01-01: `v1.0.0`
  released (`Release` run `53168611630`), `RT174`–`RT176` DONE, cask PR #58 squash `d15837d`.

- **2026-12-28 — RE12 Conformance closure is IN PROGRESS; the `tcc-integration` lane is live and
  green on `main`; `O-13`/`OPEN-7` are RESOLVED/CLOSED.** The self-hosted runner `markmacmini-2`
  is registered and online since 2026-12-27 (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`;
  v2.339.1 at `~/actions-runner`; user LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2`). Landed on `main`: PR #37 (squash `90be0fc`;
  `RT148` plan registration, RD-41 CI trim, `RT150`–`RT154` gap closures), PR #38 (squash `9c2bc79`;
  `RT156`–`RT159` golden-host live conformance proofs), PR #39 (squash `edfed53`; `RT155`
  `tcc-integration` lane on `anton-tcc-arm64`), and PR #40 (squash `142493e`;
  `DashboardRestartTests.hideDuringAwaitStopsSecondRequest` deflaked, `FakeRuntimeServer`
  `adminReplyGate` timing race). Pre-merge validation: `workflow_dispatch` run `52222684623` on
  branch head `c9bb2b9` green including the lane. First green lane run on `main`: CI run
  `52227710399` (push, head `edfed53`) — `lint`, `test`, `swift`, `ui-registry`, `Gate success` and
  TCC integration all success (steps T0–T7). `RT163` is DONE — merged in `PR #41` (squash `6ae4d01`,
  2026-12-28; branch `topic/re12-rt163-closeout`; green `main` run `52232432635` on `6ae4d01`);
  `O-13` and `OPEN-7` are RESOLVED/CLOSED. Superseded 2026-12-28: `RT160` and `RT164`–`RT171` are
  DONE in this closeout PR (`PR #42`, branch `topic/re12-rt160-rt171-closeout`) — RT06
  closed by disposition on the golden host, `RT164` Quit control (121 controls at that revision;
  01 dashboard 27; `CopyKeys` 313 then; superseded 2026-12-31: 130 controls / `CopyKeys` 318 at the
  permission-guide revision, then 137 controls / `CopyKeys` 319 at the zero-FDA Safari setup revision on
  `topic/permission-guide`; control `quit`, a11y
  `anton-cu.panel-dashboard.quit`, role button, action
  `host:quit`, copyKey `panel.quit`, VoiceOver label `Quit Anton-CU`), `RT165` HUD origin persisted
  in `UserDefaults` (`recordingHud.origin.x` / `recordingHud.origin.y`, restored clamped), `RT166`
  `RE6-O4` fallback (a) closed, `RT167` MIT `LICENSE` + `Cargo.toml` `license = "MIT"` + MIT SPDX
  headers (400 files), `RT168` Homebrew docs fixed (explicit-URL tap only), `RT169` docs truth
  sweep, `RT170` `fixtures/conformance/` vectors + `conformance_vectors_round_trip` (`cu-core`
  functional count 24), `RT171` `.gitignore` secret patterns (`*.p12`, `*.p8`, `*.pem`, `.env`,
  `.env.*`) and stale-ref prune; `RT161`/`RT162` remain PENDING owner-run (the agent session lacks
  Full Disk Access; procedure in `docs/runbooks/safari-automation.md`; rows in
  `docs/ui/UI-GAP-REGISTER.md` §4) — superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by
  the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari Settings checkbox
  verification; the failed `main` run `52055812800` on `240b4ab` is superseded
  by green `main` runs `52124309141` (`86cb91e`) and `52168596690` (`90be0fc`); verification on this
  branch: 4,914 Rust tests default / 4,961 feature-on, coverage 92.12% lines / 90.70% branches,
  Swift 34 app / 256 ShellKit tests, 58 manifest fixtures + 8 conformance vectors; RE13 0.9.0 →
  1.0.0 releases is PENDING (`docs/PROJECTPLAN.md` §7.4). `ci.yml` jobs remain `lint`, `test`,
  `swift`, `ui-registry`, `gate`, plus the non-gate `tcc-integration` lane on push/`workflow_dispatch`.

- **2026-12-27 — RE12 Conformance closure is IN PROGRESS; `RT149` merged and the CI trim (RD-41)
  rides in PR #37.** `RT149` (ShellKit fake-server fd-reuse race and HUD timer flake) is DONE —
  merged via PR #36 (squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race`
  deleted); post-merge `main` CI run `52124309141` green. `RT148` (plan registration) is on
  `topic/re12-plan-registration` (PR #37 open), with the 2026-12-27 CI trim (RD-41) riding in the
  same PR: the `cargo doc` step is removed from `lint` and the optional `core-linux` job is removed,
  so `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no docs/rustdoc step,
  no `core-linux` job) and the required check remains exactly `Gate success`. Host readiness probe
  passed: `capture-conformance` `status: ok`; `input-conformance` `overall: ok`, `accessibility` +
  `screen_recording` true; signing keychain unlocked. RE12 is IN PROGRESS (`RT150`–`RT171`
  pending) — superseded 2026-12-28: PR #37 merged as `90be0fc`; `RT148`–`RT159` and `RT163` are
  DONE (see the 2026-12-28 entry above); RE13 0.9.0 → 1.0.0 releases is PENDING
  (`docs/PROJECTPLAN.md` §7.4).

- **RE10 — Parity closure and 1.0 hardening is DONE** (merged to `main` via PR #33
  ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33)), squash `e6e56aa`,
  merged 2026-12-24 (2026-12-24T19:00:57Z); branch `topic/re10-parity-hardening` deleted): RT97–RT106
  and appended RT134–RT147 (14 tasks) landed; RT99–RT103 audit reports `docs/spikes/19`–`23` are
  committed; RT105 rollback rehearsal is PASS (`docs/spikes/24-rollback-rehearsal.md`); `PARITY.md`
  §Gate summary is 177 rows — 144 match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures;
  verification: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on,
  `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches
  (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests; D-01…D-37;
  RD-1…RD-33. PR head commit `41398ce` with PR-head CI run 51523835574 `Gate success` green.
  Post-merge `main` CI run
  [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and static
  checks`, `Swift shell` and `UI registry` are green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
  (optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
  `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate`
  only (no docs/rustdoc step). Honest residuals: the tag-driven GitHub release round-trip is
  unexercised until the 1.0 tag; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is
  planned/absent and release-blocking per `docs/CI-AND-RELEASE.md` §8, not a merge gate
  (superseded 2026-12-28: the lane landed in PR #39, squash `edfed53`, and is green on `main` in
  run `52227710399`; `OPEN-7`/`O-13` closed); the 1.0
  version bump remains its own PR
  (`docs/CI-AND-RELEASE.md` §4.4). **RE11 — UI contract conformance is DONE** (merged via PR #35,
  squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance`
  deleted; the post-merge `main` run `52055812800` on `240b4ab` was red on the ShellKit
  `FakeRuntimeServer` fd-reuse race, fixed by `RT149`, PR #36 squash `86cb91e`, green run
  `52124309141`); working branch `main`; the epic
  register is exhausted (all RE1..RE11 DONE); next: the separate 1.0 version-bump PR and the
  `v1.0.0` tag.

- **RE5 — Control surfaces is DONE**: merged to `main` via PR #24 (squash `30b2c6d`; branch
  `topic/re5-control-surfaces` deleted).
- **RE6 — Menu-bar app and onboarding is DONE** (merged to `main` via PR #25, squash `9649e73`;
  branch `topic/re6-menu-bar-app` deleted): all 19 tasks (`RT59`–`RT68`, `RT107`–`RT115`) landed
  plus the O-14 RE6 layout (`apps/AntonCU/project.yml`, `apps/AntonCU/Packages/ShellKit/`,
  `Sources/AntonCU/Resources/Localizable.xcstrings`), audit remediation and review closure —
  3,445 Rust tests, coverage 92.65% lines / 91.70% branches, 45 fixtures; Swift 7 app / 161
  ShellKit / 18 snapshot tests; production Swift 3,003 lines (within the ~3,000-line design goal,
  RD-3/RD-26/O-10; tracked in review, not a gate; tests excluded). `xcodegen generate` was not run
  locally (XcodeGen 2.49.1 not installed; validated by AppShellTests facts + review); RE9 owns the
  archive, `dist/` copy, signing and CI wiring. Next: RE8 — Record/replay.
- **RE7 — Lifecycle & install is DONE** (merged to `main` via PR #27, squash `3cb17a8`; branch
  `topic/re7-lifecycle-install` deleted): all seven tasks (`RT69`–`RT74`, `RT116`) landed — launch
  agent, single-instance lock and signal shutdown, permission runtime with OS-aware guide, Full Disk
  Access probe, desktop-access admission gate, first-launch bootstrap/uninstall, and the lifecycle
  gate suite, plus the RE6 shell defect fixes. Verification at merge: 3,733 Rust tests, coverage
  92.83% lines (23602/25426) / 91.48% branches (3233/3534), 45 fixtures; Swift 7 app / 181 ShellKit
  tests; CI green on `371547f` including `Gate success`. Parity rows `uds26`/`uds27`/`uds32`/`ui12`/
  `ui13`/`ui14`/`up08`/`up09` green. `OPEN-7` remains: the `tcc-integration` lane on
  `anton-tcc-arm64` is planned/not present (real-permission tests are release-blocking per
  `CI-AND-RELEASE.md` §8, not a merge blocker) — superseded 2026-12-28: the lane is live on
  runner `markmacmini-2` and green on `main` (run `52227710399`); `OPEN-7`/`O-13` closed.
  Next: RE8 — Record/replay.
- **RE9 — Distribution & update is DONE** (merged to `main` via PR #31, squash `68391f9`; branch
  `topic/re9-distribution-update` deleted): all 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`)
  landed — release assembly/signing/notarization (`scripts/release-macos.sh`,
  `scripts/release-negative.sh`, `release.yml`, `Casks/anton-cu.rb`), update engine/helper/fence/UI
  (`cu-core::update`, `cu-service::update`, `anton-cu update`), `settings.get`/`settings.set`,
  `update.check`/`update.prepare` (additive `staged:true`), three-press route-08 alignment and
  first-run registration, and the recording/maintenance activity lease with additive
  `ANTON_CU_RECORDING_MAINTENANCE_FD`. Verification at merge: 4,622 Rust tests passed, 0 skipped;
  coverage 92.20% lines (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded;
  49 fixtures; Swift 23 app / 227 ShellKit tests; CI run `51187486466` green on `c21283c` including
  `Gate success`. `PARITY.md` §10 `Update/**Total**` reads `7 match · 3 fixed · 0 mismatch · 0
  unverified` (`U-48` closed by RT131; `U-54` closed by `up10_update_ui_states`); the overall gate
  summary at the RE9 merge was 177 rows — 138 match · 28 fixed · 0 mismatch · 11 unverified (the 11
  residual rows belonged to Tools/Result/Input and were owned by RE10; all 11 are now closed — the
  current §Gate summary is 144 match · 33 fixed · 0 mismatch · 0 unverified); RT128's named Rec/MCP
  tests are green and
  `Rec/**`/`MCP/recording` stay `match`. RT124 release-rehearsal evidence is recorded:
  `workflow_dispatch` `publish:false` run [51185494085](https://github.com/mbuckaway/anton-cu/actions/runs/51185494085)
  (guard and build-sign green — signed/notarized/stapled DMG+PKG built and verified, negative
  harness passed; publish and round-trip skipped; `Release success` green); the tag-driven CI path
  has not been exercised (no tag cut). Distribution is GitHub-only: four assets (`.dmg`, required
  `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), Homebrew cask `Casks/anton-cu.rb`, README
  `## Install`. `OPEN-7` remains: the `anton-tcc-arm64` `tcc-integration` lane is planned/not
  present (real-permission tests are release-blocking per `CI-AND-RELEASE.md` §8, not a merge
  gate) — superseded 2026-12-28: the lane is live on runner `markmacmini-2` and green on `main`
  (run `52227710399`, head `edfed53`); `OPEN-7`/`O-13` closed. There is no docs gate: `ci.yml` has
  no docs job; `ui-registry`/`gate` run on `macos-15`;
  `core-linux` is optional/informational. Superseded 2026-12-27 (RD-41): the `cargo doc` step in
  `lint` and the optional `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`,
  `ui-registry`, `gate` only (no docs/rustdoc step). Next: RE10 — Parity closure and 1.0 hardening
  (now DONE — merged via PR #33, squash `e6e56aa`; see Current status).
- **RE8 — Record/replay is DONE** (merged to `main` via PR #29, squash `b6ffa50`; branch
  `topic/re8-record-replay` deleted): all 12 tasks (`RT75`–`RT86`) landed — the `cu-core::record`
  modules, `cu-service::recording`, `cu-macos::record`, the recording MCP tools and the ShellKit HUD.
  Verification at merge: 4,276 Rust tests, coverage 92.24% lines (27555/29873) / 91.12% branches
  (3918/4300), 48 fixtures; Swift 200 ShellKit / 22 app tests; CI run `50906671106` green on
  `8c1d323` including `Gate success`. `PARITY.md` §8 `Rec/**Total**` reads
  `14 match · 4 fixed · 0 mismatch · 0 unverified` (`U-37`…`U-42` closed) and §2 `MCP/recording`
  stays `match`; gate tests `rec01`–`rec14`/`rec16`–`rec18` Rust (`rec01`/`rec02` are grant-free
  integration tests), `rec15_hud_controls` and `ui06_recording_hud_route` Swift, and
  `mcp05_recording_tools_and_consent`. The same PR removed the CI docs gate and
  `scripts/check-docs.sh`, moved `ui-registry` and `gate` to `macos-15`, and made `core-linux`
  optional/informational. Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the
  optional `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`,
  `gate` only (no docs/rustdoc step). OPEN-7 is carried from RE7: no `anton-tcc-arm64` runner and no
  `tcc-integration` job in `ci.yml`; real-permission tests are release-blocking per
  `CI-AND-RELEASE.md` §8, not a merge gate — superseded 2026-12-28: runner `markmacmini-2` is
  online and the `tcc-integration` lane is in `ci.yml` (PR #39, squash `edfed53`), green on `main`
  in run `52227710399`; `OPEN-7`/`O-13` closed. Next: RE9 — Distribution & update (now DONE — merged
  via PR #31, squash `68391f9`; see Current status).
- **Swift line budget is a design goal (2026-12-20)**: the ~3,000-line budget (RD-3/RD-26/O-10) over
  production Swift sources only (`apps/AntonCU/Sources` + `apps/AntonCU/Packages/ShellKit/Sources`;
  tests excluded) is tracked in review and is not asserted by tests, CI or the local gate. The
  CI/local-gate assert and `LineBudgetTests` were removed.

## Delivery
- Released (2027-01-01): **`v1.0.0`** — PR #56 (permission guide, Anton identity, own-code capture,
  CLI/MCP parity, zero-FDA Safari automation) merged to `main` via squash `d04a299`; PR #57 bumped
  `0.9.3` → `1.0.0` (squash `e107aa3`; `RT174` DONE); post-merge `main` CI run `53166668150` on
  `e107aa3` fully green including `TCC integration`; tag `v1.0.0` (annotated, on `e107aa3`, pushed
  2027-01-01) ran `Release` run `53168611630` fully green (`Release guard` → `Build and sign` →
  `Publish release` → `Round-trip verify` → `Release success`; `RT175` DONE) with four assets —
  `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
  `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
  (2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
  `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B); cask PR #58 squash-merged as `d15837d`,
  `Casks/anton-cu.rb` at `version "1.0.0"` with sha256 matching the `.pkg`; post-release smoke
  passed (`shasum`, `minisign -Vm`, `spctl`/`pkgutil` notarization trusted, mounted DMG app and
  binary `1.0.0`, hardened runtime). RE12/RE13 DONE; `RT174`–`RT176` DONE; the epic register is
  exhausted. Residual owner-run items (not done): the clean-host Homebrew install smoke of `1.0.0`
  (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).
  `RT176` closeout is the records PR on `topic/re13-rt176-1-0-0-records`.
- Current work (2027-01-01): **permission guide, Anton identity, CLI/MCP parity and own-code capture
  on `topic/permission-guide`** (Phases 0–5 complete; branch tip `f9f400d` plus uncommitted working
  tree; not merged and not released; superseded 2027-01-01: merged via PR #56, squash `d04a299`,
  and shipped in `v1.0.0`). Guide docking left/right of System Settings inside the
  visible frame (never below), macOS 27.4 pane titles **System & App Protection Override** and
  **Screen & System Audio Recording**, probe-first short-circuit, verification-only
  `showPermissionGuideForVerification`, zero-FDA Safari setup, Anton identity (removed
  `choose-menu-bar-icon`; Proposal tags removed from 08/09 with origin metadata kept), registry
  **9 screens / 136 controls / 312 copy keys**, route heights (only 01, 04, 05 overflow), own-code
  `WindowCapture.swift` capture and visual conformance **14 PASS / 6 REVIEW overall PASS**, per-tool
  CLI (24 release / 25 debug-tap) with additive MCP `attachments`. See the `## Phase` and
  `## Current status` entries above and `docs/REVIEW-FINDINGS.md` 2027-01-01. Open: `RT162`
  (owner-run Safari Settings checkbox verification on 27.4); Swift view/glue coverage baselines;
  branch not merged/released; `RT174`–`RT176` (`1.0.0`) pending owner tag go-ahead — superseded
  2027-01-01: `RT174`–`RT176` DONE and `v1.0.0` released.
- Branch: `main` (RE11 — UI contract conformance merged via PR #35, squash `240b4ab`, 2026-12-26; branch
  `topic/re11-ui-contract-conformance` deleted; RE10 — Parity closure and 1.0 hardening merged via PR #33, squash `e6e56aa`,
  merged 2026-12-24; branch `topic/re10-parity-hardening` deleted; RE9 — Distribution & update merged via PR #31, squash `68391f9`, branch
  `topic/re9-distribution-update` deleted; RE8 — Record/replay merged via PR #29, squash `b6ffa50`,
  branch
  `topic/re8-record-replay` deleted; RE7 — Lifecycle & install merged via PR #27, squash `3cb17a8`,
  branch `topic/re7-lifecycle-install` deleted; RE6 — Menu-bar app and onboarding merged via PR #25, squash
  `9649e73`, branch `topic/re6-menu-bar-app` deleted; RE5 — Control surfaces merged via PR #24,
  squash `30b2c6d`, branch `topic/re5-control-surfaces` deleted; RE4 — Input plane merged via
  PR #21, branch `topic/re4-input-plane` deleted; RE3 — Screenshots and attachments merged via
  PR #18, squash `1be4b58`, branch `topic/re3-screenshots` deleted; RE2 merged via PR #15, squash;
  RE1/RE2 remediation merged via PR #17, squash; branch `topic/re2-observation-plane` deleted; RE1
  merged via PR #14). Working branch: `main` — **RE11 — UI contract conformance is DONE** (merged
  via PR #35, squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch
  `topic/re11-ui-contract-conformance` deleted); the epic register is
  exhausted (all RE1..RE11 DONE); next: the separate 1.0 version-bump PR and the `v1.0.0` tag
  (superseded 2026-12-27: the register extends with RE12/RE13; the release path is the v0.9.0
  rehearsal release then v1.0.0 — see the 2026-12-28 `Current status` entry).
- Current work (2026-12-31): **zero-FDA Safari setup revision on `topic/permission-guide`**
  (uncommitted working tree on top of `8d486e8`; owner-approved mockups; not merged and not
  released) — Full Disk Access removed (no FDA probe/`needs_fda`/`full_disk_access`/`webdriver.rs`/
  `mcp.safari.enable`/`webdriver_plist_denied`/`safari_restart_required`), frozen admin ops **16
  (11 + 5)**, FDA-free `mcp.safari.check`, user-enabled Safari automation with the Dashboard
  `safari-setup-dialog` and optional copy-only `/usr/bin/safaridriver --enable`, registry **137
  controls / 319 copy keys**; `PR-16`/`RT161` superseded/closed, `RT162` open owner-run; earlier
  UI review findings (docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) remain
  open. Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests; SwiftLint
  and SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK; `measure-mockups
  --check` 22 measurements match. See the top `Current status` entry and `docs/REVIEW-FINDINGS.md`
  2026-12-31 (zero-FDA round).
- Current work (2026-12-28): **RE12 — Conformance closure is IN PROGRESS** — `RT148`–`RT160` and
  `RT163`–`RT171` DONE (`RT160`/`RT164`–`RT171` in `PR #42`, branch
  `topic/re12-rt160-rt171-closeout`; `RT161`/`RT162` PENDING owner-run at that revision — superseded
  2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162`
  remains open owner-run). Landed on `main`: PR #36
  (squash `86cb91e`; `RT149`), PR #37 (squash `90be0fc`; `RT148`, RD-41 CI trim, `RT150`–`RT154`),
  PR #38 (squash `9c2bc79`; `RT156`–`RT159`), PR #39 (squash `edfed53`; `RT155` `tcc-integration`
  lane), PR #40 (squash `142493e`; `DashboardRestartTests` deflake), PR #41 (squash `6ae4d01`;
  `RT163` closeout); the `tcc-integration` lane is live on self-hosted `anton-tcc-arm64` runner
  `markmacmini-2` and green on `main` (CI run `52227710399`, head `edfed53`; run `52232432635`, head
  `6ae4d01`); green `main` runs `52124309141` (`86cb91e`) and `52168596690` (`90be0fc`) supersede the
  failed run `52055812800` on `240b4ab`; `O-13`/`OPEN-7` RESOLVED/CLOSED; verification: 4,914 Rust
  tests default / 4,961 feature-on, coverage 92.12% lines / 90.70% branches, Swift 34 app / 256
  ShellKit tests, 58 manifest fixtures + 8 conformance vectors; `RT167` MIT `LICENSE`,
  `Cargo.toml` `license = "MIT"` and MIT SPDX headers (400 files), `RT168` Homebrew docs fixed,
  `RT170` `fixtures/conformance/`; RE13 0.9.0 → 1.0.0 releases PENDING.
- Prior: **RE10 — Parity closure and 1.0 hardening is DONE** (merged to `main` via PR #33
  ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33)), squash `e6e56aa`,
  merged 2026-12-24 (2026-12-24T19:00:57Z); branch `topic/re10-parity-hardening` deleted):
  RT97–RT106 and appended RT134–RT147 (14 tasks) landed; RT99–RT103 audit reports `docs/spikes/19`–`23`
  are committed; RT105 rollback rehearsal is PASS (`docs/spikes/24-rollback-rehearsal.md`); `PARITY.md`
  §Gate summary is 177 rows — 144 match · 33 fixed · 0 mismatch · 0 unverified; 57 fixtures;
  verification: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on,
  `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches
  (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests;
  `swiftformat --lint` 0/87; `swiftlint --strict` 0 violations; `cargo deny check`,
  `cargo machete`, `cargo hack check --rust-version --workspace`, `cargo doc` pass; 57 fixtures
  verify; UI registry/copy keys OK; release-binary unsigned-override `strings`/`nm` = 0; no
  `debug_tap` tap/feature markers in the default release binary; `todo!`/`unimplemented!`/`#[ignore]`
  scans clean; D-01…D-37; RD-1…RD-33. PR head commit `41398ce` with PR-head CI run 51523835574
  `Gate success` green. Post-merge `main` CI run
  [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and static
  checks`, `Swift shell` and `UI registry` are green; `Tests and coverage` completed `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design
  (optional/informational job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
  `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate`
  only (no docs/rustdoc step). Honest residuals: the tag-driven GitHub release round-trip is
  unexercised until the 1.0 tag; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is
  planned/absent and release-blocking per `docs/CI-AND-RELEASE.md` §8, not a merge gate
  (superseded 2026-12-28: the lane landed in PR #39, squash `edfed53`, and is green on `main` in
  run `52227710399`; `OPEN-7`/`O-13` closed); the 1.0
  version bump remains its own PR
  (`docs/CI-AND-RELEASE.md` §4.4). **RE11 — UI contract conformance is DONE** (merged via PR #35,
  squash `240b4ab`, 2026-12-26; PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance`
  deleted; the post-merge `main` run `52055812800` on `240b4ab` was red on the ShellKit
  `FakeRuntimeServer` fd-reuse race, fixed by `RT149`, PR #36 squash `86cb91e`, green run
  `52124309141`); working branch `main`; the epic
  register is exhausted (all RE1..RE11 DONE); next: the separate 1.0 version-bump PR and the
  `v1.0.0` tag.
- Prior: RE9 DONE (PR #31, squash `68391f9`; `topic/re9-distribution-update` deleted; 4,622 Rust
  tests, 92.20% lines / 90.75% branches, 49 fixtures; Swift 23 app / 227 ShellKit; CI run
  `51187486466` green on `c21283c` including `Gate success`; `Update/**Total**` 7 match · 3 fixed ·
  0 mismatch · 0 unverified; RT124 rehearsal run 51185494085 green with publish/round-trip skipped;
  distribution GitHub-only with four assets, `Casks/anton-cu.rb` and README `## Install`); RE8 DONE
  (PR #29, squash `b6ffa50`; 4,276 Rust tests, 92.24% lines / 91.12% branches, 48 fixtures; Swift
  200 ShellKit / 22 app tests; `Rec/**Total**` 14 match · 4 fixed · 0 mismatch · 0 unverified); RE7
  DONE (PR #27, squash `3cb17a8`); RE6 DONE (PR #25, squash `9649e73`); RE5 DONE (PR #24, squash
  `30b2c6d`); RE4 DONE (PR #21); RE3 DONE (PR #18, squash `1be4b58`; golden-host real-SCK
  conformance green 2026-12-17).
- Prior: `topic/epic-prompt-gaps` / PR https://github.com/mbuckaway/anton-cu/pull/13; PR
  https://github.com/mbuckaway/anton-cu/pull/11 (UI contract, diagrams).

## Non-goals — do not implement

- Telemetry / analytics / event upload. The original protocol is documented in
  `telemetry/DATA-SENT.md` (summary) and `telemetry/PROTOCOL.md` (full protocol) for a
  separate program only. Do not add it to the rewrite.

## Resolved — fine-grained permissions (user-requested)

- Resolved 2026-12-15 by `RD-21` and `RD-22`. On macOS 27.3 the legacy Accessibility pane is
  assistive-technology-only and app-control grants live under Privacy & Security → System & App
  Protection Override. Below macOS 27.3 the guide opens Accessibility; on macOS 27.3 and later it
  opens the override pane with `+` → **Choose App** per-app scoping for the signed Anton-CU app. The
  broad machine-wide override is forbidden as a product path. Implementation is tracked in RE6
  `RT63` (OS-aware onboarding copy and guide variant) and RE7 `RT71` (service guide routing,
  golden-host pane verification and `Q15` fallback with a Privacy and Security root fallback;
  superseded 2026-12-31: Q15 re-resolved with the modern `Privacy_Accessibility` extension deep
  link, `override_pane_verified: true`, pane `system_app_protection_override` on 27.3+). See
  `docs/runbooks/permissions-and-tcc.md` §1a, `docs/DESIGN.md` Q15 and
  `docs/ui/UI-GAP-REGISTER.md` §4.

## Done
- [x] Cloned `morluto/rea` and ran REA v7.0.0 under Node 24.
- [x] Installed **r2ghidra** (`r2pm -ci r2ghidra`) and **Ghidra 12.2** (+ `openjdk@25`); REA reports Ghidra `available: true`.
- [x] Binary identity, signature, hardening, segments, dependencies.
- [x] Module/class map (13 Swift modules, 240 ObjC classes; historical 0.7.6 study) and the
      **21-tool** MCP surface at 0.7.10 (18 tools at the historical study).
- [x] Exact `KimiCU-UDS-1` schema (field-level), re-pinned to 0.7.10 →
      `artifacts/kimicu-uds-protocol.json`.
- [x] Decompiled (r2ghidra, historical 0.7.6): XPC accept/peer check, MCP stdio loop,
      `RecordFilter.disposition`, `CUInstallation.socketPath`,
      `DesktopAccessSettings.read`, `SkyLight.activateProcessNoRaise/postEventToPid`,
      `PermissionFlow.guide`, `RuntimeSocketServer.start/init`, `KeycodeTextTyping.segments`.
- [x] Docs: `docs/KIMICU-HOW-IT-WORKS.md`, `docs/REA-FINDINGS.md`.
- [x] Workspace created at `~/src/anton-cu` with artifacts consolidated.

## Done (Ghidra)
- [x] Ghidra headless analysis works: 40-min deadline, checkpoint dir, 8 GB JVM heap.
- [x] Decompiled `ToolRouter.run` (0x1004077b8), `_run` (0x1004069cc),
      `runRecorded` (0x100407a28), `runAdmitted` (0x100408588), and
      `ToolName.init(rawValue:)` (0x10041d410, 18 cases — historical 0.7.6) →
      `docs/re/ghidra/toolrouter-*.c`.
- [x] Recovered the `ToolRouter` helper surface (click verification, scroll, type text,
      Finder Go-To/native panels, Chromium paths, window selection, key batches).
- [x] Decompiled `AxSnapshot.renderAppState` (0x10005cf44) →
      `docs/re/ghidra/ax-renderAppState.c` (72k chars), and extracted its output format and
      constants into `docs/re/notes/render-app-state-behavior.md`.

## Done (UI contract)
- [x] Control spec at **136 controls** over nine screens: 01=35, 02=9, 03=17, 04=22, 05=16, 06=7,
      07=8, 08=10, 09=12 (`mockups/src/screens/control-spec.json`; `CopyKeys` **312**, English only;
      the Anton identity revision on `topic/permission-guide` removed the `choose-menu-bar-icon`
      control and five menu-bar-icon keys, removed the visible Proposal tags/notes on 08/09 while
      keeping `origin: proposal` metadata, and added the Screen Recording guide-title key
      `onboarding.guide.screen-recording`, superseding the 137-control / 319-key zero-FDA snapshot,
      the earlier 130-control permission-guide snapshot and the 120-control snapshot).
- [x] `docs/ui/` build contract written: the ten-document set (README, UI-INVENTORY, UI-DATA-MAP,
      UI-BEHAVIOUR, UI-DESIGN-SYSTEM, UI-COPY-DECK, UI-GEOMETRY, UI-LOCALISATION, UI-GAP-REGISTER,
      UI-PLATFORM-SEAM).
- [x] Mockup geometry recorded (`docs/ui/ui-measurements.json`, `docs/ui/UI-GEOMETRY.md`) with a
      `scripts/measure-mockups.mjs --check` gate.
- [x] Runbook written: `docs/runbooks/mockups-to-mac-app.md` (frozen mockups → signed Mac app).
- [x] UI docs wired into ARCHITECTURE, DESIGN, PROJECTPLAN and every epic sheet/prompt; RE11
      (UI contract conformance) added; the references were verified during review (the automated
      docs check was removed 2026-12-21).
- [x] Epic-prompt review closed: gate commands, entry conditions, writer ownership, counts and the
      Safari containment rule aligned; round recorded in `docs/REVIEW-FINDINGS.md`; PR #13.

## Done (deep decompilation — historical 0.7.6)
- [x] Recovered the `dispatch` (0x10040927c) Swift enum jump table at `0x10056bc10`
      (u16 offsets x4 from `0x10040bb9c`) and `ToolName.rawValue` at `0x10056bec0`
      (u8 offsets x4 from `0x10040e03c`). Full tag→tool→handler map in
      `artifacts/tool-dispatch-table.json` (re-pinned to 0.7.10). Ghidra 12.2 still cannot
      decompile either switch (`ghidra-10154`), but the tables are now known exactly.
- [x] Decompiled all 18 tool handlers of the historical build plus
      `ServiceHandler.performWithContext` (0x1002e3b20), `Screenshot.capture` (0x100204524),
      `AxSnapshot.renderNodePage` (0x10005fb98), and the `renderAppState` behaviour. Pseudocode
      in `docs/re/pdg/`, per-tool analysis in `docs/re/notes/` (60 files). The 0.7.10 build adds
      three system-state tools; their handlers land in `RT17A` (`RE2`).
- [x] Re-pinned the embedded MCP contract to the 0.7.10 build: 21 tools in
      `artifacts/tool-schemas.json` (`schemas`, `native`, `aliases`), matching the live catalog.
      The original extraction from `__cstring` 0x10058ca60 (18 tools, 28,852 bytes) is historical.
- [x] New facts: default request deadline 180 s; `control_panel.open` /
      `control_panel.open_bu` pseudo-tools; runtime socket 15 s watchdog and 2 s
      stalled-client drop.
- [x] Second layer decompiled (23 more functions): the full UDS connection state machine
      (`RuntimeSocketConnection.handle/readAvailable/init/send/sendResult/completeDeadline/
      recordInterruption/close`), `RuntimeSocketServer.acceptConnections/armAcceptSource/
      armWatchdog`, `RuntimePeerPolicy.fromEnvironment/peerAuditToken`,
      `BurstContextPolicy.decide/ttlMilliseconds`, `PermissionFlow.ensure`,
      `LiveAXProvider.attrs`, `AXTree.buildNodes`, `SystemAXReader.read`,
      `ToolName.allCases`, `ToolExecutionGate.enqueueMaintenance`, `ScreenshotAnchorStore.anchor`.
      Notes in `docs/re/notes/uds-*.md`, `peer-policy-*.md`, `ax-*.md`, etc.
- [x] UDS wire details now exact: 4-byte LE length prefix, 8 MiB body cap, 64 KiB recv,
      `MSG_DONTWAIT` send with 200 × 10 ms `EAGAIN` retries; `hello`/`finish_cell`/`cancel`/
      `invoke`; 14-key capability map; approval exempt for `list_apps`/`get_app_state`;
      error codes `unauthorized|invalid_request|invalid_menu_owner|duplicate_request|
      request_not_found|deadline_exceeded|approval_required|cancelled`.
- [x] Board finished: admission gate, `ObservedSnapshotStore` (60 s page TTL),
      `PendingEditorWrites` decision ladder, `ContextMenuRecovery` (2.5 s, annotated-session
      tap, `AXRaise` restore), and `RuntimeMenuOwners` (72-char token, no TTL).

## Done (0.7.10 privacy and control-surface captures — 2026-12-14)
- [x] **B-8 / RD-17 — recording privacy recovered.** `RecordFilter.disposition` constants and
      `[class:2][payload:6]` encoding (bits 6–7 decoded by `reason.getter`; constants `0x00`/`0x01`/
      `0x02`/`0x43`/`0x80`; reflection names and five suppression strings), the 14-rule redactor table
      with seven replacement tokens and validators, and the secure-input no-text rule. Fixtures:
      `fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json` (captured
      2026-12-14); RE8 pins the target tests: `rec07` → `RT79`, `rec09` → `RT80`, `rec10` → `RT80`.
- [x] **B-1 / RD-18 — MCP observation-state tracker recovered.** `ServiceIPC.ObservationStateTracker`
      defaults to 128 entries keyed by Surface, with `nextRevision`, `NSLock`, `sessionID`, and
      oldest-revision eviction after insert. Fixture: `mcp/observation-state-bound.json` (captured
      2026-12-14); RE5 `RT55` pins the target test.
- [x] **B-5 / RD-19 / D-22 — `debug_tap` release-gated.** Release-disabled behind the `debug-tap`
      Cargo feature with no environment override; absent from the release method list. Fixture:
      `input/debug-tap-availability.json` (captured 2026-12-14); `in18` is `fixed`, U-34 retired, RT97
      implements.
- [x] **uds05 / uds10 rows flipped `match`, U-01 / U-03 retired.**
      `test_uds05_capture_matches_the_eagain_budget` and
      `test_uds10_capture_matches_the_token_compare` read the committed `uds/send-eagain-budget.json`
      and `uds/hello-token-compare.json` fixtures.
- [x] **O-4 / O-5 / O-7 closed.** `ci.yml` installs checksum-verified SwiftLint 0.65.1 and SwiftFormat
      0.64.7 and asserts both versions; Xcode/Node image defaults are printed in the `swift` and
      `ui-registry` jobs. Branch protection on `main`: required check `Gate success` (strict),
      `enforce_admins` true (no bypass), 0 approving reviews, force pushes and deletions off (verified
      2026-12-14 via the protection API).

## Done — RE1 walking skeleton
- [x] Live UDS probe succeeded with an unsigned same-user client: `hello` returned
      `runtime_version 0.7.10`, 21 methods in enum order, 14 capabilities, and
      `service_identity` = binary SHA-256; `requires_approval_token` was false. The earlier
      0.7.6 probe's `list_apps` (6 apps plus timing fields) is historical. Recorded in
      `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json` and `artifacts/kimicu-uds-protocol.json`.
- [x] Oracle re-pinned to KimiCU 0.7.10 (sha256 `30185f52…7398`); captures pinned under
      `fixtures/kimicu-0.7.10/` with `manifest.json`; `RT16A` added to `RE1` for the 21-tool
      contract.
- [x] `RT17A` added to `RE2` for `subscribe_system_state`, `get_system_state` and
      `unsubscribe_system_state`.
- [x] **RE1 — walking skeleton** on `topic/re1-walking-skeleton`: Cargo workspace and Swift
      package; `FrameCodec`, hello/invoke/`list_apps`; UDS bind/accept/send; shell status card;
      Phase-0 spike records and `scripts/fixtures-verify.sh`; CI `Gate success` aggregator all
      landed; merged to `main` via PR #14 with `Gate success` green; branch deleted.

## Done — RE2 observation plane (merged via PR #15)
- [x] `RT17`, `RT17A`, `RT18`–`RT28` landed on `topic/re2-observation-plane`:
      frozen 21-tool catalog/schemas/aliases/pseudo-tools; traversal bounds, AX reader, renderer,
      snapshot store/pinning, 60 s page lease/paging, binding refusal; `list_windows`, `get_window`,
      `get_app_state`, `get_window_state`, `launch_app`, `activate_window`; the three system-state
      subscription tools; and the observation conformance suite.
- [x] Verification: 746 tests green, 30 fixtures verified (`scripts/fixtures-verify.sh`), coverage
      96.58% lines / 95.31% branches (4560/618), above the ≥90% line and ≥90% branch floor. No
      `#[ignore]`, no filter.
- [x] Golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() ==
      true`; no secrets recorded) recorded in `docs/spikes/17-observation-plane.md` on the adopted
      golden host (macOS 27.3 arm64; signed harness granted under System & App Protection Override);
      real-AX conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job
      (superseded 2026-12-27/28: `RT157` real-AX conformance PASS; the `tcc-integration` lane
      landed in PR #39, squash `edfed53`, and is green on `main` in run `52227710399`).
- [x] PR #15 opened with `Gate success` green on the PR head; squash-merged; branch
      `topic/re2-observation-plane` deleted.

## Done — remediation on `topic/re1-re2-remediation` (2026-12-16) — merged via PR #17
- [x] 2026-12-16 supermoon audit (39 items); remediation phases 1–4 are done and merged via PR #17
      (`2ef6490`).
- [x] **RD-23 / D-23 typed render errors:** `RenderError::NegativeOffset`/`NegativeLimit` replace
      the source Swift trap; `ax09`/`ax16` are `fixed`; fixture `ax/render-node-page.json` carries
      `target_divergence` and its manifest hash was refreshed; RE2 sheet/prompt and spike 17 updated.
- [x] **RT11A shared response cap and envelope hydration:** `prepare` and `ResultEnvelope`
      hydration landed; `uds06` is `match`, U-02 retired; parity counts before RE3 baseline: 120
      match / 25 fixed / 32 unverified; `docs/spikes/14-uds-probe.md` and `00-README.md` updated.
- [x] **CI-1 Swift line-budget fix:** all scans exclude `*/.build/*` (CI step 9, §9 local gate,
      runbook, every epic sheet/prompt, `UI-DATA-MAP.md`); local scan is 2,415 lines. (Superseded
      2026-12-20: the line-budget gate and `LineBudgetTests` were removed; the ~3,000-line budget is
      a design goal tracked in review.) A local-only PARITY selector check is documented in
      `docs/CI-AND-RELEASE.md` §9 and runbook §3.
- [x] Phase 4 observation-plane PARITY rationale/evidence updated (page lease wiring,
      `ax_filter`/`view`, withheld warning, failure/image empty-value keys, `ax/scaling-4000.json`,
      `ax19` window sub-case, service-boundary test); 34 fixtures verified (31 at PR #17 merge; 3
      RE3 static screenshot fixtures added on `topic/re3-screenshots`) and 945 tests listed.
- [x] Verification: `scripts/fixtures-verify.sh` 0 (34 fixtures),
      `scripts/fixtures-verify-selftest.sh` 0, `node scripts/gen-ui-registry.mjs --check` 0.

## Done — RE3 merged to `main` via PR #18 (2026-12-16/17; squash `1be4b58`)
- [x] Phase 0: three static 0.7.10 screenshot fixtures captured and hashed
      (`screenshots/jpeg-encode.json`, `pixel-payload.json`, `lease-pool.json`); grant transition
      recorded in `docs/spikes/05-screencapturekit.md` on signed harness
      `ca.buckaway.anton-cu.harness`; RE3 sheet/prompt amended for resolved decisions and golden-host
      conformance; PARITY §6 baseline correction (10 prefilled rows reset to `unverified`).
- [x] RT29–RT34 landed on `topic/re3-screenshots`: `cu-core/src/screenshot.rs`
      (`CaptureMode`/`ScreenshotRequest`/`CaptureError`/`CaptureResult`, `ScreenshotDetail`) and the
      `Capture` trait seam in `platform.rs`; `cu-macos/src/capture/{mod,mode,query,geometry,stream,pool,mask,encode,system}.rs`
      with real ScreenCaptureKit ObjC runtime wrappers and ImageIO/CoreGraphics bindings in the
      single unsafe module `cu-macos/src/ffi.rs` (`objc2 = "=0.6.5"`, `block2 = "=0.6.2"`);
      `cu-core/src/attachment.rs` five source keys plus RD-12 `sha256` over decoded bytes,
      re-exported from `uds/response.rs` with the shared 8 MiB cap unchanged; RT33 capture seam in
      `RunContext`/`HandlerPlatform` and `get_app_state`/`get_window_state` attachment wiring
      (primary plus at most three extras; `mode: "ax"` attaches nothing); RT34 `cu-service/src/lib.rs`
      + `admin.rs` memory-only `PreviewStore` and `preview.get` admin op with app-identity gate and
      `live`/`waiting`/`unavailable` mapping. All unsafe stays in `ffi.rs`; no telemetry/network and
      no image persistence or logging.
- [x] Branch includes `origin/main` via a clean merge commit; verification on the merged branch:
      default nextest run 1082 tests passed, 0 skipped; coverage on the canonical nightly command
      92.73% lines (7184/7747) / 92.12% branches (958/1040); 34 fixtures verified; all 13
      `shot::shot*` selectors plus `rt33_observation_attachments` and `rt34_preview_frame_store`
      present in the default run; PARITY §6 13/13 rows (12 match, 1 fixed) with U-26/U-27/U-28
      closed.
- [x] Golden-host real-SCK conformance executed 2026-12-17 and **GREEN** with the signed temp
      bundle `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY
      (XYXZZT45G4), hardened runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices):
      preflight ok; display 2048x857, `byte_length` 30942, `is_blank=false`,
      `fnv1a64=5c1557113738f319`; subregion 320x200, `byte_length` 1884, `is_blank=true`,
      `fnv1a64=bb14c02b99e4c50c`; window 989x646, `byte_length` 82242, `is_blank=false`,
      `fnv1a64=111a1ee2ac7f60a2`; all `status: ok`; commands and `codesign` evidence in
      `docs/spikes/05-screencapturekit.md` (no image bytes printed/persisted). Honest scope:
      auth-dialog masking remains proven by the TCC-free seam/fixture test `shot06` (no live auth
      dialog used); the `tcc-integration` GitHub job remains planned/not present (O-13)
      — superseded 2026-12-28: the lane landed in PR #39 (squash `edfed53`) on runner
      `markmacmini-2` and is green on `main` in run `52227710399`; `O-13`/`OPEN-7` closed; the
      leased-window path still tracks the pool lease around single-shot `SCScreenshotManager`
      (not full leased `SCStream`); `PreviewStore` is shared across connections but the RT34
      fake-session seam remains until RE8; the admin gate seam remains RE5 `RT53`.
- [x] RE3 PR #18 merged to `main` via squash `1be4b58` (CI green on all 8 checks including
      `Gate success`; branch `topic/re3-screenshots` deleted locally and on the remote; see
      `docs/epic-task-sheets/RE3-screenshots.md`).

## Done — RE4 input plane (merged via PR #21)
- [x] 15 tasks (`RT35`–`RT47` + `RT35A` + `RT47A`) landed on `topic/re4-input-plane`: pid-scoped
      `CGEventPostToPid` delivery, SkyLight `dlopen`/`dlsym` bundle and signed keyboard (RT35);
      `OkResult` + `res01`/`res02` (RT35A); preflight, `ToolFailure`, pending-writes ladder and
      cancellation (RT36); `click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`/
      `perform_secondary_action`, `paste`, `drag`, `drag_paths`, context-menu recovery, burst
      context and the ten service handlers (RT37–RT47); minimal `activate_window::Result.effect`
      slot and `PARITY.md` path-cell correction (RT47A).
- [x] Verification at merge: 1871 tests passed, 0 skipped in the default nextest profile;
      coverage 92.78% lines (12876/13878) / 90.88% branches (1685/1854); 17 present `in::` +
      3 `res::` (`res01`, `res02`, `res06`) gate tests = 20 of 26 owned; 3 epic fixtures authored
      (`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`). PARITY
      §4 4 match/1 fixed/3 unverified; §7 17 match/1 fixed/6 unverified; Gate summary 126 match/25
      fixed/26 unverified over 177 rows. `U-15`/`U-36`/`U-50` closed.
- [x] Honest limitation: the 6 runtime-fixture-gated rows `in04`/`in07`/`in10`/`in14`/`in16`/`in19`
      (`U-29`/`U-30`/`U-31`/`U-32`/`U-33`/`U-35`) were `unverified` with `BLOCKING:` at merge — the
      fixtures require a live TCC grant / Computer-app access on the golden host; no fixture was
      invented. The later runtime captures closed `in04`/`in07`/`in14`/`in19`; `in10`/`in16`
      (`U-31`/`U-33`) remain `unverified`.
- [x] RE4 merged to `main` via PR #21; branch `topic/re4-input-plane` deleted.

## Done — RE8 record/replay implementation (`topic/re8-record-replay`, PR #29 squash `b6ffa50`)
- [x] 12 tasks (`RT75`–`RT86`) landed: `cu-core::record` modules (consent, session, source, tap, ax,
      event, normalise, filter, redact, secure_input, store, limit, journal, attribution),
      `cu-service::recording`, `cu-macos::record`, the recording MCP tools, and the ShellKit HUD.
- [x] Six recording fixtures (`recording/{normalizer-tuning,event-kinds,filter-defaults,
      disposition-map,redactor,secure-input}.json`; three captured 2026-12-21, three captured
      2026-12-14); 48 fixtures total. `PARITY.md` §8 `Rec/**Total**` reads `14 match · 4 fixed ·
      0 mismatch · 0 unverified` (`U-37`…`U-42` closed) and §2 `MCP/recording` stays `match`.
      Gate tests: `rec01`–`rec14`/`rec16`–`rec18` Rust (`rec01`/`rec02` are grant-free integration
      tests), `rec15_hud_controls` and `ui06_recording_hud_route` Swift, and
      `mcp05_recording_tools_and_consent`.
- [x] OPEN dispositions: OPEN-1 (a) `cu-core/src/record/` + `cu-service::mcp`; OPEN-2 one
      `cu-macos/src/record.rs`; OPEN-3 settled; OPEN-4 `recording_limit_s`; OPEN-5 minimal
      `recording.status` reply + `consent_source`; OPEN-6 suppress-and-count fail-closed; OPEN-7
      settled. OPEN-7 is carried from RE7: no `anton-tcc-arm64` runner and no `tcc-integration` job
      in `ci.yml`; real-permission tests are release-blocking per `CI-AND-RELEASE.md` §8, not a
      merge gate — superseded 2026-12-28: runner `markmacmini-2` is online and the
      `tcc-integration` lane landed in PR #39 (squash `edfed53`), green on `main` in run
      `52227710399`; `OPEN-7`/`O-13` closed.
- [x] Verification at merge: 4,276 Rust tests passed, 0 skipped; coverage 92.24% lines
      (27555/29873) / 91.12% branches (3918/4300), only `src/main.rs` excluded; 48 fixtures; Swift
      200 ShellKit / 22 app tests; CI run `50906671106` green on `8c1d323` including `Gate success`.
- [x] RE8 merged to `main` via PR #29 (squash `b6ffa50`; branch `topic/re8-record-replay` deleted).
      Next: RE9 — Distribution & update.

## Done — RE9 distribution & update (`topic/re9-distribution-update`, PR #31 squash `68391f9`)
- [x] 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`) landed: release assembly/signing/
      notarization (`scripts/release-macos.sh`, `--assemble-only`, `--verify-app`, `--sign`,
      `--bundle-version`, XcodeGen 2.49.1 archive path), `scripts/release-negative.sh`, release
      workflow hardening and `release-success` gating, update engine/helper/fence (`cu-core::update`,
      `cu-service::update`, `anton-cu update`), `settings.get`/`settings.set`, `update.check`/
      `update.prepare` (additive `staged:true`), route-08 three-press alignment and first-run
      registration, the recording/maintenance activity lease with additive
      `ANTON_CU_RECORDING_MAINTENANCE_FD`, `Casks/anton-cu.rb`, and README `## Install`.
- [x] RT124 release-rehearsal evidence recorded: run 51185494085 (`workflow_dispatch`,
      `publish:false`, `topic/re9-distribution-update`) — guard and build-sign green, publish and
      round-trip skipped, `Release success` green; the tag-driven CI path has not been exercised
      (no tag cut).
- [x] RT131 closed `U-48` via `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `up04` is `match`.
- [x] `U-54` is closed by `up10_update_ui_states` (present and green in `cu-service::functional`);
      RT128's named Rec/MCP tests are green (`Rec/**`/`MCP/recording` stay `match`); `OPEN-7`
      (`anton-tcc-arm64` `tcc-integration` lane) remains release-blocking, not a merge gate
      (superseded 2026-12-28: the lane landed in PR #39, squash `edfed53`, and is green on `main`
      in run `52227710399`; `OPEN-7`/`O-13` closed);
      distribution is GitHub-only; no docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` on
      `macos-15`; `core-linux` optional/informational). Superseded 2026-12-27 (RD-41): the
      `cargo doc` step in `lint` and the optional `core-linux` job are removed; `ci.yml` jobs are
      `lint`, `test`, `swift`, `ui-registry`, `gate` only (no docs/rustdoc step).
- [x] Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines
      (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23
      app / 227 ShellKit tests; CI run `51187486466` green on `c21283c` including `Gate success`;
      parity gate summary 177 rows — 138 match · 28 fixed · 0 mismatch · 11 unverified (the 11
      residual rows belong to Tools/Result/Input, owned by RE10).
- [x] RE9 merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update`
      deleted). Next: RE10 — Parity closure and 1.0 hardening.

## Done — RE10 parity closure and 1.0 hardening (`topic/re10-parity-hardening`, PR #33 squash `e6e56aa`)
- [x] **RE10 is DONE** — merged to `main` via PR #33
      ([mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33); squash-merged
      2026-12-24, squash commit `e6e56aa`; branch `topic/re10-parity-hardening` deleted).
      RT97–RT106 and appended RT134–RT147 (14 tasks) landed.
- [x] Verification at merge: 4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0
      skipped (feature-on, `--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) /
      90.58% branches (4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests;
      57 fixtures; `docs/PARITY.md` §Gate summary 177 rows — 144 match · 33 fixed · 0 mismatch · 0
      unverified; D-01…D-37; RD-1…RD-33; RT105 rollback rehearsal PASS
      (`docs/spikes/24-rollback-rehearsal.md`). PR head commit `41398ce` with PR-head CI run
      51523835574 `Gate success` green.
- [x] Post-merge `main` CI run
      [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and
      static checks`, `Swift shell` and `UI registry` are green; `Tests and coverage` completed
      `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design (optional/informational
      job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and
      the optional `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`,
      `ui-registry`, `gate` only (no docs/rustdoc step).
- [x] Honest residuals: the tag-driven GitHub release round-trip is unexercised until the 1.0 tag
      (superseded 2026-12-29: exercised green on `v0.9.2`, `Release` run `52420555404`);
      `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is planned/absent and release-blocking per
      `docs/CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: the lane landed in
      PR #39, squash `edfed53`, and is green on `main` in run `52227710399`; `OPEN-7`/`O-13`
      closed); the 1.0 version bump remains its own PR
      (`docs/CI-AND-RELEASE.md` §4.4). Next: RE11 — UI contract conformance
      (`topic/re11-ui-contract-conformance`, not started) — superseded 2026-12-26: **RE11 — UI
      contract conformance is DONE** (merged via PR #35, squash `240b4ab`, 2026-12-26; PR-head run
      `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; the post-merge `main` run
      `52055812800` on `240b4ab` was red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by
      `RT149`, PR #36 squash `86cb91e`, green run `52124309141`).
- [x] RT97 `debug_tap` release-gated: tap body behind the `debug-tap` feature (RD-19/D-22), new
      cu-service `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool`, cu-macos
      `MacDebugTap` tests, `in18_debug_tap_availability` green at
      `crates/cu-core/tests/integration/in.rs:67`.
- [x] RT98 blocking divergences resolved: D-26–D-29 minted for the update matrix; B-1/B-5/B-8
      recorded; no blocker left as prose.
- [x] RT99 UDS/result audit report committed: `docs/spikes/19-parity-audit-uds-result.md`;
      `U-12`/`U-13`/`U-14`/`U-16`/`U-18`/`U-19` closed to `match`.
- [x] RT100 observation/screenshot audit report committed:
      `docs/spikes/20-parity-audit-observation-screenshot.md`; matrices 5–6 restated.
- [x] RT101 input audit + five production seams: `docs/spikes/21-parity-audit-input.md`,
      `docs/spikes/26-input-seam-recovery.md`; RD-29…RD-33 / D-32…D-36 registered; `U-31`/`U-33`/
      `U-51`/`U-52`/`U-53` closed as `fixed`.
- [x] RT102 recording audit report committed: `docs/spikes/22-parity-audit-recording.md`; matrix 8
      reads 18 rows · 14 match · 4 fixed · 0 mismatch · 0 unverified.
- [x] RT103 UI/update audit report committed: `docs/spikes/23-parity-audit-ui-update.md`; Swift 28
      app / 236 ShellKit tests; matrices 9–10 restated.
- [x] RT104 1.0 dependency sweep: `cargo deny check`, `cargo machete`,
      `cargo hack check --rust-version --workspace`, 90/90 coverage gate, UI-registry drift,
      unsigned-override `strings`/`nm` = 0; pins resolved in `docs/CI-AND-RELEASE.md` §2.2.
- [x] RT105 rollback rehearsal PASS: `docs/spikes/24-rollback-rehearsal.md` (N 0.1.0 → N+1 0.1.1
      apply; forced-failure rollback restores previous bundle + restarts agent + typed
      `update_apply_failed` + interrupted recording marked `interrupted`; uninstall/reinstall;
      side-by-side with KimiCU; cleanup; three defects found and fixed).
- [x] RT106 cutover record published in `## Cutover record (1.0)` above; `README.md`/`STATUS.md`
      shipped state reconciled; `docs/PARITY.md` §Gate summary quoted verbatim.
- [x] RT134 launch-agent failure surfacing (`.notRegistered`/`.notFound` treated as fresh install
      and registered; `.requiresApproval`/`.failed` announced and logged via
      `state.launch-agent.unregistered`); Swift suites green.
- [x] RT135 update-state + update-matrix closure (`up04`/`up10`/`up07`/`launchd` assertions;
      update matrix 0 unverified).
- [x] RT136 fence single-lease mutual exclusion (RD-28/D-31;
      `test_fence_cross_kind_concurrent_acquire_has_one_winner`).
- [x] RT137 PARITY recording selectors/`consentSource`/`recorderBundleID` (D-30) reconciled.
- [x] RT138 protocol-compatibility G-14 corrected (four recording tools advertised).
- [x] RT139 release workflow hardening (entitlements/stapler/`SHA256SUMS`/PKG identifier asserts;
      negative probe).
- [x] RT140 release docs reconciliation (ancestry/immutability, dispatch wording, `${GH_TOKEN}`
      argv).
- [x] RT141 settings read path + admin comments + widened `assert_no_stale_identifiers` scan.
- [x] RT142 README Install + mockups runbook (four assets, checksum files, Xcode pin).
- [x] RT143 golden-host drift RD-27 registered (`docs/spikes/25-golden-host-drift.md`) + RD-28;
      RE9 exit boxes dispositioned.
- [x] RT144 PARITY `up10` rationale + proposed D-entries (D-26–D-29) dispositioned.
- [x] RT145 carry-over sweep (paired PROJECTPLAN/sheet/prompt; 110 count; jq alignment; OPEN
      dispositions; TODO status).
- [x] RT146 four match-row limitation closures (`list_apps` filter/sort, `ERROR_ENCODE`,
      `ShareableContentCache`, `BoundedScreenshot` layout).
- [x] RT147 release shell-script hardening (Developer ID type asserts; `--verify-app` plist reads;
      `bash -n`).

## Open items
- [x] Blocking: B-7 resolved 2026-12-14 from the 0.7.10 binary (depth 63; `nodes` +0x50; fixtures
      `ax/depth-bound.json` and `ax/snapshot-payload-layout.json`); B-10 resolved (doc set and fixture
      tree committed). No `BLOCKING:` remains in `PARITY.md`.
- [x] Parity: **closed** by RE10 — `docs/PARITY.md` §Gate summary reads 177 rows — 144 match · 33
      fixed · 0 mismatch · 0 unverified; 57 fixtures verify; `U-31`/`U-33`/`U-51`/`U-52`/`U-53`
      closed as `fixed` (RD-29…RD-33 / D-32…D-36); `U-12`/`U-13`/`U-14`/`U-16`/`U-18`/`U-19`
      closed to `match`; the earlier `in10`/`in16` limitation is superseded by the five production
      seams.
- [x] CI: O-1, O-2, O-3 and O-6 closed — the dated nightly `nightly-2026-12-01`, tool pins
      (`cargo-nextest@0.9.152`, `cargo-llvm-cov@0.9.2`, `cargo-deny@0.22.0`, `cargo-machete@0.10.1`,
      `cargo-hack@0.6.46`), SHA-pinned actions (`checkout`, `install-action`) and MSRV `1.85`
      are in `ci.yml`/`Cargo.toml`/`rust-toolchain.toml` (`docs/CI-AND-RELEASE.md` §2.2, §11).
      O-10 is closed 2026-12-20 as a design goal, not a gate: the ~3,000-line production Swift budget
      (RD-3/RD-26; tests excluded) is tracked in review and is not asserted by tests, CI or the local
      gate.
- [x] CI: O-9 and O-14 are closed by RE9 (O-9: the release guard sets `CFBundleVersion` from the
      commit count and `build-sign` asserts the equality; O-14: the pinned XcodeGen 2.49.1 archive
      path is live in `release.yml`/`scripts/release-macos.sh`); O-16 records the removed docs
      gate; the 2026-12-27 CI trim (RD-41) removed the `cargo doc` step from `lint` and the optional
      `core-linux` job, so `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no
      docs/rustdoc step; `ui-registry`/`gate` on `macos-15`). `SIGN-1` is resolved (2026-12-17)
      with the six signing secrets, both identity
      variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) and the
      combined `.p12`; the `minisign` pin (O-5) is closed at CLI 2.0.1 (sha256
      `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`). **PKG is now a required
      release asset per owner direction 2026-12-17**: the four assets are `.dmg`, `.pkg`,
      `SHA256SUMS` (two lines) and `SHA256SUMS.minisig`.
- [x] `OPEN-7`/`O-13` **RESOLVED/CLOSED 2026-12-28**: the self-hosted runner `markmacmini-2`
      (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`) is registered and online since
      2026-12-27; the `tcc-integration` lane landed in PR #39 (squash `edfed53`) and is green on
      `main` in CI run `52227710399` (pre-merge `workflow_dispatch` run `52222684623` on `c9bb2b9`
      green including the lane); `RT155`/`RT163` DONE. Prior: the lane was planned/absent and
      release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate. RE9 is GitHub-only and merged
      to `main` via PR #31 (squash `68391f9`; branch deleted); RT124 rehearsal evidence is recorded
      with run 51185494085 (green); `U-48` is closed by RT131; `U-54` is closed by
      `up10_update_ui_states`; RT128's named Rec/MCP parity tests are verified green. RE10 closed
      the 11 residual `unverified` rows (now 0 unverified in `PARITY.md` §Gate summary) and
      recorded the RT105 rollback rehearsal PASS (`docs/spikes/24-rollback-rehearsal.md`); the
      tag-driven release round-trip remains unexercised until the 1.0 tag (`CI-AND-RELEASE.md` §11
      O-18) — superseded 2026-12-29: exercised green on `v0.9.2` (`Release` run `52420555404`);
      `O-18` closes at the `v1.0.0` tag per `RT176` — **closed 2027-01-01**: tag `v1.0.0` ran
      `Release` run `53168611630` fully green (`round-trip` exercised, four assets published;
      `RT175`/`RT176` DONE).

## Next
- [x] `topic/permission-guide` (Phases 0–5 complete; branch tip `f9f400d` plus uncommitted working
      tree; not merged and not released): review/merge when approved; registry 9 screens / 136
      controls / 312 copy keys; open `RT162`; Swift view/glue coverage baselines remain.
      Superseded 2027-01-01: merged via PR #56 (squash `d04a299`) and shipped in `v1.0.0`; `RT162`
      remains the one owner-run Safari residual.
- [x] Close `RE1` — walking skeleton green end to end on `topic/re1-walking-skeleton`
      (`docs/PROJECTPLAN.md` §4, `RT01`–`RT16`, `RT16A`); merged to `main` via PR #14.
- [x] Close `RE2` — observation plane green end to end (`docs/PROJECTPLAN.md` §4, `RT17`,
      `RT17A`, `RT18`–`RT28`); PR #15 merged (squash), branch `topic/re2-observation-plane` deleted.
- [x] RE3 — Screenshots and attachments: DONE — merged to `main` via PR #18 (squash, `1be4b58`);
      branch `topic/re3-screenshots` deleted (1082 tests, 92.73%/92.12%, 34 fixtures;
      golden-host real-SCK conformance green 2026-12-17).
- [x] RE4 — Input plane: DONE — merged to `main` via PR #21; branch `topic/re4-input-plane`
      deleted (15 tasks `RT35`–`RT47` + `RT35A` + `RT47A`; 1871 tests at merge, 92.78%/90.88%
      coverage; 3 epic fixtures authored).
- [x] RE5 — Control surfaces: DONE — merged via PR #24 (squash `30b2c6d`; branch deleted).
- [x] RE6 — Menu-bar app and onboarding: DONE — merged to `main` via PR #25 (squash `9649e73`;
      branch `topic/re6-menu-bar-app` deleted; all 19 tasks landed; 3,445 Rust tests,
      92.65%/91.70%, 45 fixtures; Swift 7 app / 161 ShellKit / 18 snapshot tests; production Swift
      3,003 lines, design goal).
- [x] RE7 — Lifecycle & install: DONE — merged to `main` via PR #27 (squash `3cb17a8`; branch
      `topic/re7-lifecycle-install` deleted; all seven tasks `RT69`–`RT74`, `RT116` landed; 3,733 Rust
      tests, 92.83%/91.48%, 45 fixtures; Swift 7 app / 181 ShellKit tests; `OPEN-7`: `anton-tcc-arm64`
      `tcc-integration` lane planned and release-blocking per `CI-AND-RELEASE.md` §8).
- [x] RE8 — Record/replay: DONE — merged to `main` via PR #29 (squash `b6ffa50`; branch deleted;
      all 12 tasks `RT75`–`RT86` landed; 4,276 Rust tests, 92.24%/91.12%, 48 fixtures; Swift 200
      ShellKit / 22 app tests; `OPEN-7`: `anton-tcc-arm64` `tcc-integration` lane planned and
      release-blocking per `CI-AND-RELEASE.md` §8; the same PR removed the docs gate and
      `scripts/check-docs.sh`, moved `ui-registry`/`gate` to `macos-15`, made `core-linux`
      optional). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional
      `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate`
      only (no docs/rustdoc step).
- [x] RE9 — Distribution & update: DONE — merged to `main` via PR #31 (squash `68391f9`; branch
      deleted; all 22 tasks `RT87`–`RT96` and appended `RT122`–`RT133` landed; 4,622 Rust tests,
      0 skipped, 92.20%/90.75%, 49 fixtures; Swift 23 app / 227 ShellKit tests; CI run `51187486466`
      green on `c21283c` including `Gate success`; `Update/**Total**` 7 match · 3 fixed · 0 mismatch
      · 0 unverified (`U-48` closed by RT131, `U-54` closed by `up10_update_ui_states`); overall
      gate summary 177 rows — 138 match · 28 fixed · 0 mismatch · 11 unverified, the 11 residual
      rows owned by RE10; RT124 rehearsal run 51185494085 recorded green with publish/round-trip
      skipped; `OPEN-7`: `anton-tcc-arm64` `tcc-integration` lane planned and release-blocking per
      `CI-AND-RELEASE.md` §8; distribution is GitHub-only; no docs gate (`ci.yml` has no docs job;
      `ui-registry`/`gate` on `macos-15`; `core-linux` optional/informational); superseded
      2026-12-27 (RD-41): the `cargo doc` step in `lint` and the optional `core-linux` job are
      removed, `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only (no
      docs/rustdoc step)).
- [x] RE10 — Parity closure and 1.0 hardening: DONE — merged to `main` via PR #33
      (https://github.com/mbuckaway/anton-cu/pull/33; squash-merged 2026-12-24
      (2026-12-24T19:00:57Z), squash commit `e6e56aa`; branch `topic/re10-parity-hardening`
      deleted; RT97–RT106 + appended RT134–RT147 landed; PARITY §Gate summary 144 match · 33 fixed ·
      0 mismatch · 0 unverified; 57 fixtures; RT105 rehearsal PASS; 4,769 default + 4,816 feature-on
      Rust tests, 92.11% lines / 90.58% branches, only `src/main.rs` excluded; Swift 28 app / 236
      ShellKit; D-01…D-37; RD-1…RD-33; honest residuals: tag-driven release round-trip unexercised
      until the 1.0 tag, `OPEN-7` release-blocking per `CI-AND-RELEASE.md` §8, 1.0 version bump its
      own PR per §4.4).
- [x] Open PR #33 for `topic/re10-parity-hardening`, wait for `Gate success`, merge, then mark RE10
      DONE (mark-done PR after merge): PR #33 opened
      (https://github.com/mbuckaway/anton-cu/pull/33); PR head commit `41398ce` with PR-head CI run
      51523835574 `Gate success` green; squash-merged to `main` on 2026-12-24 (`e6e56aa`; branch
      deleted); RE10 marked DONE. Post-merge `main` CI run
      [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780): `Lint and
      static checks`, `Swift shell` and `UI registry` are green; `Tests and coverage` completed
      `success` (run `51648846780` conclusion); `Core on Linux arm64` fails by design (optional/informational
      job, never a merge gate). Superseded 2026-12-27 (RD-41): the `cargo doc` step in `lint` and
      the optional `core-linux` job are removed; `ci.yml` jobs are `lint`, `test`, `swift`,
      `ui-registry`, `gate` only (no docs/rustdoc step).
- [x] RE11 — UI contract conformance: DONE — merged via PR #35 (squash `240b4ab`, 2026-12-26;
      PR-head run `52054322360`; branch `topic/re11-ui-contract-conformance` deleted; post-merge
      `main` run `52055812800` red on the ShellKit `FakeRuntimeServer` fd-reuse race, fixed by
      `RT149`, PR #36 squash `86cb91e`, green run `52124309141`); the epic register is exhausted
      (all RE1..RE11 DONE).
- [x] RE12 — Conformance closure: DONE (2027-01-01) — `RT148`–`RT160` and `RT163`–`RT171` DONE (`RT160`
      and `RT164`–`RT171` in `PR #42`, branch `topic/re12-rt160-rt171-closeout`; PR #37
      squash `90be0fc`; PR #38 squash `9c2bc79`; PR #39 squash `edfed53`; PR #40 squash `142493e`;
      `RT163` merged in PR #41 squash `6ae4d01`; lane green on `main` runs `52227710399` and
      `52232432635`); `O-13`/`OPEN-7` closed; `RT161` superseded/closed 2026-12-31 by the zero-FDA Safari
      setup design, `RT162` (owner-run Safari Settings checkbox verification) remains open; RE13
      IN PROGRESS — `RT172`/`RT173` DONE via `v0.9.2` — superseded 2027-01-01: RE12 DONE (`RT162`
      is the one owner-run residual), RE13 DONE (`RT172`/`RT173` via `v0.9.2`/`v0.9.3`, `RT174` PR
      #57 squash `e107aa3`, `RT175` tag `v1.0.0` / `Release` run `53168611630`, `RT176` closeout),
      and the epic register is exhausted.
- [x] Next (superseded 2027-01-01): owner installs and tests `0.9.2` (cask/PKG install needs admin);
      then RE13 — the
      `v1.0.0` bump PR, `v1.0.0` tag and closeout (`RT174`–`RT176`; `docs/PROJECTPLAN.md` §7.4;
      `docs/CI-AND-RELEASE.md` §4.4, §5.1) — pending owner tag go-ahead. **Superseded 2027-01-01:
      `RT174`–`RT176` are DONE — `0.9.3` → `1.0.0` bump PR #57 (squash `e107aa3`), tag `v1.0.0` ran
      `Release` run `53168611630` fully green with exactly four assets, cask PR #58 squash `d15837d`
      (`Casks/anton-cu.rb` at `1.0.0`), post-release smoke passed; RE12/RE13 DONE; register
      exhausted.**
- [ ] Owner-run residuals (not done): clean-host Homebrew install smoke of `1.0.0` (needs
      admin/owner); `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4).

## Key facts (historical 0.7.6)

- **Entry point**: `ServiceHandler.performWithContext` (`0x1002e3b20`); default deadline
  180 s; accepts pseudo-tools `control_panel.open` and `control_panel.open_bu`.
- **Process**: `kimi-cu service`, launchd `ai.kimi.cu.service` (SMAppService),
  `LSUIElement`, `ProcessType=Interactive`.
- **Channels**: NSXPC (`KimiServiceXPC` / `RRServiceXPC`) + UDS `KimiCU-UDS-1`.
- **Trust**: `PeerValidator` via `SecCode*` against team `2J9472RW75`.
- **Input**: `CGEventPostToPid` + private SkyLight via `dlopen`/`dlsym`; `SignedKeyboard`.
- **Source**: proprietary; Go helpers from private `dev.msh.team`.

## Reproduction

```bash
source scripts/env.sh
rea doctor
scripts/decompile.sh 0x1004077b8
```
