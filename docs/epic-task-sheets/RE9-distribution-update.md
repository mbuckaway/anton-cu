# RE9 — Distribution and update (Phase 9)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`; the `docs/ui/UI-GEOMETRY.md` reference to "route 08's fixed 560 × 714 panel" is superseded by the current geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift` and `docs/ui/ui-measurements.json`): 02 560×683, 08 **560×639**, 09 **560×676**, with only routes 01 (84 hidden px), 04 (25) and 05 (243) overflowing. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side (the `settings.get`/`settings.set` contract keeps the field) and is ignored by the shell. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; `scripts/uds-probe.sh` defaults to `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`; no `KIMI_CU_*` environment variables remain (only `ANTON_CU_*`), the update staging prefix is `anton-cu-upgrade-`, and the `debug_tap` log prefix is `/tmp/anton-cu-pidtap-` (the `KIMI_CU_*` rejection notes below stay correct). Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked beside System Settings, probe-first, macOS 27.4 panes **System & App Protection Override** / **Screen & System Audio Recording**; Full Disk Access stays removed; the four UI review findings the 2026-12-31 round left open are closed. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

| Field | Value |
|---|---|
| Epic | `RE9` — Distribution and update |
| Phase(s) | Phase 9 (`docs/PROJECTPLAN.md` §3), with a Phase-0 fixture dependency (`RT04`) |
| Milestone | `M9` — Distribution/update (`docs/PROJECTPLAN.md` §7.1) |
| Size | L (22 tasks: 8 INFRA · 5 TEST · 7 PORT · 2 DOC — `RT87`–`RT96` plus appended `RT122`–`RT133`) |
| Owner role(s) | `tech-lead-release` (epic owner); `tech-lead-ui` (RT95/RT130, SwiftUI update state); `tech-lead-security` (RT93/RT94/RT129 verification and fence review); `tech-lead-platform` (RT87/RT127 launch-agent plist, RE7 dependency) |
| Status | **DONE (2026-12-23) — merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted).** All 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`) landed. Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227 ShellKit tests; CI run [51187486466](https://github.com/mbuckaway/anton-cu/actions/runs/51187486466) green on `c21283c` including `Gate success`. RT124 rehearsal evidence is recorded: `workflow_dispatch` `publish:false` run [51185494085](https://github.com/mbuckaway/anton-cu/actions/runs/51185494085) on `topic/re9-distribution-update` — guard and build-sign green (signed/notarized/stapled DMG+PKG built and verified, negative harness passed), publish and round-trip skipped, `Release success` green; the tag-driven CI path has not been exercised (no tag cut yet). The release ships four assets — `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`; **PKG is a required release asset per owner direction 2026-12-17**, signed with the Developer ID Installer identity (`DEVELOPER_ID_INSTALLER_IDENTITY`, public; the combined `.p12` secret already carries both Developer ID Application and Developer ID Installer certificate+key), notarized and stapled, installing `AntonCU.app` to `/Applications`; no distribution `.zip`; distribution is GitHub-only (GitHub Actions, `gh`, GitHub Releases, Homebrew cask). RT131 recovered `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256 `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`) and closed `U-48` (`up04` is `match`); RT132/RT133 add the Homebrew cask install channel (`Casks/anton-cu.rb`) and README `## Install` section (`R-108A`, owner direction 2026-12-22). RT128 (Rec/MCP audit fold, including `fixtures/kimicu-0.7.10/recording/golden-row.jsonl`) is implemented and green, so `Rec/**`/`MCP/recording` stay `match`; `U-54` is closed by `up10_update_ui_states` (present and green in `cu-service::functional`; `Update/ui` is `match`). `PARITY.md` §Gate summary is now 177 rows — 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`, superseded by the RE10 merge to `main` via PR #33 (squash `e6e56aa`, 2026-12-24); at RE9 merge the summary read 177 rows — 138 `match` · 28 `fixed` · 0 `mismatch` · 11 `unverified`, with the 11 residual `unverified` rows then belonging to Tools/Result/Input and owned by RE10. `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) remains: planned/not present, release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate. **Superseded (RT163, 2026-12-28):** `OPEN-7` and `O-13` are closed — the `tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`), with first green `main` run CI `52227710399` (head `edfed53`). No docs gate: `ci.yml` has no docs job; `ui-registry` and `gate` run on `macos-15`; `core-linux` is optional/informational. |
| Topic branch | `main` (branch deleted) |
| Plan refs | `docs/PROJECTPLAN.md` §2.1, §2.2, §3 Phase 9, §4 RE9 (RT87–RT96, RT122–RT133), §5.1–§5.6, §5.9, §6, §7.1, §7.3, §7.4; `docs/PARITY.md` §10, §Gate summary, §Divergences, §Exclusions, §Unverified register; `docs/CI-AND-RELEASE.md` §2.1–§5.10, §8, §10, §11; `docs/DESIGN.md` §2.3, §3.2, §6.4, §6.6, §7.1, §8.1, §9.3, Q13, Q15; `docs/ARCHITECTURE.md` §1.1 (`RD-20`), §7.3, §7.5, §7.6, §7.8, §8.1–§8.5, §9.3; `docs/runbooks/release-signing.md`; `docs/ANTON-CU-DESIGN-AND-FLOW.md` §11; `docs/spikes/13-state-schema.md`; `docs/spikes/15-golden-host.md`; `docs/spikes/17-observation-plane.md` |

**Paired prompt:** `docs/execution-prompts/RE9-distribution-update.md` — same epic, same `RT87`–`RT96`
+ `RT122`–`RT133` list, same `RFR-12` trace, same gate. A change to one without the other is a defect.

**IDs cited here, defined once elsewhere.** This sheet cites and never redefines:

| Prefix | IDs cited | Owner document |
|---|---|---|
| Epic | `RE9` | `docs/PROJECTPLAN.md` §2.1 |
| Task | `RT87`–`RT96`, `RT122`–`RT133` | `docs/PROJECTPLAN.md` §4 RE9 |
| Trace | `RFR-12` | `docs/PARITY.md` §RFR register |
| Parity row | `up01`–`up10` | `docs/PARITY.md` §10 |
| Unverified row | `U-48` (closed by RT131), `U-54` (closed by `up10_update_ui_states`) | `docs/PARITY.md` §Unverified register |
| Divergence | `D-11`, `D-12`, `D-15` | `docs/PARITY.md` §Divergences |
| Decision | `RD-2`, `RD-3`, `RD-5A`, `RD-7`, `RD-9`, `RD-11`, `RD-12`, `RD-20` (cited only) | `docs/ARCHITECTURE.md` §1.1 |
| Requirement | `R-06`, `R-100`, `R-102`, `R-103`, `R-104`, `R-105`, `R-106`, `R-107`, `R-108`, `R-108A` | `docs/REQUIREMENTS.md` |
| Risk | `PR-5`, `PR-11`, `PR-13` | `docs/PROJECTPLAN.md` §6 |
| Milestone | `M9` | `docs/PROJECTPLAN.md` §7.1 |
| Release open item | `O-5`, `O-9`, `O-13` (closed RT163 2026-12-28), `O-14`, `O-16`, `SIGN-1` | `docs/CI-AND-RELEASE.md` §11 |
| Design question | `Q13` | `docs/DESIGN.md` §11 |

No ID is renumbered. No task in RE9 is letter-suffixed.

---

## 1 Objective & outcome

**Outcome.** A user installs a signed, notarized, verified release of Anton-CU, and updates it
deliberately — with a backup, a recovery journal, a health check and a rollback — from GitHub
Releases only. Nothing is pushed to a machine, nothing polls, and nothing installs unsigned.

**What this epic owns (exact artifacts).**

| Artifact | Path | Task |
|---|---|---|
| Release build/sign implementation (the only one) | `scripts/release-macos.sh` (`--assemble-only`, `--verify-app`, `--sign`, `--version`, `--bundle-version`; pinned XcodeGen 2.49.1 archive path) | RT87–RT90, RT123 |
| Release negative harness | `scripts/release-negative.sh` (`--app <path>`, `--signed`; cases a–e) | RT123 |
| Signing preflight | `packaging/check-signing.sh` | RT88 |
| Entitlements file (empty) | `packaging/AntonCU.entitlements` | RT88 |
| minisign trust root (committed) | `packaging/minisign.pub` | RT90 |
| Release workflow | `.github/workflows/release.yml` — jobs `guard`, `build-sign`, `publish`, `round-trip`, `success`; cask update step | RT91, RT92, RT122, RT132 |
| Homebrew cask install channel | `Casks/anton-cu.rb`; `README.md` `## Install` section; `publish` cask-update PR (`chore/release): update the Homebrew cask to <version>`) | RT132, RT133 |
| Update engine (core) | `crates/cu-core/src/update/{mod,check,verify,apply,state,env,fence}.rs`, `fake.rs` (`PARITY.md` §10 `target_impl`) | RT93–RT95, RT129, RT131 |
| Update state-schema fixture | `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256 `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`) | RT131 |
| Recording golden-row fixture | `fixtures/kimicu-0.7.10/recording/golden-row.jsonl` (SHA-256 `65f1566d9ecb223ea6969ea843e982f764f73ea9d98e6c561ed2c80222cc554a`) | RT128 |
| Update composition and admin ops | `crates/cu-service/src/update.rs`; `crates/cu-service/src/admin.rs` (`update.check`, `update.prepare` with additive `staged:true`, `settings.get`, `settings.set`); `crates/cu-service/src/main.rs` (`update` verb) | RT93, RT94, RT126 |
| Recording-lease seam | `crates/cu-core/src/update/fence.rs`; `crates/cu-macos/src/lease.rs`; `crates/cu-service/src/recording.rs`; additive env `ANTON_CU_RECORDING_MAINTENANCE_FD` | RT128, RT129 |
| Update state in the shell | `apps/AntonCU` route `08-settings-updates`, control id `settings-updates.update-state`, test id `update-state`; three-press `settings-check-updates`; `UpdateHelperRunner.swift`; first-run `AgentRegistrar.swift` | RT95, RT130 |
| Release-path policy comments | `deny.toml`, `clippy.toml` header comments (RD-7/RD-9 `ureq`/`minisign-verify` exemptions) | RT122–RT133 |
| Runbooks and release checklist | `docs/runbooks/release-signing.md`, `local-development.md`, `permissions-and-tcc.md`, `protocol-compatibility.md`, plus the release checklist in `docs/CI-AND-RELEASE.md` §8 | RT96 |

**Non-goals.** No privileged helper, no system or kernel extension (`RD-9`; `CI-AND-RELEASE.md`
§6). No distribution `.zip` (owner decision 2026-12-17). The `.pkg` is a required release asset
(owner direction 2026-12-17): signed with the Developer ID Installer identity, notarized and
stapled, installing `AntonCU.app` to `/Applications`, with no scripts or privileged helper. No
Sparkle or any third-party updater framework. No background poll, no scheduled check, no
unattended upgrade, no vendor CDN manifest (`RD-7`, `RD-9`; `PARITY.md` §Exclusions). No
unsigned-setup path: the `KIMICU_SETUP_ALLOW_UNSIGNED` behaviour is not carried and no
`KIMI_CU_*` key is accepted (`D-12`). No App Store channel. No Windows/Linux packaging. No key
or certificate provisioning automation — credentials are owner-provisioned (`SIGN-1`), with the
combined `.p12` supplying both Developer ID certificates. No change to the 21-tool catalog, the
UDS wire, or the `Gate success` required-context list. Distribution is GitHub-only: GitHub Actions,
the `gh` CLI, GitHub Releases and the Homebrew cask in `Casks/anton-cu.rb`; no alternate forge or
`tea` path. No automated docs gate: `ci.yml` has no docs job.

**Addendum (2026-12-22; append-only — no renumbering).** No letter-suffixed task was added and no
existing id was renumbered. Twelve tasks were appended as `RT122`–`RT133`, folding the RE6/RE7/RE8
audit findings and the owner direction of 2026-12-22 into RE9: `settings.*` ownership (RT126;
`settings.get`/`settings.set`), the recording-lease seam (RT128/RT129; `ANTON_CU_RECORDING_MAINTENANCE_FD`,
`cu-macos::lease`, `up07_update_fenced_by_activity`), route-08 three-press alignment and first-run
registration (RT130; additive `update.prepare` `staged:true`), the update state-schema fixture and
`U-48` closure (RT131; SHA-256 `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`),
the Homebrew cask install channel and README `## Install` section under `R-108A` (RT132/RT133;
owner direction 2026-12-22), the release-path artifacts `scripts/release-negative.sh`,
`Casks/anton-cu.rb`, `fixtures/kimicu-0.7.10/update/state-schemas.json`,
`fixtures/kimicu-0.7.10/recording/golden-row.jsonl`, the restored ShellKit `swift test` gate step,
and the `deny.toml`/`clippy.toml` header comments recording the RD-7/RD-9 exemptions, plus the
GitHub-only release path. RE9 also records that `up10_update_ui_states` is present and green in
`cu-service::functional`, closing `U-54`, and that RT128's named Rec/MCP tests are verified green. RT124's rehearsal evidence is recorded (run 51185494085 green).

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

`docs/PROJECTPLAN.md` §2.3 assigns RE9 the four UI documents below. They are read, not restated, and
this block names no other UI document. `RE11` verifies by review that each epic's reference block
names only canonical UI documents and that every canonical document is referenced from the plan and
the UI epics; there is no automated docs gate (removed 2026-12-21).

| UI document | What it governs for RE9 |
|---|---|
| `docs/ui/UI-DATA-MAP.md` | `update.check` / `update.prepare` bindings, the shell's update presentation state, and typed `error_code` → copy (§3.8, §4, §6). |
| `docs/ui/UI-BEHAVIOUR.md` | Route 08 focus order, the single `settings-check-updates` multi-state action, and the `update-state` VoiceOver label and values (§3.8, §4.1, §6.2–§6.3). |
| `docs/ui/UI-GEOMETRY.md` | Route 08's fixed 560 × 714 panel (634 body, exact fit, no scrollbar) (§3.1, §7); superseded 2027-01-01: route 08 is 560 × 639 (`Route.swift`; `docs/ui/ui-measurements.json`), still an exact fit with no scrollbar. |
| `docs/ui/UI-COPY-DECK.md` | The six `state.update.*` strings, the blocked-recording and blocked-operation sentences, and the three `settings.check-updates` labels (§4.2). |

**Entry conditions — all must be true before RT87 starts.**

1. Phase 7 Exit and Phase 8 Exit pass (`docs/PROJECTPLAN.md` §3 Phase 7, Phase 8). RE9 consumes
   their products: the bundled launch-agent plist `io.github.mbuckaway.anton-cu.service.plist`
   (`RT69`), the service lifecycle stop/start path (`RT70`), and the recording state that fences
   apply (`RT75`–`RT85`).
2. The Phase-0 update fixture exists and is hashed: `fixtures/kimicu-0.7.10/update/state-schemas.json`
   from `RT04` (schema recovery landed under `RT131`, SHA-256
   `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`), listed in
   `fixtures/kimicu-0.7.10/manifest.json`, with `scripts/fixtures-verify.sh` green offline (49
   fixtures at this snapshot). `U-48` is closed. If the fixture were absent, RT93 stops with the
   `U-48` `BLOCKING:` in §12.
3. The workspace and gate exist and are green: `Cargo.toml` with `[workspace.package] version`,
   `rust-toolchain.toml` pinning stable `1.100.0`, and `.github/workflows/ci.yml` with the `Gate success`
   aggregator (`RT09`, `RT10`).
4. The release credentials are provisioned by the owner as named CI secrets and two variables
   (`docs/CI-AND-RELEASE.md` §2.3; `docs/runbooks/release-signing.md` §1):
   `DEVELOPER_ID_APPLICATION_P12`, `DEVELOPER_ID_APPLICATION_P12_PASSWORD`,
   `APPSTORE_API_KEY_BASE64`, `APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`,
   `MINISIGN_SECRET_KEY`; variables `DEVELOPER_ID_APPLICATION_IDENTITY` and
   `DEVELOPER_ID_INSTALLER_IDENTITY`. The combined `DEVELOPER_ID_APPLICATION_P12` secret already
   carries both the Developer ID Application and Developer ID Installer certificate+key; no second
   `.p12` secret is needed. `packaging/minisign.pub` is committed and matches the secret. If they
   are absent, RT87 and the unsigned parts of the epic proceed, RT88 stops with the `SIGN-1`
   `BLOCKING:` in §12, and RT91/RT96 can still complete against a recorded `workflow_dispatch`
   rehearsal; a self-signed identity never satisfies a signing acceptance criterion
   (`docs/spikes/07-signing-notarization.md`). PKG is now a required release asset per owner
   direction 2026-12-17: signed with the Developer ID Installer identity, notarized and stapled,
   installing `AntonCU.app` to `/Applications`.
5. `minisign` is pinned at CLI 2.0.1 (`minisign-2.0.1-macos.zip`, sha256
   `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`; `O-5` closed 2026-12-17),
   checksum-verified in both `build-sign` and `round-trip`; `XcodeGen` is pinned at 2.49.1
   (`xcodegen.zip`, sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`; `O-14`
   closed) and installed checksum-verified in `build-sign`. Runner labels: `macos-15` for `lint`,
   `test`, `swift`, `ui-registry`, `gate` and every `release.yml` job; `core-linux` is
   optional/informational on `ubuntu-24.04-arm` (not a `needs:` of `gate`; its failure does not
   block) (`CI-AND-RELEASE.md` §2.1). There is no docs gate: `ci.yml` has no docs job (`O-16`,
   removed 2026-12-21). Host facts follow `RD-20`: the adopted golden host is macOS 27.3 (build
   26C60) arm64 with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs
   macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were
   not accepted and remain host-preparation/RT06 items), and macOS 14 remains the deployment floor.
   The G2 identities `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and
   `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path
   only; no key material or secrets recorded); the Application identity signed the real-AX harness
   with hardened runtime, and grants follow the LaunchServices-launched signed bundle rather than a
   shell child attributed to its responsible parent. The default `macos-15` gate uses the platform
   seam, `test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record
   (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in
   `docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the
   `tcc-integration` lane and is not a GitHub CI job; `tcc-integration` is a planned self-hosted lane
   on `anton-tcc-arm64`, release-blocking and never a merge gate (`OPEN-7`). **Superseded (RT163,
   2026-12-28):** the `tcc-integration` lane landed in `.github/workflows/ci.yml` (PR #39, squash
   `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27);
   first green `main` run CI `52227710399` (head `edfed53`); `O-13` and `OPEN-7` are closed. The host
   identities do
   not provision the CI secrets or notarization credentials; `SIGN-1` is resolved 2026-12-17 for the
   six CI secrets and both identity variables, with the combined `.p12` carrying both Developer ID
   certificates (`docs/spikes/07-signing-notarization.md`; `CI-AND-RELEASE.md` §2.3, §11).
   Distribution is GitHub-only: GitHub Actions, `gh`, GitHub Releases and the Homebrew cask
   (`Casks/anton-cu.rb`); no alternate forge or `tea` path.
6. `.github/workflows/release.yml` exists or is created by RT91 — see the `release.yml` existence
   question in §12; the resolution is recorded in the PR body.

**Scope guards — this epic must not touch.**

- `ci.yml`'s ordered gate, the `Gate success` name, the coverage floor, the `src/main.rs`
  exclusion regex, `deny.toml`, or the required-context list (`CI-AND-RELEASE.md` §4.1, §4.4, §4.5).
- Any transport: no TCP/UDP listener, no Mach service, no second protocol (`RD-2`, `RD-7`).
- Any frozen wire or storage name: `ANTON-CU-UDS-1`, the 21 tool names, the result keys, the
  `events.jsonl` / `session.json` / `actions.jsonl` basenames, the state-root filenames (`RD-5A`,
  `RD-11`).
- Any parity status it does not own: RE9 flips only `up01`–`up07` and `up10`, and only with the
  named green test and fixture. `up08` (`RT69`) and `up09` (`RT71`) stay with RE7 and are cited, not
  re-owned.
- Any code outside the update path: RE7/RE8 modules are consumed through their published seams, not
  rewritten. The shell stays presentation-only (`RD-3`; ~3,000-line design goal tracked in review, not a gate).
- Any new RD or D-entry. A target divergence discovered here is an `OPEN:`/`BLOCKING:`, never a
  self-issued decision record.

---

## 3 Task breakdown

`[KIND]` legend: `NEW` target code with no source counterpart · `PORT` reproduces an observed
source contract · `INFRA` workspace/CI/packaging/signing plumbing · `TEST` fixtures and gate tests ·
`DOC` a document that is the deliverable. Every task is atomic, names its writer, and traces to
exactly `RFR-12`.

### RT87 — Release assembly [INFRA]

- **Build.** Create `scripts/release-macos.sh` with `--assemble-only --version <v>`: build
  `cargo build --release --locked --target aarch64-apple-darwin --workspace` and
  `swift build -c release --package-path apps/AntonCU --arch arm64`, then assemble
  `dist/AntonCU.app` with `Contents/Info.plist`, `Contents/MacOS/AntonCU`,
  `Contents/MacOS/anton-cu`, and the bundled launch-agent plist
  `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`. `Info.plist` carries
  exactly `CFBundleIdentifier=io.github.mbuckaway.anton-cu`, `CFBundleExecutable=AntonCU`,
  `CFBundlePackageType=APPL`, `LSUIElement=true`, `CFBundleShortVersionString=<version>`,
  `CFBundleVersion=<bundle_version>`, `LSMinimumSystemVersion=14.0`
  (`CI-AND-RELEASE.md` §5.2). Structural asserts in the script: each Mach-O is arm64 only
  (`lipo -archs`), the plist keys are present, the agent plist names
  `<bundle>/Contents/MacOS/anton-cu`, and the release binary carries neither
  `ANTON_CU_ALLOW_UNSIGNED_PEERS` nor `dev-allow-unsigned` over `strings -a` and `nm -a`. No
  signing, no secrets.
- **Dev-steps.**
  - **Red:** nothing invokes the assembler yet — the merge gate does not call `release-macos.sh`; the
    release workflow's `build-sign` job does (`CI-AND-RELEASE.md` §4.1 step 9, §5.2). Commit a stub
    that exits non-zero so the missing assembly is red for the right reason, and add the three negative
    cases (x86_64 slice, deleted plist key, deleted agent plist) as a local script run that each exits
    non-zero.
  - **Green:** implement the build, the assembly and every assert; `--version 0.0.0` exits 0.
  - **Refactor:** one assert helper, one log line per assert; no duplicated plist keys, no shelling
    out to anything `CI-AND-RELEASE.md` §5.2 does not name.
  - **Validate:** §7 gate A and B; run `--assemble-only` twice (idempotent output).
- **Acceptance.**
  - The `build-sign` job runs the script with `--version 0.0.0` and it succeeds.
  - A non-arm64 binary, a missing plist key or a missing agent plist fails.
  - The app runs `--version` from a temp prefix.
- **RFR-trace.** `RFR-12`; requirement `R-102`; packaging precondition for `up08` (owned by `RT69`).
- **Agent.** `config-writer` (the plan's named writer for this INFRA task; the script body is
  reviewed against `CODINGSTANDARDS-SHELL.md`).

### RT88 — Sign the app inside-out [INFRA]

- **Build.** Add `--sign` to `scripts/release-macos.sh`: sign every nested Mach-O first —
  `codesign --force --options runtime --timestamp --sign "$DEVELOPER_ID_APPLICATION_IDENTITY"` on
  `Contents/MacOS/anton-cu`, then `Contents/MacOS/AntonCU`, then any framework/dylib/helper — and
  the bundle last; then `codesign --verify --deep --strict --verbose=2 dist/AntonCU.app`
  (`CI-AND-RELEASE.md` §5.3). `packaging/AntonCU.entitlements` is empty: Accessibility, Screen
  Recording and Input Monitoring are TCC grants, not entitlements. `--deep` is verification only.
  Add `packaging/check-signing.sh`, which fails before any build when either identity variable is
  empty, `security find-identity -v -p codesigning` does not list a **Developer ID Application**
  identity, `security find-identity -v -p basic` does not list a **Developer ID Installer** identity,
  the `.p8`/minisign key path is unreadable, or `minisign`/`xcrun notarytool`/`xcrun productbuild`
  is absent, and prints which item is missing — never a value (§5.10). The combined `.p12` carries
  both certificates.
- **Dev-steps.**
  - **Red:** commit the negative case first — copy the assembled bundle, replace one nested Mach-O
    with an unsigned copy, and assert `codesign --verify --deep --strict` exits non-zero; on the
    unimplemented script the same assert fails because nothing is signed.
  - **Green:** implement inside-out signing and the preflight; both positive and negative asserts
    pass.
  - **Refactor:** one `sign_macho` helper and one ordered list; no `--deep` in any signing call.
  - **Validate:** §7 gate A and B; the signing rows of §7 C with a provisioned identity (or the
    `SIGN-1` `BLOCKING:` if it is absent).
- **Acceptance.**
  - `codesign --verify --deep --strict` exits 0.
  - `codesign -dvvv` shows `flags=0x10000(runtime)` and the Developer ID authority.
  - No entitlements are added.
  - A nested binary left unsigned fails the assert.
- **RFR-trace.** `RFR-12`; requirement `R-102`.
- **Agent.** `config-writer`.

### RT89 — Notarized packaging [INFRA]

- **Build.** Notarize and staple the app: `ditto -c -k --keepParent` to a scratch zip,
  `xcrun notarytool submit … --wait`, `xcrun stapler staple`, `xcrun stapler validate`,
  `codesign --verify --deep --strict` (`CI-AND-RELEASE.md` §5.4). Build `dist/dmgroot/` from the
  **stapled** app plus an `Applications` symlink, `hdiutil create -ov -format UDZO`, sign the image
  with `--timestamp` (no `--options runtime`), notarize it, staple it, `hdiutil verify`, `codesign
  --verify`, `stapler validate`, `spctl --assess --type open --context
  context:primary-signature` (§5.5). **PKG is now a required release asset per owner direction
  2026-12-17**: build it from the same stapled app with `productbuild --component dist/AntonCU.app
  /Applications --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp
  "dist/anton-cu-$VERSION-arm64.pkg"`, notarize and staple it, then verify `pkgutil
  --check-signature` (Developer ID Installer), `spctl --assess --type install` and `stapler
  validate` (§5.5.1). It installs `AntonCU.app` to `/Applications` and carries no scripts or
  privileged helper. No distribution `.zip` is shipped (owner decision 2026-12-17); the
  notarization zip is scratch only.
- **Dev-steps.**
  - **Red:** run `--sign` with the staple steps disabled; `xcrun stapler validate` fails for the
    app, DMG and PKG (record the observed failure).
  - **Green:** add notarize/staple for the app, then for the DMG and the PKG built from the stapled
    app; all §5.9 rows for app, DMG and PKG pass.
  - **Refactor:** one notarize-and-staple helper parameterised by path; the DMG and PKG are built
    from the same stapled app path.
  - **Validate:** §7 gate A and B; §7 C (release path, credentials required).
- **Acceptance.**
  - `xcrun stapler validate` passes for app, DMG and PKG.
  - `spctl --assess` accepts the app (`--type execute`), DMG (`--type open`) and PKG (`--type install`).
  - `pkgutil --check-signature` shows `Developer ID Installer:` for the PKG.
  - The DMG contains the stapled app; the PKG payload expands to the stapled app installing
    `AntonCU.app` to `/Applications`.
  - `hdiutil verify` passes.
- **RFR-trace.** `RFR-12`; requirement `R-102`.
- **Agent.** `config-writer`.

### RT90 — Checksum publish [INFRA]

- **Build.** `cd dist && shasum -a 256 "anton-cu-$VERSION-arm64.dmg"
  "anton-cu-$VERSION-arm64.pkg" > SHA256SUMS` (two lines), then
  `minisign -Sm SHA256SUMS -s "$MINISIGN_SECRET_KEY_PATH"` (`CI-AND-RELEASE.md` §5.6), and in
  `release.yml`'s `publish` job upload exactly four assets (`.dmg`, `.pkg`, `SHA256SUMS`,
  `SHA256SUMS.minisig`) and assert the set with the `gh release view "$TAG" --json assets | sort |
  diff` block (§5.7). `MINISIGN_SECRET_KEY` is materialized from base64 with `base64 -D` into a
  `0600` temp file and deleted in the same job's `if: always()` cleanup (`release-signing.md` §2).
  No hand-run `gh release upload` in routine operation.
- **Dev-steps.**
  - **Red:** commit the asset-set assert before the upload; it fails while the `.pkg`,
    `SHA256SUMS.minisig` or any required asset is absent or the set differs, and a missing/extra
    asset must red the job.
  - **Green:** checksums, minisign, upload with `--clobber`, exact-set diff.
  - **Refactor:** one asset-name list used by `SHA256SUMS`, the upload and the diff.
  - **Validate:** §7 gate A and B; §7 C (release path).
- **Acceptance.**
  - `SHA256SUMS` names the `.dmg` and `.pkg` (two lines) and nothing else.
  - `SHA256SUMS.minisig` verifies with `packaging/minisign.pub`.
  - A missing or extra asset fails the job (the set is exactly four assets; PKG is required per
    owner direction 2026-12-17).
  - The secret key exists only as a `0600` temp file in the signing job.
- **RFR-trace.** `RFR-12`; requirements `R-06`, `R-102`.
- **Agent.** `config-writer`.

### RT91 — Release guard [INFRA]

- **Build.** Create `.github/workflows/release.yml` with trigger
  `push: tags: ["v*"]` plus `workflow_dispatch` inputs `version` (required) and `publish`
  (boolean, default `false`), and the `guard` job (`name: Release guard`, `macos-15`,
  `fetch-depth: 0`, `timeout-minutes: 45`) implementing `CI-AND-RELEASE.md` §5.1 in order: peel the
  annotated tag with `refs/tags/$TAG^{commit}` when it exists; tag equals the **root** workspace
  version read by `cargo metadata --no-deps`; for `publish:true` the tag must exist on `origin`,
  be new (no release under it) or an unchanged re-run of the same tag commit (`run_attempt > 1`)
  with the tag still pointing to the commit recorded by the existing release, and its commit must
  be an ancestor of `origin/main`; for a `publish:false` rehearsal the dispatched ref is the built
  commit (a tag, if present, must peel to that commit) without the ancestry or
  release-immutability restrictions; `Gate success` on the built commit is `completed/success`
  with the bounded 60 × 30 s wait; write `tag`, `tag_commit`, `version`, `bundle_version`
  (`git rev-list --count "$TAG_COMMIT"`) and `publish` to `$GITHUB_OUTPUT`. A dispatch may never
  mint a tag and a `publish:false` dispatch never publishes; the guard never rewrites
  `Cargo.toml`/`Cargo.lock`. Add the four downstream job shells (`build-sign`,
  `publish`, `round-trip`, `success`) with the `needs:` graph, `timeout-minutes` 90/20/30/5, the
  `release` concurrency group with `cancel-in-progress: false`, and the `publish:true`-vs-rehearsal
  logic of `Release success` (§3.2).
  **Superseded (RE10 RT140, 2026-12-23):** the landed guard skips only the `origin/main` ancestry
  check for a `publish:false` rehearsal; tag-existence consistency, release immutability and
  `Gate success` still apply (`release.yml:50-125`; `release-signing.md` §4). A dispatch with
  `publish:true` requires an existing tag on `origin` that peels to the dispatched commit and has no
  existing release; it publishes under that already-existing tag and never creates or moves a tag.
- **Dev-steps.**
  - **Red:** a `publish:true` dispatch against a missing tag fails; then a tag-equals-version
    failure (`tag vX does not equal workspace version Y`) and a `publish:true` non-ancestor tag
    failure; a `publish:false` rehearsal on a branch whose `Gate success` is green and with no tag
    passes guard and skips `publish`/`round-trip`.
  - **Green:** all guard assertions pass for `publish:true` on a green `main` commit; a
    `publish:false` rehearsal on the dispatched branch passes guard with `publish` and `round-trip`
    `skipped` and `Release success` green (§3.3).
  - **Refactor:** each assertion names its failure in one line (§7 fail-loud table); no downstream
    job parses a tag or ref.
  - **Validate:** §7 gate A; a green rehearsal run id is recorded in the release issue.
- **Acceptance.**
  - A `publish:true` tag on a red or non-ancestor commit fails before build.
  - A `publish:false` rehearsal runs on the dispatched branch/ref without a tag and never
    publishes.
  - A leaf-crate version read cannot satisfy the check.
  - Dispatch cannot mint a tag: a `publish:true` dispatch requires an existing tag that peels to
    the dispatched commit, and a `publish:false` dispatch skips `publish`.
  - A re-run of an existing release verifies the tag still points to the same commit.
  - A `workflow_dispatch` against a version that already has a published release fails,
    regardless of `publish`.
  - `CFBundleVersion` is the commit count.
  - The guard runs only in `.github/workflows/release.yml` and no other workflow can mint a tag.
- **RFR-trace.** `RFR-12`; requirement `R-103`; `O-9` policy applied.
- **Agent.** `config-writer`.

### RT92 — Round-trip proof [TEST]

- **Build.** Fill the `round-trip` job (`name: Round-trip verify`, `needs: [guard, publish]`,
  `if: needs.guard.outputs.publish == 'true'`, `macos-15`, `timeout-minutes: 30`) with
  `CI-AND-RELEASE.md` §5.8 verbatim: a fresh runner; `gh release download "$TAG"`;
  `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p "$GITHUB_WORKSPACE/packaging/minisign.pub"`
  **before** `shasum -a 256 -c SHA256SUMS`; the DMG leg (`hdiutil verify`, read-only attach, `codesign
  --verify --deep --strict`, `codesign -dvvv` runtime + authority, `CFBundleShortVersionString`,
  `spctl --assess --type execute`, `stapler validate`, `anton-cu --version`, detach, DMG
  `stapler validate` + `spctl --assess --type open`); the PKG leg (`pkgutil --check-signature`
  showing `Developer ID Installer:`, `spctl --assess --type install`, `stapler validate`,
  `pkgutil --expand-full` payload expansion, bundled app `codesign --verify --deep --strict`,
  `CFBundleShortVersionString` and `anton-cu --version`); Negative 1 (byte-appended DMG or PKG
  fails `shasum`) and Negative 2 (modified `SHA256SUMS` fails `minisign`). No local build is
  accepted as evidence.
- **Dev-steps.**
  - **Red:** run the job against a release whose assets are unsigned/unstapled (or a rehearsal
    build); each verify row (DMG and PKG) must red for its own reason, and both negatives must
    exit non-zero.
  - **Green:** both the DMG leg and the PKG leg verify signature, Gatekeeper, stapled ticket,
    `CFBundleShortVersionString` and `--version`; both negatives fail closed.
  - **Refactor:** one `check_app` function; one public-key path variable.
  - **Validate:** §7 gate A and B; a green `Round-trip verify` run on a published tag, with the
    output lines recorded in the release issue.
- **Acceptance.**
  - Signature is checked before digests.
  - The DMG leg verifies signature, Gatekeeper, stapled ticket, `CFBundleShortVersionString` and
    `--version`.
  - The PKG leg verifies `pkgutil --check-signature` (Developer ID Installer), `spctl --assess
    --type install`, `stapler validate`, and the expanded payload's app signature/version/
    `anton-cu --version`.
  - A byte-appended artifact (DMG or PKG) fails shasum.
  - A modified `SHA256SUMS` fails minisign.
- **RFR-trace.** `RFR-12`; requirement `R-104`.
- **Agent.** `shell-code-writer`.

### RT93 — Update intake, environment overrides and dependency surface [PORT]

- **Build.** Implement in `crates/cu-core/src/update/` (composed by
  `crates/cu-service/src/update.rs`): the user-initiated GitHub Releases check
  (`check.rs`), verification before use (`verify.rs`: checksum and signature before staging; a
  mismatch aborts typed), staging under `$TMPDIR/…-upgrade-<UUID>` with backup and recovery journal
  (`apply.rs`), the state files (`state.rs`), and the environment overrides (`env.rs`) —
  `ANTON_CU_UPDATE_MANIFEST`, `ANTON_CU_UPDATE_STATE_DIR`, `ANTON_CU_NO_UPDATE_CHECK` (`D-12`), with
  no `KIMI_CU_*` key accepted and no unsigned-setup path. Expose the work through the admin ops
  `update.check` and `update.prepare` (`version`, `asset_url`, `sha256`, `signature_url`;
  `DESIGN.md` §6.4). No third-party updater framework, no background poll, no request carrying user
  or machine data (`RD-7`, `RD-9`).
- **Dev-steps.**
  - **Red:** `up05_update_env_prefix` (unit: only the `ANTON_CU_` keys are read; `KIMI_CU_*` is
    ignored; the unsigned key is absent) and `up06_no_sparkle` (unit: no Sparkle or other updater
    dependency in the manifest graph), then `up01_no_background_poll` (integration: no timer, no
    scheduled check, the service is idle with no client), `up02_verify_before_apply` (integration:
    a bad digest or signature aborts before any write), `up03_stage_backup_rollback` (integration:
    stop → copy → backup → journal → restart → rollback on failure, with the staging prefix and
    order asserted).
  - **Green:** implement until all five are green; `up04_update_state_schemas` is fixture-gated from
    `fixtures/kimicu-0.7.10/update/state-schemas.json` (`U-48`) and is not guessed.
  - **Refactor:** one verification function used by both the check and the prepare path; one
    environment reader; no duplicated state-file names.
  - **Validate:** §7 gate A; tests selected by `-P unit: up::…` and `-P integration: up::…` during
    development, and the unqualified `cargo nextest run --locked` in the gate.
- **Acceptance.**
  - `up01_no_background_poll`, `up02_verify_before_apply` and `up03_stage_backup_rollback` are red
    first and green.
  - A signature mismatch aborts typed.
  - No request carries user or machine data.
  - `up04` is fixture-gated (`U-48`).
  - `up05_update_env_prefix` reads only the `ANTON_CU_` prefix and `up06_no_sparkle` proves no
    Sparkle or other third-party updater dependency is present, both red first and green.
- **RFR-trace.** `RFR-12`; requirements `R-06`, `R-105`; parity rows `up01`–`up06`.
- **Agent.** `tdd-rust-writer`.

### RT94 — Update apply [PORT]

- **Build.** Implement the short-lived `update` helper as the third verb of the binary
  (`anton-cu update`; `crates/cu-service/src/main.rs` → `crates/cu-service/src/update.rs`): stop the
  launch agent, swap the bundle into place from the staged copy, restart the agent (with the
  `launchctl bootstrap` fallback), verify health, retain the previous bundle and recovery journal
  until the new version has served one healthy session, and roll back on any failure
  (`ARCHITECTURE.md` §8.3 step 5–6; `ANTON-CU-DESIGN-AND-FLOW.md` §11 step 4). No unattended
  retry. A downgrade that cannot read the stored state version refuses and reports.
- **Dev-steps.**
  - **Red:** a forced-failure integration test (make the swap or the health check fail) asserts the
    previous bundle is restored, the agent is re-registered, the failure is typed, and no automatic
    second attempt occurs; a downgrade test asserts the refusal on an unreadable schema.
  - **Green:** the helper completes stop → swap → restart → healthy and the forced failure rolls
    back.
  - **Refactor:** one apply state machine; one cleanup function that runs only after the healthy
    session.
  - **Validate:** §7 gate A; `up03` stays green; the `PROJECTPLAN.md` §5.9 rehearsal is the `RT105`
    host run.
- **Acceptance.**
  - A forced failure restores the backup, re-registers the agent and reports typed.
  - No unattended retry exists.
  - A downgrade that cannot read the schema refuses.
  - The journal and backup are cleaned only after the healthy session.
- **RFR-trace.** `RFR-12`; requirements `R-105`, `R-107`; parity row `up03` (apply half).
- **Agent.** `tdd-rust-writer`.

### RT95 — Update fence and six UI states [PORT]

- **Build.** Implement the fence in `crates/cu-core/src/update/fence.rs`: an activity lease whose
  recording and maintenance acquisitions block update apply and exec, inherited by a child
  descriptor (`PARITY.md` §10 `up07`). In `apps/AntonCU`, render the six frozen states — checking,
  available, verifying, applying, failed, up to date — at control id `settings-updates.update-state`
  and test id `update-state` (`docs/UI-CONTRACT.md` §3 row 08; `mockups/src/screens/control-spec.json`
  screen 08), driven by `update.check`/`update.prepare`; a live recording or
  in-flight operation blocks apply and the UI says so. No poll while idle; no shell-side update
  decision.
- **Dev-steps.**
  - **Red:** `up07_update_fenced_by_activity` (integration: a live recording blocks apply — the
    fence is acquired before the bundle write, while `update.prepare` is not fenced — and the
    refusal is typed; a completed operation does not block) and
    `up10_update_ui_states` (functional: the six state strings render from the service contract,
    and a static assertion finds no timer/poll in the shell path).
  - **Green:** both green; the fence is consulted before any bundle write.
  - **Refactor:** one state enum on each side, mapped explicitly at the wire boundary; no duplicated
    strings.
  - **Validate:** §7 gate A; the Swift route snapshot suite stays green (the ~3,000-line budget is a design goal tracked in review, not a gate).
- **Acceptance.**
  - `up07_update_fenced_by_activity` and `up10_update_ui_states` are red first and green.
  - A live recording blocks apply and the UI says so.
  - A completed operation does not block.
  - There is no poll while idle.
- **RFR-trace.** `RFR-12`; requirement `R-106`; parity rows `up07`, `up10`.
- **Agent.** `tdd-swift-writer` for the route (`apps/AntonCU`). Owner split inside this task:
  `crates/cu-core/src/update/fence.rs` → `tdd-rust-writer`; `apps/AntonCU` route →
  `tdd-swift-writer`.
- **Note.** The two halves are serialized: the Rust fence lands first, in the `crates/` compile
  unit after RT94, and the Swift route consumes it afterwards. Two writers never hold the same file
  at once — see §8.

### RT96 — Release runbooks [DOC]

- **Build.** Write/refresh `docs/runbooks/release-signing.md`, `local-development.md`,
  `permissions-and-tcc.md` and `protocol-compatibility.md`, plus the release checklist in
  `docs/CI-AND-RELEASE.md` §8. Each runbook states **Status**, **Decides**, **Applies-to**,
  **Companions** and its machine-backed pins (the `minisign` pin, the asset names, the script
  interface `scripts/release-macos.sh` + `packaging/check-signing.sh`, the secret/variable names,
  the runner labels). The manual fallback runs the **same** script and requires owner approval
  recorded in the release issue. The checklist matches the workflow steps one-for-one: `guard` →
  `build-sign` → `publish` → `round-trip` → `success`.
- **Dev-steps.**
  - **Red:** the checklist rows for the five jobs and the runbook pins are missing; add the checklist
    rows for the five jobs first and mark the missing ones as failures in review.
  - **Green:** every runbook carries the five sections and the pins; the checklist row order equals
    the job order (verified by review; there is no automated docs gate, removed 2026-12-21).
  - **Refactor:** one source of truth per pin — the runbook cites `CI-AND-RELEASE.md` §2.2/§5.10 and
    the workflow; nothing is restated where a `file:line` pin exists.
  - **Validate:** §7 gate A; diff the checklist against `CI-AND-RELEASE.md` §8 row by row.
- **Acceptance.**
  - Each runbook states Status, Decides, Applies-to, Companions and the machine-backed pins.
  - The manual fallback runs the same script and requires owner approval.
  - The checklist matches the workflow steps one-for-one.
- **RFR-trace.** `RFR-12`; requirements `R-102`–`R-105`, `R-107`.
- **Agent.** `docs-writer`.

### RT122 — Release workflow hardening [INFRA]

- **Build.** Harden `.github/workflows/release.yml`: install pinned XcodeGen 2.49.1 (`xcodegen.zip`
  sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`) and minisign 2.0.1
  (`minisign-2.0.1-macos.zip` sha256
  `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), verify both on `PATH`; run
  the `scripts/release-macos.sh --assemble-only --version 0.0.0` smoke before the keychain import;
  assert `CFBundleVersion == bundle_version`, Developer ID Installer PKG signature, the expanded
  PKG payload (signature, `CFBundleShortVersionString`, `CFBundleVersion`, `anton-cu --version`)
  and PKG identifier `io.github.mbuckaway.anton-cu`; add DMG + PKG byte-append negatives, the
  non-vacuous minisign negative with explicit `-x SHA256SUMS.minisig`, the unsigned-nested Mach-O
  negative, and the `scripts/release-negative.sh` step. `Release success` stays terminal and is
  not a required context.
- **Dev-steps.**
  - **Red:** the negative asserts fail on a missing sidecar, an unsigned nested Mach-O, or an
    unstapled/wrongly signed artifact.
  - **Green:** every `build-sign` verification assert, the negatives and the harness pass.
  - **Validate:** §7 gate A and B; §7 gate C; RT124's rehearsal.
- **Acceptance.**
  - The workflow asserts pass in `build-sign` and only `release.yml` mints or publishes.
  - The negative harness and the explicit-`-x` minisign negative fail closed.
  - `Release success` remains non-required and red on an unexpected skipped job.
- **RFR-trace.** `RFR-12`; requirements `R-102`–`R-104`; `O-9` policy.
- **Agent.** `config-writer` (`.yml`; inline workflow shell reviewed against `CODINGSTANDARDS-SHELL.md`).

### RT123 — Release script hardening and negative harness [INFRA]

- **Build.** `scripts/release-macos.sh`: use the pinned XcodeGen 2.49.1 archive path
  (`xcodegen generate --spec apps/AntonCU/project.yml` + unsigned `xcodebuild archive … archive`
  + `ditto` to `dist/AntonCU.app`); add `--verify-app <path> [--version <v>] [--bundle-version <n>]`
  for structural asserts against an existing bundle; make `--assemble-only --version 0.0.0` a smoke
  where the binary `--version` compares against the workspace `[workspace.package] version` while
  the plist version is `0.0.0`; resolve `CFBundleVersion` / `CURRENT_PROJECT_VERSION` from
  `--bundle-version <n>`, then `BUNDLE_VERSION`, then `git rev-list --count HEAD`; assert
  `CFBundleIdentifier=io.github.mbuckaway.anton-cu`, `CFBundleExecutable=AntonCU`,
  `CFBundlePackageType=APPL`, `LSUIElement=true`, `CFBundleShortVersionString`, `CFBundleVersion`,
  `LSMinimumSystemVersion=14.0`, the launch-agent plist contract `ProgramArguments =
  [anton-cu, service]` and `BundleProgram = Contents/MacOS/anton-cu`, the compiled
  `en.lproj/Localizable.strings` key `agents.agent-claude`, and the unsigned-override absence; build
  the PKG with `productbuild --component "$APP" /Applications --identifier
  io.github.mbuckaway.anton-cu --version "$VERSION" --sign "$DEVELOPER_ID_INSTALLER_IDENTITY"
  --timestamp` and assert the expanded `PackageInfo` identifier. Add `scripts/release-negative.sh
  [--app <path>] [--signed]`: (a) x86_64 Mach-O fails `not arm64-only`, (b) missing `LSUIElement`
  fails, (c) missing bundled launch-agent plist fails, (d) unsigned nested binary in a signed bundle
  fails `codesign --verify --deep --strict`, (e) a Developer ID Application signer sample is rejected
  by `grep -q 'Developer ID Installer:'`; case (d) skips explicitly only when the baseline is unsigned
  and no identity is set/passed.
- **Dev-steps.**
  - **Red:** each mutated bundle fails `--verify-app` with its named assert.
  - **Green:** baseline passes; all five harness cases pass (case (d) with a signed bundle or
    identity, else an explicit documented skip).
  - **Validate:** §7 gate B; the full `build-sign` sequence.
- **Acceptance.**
  - `scripts/release-macos.sh --verify-app` accepts a valid bundle and rejects each mutation.
  - `scripts/release-negative.sh` exits 0 and never reports a skipped case as a pass.
  - The PKG identifier and launch-agent `BundleProgram`/`ProgramArguments` asserts hold.
- **RFR-trace.** `RFR-12`; requirements `R-102`, `R-103`; `O-14` policy.
- **Agent.** `shell-code-writer` (script and harness); packaging plist reviewed as config.

### RT124 — Release rehearsal evidence [TEST]

- **Build.** After pushing `topic/re9-distribution-update` and with `Gate success` green on the
  branch head, dispatch a `workflow_dispatch` rehearsal (`version` = the workspace version,
  `publish:false`) on that branch/ref; the guard accepts a `publish:false` rehearsal on the
  dispatched ref without a tag, ancestry, or release-immutability check, and never publishes.
  Record the run id (recorded 2026-12-22: run 51185494085, green), the five job results
  (`guard` success, `build-sign` success, `publish` skipped, `round-trip` skipped, `Release
  success` green) and the key verification lines; for a tag, record the tag run and the
  `round-trip` proof lines. A local `cargo run` or local assembly is never rehearsal evidence.
- **Dev-steps.**
  - **Red:** a green-looking run with a skipped required job is a failure (`Release success` red).
  - **Green:** the rehearsal run is green with the two skips intentional from the guard's
    `publish=false` output.
  - **Validate:** §7 gate A and B plus the recorded run id.
- **Acceptance.**
  - A green rehearsal (or tagged `round-trip` run) is recorded with its run id.
  - `Release success` is green; `publish`/`round-trip` skips are explicit for the rehearsal.
  - **Status at 2026-12-22:** recorded — run 51185494085 (`workflow_dispatch`, `publish:false` on `topic/re9-distribution-update`): guard and build-sign green, publish/round-trip skipped, `Release success` green.
  - **Superseded (RE10 RT140, 2026-12-23):** a `publish:false` rehearsal may run without a tag and skips only the `origin/main` ancestry check; an existing tag must still peel to the dispatched commit, an existing release still refuses the dispatch, and `Gate success` still applies.
- **RFR-trace.** `RFR-12`; requirements `R-103`, `R-104`.
- **Agent.** `shell-code-writer`.

### RT125 — Verification and parity audit [TEST]

- **Build.** Verify each named RE9 gate test exists and is green (`up01_no_background_poll`,
  `up02_verify_before_apply`, `up03_stage_backup_rollback`, `up04_update_state_schemas` (fixture),
  `up05_update_env_prefix`, `up06_no_sparkle`, `up07_update_fenced_by_activity`; `up08`/`up09`
  remain RE7-owned); `up10_update_ui_states` is present and green in `cu-service::functional` and closed
  `U-54` (`up10` is `match`); do not re-own Rec/MCP rows; RT128's named tests are verified green; record target-only contracts as proposed
  D-entry notes; confirm `scripts/fixtures-verify.sh` green (49 fixtures) and `U-48` closed via RT131.
- **Dev-steps.**
  - **Red:** any claimed green test whose name is absent is a finding (U-54; closed when the named
    `up10_update_ui_states` test landed green).
  - **Green:** the verification record names each test's actual status and every finding is closed.
  - **Validate:** §7 gate A; fixture verifier; parity review.
- **Acceptance.**
  - `up01`–`up10` verified with their actual status; `U-54` closed by `up10_update_ui_states`.
  - RT128's named Rec/MCP tests are verified green (`Rec/**`/`MCP/recording` stay `match`).
  - `U-48` closure cites the RT131 fixture path and SHA-256.
- **RFR-trace.** `RFR-12`; requirement `R-106`.
- **Agent.** `tdd-rust-writer`.

### RT126 — Settings ownership: `settings.get` / `settings.set` [PORT]

- **Build.** Land the `settings.get` and `settings.set` admin handlers in
  `crates/cu-service/src/admin.rs` over `cu-core::access::SettingsFile`: `settings.get` returns the
  effective `{ok, launch_at_login, menu_bar_icon, recording_limit_s}` without writing an absent file;
  `settings.set` accepts a non-empty partial update of `launch_at_login`/`menu_bar_icon`, validates
  the icon allow-list, preserves `recording_limit_s` and the envelope `version`, writes `0600`
  atomically, and refuses unknown keys, malformed/version-mismatched files and no-op empty patches
  with `invalid_request`; without a wired state root the op keeps the honest `not_implemented`
  fallback. The shell routes launch-at-login and menu-bar writes through `settings.set` only.
- **Dev-steps.**
  - **Red:** unit/integration tests for absent file, persisted values, partial merge, invalid
    keys/icons and malformed/version-mismatched files.
  - **Green:** both handlers and the shell write path pass.
  - **Validate:** §7 gate A; admin tests green.
- **Acceptance.**
  - `settings.get` returns effective defaults without creating a file.
  - `settings.set` preserves `recording_limit_s`/`version` and refuses invalid input typed.
  - `settings.get`/`settings.set` are the only settings read/write path.
- **RFR-trace.** `RFR-12`; requirements `R-89`, `R-90`, `R-94`.
- **Agent.** `tdd-rust-writer`.

### RT127 — Launch-agent bundle path and second-instance refusal [PORT]

- **Build.** Carry `BundleProgram = Contents/MacOS/anton-cu` in the bundled launch-agent plist
  (`crates/cu-macos/src/launchd.rs` `LAUNCH_AGENT_BUNDLE_PROGRAM` and the bundled plist) alongside
  `ProgramArguments = [anton-cu, service]`; prove a second service instance on the same state root
  is refused non-zero with a clear "already running" message while the first stays running, and keep
  the first-run SMAppService registration path.
- **Dev-steps.**
  - **Red:** the launchd/plist contract test and the second-instance refusal test fail before the
    implementation.
  - **Green:** both pass; the bundled plist contains `BundleProgram` and exactly two program
    arguments.
  - **Validate:** §7 gate A.
- **Acceptance.**
  - `LAUNCH_AGENT_BUNDLE_PROGRAM == "Contents/MacOS/anton-cu"` and the plist asserts hold.
  - The second instance exits 1 naming the running instance; the first remains listening.
- **RFR-trace.** `RFR-12`; requirements `R-101`, `R-108`.
- **Agent.** `tdd-rust-writer`.

### RT128 — Rec/MCP audit-finding fold [TEST]

- **Build.** Fold the RE6/RE7/RE8 audit findings into the recording/MCP implementation and tests:
  commit `fixtures/kimicu-0.7.10/recording/golden-row.jsonl` (SHA-256
  `65f1566d9ecb223ea6969ea843e982f764f73ea9d98e6c561ed2c80222cc554a`) and pin `rec04` to it;
  project/restore persisted mouse `x`/`y` and drag origin; use the target recorder bundle id
  `io.github.mbuckaway.anton-cu`; use camelCase `session.json` keys; wire keyboard coalescing, the
  live composite capture source and the cancellable limit timer; split the MCP recording front-end
  and add the stale-identifier scan (`KIMICU_`, `kimi-record-replay`, `ai.kimi.cu`,
  `ai.kimi.record-replay`) to the production-source/binary assertion.
- **Dev-steps.**
  - **Red:** the updated/new recording/MCP tests fail against the old shapes.
  - **Green:** the named Rec/MCP tests verify green; **landed and green** — `Rec/**` and
    `MCP/recording` are green in `docs/PARITY.md`.
  - **Validate:** §7 gate A; fixture verifier.
- **Acceptance.**
  - `recording/golden-row.jsonl` is hashed in `manifest.json` and byte-compared by `rec04`.
  - The named Rec/MCP tests are verified green before any Rec/MCP parity claim.
  - Stale original identifiers are absent from production sources and the built binary.
- **RFR-trace.** `RFR-12` (audit fold; Rec/MCP rows stay RE8-owned and are not re-owned by RE9).
- **Agent.** `tdd-rust-writer`.

### RT129 — Activity fence and recording lease seam [PORT]

- **Build.** Add `cu-core::update::fence`: `<state_dir>/upgrade-activity/` (0700) with
  `recording.lease` and `maintenance.lease` (0600) holding `{pid, startedAt, uid}`; a `LeasePlatform`
  seam with `acquire_recording`/`acquire_maintenance`/`require_maintenance`, stale-owner reclaim and
  release-on-drop; add `cu-macos::lease` safe fd/path identity helpers (`fstat`/`stat` in the single
  `ffi.rs` module) for device/inode/owner-uid validation; wire the recording coordinator to acquire
  `recording.lease` on start and release on stop/discard/limit expiry/shutdown/source failure
  (a live maintenance lease blocks start as `session_busy`); wire the update helper to validate an
  inherited maintenance descriptor through additive `ANTON_CU_RECORDING_MAINTENANCE_FD`, else
  require/acquire `maintenance.lease`, refusing `update_blocked_recording` /
  `update_blocked_operation`.
- **Dev-steps.**
  - **Red:** `up07_update_fenced_by_activity` fails before the lease and fence exist.
  - **Green:** the fence/lease/recording tests and `up07` pass; non-vacuous descriptor validation
    (bad fd, mismatch, wrong uid) refuses.
  - **Validate:** §7 gate A.
- **Acceptance.**
  - A live recording blocks apply with `update_blocked_recording`; another maintenance lease blocks
    with `update_blocked_operation`; a completed operation does not block.
  - The inherited descriptor is validated by device/inode/owner uid; invalid values are typed.
  - The lease directory/file modes are 0700/0600 and stale owners are reclaimed.
- **RFR-trace.** `RFR-12`; requirements `R-105`, `R-106`.
- **Agent.** `tdd-rust-writer`.

### RT130 — Route-08 three-press alignment and first-run registration [PORT]

- **Build.** Align `SettingsView`/`SettingsModel` with the frozen three-press
  `settings-check-updates` control: press 1 sends `update.check`, press 2 sends `update.prepare` with
  the cached `{version, asset_url, sha256, signature_url}` and treats the additive `staged:true`
  reply as enabling the `Apply update` label, press 3 spawns `anton-cu update` through
  `UpdateHelperRunner` (bounded timeout, one JSON line parsed); render the six frozen
  `update-state` states and blocked recording/operation copy with the `update-state` VoiceOver
  label and announcements; register the launch agent on first launch through `SMAppService`
  (`AgentRegistrar`). No background poll; no shell-side update decision.
- **Dev-steps.**
  - **Red:** the route/flow/failure/helper-runner/registrar tests fail before the alignment.
  - **Green:** ShellKit suites and app route snapshots pass.
  - **Validate:** §7 gate A (both SwiftPM test runs, format, lint, static scan).
- **Acceptance.**
  - The three presses advance check → prepare (`staged:true`) → apply helper; a blocked apply
    renders the blocked copy and keeps the staged update.
  - The six states and the `update-state` a11y label render; no timer/poll exists in the shell.
  - First launch registers the launch agent; a failure is surfaced, not hidden.
- **RFR-trace.** `RFR-12`; requirements `R-106`, `R-108`.
- **Agent.** `tdd-swift-writer`.

### RT131 — Update state-schema fixture and `U-48` closure [TEST]

- **Build.** Recover `update-state.json` (`kimi_cu.UpdateCheck.State`), `auto-upgrade-status.json`
  (`kimi_cu.AutoUpdater.Outcome`), `pending-upgrade.txt` (marker), `update-recovery.json`
  (`kimi_cu.UpdateJournal.State`/`LegacyState`/`Identity`/`Phase`) and `HelperIdentity` from the
  installed 0.7.10 binary into `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
  `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`), update `docs/spikes/13-state-schema.md`
  and `fixtures/kimicu-0.7.10/manifest.json`; implement the state structs in
  `crates/cu-core/src/update/state.rs` with observed keys and phases and pin
  `up04_update_state_schemas` in `cu-service::functional`. Unobserved field types for
  `UpdateJournal.Identity` stay opaque JSON values.
- **Dev-steps.**
  - **Red:** `up04_update_state_schemas` fails before the state structs match the fixture.
  - **Green:** fixture verification and `up04` pass.
  - **Validate:** §7 gate A; `scripts/fixtures-verify.sh`.
- **Acceptance.**
  - The fixture is committed, hashed in `manifest.json` and verified offline (49 fixtures).
  - `up04_update_state_schemas` is green and `U-48` is closed in `docs/PARITY.md`.
- **RFR-trace.** `RFR-12`; requirement `R-105`; `U-48`.
- **Agent.** `tdd-rust-writer`.

### RT132 — Homebrew cask install channel [INFRA]

- **Build.** Add `Casks/anton-cu.rb` for the tap `mbuckaway/anton-cu`:
  `url "https://github.com/mbuckaway/anton-cu/releases/download/v#{version}/anton-cu-#{version}-arm64.pkg"`,
  `depends_on arch: :arm64`, `depends_on macos: :sonoma`, `pkg "anton-cu-#{version}-arm64.pkg"`,
  `uninstall pkgutil: "io.github.mbuckaway.anton-cu"`, github_latest livecheck and the
  LaunchAgent/TCC caveat. In `.github/workflows/release.yml` `publish`, after the four-asset upload:
  re-verify `dist/SHA256SUMS`, extract and validate the `.pkg` sha256 (64 hex), rewrite `version`
  and `sha256` in the cask, run `brew style`, build a temporary local trusted tap and run offline
  `brew audit --cask`, then commit on `chore/cask-<version>` and open/update the PR
  `chore(release): update the Homebrew cask to <version>` (needs `pull-requests: write`).
- **Dev-steps.**
  - **Red:** the cask audit/style and asset-set asserts fail on a bad or missing digest.
  - **Green:** the publish cask step validates and opens/updates the PR; the release still has
    exactly four assets.
  - **Validate:** §7 gate A; workflow review; cask smoke in the release checklist.
- **Acceptance.**
  - The cask matches `R-108A` and uninstalls by the `io.github.mbuckaway.anton-cu` receipt.
  - The publish job rewrites `version`/`sha256` from verified `SHA256SUMS` and passes `brew style`
    plus offline `brew audit --cask`.
  - No extra release asset is added and the round-trip proof is unchanged.
- **RFR-trace.** `RFR-12`; requirement `R-108A`; owner direction 2026-12-22.
- **Agent.** `config-writer`.

### RT133 — README install channel [DOC]

- **Build.** Add the `## Install` section to `README.md`: macOS 14+ arm64; signed/notarized `.pkg`
  plus `.dmg`, no distribution `.zip`; Homebrew cask flow (`brew tap mbuckaway/anton-cu
  https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask
  anton-cu`, `brew upgrade --cask anton-cu`, `brew uninstall --cask anton-cu`, and the fully
  qualified shorthand that auto-taps and trusts only that cask); direct download with the public-key
  fetch (`curl -fsSL https://raw.githubusercontent.com/mbuckaway/anton-cu/main/packaging/minisign.pub -o minisign.pub`),
  `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p minisign.pub`, and
  `shasum -a 256 -c SHA256SUMS --ignore-missing`;
  first-run LaunchAgent and manual Accessibility/Screen Recording grants with no `sudo`. Match
  `Casks/anton-cu.rb`, `docs/CI-AND-RELEASE.md` §5.7.1 and `R-108A`; no alternate forge or `tea`
  instructions.
- **Dev-steps.**
  - **Red:** review finds the missing install channel/verification steps.
  - **Green:** README install matches the cask and release docs.
  - **Validate:** docs review (there is no automated docs gate).
- **Acceptance.**
  - The README documents the Homebrew cask, the direct DMG/PKG verification, and the four assets.
  - No non-GitHub forge instructions, no AI attribution.
- **RFR-trace.** `RFR-12`; requirements `R-108`, `R-108A`; owner direction 2026-12-22.
- **Agent.** `docs-writer`.

### Epic RFR-trace

| Task | Title | Kind | RFR | Parity rows | Proof | Writer |
|---|---|---|---|---|---|---|
| `RT87` | Release assembly | INFRA | `RFR-12` | (packaging precondition for `up08`) | `scripts/release-macos.sh` (`--assemble-only --version 0.0.0`) + structure/negative asserts | `config-writer` |
| `RT88` | Sign inside-out | INFRA | `RFR-12` | — | `codesign --verify --deep --strict`, `codesign -dvvv`, unsigned-nested negative | `config-writer` |
| `RT89` | Notarized packaging | INFRA | `RFR-12` | — | `stapler validate` (app, DMG, PKG), `pkgutil --check-signature` (Developer ID Installer), `spctl --assess` (execute/open/install), `hdiutil verify`, DMG and PKG built from the stapled app, PKG installs `AntonCU.app` to `/Applications` | `config-writer` |
| `RT90` | Checksum publish | INFRA | `RFR-12` | — | `minisign -Vm ... -x SHA256SUMS.minisig`, `shasum -c` over DMG + PKG, exact four-asset diff | `config-writer` |
| `RT91` | Release guard | INFRA | `RFR-12` | (release gate for `up*`) | Guard assertions; rehearsal run id | `config-writer` |
| `RT92` | Round-trip proof | TEST | `RFR-12` | — | DMG + PKG legs; both negatives fail closed | `shell-code-writer` |
| `RT93` | Update intake/env/deps | PORT | `RFR-12` | `up01`, `up02`, `up03`, `up04`, `up05`, `up06` | `-P integration`/`-P unit` tests named in `PARITY.md` §10 | `tdd-rust-writer` |
| `RT94` | Update apply | PORT | `RFR-12` | `up03` (apply half) | Forced-failure rollback test; downgrade refusal | `tdd-rust-writer` |
| `RT95` | Update fence + UI states | PORT | `RFR-12` | `up07`, `up10` | `up07_update_fenced_by_activity`; `up10_update_ui_states` present and green (closed `U-54`); Swift suites carry the six states and three-press flow | `tdd-swift-writer` |
| `RT96` | Release runbooks | DOC | `RFR-12` | — | checklist diff; runbook review | `docs-writer` |
| `RT122` | Release workflow hardening | INFRA | `RFR-12` | — | `build-sign` asserts, negatives, `scripts/release-negative.sh` | `config-writer` |
| `RT123` | Release script hardening + negative harness | INFRA | `RFR-12` | — | `--verify-app` mutation matrix, `release-negative.sh` cases (a)–(e), PKG identifier assert | `shell-code-writer` |
| `RT124` | Release rehearsal evidence | TEST | `RFR-12` | — | `workflow_dispatch` (`publish:false`) run id 51185494085 recorded green | `shell-code-writer` |
| `RT125` | Verification and parity audit | TEST | `RFR-12` | `up01`–`up10`; `U-54` closed | truthfully verified named tests; `U-48` closed via RT131 | `tdd-rust-writer` |
| `RT126` | `settings.get`/`settings.set` | PORT | `RFR-12` | — | settings unit/integration tests; single write path | `tdd-rust-writer` |
| `RT127` | Launch-agent bundle path + second-instance refusal | PORT | `RFR-12` | `up08` (RE7-owned) | `LAUNCH_AGENT_BUNDLE_PROGRAM` assert; second-instance refusal | `tdd-rust-writer` |
| `RT128` | Rec/MCP audit-finding fold | TEST | `RFR-12` | (Rec/MCP rows stay RE8-owned) | `golden-row.jsonl`; named Rec/MCP tests must verify green before any parity claim | `tdd-rust-writer` |
| `RT129` | Activity fence + recording lease seam | PORT | `RFR-12` | `up07` | `up07_update_fenced_by_activity`; descriptor/lease tests; `ANTON_CU_RECORDING_MAINTENANCE_FD` | `tdd-rust-writer` |
| `RT130` | Route-08 three-press + first-run registration | PORT | `RFR-12` | `up10` (`U-54` closed) | ShellKit flow/failure/helper-runner/registrar tests; route snapshot | `tdd-swift-writer` |
| `RT131` | Update state-schema fixture + `U-48` closure | TEST | `RFR-12` | `up04` | `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256 `0b778055…fca7b`); `up04_update_state_schemas` | `tdd-rust-writer` |
| `RT132` | Homebrew cask install channel | INFRA | `RFR-12` | — | `Casks/anton-cu.rb`; publish rewrite + `brew style`/offline audit; PR | `config-writer` |
| `RT133` | README install channel | DOC | `RFR-12` | — | `README.md` `## Install` matching cask and `R-108A` | `docs-writer` |

Rows closed elsewhere and cited, never re-owned: `up08` (`RT69`), `up09` (`RT71`); Rec/MCP rows stay
`RE8`-owned; `up10_update_ui_states` is present and green and closed `U-54`.

---

## 4 TDD protocol

**Two proof classes, both mandatory.**

1. **Code tasks (RT93, RT94, RT95).** Strict Red → Green → Refactor → validate.
   - Red first, committed as its own step: the named test is written and fails for the intended
     reason before the production code exists.
   - Green: the full implementation, not a minimal stub; a handler lands with its success case and
     at least one refusal case.
   - Refactor without changing behaviour; the test stays unchanged.
   - Validate through §7; the test runs unqualified in `cargo nextest run --locked` (no profile
     filter, no `#[ignore]`, no feature gate).
2. **INFRA/TEST/DOC tasks (RT87–RT92, RT96).** The red is the structural assert or negative case
   that the acceptance names (unsigned nested binary; unstapled DMG; byte-appended artifact;
   modified `SHA256SUMS`; missing/extra asset; stale docs link). A local `cargo run` never counts as
   a release rehearsal (`PROJECTPLAN.md` §5.9): the green for the release path is a recorded
   `workflow_dispatch` rehearsal (`CI-AND-RELEASE.md` §3.3) or a tagged run, with the run id and the
   verification output in the release issue.

**Test-first order.** `up05`, `up06` (unit, no I/O) → `up01`, `up02` (integration, no network) →
`up03` (integration, forced failure) → `up04` (fixture-gated) → `up07`, `up10` (fence + route).
The update integration tests point `ANTON_CU_UPDATE_MANIFEST` at a committed fixture tree; no test
opens a socket or listener (`RD-7`; the `clippy.toml` denylist applies to all targets). The
release-path asserts (RT87–RT92) land before their implementations, so the release jobs are red until
each script section exists; the merge gate is unaffected (it does not call the assembler).

**Fixture sourcing from the pinned oracle.** The oracle is KimiCU 0.7.10, binary SHA-256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, pinned to repo commit
`f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` (`PARITY.md` §Oracle pin). There is no source test
suite (`PARITY.md` F-7, Gap 2) — never look for one. The update facts are
`docs/KIMICU-HOW-IT-WORKS.md:461-467` (state files, staging prefix, `ditto`/`rm`, `launchctl
bootstrap` fallback, recovery journal, env keys), `docs/REA-FINDINGS.md:17-19,29` (signature,
hardened runtime, no entitlements, `RecordingActivityLease`) and
`docs/ANTON-CU-DESIGN-AND-FLOW.md:543-561` (the user-initiated sequence). The state-file and
journal schemas come only from `fixtures/kimicu-0.7.10/update/state-schemas.json`; a schema that is
not in the fixture is not authored, and `up04` stays blocked rather than guessed. Verification
tests must not commit a private key and must not assert their own output: the evidence is a
published or rehearsal artifact, or a byte fixture whose SHA-256 is in `fixtures/kimicu-0.7.10/
manifest.json`.

**Required negative/error matrix.** Every row is a test, not a review note:

| # | Failure | Expected |
|---|---|---|
| 1 | Signature mismatch on the release assets | typed abort before staging; nothing written |
| 2 | Checksum mismatch | typed abort before staging |
| 3 | Missing or extra published asset | `publish` red on the asset-set diff |
| 4 | Byte-appended artifact (DMG or PKG) | `shasum -a 256 -c` fails |
| 5 | Modified `SHA256SUMS` | `minisign -Vm ... -x SHA256SUMS.minisig` fails |
| 6 | Unsigned nested Mach-O | `codesign --verify --deep --strict` fails |
| 7 | App unstapled in the DMG or PKG | `stapler validate` fails |
| 8 | Forced apply failure | previous bundle + agent restored; typed report; no retry |
| 9 | Downgrade with unreadable state schema | refusal, no rewrite, no discard |
| 10 | Live recording / in-flight operation | apply blocked, UI states it |
| 11 | `KIMI_CU_*` env key present | ignored; only `ANTON_CU_*` read |
| 12 | Background poll attempted | no timer/schedule exists; `up01` green |
| 13 | PKG signed with the Developer ID Application identity or unsigned | `pkgutil --check-signature` fails or does not show `Developer ID Installer:` |
| 14 | PKG unstapled or rejected by Gatekeeper install assess | `stapler validate` / `spctl --assess --type install` fails |

**Coverage, measured and reported.** `cargo llvm-cov --branch` over the workspace with
`--fail-under-lines 90` and the jq non-zero-count assert; the only
exclusion is `src/main.rs`; the raw `lines.count` and `branches.count` are pasted in the PR body.
The floor is never lowered, never skipped, never satisfied by a filtered suite. Swift is exempt
from the Rust floor but must pass the route snapshot suite and `swiftlint --strict`; the ~3,000-line
budget is a design goal tracked in review (not a gate); Swift line coverage is reported too, not waived silently.

---

## 5 CI updates

**Added: `.github/workflows/release.yml`** (RT91, RT92, RT122, RT132) — release pipeline, trigger
`push: tags: ["v*"]` + `workflow_dispatch` (`version`, `publish`), all jobs on `macos-15`,
`group: release`, `cancel-in-progress: false`. `build-sign` installs pinned XcodeGen 2.49.1 and
minisign 2.0.1 (checksum-verified, PATH verified), runs the `--assemble-only --version 0.0.0`
smoke, signs inside-out, asserts the PKG Developer ID Installer identity/payload/identifier and
`CFBundleVersion`, runs the negatives and `scripts/release-negative.sh`; `publish` uploads exactly
four assets and updates `Casks/anton-cu.rb` (verified `SHA256SUMS`, `brew style`, offline
`brew audit --cask` from a temporary trusted tap, `chore/cask-<version>` PR); `round-trip` verifies
minisign **then** digests with explicit `-x SHA256SUMS.minisig` on both positive and tamper checks.

| Job id | Job `name:` | Needs | Required context? |
|---|---|---|---|
| `guard` | `Release guard` | — | no |
| `build-sign` | `Build and sign` | `guard` | no |
| `publish` | `Publish release` | `guard`, `build-sign` | no |
| `round-trip` | `Round-trip verify` | `guard`, `publish` | no |
| `success` | `Release success` | all four, `if: always()` | no |

`Release success` is the terminal aggregator; it is **never** added to branch protection.
`Gate success` remains the only required check (`CI-AND-RELEASE.md` §3.2, §4.5).

**Changed: nothing in `ci.yml`.** Gate step 9 runs `swift build -c release --package-path
apps/AntonCU --arch arm64`, both SwiftPM test runs — `swift test --package-path apps/AntonCU` and
`swift test --package-path apps/AntonCU/Packages/ShellKit` (the O-14 route snapshot suite; the
ShellKit step is restored in the gate list and must not be dropped) — plus `swiftformat --lint`,
`swiftlint --strict` and the `NWListener`/`NWConnection` scan; the ~3,000-line budget is a design
goal tracked in review, not a CI gate. App assembly/signing runs only in `release.yml` `build-sign`
(RE9); the merge gate does not call `release-macos.sh`. There is no docs gate and `ci.yml` has no
docs job (`O-16`, removed 2026-12-21); `ui-registry` and `gate` run on `macos-15`; `core-linux` is
optional/informational on `ubuntu-24.04-arm` (not a `needs:` of `gate`). No new job, no new required
context, no gate reordering (`CI-AND-RELEASE.md` §4.1, §4.4).

**Added: repository files consumed by the gate and the release.**
`scripts/release-macos.sh`, `scripts/release-negative.sh`, `packaging/check-signing.sh`,
`packaging/AntonCU.entitlements`, `packaging/minisign.pub`, `Casks/anton-cu.rb`, `README.md`
(`## Install`), `fixtures/kimicu-0.7.10/update/state-schemas.json`,
`fixtures/kimicu-0.7.10/recording/golden-row.jsonl`. The `deny.toml` and `clippy.toml` header
comments record the RD-7/RD-9 exemptions (`ureq` only in `cu-service::update`; `minisign-verify`
in `cu-core::update::verify`). There is no docs gate (removed 2026-12-21); the RT96/RT133 docs are
verified by review. The UI-registry drift step is unaffected but RT95's control id and test id must
match `docs/ui-control-registry.json`.

**Unchanged and guarded.** No trigger-level `paths:`, no `continue-on-error` outside the
credential-cleanup step, no coverage-floor edit, no `deny.toml` edit without an RD
(`CI-AND-RELEASE.md` §1, §4.3).

---

## 6 Coding standards

**Standards files to read.** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` (RS-1…RS-24,
RS-13 = line+branch gate), `CODINGSTANDARDS-SWIFT.md` (SW-1…SW-14, SW-13 = line gate),
`CODINGSTANDARDS-SHELL.md` (Bash 3.x; no tests/coverage), `CODINGSTANDARDS-SIMPLELANG.md` for the
runbook prose, `CODINGSTANDARDS-COPYRIGHT.md` (the repo has no `LICENSE` and no file headers at
this revision; do not invent a licence — match the existing convention and note the choice in the
PR body). Project rules: `${HOME}/.agents/rules/coding-guidelines.md`,
`docs/runbooks/local-development.md`, `docs/CI-AND-RELEASE.md` §4.1–§4.3.

**Lint and bans.** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings` with
`clippy.toml` `disallowed-types` denying `std::net::{TcpListener, TcpStream, UdpSocket}`;
`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`; `cargo deny check`;
`cargo machete`; `cargo hack check --rust-version --workspace`. Swift: `swiftformat --lint`,
`swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU`, no `NWListener`/`NWConnection`. Shell: `/bin/sh`-safe
where the file says `sh`, Bash 3.x syntax otherwise, `set -eu`, no Bash 4 arrays.

**Unsafe and panics.** `#![forbid(unsafe_code)]` by default; `unsafe` only behind the `cu-macos`
platform boundary with a named FFI justification. No `unwrap`/`expect`/`panic!` in library code; a
recoverable failure returns a typed error.

**Error types.** Update failures follow `DESIGN.md` §7.1: abort, roll back, no unattended retry;
stable machine `error_code` values; the shell renders the typed failure and never retries on the
caller's behalf.

**Async boundary.** No async runtime (`PROJECTPLAN.md` §5.6). The update check and prepare run on
the service worker thread; the apply step is a short-lived separate process (`anton-cu update`) that
exits. No timer, no recurring task, no background thread polls anything.

**Dependencies and pin promotion.** Library first; exact pins; promote a transitive dependency to a
direct one on first use; `Cargo.lock` committed and `--locked` everywhere. The rejected set is
repeated, not summarized: Sparkle and every third-party updater framework; telemetry and analytics
crates; HTTP-server crates; any crate that binds a listener; any crate that would make the service
non-idle. `deny.toml` `[bans]` stays as landed by RE1 unless an RD permits a change.

**Clocks and crypto.** Time comes from the injected monotonic clock trait (`cu-core::clock`); no
wall-clock arithmetic in the update path. SHA-256 and minisign verification use one pinned
implementation: `minisign-verify` (`=0.3.2`) and `sha2` in `cu-core::update::verify`, with `ureq`
(`=2.12.1`, `native-tls`) as the only HTTP client in `cu-service::update`; the release pipeline
separately pins the `minisign` CLI 2.0.1 (checksum-verified). Never a hand-rolled hash or signature
check. Public keys ship in the app (`ARCHITECTURE.md` §7.6); no private key exists outside the CI
secret.

**Test placement and naming.** Rust tests live with the module or under the crate's test targets and
are named `up01_no_background_poll` … `up10_update_ui_states`, reachable by the `PARITY.md`
selectors `-P integration: up::…`, `-P functional: up::…`, `-P unit: up::…`. The named
`up10_update_ui_states` test is present in `cu-service::functional` and green (`U-54` closed), and the
Swift shell carries the six states and three-press flow under its own suite names. `-P` selects a subset locally; it never excludes a test from the default run. No `#[ignore]`,
no default-profile filter, no `--no-tests=pass`.

**Security and secrets.** Never echo, log, or persist a secret; materialize with `base64 -D` to a
`0600` file decoded first; no `set -x` around credentials; delete in the same job's `if: always()`
cleanup. The release binary must contain neither `ANTON_CU_ALLOW_UNSIGNED_PEERS` nor
`dev-allow-unsigned` (`ARCHITECTURE.md` §7.3). No `KIMI_CU_*` environment key is accepted.

**Commits and PRs.** No AI attribution or tool branding in commit messages, PR titles or PR bodies
(global hard rule). Describe what changed and why.

---

## 7 Validation required

**A. The merge gate (copied from `CI-AND-RELEASE.md` §9; run in this order).**

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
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

# 9: Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.
# There is no docs gate: ci.yml has no docs job; ui-registry and gate run on macos-15; core-linux is optional/informational.

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

**B. RE9 assembler checks.** `bash -n` is a local gate step run by the executor; it is not a CI §4.1
step. The assembly and output asserts run in `build-sign`. App assembly/signing runs only in
release.yml build-sign (RE9); the merge gate does not call release-macos.sh. The assembler is invoked
there as `scripts/release-macos.sh --assemble-only --version 0.0.0` (the `--version 0.0.0` smoke:
`--version <v>` maps to `CFBundleShortVersionString`, `--bundle-version <n>` / `BUNDLE_VERSION` (else
`git rev-list --count HEAD`) maps to `CFBundleVersion`, and the binary `--version` assert compares
against the workspace `[workspace.package] version`, so the smoke passes while the release guard
enforces plist version == workspace version). `--assemble-only` uses the XcodeGen 2.49.1 archive path
(`xcodegen generate --spec apps/AntonCU/project.yml` + unsigned `xcodebuild archive` + `ditto` to
`dist/AntonCU.app`). `--verify-app <path>` runs the same structural asserts against an existing
bundle. The bundled launch-agent plist must carry `BundleProgram = Contents/MacOS/anton-cu` and
`ProgramArguments = [anton-cu, service]`; the PKG is built with `productbuild --component
dist/AntonCU.app /Applications --identifier io.github.mbuckaway.anton-cu --version "$VERSION" --sign
"$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp` and its `PackageInfo` identifier is asserted.
`scripts/release-negative.sh [--app <path>] [--signed]` is the gate B negative harness (cases a–e;
case (d) skips explicitly only when the baseline is unsigned and no identity is set/passed); these
asserts run in `build-sign` and locally.

```sh
set -euo pipefail

bash -n scripts/release-macos.sh
bash -n scripts/release-negative.sh
bash -n packaging/check-signing.sh
scripts/release-macos.sh --assemble-only --version 0.0.0
scripts/release-negative.sh
test -f dist/AntonCU.app/Contents/MacOS/anton-cu
lipo -archs dist/AntonCU.app/Contents/MacOS/anton-cu | grep -qx arm64
lipo -archs dist/AntonCU.app/Contents/MacOS/AntonCU | grep -qx arm64
test -f dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist
[ "$(/usr/libexec/PlistBuddy -c 'Print :BundleProgram' \
  dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist)" = "Contents/MacOS/anton-cu" ]
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'ANTON_CU_ALLOW_UNSIGNED_PEERS'
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'dev-allow-unsigned'
```

**C. Release-path block (runs in `Build and sign` / `Round-trip verify`, or by hand per
`docs/runbooks/release-signing.md` §5; requires the provisioned identity and a tag or rehearsal).**

```sh
packaging/check-signing.sh
scripts/release-macos.sh --sign --version "$VERSION" --bundle-version "${BUNDLE_VERSION:-$(git rev-list --count HEAD)}"
codesign --verify --deep --strict --verbose=2 dist/AntonCU.app
codesign -dvvv dist/AntonCU.app 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv dist/AntonCU.app 2>&1 | grep -q 'Authority=Developer ID Application:'
xcrun stapler validate dist/AntonCU.app
spctl --assess --type execute --verbose=4 dist/AntonCU.app
hdiutil verify "dist/anton-cu-$VERSION-arm64.dmg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "dist/anton-cu-$VERSION-arm64.dmg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg" | grep -q 'Developer ID Installer:'
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.pkg"
spctl --assess --type install -vv "dist/anton-cu-$VERSION-arm64.pkg"
PKG_CHECK="$(mktemp -d)"
pkgutil --expand-full "dist/anton-cu-$VERSION-arm64.pkg" "$PKG_CHECK"
PKG_APP="$(find "$PKG_CHECK" -name AntonCU.app -type d -print -quit)"
[ -n "$PKG_APP" ]
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PKG_APP/Contents/Info.plist")" = "$VERSION" ]
[ "$("$PKG_APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
rm -rf "$PKG_CHECK"
(cd dist && shasum -a 256 -c SHA256SUMS)
minisign -Vm dist/SHA256SUMS -x dist/SHA256SUMS.minisig -p packaging/minisign.pub

# Published asset set: exactly four, nothing else.
gh release view "$TAG" --json assets --jq -r '.assets[].name' | sort > "$RUNNER_TEMP/assets.txt"
printf '%s\n' "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" SHA256SUMS SHA256SUMS.minisig \
  | sort | diff -u - "$RUNNER_TEMP/assets.txt"

# Round-trip negatives (fresh download directory; `packaging/minisign.pub` from the workspace).
RT="${RT:-$RUNNER_TEMP/round-trip}"; mkdir -p "$RT"
gh release download "$TAG" --dir "$RT"
for a in "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg"; do
  rm -rf "$RT/neg"; mkdir -p "$RT/neg"; cp "$RT/$a" "$RT/neg/"
  printf 'x' >> "$RT/neg/$a"
  grep -F " $a" "$RT/SHA256SUMS" > "$RT/one.sha256"
  ! (cd "$RT/neg" && shasum -a 256 -c "$RT/one.sha256")
done
cp "$RT/SHA256SUMS" "$RT/tampered-SHA256SUMS"; printf '\n' >> "$RT/tampered-SHA256SUMS"
MINISIGN_PUB="$PWD/packaging/minisign.pub"
# Explicit -x SHA256SUMS.minisig: without it minisign falls back to the sidecar next to the tampered
# temp name (absent or misplaced), so the negative could pass vacuously.
( cd "$RT" && ! minisign -Vm tampered-SHA256SUMS -x SHA256SUMS.minisig -p "$MINISIGN_PUB" )
```

**All commands in A, B and C must exit 0** (the two `!`-prefixed negatives exit 0 when the tool
fails, which is the required result). A release rehearsal (`workflow_dispatch`, `publish:false`)
runs A and the whole `build-sign` sequence; a tagged run additionally runs `publish` and
`round-trip`, and the run is green only when `Release success` is green.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `config-writer` | `RT87`, `RT88`, `RT89`, `RT90`, `RT91`, `RT122`, `RT132` |
| `shell-code-writer` | `RT92`, `RT123`, `RT124` |
| `tdd-rust-writer` | `RT93`, `RT94`, the `crates/cu-core/src/update/fence.rs` half of `RT95`, `RT125`–`RT129`, `RT131` |
| `tdd-swift-writer` | `RT95` (`apps/AntonCU` route; `up10`/`U-54`), `RT130` |
| `docs-writer` | `RT96`, `RT133` |

**Owner split (one sentence).** `Owner split: .rs → tdd-rust-writer; .swift → tdd-swift-writer;
.sh and workflow command bodies → shell-code-writer; .yml/.toml/packaging config → config-writer;
docs/ → docs-writer.` The plan names `config-writer` for RT87–RT91; do not reassign those five even
though their deliverable is a shell script. The appended `RT122`–`RT133` tasks follow the same split.

**Sequential-writer rule.** One writer at a time within a compile unit or a single file. Concretely:
`scripts/release-macos.sh` and `scripts/release-negative.sh` are serial (RT87 → RT88 → RT89 → RT90 →
RT123); `.github/workflows/release.yml` is one file, so RT91 (guard + job shells) lands before RT92
(the round-trip body), then RT122 (workflow hardening) and RT132 (cask update step), and no two run
concurrently; `crates/cu-core/src/update/` + `crates/cu-service/` is one compile unit, so RT93 lands
before RT94, RT95's `fence.rs` half and RT129 land after RT94, RT126 (`settings.*`), RT127
(launchd/plist + second-instance) and RT131 (state schemas) serialize on that unit, and RT128's
recording/MCP tests serialize on the same compile unit before the Swift route consumes the fence
contract. Parallel work is allowed only across disjoint units: `apps/AntonCU` (RT95/RT130 route and
registrar) may proceed once the `update.check` / `update.prepare` contract is frozen (`DESIGN.md`
§6.4) and the fence contract is committed; `docs/` (RT96/RT133) may proceed after RT91's job set and
the release script interface are fixed. Two writers never hold the same file.

---

## 9 PR & merge

- **Branch:** `topic/re9-distribution-update`, cut from an up-to-date `main`; one epic, one PR.
- **PR body must carry:** the task list `RT87`–`RT96` and appended `RT122`–`RT133` with the test or
  assert that proves each; the parity rows `up01`–`up07` with their green test and, only where
  `PARITY.md` records one, the fixture, a statement that `up08`/`up09` remain with RE7, and the
  `up10` status (`up10_update_ui_states` present and green, closing `U-54`; `up10` is
  `match`); the raw coverage counts (`lines.count`, `branches.count`) and the green
  `Gate success` run URL; the RT124 release rehearsal run id 51185494085 (green; recorded 2026-12-22; no
  local run substitutes; never claim a run id that does not exist); every `OPEN:` resolution from §12
  with its evidence; the `U-48` fixture path and SHA-256
  (`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); the Homebrew cask/README
  install channel and `R-108A`; a note that `.github/workflows/` changed and why
  (`CI-AND-RELEASE.md` §4.4); that Rec/MCP parity is not claimed green until RT128's named tests are
  verified green; no alternate forge or `tea` instructions; no AI attribution.
- **Merge policy:** `Gate success` green on the PR head, branch up to date with `main`, squash
  merge, delete the branch. No direct commit to `main`. A workflow or packaging change is reviewed
  like any other; it is never edited under release pressure (`CI-AND-RELEASE.md` §10). The PR
  merged as PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted) with `Gate
  success` green on `c21283c` (CI run `51187486466`); RE9 is DONE.
- **Change control:** if scope changes, the plan and the design decision list change in the same PR
  (`PROJECTPLAN.md` §1.2). No ID is renumbered; `RT122`–`RT133` are the 2026-12-22 append-only
  addition, and a further new task appends the next free `RT` id (`RT134`), never a letter suffix or
  a renumber.

---

## 10 Deployment steps

**What deploys.** Nothing is pushed to a machine. A "release" publishes four assets to GitHub
Releases (`.dmg`, required `.pkg`, `SHA256SUMS` with two lines, `SHA256SUMS.minisig`) and updates the
Homebrew cask (`Casks/anton-cu.rb`) through a `chore(release): update the Homebrew cask to <version>`
PR. Users install via the Homebrew cask (`brew tap mbuckaway/anton-cu
https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask
anton-cu`), the `.pkg` (installs `AntonCU.app` to `/Applications`), or the `.dmg` (drag
`AntonCU.app` to `/Applications`), and update (user-initiated) themselves (`ARCHITECTURE.md`
§8.1–§8.3; `R-108A`). Distribution is GitHub-only; the only egress in the product is the
user-initiated download (`RD-7`).

**Repo-artifact ordering before the first tag.**

1. `scripts/release-macos.sh` + `scripts/release-negative.sh` + `packaging/check-signing.sh` +
   `packaging/AntonCU.entitlements` (RT87–RT89, RT122, RT123) land and the release workflow's
   `build-sign` assembly/verification step is green.
2. `packaging/minisign.pub` (RT90) is committed before any updater code embeds it; the matching
   secret is registered as `MINISIGN_SECRET_KEY`.
3. `.github/workflows/release.yml` (RT91, RT92, RT132) lands with `guard` → `build-sign` → `publish`
   (four assets + cask update) → `round-trip` → `success`.
4. The updater (RT93–RT95, RT126–RT131) consumes only published assets and the committed public key;
   `Casks/anton-cu.rb` and README `## Install` (RT132/RT133) document the install channel; the
   runbooks and checklist (RT96) describe exactly what the workflow does.
5. RT124: a `workflow_dispatch` rehearsal (`publish:false`) is green **after push/CI**; then the
   version bump merges by its own PR, `main` is tagged `vX.Y.Z`, and the tag run publishes and
   round-trips. RT124 rehearsal run 51185494085 is recorded green.

**Ordering against install/update.** The updater's check reads the release list; the apply path
stops the agent, swaps the bundle, restarts the agent and verifies health; the previous bundle and
journal are deleted only after one healthy session. A bad release is taken out of the update path
with `gh release edit vX.Y.Z --prerelease`, never by moving the tag; the fix is a new patch tag
(`CI-AND-RELEASE.md` §10). Rollback on a user's machine is local and needs no server.

---

## 11 Exit criteria

Phase 9 Exit, restated as checkable conditions:

- [x] **Release guard:** tag equals the root workspace version, commit is an ancestor of
      `origin/main`, `Gate success` is green on that commit; dispatch cannot mint a new tag
      (`RT91`).
- [ ] **Round-trip:** minisign is verified before digests; the `.dmg` leg verifies signature,
      Gatekeeper, stapled ticket and `--version`; the `.pkg` leg verifies `pkgutil --check-signature`
      (Developer ID Installer), `spctl --assess --type install`, `stapler validate`, and the
      expanded payload's app signature/version/`anton-cu --version`; both negative tests fail closed
      (`RT92`), with the minisign tamper negative using explicit `-x SHA256SUMS.minisig`.
- [ ] **Exactly four assets** are published (`.dmg`, `SHA256SUMS` with two lines, `SHA256SUMS.minisig`,
      and the required `.pkg` — PKG is now a required release asset per owner direction 2026-12-17),
      and a missing asset fails the job (`RT90`); the Homebrew cask update PR is opened/updated from
      the verified `SHA256SUMS` and validated with `brew style` + offline `brew audit --cask`
      (`RT132`).
- [x] **Updater end-to-end** on the adopted golden host (`RD-20`: macOS 27.3 build 26C60 arm64;
      accepted deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display
      scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06
      items; macOS 14 deployment floor): check → verify → stage →
      journal → apply → restart → healthy; a forced failure restores the previous bundle (`RT93`,
      `RT94`). Satisfied 2026-12-24 by RE10 `RT105` (`docs/spikes/24-rollback-rehearsal.md`, PASS
      2026-12-24; N→N+1 apply, healthy restart, forced-failure rollback), host macOS 27.4 /
      26D5036g arm64 per RD-27 (`docs/spikes/25-golden-host-drift.md`).
- [x] **Fence:** a live recording or in-flight operation blocks apply and the UI says so; no
      background poll exists (test) (`RT93`, `RT95`, `RT129`).
- [x] **`U-48` closed** by `RT131`: update state files and the recovery journal have pinned
      schemas, cited from `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `up04` is `match`.
- [x] **Parity:** `up01`–`up07` read `match` or `fixed`, each citing its green test; a fixture is
      required only where `PARITY.md` records one (`up04`); `up08`/`up09` are closed by RE7
      (`RT69`/`RT71`); `up10_update_ui_states` is present and green and closed `U-54` (`up10` is `match`); RT128's
      named Rec/MCP tests are verified green (`Rec/**`/`MCP/recording` stay `match`). No RE9 row is `mismatch`.
- [x] **Gate:** §7 A and B green on the merged commit; coverage ≥90% line and ≥90% branch with
      non-zero counts (canonical jq asserting both percentages and both counts) and only
      `src/main.rs` excluded; both Swift test runs (`apps/AntonCU` and `apps/AntonCU/Packages/ShellKit`),
      format and lint green (the ~3,000-line budget is a design goal tracked in review, not a gate);
      the green `Gate success` run URL and raw counts are recorded in the PR body.
- [x] **Docs:** the four runbooks, README `## Install` (RT133) and the release checklist describe the
      shipped flow; every pin in them is machine-backed; there is no automated docs gate (removed
      2026-12-21; `ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`; `core-linux`
      optional/informational), so the docs are verified by review.
- [x] **RT124 evidence:** the `workflow_dispatch` (`publish:false`) rehearsal or tagged run is green
      with its run id recorded and `Release success` green; no local run substitutes.

**Status at 2026-12-11:** not started. Phase 0 has not run (no fixture set, no `fixtures/` tree);
`.github/` and `packaging/` do not exist; no signing credential exists on the plan host
(`docs/spikes/07-signing-notarization.md`; `CI-AND-RELEASE.md` §11 `SIGN-1`). `RD-20` qualification
(2026-12-15): the G2 Developer ID identity now exists at `~/traillens-signing` on the golden host
(public path only; no key material recorded); the signed `AntonCU.app` build, the CI signing
secrets/identity variable and the notarization credentials remain absent
(`CI-AND-RELEASE.md` §2.3, §11 `SIGN-1`). Every criterion above is an obligation, not a claim.

**Status at 2026-12-17:** RT87–RT92 are implemented on `topic/release-signing-ci` with a local
signed/notarized rehearsal passed and the six signing secrets and both identity variables
(`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) provisioned; the combined
`.p12` carries both Developer ID certificates. **PKG is now a required release asset per owner
direction 2026-12-17** (four assets: `.dmg`, `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`). RT93–RT96
and the appended RT122–RT133 are implemented in code on `topic/re9-distribution-update` (see the
2026-12-22 status below); the tag-driven CI run remains to be exercised.

**Status at 2026-12-22:** RE9 is **IN PROGRESS, not DONE** on `topic/re9-distribution-update`.
RT87–RT96 and appended RT122–RT133 are implemented in code; PR #31 pending; **not merged**. RT124
release-rehearsal evidence is recorded: `workflow_dispatch` `publish:false` run 51185494085 (green —
guard/build-sign green, publish/round-trip skipped, `Release success` green); the tag-driven CI path
has not been exercised (no tag cut). RT131 recovered
`fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`) and closed `U-48`; RT132/RT133
add the Homebrew cask install channel and README `## Install` section (`R-108A`, owner direction
2026-12-22); distribution is GitHub-only. RT128 (Rec/MCP audit fold, including
`fixtures/kimicu-0.7.10/recording/golden-row.jsonl`) is implemented and green (4,622 Rust tests,
0 skipped; 92.20% lines / 90.75% branches; 49 fixtures), so `Rec/**`/`MCP/recording` stay `match`.
`U-54` is closed by `up10_update_ui_states` (present and green); `OPEN-7`
(`anton-tcc-arm64` `tcc-integration` lane) is release-blocking, not a merge gate. **Superseded
(RT163, 2026-12-28):** `OPEN-7`/`O-13` are closed — the lane landed in `.github/workflows/ci.yml`
(PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since
2026-12-27); first green `main` run CI `52227710399` (head `edfed53`). There is no docs
gate (`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`; `core-linux` optional/
informational). Every exit box above remains open until the PR merges with `Gate success` and
RT124's evidence lands. Superseded 2026-12-23: RE9 is DONE — merged to `main` via PR #31 (squash
`68391f9`; branch `topic/re9-distribution-update` deleted); see the 2026-12-23 status below.

**Status (2026-12-23): DONE — merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted).** All 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`) landed. Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227 ShellKit tests; CI run `51187486466` green on `c21283c` including `Gate success`. `PARITY.md` §10 `Update/**Total**` reads `7 match · 3 fixed · 0 mismatch · 0 unverified` (`U-48` closed by RT131; `U-54` closed by `up10_update_ui_states`), and the §Gate summary read 177 rows — 138 `match` · 28 `fixed` · 0 `mismatch` · 11 `unverified`; the 11 residual `unverified` rows then belonged to Tools/Result/Input and were owned by RE10 — superseded by the RE10 merge to `main` via PR #33 (squash `e6e56aa`, 2026-12-24), which closes the gate at 177 rows — 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified` (`docs/PARITY.md` §Gate summary). RT124 release-rehearsal evidence is recorded: `workflow_dispatch` `publish:false` run 51185494085 (green — guard/build-sign green, publish/round-trip skipped, `Release success` green); the tag-driven CI path has not been exercised (no tag cut). Distribution is GitHub-only: four assets (`.dmg`, required `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), Homebrew cask `Casks/anton-cu.rb`, README `## Install`. The round-trip and published-four-assets boxes remain open pending a tagged release run; the golden-host updater end-to-end box is satisfied by RE10 `RT105` (`docs/spikes/24-rollback-rehearsal.md`, PASS 2026-12-24; N→N+1 apply, healthy restart, forced-failure rollback), host macOS 27.4 / 26D5036g per RD-27. `OPEN-7` remains: the `anton-tcc-arm64` `tcc-integration` lane is planned/not present, with real-permission tests release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate. **Superseded (RT163, 2026-12-28):** `OPEN-7` and `O-13` are closed — the lane landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`); first green `main` run CI `52227710399` (head `edfed53`).

---

## 12 Open questions & risks

### Open questions — resolved decisions

Each is resolved from source behaviour + repo constraints, recorded with evidence in the PR body,
and any changed contract updated in the same PR. None is closed by silence.

- **`release.yml` existence — resolved (a).** `release.yml` is created by RT91 and hardened by
  RT122/RT132; the entry line is satisfied by `ci.yml` + the workflow RE9 creates; the workflow is
  live and GitHub-only.
- **Staging-directory prefix — resolved (a).** `STAGING_PREFIX = "kimi-cu-upgrade-"` in
  `crates/cu-core/src/update/apply.rs`, matching `$TMPDIR/kimi-cu-upgrade-<UUID>`; `up03` stays
  `match` and no rename is recorded.
- **`minisign` pin — resolved (a).** CLI 2.0.1 (`minisign-2.0.1-macos.zip`, sha256
  `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), checksum-verified in
  `build-sign` and `round-trip`; recorded in `CI-AND-RELEASE.md` §2.2 and
  `docs/runbooks/release-signing.md`; `O-5` closed.
- **Verification dependencies — resolved (a).** `ureq` (`=2.12.1`, `native-tls`) is the only HTTP
  client and lives only in `cu-service::update`; `minisign-verify` (`=0.3.2`) and `sha2` implement
  in-process signature/digest verification in `cu-core::update::verify`; `cu-core` has no network
  dependency. `deny.toml`/`clippy.toml` headers record the RD-7/RD-9 exemptions.
- **Bundle-version plumbing — resolved (a)/(b) combined.** `scripts/release-macos.sh` accepts
  `--bundle-version <n>`, then `BUNDLE_VERSION` from the guard, then `git rev-list --count HEAD`;
  `build-sign` asserts `CFBundleVersion == bundle_version` on `dist/AntonCU.app` and the PKG
  payload; `--version 0.0.0` is the assemble-only smoke while the binary `--version` compares
  against the workspace version (`O-9` closed; `O-14` closed by the XcodeGen 2.49.1 archive path).
- **Owner direction 2026-12-22 — Homebrew cask install channel.** `Casks/anton-cu.rb` is the tap
  `mbuckaway/anton-cu` cask pointing at the GitHub Releases `.pkg`; README carries the `## Install`
  section; `R-108A` is the requirement; the `publish` job rewrites `version`/`sha256` from verified
  `SHA256SUMS`, runs `brew style` + offline `brew audit --cask`, and opens the cask PR; the release
  remains four assets and the round-trip proof is unchanged (`R-104`).
- **GitHub-only release path.** Distribution uses GitHub Actions, `gh`, GitHub Releases and the
  Homebrew cask only; no alternate forge or `tea` path appears in the release docs.
- **Status note (2026-12-22).** RT124 rehearsal run 51185494085 is recorded green; `U-54` is closed by `up10_update_ui_states`; RT128's named Rec/MCP tests are verified green; `OPEN-7` (`tcc-integration` lane) is
  release-blocking, not a merge gate. **Superseded (RT163, 2026-12-28):** `OPEN-7`/`O-13` are
  closed — the lane landed in `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the
  self-hosted runner `markmacmini-2` (registered and online since 2026-12-27); first green `main`
  run CI `52227710399` (head `edfed53`).

### Blocking items

- **`SIGN-1` — resolved 2026-12-17; extended for the required PKG asset.** The six signing secrets
  and both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`,
  `DEVELOPER_ID_INSTALLER_IDENTITY`) are provisioned per `docs/runbooks/release-signing.md` §1
  (`DEVELOPER_ID_APPLICATION_P12`, `DEVELOPER_ID_APPLICATION_P12_PASSWORD`,
  `APPSTORE_API_KEY_BASE64`, `APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`,
  `MINISIGN_SECRET_KEY`; `DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`).
  The combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both the Developer ID
  Application and Developer ID Installer certificate+key. **PKG is now a required release asset per
  owner direction 2026-12-17**, signed with the Developer ID Installer identity, notarized and
  stapled, installing `AntonCU.app` to `/Applications`. Evidence: `CI-AND-RELEASE.md` §2.3/§11
  `SIGN-1`; a local signed/notarized/stapled rehearsal passed 2026-12-17; the tag-driven CI path
  remains to be exercised on the first tag (RT92). A self-signed identity is never a substitute. If
  credentials were absent on another host, RT87 and unsigned work proceed; RT88's `codesign -dvvv`
  acceptance, RT89, RT90 and RT92 stop at the last completed task, branch green; RT91 and RT96 can
  complete against a rehearsal. `RD-20` records the golden host's G2 Developer ID Application and
  Developer ID Installer identities (public path only, no secrets).
- **`U-48` fixture — resolved by RT131.** `fixtures/kimicu-0.7.10/update/state-schemas.json` is
  committed and hashed in `manifest.json` with SHA-256
  `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`; `scripts/fixtures-verify.sh`
  passes (49 fixtures); `up04_update_state_schemas` is green and `U-48` is closed. The old
  `BLOCKING: U-48 fixture absent` no longer applies. Unobserved `UpdateJournal.Identity` field types
  remain opaque JSON values and are recorded as **D-26** in `docs/PARITY.md` (RE10 RT98, 2026-12-23,
  supersedes the proposed note; the update error vocabulary, `staged:true` reply and lease directory
  are D-27–D-29).

### Risks

| Risk | Mitigation in this epic |
|---|---|
| `PR-5` — signing, notarization or TCC fails on CI or the host | Pinned `macos-15`; named secrets with a preflight (`packaging/check-signing.sh`); the runbook's exact sequence; RT124's `workflow_dispatch` rehearsal (run 51185494085 green, recorded 2026-12-22) before any tag; `round-trip` as the only proof. Host and TCC facts follow `RD-20`: the adopted golden host is macOS 27.3 (build 26C60) arm64 with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14 remains the deployment floor); the default `macos-15` gate uses the platform seam, `test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job; `tcc-integration` is a planned self-hosted lane on `anton-tcc-arm64`, release-blocking and not a merge gate (`OPEN-7`; superseded RT163 2026-12-28: the lane landed in `.github/workflows/ci.yml` via PR #39, squash `edfed53`, on the self-hosted runner `markmacmini-2`; first green `main` run CI `52227710399`, head `edfed53`; `O-13`/`OPEN-7` closed); grants follow the LaunchServices-launched signed bundle. `SIGN-1` is resolved 2026-12-17 (six signing secrets, both identity variables, combined `.p12`; provisioned in the GitHub repo, names only) and a local signed/notarized/stapled rehearsal passed 2026-12-17; the tag-driven CI path remains to be exercised on the first tag (RT92). |
| `U-54` / RT128 parity-claim risk | `up10_update_ui_states` landed green in `cu-service::functional` and closed `U-54` (`up10` is `match`); RT128's named Rec/MCP tests are verified green (`Rec/**`/`MCP/recording` stay `match`). |
| `PR-11` — update apply or rollback leaves the machine broken | Staged bundle verified before use; backup + recovery journal; health check before cleanup; forced-failure test in RT94; the `RT105` rehearsal before Phase 10; previous bundle retained until one healthy session. |
| `PR-13` — the gate goes green with nothing run | `Release success` is terminal and red on a skipped `publish`/`round-trip`; the guard refuses a red commit; no release job is a required context; the local gate and count asserts are unchanged. |
| `PR-2` — a self-asserting test passes as evidence | RT92 verifies **published** assets only; fixtures are hashed and source-anchored; a locally built bundle is never round-trip evidence. |
| A credential leaks through a command line or log | `base64 -D` to `0600`, never echo, no `set -x`, cleanup in `if: always()`; the two `security` passphrases are the only documented argv exception (`release-signing.md` §2). |
| A privileged helper, distribution `.zip`, updater framework or bridge creeps in | `RD-9`/`RD-7` exclusions restated in §1; the required `.pkg` carries no scripts or privileged helper; `cargo deny` + `cargo machete`; `up06_no_sparkle`; the assembly assert on the unsigned override. |
