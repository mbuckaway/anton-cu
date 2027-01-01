# RE7 — Lifecycle and install — task sheet

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this sheet says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed (no probe, no `needs_fda`, no `full_disk_access` — `RT116` stays superseded/closed). UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **2026-12-31 zero-FDA update (supersession note).** Owner approved the mockup changes and the
> zero-Full-Disk-Access Safari setup revision landed in the uncommitted working tree on
> `topic/permission-guide` (not merged, not released). What changed relative to this sheet's
> historical criteria: Full Disk Access is removed from the product — no FDA probe, no `needs_fda`,
> no `full_disk_access` field in `status.get.permissions` / `permissions.guide` /
> `permissions.ensure` (payload `{state, accessibility, screen_recording,
> input_monitoring:"not_required"}`; ensure reply `{ok, accessibility, screen_recording,
> input_monitoring}`); `cu-macos::webdriver` (plist read/backup/write) deleted; `mcp.safari.enable`
> removed (frozen admin ops **16 = 11 + 5**: `mcp.safari.get`/`set`/`check`); `webdriver_plist_denied`
> and `safari_restart_required` removed; `mcp.safari.check` is FDA-free and never reads the plist.
> Safari automation is user-enabled in Safari Settings ▸ Advanced ▸ Show features for web
> developers + Developer ▸ Allow remote automation and external agents, quit/reopen Safari;
> optional copy-only `/usr/bin/safaridriver --enable` pasted by the user in Terminal (Anton-CU
> never opens Terminal, never runs `--enable`, no `sudo`/credentials). Screens 02/03/09 have no
> FDA row/control/note. Registry **9 screens, 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16,
> 06=7, 07=8, 08=11, 09=12), **319 copy keys**. `RD-16` and
> `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place; `PR-16`/`RT161` superseded/closed;
> `RT162` remains the one open owner-run Safari Settings checkbox verification; earlier UI review
> findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4 Settings pane naming)
> remain open. Verification: workspace tests pass; ShellKit 359 tests / 57 suites; app 35 tests;
> SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls + copy keys OK;
> `measure-mockups --check` 22 measurements match. **RT116's Full Disk Access probe/guide and the
> `needs_fda`/`full_disk_access`/`webdriver_plist_denied`/`PR-16` wording below are
> superseded/closed — do NOT implement them.** See `docs/REVIEW-FINDINGS.md` 2026-12-31 (zero-FDA
> round).

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE7` — Lifecycle and install | 7 | `M7` | M | `tech-lead-platform` with `tech-lead-release` | DONE — merged via PR #27 (squash `3cb17a8`; branch `topic/re7-lifecycle-install` deleted; entries resolved 2026-12-20 — see the Addendum — 2026-12-20 in §12) | `main` (branch deleted) | `PROJECTPLAN.md` §2.1, §2.2, §3 Phase 7, §4 RE7 (RT69–RT74, RT116), §5.1–§5.4, §6 (`PR-5`, `PR-8`, `PR-12`, `PR-14`, `PR-16`), §7.1–§7.3; `ARCHITECTURE.md` §1.1 (`RD-2A`, `RD-11`, `RD-14`, `RD-16`, `RD-20`, `RD-21`, `RD-22`), §3, §4.4, §5.3, §7, §8.2–§8.4, §9.4; `DESIGN.md` §2.3, §3.2, §3.4, §5.2, §5.4, §6.4, §6.6, §8, §9, §11 (`Q3`, `Q6`, `Q14`, `Q15`); `PARITY.md` oracle pin, RFR register, matrix 1 (`uds26`, `uds27`, `uds32`), matrix 9 (`ui12`, `ui13`, `ui14`), matrix 10 (`up08`, `up09`), divergences `D-03`, `D-04`, `D-06`, `D-11`, `D-21`; `CI-AND-RELEASE.md` §2.1–§2.3, §3.1, §4.1–§4.5, §5.2, §8, §9; `ANTON-CU-DESIGN-AND-FLOW.md` §3, §4.5, §11; `runbooks/permissions-and-tcc.md` §1a, §4 G-11; `spikes/15-golden-host.md`, `spikes/17-observation-plane.md` |

**Paired prompt:** `docs/execution-prompts/RE7-lifecycle-install.md`. The pair is 1:1: same epic, same seven tasks, same trace IDs, same gate commands. If the two differ, the sheet is the contract and the difference is a defect to fix in one pass.

---

## 1 Objective & outcome

**Outcome.** Anton-CU survives login, restart and reinstall. First launch registers a per-user launch agent; the service starts at load, binds and watches its own 0600 socket, is killed with `SIGKILL`, and is restarted by launchd. State is mode-correct (0700 root; 0600 socket, token, settings and desktop-access files) and single-instance. TCC probes never prompt, the 0.5 s/240 s waiter returns current values on timeout, the OS-aware guide routes below macOS 27.3 to the legacy Accessibility pane and on macOS 27.3 and later to `+` → **Choose App** under Privacy and Security → System and App Protection Override (never Bypass System Protections), and a re-signed build launched as a signed bundle via LaunchServices receives no inherited grant. Uninstall removes the agent and leaves recordings unless the user chooses otherwise. The original KimiCU 0.7.10 can coexist with no shared bundle, launch label, socket, token, state directory or recordings root, and no state migration.

**Exact ownership.**

| Artifact kind | Exact path / module | Owned here |
|---|---|---|
| Launch-agent registration | `crates/cu-macos/src/launchd.rs` (`DESIGN.md` §3.2; module `launchd` in `ARCHITECTURE.md` §4.1) | `LaunchAgent` register/unregister/status, typed `LaunchAgentError` |
| Launch-agent plist | Bundled destination fixed by `CI-AND-RELEASE.md` §5.2: `AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`; the in-repo source path is `OPEN-1` | Label, `ProgramArguments`, `RunAtLoad`, `ProcessType`, `AssociatedBundleIdentifiers`, no `MachServices` |
| Service lifecycle | `crates/cu-service/src/main.rs`, `crates/cu-service/src/server.rs`, `crates/cu-service/src/watchdog.rs` (`DESIGN.md` §3.2) | Startup order, shutdown, 15 s watchdog, rebind backoff, status vocabulary |
| TCC runtime | `crates/cu-macos/src/permissions.rs` (`DESIGN.md` §3.2; `PARITY.md` `up09` names `cu-macos/src/tcc.rs` — `OPEN-2`) | Probe without prompt, 0.5 s/240 s waiter, guide entry points, Input Monitoring advisory |
| Mode-correct state | `crates/cu-core/src/paths.rs`, `crates/cu-core/src/access.rs` (`PARITY.md` `ui12`/`ui14`), `crates/cu-service/src/server.rs` | 0700 root, 0600 files, exclusive lock, temp-and-rename, token rotation, single-instance lock |
| Install lifecycle | `crates/cu-macos/src/launchd.rs`, `crates/cu-service/src/main.rs`, `crates/cu-core/src/paths.rs` | First-launch bootstrap, drag-install expectations, uninstall, distinct identifiers, no migration |
| Lifecycle gate suite | `crates/cu-service/tests/integration/main.rs` (`RS-15`), modules `up` and `ui` | Four host tests plus the frozen selectors (see §3, RT74) |

**Explicit non-goals.**

- No packaging, signing, notarization, `SHA256SUMS`/minisign, release guard or updater — those are RE9 (`RT87`–`RT96`). RE7 consumes the signed build that Phase 7 Entry requires; it does not create the signing pipeline.
- No shell route redesign, **except** the RE6 shell defect fixes required to make the RE7-owned `ui12`/`ui13` rows truthful (Scope amendment 2026-12-20, §12 Addendum — 2026-12-20: the real shell seam is ShellKit `OnboardingModel`/`OnboardingCard`/`Presenter`/`ComputerAppsView`/`ControlSpec`; the dead `open-*` controls, the missing FDA/screen-recording pane URLs and the missing `absent` permission-state mapping are fixed in this PR under `tdd-swift-writer` with the audit evidence; `apps/AntonCU/src/permissions.rs` does not exist — `OPEN-5` resolved).
- No recording pipeline, HUD, consent or retention policy — RE8 (`RT75`–`RT86`). RT70 finalises a live recording as interrupted on shutdown because `DESIGN.md` §5.4 requires it; it does not implement recording.
- No state migration. No original KimiCU file is read, imported or rewritten (`PROJECTPLAN.md` §5.4; `DESIGN.md` §9.1; `R-108`).
- No privileged helper, system extension, Mach service, NSXPC, XPC selector or launchd socket activation (`RD-2`, `RD-2A`, `RD-9`, `D-04`). The release ships a Developer ID Installer-signed `.pkg` (a required release asset per owner direction 2026-12-17) that installs `AntonCU.app` to `/Applications` with no scripts and no privileged helper; RE7 does not own or build it (RE9).
- No TCP, loopback listener, telemetry, analytics or crash reporting (`RD-7`).
- No new admin op. The frozen set is **16 ops (11 + 5)** at the 2026-12-31 zero-FDA revision (`mcp.safari.enable` removed): `status.get`, `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `mcp.safari.get`/`set`/`check`, `recording.start`/`stop`/`discard`/`status`, `update.check`/`prepare`; RE7 wires the permission and status ops that RT53 already froze (`DESIGN.md` §6.4). Historical: the former 17 ops included `mcp.safari.enable`, and `permissions.ensure{needs_fda}` is removed.
- No user-facing uninstall control invented. The library operation is implemented and proven; the UI trigger is `OPEN-3`.
- No change to `.github/workflows/`, `deny.toml`, the coverage floor or the exclusion regex without an RD recorded in `ARCHITECTURE.md` (`CI-AND-RELEASE.md` §4.4).

**Addendum.** None. No letter-suffixed task has been added to RE7 at this revision; RT69–RT74 and RT116 are the frozen seven, and no existing ID is renumbered.

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

The relevance-scoped UI slice for RE7 is these five documents. They are the shell-facing contract that this epic's service state, TCC recovery and install lifecycle must preserve; RE7 writes no UI, so each is a boundary it must not contradict, not a deliverable.

- `docs/ui/UI-DATA-MAP.md` — the service-message → control map, the one-launch-agent/socket/token transport row, the additive `permissions.guide` result variant (pane and copy variant) the shell renders, the shell-owned state (`onboarding.completed`, per-route height, HUD and preview frames), and the rule that the shell never writes the service state directory.
- `docs/ui/UI-BEHAVIOUR.md` — panel and status-item behaviour, §3.3 and §10 OS-aware guide routing (legacy Accessibility pane below macOS 27.3; `+` → **Choose App** on macOS 27.3 and later) and the toggle opening the service-returned pane, the absence of a service-initiated open (the protocol has no push channel), the rendered 0.5 s/240 s permission waiter, and the destructive-action rules the uninstall discard path mirrors.
- `docs/ui/UI-COPY-DECK.md` — the frozen permission-state and error sentences (`desktop_access_denied`; `webdriver_plist_denied` was removed by the 2026-12-31 zero-FDA revision — guide-only, no retry, no `sudo` historically), the OS-variant onboarding copy (never Bypass System Protections wording), and the rule that the service returns codes and the shell renders these keys.
- `docs/ui/UI-GEOMETRY.md` — the frozen per-route heights and floating-surface frames, which are shell constants the service never writes or derives.
- `docs/ui/UI-GAP-REGISTER.md` — the closed decisions RE7 depends on: `G-13` (the onboarding card auto-opens once per install, gated by `onboarding.completed`), `G-05` (the onboarding permission rows; the former Full Disk Access row is removed by the 2026-12-31 zero-FDA revision), and §4's macOS 27.3 permission-flow follow-up closed by RD-21/RD-22 (120 controls at that revision; 137 at the 2026-12-31 zero-FDA revision).

RE11 maintains this UI-reference set by review: each epic sheet and its paired execution prompt cites exactly its assigned `docs/ui/` set; there is no automated docs gate (removed 2026-12-21). This list is the authoritative reference set for RE7.

**Authority and gate conditions true before work starts.**

1. **Phase 0 fixture gate.** `docs/spikes/` holds the `RT01`–`RT08` evidence records (the pending files numbered 10–16 and 18 in `PROJECTPLAN.md` §3 Phase 0), `fixtures/kimicu-0.7.10/manifest.json` is committed with a SHA-256 per file, and `scripts/fixtures-verify.sh` passes offline from a clean checkout. At this revision the records and manifest do not exist (`PROJECTPLAN.md` §7.4; `docs/spikes/00-README.md` §Scope and reconciliation notes). This is a `BLOCKING:` in §12.
2. **Phase 6 Exit.** RE6 is merged: nine route snapshots are green (`RT68`), the presenter is one `LSUIElement` with one status item (`RT59`), the onboarding route renders the 0.5 s/240 s waiter and the OS-aware `permissions.guide` variant rather than reimplementing them (`RT63`), and the ~3,000-line Swift budget is a design goal tracked in review (not a gate).
3. **Phase 7 Entry.** Requires a Developer ID identity and a Developer ID-signed `AntonCU.app` build; the RD-20 adopted golden host (macOS 27.3, build 26C60, arm64) holds the signed harness `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app` (hardened runtime) and can hold Accessibility and Screen Recording grants across a restart. The signed `AntonCU.app` is launched through LaunchServices, because grants follow the LaunchServices-launched signed bundle rather than a shell child attributed to its responsible parent. Per RD-20 the G2 identity exists on the golden host at `~/traillens-signing` (public path only), while the Developer ID-signed `AntonCU.app` build, the CI signing secrets/identity variable and the notarization credentials remain absent (`CI-AND-RELEASE.md` §2.3; `docs/spikes/00-README.md` host facts; `docs/spikes/07-signing-notarization.md`). This is a `BLOCKING:` in §12.
4. **Upstream seams merged.** `RT12` (`InstallPaths`, state paths, constant-time token compare), `RT13` (UDS server, bind/chmod/accept), `RT53` (admin tier with `status.get`, `permissions.ensure`, `permissions.guide` returning the OS-aware guide variant, `desktop_access.set`) and `RT63` (onboarding route rendering that variant) are merged and green. `RT06` (golden-host TCC probe) is recorded as ENTRY on the RD-20 host (`docs/spikes/15-golden-host.md`), not PASS: the TCC grant matrix is unreadable and the re-signed-build re-prompt proof is a Phase 7 task; the Phase 0 evidence probes remain pending (item 1).
5. **Runners and host.** `macos-15` and `ubuntu-24.04-arm` are the GitHub-hosted labels: `lint`, `test`, `swift`, `ui-registry` and `gate` run on `macos-15`, while `core-linux` on `ubuntu-24.04-arm` is optional and informational (not a `needs:` of `gate`; its failure does not block). TCC-dependent tests use the named self-hosted `anton-tcc-arm64` host and the `tcc-integration` lane (`CI-AND-RELEASE.md` §2.1). The adopted golden host is macOS 27.3 (build 26C60) arm64 (`RD-20`; `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md`); macOS 14 remains the deployment floor. `macos-14` and `*-latest` labels are absent. `Q15` (the System and App Protection Override pane deep link and whether a public probe exposes grant scope) is an implementation-time `OPEN` verified on the golden host in `RT71`, with the Privacy and Security root fallback if no deep link exists and no invented URL or scope-probe API.
6. **Pinned toolchain and gate.** The root `Cargo.toml` carries the RE1-pinned `[workspace.package] rust-version`; `ci.yml` carries the dated `NIGHTLY`; `Gate success` is the only required check; `node scripts/gen-ui-registry.mjs --check` is green and the docs gate was removed 2026-12-21 (`CI-AND-RELEASE.md` §2.2, §4.1, §4.5).
7. **Documents read.** `docs/runbooks/permissions-and-tcc.md` §1a and §4 G-11 (TCC boundary, macOS 27.3 System and App Protection Override with `+` → **Choose App** per-app scoping, never Bypass System Protections, responsible-process attribution, launch agent, banned operations), `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md` (the RD-20 host, LaunchServices-launched signed bundle, legacy Accessibility pane split), and `docs/runbooks/release-signing.md` §1–§2 (secrets, never echoed) are read before any credential-shaped step. `DESIGN.md` Q15 and §6.4 (`permissions.guide` additive variant) are read before `RT71`. For RT116 (superseded/closed 2026-12-31): read `ARCHITECTURE.md` §1.1 `RD-16` (zero-FDA Safari automation, manual enable, FDA-free probe, no plist write, no `mcp.safari.enable`); the historical Full Disk Access probe/write and `PR-16` are closed and must not be implemented.
8. **No task starts behind an unresolved governing probe** (`PROJECTPLAN.md` §1.2). The entry conditions above are checked, not assumed; a missing condition stops the epic at the last green commit.

**Scope guards — this epic must not touch.**

- `scripts/release-macos.sh`, `packaging/`, `release.yml`, `SHA256SUMS`, minisign keys, notarization or the `update` helper (RE9). The only interaction is that the launch-agent plist must satisfy the `--assemble-only` assert in `CI-AND-RELEASE.md` §5.2 when RT87 lands.
- `apps/AntonCU` Swift product code beyond the existing RT63 seam, **except** the RE6 shell defect fixes landed under the 2026-12-20 scope amendment (§1 non-goals; §12 Addendum — 2026-12-20, `OPEN-5`): the dead `open-*` controls, the missing FDA/screen-recording pane URLs and the missing `absent` permission-state mapping in the real ShellKit seam (`OnboardingModel`/`OnboardingCard`/`Presenter`/`ComputerAppsView`/`ControlSpec`), written by `tdd-swift-writer`. Any other `ui13` Swift defect is raised against RE6 rather than written under a `tdd-rust-writer` tag; `apps/AntonCU/src/permissions.rs` does not exist.
- `crates/cu-core/src/record/`, `crates/cu-service/src/recording.rs` beyond the shutdown/startup interruption hooks that RT70 needs.
- `~/Library/Application Support/KimiCU/` and any original recording directory. Tests use a temporary HOME and may create a sentinel only under that temporary HOME; the real original state is never read or written.
- `TCC.db`, SIP, entitlements that claim a TCC grant, `sudo`, `get-task-allow`, Bypass System Protections as an instructed, requested or required grant path, and any prompt at launch or on a timer (`docs/runbooks/permissions-and-tcc.md` §7; RD-22).
- `.github/workflows/`, `deny.toml`, the coverage floor and the `src/main.rs` exclusion regex (`CI-AND-RELEASE.md` §4.4).

---

## 3 Task breakdown

Each task is atomic, has one writer, one trace pointer and at most five acceptance criteria. `[KIND]` uses the `PROJECTPLAN.md` §4 legend.

### RT69 — Launch agent identity and registration [PORT]

**Build.** Implement `crates/cu-macos/src/launchd.rs` with `LaunchAgent` (`register`, `unregister`, `status`) and a typed `LaunchAgentError` (`source-inventory.md:442`). The real backend calls `SMAppService` register/unregister/status; a `mockall`-generated double implements the backend for unit tests, and the `test-platform` fake is available for functional tests (`DESIGN.md` §3.5; `rules/coding-guidelines.md`). Author the launch-agent plist content: `Label = io.github.mbuckaway.anton-cu.service`; `ProgramArguments = [anton-cu, service]` (bundled binary `<bundle>/Contents/MacOS/anton-cu`, `CI-AND-RELEASE.md` §5.2); `RunAtLoad = true` (`RD-2A`); `ProcessType = Interactive` and `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]` carried from the source (`KIMICU-HOW-IT-WORKS.md:17-22`; `D-11` changes only the label, argv, bundle id, load policy and Mach service); **no `MachServices`** (`D-04`, `RD-2`). The bundled destination is fixed by `CI-AND-RELEASE.md` §5.2; the in-repo source path follows `OPEN-1`. The gate test is `-P integration: up::up08_launch_agent_identity` (`PARITY.md` matrix 10, `fixed`, `D-11`).

**Dev-steps (Red → Green → Refactor → validate).**
- **Red:** author `up08_launch_agent_identity` first in the integration suite (`crates/cu-service/tests/integration/main.rs`, module `up`, `RS-15`). Assert the six plist facts (label, argv, `RunAtLoad`, `ProcessType`, `AssociatedBundleIdentifiers`, no `MachServices`) and the typed failure path. Run `cargo nextest run --locked -P integration -E 'test(up08_launch_agent_identity)'` and observe the named failure locally. Do not commit a red test (`RS-14`).
- **Green:** implement `launchd.rs`, the plist and the backend seam until the test passes. Add a unit test in `crates/cu-macos/src/launchd/tests.rs` for the `SMAppService.Status` mapping and the typed error.
- **Refactor:** keep the platform call behind the backend seam; no `unwrap`/`expect`; one `// SAFETY:` comment per `unsafe` block in the FFI module.
- **Validate:** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; the targeted test; `plutil -lint` on the plist; `! plutil -extract MachServices raw -o - "$PLIST"`; the `ProcessType` and `AssociatedBundleIdentifiers` assertions in §7.

**Acceptance.**
1. `-P integration: up::up08_launch_agent_identity` is green and asserts `Label`, `ProgramArguments`, `RunAtLoad = true`, `ProcessType = Interactive`, `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]` and the absence of `MachServices`.
2. A failed registration returns `LaunchAgentError` (typed, no panic) and `status` reflects the failure; the success path reports registered.
3. Registration survives a logout/login on the golden host; if the runner cannot perform the logout/login half, record `OPEN-7` with the host requirement — never `#[ignore]`.
4. `plutil -lint` exits 0 and `plutil -extract MachServices raw` finds no key.
5. The gate count includes the new test; coverage remains 90/90 line and branch with a non-zero count.

**RFR-trace.** `RFR-12` (`PARITY.md` matrix 10, `up08`, `fixed`, `D-11`). The row's `target_impl` cell says `cu-macos/src/launch_agent.rs`; implement the `DESIGN.md` §3.2 path `crates/cu-macos/src/launchd.rs` and reconcile the cell in the same PR (`OPEN-2`).

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`.

### RT70 — Service lifecycle [PORT]

**Status:** `uds26_server_start_stderr` (`fixed`, D-03), `uds32_state_paths_anton_cu` (`fixed`, D-06) and `uds27_watchdog_rebind_status` (`match`) already landed and are green (the watchdog and `uds27` landed in RE5 RT57; `uds26`/`uds32` landed earlier); RE7 RT70 owns only the launch-agent/lifecycle integration re-proof. `ui12` is a non-§1 UI row and stays RE7.

**Build.** Implement the startup sequence in `crates/cu-service/src/main.rs`: acquire `runtime.sock.lock` exclusively and non-blocking (second instance refused), create `~/Library/Application Support/AntonCU/` with mode 0700, bind `runtime.sock`, chmod it 0600, write the start line (`anton-cu runtime: listening on UDS\n`, `D-03`), then enter the accept/watchdog loop. Implement `crates/cu-service/src/server.rs` bind/chmod/accept and stop-accept. Implement `crates/cu-service/src/watchdog.rs`: a 15 s tick that checks `fcntl(F_GETFD)` and `fstat` dev/ino, rebinds on `listen-fd-invalid` or `path-missing-or-replaced`, backs off `min(0.5 * 2^retry, 30) s`, and reports status `stopped` / `rebinding` / `listening` (plus `disabled` at the handler layer) (`source-inventory.md:51-53`; `PARITY.md` `uds27`). Implement shutdown: stop accepting, cancel pending requests (`cu-core::pending`), finalise a live recording as interrupted (`crates/cu-service/src/recording.rs`), remove the socket, release the lock. On startup, mark unfinished recordings interrupted (`DESIGN.md` §5.4). The watchdog and `uds27_watchdog_rebind_status` already landed in RE5 RT57; RT70 wires and re-proves the launch-agent/lifecycle integration, and `uds26_server_start_stderr` remains a regression (`D-03`).

**Dev-steps (Red → Green → Refactor → validate).**
- **Red:** `uds27_watchdog_rebind_status` already landed and is green in RE5 RT57; author the launch-agent/lifecycle integration proof and the single-instance and shutdown assertions (descriptive `up::single_instance_lock`; no `upNN` id is minted, `OPEN-4`). Run `cargo nextest run --locked -P integration -E 'test(uds27_watchdog_rebind_status) | test(up::single_instance_lock)'` and observe the new lifecycle failure locally. Do not commit red (`RS-14`).
- **Green:** implement startup, bind/chmod, watchdog and shutdown. Use an injected `cu-core::clock::Clock` for the 15 s tick and backoff in unit tests (`DESIGN.md` §3.4; `RS-19`); the integration test may use real time with bounded waits.
- **Refactor:** one lifecycle state machine; no thread holds the gate while waiting on a socket write or platform callback (`DESIGN.md` §5.2); no `unwrap`/`expect`.
- **Validate:** targeted integration test; `uds26_server_start_stderr`; `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; the full gate in §7.

**Acceptance.**
1. `-P integration: uds::uds27_watchdog_rebind_status` remains green as regression for `listen-fd-invalid` and `path-missing-or-replaced`, with the 15 s tick, the 30 s backoff cap and the three status literals (the watchdog landed and is green in RE5 RT57; RT70 re-proves the launch-agent/lifecycle integration).
2. A second instance is refused by `runtime.sock.lock`; the first instance stays listening.
3. Deleting the socket path triggers a `path-missing-or-replaced` rebind; the socket is restored and the status returns to `listening`.
4. Shutdown stops accept, cancels pending with the existing semantics, finalises a live recording as interrupted, removes the socket and releases the lock, leaving no socket path.
5. Startup order is lock → state root 0700 → bind → chmod 0600 → start line; `uds26_server_start_stderr` (`fixed`, D-03) remains green as a regression (already landed; not re-flipped in RE7).

**RFR-trace.** `RFR-1` (`PARITY.md` matrix 1, `uds27`, `match`; `uds26`, `fixed`, `D-03`; `R-18`).

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`.

### RT71 — TCC runtime [PORT]

**Build.** Implement `crates/cu-macos/src/permissions.rs` with a `PermissionRuntime` that probes Accessibility via `AXIsProcessTrustedWithOptions` with the prompt option **false** and Screen Recording via `CGPreflightScreenCaptureAccess`, without prompting (`source-inventory.md:462-466`; `R-70`). Implement `ensure(needs_ax, needs_screen, timeout_ms)`: if satisfied, complete immediately; otherwise append a waiter and poll every 0.5 s up to 240 s; each completion fires exactly once; timeout returns the **current values**, not an error (`R-71`). Implement the OS-aware guide entry points (`R-70` amended by RD-21/RD-22): below macOS 27.3 the guide opens the legacy Accessibility pane (`x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`); on macOS 27.3 and later it opens Privacy and Security → System and App Protection Override and instructs `+` → **Choose App** for the signed Anton-CU app (per-app scoping). The service produces the guide variant and pane through the additive `permissions.guide` result (no new admin op and no `admin_version` change, `DESIGN.md` §6.4), and the shell renders it; the service and its guide variant never instruct, request or require Bypass System Protections (RD-22). `DESIGN.md` Q15: verify the override-pane deep link on the golden host; record the observed URL or fall back to the Privacy and Security root when no deep link exists, never invent a URL, and invent no scope-probe API (the public trust probe does not report whether a grant came from Choose App or the broad override; record scope visibility as a limitation if no API exists). The Swift onboarding card is RT63's seam and is not reimplemented. Wire the frozen admin ops `permissions.ensure` and `permissions.guide` in `crates/cu-service/src/admin.rs` (RT53 owns the tier) and report permission values through `status.get` (`DESIGN.md` §6.4). Render the Input Monitoring advisory without inventing a probe or raw string: the raw string and probe site are unrecovered (`source-inventory.md:463`; Gap 46; `OPEN-6`). Re-probe at every operation boundary; never cache "granted" for the process lifetime (`docs/runbooks/permissions-and-tcc.md` rule 8). Full Disk Access is not part of this runtime and (updated 2026-12-31 zero-FDA revision) it is removed from the product entirely: no FDA probe, no `needs_fda`, no `full_disk_access` field; the historical RT116 probe is superseded/closed. Gate tests: `-P integration: ui::ui13_permission_guidance` and `-P integration: up::up09_tcc_reidentity`.

**Dev-steps (Red → Green → Refactor → validate, tests first).**
- **Red:** author the waiter and guide-routing unit tests first in `crates/cu-macos/src/permissions/tests.rs` with an injected `cu-core::clock::Clock` and a timer/sleeper seam so the test advances time without real sleeps (`RS-19`); use the project's standard mocking library for the double (`rules/coding-guidelines.md`). Cases: satisfied → immediate; unsatisfied → poll at 0.5 s; timeout at 240 s returns current values exactly once; below macOS 27.3 the guide variant opens the legacy Accessibility pane; on macOS 27.3 and later it opens the System and App Protection Override path and instructs `+` → **Choose App** per-app scoping; no variant contains Bypass System Protections wording. Run `cargo nextest run --locked -E 'test(permissions)'` and observe the failure locally. Do not commit red (`RS-14`).
- **Green:** implement the probes, waiter, OS-aware guide model and `permissions.guide` variant result; wire the admin ops; run `cargo nextest run --locked -P integration -E 'test(ui13_permission_guidance)'`. Verify `Q15` on the RD-20 golden host with the LaunchServices-launched signed bundle: record the observed override-pane deep link or the Privacy and Security root fallback; invent no URL and no scope-probe API.
- **Refactor:** one runtime, one waiter; callbacks resolve a channel and never run engine code on a platform thread (`DESIGN.md` §3.4); typed errors and `PermissionRecovery` for a missing grant (`DESIGN.md` §7.1).
- **Validate:** unit and integration tests; `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; the TCC lane on `anton-tcc-arm64` for `up09`; 90% line and 90% branch coverage with non-zero counts.

**Acceptance.**
1. Tests first (Red → Green → Refactor); `-P integration: ui::ui13_permission_guidance` is green: probe without prompting, the 0.5 s/240 s waiter, OS-aware guide routing — below macOS 27.3 the legacy Accessibility pane; on macOS 27.3 and later Privacy and Security → System and App Protection Override with `+` → **Choose App** for the signed Anton-CU app — and the two-step return are rendered from service truth; the variant and pane come from the service via `permissions.guide` and the shell renders them; never instructing, requesting or requiring Bypass System Protections (RD-21/RD-22).
2. `-P integration: up::up09_tcc_reidentity` is green on `anton-tcc-arm64` for the LaunchServices-launched signed bundle: a re-signed build receives no inherited grant and the onboarding path handles it. If the host is unavailable, record `OPEN-7` with the host requirement — never `#[ignore]`.
3. A timeout returns the current values, not an error, and fires the completion exactly once; coverage stays at the 90% line and 90% branch floor with non-zero counts.
4. `permissions.ensure` and `permissions.guide` honor `needs_ax`, `needs_screen`, `timeout_ms` and `kind`; `status.get` reports the current values; no new admin op is added and no scope-probe API is invented (the public trust probe does not report whether a grant came from Choose App or the broad override; record scope visibility as a limitation if no API exists). `Q15` is verified on the golden host: record the observed override-pane deep link or fall back to the Privacy and Security root if no deep link exists, never inventing a URL.
5. Input Monitoring renders as advisory without a recovered probe or raw string; the gap is recorded, not guessed.

**RFR-trace.** `RFR-11` (`PARITY.md` matrix 9, `ui13`, `match`; requirements `R-70`, `R-72` amended by RD-21/RD-22; `DESIGN.md` Q15). RT71 also must leave `up09_tcc_reidentity` (RFR-12, `up09`, `match`) green; the row's owner remains RFR-12, and RT74 owns the lifecycle gate suite that invokes `up09`.

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`. The Swift seam for `ui13` is ShellKit (`OnboardingCard`/`ControlSpec`/`Presenter` under `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/`; `docs/PARITY.md:525`; `OPEN-5` resolved 2026-12-20); RT71 drives the service side and writes no Swift.

### RT116 — Full Disk Access probe and guide [PORT] — SUPERSEDED/CLOSED 2026-12-31

**Superseded 2026-12-31 by the zero-FDA Safari setup design (do NOT implement an FDA probe,
`needs_fda`, `full_disk_access`, `permissions::full_disk_access_probe`, an FDA pane control, or
`webdriver_plist_denied`).** The FDA probe, `permissions.ensure{needs_fda}`, the
`open-full-disk-access-settings` control and the `webdriver_plist_denied` recovery are removed; the
permissions payload is `{state, accessibility, screen_recording, input_monitoring:"not_required"}`,
the `permissions.ensure` reply is `{ok, accessibility, screen_recording, input_monitoring}`, and
screens 02/03/09 carry no FDA row/control/note. Safari automation is user-enabled in Safari Settings
(Show features for web developers; Developer ▸ Allow remote automation and external agents; quit and
reopen Safari; optional copy-only `/usr/bin/safaridriver --enable`) and probed by the FDA-free
`mcp.safari.check` (explicit free loopback port, `GET /status`, `POST /session`; never reads
`~/Library/WebDriver/com.apple.Safari.plist`). `R-77` and `RD-16` are amended in place;
`PR-16`/`RT161` are closed as superseded; `RT162` (owner-run Safari Settings checkbox verification)
remains open.

Historical build/dev-steps/acceptance (kept as history only): `permissions::full_disk_access_probe`
mapping `EPERM` → denied / `ENOENT` → absent, `open-full-disk-access-settings` → `?Privacy_AllFiles`,
a denied grant yielding `webdriver_plist_denied`, `sudo`/`tccutil` absent; `RFR-11`; `R-77`. All of
it is removed and must not be rebuilt.

**Agent.** none (closed).

### RT72 — Mode-correct state [PORT]

**Build.** Implement mode-correct state in `crates/cu-core/src/paths.rs`: the state root 0700; `runtime.sock`, `runtime.token`, `settings.json` and `desktop-access.json` 0600 (`ARCHITECTURE.md` §5.3; `R-09`). (`uds32_state_paths_anton_cu` and the `0600` runtime files, including the distinct `runtime.approval` secret, are already landed and green from RE5; RT72 re-runs them as regression.) Implement `crates/cu-core/src/access.rs` `DesktopAccessFile` with the versioned envelope `{version, enabled, updated_at}` (`RD-14`, `D-21`), enabled iff the persisted state contains `computer-use` (`source-inventory.md:473-475`; `Q6`), exclusive file lock and write-to-temp + rename. Implement `settings.json` with a version field and the same exclusive-lock/temp-and-rename discipline. A version mismatch aborts the write; a failed rename leaves the old file intact. Implement token handling: 36-byte UUID, constant-time compare through RT12's `secure_eq`, never logged, `Debug` redacted; rotation only on reinstall or explicit user action (`Q3`). Implement the single-instance lock file semantics shared with RT70. Gate tests: `-P integration: ui::ui12_desktop_access_toggle`, `-P functional: ui::ui14_desktop_access_file`, `-P unit: uds::uds32_state_paths_anton_cu`. `uds10_token_compare` is RT12's row and is `match` (U-03 retired); RE7 does not reclassify it.

**Dev-steps (Red → Green → Refactor → validate).**
- **Red:** author the unit tests first: mode bits on each path, the `{version, enabled, updated_at}` envelope, a version-mismatch refusal, a failed rename that leaves the old file, and a `Debug` output that does not contain the token. Use a `TempDir` (`RS-19`) and force the rename failure by making the destination directory read-only after the old file and the temp file exist — do not mock `std::fs`. Run `cargo nextest run --locked -E 'test(uds32_state_paths_anton_cu) | test(access) | test(token)'` and observe the failure locally. Do not commit red (`RS-14`).
- **Green:** implement the mode, write and token primitives; run `ui14` and `ui12`.
- **Refactor:** one atomic-write helper used by settings and desktop access; one token newtype with a redacted `Debug`; no `unwrap`/`expect`.
- **Validate:** unit, functional and integration tests; `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; the mode matrix in RT74.

**Acceptance.**
1. The mode assertions pass: state root 0700; socket, token, settings and desktop-access 0600; no file is group- or world-readable.
2. `-P integration: ui::ui12_desktop_access_toggle` and `-P functional: ui::ui14_desktop_access_file` are green, including the versioned envelope and the enabled/disabled semantics.
3. A failed rename leaves the old file intact; a version mismatch aborts the write; a successful write is atomic.
4. The token is a 36-byte UUID, compared in constant time, never logged, and `Debug` does not reveal it; rotation happens only on reinstall or explicit user action.
5. The single-instance lock is enforced with RT70; `uds32_state_paths_anton_cu` remains green as a regression (already landed and green; not re-flipped in RE7); `uds10_token_compare` is not reclassified by this task.

**RFR-trace.** `RFR-3` (`PARITY.md` matrix 1, `uds32`, `fixed`, `D-06`). RT72 also must leave `ui12` and `ui14` (RFR-11) green; RT72's trace pointer remains RFR-3. `uds10_token_compare` is RT12's row and is `match` (U-03 retired); RE7 does not flip it.

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`.

### RT73 — Install lifecycle [PORT]

**Build.** Implement first-launch bootstrap: if the state root or token is absent, create them with the RT72 modes; if the launch agent is not registered, register it (`LaunchAgent::register`, RT69); do not start a second instance (RT70's lock). The shell opens the panel at Dashboard on first launch (RT59/RT66); the Rust bootstrap does not draw. Implement drag-install expectations: the assembled `AntonCU.app` runs from `/Applications` or a temporary prefix, carries `CFBundlePackageType=APPL`, `LSUIElement=true`, arm64-only binaries, and has no privileged helper or system extension; the release `.pkg` (a required release asset per owner direction 2026-12-17) is a Developer ID Installer-signed container that installs `AntonCU.app` to `/Applications` with no scripts or helper (`ARCHITECTURE.md` §8.2; `CI-AND-RELEASE.md` §5.2; `RD-9`). Implement uninstall: `LaunchAgent::unregister` removes the launch agent; recordings are **not** removed unless the user chooses discard (`recording.discard` with `confirm:true` removes one session, RE8's op). The user-facing uninstall trigger is not defined by the plan set and no test id exists in `mockups/src/screens/registry.ts`; implement the library operation and prove it by direct invocation (`OPEN-3`). Distinct identifiers and no migration: bundle `io.github.mbuckaway.anton-cu`, launch label `io.github.mbuckaway.anton-cu.service`, socket/token/state/recordings under `~/Library/Application Support/AntonCU/`, never `~/Library/Application Support/KimiCU/`; no original recording is imported (`RD-11`; `R-100`, `R-108`; `ARCHITECTURE.md` §8.4). Gate tests: the install/uninstall integration test (`up::install_uninstall_bootstrap`, descriptive; `OPEN-4`) and the coexistence path disjointness assertions; `up08` remains a regression.

**Dev-steps (Red → Green → Refactor → validate).**
- **Red:** author `up::install_uninstall_bootstrap` first: bootstrap from an empty temporary HOME creates the 0700 state root and 0600 token, registers the agent, a second bootstrap is refused by the lock, uninstall calls `unregister`, and a recording sentinel survives uninstall. Add the path-disjointness assertions. Run `cargo nextest run --locked -P integration -E 'test(up::install_uninstall_bootstrap)'` and observe the failure locally. Do not commit red (`RS-14`).
- **Green:** implement bootstrap, uninstall and the distinct-path assertions. Run the test.
- **Refactor:** one bootstrap state machine; no original-state read; no `unwrap`/`expect`.
- **Validate:** targeted integration test; `up08`; `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; the full gate in §7.

**Acceptance.**
1. `up::install_uninstall_bootstrap` is green: first launch creates the state root/token, registers the agent, refuses a second instance, uninstalls by unregistering the agent and leaves the recording sentinel.
2. The assembled app runs from `/Applications` or a temporary prefix with no privileged helper or system extension; the release `.pkg` is Developer ID Installer-signed and installs `AntonCU.app` to `/Applications` with no scripts or helper; `CFBundlePackageType=APPL`, `LSUIElement=true`, arm64-only.
3. Uninstall removes the agent and leaves `recordings/` unless the user chooses discard with `confirm:true`.
4. Anton-CU and KimiCU share no bundle, launch label, socket, token, state directory or recordings root; a temporary-HOME sentinel under `KimiCU/` is neither read nor imported.
5. TCC re-prompts for the differently signed build (`up09`) and the onboarding path handles it; no grant is assumed.

**RFR-trace.** `RFR-12` (`PARITY.md` matrix 10, `up08`; `R-100`, `R-108`). The install/uninstall test is not a new frozen `upNN` row; it is an additional test in the `up` suite (`OPEN-4`).

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`.

### RT74 — Lifecycle gate suite [TEST]

**Build.** Own the lifecycle gate suite in `crates/cu-service/tests/integration/main.rs` (`RS-15`), which invokes the RT71-paired `up09_tcc_reidentity` and runs the following tests:
1. `up::launchd_sigkill_restart` — start the service through the registered agent, read its pid, `kill -9` it, assert launchd restarts it, the socket is rebound and `launchctl print "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"` reports the job. No manual step.
2. `up::state_mode_matrix` — assert the mode matrix from RT72 on a temporary HOME: root 0700; socket, token, settings and desktop-access 0600; the lock refuses a second instance.
3. `up09_tcc_reidentity` (frozen selector, invoked by this suite) — the TCC re-identity test paired with RT71: a re-signed build launched as a signed bundle via LaunchServices receives no inherited Accessibility or Screen Recording grant; the onboarding path handles the re-prompt. This test is TCC-dependent and runs in the `tcc-integration` lane on `anton-tcc-arm64`, selected by the suite's TCC filter; it is not `#[ignore]`d, and the lane is release-blocking but not a required PR context (`CI-AND-RELEASE.md` §2.1).
4. `up::coexistence_original_app` — create a temporary HOME with a fake `KimiCU/` state directory and sentinel token/recording; run Anton-CU; assert no file under the fake `KimiCU/` tree is read, written or imported, and that every Anton-CU path is under `AntonCU/`.
The launchd-restart, mode-matrix, coexistence and install/uninstall test names are descriptive and mint no `upNN` id (`OPEN-4`). The phase report is the PR body section `## Phase 7 evidence`; it links each test and each run (local, `macos-15`, `anton-tcc-arm64`).

**Dev-steps (Red → Green → Refactor → validate, tests first).**
- **Red:** author the suite's tests first; the suite invokes `up09_tcc_reidentity` whose TCC assertions are authored with RT71; run `cargo nextest run --locked -P integration -E 'test(up::launchd_sigkill_restart) | test(up::state_mode_matrix) | test(up::coexistence_original_app)'` and observe the named failures locally. Do not commit red (`RS-14`). Run the invoked TCC test on `anton-tcc-arm64` through the `tcc-integration` filter with the LaunchServices-launched signed bundle.
- **Green:** make the tests pass against RT69–RT73; no test is `#[ignore]`d, filtered, feature-gated off or excluded from the default run (`RS-16`).
- **Refactor:** share the temporary-HOME and fake-agent fixtures; keep each test single-act (`RS-8`); no real user state.
- **Validate:** the full gate in §7; the `tcc-integration` lane; `cargo nextest list` count includes every new test.

**Acceptance.**
1. The lifecycle gate suite invokes `up09_tcc_reidentity` and its four tests run without manual steps on their named hosts: launchd restart (`SIGKILL` → relaunch), mode matrix, TCC re-prompt, coexistence.
2. The TCC half runs in `tcc-integration` on `anton-tcc-arm64`; a skipped half is recorded as `OPEN-7` with the host requirement, never `#[ignore]`d (`CI-AND-RELEASE.md` §2.1).
3. No test is `#[ignore]`d or filtered out of its lane; `cargo nextest list` sees each test; the coverage count is non-zero.
4. The PR body's `## Phase 7 evidence` links each test and each host run.
5. `Gate success` is green; `tcc-integration` is green or `OPEN-7` with the host requirement.

**RFR-trace.** `RFR-12` (`PARITY.md` matrix 10, `up08`, `up09`; the suite also proves the mode and coexistence contracts from `R-100`, `R-101`, `R-108`).

**Agent.** `tdd-rust-writer`. PR fixes by `pr-fix-rust-writer`.

### Epic RFR-trace

| RFR | Task(s) | Parity rows this epic must leave green |
|---|---|---|
| `RFR-1` | RT70 | `uds26_server_start_stderr` (`fixed`, `D-03`, already landed and green), `uds27_watchdog_rebind_status` (`match`, already landed and green in RE5 RT57); RT70 re-proves the launch-agent/lifecycle integration |
| `RFR-3` | RT72 | `uds32_state_paths_anton_cu` (`fixed`, `D-06`, already landed and green as regression); `uds10_token_compare` is RT12's row and is not reclassified by RE7 |
| `RFR-11` | RT71, RT72 (RT116 superseded/closed 2026-12-31 — no FDA probe) | `ui12_desktop_access_toggle` (`match`), `ui13_permission_guidance` (`match`), `ui14_desktop_access_file` (`fixed`, `D-21`); `R-77` amended to no TCC/no FDA for Safari automation |
| `RFR-12` | RT69, RT73, RT74 | `up08_launch_agent_identity` (`fixed`, `D-11`), `up09_tcc_reidentity` (`match`) |

No row this epic owns may read `mismatch` or `unverified` at hand-back. RT72's trace pointer is `RFR-3`; the `ui12`/`ui14` rows it also leaves green are `RFR-11` and remain owned by `RFR-11`.

**Row ownership.** `uds26_server_start_stderr` (`fixed`, `D-03`) and `uds32_state_paths_anton_cu` (`fixed`, `D-06`) already landed and are green; RE7 RT70/RT72 re-run them as regression rather than re-flipping them. `ui12_desktop_access_toggle` (`match`) is a non-§1 UI row and flips in RE7; RE1 and RE6 do not claim it.

---

## 4 TDD protocol

**Test-first order.** Every code task authors its named failing test before the code and observes the named failure locally. The commit holds passing tests only (`RS-14`); a red test is not committed. The order is: unit test for the primitive (fake backend/injected clock) → the frozen gate test → the integration/host test. A task lands its success case and at least one refusal or failure case (`DESIGN.md` §8.2).

**Test categories and placement.** The only categories are `unit`, `functional`, `integration` and `smoke` (`rules/coding-guidelines.md`). Unit tests live in `crates/<crate>/src/<module>/tests.rs` and are declared in the parent as `#[cfg(test)] mod tests;`; non-unit tests live under `crates/cu-service/tests/<category>/main.rs` — `integration` for the `up`/`ui12`/`ui13` tests and `functional` for `ui14` (`RS-15`). No inline `mod tests { }`, no `[[test]]` for this epic, no `#[ignore]`, no `cfg` gate on a test, no `required-features` (`RS-16`).

**Fixture sourcing.** No new `fixtures/kimicu-0.7.10/` entry is required by RT69–RT74 and RT116:
- `up08` is a `fixed` row: the source plist bytes are absent (Gap 45), and the target values are fixed by `RD-2A` + `D-11`; a fabricated "source fixture" would be exactly the self-asserting evidence `PR-2` forbids.
- `up09` is a `match` row proven by the golden-host re-signed-build run, not by a source fixture.
- `ui12`, `ui13` and `ui14` are proven by the frozen UI contract and the mode/desktop-access tests; `ui14` is `fixed` by `RD-14`/`D-21`.
- RT116's Full Disk Access probe is a unit-level errno test over a temporary HOME plus the guide URL; it takes no source fixture. **Superseded 2026-12-31 (zero-FDA revision): the FDA probe and its control are removed; no FDA fixture, probe or UI control is authored.**
A host capture (grant matrix, mode matrix, restart trace) is test evidence and is linked from the PR body, never placed under `fixtures/kimicu-0.7.10/` as if it were source-observed.

**Negative/error matrix.** The suite must include, at minimum: failed registration → typed `LaunchAgentError`; second instance → lock refusal; deleted/replaced socket → `path-missing-or-replaced` rebind; invalid fd → `listen-fd-invalid`; failed rename → old file intact; version mismatch → write aborted; token `Debug`/log → no token value; permission timeout → current values, not an error; TCC denied → typed recovery, no prompt on the capture/input path; re-signed build → no inherited grant; uninstall → agent removed, recording sentinel retained; coexistence → no read, write or import of the original state.

**Coverage.** The single floor is **90% line and 90% branch**, each checked alone, with non-zero raw counts, never excluded, never lowered, never vacuous. The only permitted exclusion is `src/main.rs`; branch coverage runs on the dated nightly from `NIGHTLY` (`RS-13`; `CI-AND-RELEASE.md` §4.2). The Swift shell is not subject to the Rust floor; it remains subject to the route snapshot suite, and the ~3,000-line budget is a design goal tracked in review (not a gate).

**Fake clock and files.** Unit tests use an injected `cu-core::clock::Clock` plus a timer/sleeper seam doubled with the project's standard mocking library (`rules/coding-guidelines.md`) for the 15 s watchdog, the 0.5 s poll and the 240 s timeout; they never sleep in real time (`RS-19`). Files use a `TempDir`; the real `~/Library/Application Support/AntonCU/` and `~/Library/Application Support/KimiCU/` are never touched.

---

## 5 CI updates

**No new workflow and no new job.** RE7 adds tests to the existing lane (`CI-AND-RELEASE.md` §3.1):

| Workflow / job | Change | Required context |
|---|---|---|
| `.github/workflows/ci.yml` — `test` (`macos-15`) | Adds the TCC-independent integration tests: `up08_launch_agent_identity`, `ui12_desktop_access_toggle`, `ui13_permission_guidance`, `up::launchd_sigkill_restart`, `up::state_mode_matrix`, `up::coexistence_original_app`, `up::install_uninstall_bootstrap`, `up::single_instance_lock`; regression re-runs `uds27_watchdog_rebind_status`, `uds26_server_start_stderr` and unit `uds32_state_paths_anton_cu` (already green); functional `ui14_desktop_access_file` | Part of `Gate success` |
| `.github/workflows/ci.yml` — `tcc-integration` (`anton-tcc-arm64`) | **No job is added: the `anton-tcc-arm64` runner is not registered and no `tcc-integration` job exists (`gh api …/actions/runners` total_count 0; `ci.yml` job list) — `OPEN-7` with the exact host requirement is recorded.** Superseded 2026-12-28: the `tcc-integration` job landed via `RE12` `RT155` in PR #39 (squash `edfed53`); the self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) has been registered and online since 2026-12-27; the first green lane run on `main` is **`52227710399`** on `edfed53` (2026-12-28), with `TCC integration` success (lane steps T0–T7); `OPEN-7` resolved 2026-12-28. `up09_tcc_reidentity` runs in the default `integration` profile on `macos-15` with an ad-hoc-signed probe bundle (`codesign --sign -`, LaunchServices `open -n -W`, asserts no inherited grant and a re-sign changes the CDHash); the golden-host evidence run is recorded in `## Phase 7 evidence` | Not required; release-blocking lane (`CI-AND-RELEASE.md` §2.1, §8); resolved 2026-12-28 with run `52227710399` on `edfed53` (still release-blocking on the tagged commit) |
| `.github/workflows/release.yml` | No change from RE7. In RE9, RT87 consumes the launch-agent plist and asserts it at `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` | None (`Release success` is terminal, not required) |

**Required-context names.** The only required context is exactly `Gate success`. `tcc-integration` is not a `needs:` of the aggregator and is not a required context; a skipped TCC half is recorded as `OPEN-7`, never made a silent pass. The gate jobs run on `macos-15`; `core-linux` on `ubuntu-24.04-arm` is optional and informational (not a `needs:` of `gate`; its failure does not block). No trigger-level `paths:`/`paths-ignore:`, no new `continue-on-error: true`, no step-level `if:` on a gate step, no default-profile filter (`CI-AND-RELEASE.md` §2.1, §4.3).

**Registry gate.** `node scripts/gen-ui-registry.mjs --check` remains green; the docs gate was removed 2026-12-21, so there is no automated docs check; RE7 adds no UI test id and does not regenerate the registry.

---

## 6 Coding standards

**Standards files to read.** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` (RS-1…RS-24; RS-13 coverage, RS-14 TDD, RS-15 placement, RS-16 no skips, RS-19 clocks/files), `${HOME}/.agents/standards/CODINGSTANDARDS-SHELL.md` for any `.sh` host step (none planned), `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md` for comments and messages, and `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md` for headers. Also `${HOME}/.agents/rules/global-hard-rules.md` and `${HOME}/.agents/rules/coding-guidelines.md`.

**Toolchain.** Edition 2024; Rust stable `1.100.0`; MSRV is the value of `[workspace.package] rust-version` (edition-2024 floor 1.85; the exact value is pinned by RE1 and recorded as `OPEN: RE1` in `CI-AND-RELEASE.md` §2.2 — read it from the root `Cargo.toml`, do not choose it); coverage uses the dated `NIGHTLY` (`nightly-2026-12-01` or newer; the exact date is `OPEN: RE1` — read it from `.github/workflows/ci.yml`, never a floating `nightly`).

**Lint and unsafe bans.** Edition 2024. `cu-core` carries `#![forbid(unsafe_code)]`. `cu-macos` is the FFI crate: `unsafe` is confined to the named platform modules (`launchd`, `permissions`, and the existing FFI modules), each carrying `#[expect(unsafe_code, reason = "...")]`, one `// SAFETY:` comment per block naming the precondition, the guarantee and the consequence, `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"` and `multiple_unsafe_ops_per_block = "deny"`. Stop and ask before any new `unsafe` block (`RS-7`). No `unwrap`/`expect`/`panic`/`todo!` in library code; the lint set denies them (`CODINGSTANDARDS-RUST.md` §Error Handling and Panics). No slice indexing that can panic without a checked access.

**Error types.** Use typed error enums (`LaunchAgentError`, the permission recovery type, the state-write error) implementing `std::error::Error`; no stringly typed errors on a public boundary; map platform status codes to typed errors; a failed registration, a held lock, a version mismatch and a failed rename are all distinct typed outcomes. The wire-visible error code `desktop_access_denied` is retained verbatim (`R-73`); rebind reasons and status literals are retained verbatim (`R-18`).

**Async boundary.** There is no async runtime (`DESIGN.md` §3.4). `SMAppService`, TCC and `launchctl` calls are blocking; platform callbacks resolve a channel; a callback never runs engine code on its own thread; no thread holds the gate while waiting on a socket write or a platform callback (`DESIGN.md` §5.2).

**Dependency pins and rejected crates.** Prefer the platform binding and dependencies already pinned by RT09/RT13/RT35. If `SMAppService` or a TCC call is not covered by the existing binding, promote exactly one vetted crate for it: record its name, version, SPDX licence and source, why `std` or an existing dependency cannot do the job, and whether it has a `build.rs`, a proc macro or `unsafe`; pin it exactly in `[workspace.dependencies]`, commit `Cargo.lock`, and pass `cargo deny`/`cargo machete`. Do not add a second crate where the existing binding suffices. Rejected: Sparkle or any third-party updater; an HTTP server or telemetry crate; any TCP/loopback listener; SQLite for settings or sessions; an async runtime (tokio) in the service; launchd socket activation; a privileged helper (including any `.pkg`-delivered helper; the release `.pkg` installs `AntonCU.app` to `/Applications` with no scripts or helper); a second transport (XPC/Mach) (`DESIGN.md` §10; `RD-2`, `RD-2A`, `RD-7`, `RD-9`).

**Clocks and crypto.** Use the monotonic `cu-core::clock::Clock`; the 15 s watchdog, the 0.5 s poll and the 240 s timeout are injected in unit tests. The token is a 36-byte UUID compared in constant time (RT12's `secure_eq`), never logged, `Debug` redacted; rotation only on reinstall or explicit user action (`Q3`). No new cryptographic primitive is invented.

**TDD placement and naming.** Unit tests in `crates/<crate>/src/<module>/tests.rs`; non-unit tests in `crates/cu-service/tests/<category>/main.rs` (`integration` for `up`, `ui12` and `ui13`; `functional` for `ui14`); test names match the frozen selectors where one exists (`up08`, `up09`, `uds26`, `uds27`, `uds32`, `ui12`, `ui13`, `ui14`). Descriptive names are used only where the plan set names no test id and are recorded under `OPEN-4`.

**Security.** 0700 root; 0600 socket, token, settings and desktop-access; no `TCC.db` edit; no SIP bypass; no `sudo`; no TCC-claiming entitlement; no `get-task-allow`; no prompt at launch, on a timer or in a loop; no Mach service; no telemetry; no TCP; no original state read or write (`docs/runbooks/permissions-and-tcc.md` §7; `RD-7`). The macOS 27.3 guide path uses per-app **Choose App** scoping for the signed Anton-CU app (RD-21/RD-22); Bypass System Protections is never instructed, requested, required or relied on, and no scope-probe API or unverified deep-link URL is invented (`DESIGN.md` Q15). Grants follow the LaunchServices-launched signed bundle, never a shell child attributed to its responsible parent (RD-20).

**Copyright and attribution.** Follow `CODINGSTANDARDS-COPYRIGHT.md` for file headers. Never add AI attribution, "Generated with" text or a co-author trailer to a commit, PR title or PR body (`${HOME}/.agents/rules/global-hard-rules.md`).

**Shared defaults restated.** Strict TDD, tests first; one writer per task (`tdd-rust-writer`), PR fixes by `pr-fix-rust-writer`; coverage 90% line and 90% branch, non-zero, never excluded, lowered or vacuous; the oracle is the pinned source tree, behaviour not vibes, every row citing the pin `30185f52…` and repo commit `f798259…`, never `main`; fixtures are captured from the pin and compared with snapshots or exact asserts; the toolchain is the pinned edition, MSRV and dated nightly, stated once and used everywhere; `#![forbid(unsafe_code)]` on logic crates and no `unwrap`/`expect`/`panic` in library code; dependencies are library-first, exact pins, promoted on first use, with the rejected list repeated above; branch `topic/re7-lifecycle-install`, one PR per epic, squash-merge, delete the branch, `Gate success` required; no deferral, only `BLOCKING:`; a scope change updates the plan and the design decision list in the same PR.

---

## 7 Validation required

The shared merge gate is copied command-for-command from `CI-AND-RELEASE.md` §4.1. Run it in this order; every command must exit 0.

```sh
# 1. Format
cargo fmt --check

# 2. Lints (warnings are errors)
cargo clippy --all-targets --locked -- -D warnings

# 3. Docs (warnings are errors; deps are not ours to fix)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4. Tests, and a non-zero test count
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# 5. Coverage: >=90% line AND >=90% branch, non-zero counts, one documented exclusion
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU          # route snapshot suite (DESIGN.md §8.2)
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]   # the scan saw a non-empty source set
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10. Generated UI registry drift
node scripts/gen-ui-registry.mjs --check
```

The RE7-specific assertions follow. Every command must exit 0.

```sh
# RT69: the launch-agent plist is present, lints, and carries the fixed identity facts.
PLIST="$(find apps/AntonCU -name 'io.github.mbuckaway.anton-cu.service.plist' -print -quit)"
test -n "$PLIST"
plutil -lint "$PLIST"
! plutil -extract MachServices raw -o - "$PLIST" >/dev/null 2>&1
[ "$(/usr/libexec/PlistBuddy -c 'Print :ProgramArguments:0' "$PLIST")" = "anton-cu" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :RunAtLoad' "$PLIST")" = "true" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :ProcessType' "$PLIST")" = "Interactive" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :AssociatedBundleIdentifiers:0' "$PLIST")" = "io.github.mbuckaway.anton-cu" ]

# RT69/RT70/RT71/RT72/RT73: the frozen gate selectors.
# The PARITY "-P unit:" prefix names the unit tier; unit tests run in nextest's
# default profile because RS-15 defines only the functional/integration/scaling/ui
# profiles. Do not add a [profile.unit] just to literalise the shorthand.
cargo nextest run --locked -E 'test(uds32_state_paths_anton_cu)'
cargo nextest run --locked -P functional -E 'test(ui14_desktop_access_file)'
cargo nextest run --locked -P integration -E 'test(up08_launch_agent_identity) | test(uds27_watchdog_rebind_status) | test(uds26_server_start_stderr) | test(ui12_desktop_access_toggle) | test(ui13_permission_guidance)'
cargo nextest run --locked -P integration -E 'test(up::launchd_sigkill_restart) | test(up::state_mode_matrix) | test(up::coexistence_original_app) | test(up::install_uninstall_bootstrap) | test(up::single_instance_lock)'
```

The TCC lane is the one documented exception: `up09_tcc_reidentity` and the TCC re-prompt half run on `anton-tcc-arm64` in the `tcc-integration` job, which is release-blocking but **not** a required PR context and never a `needs:` input to `Gate success` (`CI-AND-RELEASE.md` §2.1, §4.5). Run it there:

```sh
cargo nextest run --locked -P integration -E 'test(up09_tcc_reidentity)'
```

If the lane cannot register the service or hold the grant, register a temporary signed test bundle in the integration lane; if the runner still cannot, move the evidence to the golden host and record `OPEN-7` with the host requirement in the PR body. Never `#[ignore]` the test and never mark the lane green without the run. **All commands above must exit 0 and `Gate success` must be green without the TCC lane; the TCC lane must be green or `OPEN-7` with the named host requirement.**

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | RT69, RT70, RT71, RT72, RT73, RT74, RT116 |
| `tdd-swift-writer` | RE6 shell defect fixes landed under the 2026-12-20 scope amendment (§12 Addendum — 2026-12-20, `OPEN-5`): ShellKit `OnboardingModel`/`OnboardingCard`/`Presenter`/`ComputerAppsView`/`ControlSpec` (dead `open-*` controls, FDA/screen-recording pane URLs, `absent` permission-state mapping) |
| `pr-fix-rust-writer` | PR review fixes for any of the seven tasks |

**Sequential-writer note.** One writer at a time within a compile unit — a crate, a module or the workspace project. Writers may run in parallel only across disjoint compile units. `crates/cu-macos` writes serialize (RT69 → RT71 → RT73, with RT116 after RT71 because both touch `permissions.rs`; RT69 and RT71 both touch the platform layer, RT73 consumes RT69's `LaunchAgent`). `crates/cu-service` writes serialize (RT70 → RT72 → RT73 → RT74; RT70 and RT72 both touch `server.rs`). `crates/cu-core` writes (RT72) land before the `cu-service`/`cu-macos` writers that consume them. RT73 starts after RT69; RT74 starts after RT70, RT71, RT72 and RT73. The writer is recorded in the task log/PR checklist; it is never added as a commit trailer (no AI attribution).

**Owner split for this epic.** `.rs` → `tdd-rust-writer`; the launch-agent `.plist` → authored inside RT69 by the task's named writer (`tdd-rust-writer`), because the plan assigns RT69 to that writer and no separate config task exists for it; `.sh` → `shell-code-writer` only if a host script is added (none planned); `.swift` → `tdd-swift-writer` only for the RE6 shell defect fixes landed under the 2026-12-20 scope amendment (§1 non-goals; §12 Addendum — 2026-12-20, `OPEN-5`): ShellKit `OnboardingModel`/`Presenter`/`ComputerAppsView`/`ControlSpec` required to make the RE7-owned `ui12`/`ui13` rows truthful (dead `open-*` controls, FDA/screen-recording pane URLs, `absent` permission-state mapping); no other Swift change is in RE7 (RT63 owns the shell seam; `apps/AntonCU/src/permissions.rs` does not exist); docs → the epic owner. The split is repeated in the paired prompt.

---

## 9 PR & merge

**Branch.** `topic/re7-lifecycle-install`, cut from `main`. One PR for the epic. No direct commit to `main`.

**PR body requirements.**
- A task checklist for RT69–RT74 and RT116 with the writer, the trace ID and the acceptance evidence for each, including RT71's OS-aware guide routing and the `Q15` golden-host pane verification or Privacy and Security root fallback.
- Every parity row this epic leaves green with its status and test: `uds26` (`fixed`, `D-03`, already landed), `uds27` (`match`, already landed in RE5 RT57), `uds32` (`fixed`, `D-06`, already landed), `ui12` (`match`, flips in RE7), `ui13` (`match`), `ui14` (`fixed`, `D-21`), `up08` (`fixed`, `D-11`), `up09` (`match`).
- The `## Phase 7 evidence` section: a link for each of the four RT74 tests and each host run (`macos-15`, `anton-tcc-arm64`), plus the local targeted runs.
- The `OPEN-*` decisions taken, with the option chosen and the evidence; any changed contract (`PARITY.md` `target_impl` cell under `OPEN-2`) updated in the same PR.
- The coverage summary (`target/coverage-summary.json`) and the `Gate success` run link.
- The `tcc-integration` run link, or `OPEN-7` with the host requirement.
- No AI attribution, no "Generated with" line, no co-author trailer.

**Green-check and merge policy.** `Gate success` is the only required check and must be green on the PR head with the branch up to date with `main` (`CI-AND-RELEASE.md` §4.5). `tcc-integration` must be green or `OPEN-7`; it is release-blocking, not a required PR context. Squash-merge; delete the branch after merge. No `#[ignore]`, no filtered test, no skipped heavy job, no new `continue-on-error: true` on a gate job (`core-linux` is optional and non-blocking), no trigger-level `paths:` (`CI-AND-RELEASE.md` §4.3). A version bump is its own PR, never part of this one (`CI-AND-RELEASE.md` §4.4). A change to `.github/workflows/`, `deny.toml`, the coverage floor or the exclusion regex needs an RD recorded in `ARCHITECTURE.md` and a reviewer note in the PR.

**Reviewers.** `tech-lead-platform` (lifecycle, TCC, modes) and `tech-lead-release` (install, signing hand-off, coexistence); security review for the lock, token and peer-adjacent state.

---

## 10 Deployment steps

**What deploys.** Nothing is pushed to a machine by this epic. A release is not a deploy; users install and update explicitly (`PROJECTPLAN.md` §5.5; `DESIGN.md` §9.3). RE7 lands repository artifacts only:

| Artifact | Order |
|---|---|
| Rust code and the launch-agent plist source | This PR; the plist satisfies the bundle destination fixed by `CI-AND-RELEASE.md` §5.2 |
| Tests and the `tcc-integration` selection | This PR; wired into the existing `ci.yml` jobs, no new workflow |
| `AntonCU.app` assembly, signing, notarization, `SHA256SUMS`/minisign, release guard | RE9 (`RT87`–`RT96`), after Phase 7 Exit; RT87 consumes the plist |
| First-launch registration and state bootstrap | On the user's machine when the signed app first runs (`ARCHITECTURE.md` §8.2) |
| Uninstall | `LaunchAgent::unregister` removes the agent; recordings remain unless the user chooses discard; the UI trigger is `OPEN-3` |
| Coexistence | The original KimiCU remains untouched; distinct bundle/label/socket/token/state/recordings root; no state migration (`ARCHITECTURE.md` §8.4) |

**Ordering against the repo artifacts.** The code, plist and tests merge first; Phase 7 Exit passes; only then does RE9 assemble and sign the bundle. No state migration runs, no original file is read, and no post-install script or privileged helper exists.

---

## 11 Exit criteria

The Phase 7 Exit (`PROJECTPLAN.md` §3 Phase 7) restated as checkable conditions:

- [x] The launch-agent integration test proves `Label`, `ProgramArguments = [anton-cu, service]`, `RunAtLoad = true`, `ProcessType = Interactive`, `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]`, **no** `MachServices`, and restart after an abnormal exit (`SIGKILL` → relaunch).
- [x] Mode assertions prove the state root 0700; socket, token, settings and desktop-access 0600; the lock file enforces a single instance.
- [x] The TCC re-prompt test proves a re-signed build launched as a signed bundle via LaunchServices receives no inherited Accessibility or Screen Recording grant; the onboarding path handles the re-prompt; `RT71` verifies `Q15` on the golden host with the Privacy and Security root fallback and no invented URL or scope-probe API, and its OS-aware guide routes below macOS 27.3 to the legacy Accessibility pane and on macOS 27.3 and later to `+` → **Choose App** under System and App Protection Override, never instructing, requesting or requiring Bypass System Protections.
- [x] The install/uninstall test proves drag install, first-launch bootstrap, uninstall removes the agent, and recordings are untouched unless the user chooses discard.
- [x] The coexistence test proves distinct bundle, launch label, socket, token, state directory and recordings root; no original recording is imported; no namespace is shared.
- [x] The desktop-access file uses the `RD-14`/`D-21` versioned envelope; RT72/RT73 and `ui12` prove the 0600 mode and the enabled/disabled semantics.
- [x] RT69–RT74 and RT116 are accepted; every task's named test is in its gate lane; no test is `#[ignore]`d, filtered or excluded from its lane (the TCC half runs in `tcc-integration`).
- [x] Every parity row this epic leaves green reads `match` or `fixed` and cites its fixture/test: `uds26`, `uds27`, `uds32`, `ui12`, `ui13`, `ui14`, `up08`, `up09`; `uds26`/`uds32` already landed and are green (RE7 RT70/RT72 re-run them as regression), and `ui12` (a non-§1 UI row) flips in RE7; RE1 and RE6 do not claim it.
- [x] Coverage is 90% line and 90% branch with non-zero counts; the only exclusion is `src/main.rs`.
- [x] `Gate success` is green; the aggregator does not depend on `tcc-integration`.
- [x] `tcc-integration` is green or `OPEN-7` with the named host requirement; it is release-blocking and not a `Gate success` input. (Resolved 2026-12-28: `OPEN-7` closed — first green `main` lane run **`52227710399`** on `edfed53`, 2026-12-28; the lane remains release-blocking and not a `Gate success` input.)
- [x] No unresolved `BLOCKING:` remains; no `todo!()`, `TBD` or "later" exists in the changed code or docs.

**Status at 2026-12-11.** Not started. Phase 7 Entry is not yet true: there is no Developer ID-signed `AntonCU.app` build (per RD-20 the G2 identity exists at `~/traillens-signing`, while the CI signing secrets/identity variable and notarization credentials are absent; `CI-AND-RELEASE.md` §2.3; `docs/spikes/00-README.md`), and the Phase 0 `RT01`–`RT08` evidence records and fixture manifest are absent (`PROJECTPLAN.md` §7.4). RT69–RT74 and RT116 remain obligations; no acceptance is claimed.

**Status (2026-12-20): DONE — merged to `main` via PR #27 (squash `3cb17a8`; branch `topic/re7-lifecycle-install` deleted).** All seven tasks (`RT69`–`RT74`, `RT116`) landed plus the RE6 shell defect fixes. Verification at merge: 3,733 Rust tests, coverage 92.83% lines / 91.48% branches, 45 fixtures; Swift 7 app / 181 ShellKit tests; CI run on `371547f` green including `Gate success`. `OPEN-7` remains: the `anton-tcc-arm64` `tcc-integration` lane is planned/not present (real-permission tests are release-blocking per `CI-AND-RELEASE.md` §8, not a merge blocker); `up09_tcc_reidentity` runs in the default profile as a grant-free probe. **Superseded 2026-12-28:** `OPEN-7` is resolved — the self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) has been registered and online since 2026-12-27, the `tcc-integration` lane landed via `RE12` `RT155` in PR #39 (squash `edfed53`), and the first green `main` lane run is **`52227710399`** on `edfed53` (2026-12-28).

---

## 12 Open questions & risks

### Open questions

- **`OPEN-1` — Where does the launch-agent plist live in the repo before RT87 bundles it?** — options: `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (fallback) or a `packaging/launchd/` path — evidence: the bundled destination is fixed by `CI-AND-RELEASE.md` §5.2, but no in-repo source path appears in the plan set; `source-inventory.md:441` names only the source bundle path — owner: RT69 / `tech-lead-platform` — fallback: the `apps/AntonCU/Resources/LaunchAgents/` path; record the choice in the PR body and make `scripts/release-macos.sh` copy from it when RT87 lands.
- **`OPEN-2` — Which target module paths are canonical for `up08` and `up09`?** — options: `crates/cu-macos/src/launchd.rs` and `crates/cu-macos/src/permissions.rs` (`DESIGN.md` §3.2; fallback) or the `PARITY.md` cells `cu-macos/src/launch_agent.rs` and `cu-macos/src/tcc.rs` — evidence: the two documents disagree; `DESIGN.md` owns implementation detail (`ARCHITECTURE.md` precedence) and `PARITY.md` owns the row — owner: the epic / the task that flips the row — fallback: implement the `DESIGN.md` paths and reconcile the `target_impl` cells in the same PR; do not create duplicate modules.
- **`OPEN-3` — What triggers uninstall in the target?** — options: a library operation invoked by the test (fallback), a future settings/About control, or a CLI verb (not permitted: `R-10` freezes `service`, `mcp`, `update` only) — evidence: RT73 and `R-108` require uninstall; no uninstall op exists among the frozen 16 (11 + 5) admin ops at the 2026-12-31 zero-FDA revision (was 17 before `mcp.safari.enable` was removed; `DESIGN.md` §6.4) and no uninstall test id exists in `mockups/src/screens/registry.ts` — owner: `tech-lead-platform` with `tech-lead-ui` — fallback: implement `LaunchAgent::unregister` and prove it by direct invocation; do not invent a UI control or a new admin op; record the missing trigger as a design input for a subsequent decision.
- **`OPEN-4` — What names do the tests without a frozen selector use?** — options: descriptive `up::` test names with no new `upNN` id (fallback) or fold each into an existing frozen selector — evidence: `PARITY.md` matrix 10 names `up08` and `up09` only; RT73 and RT74 require install/uninstall, launchd-restart, mode-matrix and coexistence tests without ids — owner: RT73 / RT74 — fallback: `up::install_uninstall_bootstrap`, `up::launchd_sigkill_restart`, `up::state_mode_matrix`, `up::coexistence_original_app`, `up::single_instance_lock`; no `upNN` id is minted and no existing id is renumbered.
- **`OPEN-5` — Who owns the Swift seam that `ui13` exercises?** — options: it is RT63's ShellKit seam and RT71 only drives it (fallback), or RT71 adds a Swift change — evidence: `docs/PARITY.md:525` names `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Onboarding/OnboardingCard.swift`; the real seam is ShellKit (`OnboardingCard`/`ControlSpec`/`Presenter`) and `apps/AntonCU/src/permissions.rs` does not exist; `PROJECTPLAN.md` RT63 owns the onboarding route and its OS-aware guide variant rendering (RD-21/RD-22) and RT71's writer is `tdd-rust-writer` — owner: `tech-lead-ui` with `tech-lead-platform` — fallback: RT71 reuses the RT63 ShellKit seam (resolved 2026-12-20: RE7 fixes the RE6 shell defects under `tdd-swift-writer`, §12 Addendum — 2026-12-20) and does not write Swift under RT71's writer tag.
- **`OPEN-6` — How is Input Monitoring represented when its probe site and raw string are unrecovered?** — options: advisory-only, with no probe and no invented raw value (fallback), or a probe only if a source fact is subsequently recovered — evidence: `source-inventory.md:463` (raw string and probe site not recovered); Gap 46; `ANTON-CU-DESIGN-AND-FLOW.md` §4.5 (advisory) — owner: RT71 / `tech-lead-platform` — fallback: advisory-only; record the gap in the PR body; do not invent a string or a TCC API call.
- **`OPEN-7` — Which lifecycle assertions require the golden/TCC host rather than the GitHub-hosted runner?** — options: run the logout/login survival on the RD-20-adopted golden host (macOS 27.3, build 26C60, arm64) and the TCC re-prompt in `tcc-integration` on `anton-tcc-arm64` with the LaunchServices-launched signed bundle, recording host evidence (fallback), or mark them `#[ignore]`/filter them out (forbidden) — evidence: `CI-AND-RELEASE.md` §2.1 (no GitHub-hosted runner can hold a TCC grant; no `#[ignore]`); `RD-20`; `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md` (grants follow the LaunchServices-launched signed bundle, not a shell child attributed to its responsible parent); RT69 acceptance 3 and RT71 acceptance 2 — owner: RT74 / `tech-lead-release` — fallback: green run on the named host; if the host is offline, record `OPEN-7` with the exact host requirement in the PR body and keep the branch green at the last completed task. **RT156 note (2026-12-27, supersedes the unverified-host half):** the golden-host real-TCC re-identity proof now lands as `scripts/tcc-reidentity-conformance.sh` with `crates/cu-macos/examples/tcc_reidentity_probe.rs` and the pure verdict `cu_macos::permissions::reidentity::classify` (unit tests `permissions::reidentity::tests::test_reidentity_*`); the host run exited 0 with granted harness `{accessibility:true,screen_recording:true}`, ad-hoc re-signed copy `{false,false}`, changed CDHash and `verdict: PASS` (recorded in `docs/runbooks/permissions-and-tcc.md` §1c). The dated 2026-12-20 statements above stay as history; the remaining `OPEN-7` obligation is the `anton-tcc-arm64` runner and `tcc-integration` job (`RT155`/`RT163`). **Resolved 2026-12-28:** the self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) has been registered and online since 2026-12-27; the `tcc-integration` job landed via `RT155` (PR #39, squash `edfed53`); the first green lane run on `main` is **`52227710399`** on `edfed53` (2026-12-28), with `lint`/`test`/`swift`/`ui-registry`/`Gate success`/`TCC integration` all success (lane steps T0–T7); the pre-merge validation `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green including the lane; `RT163` is DONE — merged with PR #41 (branch `topic/re12-rt163-closeout`); `OPEN-7` is closed.
- **`DESIGN.md` Q15 — What is the macOS 27.3 System and App Protection Override deep link, and does a public probe expose grant scope?** — options: verify the pane deep link on the RD-20 golden host in RT71 and record the observed URL, or fall back to the Privacy and Security root when no deep link exists (fallback); invent no URL and no scope-probe API — evidence: `docs/DESIGN.md` Q15; `docs/runbooks/permissions-and-tcc.md` §1a (only the legacy Accessibility pane URL is proven; the public trust probe does not report whether a grant came from Choose App or the broad override) — owner: RT71 / `tech-lead-platform` — fallback: record the observed deep link or the Privacy and Security root fallback in the PR body and record scope visibility as a limitation if no API exists; never instruct, request or require Bypass System Protections (RD-22).

### Blocking

- **RESOLVED 2026-12-20 — Phase 7 Entry:** a Developer ID Application-signed, notarized, stapled `dist/AntonCU.app` exists (`codesign -dvvv` → `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, hardened runtime, stapled); the six CI secrets and both identity variables are provisioned (`gh secret list` / `gh variable list`, names only); the signed harness `ca.buckaway.anton-cu.harness` is at `~/Applications/Anton-CU Harness.app` and was re-added to the System & App Protection override. The plan-stage `0 valid identities` record is historical.
- **RESOLVED 2026-12-20 — Phase 0 fixture gate:** `docs/spikes/` holds `01`–`07`, `10`–`18`; `fixtures/kimicu-0.7.10/manifest.json` is committed; `bash scripts/fixtures-verify.sh` → `OK (45 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)`.

### Addendum — 2026-12-20 (RE7 status and resolutions)

- **Status:** DONE — merged to `main` via PR #27 (squash `3cb17a8`; branch `topic/re7-lifecycle-install` deleted). Verification at merge: 3,733 Rust tests, coverage 92.83% lines (23602/25426) / 91.48% branches (3233/3534), 45 fixtures; Swift 7 app / 181 ShellKit tests; CI run on `371547f` green including `Gate success`. `docs/epic-task-sheets/00-README.md` carries `DONE`.
- **OPEN-1** resolved: the plist is `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (already present; RT69 verifies, no duplicate).
- **OPEN-2** resolved: `crates/cu-macos/src/launchd.rs` and `crates/cu-macos/src/permissions.rs` are the canonical modules; `PARITY.md` `up08`/`up09` `target_impl` cells reconciled.
- **OPEN-3** resolved: `bootstrap::uninstall` (library op) proven by direct invocation in `up::install_uninstall_bootstrap`; no UI control and no new admin op.
- **OPEN-4** resolved: descriptive tests `up::install_uninstall_bootstrap`, `up::launchd_sigkill_restart`, `up::state_mode_matrix`, `up::coexistence_original_app`, `up::single_instance_lock`; no new `upNN` id minted.
- **OPEN-5** resolved (scope amendment): the shell seam is ShellKit (`OnboardingModel`/`OnboardingCard`/`Presenter`/`ComputerAppsView`/`ControlSpec`); RE7 fixes the RE6 shell defects (dead `open-*` controls, FDA/screen-recording panes, `absent` permission-state mapping) under `tdd-swift-writer`.
- **OPEN-6** resolved: Input Monitoring is advisory-only (`input_monitoring: "not_required"`); no probe/raw string invented.
- **OPEN-7 recorded (not resolved):** no `anton-tcc-arm64` runner and no `tcc-integration` job in `ci.yml`; the exact host requirement is in §5; `up09_tcc_reidentity` runs in the default integration profile as a grant-free probe (ad-hoc-signed bundle, LaunchServices); the lane stays release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate. *(Partially superseded 2026-12-27 by RT156: the golden-host real-TCC re-identity proof PASSed — see the `OPEN-7` bullet above and `docs/runbooks/permissions-and-tcc.md` §1c; the lane runner/job remains `OPEN-7`.)* **Superseded 2026-12-28 — `OPEN-7` resolved/closed:** the runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) has been registered and online since 2026-12-27; the `tcc-integration` lane landed via `RE12` `RT155` in PR #39 (squash `edfed53`); the first green `main` lane run is **`52227710399`** on `edfed53` (2026-12-28); `RT163` is DONE — merged with PR #41 (branch `topic/re12-rt163-closeout`). The lane remains release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate.
- **`DESIGN.md` Q15** resolved (verified on the golden host, macOS 27.4 26D5036g): no verified override-pane deep link exists in the system preference extension; `pane` stays `privacy_and_security_root`; scope visibility remains a limitation; no URL or scope-probe API invented; never Bypass wording.
- **RT69 plist:** adds `KeepAlive = {SuccessfulExit: false}` (restart after an abnormal exit, R-101) in addition to the six frozen facts; `up::launchd_sigkill_restart` proved a `RunAtLoad`-only job is not relaunched after `SIGKILL`.
- **RT70 startup order:** actual order is state root 0700 → lock (0600) → token/approval → bind → chmod 0600 → start line (the lock file lives inside the root); shutdown is driven by a SIGTERM/SIGINT `AtomicBool` (`cu-macos::signals`), cancels pending via `Connection::close_with_clock(session.pending_mut(), clock)`, calls the single `LifecycleHook.on_shutdown`, removes the socket and releases the lock. RT70 acceptance 4 (recording finalise) is proven at the hook boundary; the real recording pipeline is RE8.
- **RT72 state shape (historical; superseded 2026-12-31 zero-FDA revision):** the permissions object previously carried a `full_disk_access` field; it is now `{state, accessibility, screen_recording, input_monitoring:"not_required"}` (no `full_disk_access`) per UI-DATA-MAP; `status.get.desktop_access` is `{"state":"available","enabled":<bool>}` (absent → default true) or `{"state":"unknown"}` only for an unreadable file; `desktop_access.set` writes the RD-14/D-21 versioned envelope atomically and a disabled toggle refuses desktop-driving tools with `desktop_access_denied` before the handler. Token handling is already-landed RT12/RE5 (re-run as `uds10` regression; RT72 token wording reconciled).
- **RT71/RT116 shapes (historical; superseded 2026-12-31 zero-FDA revision):** the current `permissions.ensure` takes `{needs_ax, needs_screen, timeout_ms?}` and returns `{ok, accessibility, screen_recording, input_monitoring:"not_required"}` — no `needs_fda`, no `full_disk_access`, no `webdriver_plist_denied` recovery. The earlier shape (`full_disk_access?` FDA `granted`/`denied`/`absent`, `recovery: {error_code:"webdriver_plist_denied", tcc_service:"SystemPolicyAllFiles", pane:FULL_DISK_ACCESS_PANE}`, `full_disk_access_probe`) is removed.
- **Phase 5 review fixes (Rust + Swift):** `uds::conn::read_available` drains a buffered frame before polling the socket and reuses a scratch buffer; `access::WriteLock` records the owner pid and reclaims a dead-pid stale lock once; `create_temp` retries nonces; `read_json_versioned` parses once through the `Versioned` trait; `signals::install_shutdown_handlers` returns `Result<ShutdownSignal, SignalError>` and restores the previous dispositions on drop (`ServerError::Signals`); `PermissionRuntime` checks a stop seam (`signals::shutdown_requested`) in the waiter and caches the OS version; the seam-only `status.get.permissions` fallback previously reported `full_disk_access: "unknown"` (removed with the `full_disk_access` field, 2026-12-31); `up::launchd_sigkill_restart` uses a per-run label (`…test.<pid>`); Swift shares `GuideReply.parse`, counts any non-`granted` required permission as missing, separates `ComputerAppsModel.openError` from `statusError`, and falls back to the Privacy & Security root when the guide fails.

### Risks

| Risk | Mitigation |
|---|---|
| `PR-5` — signing, notarization or TCC grants fail on CI or the golden host | Pinned runners, named secrets, the release runbook, the local gate and the RD-20 adopted golden host (macOS 27.3 (26C60) arm64 with recorded accepted deviations; fixed display scaling and synthetic-app provisioning remain RT06 host-prep); the TCC lane is separate and release-blocking; the entry blocker is reported before task 1 |
| `PR-14` — golden-host drift makes TCC/mode evidence unstable | One RD-20 golden host (macOS 27.3 (26C60) arm64; accepted deviations are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling (unrecorded) and synthetic-app provisioning (not provisioned) were not accepted and remain host-preparation/RT06 items), hashed evidence and re-capture on OS change; tests assert structure and modes, not pixels |
| `PR-8` — a client expects the removed XPC/Mach surface | `up08` asserts no `MachServices`; `D-04` and `RD-2` are cited in the PR; no XPC selector or Mach service is added |
| `PR-12` — a permissive peer/socket posture | The socket/token modes are asserted; the launch agent uses no privileged helper; the peer gate remains RT51's, and RE7 does not weaken it |
| `anton-tcc-arm64` is offline or its grants are stale | The TCC half is not a required PR context; it is release-blocking; record `OPEN-7` with the host requirement and keep the branch green; never `#[ignore]` (as of 2026-12-28 the runner `markmacmini-2` has been online since 2026-12-27 and the first green `main` lane run is **`52227710399`** on `edfed53`; `OPEN-7` is closed) |
| `SMAppService` registration cannot run on a GitHub-hosted runner | Register a temporary signed test bundle in the integration lane; if the runner cannot, move the registration evidence to the golden host and record `OPEN-7`; the plist identity test still runs everywhere |
| A stale lock file survives `SIGKILL` and blocks restart | The lock records the owner pid and is reclaimed once when that pid is dead (live or malformed locks still return `LockHeld`); `up::launchd_sigkill_restart` proves the restart; the lock file is 0600 and never trusted as a liveness signal |
| Token rotation breaks an existing client | Rotate only on reinstall or explicit user action (`Q3`); never on restart; the token is never logged; `uds10_token_compare` and the provenance row stay green |
| The coexistence test touches the real original state | Every test uses a temporary HOME; the real `~/Library/Application Support/KimiCU/` is never read or written; a sentinel is created only under the temporary HOME |
| The launch-agent plist path drifts between RT69 and RT87 | `OPEN-1` records the in-repo path and the PR body records the choice; `CI-AND-RELEASE.md` §5.2 fixes the bundled destination; RT87's `--assemble-only` assert is the cross-check |
| The uninstall trigger is absent from the UI | `OPEN-3` records it; the library operation is proven by the integration test; no UI control or admin op is invented |
