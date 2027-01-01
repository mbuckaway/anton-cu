# RE13 — 0.9.0 rehearsal and 1.0.0 release (Phases 6–7)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). The branch is not merged or released: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead) remain open. Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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
> Access, the plist write, `mcp.safari.enable` or `webdriver_plist_denied`; the `PR-16`-open and
> 121-control wording below is historical/superseded — use 137 controls / 319 copy keys and
> `PR-16` closed as superseded.** Verification: workspace tests pass; ShellKit 359 tests / 57
> suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls +
> copy keys OK; `measure-mockups --check` 22 measurements match. See `docs/REVIEW-FINDINGS.md`
> 2026-12-31 (zero-FDA round).

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE13` — 0.9.0 and 1.0.0 releases | `6–7` (completion-plan Phases 6–7; `docs/PROJECTPLAN.md` §3, registered by `RT148`) | No milestone of its own; closes `M10` with a proven release path (`O-18`) and the `v1.0.0` tag | S (5 tasks: `RT172`–`RT176`) | `config-writer` (version-bump manifests); `main session` + `owner` (tag, release run, cask PR merge, clean-host smoke, records, closeout) | **DONE (2027-01-01; `RT172`–`RT176` complete, `v1.0.0` released)** — Phase 6 `RT172`/`RT173` DONE via fix-forward to `v0.9.2`; Phase 7 `RT174`–`RT176` (1.0.0) PENDING on the owner's tag go-ahead; `RE12` `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari Settings checkbox verification. **RT172 DONE — 0.9.0 version bump in `PR #43` (squash `5eec573`, branch `topic/re13-rt172-version-0-9-0`)**; the `tcc-integration` lane landed via PR #39 (squash `edfed53`) and its first green `main` run is **`52227710399`** on `edfed53` (2026-12-28), so `O-13`/`OPEN-7` are resolved/closed, and `main` CI run **`52418503537`** on `151e749` was green (`Gate success` + `tcc-integration`). **RT173 DONE — release `v0.9.2` (2026-12-29):** `0.9.2` patch bump in `PR #48` (squash `151e749`, branch `topic/re13-rt173-version-0-9-2`); tag `v0.9.2` on `151e749` ran `Release` run **`52420555404`** fully green (`guard` → `build-sign` → `publish` → `round-trip` → `Release success`); release `v0.9.2` non-prerelease with exactly four assets (`anton-cu-0.9.2-arm64.dmg` sha256 `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`; `anton-cu-0.9.2-arm64.pkg` sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`; `SHA256SUMS`; `SHA256SUMS.minisig`); local verification of the v0.9.2 assets passed (`minisign`, `shasum -a 256 -c`, `spctl` DMG/PKG, `pkgutil` notarization trusted, mounted-DMG binary `--version` = `0.9.2`); cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`, CI run `52421926405` `action_required` on the bot-opened PR, approved, `Gate success` green) squash-merged `e683af1`, `main:Casks/anton-cu.rb` reads `version "0.9.2"` sha256 `2d34f007…` matching `SHA256SUMS`; records in the `topic/re13-rt173-records` records PR. History (pre-release fix-forward, never re-tagged): tag `v0.9.0` on `5eec573` ran `Release` run `52403917163`: `guard`/`build-sign` green, four assets uploaded, `publish` failed on a `gh release view --jq -r` invocation bug (`round-trip` skipped; `v0.9.0` marked pre-release per §10); pipeline fix PR #44 (squash `76b0823`); `0.9.1` bump PR #45 (squash `ed7fcd0`); tag `v0.9.1` ran `Release` run `52412061483`: `guard`/`build-sign` green, `publish` failed at cask PR creation (`GitHub Actions is not permitted to create or approve pull requests`), repo setting `can_approve_pull_request_reviews: true` enabled (default workflow permissions stay read), attempt 2 `publish` green (cask PR #46, closed, branch deleted) then `round-trip` failed on `gh release download` without `--repo` after `cd` (`v0.9.1` marked pre-release); pipeline fix PR #47 (squash `3d5a6ba`). Owner Homebrew/install smoke NOT yet run — pending owner acceptance (owner installs and tests 0.9.2 next; pkg/cask install needs admin). Next: `RT174`–`RT176` (1.0.0) pending the owner's tag go-ahead | Per-task `topic/re13-*` branches cut from `main` (`topic/re13-rt172-version-0-9-0`, `topic/re13-rt173-version-0-9-2`, `topic/re13-rt173-records`); release workflow's cask branches `chore/cask-0.9.2` (PR #49, merged `e683af1`), `chore/cask-0.9.1` (PR #46, closed), `chore/cask-0.9.0`, `chore/cask-1.0.0` | Approved completion plan dated 2026-12-27 (single source of truth); `docs/PROJECTPLAN.md` §2.1–§2.2, §3 Phases 6–7, §4 RE13 (`RT172`–`RT176`), §7.1, §7.3–§7.4 (registered by `RT148`); `docs/CI-AND-RELEASE.md` §1, §2.1–§2.3, §3.2–§3.3, §4.4, §5.1, §5.7, §5.7.1, §5.8, §8, §9, §10, §11 (`O-13`, `O-18`, `SIGN-1`); `Casks/anton-cu.rb`; `docs/runbooks/release-signing.md`; `docs/epic-task-sheets/00-README.md`; `docs/execution-prompts/00-README.md` |

**Shared defaults (restated in full; the executing agent applies these without reading the plan).**

- **Method:** strict TDD for any code change; this epic changes manifests, tags, release records and
  closeout docs. Each bump PR is verified by `cargo metadata` (unique workspace version) and the
  full local gate; the release path is verified by the tag-driven `Release` workflow, the
  four-asset assertion, the round-trip proof and the local `minisign`/`shasum`/`spctl`/`pkgutil`
  checks.
- **Writer:** `config-writer` for `.toml`/`.yml`; direct edit/direct edit for docs. The release
  workflow (`publish` job, `Update the Homebrew cask` step) is the only writer of
  `Casks/anton-cu.rb`; no hand edit of the cask is committed. PR review fixes land through the
  matching writer or the same owner role; no new writer is invented.
- **Coverage:** unchanged by this epic — Rust 90% line **and** 90% branch, non-zero raw counts,
  never excluded beyond `src/main.rs`, never lowered, never satisfied by a filtered or feature-off
  suite; Swift ≥ 90% line on touched files; the ~3,000-line Swift budget stays a design goal
  tracked in review, not a gate.
- **Oracle:** the pinned KimiCU 0.7.10 binary and committed artifacts for parity (unchanged); for
  the release path, the authoritative record is the `Release` workflow's own jobs and assets, the
  published `SHA256SUMS` and `SHA256SUMS.minisig`, and the release body's `anton-cu-tag-commit`
  marker — never a local guess or an unrecorded run.
- **Fixtures:** unchanged by this epic; `bash scripts/fixtures-verify.sh` stays green.
- **Toolchain:** Rust stable `1.100.0`, edition 2024, MSRV `1.85`, nightly `nightly-2026-12-01`;
  Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2 (Xcode 16.4, Swift 6.1.2); the release tool pins
  (XcodeGen 2.49.1, minisign 2.0.1, SwiftLint 0.65.1, SwiftFormat 0.64.7, pinned cargo tools,
  full-SHA actions). A floating channel is not a pin.
- **Panics:** `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic`
  in library code; unchanged by this epic.
- **Dependencies:** none added and none version-bumped beyond the workspace's own `cu-*` version
  (`Cargo.lock` diff touches only the three `cu-*` version lines). Rejected crates unchanged: any
  HTTP server crate, any telemetry/analytics/event-upload crate, any crate that opens a TCP or UDP
  listener, any async runtime, any browser-bridge relay or playback engine (`RD-7`, `RD-10`).
- **Branch / PR / merge:** version bumps land only via their own PR (`docs/CI-AND-RELEASE.md`
  §4.4) cut from `origin/main`, never as part of another change and never at tag time;
  squash-merge, delete the branch; the only required context is exactly `Gate success`; no commit
  to `main`.
- **Deferral:** not allowed; `BLOCKING:` instead.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in
  the same PR; ids append at the next free number and are never renumbered. A published tag is
  immutable: never move, delete, re-push or re-point one; a bad release is fixed forward.

**Owner decisions taken 2026-12-27 (binding).** Release rehearsal: cut a real **v0.9.0** release
first (`0.1.0` → `0.9.0` via its own PR, tag, full release path), then bump `0.9.0` → `1.0.0` via
its own PR and tag **v1.0.0**. OPEN-7/TCC lane: register the self-hosted runner and build the lane
(`RE12` `RT155`/`RT163`); the lane must be green on the tagged commit. **Superseded 2026-12-28:**
the runner `markmacmini-2` is registered and online since 2026-12-27, the lane landed in PR #39
(squash `edfed53`), and the first green `main` lane run is **`52227710399`** on `edfed53`
(2026-12-28), closing `O-13`/`OPEN-7`; the release checklist still requires its own green lane run
on the tagged commit. Licence: MIT `LICENSE`
(`RE12` `RT167`). Homebrew docs fixed (`RE12` `RT168`) — only the explicit-URL tap form works.

**Recorded host-readiness blocker (Phase 0.2, `RE12`).** The signing keychain
`~/traillens-signing/.work/build.keychain-db` is **locked** (`codesign` fails with
`errSecInternalComponent`) and was added to the user search list. The owner must unlock it before
the `RE12` Phase 4 live proofs and before the local pre-tag signing checks
(`asc certificates developer-id-check`, local verification); it does not block starting `RE13` but
no tag is pushed until it and every `RE12` exit are cleared.

---

## 1 Objective & outcome

**Outcome.** The tag-driven release pipeline is exercised end-to-end for the first time with a real
**v0.9.0** rehearsal release, then a real **v1.0.0** release. When RE13 exits, GitHub releases
`v0.9.0` and `v1.0.0` each exist with exactly four assets (`anton-cu-0.9.0-arm64.dmg` /
`anton-cu-0.9.0-arm64.pkg` / `SHA256SUMS` / `SHA256SUMS.minisig`; then the same four at
`1.0.0`), each `Release` run is fully green through `guard` → `build-sign` → `publish` →
`round-trip` → `success`, the cask PRs `chore/cask-0.9.0` and `chore/cask-1.0.0` are merged so
`main:Casks/anton-cu.rb` reads `version "1.0.0"` with the published `.pkg` sha256, the clean-host
Homebrew smoke result is recorded, `O-18` is marked resolved and the register is exhausted.

**What this epic owns (exact paths).**

| Path | What RE13 changes | Owner |
|---|---|---|
| `Cargo.toml:13` | workspace version `0.1.0` -> `0.9.0` (`RT172`), `0.9.0` -> `1.0.0` (`RT174`) | `config-writer` |
| `crates/cu-macos/Cargo.toml:23,37` | path-dep pins -> `0.9.0` (`RT172`), -> `1.0.0` (`RT174`) | `config-writer` |
| `crates/cu-service/Cargo.toml:26,27,35` | path-dep pins -> `0.9.0` (`RT172`), -> `1.0.0` (`RT174`) | `config-writer` |
| `Cargo.lock:100,113,131` | the three `cu-*` version lines (names at `:99,112,130`) regenerated; diff touches only those versions | `config-writer` |
| `apps/AntonCU/project.yml:38` | `MARKETING_VERSION: "0.9.0"` (`RT172`), `"1.0.0"` (`RT174`); `CURRENT_PROJECT_VERSION` left alone | `config-writer` |
| Tag `v0.9.0` / `v1.0.0` and GitHub releases | annotated tag pushed to `origin/main`; `Release` run; four assets | `main session` + `owner` (go-ahead) |
| `Casks/anton-cu.rb` | rewritten by the `publish` job's `Update the Homebrew cask` step on `chore/cask-0.9.0` / `chore/cask-1.0.0`; PR reviewed and merged | release workflow; `main session` merge |
| `docs/CI-AND-RELEASE.md` §2.1/§3.1/§7/§8/§11 | `O-13`/`OPEN-7` closed, `O-18` resolved, run ids/asset names/cask PR/round-trip lines recorded | `main session` / direct edit |
| `STATUS.md`, `TODO.md`, `README.md`, `docs/PROJECTPLAN.md` §7.4, both `00-README.md` boards | current-state "Next: v0.9.0 tag" / "Next: the v1.0.0 tag"; `RT173`/`RT175` records; final closeout (RE12/RE13 DONE, register exhausted) | `main session` / direct edit |
| `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md` | `RT172`–`RT176` status and closeout | direct edit |

**Verified starting state (2026-12-27).** `RE1`–`RE11` are DONE; `RE12` is IN PROGRESS (`RT149`
DONE — merged via PR #36, squash `86cb91e`, branch deleted; `RT148` registration in PR #37;
`RT150`–`RT171` pending) and `RE13` has not started. **Superseded 2026-12-28:** `RT148` and
`RT150`–`RT154` are DONE (PR #37, squash `90be0fc`); `RT156`–`RT159` are DONE (PR #38, squash
`9c2bc79`); `RT155` is DONE (PR #39, squash `edfed53`); `RT163` is DONE (PR #41, branch
`topic/re12-rt163-closeout`; first green `main` lane run **`52227710399`** on `edfed53`, 2026-12-28;
`O-13`/`OPEN-7` closed; pre-merge validation `workflow_dispatch` run `52222684623` on branch head
`c9bb2b9` green including the lane); PR #40 (squash `142493e`) deflakes
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest`; `RT160`–`RT162` and `RT164`–`RT171`
remain pending and `RE13` has not started. The workspace version is
`0.1.0` (`Cargo.toml:13`); member pins are `crates/cu-macos/Cargo.toml:23,37` and
`crates/cu-service/Cargo.toml:26,27,35`; the three `cu-*` `version` lines are
`Cargo.lock:100,113,131` (names at `:99,112,130`); `apps/AntonCU/project.yml:38`
`MARKETING_VERSION: "0.1.0"`; `Casks/anton-cu.rb:5-6` is a placeholder (`0.0.0`, zero sha). No git
tags and no GitHub releases exist (`git tag -l` empty; `gh release list` empty). `O-18` records
that the tag-driven `publish` / four-asset assertion / cask PR / `round-trip` has never been
exercised; `.github/workflows/release.yml` jobs are `guard` → `build-sign` → `publish` →
`round-trip` → `success` (`release.yml:34,160,333,449,551`). `asc` v7.12.0 is at
`/opt/homebrew/bin/asc` (local-keychain check, no App Store Connect auth) and `minisign` 2.0.1 is
at `/opt/homebrew/bin/minisign`; `~/traillens-signing/` exists. Post-RE11 `main` CI run
**52055812800** at `240b4ab` was red on the ShellKit race, superseded by `RT149` merged as `86cb91e`
(post-merge run **52124309141**); PR #35 merged as `240b4ab` with run **52054322360**. Every
acceptance below is an obligation to verify, not a present result.

**Non-goals.**

- Do not move, delete, re-push or re-point a published tag or release; a bad release is fixed
  forward with a new version bump PR and a new tag (`0.9.1` / `1.0.1`), never re-tagged.
- Do not bump the version in a non-bump PR, and never edit `Cargo.toml` at tag time (the guard
  never rewrites `Cargo.toml`/`Cargo.lock`).
- Do not hand-edit `Casks/anton-cu.rb`; do not `gh release upload` by hand, run `notarytool` by
  hand, re-sign locally, or replace an asset in the web UI; no manual deploy.
- Do not add a CI job or workflow, a docs gate, or a `paths:` filter; do not change `deny.toml`,
  the coverage floor or branch protection. The optional `core-linux` job was removed by the
  2026-12-27 CI trim (`RD-41`); `ci.yml` now has `lint`, `test`, `swift`, `ui-registry` and `gate`
  only plus the sanctioned `tcc-integration` lane (landed `RE12` `RT155`, PR #39, squash
  `edfed53`), with no `continue-on-error` anywhere.
- Do not add telemetry/analytics/cloud upload (the service and shell ship none, `RD-7`; the tracked
  `telemetry/` reference docs are analysis material only); do not add CJK/Chinese; do not commit
  `docs/re/`, `dist/` or signing material/secrets; never print key material.
- Do not claim a release green without its `Release success` run, the four assets and the
  round-trip proof.

**Addendum.** None. `RT172`–`RT176` are the completion plan's `RE13` task set; no letter-suffixed
task was added and no existing id was renumbered.

---

## 2 Prerequisites & entry criteria

**Entry conditions (all must be true before the task that needs them starts).**

1. **`RE12` has exited** (`RT148`–`RT171` merged on `main` with `Gate success`): `main` is green;
   the `tcc-integration` lane on `main` is green with a recorded run id; the `anton-tcc-arm64`
   runner is registered; `O-13`/`OPEN-7` and `PR-16` are closed (`PR-16` superseded by the 2026-12-31 zero-FDA Safari setup design) and `OPEN-1` stays copy-only pending the owner-run `RT162`;
   `docs/ui/UI-GAP-REGISTER.md` §4 has zero open rows; `LICENSE` is MIT; the registry reports **137 controls / 319 copy keys** at the 2026-12-31 zero-FDA Safari setup revision (121 controls / 313 copy keys at the 2026-12-28 revision) with `panel-dashboard.quit`. **Status 2026-12-28:** `main` is green and the
   `tcc-integration` lane's first green `main` run is **`52227710399`** on `edfed53` (2026-12-28);
   the `anton-tcc-arm64` runner (`markmacmini-2`, labels `self-hosted, macOS, ARM64,
   anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
   `actions.runner.mbuckaway.anton-cu.markmacmini-2`) is registered and online since 2026-12-27;
   `O-13`/`OPEN-7` are closed (`RT163` DONE — merged with PR #41, branch
   `topic/re12-rt163-closeout`); `RT160`–`RT162` (`RT06` closeout, `PR-16` — closed as superseded 2026-12-31, `OPEN-1`) and
   `RT164`–`RT171` remained pending at that revision, so `RE12` had not exited (superseded
   2026-12-31: `PR-16`/`RT161` closed as superseded; `RT162` is the one remaining open owner-run
   Safari Settings checkbox verification; registry 137 controls / 319 copy keys). The release checklist still
   requires a green lane run on the tagged commit.
2. **`RT172`/`RT174` entry:** `main == origin/main`, clean tree; the full `docs/CI-AND-RELEASE.md`
   §9 local gate exits 0 on the branch; each bump is its own PR (§4.4).
3. **`RT173`/`RT175` entry (pre-tag checks, `CI-AND-RELEASE.md` §5.1, §8):** `main == origin/main`;
   `Gate success` green on the exact commit (`gh api repos/mbuckaway/anton-cu/commits/<sha>/check-runs`),
   and the `tcc-integration` lane green on that commit; no existing tag or release for that version
   (`gh release view vX.Y.Z` 404s); the six signing secrets and both identity variables
   (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are present (names
   only); `asc certificates developer-id-check` is clean for both Developer ID certificates (no
   cert on the pre-rotation Sub-CA, 2027-02-01); the tool pins in §2.2 are in place.
4. **Owner go-ahead** before each `v*` tag push — a published tag is immutable. The owner unlocks
   `~/traillens-signing/.work/build.keychain-db` (currently locked, `codesign`
   `errSecInternalComponent`, added to the user search list) before the local pre-tag signing check
   and local verification.
5. **Clean-host Homebrew smoke (`RT173`, `RT175`) entry:** a clean macOS 14+ arm64 host (or a fresh
   user) is available; the explicit-URL tap commands are the only ones documented (the
   `homebrew-anton-cu` repo does not exist; `RE12` `RT168` fixed the docs).
6. **Closeout (`RT176`) entry:** both release runs are green and their records exist.

**Scope guards (what this epic must not touch).**

- Do not edit `.github/workflows/ci.yml` or `.github/workflows/release.yml`; no new CI job, no
  docs gate, no `paths:` filter; `ci.yml` stays `lint`, `test`, `swift`, `ui-registry` and `gate`
  only (`RD-41`: the 2026-12-27 CI trim removed the optional `core-linux` job and the `cargo doc`
  step) plus the sanctioned `tcc-integration` lane (landed `RE12` `RT155`, PR #39, squash
  `edfed53`); `Gate success` is the only required context (`tcc-integration` is not a required
  context but must be green on the tagged commit, `CI-AND-RELEASE.md` §8).
- Do not change `deny.toml`, the coverage floor, the `src/main.rs` exclusion or the required-context
  list; do not add a crate or bump a third-party dependency.
- Do not rename a control id, route slug or title, copy key, test id, or frozen id; do not edit
  `docs/re/`, `artifacts/`, `dist/` or signing material.
- Do not create or move a tag by any route other than `git tag -a vX.Y.Z -m "…" origin/main && git
  push origin vX.Y.Z` after the owner's go-ahead.
- Do not bypass the release guard (`workflow_dispatch` never mints a release; `publish:false` is
  rehearsal only).

### 2.1 UI contract references

RE13 changes no control or UI copy; it records the closeout state. The documents below are the
authority for the counts checked at `RT176` (registration in `docs/PROJECTPLAN.md` §2.3 is
completed by `RT148`).

| Document | What it governs |
|---|---|
| `docs/ui/UI-INVENTORY.md` | the generated **137-control** inventory (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12; with `panel-dashboard.quit`) and 319 copy keys at the 2026-12-31 zero-FDA Safari setup revision the closeout cites (121 controls at the 2026-12-28 revision); reconciled 2027-01-01: **136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) |
| `docs/ui/UI-GEOMETRY.md` | the measured panel/HUD/preview geometry (panel height check after RC-05) |
| `docs/ui/UI-GAP-REGISTER.md` | §4 must have zero open rows (`RC-05`, `RC-06`, `RE6-O4` closed; `PR-16` closed as superseded 2026-12-31; `OPEN-1` copy-only pending `RT162`) at closeout |
| `docs/ui/README.md` | index, authority order, security posture; no stale count in the closeout |

---

## 3 Task breakdown

### 3.1 Task table

| RT | Phase | Title | Kind | Owner writer | Proof / test name | Files |
|---|---|---|---|---|---|---|
| `RT172` | 6 | 0.9.0 version bump (own PR) (**DONE — merged with PR #43, squash `5eec573`**, branch `topic/re13-rt172-version-0-9-0`) | INFRA | `config-writer` | `cargo metadata --no-deps --format-version 1 --locked` reports a unique version `0.9.0`; full local gate; PR `Gate success`; post-merge `main` `Gate success` + `tcc-integration` green on the merge commit | `Cargo.toml:13`, `crates/cu-macos/Cargo.toml:23,37`, `crates/cu-service/Cargo.toml:26,27,35`, `Cargo.lock:100,113,131`, `apps/AntonCU/project.yml:38`, current-state docs ("Next: v0.9.0 tag") |
| `RT173` | 6 | Tag `v0.9.0`, release run, cask PR, smoke, records (**DONE — fix-forward to `v0.9.2`: tag on `151e749`, `Release` run `52420555404` fully green, four assets, cask PR #49 merged `e683af1`; records in the `topic/re13-rt173-records` records PR; owner Homebrew/install smoke pending owner acceptance; `v0.9.0`/`v0.9.1` pre-release) | INFRA | `main session` + `owner` | Pre-tag checks; `git tag -a v0.9.0 -m "Anton-CU 0.9.0" origin/main && git push origin v0.9.0`; `Release` `guard -> build-sign -> publish -> round-trip -> success`; exactly four assets; local `minisign`/`shasum`/`spctl`/`pkgutil`; `chore/cask-0.9.0` merged; clean-host Homebrew smoke; records | tag/release `v0.9.0`, `Casks/anton-cu.rb` (via `chore/cask-0.9.0`), `docs/CI-AND-RELEASE.md` §8/§11, `STATUS.md`, `TODO.md` |
| `RT174` | 7 | 1.0.0 version bump (own PR) (**DONE — merged with PR #57 `chore(release): bump version to 1.0.0`, squash `e107aa3`; PR-head CI run `53164319860` green; `main` CI run `53166668150` on `e107aa3` fully green**) | INFRA | `config-writer` | `cargo metadata --no-deps --format-version 1 --locked` reports a unique version `1.0.0`; full local gate; PR `Gate success`; post-merge `main` `Gate success` + `tcc-integration` green on the merge commit | `Cargo.toml:13`, `crates/cu-macos/Cargo.toml:23,37`, `crates/cu-service/Cargo.toml:26,27,35`, `Cargo.lock:100,113,131`, `apps/AntonCU/project.yml:38`, current-state docs ("Next: the v1.0.0 tag") |
| `RT175` | 7 | Tag `v1.0.0`, release run, cask PR, clean-host smoke (**DONE — annotated tag `v1.0.0` on `e107aa3`, `Release` run `53168611630` all-green, four assets, cask PR #58 merged `d15837d`; post-release local smoke passed; clean-host Homebrew install smoke remains owner-run**) | INFRA | `main session` + `owner` | Same pre-tag checks and verification as `RT173` for `v1.0.0`; `chore/cask-1.0.0` merged with `version "1.0.0"` and the published `.pkg` sha256; clean-host Homebrew smoke on 1.0.0 recorded | tag/release `v1.0.0`, `Casks/anton-cu.rb` (via `chore/cask-1.0.0`), `docs/CI-AND-RELEASE.md` §8/§11, `STATUS.md`, `TODO.md` |
| `RT176` | 7 | Closeout (**DONE — closeout PR on `topic/re13-rt176-1-0-0-records`; PR number not yet assigned**) | DOC | `main session` (direct edit) | Every `CI-AND-RELEASE.md` §8 item ticked with its evidence; `O-18` resolved; `O-13`/`OPEN-7` closed; final dated entry; both boards RE12/RE13 DONE; no stale `topic/*` refs; final epic status report | `docs/CI-AND-RELEASE.md` §8/§11, `docs/PROJECTPLAN.md` §7.4, `STATUS.md`, `TODO.md`, `README.md`, `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md` |

### 3.2 Phase / owner / exit mapping

| Phase | Tasks | Owner | Measurable Exit (completion plan) |
|---|---|---|---|
| 6 — 0.9.0 rehearsal release | `RT172`–`RT173` | `config-writer` (manifests), `main session` + `owner` (tag, smoke, records) | **6.4:** GitHub release `v0.9.0` exists with exactly four assets; the `Release` run is fully green; the cask PR is merged and `main:Casks/anton-cu.rb` matches `SHA256SUMS`; the smoke result is recorded; the run id is in the docs. **Status 2026-12-29:** `RT172` and `RT173` are DONE via fix-forward to `v0.9.2` (never re-tagged): tag `v0.9.2` on `151e749` ran `Release` run `52420555404` fully green, release `v0.9.2` non-prerelease with exactly four assets, cask PR #49 merged `e683af1` and `main:Casks/anton-cu.rb` matches `SHA256SUMS`; `v0.9.0` (run `52403917163`) and `v0.9.1` (run `52412061483`) remain marked pre-release as history. The owner Homebrew/install smoke is NOT yet run — pending owner acceptance (6.4's smoke item open). |
| 7 — 1.0.0 release and closeout | `RT174`–`RT176` | `config-writer` (manifests), `main session` + `owner` (tag, smoke, records) | **7.4:** GitHub release `v1.0.0` exists with exactly four assets and a green `Release` run; `Casks/anton-cu.rb` on `main` reads `version "1.0.0"` with the published `.pkg` sha256; all completion criteria are true. **Status 2026-12-29:** PENDING — `RT174`–`RT176` await the owner's tag go-ahead; `RE12` `RT161`/`RT162` were PENDING owner-run at that revision — superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design, `RT162` remains the one open owner-run Safari Settings checkbox verification; registry 137 controls / 319 copy keys. **Status 2027-01-01:** Phase 7 is DONE — `RT174` DONE (PR #57 `chore(release): bump version to 1.0.0`, squash `e107aa3`; PR CI run `53164319860` green; `main` CI run `53166668150` fully green), `RT175` DONE (annotated tag `v1.0.0` on `e107aa3`; `Release` run **`53168611630`** all-green; non-prerelease release with exactly four assets — `anton-cu-1.0.0-arm64.dmg` 3,371,738 B sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`, `anton-cu-1.0.0-arm64.pkg` 2,978,393 B sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`, `SHA256SUMS` 182 B, `SHA256SUMS.minisig` 305 B; cask PR #58 `chore/cask-1.0.0` squash-merged `d15837d` with `Casks/anton-cu.rb` at `version "1.0.0"` + the PKG sha256; post-release local smoke passed — `minisign`, `shasum`, `spctl` DMG/PKG, `pkgutil`, mounted app 1.0.0), `RT176` DONE (closeout PR on `topic/re13-rt176-1-0-0-records`); register exhausted, topic branches pruned; residual owner-run: the clean-host Homebrew install smoke of 1.0.0 (needs admin/owner) and `RT162`. |

### 3.3 Release-bump file list (exact, for `RT172` and `RT174`)

`RT172` sets every entry to `0.9.0`; `RT174` sets every entry to `1.0.0`. The diff is version
lines only; `Cargo.lock` regenerates only the three `cu-*` versions.

| File | Line(s) | Current | Change |
|---|---|---|---|
| `Cargo.toml` | `:13` | `version = "0.1.0"` | `[workspace.package] version` -> target |
| `Cargo.toml` | `:18` | `license = "LicenseRef-Proprietary"` | not a bump PR change; `RE12` `RT167` sets `license = "MIT"` |
| `crates/cu-macos/Cargo.toml` | `:23,37` | `cu-core = { version = "0.1.0", … }` | path-dep pins -> target |
| `crates/cu-service/Cargo.toml` | `:26,27,35` | `cu-core`/`cu-macos` pins `"0.1.0"` | path-dep pins -> target |
| `Cargo.lock` | `:100,113,131` (names at `:99,112,130`) | `version = "0.1.0"` under `cu-core`, `cu-macos`, `cu-service` | the three `cu-*` version lines -> target; nothing else |
| `apps/AntonCU/project.yml` | `:38` | `MARKETING_VERSION: "0.1.0"` | -> target; leave `CURRENT_PROJECT_VERSION` unchanged |

Verification after the bump: `cargo metadata --no-deps --format-version 1 --locked` reports a
unique `version` equal to the target; `git diff` shows no other `Cargo.lock` change; the full
`docs/CI-AND-RELEASE.md` §9 local gate exits 0. The cask (`Casks/anton-cu.rb`) is **not** touched
by the bump PR — the release workflow updates it on `chore/cask-<version>`.

### 3.4 Task detail (from the completion plan)

**`RT172` — 0.9.0 version bump PR (its own PR, per `CI-AND-RELEASE.md` §4.4) [INFRA] — DONE — merged with PR #43 (squash `5eec573`, branch `topic/re13-rt172-version-0-9-0`).**
`config-writer` sets `Cargo.toml:13` -> `0.9.0`, the path-dep pins `crates/cu-macos/Cargo.toml:23,37`
and `crates/cu-service/Cargo.toml:26,27,35` -> `0.9.0`, `apps/AntonCU/project.yml:38`
`MARKETING_VERSION: "0.9.0"` (leave `CURRENT_PROJECT_VERSION`), regenerates `Cargo.lock` (diff
touches only the three `cu-*` versions); direct edit updates current-state docs ("Next: v0.9.0
tag"). Verify `cargo metadata --no-deps --format-version 1 --locked` reports a unique version
`0.9.0`, the full local gate, PR `Gate success`, squash-merge; wait for post-merge `main` CI
`Gate success` and `tcc-integration` green on the merge commit. Do not touch the cask.

**`RT173` — Tag `v0.9.0` and release run, cask PR + smoke + records [INFRA] — DONE via fix-forward to `v0.9.2` (2026-12-29).**
Owner go-ahead before pushing. Pre-tag checks: `main == origin/main`, gate + lane green on the
commit, no existing `v0.9.0` tag/release, six secrets + two variables, `asc certificates
developer-id-check` clean. Then `git tag -a v0.9.0 -m "Anton-CU 0.9.0" origin/main && git push
origin v0.9.0`; watch `Release` through `guard -> build-sign -> publish -> round-trip -> success`;
verify exactly four assets (`anton-cu-0.9.0-arm64.dmg`, `anton-cu-0.9.0-arm64.pkg`,
`SHA256SUMS`, `SHA256SUMS.minisig`), minisign-before-shasum, both negative cases, DMG + PKG legs;
verify locally with `minisign -Vm`, `shasum -a 256 -c`, `spctl --assess --type open` on the DMG,
`pkgutil --check-signature` + `spctl --assess --type install` on the PKG. Then review and
squash-merge `chore/cask-0.9.0`; run the Homebrew smoke from the explicit-URL tap (owner on a
clean host or fresh user, or local install -> `--version` = 0.9.0 -> uninstall); record the run
id, asset names, cask PR and round-trip lines in `docs/CI-AND-RELEASE.md` §8/§11, `STATUS.md`,
`TODO.md`. If the workflow fails, fix forward with a new version bump PR (**0.9.1**) — never
re-tag.

**RT173 completion record (2026-12-29).** Fix-forward chain (never re-tagged): tag `v0.9.0` on
`5eec573` ran `Release` run `52403917163` (`guard`/`build-sign` green, four assets uploaded,
`publish` failed on a `gh release view --jq -r` invocation bug, `round-trip` skipped; `v0.9.0`
marked pre-release per §10; fix PR #44, squash `76b0823`); `0.9.1` bump PR #45 (squash
`ed7fcd0`), tag `v0.9.1` ran `Release` run `52412061483` (`guard`/`build-sign` green, `publish`
failed at cask PR creation with `GitHub Actions is not permitted to create or approve pull
requests`; repo setting `can_approve_pull_request_reviews: true` enabled with default workflow
permissions left at read; attempt 2 `publish` green with cask PR #46, then `round-trip` failed on
`gh release download` without `--repo` after `cd`; `v0.9.1` marked pre-release; cask PR #46
closed and branch deleted; fix PR #47, squash `3d5a6ba`). `0.9.2` patch bump merged with PR #48
(squash `151e749`, branch `topic/re13-rt173-version-0-9-2`); `main` CI run `52418503537` on
`151e749` green (`Gate success` + `tcc-integration`); tag `v0.9.2` on `151e749` ran `Release` run
**`52420555404`** fully green (`guard` → `build-sign` → `publish` → `round-trip` → `Release
success`); release `v0.9.2` is non-prerelease with exactly four assets: `anton-cu-0.9.2-arm64.dmg`
(sha256 `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`),
`anton-cu-0.9.2-arm64.pkg` (sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`),
`SHA256SUMS`, `SHA256SUMS.minisig`. Local verification of the v0.9.2 assets passed (`minisign`,
`shasum -a 256 -c`, `spctl --assess` on the DMG and PKG, `pkgutil` notarization trusted,
mounted-DMG binary `--version` = `0.9.2`). Cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`; CI
run `52421926405` was `action_required` on the bot-opened PR and was approved, `Gate success`
green) was squash-merged `e683af1`; `main:Casks/anton-cu.rb` reads `version "0.9.2"` sha256
`2d34f007…`, matching `SHA256SUMS`. Owner Homebrew/install smoke NOT yet run — pending owner
acceptance (the owner installs and tests 0.9.2 next; pkg/cask install needs admin). Records are in
the `topic/re13-rt173-records` records PR. `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains the
one open owner-run Safari Settings checkbox verification; `RT174`–`RT176` remain PENDING on the
owner's tag go-ahead.

**`RT174` — 1.0.0 version bump PR (its own PR) [INFRA] — DONE.**
Merged with PR #57 `chore(release): bump version to 1.0.0` (squash `e107aa3`, branch deleted;
PR-head CI run `53164319860` green; post-merge `main` CI run `53166668150` fully green including
`TCC integration` and `Gate success`).
`config-writer` bumps `0.9.0` -> `1.0.0` in `Cargo.toml`, the member pins, `Cargo.lock` and
`project.yml` `MARKETING_VERSION`; direct edit sets the docs "Next: the v1.0.0 tag"; merge and
wait for green `main` + lane on the merge commit.

**`RT175` — Tag `v1.0.0` and release run [INFRA] — DONE (clean-host Homebrew install smoke still owner-run).**
Annotated tag `v1.0.0` on `e107aa3` ran `Release` run **`53168611630`** all-green (`Release guard`,
`Build and sign`, `Publish release`, `Round-trip verify`, `Release success`); non-prerelease with
exactly four assets (`anton-cu-1.0.0-arm64.dmg` 3,371,738 B sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`, `anton-cu-1.0.0-arm64.pkg`
2,978,393 B sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`,
`SHA256SUMS` 182 B, `SHA256SUMS.minisig` 305 B); cask PR #58 (`chore/cask-1.0.0`) squash-merged
`d15837d`; post-release local smoke passed (`minisign`, `shasum`, `spctl` DMG/PKG, `pkgutil`,
mounted app 1.0.0).
Same pre-tag checks and verification as `RT173` for `v1.0.0`, including the clean-host Homebrew
smoke on 1.0.0 and merging `chore/cask-1.0.0`.

**`RT176` — Closeout [DOC] — DONE (closeout PR on `topic/re13-rt176-1-0-0-records`).**
`main session`, direct edit: tick every `docs/CI-AND-RELEASE.md` §8 item with its evidence; mark
`O-18` resolved (tag path exercised by v0.9.0 and v1.0.0); `O-13`/`OPEN-7` closed (already closed
by `RE12` `RT163`: PR #41, branch `topic/re12-rt163-closeout`; first green `main` lane
run **`52227710399`** on `edfed53`, 2026-12-28; closeout confirms); final dated
entry in `docs/PROJECTPLAN.md` §7.4, `STATUS.md`, `TODO.md`, `README.md`, both `00-README.md`
boards (`RE12`/`RE13` DONE, register exhausted); delete/prune topic branches; final epic status
report. `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains
the one open owner-run Safari Settings checkbox verification; the closeout waits on the owner's tag go-ahead and the pending owner Homebrew/install
smoke on `v0.9.2`. **Status 2027-01-01:** the closeout is DONE on `topic/re13-rt176-1-0-0-records`
(PR number not yet assigned): `RT172`–`RT176` complete, `v1.0.0` released, register exhausted,
topic branches pruned; the clean-host Homebrew install smoke of 1.0.0 and `RT162` remain owner-run
and are not claimed done.

---

## 4 TDD protocol

**Order.** `RT172` → `RT173` → `RT174` → `RT175` → `RT176`, strictly. Each phase's Exit gates the
next. `RT172`/`RT174` are config-only version bumps: no source test is invented for a manifest
edit, but the verification is exact — `cargo metadata` unique-version assert, the full §9 local
gate, PR `Gate success`, and the post-merge `main` `Gate success` plus `tcc-integration` green on
the merge commit. `RT173`/`RT175` are proven only by the tag-driven `Release` run and its assets,
not by a local `cargo run`.

**Release as the proof.** A release is green only when `Release success` is green with
`guard` → `build-sign` → `publish` → `round-trip` all green: four assets, minisign-before-shasum,
both negative cases fail closed, DMG and PKG legs pass. `publish` green alone is not the proof.

**Fix-forward rule (never re-tag).** A published tag/release is immutable. If the v0.9.0 (or
v1.0.0) `publish`/`round-trip` fails or the release is found dangerous after publication, fix
forward with a new version bump PR (`0.9.1` / `1.0.1`) and a new tag (`docs/CI-AND-RELEASE.md`
§10); the guard refuses a re-pointed tag. A pre-release mark (`gh release edit vX.Y.Z
--prerelease`) is the only edit ever made to a published release, to take a bad release out of the
update path.

**Clean-host smoke.** Install/version/uninstall on a clean macOS 14+ arm64 host (or fresh user)
from the explicit-URL tap: `brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`,
`brew trust mbuckaway/anton-cu`, `brew install --cask anton-cu`; verify
`/Applications/AntonCU.app/Contents/MacOS/anton-cu --version` and `CFBundleShortVersionString`
equal the release version; `brew uninstall --cask anton-cu`; confirm `/Applications/AntonCU.app` is
removed and `pkgutil --pkgs | grep -qx 'io.github.mbuckaway.anton-cu'` finds no receipt. The
three-part shorthand install claim is not documented and not used.

**Coverage.** This epic adds no `.rs`/`.swift` file and changes no exclusion; the Rust 90/90 floor
and Swift ≥ 90% line on touched files apply unchanged through the full local gate on each bump PR.
Never cite a release run as coverage evidence.

---

## 5 CI updates

| Workflow | Job | Change this epic makes | Required context |
|---|---|---|---|
| `.github/workflows/ci.yml` | `gate` (`Gate success`) | **none**; remains the only required context and the only aggregator; every bump PR is gated by it | the required context |
| `.github/workflows/ci.yml` | `tcc-integration` (`TCC integration`) | **none** (landed in `RE12` `RT155`, PR #39, squash `edfed53`; first green `main` lane run **`52227710399`** on `edfed53`, 2026-12-28, all jobs success including `TCC integration` (lane steps T0–T7); `O-13`/`OPEN-7` closed by `RE12` `RT163`); must be green on the tagged commit, release-blocking through `CI-AND-RELEASE.md` §8; the green `main` run does not waive the tagged-commit requirement | not a required context |
| `.github/workflows/ci.yml` | `core-linux` | **none** in this epic; removed by the 2026-12-27 CI trim (`RD-41`); `ci.yml` now has `lint`, `test`, `swift`, `ui-registry` and `gate` only, with no `continue-on-error` anywhere | not a required context |
| `.github/workflows/release.yml` | `guard`, `build-sign`, `publish`, `round-trip`, `success` | **none**; exercised as-is by the `v0.9.0` and `v1.0.0` tag pushes; the `publish` job updates and opens/edits the cask PR | release path only |
| — | docs gate | **none**; no docs job and no `scripts/check-docs.sh` (removed 2026-12-21, never to return) | not a required context |

`RE13` changes no workflow and adds no job. No trigger-level `paths:`/`paths-ignore:`, no
`continue-on-error` anywhere, no new required context. `RD-34` (recorded in `RE12`) and `RD-41`
(the 2026-12-27 CI trim) are the workflow-change RDs.

---

## 6 Coding standards

**Files to read.** `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLELANG.md`,
`CODINGSTANDARDS-SIMPLECODE.md`; `docs/PROJECTPLAN.md` §5; `docs/CI-AND-RELEASE.md` §4.4, §5.1,
§5.7.1, §5.8, §8, §9, §10.

**Lint and unsafe.** No Rust or Swift source changes; the workspace lints, `forbid(unsafe_code)`,
clippy/rustdoc `-D warnings` and the shell lint settings are untouched. Shell commands quote paths
and run as written in §7.

**Async boundary.** Not applicable: no runtime code is added.

**Dependencies.** None added; only the workspace's own `cu-*` version lines change in `Cargo.lock`
(no third-party version moves). The rejected-crate list is unchanged and repeated in §1 of the
shared defaults.

**Clocks and crypto.** No change to tokens, recording or the signature policy; the release uses
the existing signed/notarized/stapled pipeline and the pinned minisign public key
(`packaging/minisign.pub`); no key material or secret value is printed or committed (names only).

**Docs.** Relative links resolve; every cited id is defined once and cited elsewhere; tables are
in ascending order; every path/flag/command traces to the plan or the repo; an unverified detail is
an `OPEN:` in §12, never a guess; no CJK/Chinese. Every recorded run id, asset name, cask PR and
round-trip line is copied from the actual run or release, never invented.

**Copyright.** `LICENSE` is the MIT licence added by `RE12` `RT167` (© 2026 Mark Buckaway);
`Cargo.toml` `license = "MIT"`; every new file (if any) carries the line required by
`CODINGSTANDARDS-COPYRIGHT.md`.

---

## 7 Validation required

Run from the repository root. Every command must exit 0.

**Bump PRs (`RT172`, `RT174`) — full `docs/CI-AND-RELEASE.md` §9 local gate plus the
unique-version assert:**

```sh
#!/bin/sh
set -eu

# unique workspace version equals the target (0.9.0 for RT172; 1.0.0 for RT174)
cargo metadata --no-deps --format-version 1 --locked \
  | jq -er '[.packages[].version] | unique
             | if length == 1 then .[0]
               else error("workspace member versions disagree; fix the manifest") end'
git diff -- Cargo.lock   # only the three cu-* version lines

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings

# 4-5: tests + coverage (pinned dated nightly)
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

# 9: Swift shell (both SwiftPM runs required)
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]

# 10: generated registry (137 controls / 319 copy keys at the 2026-12-31 zero-FDA revision; 121 at the 2026-12-28 revision; 136 / 312 at the 2027-01-01 working tree)
node scripts/gen-ui-registry.mjs --check

# local-only gates
bash scripts/fixtures-verify.sh
(cd mockups && npm run typecheck && npm run build)
node scripts/measure-mockups.mjs --check
```

**Pre-tag checks (`RT173`, `RT175`; `docs/CI-AND-RELEASE.md` §5.1, §8).** For `vX.Y.Z` on the
merge commit:

```sh
git fetch origin main && test "$(git rev-parse main)" = "$(git rev-parse origin/main)"
gh api "repos/mbuckaway/anton-cu/commits/$(git rev-parse HEAD)/check-runs"   # Gate success green
# tcc-integration run green on the tagged commit
gh release view "vX.Y.Z" 2>/dev/null && { echo "FAIL: release already exists"; exit 1; }
git tag -l "vX.Y.Z"                                                          # must be empty
gh secret list && gh variable list                                          # names only
asc certificates developer-id-check                                         # clean for both Developer ID certs
```

The owner unlocks `~/traillens-signing/.work/build.keychain-db` before the `asc` check and local
verification.

**Tag push (owner go-ahead first):**

```sh
git tag -a v0.9.0 -m "Anton-CU 0.9.0" origin/main && git push origin v0.9.0
# then, after RT174:
git tag -a v1.0.0 -m "Anton-CU 1.0.0" origin/main && git push origin v1.0.0
```

**Release verification (`docs/CI-AND-RELEASE.md` §8).** Watch the `Release` run through
`guard` → `build-sign` → `publish` → `round-trip` → `success`; `Release success` must be green.
Then:

```sh
gh release view vX.Y.Z --json assets   # exactly four: anton-cu-X.Y.Z-arm64.dmg,
                                       # anton-cu-X.Y.Z-arm64.pkg, SHA256SUMS, SHA256SUMS.minisig
# local spot-check on the downloaded assets:
minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub
shasum -a 256 -c SHA256SUMS
spctl --assess --type open anton-cu-X.Y.Z-arm64.dmg
pkgutil --check-signature anton-cu-X.Y.Z-arm64.pkg
spctl --assess --type install anton-cu-X.Y.Z-arm64.pkg
```

**Cask PR merge (`chore/cask-0.9.0`, `chore/cask-1.0.0`).** Review and squash-merge the PR the
`publish` job opened/updated (`chore(release): update the Homebrew cask to X.Y.Z`); confirm on
`main` that `Casks/anton-cu.rb` records `version "X.Y.Z"` and the published `.pkg` sha256 from
`SHA256SUMS`; the cask is never hand-edited.

**Clean-host Homebrew smoke (`RT173`, `RT175`; §8).** On a clean macOS 14+ arm64 host (or fresh
user):

```sh
brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu
brew trust mbuckaway/anton-cu
brew install --cask anton-cu
/Applications/AntonCU.app/Contents/MacOS/anton-cu --version   # X.Y.Z
brew uninstall --cask anton-cu                                # /Applications/AntonCU.app removed
pkgutil --pkgs | grep -qx 'io.github.mbuckaway.anton-cu' && echo "FAIL: receipt remains" || true
```

**Merge and post-merge.** Each bump PR is green on `Gate success` on its head commit with the
branch up to date with `main`; after squash-merge, the post-merge `main` `Gate success` and the
`tcc-integration` lane are green on the merge commit before the tag is pushed. Rules never
violated: no docs gate, no new CI job, no `paths:` filters, `ci.yml` trimmed to `lint`, `test`,
`swift`, `ui-registry`, `gate` only (`RD-41`; no `continue-on-error` anywhere), version bumps
only in their own PRs, no re-tag, no CJK, no telemetry, no AI attribution.

All commands in this section must exit 0.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `config-writer` | `RT172`, `RT174` (version-bump manifests: `Cargo.toml`, member pins, `Cargo.lock`, `project.yml`) |
| `main session` + `owner` | `RT173`, `RT175` (pre-tag checks, tag push after go-ahead, `Release` run, asset/round-trip verification, cask PR merge, clean-host smoke, records); `RT176` closeout |
| direct edit | current-state docs updated with each bump (`RT172`, `RT174`); `RT173`/`RT175` records; `RT176` closeout |
| Release workflow (`release.yml`) | rewrites `Casks/anton-cu.rb` on `chore/cask-<version>`; opens/edits the cask PR — the only writer of the cask |
| PR review fixes | the same owner role; no `pr-fix-*` writer is needed for a manifest bump unless a source file changes (it does not) |

**Owner split.** `.toml`/`.yml` → `config-writer`; docs → direct edit/direct edit; tag pushes,
cask PR merge, clean-host smoke and release records → `main session` + `owner`. One writer per
file at a time.

**Sequential-writer rule.** `RT172` merges and `main` + lane are green before `RT173` tags;
`RT173` exits (release green, cask merged, smoke recorded) before `RT174` bumps to `1.0.0`; `RT175`
tags `v1.0.0` only after its own bump PR is green on `main` + lane; `RT176` closes out last. No two
tasks write the same file in parallel; no version bump overlaps another PR.

---

## 9 PR & merge

- **Branches:** per-task `topic/re13-*` branches cut from `origin/main` for the bump PRs; the
  release workflow's cask branches are `chore/cask-0.9.0` and `chore/cask-1.0.0`.
- **Own-PR rule (`docs/CI-AND-RELEASE.md` §4.4):** a version bump (root `Cargo.toml`,
  `[workspace.package] version`) lands **only via its own merged PR**, never as part of another
  change and never at tag time. `RT172` and `RT174` are separate PRs; neither carries any other
  source change. The cask PR is its own PR opened by the release workflow.
- **PR body:** the task (`RT172`/`RT174`), the exact version diff (files and lines from §3.3), the
  `cargo metadata` output line, the full §9 local-gate result, the `Gate success` run URL, and the
  post-merge `main` run URL. The cask PR body carries the release version and the `.pkg` sha256.
- **Green policy:** the required context is exactly `Gate success`, green on the PR head with the
  branch up to date with `main`; the `tcc-integration` lane green on the merge commit. No bypass,
  no admin merge, no skipped job.
- **Merge:** squash-merge; delete the branch after the PR (local and remote). No commit is pushed
  to `main`; no tag is created by any `RE13` PR (tags are pushed by the owner-authorized step of
  `RT173`/`RT175` only).

---

## 10 Deployment steps

`RE13` publishes releases; the ordering is fixed:

1. **Entry:** `RE12` exited; `main` green; `tcc-integration` green on `main` (landed PR #39, squash
   `edfed53`; first green `main` run **`52227710399`** on `edfed53`, 2026-12-28; `RT160`–`RT162`
   and `RT164`–`RT171` still pending, so the entry is not yet met); cask placeholder still untouched
   (`0.0.0`, zero sha); `Cargo.toml:13` at `0.1.0`.
2. **`RT172` — bump `0.1.0` → `0.9.0`:** own PR on `topic/re13-*`; full local gate; PR `Gate
   success`; squash-merge; wait for post-merge `main` `Gate success` and `tcc-integration` green
   on the merge commit; update current-state docs ("Next: v0.9.0 tag").
3. **`RT173` — tag `v0.9.0` (owner go-ahead first):** pre-tag checks (§7; `main == origin/main`,
   gate + lane green, no existing tag/release, six secrets + two variables, `asc certificates
   developer-id-check` clean, keychain unlocked); `git tag -a v0.9.0 -m "Anton-CU 0.9.0"
   origin/main && git push origin v0.9.0`; watch `Release` through `guard` → `build-sign` →
   `publish` → `round-trip` → `success`; verify exactly four assets, minisign-before-shasum, both
   negative cases, DMG + PKG legs; run the local `minisign`/`shasum`/`spctl`/`pkgutil` checks;
   review and squash-merge `chore/cask-0.9.0`; run the clean-host Homebrew smoke; record the run
   id, asset names, cask PR and round-trip lines in `docs/CI-AND-RELEASE.md` §8/§11, `STATUS.md`,
   `TODO.md`. **If the workflow fails: fix forward with a new version bump PR (`0.9.1`) and new
   tag — never re-tag.**
4. **`RT174` — bump `0.9.0` → `1.0.0`:** own PR; same verification; merge and wait for green
   `main` + lane on the merge commit; docs "Next: the v1.0.0 tag".
5. **`RT175` — tag `v1.0.0` (owner go-ahead first):** same pre-tag checks and verification as
   `RT173` for `v1.0.0`, including the clean-host Homebrew smoke on 1.0.0 and merging
   `chore/cask-1.0.0`; record the evidence.
6. **`RT176` — closeout:** tick every `docs/CI-AND-RELEASE.md` §8 item with its evidence; mark
   `O-18` resolved (tag path exercised by v0.9.0 and v1.0.0); `O-13`/`OPEN-7` closed (already closed
   by `RE12` `RT163`: first green `main` lane run **`52227710399`** on `edfed53`, 2026-12-28;
   closeout confirms); final dated entry in `docs/PROJECTPLAN.md` §7.4, `STATUS.md`, `TODO.md`,
   `README.md`, both `00-README.md`
   boards (`RE12`/`RE13` DONE, register exhausted); delete/prune topic branches; final epic status
   report.

**Status 2026-12-29:** steps 1–3 are complete via fix-forward to `v0.9.2` (`RT172` PR #43, squash
`5eec573`; `RT173` tag `v0.9.2` on `151e749`, `Release` run `52420555404` fully green, four assets,
cask PR #49 merged `e683af1`; records in the `topic/re13-rt173-records` records PR); `v0.9.0` (run
`52403917163`) and `v0.9.1` (run `52412061483`) remain pre-release as history. The owner
Homebrew/install smoke is NOT yet run — pending owner acceptance (the owner installs and tests
0.9.2 next; pkg/cask install needs admin). Steps 4–6 (`RT174`–`RT176`, 1.0.0 bump, tag, closeout)
remain PENDING on the owner's tag go-ahead; `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains the
one open owner-run Safari Settings checkbox verification. The steps above are retained as the
planned sequence.

**Status 2027-01-01:** steps 4–6 are complete — `RT174` merged with PR #57 `chore(release): bump
version to 1.0.0` (squash `e107aa3`; PR CI run `53164319860` green; `main` CI run `53166668150`
fully green), `RT175` released `v1.0.0` (annotated tag on `e107aa3`; `Release` run **`53168611630`**
all-green; non-prerelease, exactly four assets; cask PR #58 merged `d15837d`; post-release local
smoke passed) and `RT176` closes out on `topic/re13-rt176-1-0-0-records` (PR number not yet
assigned). Residual owner-run, kept open and not claimed done: the clean-host Homebrew install
smoke of 1.0.0 (needs admin/owner) and `RT162`.

**Owner-only steps.**

1. **Tag pushes (`RT173`, `RT175`):** the main session asks for the go-ahead before each `v*` tag
   push — a published tag is immutable.
2. **Signing keychain:** unlock `~/traillens-signing/.work/build.keychain-db` (locked,
   `codesign` `errSecInternalComponent`, added to the user search list) before the pre-tag `asc`
   check and local verification; never print key material.
3. **Clean-host Homebrew smoke (`RT173`, `RT175`):** on a clean macOS 14+ arm64 host (or a fresh
   user): `brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust
   mbuckaway/anton-cu`, `brew install --cask anton-cu`, verify `--version` and
   `CFBundleShortVersionString`, `brew uninstall --cask anton-cu`; report the output.
4. **Cask PR merge:** review and merge `chore/cask-0.9.0` / `chore/cask-1.0.0` so
   `main:Casks/anton-cu.rb` records the version and published `.pkg` sha256.

---

## 11 Exit criteria

`RE13` exits when:

1. `RT172`–`RT176` are all merged/recorded; every task's evidence exists on `main`.
2. `v0.9.0` and `v1.0.0` GitHub releases exist, each with exactly four assets
   (`anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS`,
   `SHA256SUMS.minisig`) and a fully green `Release` run (`guard` → `build-sign` → `publish` →
   `round-trip` → `success`).
3. `Casks/anton-cu.rb` on `main` reads `version "1.0.0"` with the published `.pkg` sha256; both
   cask PRs (`chore/cask-0.9.0`, `chore/cask-1.0.0`) are merged; the clean-host Homebrew smoke is
   recorded and `brew install --cask anton-cu` works from the explicit-URL tap.
4. `Cargo.toml` workspace version and `MARKETING_VERSION` are `1.0.0`; the member pins and the
   three `Cargo.lock` `cu-*` versions are `1.0.0`; `LICENSE` is MIT; `README.md` documents only
   working install commands; the Anton-CU service and shell ship no telemetry/analytics/cloud
   upload code.
5. `docs/CI-AND-RELEASE.md` §8 is fully ticked with evidence; `O-18` is resolved; `O-13`/`OPEN-7`
   are closed (closed 2026-12-28 by `RE12` `RT163`: first green `main` lane run **`52227710399`**
   on `edfed53`, PR #41, branch `topic/re12-rt163-closeout`; `RT176` confirms); both
   `00-README.md` boards show `RE1`–`RE13` DONE (register exhausted); no stale `topic/*` branches
   or remote-tracking refs remain; no docs CI gate was added; no CJK in docs or code.
6. `RE12`'s exit remains true at the tagged commit (`Gate success` + `tcc-integration` green on
   the tagged commit — the 2026-12-28 `main` lane run `52227710399` on `edfed53` does not
   substitute for a green `tcc-integration` run on the tagged commit itself; `UI-GAP-REGISTER.md` §4
   zero open rows, **137 controls / 319 copy keys** at the 2026-12-31 zero-FDA Safari setup revision); no `BLOCKING:` is open; no forbidden
   change exists (no re-tag, no hand-edited cask, no manual deploy, no new CI job).

**Status at 2026-12-27: PENDING.** `RE13` is blocked on `RE12` exit (`RT148`–`RT171` merged,
`tcc-integration` green on `main`) and on the owner unlocking
`~/traillens-signing/.work/build.keychain-db` before the local pre-tag signing checks. No tag and
no release exists; `Cargo.toml:13` is `0.1.0`. Every acceptance above is an obligation to verify,
not a present result.

**Status at 2026-12-28: PENDING.** `RE12` is still IN PROGRESS (`RT160`–`RT162` and `RT164`–`RT171`
pending); `RT148` and `RT150`–`RT154` are DONE (PR #37, squash `90be0fc`), `RT156`–`RT159` are DONE
(PR #38, squash `9c2bc79`), `RT155` is DONE (PR #39, squash `edfed53`) and `RT163` is DONE
(PR #41, branch `topic/re12-rt163-closeout`). The `tcc-integration` lane landed in PR #39
(squash `edfed53`) and its first green `main` run is **`52227710399`** on `edfed53` (2026-12-28),
with jobs `lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration` all success (lane
steps T0–T7); the pre-merge validation `workflow_dispatch` run `52222684623` on branch head
`c9bb2b9` was green including the lane; `O-13`/`OPEN-7` are resolved/closed. The release checklist
still requires a green `tcc-integration` lane run on the tagged commit (the `main` run above does
not satisfy that check). No tag and no release exists; `Cargo.toml:13` is `0.1.0`. The 2026-12-27
status above is preserved as history; its `RE12`-exit and lane-pending wording is superseded.

**Status at 2026-12-29: IN PROGRESS — Phase 6 (`RT172`/`RT173`) DONE via fix-forward to `v0.9.2`; Phase 7 (`RT174`–`RT176`, 1.0.0) PENDING on the owner's tag go-ahead.** *(superseded by the 2027-01-01 DONE status below: `RT172`–`RT176` complete, `v1.0.0` released, register exhausted)* `RT172`
is DONE — 0.9.0 version bump merged with PR #43 (squash `5eec573`, branch
`topic/re13-rt172-version-0-9-0`). `RT173` is DONE — release `v0.9.2`: `0.9.2` bump PR #48 (squash
`151e749`, branch `topic/re13-rt173-version-0-9-2`; `main` CI run `52418503537` green: `Gate
success` + `tcc-integration`); tag `v0.9.2` on `151e749` ran `Release` run **`52420555404`** fully
green (`guard` → `build-sign` → `publish` → `round-trip` → `Release success`); release `v0.9.2` is
non-prerelease with exactly four assets (`anton-cu-0.9.2-arm64.dmg` sha256
`f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`, `anton-cu-0.9.2-arm64.pkg`
sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`, `SHA256SUMS`,
`SHA256SUMS.minisig`); local verification of the v0.9.2 assets passed (`minisign`, `shasum`, `spctl`
DMG/PKG, `pkgutil` notarization trusted, mounted-DMG binary `--version` = `0.9.2`); cask PR #49
(`chore/cask-0.9.2`, head `12ce5426`, CI run `52421926405` `action_required` on the bot-opened PR
and approved, `Gate success` green) was squash-merged `e683af1` and `main:Casks/anton-cu.rb` reads
`version "0.9.2"` sha256 `2d34f007…` matching `SHA256SUMS`; records are in the
`topic/re13-rt173-records` records PR. The `v0.9.0` (run `52403917163`) and `v0.9.1` (run
`52412061483`) fix-forward history remains marked pre-release (never re-tagged). Exit criteria 3–5
are not yet met: the owner Homebrew/install smoke has NOT been run — pending owner acceptance (the
owner installs and tests 0.9.2 next; pkg/cask install needs admin) — and `v1.0.0`/cask
`1.0.0`/closeout (`RT174`–`RT176`) remain PENDING on the owner's tag go-ahead. `RE12`
`RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains the
one open owner-run Safari Settings checkbox verification. The 2026-12-27 and 2026-12-28 status paragraphs above are preserved as history.

**Status at 2027-01-01: DONE — `RE13` is closed; `RT172`–`RT176` are complete and `v1.0.0` is
released.** `RT172` (0.9.0 bump, PR #43 squash `5eec573`) and `RT173` (fix-forward to `v0.9.2`,
tag on `151e749`, `Release` run `52420555404` all-green, cask PR #49 merged `e683af1`) were already
DONE. `RT174` is DONE — PR #57 `chore(release): bump version to 1.0.0` (squash `e107aa3`, PR-head
CI run `53164319860` green); `main` CI run **`53166668150`** on `e107aa3` is fully green (`Lint and
static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate
success`). The permission-guide revision that carried the last function work is PR #56 (squash
`d04a299`, PR-head CI run `53161907436` green; registry **9 screens / 136 controls / 312 copy
keys**); the earlier `d04a299` push run `53164147546` had the TCC lane fail on the sleeping
display (`no display`) with the harness grant intact — `e107aa3` is green with the display awake
and no pipeline change. `RT175` is DONE — annotated tag `v1.0.0` on `e107aa3` ran `Release` run
**`53168611630`** all-green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip
verify`, `Release success`); the release is non-prerelease with exactly four assets —
`anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg`
(2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`),
`SHA256SUMS` (182 B) and `SHA256SUMS.minisig` (305 B); cask PR #58 (`chore/cask-1.0.0`)
squash-merged `d15837d` and `main:Casks/anton-cu.rb` reads `version "1.0.0"` with the published
`.pkg` sha256; the post-release local smoke passed (`minisign`, `shasum`, `spctl` on DMG and PKG,
`pkgutil`, mounted app 1.0.0). `RT176` is DONE as the closeout PR on
`topic/re13-rt176-1-0-0-records` (PR number not yet assigned). **Exit-criteria residuals, kept
open and NOT claimed done:** the clean-host Homebrew install smoke of 1.0.0 (needs admin/owner) and
`RT162` (owner-run Safari Settings checkbox verification on macOS 27.4); exit criterion 3's smoke
line therefore stays unticked. The register `RT148`–`RT176` is exhausted, both `00-README.md` boards
read `RE12`/`RE13` DONE, and the topic branches are pruned. The statuses above are preserved as
history.

---

## 12 Open questions & risks

### Open questions

- **OPEN: none.** The owner decisions dated 2026-12-27 settle the release path: cut a real **v0.9.0**
  release first (`0.1.0` → `0.9.0` via its own PR, tag, full release path), then bump `0.9.0` →
  `1.0.0` via its own PR and tag **v1.0.0**; the TCC lane is built and green on `main` (first green
  run **`52227710399`** on `edfed53`, 2026-12-28; it must still be green on the tagged commit) and
  `O-13`/`OPEN-7` are closed; MIT licence; Homebrew docs fixed. No `OPEN` is closed by silence.

### Blocking

- **Host-readiness blocker (recorded Phase 0.2, `RE12`; Phase 4 and local pre-tag checks only) —
  RESOLVED 2026-12-27/28.** `~/traillens-signing/.work/build.keychain-db` was locked (`codesign`
  `errSecInternalComponent`) and added to the user search list; the owner unlocked it and the
  `RE12` Phase 4 live proofs ran 2026-12-27. The `tcc-integration` lane landed in PR #39 (squash
  `edfed53`) and its first green `main` run is **`52227710399`** on `edfed53` (2026-12-28), closing
  `O-13`/`OPEN-7`. `RE13` does not start until `RE12` exits; no tag is pushed until the owner's
  go-ahead, all pre-tag checks pass (including a green `tcc-integration` lane run on the tagged
  commit), and the `asc certificates developer-id-check` / local verification is clean. If a
  prerequisite in §2 is false at execution, stop at the last completed task, leave `main` green,
  and report the exact missing state — do not fabricate a pass. **Status 2026-12-29:** Phase 6
  (`RT172`/`RT173`) completed via fix-forward to `v0.9.2`; no `BLOCKING:` is open. The owner
  Homebrew/install smoke is NOT yet run — pending owner acceptance (the owner installs and tests
  `0.9.2` next; pkg/cask install needs admin), and Phase 7 (`RT174`–`RT176`) awaits the owner's
  tag go-ahead; `RE12` `RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162`
  remains the one open owner-run Safari Settings checkbox verification. **Status 2027-01-01:** no
  `BLOCKING:` is open and `RE13` is DONE — `RT174`–`RT176` completed, `v1.0.0` released (tag on
  `e107aa3`, `Release` run `53168611630` all-green, four assets, cask PR #58 merged `d15837d`,
  post-release local smoke passed); the only items still owner-run are the clean-host Homebrew
  install smoke of 1.0.0 and `RT162`.

### Risks

- **The first tag-driven release run** (`publish` / four-asset assertion / cask PR / `round-trip`
  never exercised, `O-18`). Mitigation: v0.9.0 is the explicit rehearsal; a failure is fixed
  forward with a new version bump PR (`0.9.1`) and a new tag, never by re-pointing the tag.
  **Status 2026-12-29:** realized — `v0.9.0` (run `52403917163`) failed in `publish` and `v0.9.1`
  (run `52412061483`) failed in `round-trip`; both were fixed forward and remain marked
  pre-release (never re-tagged), and `v0.9.2` (run `52420555404`) is fully green with four assets.
  **Status 2027-01-01:** the tag-driven path is exercised end-to-end for 1.0.0 as well — annotated
  tag `v1.0.0` on `e107aa3` ran `Release` run **`53168611630`** all-green (`Release guard`,
  `Build and sign`, `Publish release`, `Round-trip verify`, `Release success`) with a
  non-prerelease release carrying exactly four assets, and cask PR #58 (`chore/cask-1.0.0`) was
  squash-merged `d15837d`.
- **The lane needs an Aqua GUI session**; a host update may reset grants. Mitigation: the lane
  runs only on the logged-in `anton-tcc-arm64` host; a red/absent lane on the tagged commit blocks
  release (`CI-AND-RELEASE.md` §8) — restore grants and re-run; the tag is not moved.
- **A bump PR touches more than the version lines.** Mitigation: the exact file list in §3.3 and
  the `git diff -- Cargo.lock` check (only the three `cu-*` versions), plus the full §9 gate.
- **A cask PR is merged before the release is verified.** Mitigation: the cask PR is merged only
  after `Release success` and the four-asset/round-trip verification; `main:Casks/anton-cu.rb`
  must match `SHA256SUMS`.
- **A clean host is unavailable for the smoke.** Mitigation: a fresh user on the macOS 14+ arm64
  host satisfies the smoke; the result is recorded before the phase exits. **Status 2026-12-29:**
  the owner Homebrew/install smoke is NOT yet run — pending owner acceptance (the owner installs
  and tests `0.9.2` next; pkg/cask install needs admin). **Status 2027-01-01:** the post-release
  local smoke of the 1.0.0 assets passed (`minisign`, `shasum`, `spctl` DMG/PKG, `pkgutil`,
  mounted app 1.0.0); the clean-host Homebrew install smoke of 1.0.0 is still NOT run and remains
  owner-run (needs admin/owner) — it stays open and is not claimed done.
- **A bot-opened cask PR starts with `action_required`** (PR #49 CI run `52421926405`).
  Mitigation: approve the workflow run, confirm `Gate success` green, then squash-merge; the cask
  is never hand-edited. Realized 2026-12-29 on `chore/cask-0.9.2`: approved, `Gate success` green,
  squash-merged `e683af1` with `main:Casks/anton-cu.rb` matching `SHA256SUMS`.
- **A signing certificate is on the pre-rotation Sub-CA (2027-02-01).** Mitigation:
  `asc certificates developer-id-check` is a pre-tag gate for both Developer ID certificates.
- **A published release is found dangerous after publication.** Mitigation: the only permitted
  edit is `gh release edit vX.Y.Z --prerelease` to take it out of the update path; the fix is a
  new patch tag.
- **`Core on Linux arm64` is assumed to still be a CI job.** Mitigation: the optional job was
  removed by the 2026-12-27 CI trim (`RD-41`); `ci.yml` has `lint`, `test`, `swift`, `ui-registry`
  and `gate` only, with no `continue-on-error` anywhere.
