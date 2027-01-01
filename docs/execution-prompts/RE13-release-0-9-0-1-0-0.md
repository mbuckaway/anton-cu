> Paste everything below the rule into the executing agent.

---

# RE13 — 0.9.0 rehearsal and 1.0.0 release (Phases 6–7)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this prompt says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). The branch is not merged or released: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead) remain open. Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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

You own **RE13** as the `main session` coordinator with `config-writer` for the version-bump
manifests and the `owner` for tag go-ahead, signing-keychain unlock, cask PR merge and the
clean-host Homebrew smoke. RE13 executes the 2026-12-27 completion plan's Phases 6–7: exercise the
tag-driven release pipeline end-to-end for the first time with a real **v0.9.0** rehearsal release
(`0.1.0` → `0.9.0` via its own PR, tag, full release path), then bump `0.9.0` → `1.0.0` via its own
PR and tag **v1.0.0**; merge the cask PRs, record the clean-host smoke, and close the register.
It matters because `O-18` records that `publish`, the four-asset assertion, the cask PR and
`round-trip` have never been exercised, and 1.0 is a claim the repo must be able to prove.

This prompt and `docs/epic-task-sheets/RE13-release-0-9-0-1-0-0.md` are a 1:1 pair: same epic, same
tasks `RT172`–`RT176`, same phase/owner/exit mapping, same gate. If they ever differ, the sheet is
the authority for scope and this prompt for execution order.

**Status (2026-12-27): PENDING.** *(superseded by the 2026-12-29 status below: `RT172`/`RT173` DONE
via fix-forward to `v0.9.2`; `RT174`–`RT176` remain PENDING)* Blocked on `RE12` exit (`RT148`–`RT171` merged,
`tcc-integration` green on `main`) and on the owner unlocking
`~/traillens-signing/.work/build.keychain-db` before the local pre-tag signing checks. No tag and
no release exists; `Cargo.toml:13` is `0.1.0`; `Casks/anton-cu.rb:5-6` is the `0.0.0` / zero-sha
placeholder.

Dated supersession note (2026-12-28): `RE12` `RT155`/`RT163` are DONE — the `tcc-integration` job
landed via PR #39 (squash `edfed53`), the runner `markmacmini-2` is registered and online since
2026-12-27 (`anton-tcc-arm64`), the first green lane run on `main` is CI run `52227710399` (push,
head `edfed53`, 2026-12-28, TCC integration success), and pre-merge `workflow_dispatch` validation
run `52222684623` (head `c9bb2b9`) was green including the lane; `O-13` and `OPEN-7` are
RESOLVED/CLOSED. The `tcc-integration` green-on-`main` part of the block above is satisfied; `RE13`
remains PENDING on the rest of `RE12` exit (`RT160`–`RT171` PENDING).

**Status (2026-12-29): IN PROGRESS — `RT172`/`RT173` DONE via fix-forward to `v0.9.2`; `RT174`–`RT176` PENDING on the owner's tag go-ahead.** *(superseded by the 2027-01-01 status below: `RT172`–`RT176` DONE, `v1.0.0` released via `Release` run `53168611630`, cask PR #58 merged `d15837d`)*
`RT172` is DONE — 0.9.0 version bump merged with PR #43 (squash `5eec573`, branch
`topic/re13-rt172-version-0-9-0`). `RT173` is DONE — release `v0.9.2` (2026-12-29): the `0.9.2`
patch bump merged with PR #48 (squash `151e749`, branch `topic/re13-rt173-version-0-9-2`; `main` CI
run `52418503537` green: `Gate success` + `tcc-integration`); tag `v0.9.2` on `151e749` ran
`Release` run **`52420555404`** fully green (`guard`, `build-sign`, `publish`, `round-trip`,
`Release success`); release `v0.9.2` is non-prerelease with exactly four assets
(`anton-cu-0.9.2-arm64.dmg`, sha256 `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`;
`anton-cu-0.9.2-arm64.pkg`, sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`;
`SHA256SUMS`; `SHA256SUMS.minisig`); local verification of the v0.9.2 assets passed (`minisign`,
`shasum -a 256 -c`, `spctl` on DMG/PKG, `pkgutil` notarization trusted, mounted-DMG binary
`--version` = `0.9.2`); cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`, CI run `52421926405`
`action_required` on the bot-opened PR, approved, `Gate success` green) was squash-merged `e683af1`
and `main:Casks/anton-cu.rb` reads `version "0.9.2"` sha256 `2d34f007…` matching `SHA256SUMS`;
records are in the `topic/re13-rt173-records` records PR. Fix-forward history (never re-tagged):
tag `v0.9.0` on `5eec573` ran `Release` run `52403917163` (`guard`/`build-sign` green, four assets
uploaded, `publish` failed on a `gh release view --jq -r` invocation bug, `round-trip` skipped;
`v0.9.0` marked pre-release per §10; fix PR #44, squash `76b0823`); `0.9.1` bump PR #45 (squash
`ed7fcd0`), tag `v0.9.1` ran `Release` run `52412061483` (`guard`/`build-sign` green, `publish`
failed at cask PR creation with `GitHub Actions is not permitted to create or approve pull
requests`, repo setting `can_approve_pull_request_reviews: true` enabled with default workflow
permissions left at read, attempt 2 `publish` green with cask PR #46 closed and branch deleted,
then `round-trip` failed on `gh release download` without `--repo` after `cd`; `v0.9.1` marked
pre-release; fix PR #47, squash `3d5a6ba`). The owner Homebrew/install smoke is NOT yet run —
pending owner acceptance (the owner installs and tests 0.9.2 next; pkg/cask install needs admin).
`RT174`–`RT176` (1.0.0 bump, tag, closeout) remain PENDING on the owner's tag go-ahead; `RE12`
`RT161` is superseded/closed 2026-12-31 by the zero-FDA Safari setup design; `RT162` remains the
one open owner-run Safari Settings checkbox verification. The 2026-12-27 status and the 2026-12-28 note above are the historical record.

**Status (2027-01-01): DONE — `RT172`–`RT176` complete, `v1.0.0` released, register exhausted.**
PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari;
registry **9 screens / 136 controls / 312 copy keys**) is squash `d04a299` with PR-head CI run
`53161907436` green. `RT174` is DONE — PR #57 `chore(release): bump version to 1.0.0` (squash
`e107aa3`, PR CI run `53164319860` green); `main` CI run **`53166668150`** on `e107aa3` is fully
green (`Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC
integration`, `Gate success` — the earlier `d04a299` push run `53164147546` had the TCC lane fail
on the sleeping display, `no display`, harness grant intact; `e107aa3` is green with the display
awake and no pipeline change). `RT175` is DONE — annotated tag `v1.0.0` on `e107aa3` ran `Release`
run **`53168611630`** all-green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip
verify`, `Release success`); the release is non-prerelease with exactly four assets
(`anton-cu-1.0.0-arm64.dmg` 3,371,738 B sha256
`2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`; `anton-cu-1.0.0-arm64.pkg`
2,978,393 B sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`;
`SHA256SUMS` 182 B; `SHA256SUMS.minisig` 305 B); cask PR #58 (`chore/cask-1.0.0`) squash-merged
`d15837d`, `main:Casks/anton-cu.rb` at `version "1.0.0"` with the PKG sha256, and the post-release
local smoke passed (`minisign`, `shasum`, `spctl` on DMG/PKG, `pkgutil`, mounted app 1.0.0).
`RT176` is the closeout PR on `topic/re13-rt176-1-0-0-records` (PR number not yet assigned).
**Residual owner-run items, kept open and not claimed done:** the clean-host Homebrew install
smoke of 1.0.0 (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on
macOS 27.4). All `topic/*` and `chore/cask-*` branches are pruned; the register `RT148`–`RT176` is
exhausted; both `00-README.md` boards read `RE12`/`RE13` DONE.

**Writer and coverage mandates.** `config-writer` for the version-bump manifests; docs through
direct edit/direct edit; the release workflow's `publish` job is the only writer of
`Casks/anton-cu.rb` — never hand-edit the cask. No source test is invented for a manifest bump:
each bump PR is verified by the `cargo metadata` unique-version assert, the full
`docs/CI-AND-RELEASE.md` §9 local gate, PR `Gate success`, and the post-merge `main` `Gate success`
plus `tcc-integration` green on the merge commit. Rust coverage stays **90% line and 90% branch**,
non-zero raw counts, never excluded beyond `src/main.rs`, never lowered, never satisfied by a
filtered or feature-off suite; Swift ≥ 90% line on touched files; this epic adds no `.rs`/`.swift`
file and changes no exclusion. A release is green only when `Release success` is green with the
four assets and the round-trip proof — `publish` alone is not the proof.

**Owner split.** `.toml`/`.yml` → `config-writer`; docs → direct edit/direct edit; tag pushes,
cask PR merge, clean-host smoke and release records → `main session` + `owner`. One writer per
file at a time.

## Read first (in order)

1. `README.md` — repository orientation. `AGENTS.md` does not exist at this revision; if it lands
   before execution it is read first and wins over this list.
2. **The approved 2026-12-27 completion plan** — single source of truth for `RT172`–`RT176`,
   Phases 6–7, the "Owner-only steps", "Risks and honest limitations" and "Completion criteria".
3. `docs/PROJECTPLAN.md` — §2.1–§2.2 (`RE13` row and dependency), §3 Phases 6–7, §4 `RE13`
   (`RT172`–`RT176`), §5.1, §7.1 (`M10`), §7.3, §7.4 (registered by `RT148`).
4. `docs/CI-AND-RELEASE.md` — §1 invariants, §2.1–§2.3 (runner labels, tool pins, credential names
   only), §3.2–§3.3 (`release.yml`, the rehearsal path), §4.4 (version bump only via its own PR),
   §4.5 branch protection, §5.1 (trigger and guard), §5.2–§5.8 (build/sign/notarize/checksums/
   publish/cask/round-trip), §5.7.1 (the cask PR `chore/cask-<version>`), §8 (release checklist),
   §9 (local gate), §10 (rollback), §11 (`O-13`, `O-18`, `SIGN-1`).
5. `Casks/anton-cu.rb` — placeholder `0.0.0` / zero sha; rewritten only by the `publish` job.
6. `docs/runbooks/release-signing.md` — the manual fallback (same script, owner approval first,
   never a precedent) and the explicit-URL tap form.
7. `apps/AntonCU/project.yml` (`:38` `MARKETING_VERSION`), `Cargo.toml` (`:13`),
   `crates/cu-macos/Cargo.toml` (`:23,37`), `crates/cu-service/Cargo.toml` (`:26,27,35`),
   `Cargo.lock` (`:99-131`).
8. `docs/PARITY.md` §Gate summary (the 1.0 shipped-state facts the closeout may cite).
9. `STATUS.md`, `TODO.md`, `README.md`, `docs/epic-task-sheets/00-README.md`,
   `docs/execution-prompts/00-README.md`.
10. **Standards:** `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLELANG.md`,
    `CODINGSTANDARDS-SIMPLECODE.md` (from `~/.agents/standards/`); `docs/PROJECTPLAN.md` §5.
11. **Rules:** `~/.agents/rules/global-hard-rules.md`, `~/.agents/rules/coding-guidelines.md`,
    `~/.agents/rules/secrets.md` (never ask for or emit a credential).
12. This pair: `docs/epic-task-sheets/RE13-release-0-9-0-1-0-0.md` (scope authority) and this
    prompt.

### UI contract (read first)

RE13 changes no control or UI copy; the closeout cites the frozen counts.

| Document | What it governs |
|---|---|
| `docs/ui/UI-INVENTORY.md` | the generated **137-control** inventory (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12; with `panel-dashboard.quit`) and 319 copy keys at the 2026-12-31 zero-FDA Safari setup revision the closeout cites (121 controls at the 2026-12-28 revision); reconciled 2027-01-01: **136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) |
| `docs/ui/UI-GEOMETRY.md` | the measured panel/HUD/preview geometry (panel height check after RC-05) |
| `docs/ui/UI-GAP-REGISTER.md` | §4 must have zero open rows (`RC-05`, `RC-06`, `RE6-O4` closed; `PR-16` closed as superseded 2026-12-31; `OPEN-1` copy-only pending `RT162`) at closeout |
| `docs/ui/README.md` | index, authority order, security posture; no stale count in the closeout |

## Mission

**Outcome.** The tag-driven release path is rehearsed with a real **v0.9.0** release, then shipped
as **v1.0.0**. Both GitHub releases exist with exactly four assets
(`anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS`,
`SHA256SUMS.minisig`), both `Release` runs are fully green through `guard` → `build-sign` →
`publish` → `round-trip` → `success`, the cask PRs `chore/cask-0.9.0` and `chore/cask-1.0.0` are
merged so `main:Casks/anton-cu.rb` reads `version "1.0.0"` with the published `.pkg` sha256, the
clean-host Homebrew smoke is recorded, `O-18` is resolved, `O-13`/`OPEN-7` are closed and the
register is exhausted.

**Release-bump file list (exact; `RT172` sets `0.9.0`, `RT174` sets `1.0.0`).**

| File | Line(s) | Change |
|---|---|---|
| `Cargo.toml` | `:13` | `[workspace.package] version` -> target |
| `crates/cu-macos/Cargo.toml` | `:23,37` | `cu-core` path-dep pins -> target |
| `crates/cu-service/Cargo.toml` | `:26,27,35` | `cu-core`/`cu-macos` path-dep pins -> target |
| `Cargo.lock` | `:100,113,131` (names at `:99,112,130`) | the three `cu-*` version lines only -> target |
| `apps/AntonCU/project.yml` | `:38` | `MARKETING_VERSION` -> target; leave `CURRENT_PROJECT_VERSION` |

The diff is version lines only. Verify `cargo metadata --no-deps --format-version 1 --locked`
reports a unique `version` equal to the target and `git diff -- Cargo.lock` touches only the three
`cu-*` lines. The cask is not touched by a bump PR.

**Ordered deliverables.**

1. **`RT172` — 0.9.0 version bump (its own PR, `CI-AND-RELEASE.md` §4.4)** (`config-writer`) — **DONE: merged with PR #43 (squash `5eec573`, branch `topic/re13-rt172-version-0-9-0`)**:
   apply the release-bump file list at `0.9.0`; regenerate `Cargo.lock`; direct edit updates
   current-state docs ("Next: v0.9.0 tag"); run the full local gate + `cargo metadata` assert; PR
   `Gate success`; squash-merge; wait for post-merge `main` `Gate success` and `tcc-integration`
   green on the merge commit. Do not touch the cask.
2. **`RT173` — tag `v0.9.0`, release run, cask PR, smoke, records** (`main session` + `owner`) — **DONE via fix-forward to `v0.9.2` (2026-12-29): tag `v0.9.2` on `151e749`, `Release` run `52420555404` fully green, four assets, cask PR #49 merged `e683af1`; records in the `topic/re13-rt173-records` records PR; owner Homebrew/install smoke pending owner acceptance** (history: `v0.9.0` `52403917163` and `v0.9.1` `52412061483` marked pre-release):
   owner go-ahead first; pre-tag checks (`main == origin/main`; `Gate success` + `tcc-integration`
   green on the commit; no existing `v0.9.0` tag/release; six secrets + two variables present,
   names only; `asc certificates developer-id-check` clean; keychain unlocked); `git tag -a v0.9.0
   -m "Anton-CU 0.9.0" origin/main && git push origin v0.9.0`; watch `Release` through `guard ->
   build-sign -> publish -> round-trip -> success`; verify exactly four assets, minisign-before-
   shasum, both negative cases, DMG + PKG legs; verify locally with `minisign -Vm`,
   `shasum -a 256 -c`, `spctl --assess --type open` on the DMG, `pkgutil --check-signature` +
   `spctl --assess --type install` on the PKG; review and squash-merge `chore/cask-0.9.0`; run the
   Homebrew smoke from the explicit-URL tap (owner on a clean host or fresh user, or local install
   -> `--version` = 0.9.0 -> uninstall); record the run id, asset names, cask PR and round-trip
   lines in `docs/CI-AND-RELEASE.md` §8/§11, `STATUS.md`, `TODO.md`. **If the workflow fails, fix
   forward with a new version bump PR (`0.9.1`) and new tag — never re-tag.**
3. **`RT174` — 1.0.0 version bump (its own PR)** (`config-writer`) — **DONE: merged with PR #57 `chore(release): bump version to 1.0.0` (squash `e107aa3`; PR CI run `53164319860` green; `main` CI run `53166668150` fully green)**: apply the release-bump file
   list at `1.0.0`; docs "Next: the v1.0.0 tag"; merge and wait for green `main` + lane on the
   merge commit.
4. **`RT175` — tag `v1.0.0`, release run, cask PR, clean-host smoke** (`main session` + `owner`) — **DONE: annotated tag `v1.0.0` on `e107aa3`, `Release` run `53168611630` all-green, four assets, cask PR #58 merged `d15837d`, post-release local smoke passed; the clean-host Homebrew install smoke of 1.0.0 remains owner-run**:
   same pre-tag checks and verification as `RT173` for `v1.0.0`, including the clean-host Homebrew
   smoke on 1.0.0 and merging `chore/cask-1.0.0`.
5. **`RT176` — closeout** (`main session`, direct edit) — **DONE: closeout PR on `topic/re13-rt176-1-0-0-records` (PR number not yet assigned)**: tick every `CI-AND-RELEASE.md` §8 item
   with its evidence; mark `O-18` resolved (tag path exercised by v0.9.0 and v1.0.0);
   `O-13`/`OPEN-7` closed; final dated entry in `docs/PROJECTPLAN.md` §7.4, `STATUS.md`, `TODO.md`,
   `README.md`, both `00-README.md` boards (`RE12`/`RE13` DONE, register exhausted); delete/prune
   topic branches; final epic status report.

**Fix-forward rule (never re-tag).** A published tag/release is immutable. Any failure in the
`v0.9.0` (or `v1.0.0`) `publish`/`round-trip`, or a release found dangerous after publication, is
fixed forward with a new version bump PR (`0.9.1` / `1.0.1`) and a new tag
(`docs/CI-AND-RELEASE.md` §10); the guard refuses a re-pointed tag. The only permitted edit to a
published release is `gh release edit vX.Y.Z --prerelease` to take a bad release out of the update
path.

**Epic exit.** Both releases exist with exactly four assets and green `Release` runs; both cask PRs
merged and `main:Casks/anton-cu.rb` reads `version "1.0.0"` with the published `.pkg` sha256;
clean-host smoke recorded; workspace version and `MARKETING_VERSION` are `1.0.0`; `LICENSE` MIT;
README only working install commands; `O-18` resolved; `O-13`/`OPEN-7` closed; both boards show
`RE1`–`RE13` DONE; no stale `topic/*` branches or refs; no docs gate; no new CI job; no CJK.

**Entry condition.** `RE12` has exited (`RT148`–`RT171` merged with `Gate success`; `main` green;
`tcc-integration` green on `main`; runner `anton-tcc-arm64` registered; `UI-GAP-REGISTER.md` §4
zero open rows; `LICENSE` MIT; **137 controls / 319 copy keys** at the 2026-12-31 zero-FDA Safari setup revision (121 controls at the 2026-12-28 revision); `O-13`/`OPEN-7` closed, `PR-16` closed as superseded, `OPEN-1` copy-only pending `RT162`); the owner
has unlocked `~/traillens-signing/.work/build.keychain-db`; a clean macOS 14+ arm64 host (or fresh
user) is available for the Homebrew smoke; the owner gives the go-ahead before each `v*` tag push.
If a condition is false, stop with a `BLOCKING:` line naming the exact missing state — do not
fabricate a pass.

## Rules of engagement

**Plan mode first.** Before editing, produce a plan that contains: (a) the read set above,
confirmed line by line; (b) the task order `RT172` → `RT173` → `RT174` → `RT175` → `RT176`; (c)
for `RT172`/`RT174` the exact version file list and the target version; (d) the pre-tag checks and
the tag command; (e) the release verification and cask/smoke steps; (f) the owner prerequisites
(keychain unlock, tag go-ahead, clean host); (g) the gate commands from the Validation gate. Do not
push or tag before the plan is recorded and the owner's go-ahead is received.

- **Branch:** per-task `topic/re13-*` branches cut from `origin/main` for the bump PRs; the cask
  branches are `chore/cask-0.9.0` and `chore/cask-1.0.0` (created by the release workflow). Never
  commit to `main`; squash-merge and delete the branch after the PR.
- **Own-PR rule (`docs/CI-AND-RELEASE.md` §4.4).** A version bump lands **only via its own merged
  PR**, never as part of another change and never at tag time. `RT172` and `RT174` are separate
  PRs; neither carries any other source change; the guard never rewrites `Cargo.toml` or
  `Cargo.lock`. The cask PR is its own PR opened by the release workflow — never hand-edited.
- **Per-task agent tag and serial writes.** `RT172`/`RT174` `config-writer` (+ direct edit for
  docs); `RT173`/`RT175` `main session` + `owner`; `RT176` `main session` direct edit. `RT172`
  merges and `main` + lane are green before `RT173` tags; `RT173` exits before `RT174` bumps;
  `RT175` tags only after its own bump PR is green on `main` + lane; `RT176` closes out last. One
  writer per file at a time; no version bump overlaps another PR.
- **Tag procedure.** Create the annotated tag on `origin/main` and push it only after the owner's
  go-ahead and all pre-tag checks pass: `git tag -a vX.Y.Z -m "Anton-CU X.Y.Z" origin/main && git
  push origin vX.Y.Z`. Never create or move a tag by any other route (`workflow_dispatch` never
  mints a release). A published tag is immutable: never move, delete, re-push or re-point it.
- **No docs gate, no new CI job.** Never add an automated docs check, the CI `docs` job, or
  `scripts/check-docs.sh`; never add or edit a CI job in `ci.yml`/`release.yml`; `Gate success`
  stays the only required context; no `paths:` filters; no `continue-on-error` anywhere. The
  optional `core-linux` job was removed by the 2026-12-27 CI trim (`RD-41`); `ci.yml` now has
  `lint`, `test`, `swift`, `ui-registry` and `gate` only. `tcc-integration` must be green on the
  tagged commit (release-blocking through §8, not a merge gate).
- **`OPEN:` handling.** No `OPEN` is open for this epic: the owner decisions dated 2026-12-27 are
  binding — v0.9.0 rehearsal first, then v1.0.0, each via its own bump PR and tag; the TCC lane is
  built and green on the tagged commit; MIT licence; Homebrew docs fixed. An `OPEN` is never closed
  by silence.
- **`BLOCKING:` handling.** The recorded host-readiness blocker is
  `~/traillens-signing/.work/build.keychain-db` locked (`codesign` `errSecInternalComponent`), added
  to the user search list: the owner must unlock it before the `asc certificates developer-id-check`
  pre-tag gate and local verification. If any other entry condition is false, stop at the last
  completed task, leave `main` green, and report the exact missing state. Never guess, stub, defer,
  or convert missing evidence to prose.
- **Do not invent runs, SHAs, asset names or evidence.** Record only the actual run id, the actual
  four asset names, the actual cask PR and the actual `round-trip` log lines; never invent a PR
  number, run id or SHA. Never hand-edit or `gh release upload` an asset, never run `notarytool` by
  hand, never re-sign locally, never replace an asset in the web UI. Never print a secret or key;
  never commit `docs/re/`, `dist/` or signing material; never add CJK/Chinese.
- **Change control.** A scope change updates `docs/PROJECTPLAN.md` and the design decision list in
  the same PR; ids append at the next free number and are never renumbered. A failed release is
  fixed forward (see the fix-forward rule), never by re-tagging.

## Development standards

- **Toolchain and pins.** Rust stable `1.100.0`, edition 2024, MSRV `1.85`, nightly
  `nightly-2026-12-01`; Swift/Xcode per `CI-AND-RELEASE.md` §2.2 (Xcode 16.4, Swift 6.1.2); release
  tool pins per §2.2 (XcodeGen 2.49.1, minisign 2.0.1, SwiftLint 0.65.1, SwiftFormat 0.64.7,
  pinned cargo tools, full-SHA actions). Never a floating channel.
- **Coverage.** Rust 90/90 floor unchanged (non-zero, `src/main.rs` only exclusion); Swift ≥ 90%
  line on touched files; no `.rs`/`.swift` file is added by this epic.
- **Unsafe, panics, dependencies.** No source change; `#![forbid(unsafe_code)]` and the workspace
  lints are untouched; no crate added or third-party version moved; `Cargo.lock` diff touches only
  the three `cu-*` version lines.
- **Version bumps.** Only via their own PR (`§4.4`); only the exact files/lines in the bump list;
  current-state docs updated with each bump; the cask is never touched by a bump PR.
- **Release and rollback.** The release pipeline is tag-driven and guarded; a release is green only
  when `Release success` is green with four assets and the round-trip proof; minisign is verified
  before `shasum`; both negative cases fail closed (byte-appended artifact rejected by `shasum`;
  tampered `SHA256SUMS` rejected by `minisign -Vm … -x SHA256SUMS.minisig`); a bad release is fixed
  forward with a new patch version and tag, never re-tagged.
- **Secrets and containment.** Credentials are names only; the signing key is never printed; no
  telemetry, no new listener, no manual deploy; no secrets in docs or logs.
- **Docs.** Relative links resolve; ids defined once and cited elsewhere; tables ascending; no
  invented facts; no CJK; `LICENSE` is MIT (© 2026 Mark Buckaway).

## Validation gate

Run from the repository root. Every command must exit 0.

**Bump PRs (`RT172`, `RT174`) — the full `docs/CI-AND-RELEASE.md` §9 local gate + the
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
`SHA256SUMS`. The cask is never hand-edited.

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
`tcc-integration` lane are green on the merge commit before the tag is pushed.

**Fix-forward.** If the `v0.9.0` (or `v1.0.0`) `Release` run fails, bump the patch version in a new
own PR (`0.9.1` / `1.0.1`), merge it, and tag the new version — never delete, move or re-push the
failed tag if a release exists under it.

All commands in this section must exit 0.

## Definition of done

- `RT172`–`RT176` are all complete: `RT172` and `RT174` merged on `main` as their own version-bump
  PRs with `Gate success` and post-merge `main` `Gate success` + `tcc-integration` green on the
  merge commits; `RT173` and `RT175` releases green with the recorded evidence; `RT176` closeout
  merged.
- `v0.9.0` and `v1.0.0` GitHub releases exist, each with exactly four assets
  (`anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS`,
  `SHA256SUMS.minisig`) and a fully green `Release` run (`guard` → `build-sign` → `publish` →
  `round-trip` → `success`); minisign-before-shasum, both negative cases fail closed, both DMG and
  PKG legs pass.
- `Casks/anton-cu.rb` on `main` reads `version "1.0.0"` with the published `.pkg` sha256; both cask
  PRs (`chore/cask-0.9.0`, `chore/cask-1.0.0`) are merged; the clean-host Homebrew smoke is
  recorded and `brew install --cask anton-cu` works from the explicit-URL tap.
- `Cargo.toml` workspace version and `MARKETING_VERSION` are `1.0.0`; the member pins and the
  three `Cargo.lock` `cu-*` versions are `1.0.0`; `LICENSE` is MIT; `README.md` documents only
  working install commands; the service and shell ship no telemetry/analytics/cloud upload code.
- `docs/CI-AND-RELEASE.md` §8 is fully ticked with evidence; `O-18` is resolved; `O-13`/`OPEN-7`
  are closed; both `00-README.md` boards show `RE1`–`RE13` DONE (register exhausted); no stale
  `topic/*` branches or remote-tracking refs remain; no docs CI gate was added; no CJK in docs or
  code.
- No `BLOCKING:` is open; no forbidden change exists (no re-tag, no hand-edited cask, no manual
  deploy, no new CI job, no version bump outside its own PR); no `TODO`/placeholder left in the
  closeout; no `todo!()`/`unimplemented!()` introduced.

## Finish

Hand back:

1. The bump PR links and branches (`topic/re13-*` for `RT172`/`RT174`), the two cask PR links
   (`chore/cask-0.9.0`, `chore/cask-1.0.0`), and the closeout commit/branch, each with its PR body
   carrying the task (`RTnn`), the exact version diff, the `cargo metadata` line, the local-gate
   result, the `Gate success` run URL, and the post-merge `main` run URL.
2. The release evidence for both versions: the annotated tag, the `Release` run id, the five job
   results (`guard`, `build-sign`, `publish`, `round-trip`, `Release success`), the four asset
   names, the `round-trip` log lines, the local `minisign`/`shasum`/`spctl`/`pkgutil` results, the
   cask PR numbers, and the clean-host Homebrew smoke output.
3. The pinned toolchain, stated once: Rust `1.100.0` (edition 2024), MSRV `1.85`, nightly
   `nightly-2026-12-01`, Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2, and the release tool pins
   from §2.2.
4. The final state: `Cargo.toml:13` and `project.yml:38` at `1.0.0`; `Casks/anton-cu.rb` at
   `version "1.0.0"` with the published `.pkg` sha256; `O-18` resolved; `O-13`/`OPEN-7` closed;
   both boards RE12/RE13 DONE; register exhausted.
5. Any `BLOCKING:` still open: the exact prerequisite that is false (e.g. the locked signing
   keychain, the lane not green on the tagged commit, the clean host unavailable), the last green
   commit, the branch left green at the last completed task, and the precise state needed to
   continue. Never describe unfinished work as done.
