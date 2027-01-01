> Paste everything below the rule into the executing agent.

---

# RE12 — Conformance closure (Phases 0–5)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this prompt says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures and the 03 card 430×293 figure (now 430×337, guide 430×366) are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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
> Access, the plist write, `mcp.safari.enable` or `webdriver_plist_denied`; the RT161/FDA wording
> and gates below are superseded/closed.** Verification: workspace tests pass; ShellKit 359 tests /
> 57 suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls
> + copy keys OK; `measure-mockups --check` 22 measurements match. See `docs/REVIEW-FINDINGS.md`
> 2026-12-31 (zero-FDA round).

You own **RE12** as the `main session` coordinator with the task writers named per task
(`tdd-swift-writer`, `tdd-rust-writer`, `tdd-typescript-writer`, `shell-code-writer`,
`config-writer`, direct edit) and the `owner` for host-only steps. RE12 executes the 2026-12-27
completion plan's Phases 0–5: restore a green `main` (fix the ShellKit fake-server race, `RT149`,
DONE — merged via PR #36, squash `86cb91e`), fix the dropped functional gaps (`preview.get` frame
producer, `screenshots_for` capture errors, `list_apps` usage flags, AX Electron/CEF heuristic,
documented limitations), build the
release-blocking `tcc-integration` lane on the self-hosted `anton-tcc-arm64` runner with live
grant-dependent proofs (`RT155`–`RT163`), and close every open UI decision and doc truth item
(RC-05 Quit control, RC-06 HUD nudge + persisted origin, RE6-O4 fallback (a), `PR-16` — closed as superseded 2026-12-31, `OPEN-1`,
MIT licence, Homebrew docs, docs truth sweep, conformance vectors, repo hygiene) — updated
2026-12-31: `PR-16`/`RT161` are superseded/closed by the zero-FDA Safari setup design; `RT162`
remains the one open owner-run Safari Settings checkbox verification. It matters
because `main` is red today and the product cannot ship `v0.9.0` or `v1.0.0` until every
release-blocking residual is closed with real evidence.

This prompt and `docs/epic-task-sheets/RE12-conformance-closure.md` are a 1:1 pair: same epic, same
tasks `RT148`–`RT171`, same phase/owner/exit mapping, same gate. If they ever differ, the sheet is
the authority for scope and this prompt for execution order.

**Status (2026-12-27): IN PROGRESS.** `RT148` registration artifact set and `RT150`–`RT154` are
**DONE — merged with PR #37** (`topic/re12-plan-registration`); `RT149` **DONE — merged via PR #36
(squash `86cb91e`, 2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted)**;
`RT155`–`RT171` **PENDING**.
`main` at `240b4ab` was red from post-merge CI run `52055812800`; `RT149` landed as `86cb91e` and its
post-merge `main` CI run `52124309141` was queued at the time of writing (record its conclusion when
it completes; do not claim it is green); PR #35 merged as `240b4ab` with its own run `52054322360`.

**Status (2026-12-28): `RT155` and `RT163` DONE — closeout PR `PR #41`.** `RT155` (the
`tcc-integration` job in `ci.yml`, `RD-34`) landed via PR #39 (squash `edfed53`); `RT163` runner
registration is complete (`markmacmini-2` registered and online since 2026-12-27, `anton-tcc-arm64`
label). The first green lane run on `main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28,
TCC integration success); the pre-merge `workflow_dispatch` validation run `52222684623` (head
`c9bb2b9`) was green including the lane. `O-13` and `OPEN-7` are RESOLVED/CLOSED. The 2026-12-27
status above is the historical pre-closeout record; the remaining RE12 tasks `RT160`–`RT171` are
**PENDING** *(superseded 2026-12-28 by the closeout status below: `RT160`, `RT163` and `RT164`–`RT171`
are DONE; only the two owner-run spikes `RT161`/`RT162` remain PENDING; further superseded
2026-12-31: `PR-16`/`RT161` closed as superseded, `RT162` remains open owner-run)*.

**Status (2026-12-28, RT160–RT171 closeout): `RT160`, `RT163`, `RT164`–`RT171` DONE; `RT161`/`RT162`
PENDING (owner-run).** (Superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA
Safari setup design; `RT162` remains open owner-run. Superseded 2027-01-01: `RE12` is DONE — the last of it landed
in PR #56 (squash `d04a299`, 9 screens / 136 controls / 312 copy keys) and `v1.0.0` is released
(`e107aa3`, `Release` run `53168611630`, cask PR #58 `d15837d`); `RT162` and the clean-host
Homebrew install smoke of 1.0.0 remain owner-run.) `RT163` is DONE — merged with PR #41 (squash `6ae4d01`, branch
`topic/re12-rt163-closeout`; post-merge `main` run `52232432635` green); earlier squashes stay as
recorded: PR #38 squash `9c2bc79`, PR #39
squash `edfed53`, PR #40 squash `142493e`, PR #37 squash `90be0fc`, PR #35 squash `240b4ab` run
`52054322360`. `RT160` and `RT164`–`RT171` are DONE — merged with PR #42 (branch
`topic/re12-rt160-rt171-closeout`): `RT160` closes golden-host RT06 by disposition in
`docs/spikes/15-golden-host.md` (host macOS 27.4 26D5036l, native 3440x1440, synthetic targets
provisioned per run; RE1 Phase 0 checkbox ticked); `RT164` lands the RC-05 Quit control (**121
controls**, **313 copy keys**, `panel-dashboard.quit`, role `button`, action `host:quit`, copyKey
`panel.quit`, VoiceOver label `Quit Anton-CU`, `HostActions.quit`/`NSApplication` terminate, registry
regenerated, snapshot golden updated, mockup build + `measure-mockups --check` OK); `RT165` persists
the HUD origin to `UserDefaults` keys `recordingHud.origin.x`/`recordingHud.origin.y`, restored
clamped to the visible frame (nudge/drag/fitContent persist; 6 new tests, app tests **34**); `RT166`
closes RE6-O4 fallback (a) and corrects the preview-frame-shape mislabels; `RT167` adds the MIT
`LICENSE` (© 2026 Mark Buckaway), `Cargo.toml` `[workspace.package] license = "MIT"` and SPDX headers
in 400 source files changed from `LicenseRef-Proprietary` to `MIT` (`cargo deny check` green);
`RT168` fixes the Homebrew docs to the explicit-URL tap only (`brew tap mbuckaway/anton-cu
https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask
anton-cu`; the shorthand needs a `homebrew-anton-cu` repo that does not exist); `RT169` sweeps docs
truth and the stale comments in `lifecycle.rs`/`dispatch.rs`/`admin.rs` (Swift app **34** tests,
ShellKit **256**, Rust **4914** default / **4961** feature-on, coverage **92.12%** lines / **90.70%**
branches); `RT170` adds `fixtures/conformance/` (8 vectors + `README.md`, functional test
`conformance::conformance_vectors_round_trip`, `cu-core` functional count **24**, cited from
`protocol-compatibility.md`); `RT171` adds `.gitignore` entries `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`,
prunes the stale refs and notes it in the release-signing runbook. `RT161` was PENDING owner-run at that revision; superseded 2026-12-31 (zero-FDA Safari setup
revision): `PR-16`/`RT161` closed as superseded by the zero-FDA design (no FDA probe or plist write),
`RT162` remains the one open owner-run Safari Settings checkbox verification on 27.4 (no FDA
involved; `OPEN-1` copy-only). Phase 4 is complete except `RT162`; Phase 5
is complete pending this PR's merge; `RE13` `RT172`–`RT176` remain PENDING and need the owner's tag
go-ahead. The 2026-12-27 and earlier 2026-12-28 status paragraphs above are the historical record.

**Status (2027-01-01): DONE — `RE12` is closed; `RT162` remains the one owner-run residual.**
`RT148`–`RT171` are all DONE or closed (`RT148`, `RT150`–`RT154` PR #37 squash `90be0fc`; `RT149`
PR #36 squash `86cb91e`; `RT155` PR #39 squash `edfed53`; `RT156`–`RT159` PR #38 squash `9c2bc79`;
`RT160` and `RT164`–`RT171` PR #42, branch `topic/re12-rt160-rt171-closeout`; `RT163` PR #41
squash `6ae4d01`; `RT161` superseded/closed by the zero-FDA Safari setup design). The closing
`RE12` work landed in PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP
parity, zero-FDA Safari), squash `d04a299`, PR-head CI run `53161907436` green: registry **9
screens / 136 controls / 312 copy keys** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**,
09=12) — superseding the 137/319 counts above — with the earlier UI review findings closed and the
macOS 27.4 permission panes **System & App Protection Override** / **Screen & System Audio
Recording**. **Open and NOT claimed done:** `RT162`, the owner-run Safari Settings checkbox
verification on macOS 27.4 (copy-only `OPEN-1`, no FDA involved), and the owner-run clean-host
Homebrew install smoke of 1.0.0. `RE13` `RT172`–`RT176` are DONE and **`v1.0.0` is released**
(`e107aa3`; `main` CI run `53166668150` fully green; tag `v1.0.0`; `Release` run `53168611630`
all-green with a non-prerelease release carrying exactly four assets; cask PR #58 squash `d15837d`;
post-release local smoke passed) — see `RE13-release-0-9-0-1-0-0.md`. The register `RT148`–`RT176`
is exhausted and the topic branches are pruned. The 2026-12-27 and 2026-12-28 paragraphs above are
the historical record.

**Writer and coverage mandates.** Strict TDD, tests first: every code task commits its named
failing test before the implementation (for docs tasks the "test" is the recorded stale-fact or
reference list before the fix). Every artifact lands through its named writer: `.rs` →
`tdd-rust-writer`; `.swift` → `tdd-swift-writer`; `.ts`/`.tsx` → `tdd-typescript-writer`; `.sh` →
`shell-code-writer`; `.toml`/`.yml`/`.json` → `config-writer`; docs → direct edit or direct edit
as the sheet assigns; PR fixes land through the matching `pr-fix-*` writer or the same owner role.
Rust coverage stays **90% line and 90% branch**, non-zero raw counts, never excluded beyond
`src/main.rs`, never lowered, never satisfied by a filtered or feature-off suite. Swift line
coverage is **≥ 90% on every touched ShellKit/app file** (`swift test --enable-code-coverage` +
`xcrun xccov view --report`). `RT164` moves the registry and shell assertions to **121 controls**
and **313 copy keys**. The oracle is the pinned KimiCU 0.7.10 binary and artifacts, the committed
fixtures, and the frozen control spec; the runtime is the local-only macOS app: no telemetry, no
TCP listener, and only the user-initiated GitHub Releases download (`RD-7`).

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`; `.ts`/`.tsx` →
`tdd-typescript-writer`; `.sh` → `shell-code-writer`; `.toml`/`.yml`/`.json` → `config-writer`;
docs → direct edit/direct edit; host commands (keychain unlock, harness grant, runner install,
Safari/FDA/auth-dialog steps) → `owner`. One writer per file at a time.

## Read first (in order)

1. `README.md` — repository orientation. `AGENTS.md` does not exist at this revision; if it lands
   before execution it is read first and wins over this list.
2. **The approved 2026-12-27 completion plan** — single source of truth for tasks `RT148`–`RT176`,
   owners, exact paths, phases and Exits; its "Verified state at plan time", "Implementation Plan",
   "Verification", "Rollback / escape hatch", "Owner-only steps" and "Risks and honest limitations"
   sections.
3. `docs/PROJECTPLAN.md` — §1–§5, §7.3 (open/resolved decisions), §7.4 (dated status entries; the
   `RE12`/`RE13` rows and `RT148`–`RT176` tasks are registered by `RT148`).
4. `docs/ARCHITECTURE.md` — §1.1 (`RD-1`–`RD-33`; `RD-34` workflow change for the lane; new RDs
   `RD-35`–`RD-40` minted by `RT151`, `RT152`, `RT153`, `RT154`), §4, §7.
5. `docs/DESIGN.md` — §6.5 (preview state mapping), `:349` (clipboard), `:448`, `:787`
   (`permissions.guide`); §3.2 placement; §11 `Q9`, `Q11`, `Q15`.
6. `docs/PARITY.md` — the rows `RT150`–`RT154` update (`:381-383`, `:393`, `:415`, `:420`, `:435`,
   `:445`, `:519`, `:731`) and the AX/shot rows `RT157`/`RT158` update.
7. `docs/ui/README.md`, `docs/ui/UI-INVENTORY.md`, `docs/ui/UI-DATA-MAP.md`,
   `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-GEOMETRY.md`,
   `docs/ui/UI-LOCALISATION.md`, `docs/ui/UI-GAP-REGISTER.md` (§4 residual items `RC-05`, `RC-06`,
   `RE6-O4`, `OPEN-1`, `PR-16` (closed as superseded 2026-12-31)), and `docs/UI-CONTRACT.md` (`:275` mislabel, §3/§5.1/§6 counts).
8. `docs/CI-AND-RELEASE.md` — §1 invariants, §2.1/§2.2 (pins, runner labels), §3.1 `ci.yml`, §4.1
   gate steps, §4.3–§4.4 (trust and what a PR carries), §4.5 branch protection, §5.1 trigger/guard,
   §8 release checklist, §9 local gate, §11 open items (`O-13`, `O-18`, `SIGN-1`).
9. `docs/runbooks/permissions-and-tcc.md`, `docs/runbooks/safari-automation.md`,
   `docs/runbooks/release-signing.md`, `docs/runbooks/protocol-compatibility.md`,
   `docs/runbooks/local-development.md`.
10. `docs/spikes/00-README.md`, `docs/spikes/05-screencapturekit.md`,
    `docs/spikes/06-input-injection.md`, `docs/spikes/15-golden-host.md`,
    `docs/spikes/17-observation-plane.md`, `docs/spikes/25-golden-host-drift.md`.
11. `docs/REVIEW-FINDINGS.md`, `STATUS.md`, `TODO.md`, `docs/REQUIREMENTS.md`,
    `docs/epic-task-sheets/00-README.md`, `docs/execution-prompts/00-README.md`.
12. **Standards:** always-list `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLECODE.md`,
    `CODINGSTANDARDS-SIMPLELANG.md`; plus `CODINGSTANDARDS-RUST.md`, `CODINGSTANDARDS-SWIFT.md`,
    `CODINGSTANDARDS-SHELL.md`, `CODINGSTANDARDS-TYPESCRIPT.md` (from `~/.agents/standards/`).
13. **Rules:** `~/.agents/rules/global-hard-rules.md` (no hallucination, never defer work),
    `~/.agents/rules/coding-guidelines.md`.
14. This pair: `docs/epic-task-sheets/RE12-conformance-closure.md` (scope authority) and this
    prompt.

### UI contract (read first)

| Document | What it governs |
|---|---|
| `docs/ui/README.md` | index, authority order, naming rules, the non-negotiable security posture |
| `docs/ui/UI-INVENTORY.md` | every control: id, role, kind, action, copy key (generated; 120 -> 121 at `RT164`) |
| `docs/ui/UI-DATA-MAP.md` | service operation / shell-state bindings, `host:quit`, the HUD persistence table (`:178` unchanged) |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, VoiceOver labels and announcements (§10 items 1–2) |
| `docs/ui/UI-COPY-DECK.md` | every user-visible string with a stable key, including `panel.quit` and Safari setup copy |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview geometry; the panel height check after the Quit control |
| `docs/ui/UI-LOCALISATION.md` | String Catalog layout, key rules, English plurals and formatting |
| `docs/ui/UI-GAP-REGISTER.md` | closed gaps and the §4 residual items `RC-05`, `RC-06`, `RE6-O4`, `OPEN-1`, `PR-16` |

`docs/UI-CONTRACT.md` carries the route/control counts (§3 row 01 = 27, §5.1, §6) and the `:275`
description. RE11 owns the references; RE12 edits the content in the task that owns each decision.

## Mission

**Outcome.** Execute Phases 0–5 of the approved completion plan in order: Phase 0 de-risks the
ShellKit race and the arm64 lane host; Phase 1 registers `RE12`/`RE13`; Phase 2 restores a green
`main`; Phase 3 closes the dropped and documented functional gaps; Phase 4 builds the
`tcc-integration` lane and proves live conformance on Mac ARM; Phase 5 resolves every open UI
decision, adds the MIT licence, fixes Homebrew docs, sweeps docs truth, adds conformance vectors and
cleans the repo. When RE12 exits, `RE13` (`RT172`–`RT176`) can bump to `0.9.0` and tag `v0.9.0`.

**Owner decisions taken 2026-12-27 (binding for this epic).** (1) OPEN-7/TCC lane: register the
self-hosted runner on the arm64 Mac and build the lane — not a waiver. (2) Release rehearsal: a real
v0.9.0 first, then v1.0.0 (the release tasks are `RE13`). (3) Gap scope: fix every gap; mint an RD
only where the source bytes are genuinely unrecoverable. (4) RC-05: register a Quit entry point
(new control + copy key + a11y label + docs + mockups + snapshots). (5) RC-06: keep the arrow-key
nudge and persist the HUD origin across launches. (6) RE6-O4: accept fallback (a) (browser route
always renders `not-installed`, no file read, no poll) and close it; fix the three mislabelled
descriptions. (7) LICENSE: MIT `LICENSE`, `Cargo.toml` `license = "MIT"`. (8) Homebrew: fix the
docs (explicit-URL tap form only; drop the three-part shorthand claim).

**Ordered deliverables.**

1. **Phase 0 — De-risk** (`main session` + `owner` + `tdd-swift-writer`). 0.1: add the
   `serveGate: DispatchSemaphore?` seam and `FakeRuntimeServerLifecycleTests.swift` test `a stopped
   server never accepts another server's connection`; it must FAIL against unmodified
   `FakeRuntimeServer` with `ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)`; record the
   failing output. 0.2: confirm the arm64 host probes (`capture-conformance.sh` with
   `DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`,
   `input-conformance.sh --timeout-ms 2000`) return `status: ok` / `overall: ok` /
   `accessibility: true` / `screen_recording: true`, `security find-identity -v -p codesigning`
   shows the identity, and the keychain is unlocked. **Recorded blocker:** the keychain
   `~/traillens-signing/.work/build.keychain-db` is locked (`codesign` `errSecInternalComponent`)
   and was added to the user search list; the owner must unlock it before the Phase 4 live proofs
   (Phases 1–3 and 5 proceed).
2. **Phase 1 — `RT148` register `RE12`/`RE13`** (direct edit): extend `docs/PROJECTPLAN.md` (§1,
   §2.1 rows, §2.2, §2.3 dated freeze-note addendum — RC-05 adds a control after the 1.0 lock; the
   lock commit stays `240b4ab`; §4 `RT148`–`RT176`; §7.3 decisions `Q9` -> RESOLVED D-17/RD-8,
   `Q11` -> RESOLVED fallback (a) with `RE6-O4` closed, `Q15` already resolved, Safari-toggle ->
   `RT162`, FDA -> `RT161` — superseded 2026-12-31: `RT161`/`PR-16` closed as superseded, `RT162`
   remains open owner-run; §7.4 dated 2026-12-27 entry), write the two sheets and two prompts,
   update both `00-README.md` boards (rows, `Depends on`, `RT148`–`RT176` namespace), record
   decisions in `docs/UI-CONTRACT.md`, `docs/ui/UI-BEHAVIOUR.md`, `docs/ui/UI-GAP-REGISTER.md`,
   `docs/CI-AND-RELEASE.md` (0.9.0 rehearsal in §4.4/§5/§8, `OPEN-7` lane plan) and
   `docs/ARCHITECTURE.md` (`RD-34`). No code, no UI count changed.
3. **Phase 2 — `RT149`** (`tdd-swift-writer`) — DONE, merged via PR #36 (squash `86cb91e`,
   2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted): the red lifecycle test
   passed after the fix (2.1 `serve()` owns closing `listenFD` with `defer`; `stop()` only sets a
   lock-protected `isStopped` flag and signals; `serve()` polls `listenFD` with `POLLIN` 20 ms and
   calls blocking `accept()` only after a real connection; keep `.hang`/`stopSignal`; fix the
   `TestEnvironment.swift:15-16` comment); the HUD display-timer flake is fixed by injecting the
   tick scheduler into `HUD/RecordingHudModel.swift` `startDisplayTimer` (2.2); PR #36 passed the
   gates, `Gate success`, squash-merged, and the branch was deleted (2.3); post-merge `main` CI
   run `52124309141` was queued at the time of writing — record its conclusion when it completes.
4. **Phase 3 — `RT150`–`RT154`** (`tdd-rust-writer`; `mockall` `#[automock]` doubles) — DONE,
   merged with PR #37 (`topic/re12-plan-registration`):
   `RT150` preview frame producer wiring (functional through real `RecordingCoordinator` +
   `PreviewStore` + `test-platform` `Capture` fake; the two-halves disposition in `DESIGN.md`
   §6.5; RE3/RE8 sheet addenda); `RT151` `screenshots_for` `CaptureError` propagation (`RD-35`,
   `PARITY.md:415,420`); `RT152` `list_apps` `include_usage`/`sort_by_usage` (`RD-36`, Spotlight
   seam); `RT153` AX framework inspection (`RD-37`, `chromium.rs`, `PARITY.md:381-383`);
   `RT154` documented-limitations disposition (`RD-38`–`RD-40`, `U-25` live probe, `U-29`/`U-32`
   caveats, `RD-29`–`RD-33` frozen). One PR per task or a paired PR for `RT151`+`RT152`.
5. **Phase 4 — `RT155`–`RT163`** (`config-writer`, `tdd-rust-writer`, `shell-code-writer`,
   `main session` + `owner`): `RT155` the `tcc-integration` job in `ci.yml` (`RD-34`, exact frozen
   selector with non-zero count assert, live capture/input steps, `RT156`–`RT159` steps, docs
   wording correction); `RT156` real-TCC re-identity example + script (`HOST GRANT MISSING`
   pre-flight, exact JSON relation); `RT157` real-AX example + script (depth ≤ 63, pagination
   bounds, `offset>0` requires `snapshot_id`, nodes ≤ 4000, payload ≤ 8 MiB, `nodes` +0x50; record
   ENTRY -> PASS run id in `docs/spikes/17-observation-plane.md`); `RT158` masked-auth-dialog proof
   (`{"auth_dialog_masked": true}` with non-blank control); `RT159` signed-peer proof
   (`{"signedPeer":"accepted","unsignedPeer":"rejected"}`, wired unconditionally); `RT160` golden-host
   RT06 closeout; `RT161` `PR-16` spike (superseded/closed 2026-12-31); `RT162` `OPEN-1` spike (open owner-run); `RT163` runner registration +
   first green lane run + closeout PR. **Status 2026-12-28 (supersedes the pending wording above):**
   `RT155`–`RT160` and `RT163` are DONE (`RT163` merged with PR #41, squash `6ae4d01`;
   `RT160` merged with PR #42, branch `topic/re12-rt160-rt171-closeout`; RT06 closed by
   disposition in `docs/spikes/15-golden-host.md`, RE1 Phase 0 checkbox ticked); `RT161`/`RT162`
   were pending owner-run at that revision; superseded 2026-12-31: `PR-16`/`RT161` closed as
   superseded by the zero-FDA Safari setup design, `RT162` remains the one open owner-run Safari
   Settings checkbox verification (no FDA). Phase 4 is complete except `RT162`.
6. **Phase 5 — `RT164`–`RT171`**: `RT164` RC-05 Quit entry point (121st control; role `button`,
   action `host:quit`, copyKey `panel.quit`, a11y id `anton-cu.panel-dashboard.quit`, VoiceOver
   label `Quit Anton-CU`, `CopyKeys.all.count == 313`, registry/inventory/docs/mockups/snapshots
   together, panel height check); `RT165` RC-06 HUD origin persistence + nudge; `RT166` RE6-O4
   disposition + three label fixes; `RT167` MIT `LICENSE` + `license = "MIT"`; `RT168` Homebrew
   docs fix; `RT169` docs truth sweep; `RT170` conformance vectors (`fixtures/conformance/`);
   `RT171` repo hygiene (`git fetch --prune`, `.gitignore` patterns). **Status 2026-12-28
   (supersedes the pending wording above):** all of `RT164`–`RT171` are DONE — merged with
   PR #42 (branch `topic/re12-rt160-rt171-closeout`): 121 controls / 313 copy keys with
   `panel-dashboard.quit`; HUD origin persisted to `UserDefaults` keys `recordingHud.origin.x`/`y`
   and restored clamped to the visible frame (6 new tests, app tests 34); RE6-O4 fallback (a) closed
   and the preview-frame-shape mislabels corrected; MIT `LICENSE` + `Cargo.toml` `[workspace.package]
   license = "MIT"` + SPDX headers in 400 source files; Homebrew docs explicit-URL only; truth sweep
   and stale comment fixes (Swift app 34 tests, ShellKit 256, Rust 4914 default / 4961 feature-on,
   coverage 92.12% lines / 90.70% branches); `fixtures/conformance/` 8 vectors + `README.md`
   (`cu-core` functional count 24); `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*` and stale refs
   pruned. Phase 5 is complete pending the closeout PR's merge.

**RT149 verification record (2026-12-27).** Red-first: the lifecycle test failed against the
unmodified server with `ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)`. After the fix the
ShellKit full suite ran 150 + 200 consecutive clean runs (350 clean runs); the first 100-run loop
had one failure at run 81 whose log was truncated and which overlapped a branch checkout /
concurrent doc edits — not reproduced in 350 later runs. Swift line coverage of the touched
`HUD/RecordingHudModel.swift` = 91.67% (180 lines). PR #36 squash-merged to `main` as `86cb91e`
(`RE12 RT149: fix ShellKit fake-server fd-reuse race and HUD timer flake (#36)`) on 2026-12-27;
branch `topic/re12-shellkit-fake-server-race` deleted (remote and local); post-merge `main` CI run
`52124309141` queued at the time of writing (record its conclusion when it completes).

**Epic exit.** All `RT148`–`RT171` merged on `main` with `Gate success`; post-merge `main` green
(`RT149` merged as `86cb91e`; post-merge run `52124309141` must be recorded green — queued at the
time of writing); `tcc-integration` run on `main` green with a recorded run id and all six live
proofs passing; `O-13`/`OPEN-7` closed, `PR-16` closed as superseded (2026-12-31 zero-FDA design) and `OPEN-1` copy-only pending `RT162`; `gen-ui-registry --check` reports 9 screens, **137 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, 08=11, 09=12) and **319 copy keys** at the 2026-12-31 zero-FDA revision (121 controls / 313 copy keys at the historical 2026-12-28 revision); `RouteRegistryTests`/`RegistryDriftTests`/`AppShellTests`/
`LocalisationTests` assert 137/319; `measure-mockups --check` and the mockup build green;
`UI-GAP-REGISTER.md` §4 zero open rows; `LICENSE` MIT and `cargo deny check licenses` green;
README Homebrew only working commands; truth sweep merged; conformance-vector test green; no stale
`topic/*` remote refs; Rust 90/90 coverage and Swift ≥ 90% line on touched files; no `BLOCKING:`
open; no forbidden change. **Status 2026-12-28:** `RT148`–`RT160` and `RT163`–`RT171` are DONE
(`RT163` merged with PR #41, squash `6ae4d01`; `RT160` and `RT164`–`RT171` merged with
PR #42, branch `topic/re12-rt160-rt171-closeout`); 121 controls / 313 copy keys; MIT
`LICENSE` + SPDX headers in 400 source files; Homebrew docs explicit-URL only; truth sweep;
`fixtures/conformance/` 8 vectors; `.gitignore` patterns; 34 app tests / 256 ShellKit / 4914 default
+ 4961 feature-on Rust / coverage 92.12% lines and 90.70% branches. Superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA Safari setup design;
`RT162` remains the one open owner-run Safari Settings checkbox verification; registry 137 controls /
319 copy keys. Phase 4 is complete except `RT162`; Phase 5 is complete pending the
closeout PR's merge; `RE13` `RT172`–`RT176` remain PENDING pending the owner's tag go-ahead.
**Status 2027-01-01:** `RE12` is DONE (PR #56, squash `d04a299`, closed the last of it — 9
screens / 136 controls / 312 copy keys) and `RE13` is DONE with `v1.0.0` released (`e107aa3`,
`main` CI run `53166668150`, `Release` run `53168611630`, cask PR #58 `d15837d`); `RT162` and the
clean-host Homebrew install smoke of 1.0.0 remain owner-run and are not claimed done.

**Entry condition.** `RE1`–`RE11` DONE at `240b4ab`; no tags/releases exist; `RT148` merged before
other `RE12` tasks land; Phase 0 exit before Phase 2; Phase 4 needs the unlocked signing keychain,
the harness grant and the registered runner (`RT163`). If a condition is false, stop with a
`BLOCKING:` line naming the exact missing state — do not fabricate a pass.

## Rules of engagement

**Plan mode first.** Before editing, produce a plan that contains: (a) the read set above,
confirmed line by line; (b) the task order `RT148` -> `RT149` -> `RT150`–`RT154` -> `RT155`–`RT163`
-> `RT164`–`RT171`; (c) for each task the exact files it will touch and the red test or recorded
stale-fact list that starts it; (d) the owner/writer and the PR boundary; (e) the NEW RDs
(`RD-34`–`RD-40`) and the ids they append (never renumber); (f) every `OPEN:`/owner decision and
its evidence; (g) the gate commands from the Validation gate. Do not write code or docs before the
plan is recorded.

- **Branch:** `topic/re12-*` per task group, cut from `origin/main`; `RT148` DONE — merged with
  PR #37 (`topic/re12-plan-registration`); `RT150`–`RT154` DONE — merged with PR #37; `RT149` DONE —
  merged via PR #36 (squash `86cb91e`,
  2026-12-27, branch `topic/re12-shellkit-fake-server-race` deleted); `RT156`–`RT159` DONE — merged
  with PR #38 (squash `9c2bc79`, `topic/re12-tcc-lane`); `RT155` DONE — merged with PR #39 (squash
  `edfed53`, `topic/re12-tcc-integration`); `RT163` DONE — merged with PR #41 (squash `6ae4d01`,
  `topic/re12-rt163-closeout`); `RT160` and `RT164`–`RT171` DONE — merged with PR #42
  (branch `topic/re12-rt160-rt171-closeout`); `RT161`/`RT162` pending at that revision — superseded 2026-12-31: `PR-16`/`RT161` closed as
  superseded, `RT162` remains open owner-run.
  Never commit to `main`; squash-merge and delete the branch after the PR. No version bump in any
  `RE12` PR: `Cargo.toml:13` stays `0.1.0` until `RE13` `RT172`.
- **Per-task agent tag and serial writes.** `RT148` direct edit; `RT149` `tdd-swift-writer`;
  `RT150`–`RT154` `tdd-rust-writer`; `RT155` `config-writer`; `RT156`/`RT157` `tdd-rust-writer` +
  `shell-code-writer`; `RT158`/`RT159` `shell-code-writer` (+ `tdd-rust-writer` if a companion
  client is needed); `RT160`–`RT162` docs/owner-run; `RT163` `main session` + `owner`; `RT164`
  `tdd-typescript-writer` + `tdd-swift-writer` + `config-writer`; `RT165` `tdd-swift-writer`;
  `RT166`–`RT169` docs; `RT170` `tdd-rust-writer` + `config-writer`; `RT171` `main session` +
  `config-writer`. One writer per file at a time.
- **No docs gate, no new CI job.** Never add an automated docs check, the CI `docs` job, or
  `scripts/check-docs.sh`. The only new CI job the completion plan permits is the `tcc-integration`
  lane (`RT155`, `RD-34`); `Gate success` stays the only required context; no `paths:` filters; no
  `continue-on-error` anywhere. The optional `core-linux` job was removed by the 2026-12-27 CI trim
  (`RD-41`); `ci.yml` now has `lint`, `test`, `swift`, `ui-registry` and `gate` only.
- **`OPEN:` handling.** No `OPEN` is open for this epic: the eight owner decisions dated 2026-12-27
  are binding (TCC lane built; v0.9.0 then v1.0.0; fix every gap; RC-05 Quit control; RC-06 nudge +
  persisted origin; RE6-O4 fallback (a) closed; MIT licence; Homebrew docs fix). The `RT148`
  disposition lines (`Q9` -> D-17/RD-8, `Q11` -> fallback (a), `Q15` already resolved, Safari ->
  `RT162`, FDA -> `RT161`; superseded 2026-12-31: `PR-16`/`RT161` closed as superseded by the zero-FDA
  Safari setup design, `RT162` remains open owner-run) are recorded, not re-decided. An `OPEN` is never closed by silence.
- **`BLOCKING:` handling.** The recorded host-readiness blocker is `~/traillens-signing/.work/
  build.keychain-db` locked (`codesign` `errSecInternalComponent`), added to the user search list:
  the owner must unlock it before the Phase 4 live proofs and before local pre-tag signing checks;
  it gates Phase 4 only and Phases 1–3 and 5 proceed. If any other entry condition is false, stop
  at the last completed task, leave the branch green, and report the exact missing state. Never
  guess, stub, defer, or convert missing evidence to prose.
- **Do not invent source bytes, ids, PRs, runs or SHAs.** Mints `RD-35`–`RD-40` only as the tasks
  name them (append-only); never renumber or alias an id; never invent a control id, route slug,
  copy key or test id; never invent a PR number, run id or SHA beyond those the plan and the record
  state (`RT149` PR #36, squash `86cb91e`, post-merge run `52124309141`; PR #35 merge `240b4ab`;
  failed run `52055812800`; PR #35 run `52054322360`; PR #37 squash `90be0fc`; PR #38 squash
  `9c2bc79`; PR #39 squash `edfed53`; PR #40 squash `142493e`; PR #41 squash `6ae4d01`; first green
  `main` lane run `52227710399` on `edfed53`; validation run `52222684623` on `c9bb2b9`; post-merge
  `main` run `52232432635` green). The closeout PR is written `PR #42` (branch
  `topic/re12-rt160-rt171-closeout`, 2026-12-28) until it exists — never invent its number.
  Never add CJK/Chinese; never edit `TCC.db`, use `tccutil`, Bypass System Protections, or print
  key material; never commit `docs/re/`, `dist/` or signing material/secrets.
- **Change control.** A scope change updates `docs/PROJECTPLAN.md` and the design decision list in
  the same PR; ids append at the next free number. A discovered split is a letter-suffixed addendum
  recorded in the sheet, not a re-scope.

## Development standards

- **TDD.** Red -> Green -> Refactor -> validate for every code task; `mockall` `#[automock]` for
  the Rust seams; Swift HUD timer injected as a tick scheduler; functional tests through the real
  seams named in the tasks. No `#[ignore]`, no filter, no feature-off substitute for the gate.
- **Toolchain and coverage.** Rust stable `1.100.0`, edition 2024, MSRV `1.85`, nightly
  `nightly-2026-12-01`; Rust 90% line and 90% branch non-zero, `src/main.rs` the only exclusion;
  Swift ≥ 90% line on every touched ShellKit/app file; Swift/Xcode per `CI-AND-RELEASE.md` §2.2;
  Node at the `ci.yml` pin; never a floating channel; the ~3,000-line Swift budget stays a design
  goal tracked in review.
- **Unsafe, panics, dependencies.** `#![forbid(unsafe_code)]` in `cu-core`/`cu-service`; no
  `unwrap`/`expect`/`panic` in library code; typed errors; no new crate that is an HTTP server,
  telemetry/analytics/event-upload, TCP/UDP listener, async runtime, browser-bridge relay or
  playback engine (`RD-7`, `RD-10`); `RT152`'s Spotlight path uses the existing platform seam.
- **Live proofs.** Exact exit-0-only assertions for `RT156`–`RT159`; a missing grant fails loud
  (`HOST GRANT MISSING`), never masquerades as the expected relation; the lane runs only on the
  `anton-tcc-arm64` host; never edit `TCC.db`; never print key material or secrets.
- **UI contract.** `node scripts/gen-ui-registry.mjs --check` is the oracle; from `RT164` it must
  report **121 controls** with `panel-dashboard.quit` present; `RouteRegistryTests` asserts 121
  controls, the a11y id `anton-cu.panel-dashboard.quit`, the VoiceOver label `Quit Anton-CU` and
  `CopyKeys.all.count == 313`; `RegistryDriftTests` asserts 121; `AppShellTests.swift:100` and
  `LocalisationTests.swift:44,162` assert 313; regenerate the route snapshot goldens and run the
  mockup build + `measure-mockups.mjs --check`. The 1.0 UI-lock commit stays `240b4ab`.
- **Docs.** Relative links resolve; ids defined once; tables ascending; stale facts corrected in
  the owning document in the same PR; no invented detail (an unverified detail is an `OPEN:` in
  §12 of the sheet, never a guess); no CJK.
- **Copyright.** Every new file carries the line required by `CODINGSTANDARDS-COPYRIGHT.md`; the
  RE12 pair carries `<!-- Copyright (c) 2026. All rights reserved. -->`.

## Validation gate

Run from the repository root. Every command must exit 0 — the full `docs/CI-AND-RELEASE.md` §9
local gate:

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

# 9: Swift shell (two SwiftPM test runs, both required)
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

**Swift coverage (touched files, ≥ 90% line).** For `RT149`, `RT164`, `RT165`:

```sh
swift test --package-path apps/AntonCU/Packages/ShellKit --enable-code-coverage
xcrun xccov view --report <the produced coverage report/xcresult>
```

`RT149` also requires the ShellKit full suite to pass **100 consecutive local runs**; its record:
150 + 200 consecutive clean ShellKit runs after the fix (the first 100-run loop had one failure at
run 81, log truncated, overlapping a branch checkout / concurrent doc edits, not reproduced in 350
later runs) and `HUD/RecordingHudModel.swift` at 91.67% line coverage (180 lines).

**UI registry (RT164).** `node scripts/gen-ui-registry.mjs --check` must exit 0 and report **121
controls** with `panel-dashboard.quit` present; `RouteRegistryTests` asserts total == 121, the a11y
id `anton-cu.panel-dashboard.quit`, the VoiceOver label `Quit Anton-CU` and `CopyKeys.all.count ==
313`; `RegistryDriftTests` asserts 121; `AppShellTests.swift:100` and `LocalisationTests.swift:44,162`
assert 313; then:

```sh
(cd mockups && npm run typecheck && npm run build)
node scripts/measure-mockups.mjs --check
```

**Fixtures/PARITY (local-only, when the fixture tree or manifest changes):**

```sh
bash scripts/fixtures-verify.sh
bash scripts/fixtures-verify-selftest.sh
```

**Live proofs (Phase 4, on the arm64 host, after the owner unlocks the signing keychain):**

```sh
DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
  scripts/capture-conformance.sh --output /tmp/re3-capture-conformance.json
DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
  bash scripts/input-conformance.sh --timeout-ms 2000
scripts/tcc-reidentity-conformance.sh
scripts/ax-conformance.sh --output /tmp/ax-conformance.json
scripts/signed-peer-conformance.sh
```

`RT156` exits 0 only on `{"grantedHarness":{"accessibility":true,"screen_recording":true},"resignedCopy":{"accessibility":false,"screen_recording":false}}`
and non-zero `HOST GRANT MISSING` without the grant; `RT158` exits 0 only on
`{"auth_dialog_masked": true}` with a non-blank control capture; `RT159` exits 0 only on
`{"signedPeer":"accepted","unsignedPeer":"rejected"}`. Until the keychain is unlocked, Phase 4 is
held with the recorded `BLOCKING:` and no live proof is claimed green. **Status 2026-12-28:** the
keychain was unlocked and the live proofs ran on 2026-12-27; the `tcc-integration` lane is green on
`main` (run `52227710399`, head `edfed53`, 2026-12-28), so Phase 4 is complete except `RT162`
(`PR-16`/`RT161` superseded/closed 2026-12-31 by the zero-FDA Safari setup design).

**Merge and post-merge.** Each PR is green on `Gate success` on the PR head with the branch up to
date with `main`; after squash-merge, the post-merge `main` `Gate success` (and the
`tcc-integration` lane once `RT155`/`RT163` land) is green on the merge commit.

All commands in this section must exit 0.

## Definition of done

- `RT148`–`RT171` are all done, each through its named writer/owner, each merged with `Gate success`;
  `RT149` (DONE — merged via PR #36, squash `86cb91e`, 2026-12-27, branch
  `topic/re12-shellkit-fake-server-race` deleted) supersedes the red run `52055812800` once the
  post-merge `main` run `52124309141` (queued at the time of writing) is recorded green; `RT148` and
  `RT150`–`RT154` (DONE — merged with PR #37); `RT155` (DONE — PR #39, squash `edfed53`) and `RT163`
  (DONE — PR #41, squash `6ae4d01`; first green lane run on `main` CI run `52227710399`, head
  `edfed53`, pre-merge validation run `52222684623`, head `c9bb2b9`) / `RT149` status lines reflect
  the sheet; `RT160` and `RT164`–`RT171` are DONE — merged with PR #42 (branch
  `topic/re12-rt160-rt171-closeout`, 2026-12-28); `RT161`/`RT162` were pending at that revision — superseded 2026-12-31: `PR-16`/`RT161` closed as
  superseded by the zero-FDA Safari setup design, `RT162` remains open owner-run; registry 137
  controls / 319 copy keys.
- `preview.get` serves a live decodable frame (functional test green); `screenshots_for` propagates
  typed capture errors (`RD-35` + rows); `list_apps` honours both flags as its description states
  (`RD-36`); AX classification is framework-based (`RD-37`); every `RT154` item implemented or
  RD-frozen (`RD-38`–`RD-40`); Rust ≥ 90% line AND ≥ 90% branch, default and feature-on green.
- `tcc-integration` **DONE (2026-12-28):** green lane run on `main` recorded — CI run `52227710399`
  (push, head `edfed53`, TCC integration success), with pre-merge validation run `52222684623` (head
  `c9bb2b9`) green including the lane; PR #41 merged as squash `6ae4d01`; all six live proofs
  passing (capture, input, TCC re-identity, real AX, masked auth dialog, signed peer);
  `O-13`/`OPEN-7` RESOLVED/CLOSED; RT06 closed by disposition by `RT160`
  (`docs/spikes/15-golden-host.md`, RE1 Phase 0 checkbox ticked); `PR-16`/`RT161` are closed as superseded (2026-12-31 zero-FDA Safari setup design — no FDA probe or
  plist write) and `OPEN-1` stays copy-only pending the owner-run `RT162` Safari Settings checkbox
  verification.
- `node scripts/gen-ui-registry.mjs --check` reports **9 screens, 137 controls** (01=35, 02=9, 03=17,
  04=22, 05=16, 06=7, 07=8, 08=11, 09=12) and **319 copy keys** at the 2026-12-31 zero-FDA Safari
  setup revision (121 controls / 313 copy keys at the historical 2026-12-28 revision);
  `RouteRegistryTests` asserts 137 + the a11y ids + `CopyKeys.all.count == 319`; `RegistryDriftTests`
  137; `measure-mockups.mjs --check` (22 measurements) and the mockup build green; Swift ≥ 90% line on every touched file; `UI-GAP-REGISTER.md` §4 zero open
  rows; `LICENSE` MIT and `cargo deny check licenses` green; README Homebrew section only working
  commands; truth sweep merged; conformance-vector test green; no stale `topic/*` remote refs.
  **Status 2026-12-28:** `RT164`–`RT171` are DONE — merged with PR #42 (branch
  `topic/re12-rt160-rt171-closeout`): 121 controls (route 01 dashboard 27) / 313 copy keys with
  `panel-dashboard.quit` (role `button`, action `host:quit`, copyKey `panel.quit`, VoiceOver label
  `Quit Anton-CU`, `HostActions.quit`/`NSApplication` terminate), registry regenerated, snapshot
  golden updated, mockup build + `measure-mockups --check` OK; HUD origin persisted to `UserDefaults`
  keys `recordingHud.origin.x`/`y`, restored clamped to the visible frame (nudge/drag/fitContent
  persist; 6 new tests, app tests 34); `LICENSE` MIT (© 2026 Mark Buckaway) + `Cargo.toml`
  `[workspace.package] license = "MIT"` + SPDX headers in 400 source files changed from
  `LicenseRef-Proprietary` to `MIT`, `cargo deny check` green; Homebrew docs explicit-URL tap only
  (`brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust
  mbuckaway/anton-cu`, `brew install --cask anton-cu`); truth sweep + stale comment fixes in
  `lifecycle.rs`/`dispatch.rs`/`admin.rs` (Swift app 34 tests, ShellKit 256, Rust 4914 default / 4961
  feature-on, coverage 92.12% lines / 90.70% branches); `fixtures/conformance/` 8 vectors +
  `README.md`, functional test `conformance::conformance_vectors_round_trip`, `cu-core` functional
  count 24; `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*`, stale refs pruned, release-signing
  runbook note. `UI-GAP-REGISTER.md` §4 is closed for `RC-05`, `RC-06`, `RE6-O4`; superseded 2026-12-31:
  `PR-16` closed as superseded by the zero-FDA Safari setup design, `OPEN-1` copy-only pending `RT162`;
  registry 137 controls / 319 copy keys.
- Both `00-README.md` boards mark `RE12` with its final status and the `RE13` row/dependency;
  `PROJECTPLAN.md` §7.3 lists zero `OPEN` questions; no `BLOCKING:` line is open.
- No forbidden change exists: no docs gate/`scripts/check-docs.sh`, no CI job beyond
  `tcc-integration`, no `paths:` filters, `ci.yml` trimmed to `lint`, `test`, `swift`,
  `ui-registry`, `gate` only (`RD-41`; no `continue-on-error` anywhere), no CJK, no telemetry, no
  version bump in `RE12`, no re-tag, no committed `docs/re/`/`dist/`/signing material; no
  `todo!()`/`unimplemented!()` or placeholder marker.

## Finish

Hand back:

1. The branches and PR links for each task group (`topic/re12-plan-registration` for `RT148` and
   `RT150`–`RT154` (DONE — merged with PR #37, squash `90be0fc`); PR #36 for `RT149` — merged, squash
   `86cb91e`, branch `topic/re12-shellkit-fake-server-race` deleted; PR #38 for `RT156`–`RT159`
   (squash `9c2bc79`, `topic/re12-tcc-lane`); PR #39 for `RT155` (squash `edfed53`,
   `topic/re12-tcc-integration`); PR #41 for `RT163` (squash `6ae4d01`, `topic/re12-rt163-closeout`);
   PR #40 (squash `142493e`) for the ShellKit deflake; PR #42
   (`topic/re12-rt160-rt171-closeout`) for `RT160` and `RT164`–`RT171`; `RT161` superseded/closed 2026-12-31, `RT162` remains open owner-run), with each PR body carrying its task checklist (`RTnn`), the red test or live proof, the
   gates run, the `Gate success` run URL, the `RD-34`–`RD-40` references and every `OPEN:`/`BLOCKING:`
   decision with evidence.
2. The pinned toolchain, stated once: Rust `1.100.0` (edition 2024), MSRV `1.85`, nightly
   `nightly-2026-12-01`, Swift/Xcode per `docs/CI-AND-RELEASE.md` §2.2, Node at the `ci.yml` pin.
3. The recorded evidence: the red-then-green `RT149` log and post-merge `main` run id — the red
   test failed with `ServiceStatus(runtimeVersion: "0.7.10", appCount: 1)`; after the fix the
   ShellKit full suite ran 150 + 200 consecutive clean runs (the first 100-run loop had one failure
   at run 81, log truncated, overlapping a branch checkout / concurrent doc edits; not reproduced
   in 350 later runs); `HUD/RecordingHudModel.swift` 91.67% line coverage (180 lines); `RT149` PR
   #36 merged as squash `86cb91e` (branch deleted); post-merge `main` CI run `52124309141` queued
   at the time of writing — record its conclusion; Swift coverage ≥ 90% per touched file;
   `RT150`–`RT154` functional test names, RDs and PARITY rows; the
   six live-proof JSON relations plus the `tcc-integration` run id; the 137-control / 319-copy-key registry count (121/313 at the historical 2026-12-28 revision) and
   the updated assertions; the UI-GAP-REGISTER §4 zero-open state (`PR-16` closed as superseded,
   `OPEN-1` copy-only pending `RT162`); `LICENSE`/`cargo deny
   licenses`; the truth sweep and conformance-vector test. **Closeout evidence (2026-12-28):** `RT160`
   closed golden-host RT06 by disposition (`docs/spikes/15-golden-host.md`; host macOS 27.4 26D5036l,
   native 3440x1440, synthetic targets provisioned per run; RE1 Phase 0 checkbox ticked); `RT163`
   merged with PR #41 (squash `6ae4d01`); `RT164` 121 controls (route 01 dashboard 27) / 313 copy keys
   with `panel-dashboard.quit`; `RT165` HUD origin persisted to `UserDefaults` keys
   `recordingHud.origin.x`/`y` (restored clamped to the visible frame; nudge/drag/fitContent persist;
   6 new tests, app tests 34); `RT166` RE6-O4 fallback (a) closed and preview-frame-shape mislabels
   corrected; `RT167` MIT `LICENSE` (© 2026 Mark Buckaway) + `[workspace.package] license = "MIT"` +
   SPDX headers in 400 source files (`cargo deny check` green); `RT168` explicit-URL Homebrew docs;
   `RT169` truth sweep and stale comment fixes (Swift app 34 tests, ShellKit 256, Rust 4914 default /
   4961 feature-on, coverage 92.12% lines / 90.70% branches); `RT170` 8 conformance vectors +
   `README.md` (`conformance::conformance_vectors_round_trip`, `cu-core` functional count 24);
   `RT171` `.gitignore` `*.p12`/`*.p8`/`*.pem`/`.env`/`.env.*` and stale refs pruned; `RT161`/`PR-16` superseded/closed 2026-12-31 by the zero-FDA Safari setup design (no FDA grant or
   plist write; no owner-run FDA spike); `RT162` remains the one open owner-run Safari Settings
   checkbox verification on 27.4 (no FDA involved).
4. The stable hand-off to `RE13`: `main` green, the lane green, the keychain unlocked, the runner
   registered, `Cargo.toml:13` still `0.1.0`, no tag yet. **Status 2026-12-28:** the closeout PR
   #42 (branch `topic/re12-rt160-rt171-closeout`) lands `RT160` and `RT164`–`RT171`; the
   zero-FDA revision supersedes/closes `PR-16`/`RT161`, leaves `RT162` as the one open owner-run
   Safari Settings checkbox verification, and sets the registry to 137 controls / 319 copy keys;
   `RE13` `RT172`–`RT176`
   remain PENDING and need the owner's tag go-ahead. **Status 2027-01-01:** the hand-off is
   complete — PR #56 (squash `d04a299`, 9 screens / 136 controls / 312 copy keys), PR #57 (squash
   `e107aa3`, `chore(release): bump version to 1.0.0`), `main` CI run `53166668150` green, tag
   `v1.0.0` on `e107aa3`, `Release` run `53168611630` all-green with four assets, cask PR #58
   squash `d15837d`, post-release local smoke passed; `RE13` DONE and the register exhausted;
   `RT162` (owner-run Safari Settings checkbox verification) and the clean-host Homebrew install
   smoke of 1.0.0 remain owner-run and are not claimed done.
5. Any `BLOCKING:` still open: the exact prerequisite that is false (e.g. the locked signing
   keychain), the last green commit, the branch left green at the last completed task, and the
   precise state needed to continue. Never describe unfinished work as done.
