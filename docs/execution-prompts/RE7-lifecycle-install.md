> Paste everything below the rule into the executing agent.

---

# RE7 — Lifecycle and install: execution prompt

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where the 2026-12-31 note below or any row in this prompt says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side and is ignored by the shell, and screens 08/09 render no Proposal block while their `origin: proposal` provenance stays. Route geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07 320×278 preview, 08 560×639, 09 560×676 — **only three routes overflow (01, 04, 05)**; 02/08/09 match the approved mockup panel heights, so the earlier 08 560×714 / 09 560×695 figures are superseded. Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked 16 pt left or right of the System Settings window inside that screen's `visibleFrame` and clamped, never below, centred in the main screen's visible frame when Settings is absent; probe-first (`beginPermissionGuide` short-circuits when both permissions are already granted) with the next pane opening on a user-started Accessibility → Screen Recording transition; macOS 27.4 panes are **System & App Protection Override** and **Screen & System Audio Recording** with the 27.3+ `+` → **Choose App** copy (drag copy stays below 27.3); the four UI review findings the 2026-12-31 note left open (guide docking side, duplicate dialogs, Accessibility copy, 27.4 pane naming) are **closed**; Full Disk Access stays removed (no probe, no `needs_fda`, no `full_disk_access` — `RT116` stays superseded/closed). UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; no `KIMI_CU_*` environment variables remain. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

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
> Terminal (Anton-CU never opens Terminal, never runs `--enable`, no `sudo`/credentials). Screens
> 02/03/09 have no FDA row/control/note. Registry **9 screens, 137 controls** (01=35, 02=9, 03=17,
> 04=22, 05=16, 06=7, 07=8, 08=11, 09=12), **319 copy keys**. `RD-16` and
> `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121` amended in place; `PR-16`/`RT161`
> superseded/closed; `RT162` remains the one open owner-run Safari Settings checkbox verification;
> earlier UI review findings (guide docking side, duplicate dialogs, Accessibility copy, 27.4
> Settings pane naming) remain open. Verification: workspace tests pass; ShellKit 359 tests / 57
> suites; app 35 tests; SwiftLint and SwiftFormat clean; `gen-ui-registry --check` 137 controls +
> copy keys OK; `measure-mockups --check` 22 measurements match. **RT116's Full Disk Access
> probe/guide and the `needs_fda`/`full_disk_access`/`webdriver_plist_denied`/`PR-16` wording below
> are superseded/closed — do NOT implement them.** See `docs/REVIEW-FINDINGS.md` 2026-12-31
> (zero-FDA round).

**Epic:** `RE7` — Lifecycle and install. **Phase:** 7. **Milestone:** `M7`. **Size:** M.

**Role.** You are the executing engineer for RE7. You own the per-user launch agent, the service lifecycle (startup, shutdown, 15 s watchdog, rebind), the TCC runtime, mode-correct state, install/uninstall and the lifecycle gate suite. You do not own packaging, signing, notarization or the updater (RE9), the Swift shell routes (RE6) or the recording pipeline (RE8).

**Why it matters.** A desktop-control service that dies at logout, leaks a stale socket, runs two instances, or silently inherits a TCC grant is not installable. This epic is the difference between "it runs in a debug session" and "a user can launch it, restart it, reinstall it and run it beside the original without sharing a byte of state."

**1:1 pairing.** This prompt is paired with `docs/epic-task-sheets/RE7-lifecycle-install.md`. The sheet is the contract; this prompt is the runbook. The epic is the same, the seven tasks are the same (`RT69`–`RT74`, `RT116`), the trace IDs are the same (`RFR-1`, `RFR-3`, `RFR-11`, `RFR-12`) and the gate commands are the same. If the two ever differ, stop and report the difference as a defect; do not silently pick one.

**Writer and coverage mandates (restated, not referenced).** Strict TDD, tests first; one writer per task, `tdd-rust-writer`, and PR fixes by `pr-fix-rust-writer`. Coverage is 90% line **and** 90% branch for Rust, each checked alone, with non-zero raw counts, never excluded beyond `src/main.rs`, never lowered, never vacuous. The oracle is the pinned KimiCU 0.7.10 binary plus the committed artifacts, never `main`; port behaviour, not vibes. Fixtures are captured from the pin and compared with snapshots or exact asserts. The runtime is macOS 14+ arm64, local-only, no async runtime, no TCP, no telemetry.

---

## Read first (in order)

Read these before writing code or plan steps. Paths are repository-relative unless marked `${HOME}`.

1. **Repo instructions.** `AGENTS.md` if one exists — it does not exist at this pin (verified 2026-12-11); do not create one. The binding rules are `${HOME}/.agents/rules/global-hard-rules.md` (no hallucination, never defer work, no AI attribution) and `${HOME}/.agents/rules/coding-guidelines.md` (TDD, the four test categories, the 90% gate, the mocking rule, Rust rules).
2. **The task sheet.** `docs/epic-task-sheets/RE7-lifecycle-install.md` — the metadata table, the seven task blocks, the acceptance criteria, the OPEN/BLOCKING list and the exit criteria. This prompt repeats the operational form; the sheet wins on scope.
3. **`docs/PROJECTPLAN.md`** — §2.1 (RE7 register row), §2.2 (deliverables and depends-on), §3 Phase 7 (Entry, Prove, Exit), §4 RE7 (`RT69`–`RT74`, `RT116`), §5.1–§5.4 (testing, merge gate, security, migration/coexistence), §6 (`PR-5`, `PR-8`, `PR-12`, `PR-14`; `PR-16` closed as superseded 2026-12-31), §7.1 (`M7`), §7.2 (critical path), §7.3 (`B-1`, `B-5`, `B-7`, `B-8`; `OPEN` items), §7.4 (plan status).
4. **`docs/ARCHITECTURE.md`** — §1.1 (`RD-1`, `RD-2`, `RD-2A`, `RD-7`, `RD-9`, `RD-11`, `RD-14`, `RD-16`, `RD-20`, `RD-21`, `RD-22`), §3 (containers and the service-owned bind), §4.1 (crate graph and modules), §4.4 (Permissions and Security/installation traits), §5.3 (on-disk state, modes), §5.4 (retention/lifecycle), §7.3 (deny floor), §7.5 (operator gate), §7.6 (secrets), §8.2 (install and registration), §8.4 (coexistence), §9.4 (budgets).
5. **`docs/DESIGN.md`** — §2.3 (disposition: permissions, desktop access, launch agent), §3.2 (target layout: `crates/cu-macos/src/launchd.rs`, `permissions.rs`, `paths.rs`; `crates/cu-service/src/main.rs`, `server.rs`, `watchdog.rs`; `crates/cu-core/src/paths.rs`), §3.4 (no async runtime; channel boundary), §5.2 (invariants: one socket, one lock, one recording session), §5.4 (shutdown/startup interruption), §6.4 (the frozen admin ops and the additive `permissions.guide` result variant), §6.5 (settings and desktop-access shapes), §6.6 (versioning, exclusive lock, temp-and-rename), §7.1 (error classes and recovery), §8.1–§8.3 (test tiers, coverage, golden host), §9.1–§9.3 (no migration, cutover, rollback), §10 (rejected alternatives), §11 (`Q3`, `Q4`, `Q6`, `Q14`, `Q15`).
6. **`docs/PARITY.md`** — the oracle pin (binary SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, repo commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`), the RFR register (`RFR-1`, `RFR-3`, `RFR-11`, `RFR-12`), matrix 1 rows `uds26_server_start_stderr` (`fixed`, `D-03`), `uds27_watchdog_rebind_status` (`match`), `uds32_state_paths_anton_cu` (`fixed`, `D-06`); matrix 9 rows `ui12_desktop_access_toggle` (`match`), `ui13_permission_guidance` (`match`), `ui14_desktop_access_file` (`fixed`, `D-21`); matrix 10 rows `up08_launch_agent_identity` (`fixed`, `D-11`), `up09_tcc_reidentity` (`match`); divergences `D-03`, `D-04`, `D-06`, `D-11`, `D-21`; `§Unverified` register entries `U-46` (active), `U-48` (active), `U-49` (retired under `RD-14`); blocking `B-1`, `B-5`, `B-7`, `B-8` (none is RE7's, but do not cite a blocking item as resolved without its RD).
7. **`docs/CI-AND-RELEASE.md`** — §2.1 (runner labels: `macos-15` for `lint`, `test`, `swift`, `ui-registry` and `gate`; the optional, non-blocking `core-linux` on `ubuntu-24.04-arm`; the `anton-tcc-arm64` TCC lane), §2.2 (toolchain and tool pins), §2.3 (the six signing secrets and both identity variables; the combined `.p12` carries both Developer ID certificates), §3.1 (`.github/workflows/ci.yml`, the `Gate success` aggregator), §4.1 (the ordered merge gate), §4.2 (coverage discipline), §4.3 (what makes a green check trustworthy), §4.4 (what a PR must carry), §4.5 (branch protection: exactly `Gate success`), §5.2 (the bundle layout and the launch-agent plist destination), §8 (release checklist), §9 (local gate).
8. **The source fact base for this epic.** `docs/source-inventory.md` §Lifecycle, permissions & UI (lines 430–475: process model, state layout, permissions, desktop access). `docs/KIMICU-HOW-IT-WORKS.md` §1–§3 (lines 15–59: one binary, launch agent, `SMAppService`, state paths), §13 (lines 465–478: update/install, unregister), §15 (lines 490–496: TCC and code identity). `docs/ANTON-CU-DESIGN-AND-FLOW.md` §3 (lines 171–213: identifiers, launch agent, state/lifecycle), §4.5 (lines 314–337: permissions and desktop access), §11 (lines 543–561: updating). `docs/REA-FINDINGS.md:17-19` (the source's Developer ID identity, hardened runtime and empty entitlements). `artifacts/key-functions.txt:62` (the desktop-access gate), `artifacts/key-functions.txt:1094-1096` (the desktop-access file). `artifacts/kimicu-uds-protocol.json:185-202` (the pinned runtime/version probe).
9. **Source-oracle files and source-oracle tests.** The source oracle is the pinned binary `/Applications/KimiCU.app/Contents/MacOS/kimi-cu` (SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`) plus the committed artifacts and the documents above. **There are no source-oracle tests.** The source has no test suite, no golden transcript and no `REQUIREMENTS.md` (Gap 2; `PARITY.md` F-7). Do not look for one and do not invent one; a self-asserting round-trip is not evidence.
10. **Phase 0 and runbooks.** `docs/spikes/00-README.md` (host facts; the seven capability spikes; the RT01–RT08 evidence probes are still pending), `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md` (the RD-20 adopted macOS 27.3 build 26C60 arm64 golden host, the signed harness launched via LaunchServices, the legacy Accessibility pane split), `docs/spikes/07-signing-notarization.md` (the throwaway self-signed identity mechanism and the first-signed-release `BLOCKING`), `docs/runbooks/permissions-and-tcc.md` §1a and §4 G-11 (the TCC boundary, macOS 27.3 System and App Protection Override with `+` → **Choose App** per-app scoping, never Bypass System Protections, responsible-process attribution, the 0.5 s/240 s flow, the launch agent, the banned operations), `docs/runbooks/release-signing.md` §1–§2 (secrets, never echoed), `docs/runbooks/local-development.md` (the local gate).
11. **Standards.** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` (RS-1…RS-24; RS-13 coverage, RS-14 TDD, RS-15 placement, RS-16 no skips, RS-19 clocks/files), `${HOME}/.agents/standards/CODINGSTANDARDS-SHELL.md` for any `.sh` host step (none planned), `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md` for comments and messages, `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md` for headers.
12. **The frozen UI and wire contracts.** `mockups/src/screens/registry.ts` (the nine routes and test ids; there is no uninstall id), `docs/ui-control-registry.json` (the generated registry; do not hand-edit), `docs/UI-CONTRACT.md` (route identity), `docs/PARITY.md` §Divergences for the exact target contracts (`D-11`, `D-21`).

### UI contract (read first)

The relevance-scoped UI slice for RE7. The service owns none of this UI; these five documents are the contract the shell and the install path must not contradict, and each is cited again at the task that touches it.

- `docs/ui/UI-DATA-MAP.md` — service-message → control map; the one-launch-agent, socket and token row; the additive `permissions.guide` result variant (pane and copy variant) the shell renders; shell-owned state (`onboarding.completed`, per-route height, HUD and preview frames) and the never-write-the-service-state-directory rule.
- `docs/ui/UI-BEHAVIOUR.md` — panel and status-item behaviour, §3.3 and §10 OS-aware guide routing (legacy Accessibility pane below macOS 27.3; `+` → **Choose App** on macOS 27.3 and later) and the toggle opening the service-returned pane, no service-initiated open (the protocol has no push channel), the rendered permission waiter, and the destructive-action rules.
- `docs/ui/UI-COPY-DECK.md` — the frozen permission-state and error sentences, including `desktop_access_denied` (`webdriver_plist_denied` was removed by the 2026-12-31 zero-FDA revision); the OS-variant onboarding copy (never Bypass System Protections wording).
- `docs/ui/UI-GEOMETRY.md` — frozen per-route heights and floating-surface frames; shell constants the service never writes.
- `docs/ui/UI-GAP-REGISTER.md` — `G-13` (the onboarding card auto-opens once per install, gated by `onboarding.completed`), `G-05` (the onboarding permission rows; the former Full Disk Access row is removed by the 2026-12-31 zero-FDA revision), and §4's macOS 27.3 permission-flow follow-up closed by RD-21/RD-22 (120 controls at that revision; 137 at the 2026-12-31 zero-FDA revision).

RE11 maintains this UI-reference set by review: the RE7 sheet and this prompt cite exactly this set; there is no automated docs gate (removed 2026-12-21). Do not add or drop a UI document on that account.

---

## Mission

**Outcome.** Deliver RE7: a per-user launch agent that registers on first launch and starts the service at load; a service that binds and watches its own 0600 socket, refuses a second instance, restarts after `SIGKILL`, and shuts down cleanly; TCC probes that never prompt, a waiter that returns current values on timeout, and an OS-aware guide that routes below macOS 27.3 to the legacy Accessibility pane and on macOS 27.3 and later to `+` → **Choose App** under Privacy and Security → System and App Protection Override (never Bypass System Protections, Q15 verified on the golden host with the Privacy and Security root fallback); mode-correct state with atomic writes and a non-logged token; an install/uninstall path with no state migration and no shared namespace with KimiCU 0.7.10; and a lifecycle gate suite that proves all of it on the named hosts, with the signed bundle launched via LaunchServices.

**Deliverables, in order.** Each entry names its task, trace ID and acceptance. The acceptance text is the means of proof; the sheet carries the full five fields.

1. **`RT69` — Launch agent identity and registration** (`RFR-12`). Implement `crates/cu-macos/src/launchd.rs` (`LaunchAgent` register/unregister/status, typed `LaunchAgentError`) and the launch-agent plist: label `io.github.mbuckaway.anton-cu.service`, `ProgramArguments = [anton-cu, service]`, `RunAtLoad = true`, `ProcessType = Interactive`, `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]`, **no `MachServices`**. Accept when `-P integration: up::up08_launch_agent_identity` is green and asserts the six plist facts (`Label`, `ProgramArguments`, `RunAtLoad = true`, `ProcessType = Interactive`, `AssociatedBundleIdentifiers`, no `MachServices`); a failed registration returns the typed error; `plutil -lint` passes; registration survives logout/login on the golden host or `OPEN-7` records the host requirement. The bundled destination is `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (`CI-AND-RELEASE.md` §5.2); the in-repo source path follows `OPEN-1`.
   **UI contract.** `docs/ui/UI-DATA-MAP.md` §1 — one per-user launch-agent service, label `io.github.mbuckaway.anton-cu.service`, `RunAtLoad`, no privileged helper, `runtime.sock`/`runtime.token` at 0600.
2. **`RT70` — Service lifecycle** (`RFR-1`). The 15 s watchdog, rebind backoff, status vocabulary and their gate test `uds27_watchdog_rebind_status` already landed and are green in RE5 RT57, and `uds26_server_start_stderr` (`fixed`, D-03) and `uds32_state_paths_anton_cu` (`fixed`, D-06) are already landed and green; RE7 RT70 owns only the launch-agent/lifecycle integration re-proof. Implement the remaining lifecycle integration: startup (lock → state root 0700 → bind → chmod 0600 → start line), shutdown (stop accept, cancel pending, finalise a live recording as interrupted, remove socket, release lock) and the accept/watchdog wiring. Accept when `-P integration: uds::uds27_watchdog_rebind_status` and `uds26_server_start_stderr` remain green as regression (never re-flipped); a second instance is refused by `runtime.sock.lock`; a deleted socket path triggers `path-missing-or-replaced`; shutdown leaves no socket.
   **UI contract.** `docs/ui/UI-DATA-MAP.md` §1 (socket and token rows) and `docs/ui/UI-BEHAVIOUR.md` §2.2 — the shell reaches the service only through the one bound socket, and there is no service-initiated open because the protocol has no push channel.
3. **`RT71` — TCC runtime** (`RFR-11`; `R-70`, `R-72` amended by RD-21/RD-22; `DESIGN.md` Q15). Implement `crates/cu-macos/src/permissions.rs`: probe Accessibility with `AXIsProcessTrustedWithOptions` prompt **false** and Screen Recording with `CGPreflightScreenCaptureAccess`; `ensure(needs_ax, needs_screen, timeout_ms)` polls every 0.5 s up to 240 s, fires each completion exactly once, and returns current values on timeout. Tests first (Red → Green → Refactor), owner `tdd-rust-writer`, 90% line and 90% branch coverage floor. OS-aware guide routing: below macOS 27.3 the guide opens the legacy Accessibility pane (`x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`); on macOS 27.3 and later it opens Privacy and Security → System and App Protection Override and instructs `+` → **Choose App** for the signed Anton-CU app (per-app scoping); the service produces the guide variant and pane via the additive `permissions.guide` result (no new admin op, no `admin_version` change), the shell renders it, and the service never instructs, requests or requires Bypass System Protections. Verify `Q15` on the RD-20 golden host with the LaunchServices-launched signed bundle: record the observed override-pane deep link or fall back to the Privacy and Security root if no deep link exists; invent no URL and no scope-probe API (the public trust probe does not report whether a grant came from Choose App or the broad override; record scope visibility as a limitation if no API exists). Input Monitoring is advisory only (the raw string and probe site are unrecovered; `OPEN-6`); Full Disk Access is removed from the product entirely (updated 2026-12-31 zero-FDA revision — no FDA probe, no `needs_fda`, no `full_disk_access` field; the historical RT116 is superseded/closed). Wire the frozen `permissions.ensure`/`permissions.guide` admin ops and `status.get`. Accept when `-P integration: ui::ui13_permission_guidance` is green and renders the OS-aware guide variant from service truth; `-P integration: up::up09_tcc_reidentity` is green on `anton-tcc-arm64` for the LaunchServices-launched signed bundle (or `OPEN-7` with the host requirement); a timeout returns values, not an error and fires once; coverage is at the 90% line and 90% branch floor with non-zero counts; Input Monitoring stays advisory without a recovered probe or raw string; no new admin op, no invented URL and no scope-probe API.
   **UI contract.** `docs/ui/UI-COPY-DECK.md` §4.5 (the permission-state copy and OS-variant onboarding copy the waiter feeds, never Bypass wording), `docs/ui/UI-DATA-MAP.md` (`permissions.guide` variant binding), `docs/ui/UI-BEHAVIOUR.md` §3.3 and §10 (OS-aware guide routing), and `docs/ui/UI-GAP-REGISTER.md` `G-13` (§4 closed by RD-21/RD-22, 120 control ids unchanged) — the onboarding card auto-opens once per install when a required permission is missing; the service returns values, codes and the guide variant, the shell renders them.
4. **`RT116` — Full Disk Access probe and guide** (`RFR-11`, `R-77`) — **SUPERSEDED/CLOSED 2026-12-31 by the zero-FDA Safari setup design (do NOT implement `permissions.ensure{needs_fda}`, `permissions::full_disk_access_probe`, any FDA pane control, or `webdriver_plist_denied`).** The permissions payload is `{state, accessibility, screen_recording, input_monitoring:"not_required"}`, the `permissions.ensure` reply is `{ok, accessibility, screen_recording, input_monitoring}`, and screens 02/03/09 have no FDA row/control/note. Safari automation is user-enabled in Safari Settings and probed by the FDA-free `mcp.safari.check`. Historical acceptance (removed, do not rebuild): `EPERM`→denied / `ENOENT`→absent probe, `open-full-disk-access-settings` → `?Privacy_AllFiles`, a denied grant yielding `webdriver_plist_denied`, `sudo`/`tccutil` absent.
   **UI contract.** `docs/ui/UI-COPY-DECK.md` (§6 `error.webdriver_plist_denied` removed) and `docs/ui/UI-GAP-REGISTER.md` `G-05` (no onboarding Full Disk Access row).
5. **`RT72` — Mode-correct state** (`RFR-3`). Implement 0700 root and 0600 socket/token/settings/desktop-access; the `desktop-access.json` versioned envelope `{version, enabled, updated_at}` (`RD-14`/`D-21`); settings with a version field; exclusive lock plus temp-and-rename writes; a failed rename leaves the old file intact; a version mismatch aborts the write; token 36-byte UUID, constant-time compare, never logged, rotated only on reinstall or explicit user action (`Q3`); the single-instance lock shared with RT70. Accept when the mode assertions pass; `-P integration: ui::ui12_desktop_access_toggle` and `-P functional: ui::ui14_desktop_access_file` are green; `-P unit: uds::uds32_state_paths_anton_cu` remains green. Do not reclassify `uds10_token_compare`; that row is RT12's and is `match` (U-03 retired).
   **UI contract.** `docs/ui/UI-DATA-MAP.md` §4 — the shell must never write the service state directory; `onboarding.completed` lives in the app's `UserDefaults` domain, and per-route height and the HUD/preview frames are shell constants from `docs/ui/UI-GEOMETRY.md` §3 and §6.
6. **`RT73` — Install lifecycle** (`RFR-12`). Implement first-launch bootstrap (state root/token, register the agent if absent, no second instance), drag-install expectations (the release `.pkg` is a Developer ID Installer-signed container that installs `AntonCU.app` to `/Applications` with no scripts or privileged helper; `CFBundlePackageType=APPL`, `LSUIElement=true`, arm64-only), uninstall via `LaunchAgent::unregister` (recordings retained unless the user chooses discard with `confirm:true`), distinct bundle/label/socket/token/state/recordings root, and no state migration. The user-facing uninstall trigger is `OPEN-3`; implement the library operation and prove it by direct invocation. Accept when `up::install_uninstall_bootstrap` is green; the app runs from `/Applications` or a temporary prefix; a recording sentinel survives uninstall; a fake `KimiCU/` sentinel under a temporary HOME is never read, written or imported; TCC re-prompts on `up09`.
   **UI contract.** `docs/ui/UI-GAP-REGISTER.md` `G-13` (`onboarding.completed` is the install-scoped flag gating the once-per-install auto-open) and `docs/ui/UI-BEHAVIOUR.md` §5.2–§5.3 (the discard-recording confirmation this uninstall discard path mirrors).
7. **`RT74` — Lifecycle gate suite** (`RFR-12`). Own the lifecycle gate suite in `crates/cu-service/tests/integration/main.rs` (`RS-15`), which invokes the RT71-paired `up09_tcc_reidentity` (frozen selector) and runs `up::launchd_sigkill_restart` (`SIGKILL` → relaunch), `up::state_mode_matrix` and `up::coexistence_original_app`. The TCC half invokes `up09_tcc_reidentity` in `tcc-integration` on `anton-tcc-arm64` with the LaunchServices-launched signed bundle; a skipped half is `OPEN-7` with the host requirement, never `#[ignore]`. Accept when the suite invokes `up09_tcc_reidentity` and all four tests run without manual steps on their named hosts; no test is filtered from the default run; the PR body's `## Phase 7 evidence` links each test and host run; `Gate success` is green and does not depend on `tcc-integration`; `tcc-integration` is green or `OPEN-7`.
   **UI contract.** `docs/ui/UI-DATA-MAP.md` §5 — the shell's bounded reconnect rule presumes the service returns to the same socket path after `SIGKILL`; `launchd_sigkill_restart` and `uds27_watchdog_rebind_status` are the evidence for that rule.

**Epic exit.** The Phase 7 Exit conditions in the sheet §11 are all true: launch-agent identity and restart, mode matrix, TCC re-prompt, install/uninstall, coexistence, the desktop-access versioned envelope, every owned parity row `match`/`fixed`, coverage 90/90 non-zero, `Gate success` green, `tcc-integration` green or `OPEN-7`, `RT71`'s OS-aware guide routing and `Q15` golden-host verification with the Privacy and Security root fallback (no invented URL or scope-probe API, never Bypass System Protections), no unresolved `BLOCKING:` and no `todo!()`.

**Entry condition.** Before task 1, verify all of the following and stop with the exact `BLOCKING:` if one is missing:
- Phase 6 Exit is green (RE6 merged: nine route snapshots, one `LSUIElement`, the RT63 onboarding route rendering the OS-aware `permissions.guide` variant; the ~3,000-line Swift budget is a design goal tracked in review, not a gate).
- Phase 0 Exit is green: `docs/spikes/` holds the RT01–RT08 records (the files numbered 10–16 and 18), `fixtures/kimicu-0.7.10/manifest.json` is committed, and `scripts/fixtures-verify.sh` passes offline. **RESOLVED 2026-12-20:** `fixtures-verify.sh` → `OK (45 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)`.
- Phase 7 Entry check: a Developer ID identity and a Developer ID-signed `AntonCU.app` build are required; the RD-20 adopted golden host holds the signed harness `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app` (hardened runtime) and can hold Accessibility and Screen Recording grants across a restart. The signed `AntonCU.app` is launched through LaunchServices, because grants follow the LaunchServices-launched signed bundle rather than a shell child attributed to its responsible parent. **RESOLVED 2026-12-20:** `dist/AntonCU.app` is Developer ID Application-signed (`MARK BUCKAWAY (XYXZZT45G4)`), notarized and stapled; the six CI secrets and both identity variables are provisioned (`gh secret list` / `gh variable list`); the harness is re-added to the System & App Protection override. The host now runs macOS 27.4 (26D5036g) arm64 — the recorded OS drift; macOS 14 remains the deployment floor.
- `RT12`, `RT13`, `RT53` and `RT63` are merged; `RT06` is recorded as ENTRY on the RD-20 host (`docs/spikes/15-golden-host.md`), not PASS — the TCC grant matrix is unreadable and the re-signed-build re-prompt proof is a Phase 7 task. **RESOLVED 2026-12-20:** no `anton-tcc-arm64` runner / `tcc-integration` job exists, so `OPEN-7` is recorded and `up09_tcc_reidentity` runs in the default integration profile with an ad-hoc-signed probe bundle (no pre-granted TCC); `Q15` was verified on the golden host (macOS 27.4) with the `privacy_and_security_root` fallback (no deep link found; no URL or scope-probe API invented).

Do not fabricate a Phase 0 pass, a signed build or a TCC grant. Do not start behind an unresolved governing probe. See the 2026-12-20 addendum at the end of this prompt and the Addendum — 2026-12-20 in §12 of the sheet for the recorded resolutions.

---

## Rules of engagement

**Plan mode first.** Before editing, write a plan that contains: the seven tasks in the order above; the exact files each task touches; the frozen test selectors and the descriptive tests under `OPEN-4`; the OPEN/BLOCKING items and the fallback for each; the validation commands; the parity rows and their expected status; and the PR-body outline. Do not edit code, tests, the plist or the workflows in plan mode. When the plan is approved, execute one task at a time.

**Topic branch.** `topic/re7-lifecycle-install`, cut from `main`. One PR for the epic. No direct commit to `main`; no second branch per task.

**Per-task writer and serial writes.** Each task carries an `Agent:` tag in the task log and the PR checklist: `tdd-rust-writer` for RT69–RT74 and RT116. One writer at a time within a compile unit — a crate, a module or the workspace project. Parallel writers are allowed only across disjoint compile units. Serialize `crates/cu-macos` (RT69 → RT71 → RT73, with RT116 after RT71 because both touch `permissions.rs`), `crates/cu-service` (RT70 → RT72 → RT73 → RT74) and land `crates/cu-core` changes (RT72) before the writers that consume them. RT73 starts after RT69; RT74 starts after RT70, RT71, RT72 and RT73. Do not add an AI co-author trailer; the writer tag lives in the task log, not the commit.

**`OPEN:` handling.** An `OPEN:` is a decision the source tree and the repo do not settle. Pick the option the source behaviour and the repo constraints imply, record the choice and the evidence in the PR body, and update any changed contract in the same PR. An OPEN is never closed by silence.

- `OPEN-1` (RT69): the in-repo launch-agent plist path. Fallback: `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`; the bundled destination is fixed by `CI-AND-RELEASE.md` §5.2. Record the path in the PR body and make RT87's script copy from it when RE9 lands.
- `OPEN-2` (RT69, RT71): `PARITY.md` `up08`/`up09` name `cu-macos/src/launch_agent.rs`/`tcc.rs`, while `DESIGN.md` §3.2 names `launchd.rs`/`permissions.rs`. Fallback: implement the `DESIGN.md` paths and reconcile the `target_impl` cells in the same PR; do not create duplicate modules.
- `OPEN-3` (RT73): the user-facing uninstall trigger is undefined; no uninstall op among the frozen 16 (11 + 5) admin ops at the 2026-12-31 zero-FDA revision (was 17 before `mcp.safari.enable` was removed) and no uninstall test id in `mockups/src/screens/registry.ts`. Fallback: implement `LaunchAgent::unregister` and prove it by direct invocation; do not invent a UI control or a new admin op.
- `OPEN-4` (RT73, RT74): the tests without a frozen selector. Fallback: `up::install_uninstall_bootstrap`, `up::launchd_sigkill_restart`, `up::state_mode_matrix`, `up::coexistence_original_app`, `up::single_instance_lock`; no `upNN` id is minted and no existing id is renumbered.
- `OPEN-5` (RT71): the Swift seam that `ui13` exercises is ShellKit (`OnboardingCard`/`ControlSpec`/`Presenter` under `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/`; `docs/PARITY.md:525`), including the OS-aware guide variant rendering (RD-21/RD-22); `apps/AntonCU/src/permissions.rs` does not exist. Resolved (2026-12-20): RT71 drives the service side and does not write Swift; RE7 fixes the RE6 shell defects under `tdd-swift-writer` (sheet §12 Addendum — 2026-12-20).
- `OPEN-6` (RT71): the Input Monitoring raw string and probe site are unrecovered (Gap 46). Fallback: advisory-only; invent no string and no TCC API call.
- `OPEN-7` (RT69, RT71, RT74): logout/login survival requires the RD-20-adopted golden host (macOS 27.3, build 26C60, arm64); the TCC re-prompt requires `anton-tcc-arm64` with the LaunchServices-launched signed bundle. Fallback: run there; if the host is offline, record `OPEN-7` with the exact host requirement and keep the branch green; never `#[ignore]`.
- `DESIGN.md` Q15 (RT71): the macOS 27.3 System and App Protection Override pane deep link and whether a public probe exposes grant scope. Fallback: verify on the RD-20 golden host in RT71 and record the observed URL, or fall back to the Privacy and Security root when no deep link exists; record scope visibility as a limitation if no API exists; invent no URL and no scope-probe API; never instruct, request or require Bypass System Protections (RD-22).

**`BLOCKING:` handling.** A `BLOCKING:` is a decision or dependency that cannot be resolved from the repo. Stop the epic, leave the branch green at the last completed task, and report the exact blocker. Do not guess, stub, park or "handle it in a follow-up". The two entry blockers are the Developer ID identity/signed build and the Phase 0 fixture gate (see Mission → Entry condition). If either is still open, no task starts.

**Do not invent.** Do not invent APIs, flags, paths, crates, workflow names, test names, admin ops or wire strings. Mirror the source names and semantics. The macOS 27.3 guide variant and pane come from the service via the additive `permissions.guide` result; invent no System and App Protection Override deep link and no scope-probe API (`DESIGN.md` Q15), and never instruct, request or require Bypass System Protections (RD-21/RD-22). The wire-visible and on-disk names are verbatim and never renamed:

- label `io.github.mbuckaway.anton-cu.service`;
- bundle `io.github.mbuckaway.anton-cu`;
- protocol `ANTON-CU-UDS-1`;
- `runtime.sock`, `runtime.token`, `runtime.sock.lock`, `settings.json`, `desktop-access.json`;
- recordings root `~/Library/Application Support/AntonCU/recordings/`;
- rebind reasons `listen-fd-invalid`, `path-missing-or-replaced`;
- status `stopped`, `rebinding`, `listening` (plus `disabled` at the handler);
- error code `desktop_access_denied`;
- `ProgramArguments = [anton-cu, service]`.

**Owner split.** `.rs` → `tdd-rust-writer`; the launch-agent `.plist` → authored inside RT69 by the task's named writer (`tdd-rust-writer`), because the plan assigns RT69 to that writer and no separate config task exists; `.sh` → `shell-code-writer` only if a host script is added (none planned); `.swift` → `tdd-swift-writer` **only for the 2026-12-20 scope amendment** (the RE6 shell defect fixes in ShellKit `OnboardingModel`/`Presenter`/`ComputerAppsView`/`ControlSpec` required to make `ui12`/`ui13` truthful; there is no `apps/AntonCU/src/permissions.rs`); docs → the epic owner.

**No deferral.** Work is either done now or raised as `OPEN:`/`BLOCKING:` with the exact decision needed. No `TODO`, `TBD`, "later", "follow-up" or "park". No `#[ignore]`, no filtered test, no `cfg` gate, no `required-features` on a test (`RS-16`).

**Change control.** A scope change updates `PROJECTPLAN.md` and the design decision list in `ARCHITECTURE.md`/`DESIGN.md` in the same PR. A new task takes a letter suffix on the task it extends, its trace takes the next free number, and no existing id is renumbered. A new ID definition belongs in its owner document; cite it, never redefine it.

---

## Development standards

**Toolchain.** Edition 2024. Rust stable `1.100.0` (`CI-AND-RELEASE.md` §2.2). MSRV is the value of `[workspace.package] rust-version` (edition-2024 floor 1.85); the exact value is secured by RE1 and recorded as `OPEN: RE1` in `CI-AND-RELEASE.md` §2.2 — read it from the root `Cargo.toml`, do not choose it. Coverage uses the dated nightly in `NIGHTLY` (`nightly-2026-12-01` or newer; the exact date is `OPEN: RE1` — read it from `.github/workflows/ci.yml`, never a floating `nightly`). State the pinned values once in the PR body and use them everywhere.

**Unsafe, errors and panics.** `cu-core` carries `#![forbid(unsafe_code)]`. `cu-macos` is the FFI crate: confine `unsafe` to the named platform modules (`launchd`, `permissions`, the existing FFI modules), each with `#[expect(unsafe_code, reason = "...")]`, one `// SAFETY:` comment per block naming the precondition, the guarantee and the consequence, `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, `multiple_unsafe_ops_per_block = "deny"`. Stop and ask before any new `unsafe` (`RS-7`). No `unwrap`/`expect`/`panic`/`todo!` in library code; return typed errors and use `?`. No stringly typed errors on a public boundary. `LaunchAgentError`, the permission recovery type and the state-write error are distinct typed outcomes; map platform status codes to them.

**Async boundary.** There is no async runtime (`DESIGN.md` §3.4). `SMAppService`, TCC and `launchctl` calls are blocking. A platform callback resolves a channel; it never runs engine code on its own thread. No thread holds the admission gate while waiting on a socket write or a platform callback (`DESIGN.md` §5.2). The service is idle without clients; the only periodic work is the 15 s watchdog.

**Dependencies.** Prefer the platform binding and dependencies already pinned by RT09/RT13/RT35. If `SMAppService` or a TCC call is not covered by the existing binding, promote exactly one vetted crate for it: record its name, version, SPDX licence and source, why `std` or an existing dependency cannot do the job, and whether it has a `build.rs`, a proc macro or `unsafe`; pin it exactly in `[workspace.dependencies]`, commit `Cargo.lock`, and pass `cargo deny`/`cargo machete`. Do not add a second crate where the existing binding suffices. Rejected, repeated in full: Sparkle or any third-party updater; an HTTP server or telemetry crate; any TCP/loopback listener; SQLite for settings or sessions; an async runtime (tokio) in the service; launchd socket activation; a privileged helper (including any `.pkg`-delivered helper; the release `.pkg` installs `AntonCU.app` to `/Applications` with no scripts or helper); a second transport (XPC/Mach) (`DESIGN.md` §10; `RD-2`, `RD-2A`, `RD-7`, `RD-9`).

**Clocks and crypto.** Use the monotonic `cu-core::clock::Clock`. The 15 s watchdog, the 0.5 s poll and the 240 s timeout are injected in unit tests; no real sleep in a unit test (`RS-19`). The token is a 36-byte UUID compared in constant time through RT12's `secure_eq`; never log it; redact its `Debug`; rotate only on reinstall or explicit user action (`Q3`). Do not invent a cryptographic primitive.

**TDD and test placement.** Strict TDD: author the failing test first, observe the named failure locally, then implement, then refactor; commit passing tests only (`RS-14`). Unit tests live in `crates/<crate>/src/<module>/tests.rs`, declared in the parent as `#[cfg(test)] mod tests;`; non-unit tests live under `crates/cu-service/tests/<category>/main.rs` — `integration` for `up`, `ui12` and `ui13`, `functional` for `ui14` (`RS-15`). No inline `mod tests { }`, no `[[test]]` for this epic, no `#[ignore]`, no `cfg` gate, no `required-features` (`RS-16`). Test names match the frozen selectors where one exists: `up08`, `up09`, `uds26`, `uds27`, `uds32`, `ui12`, `ui13`, `ui14`. Descriptive names are used only where the plan names no test id (`OPEN-4`).

**Coverage.** 90% line and 90% branch, each checked alone, non-zero raw counts, only `src/main.rs` excluded; branch coverage on the dated nightly. Never lower, exclude, skip or satisfy with a filtered suite (`RS-13`; `CI-AND-RELEASE.md` §4.2). The Swift shell is exempt from the Rust floor but must pass the route snapshot suite; the ~3,000-line budget is a design goal tracked in review (not a gate).

**Security.** 0700 root; 0600 socket/token/settings/desktop-access. No `TCC.db` edit, no SIP bypass, no `sudo`, no TCC-claiming entitlement, no `get-task-allow`, no prompt at launch/on a timer/in a loop, no Mach service, no telemetry, no TCP, and no read or write of the original `~/Library/Application Support/KimiCU/` state (`docs/runbooks/permissions-and-tcc.md` §7; `RD-7`). On macOS 27.3 and later the guide path uses per-app **Choose App** scoping for the signed Anton-CU app (RD-21/RD-22); Bypass System Protections is never instructed, requested, required or relied on, and no scope-probe API or unverified deep-link URL is invented (`DESIGN.md` Q15). Grants follow the LaunchServices-launched signed bundle, never a shell child attributed to its responsible parent (RD-20). Tests use a temporary HOME and a sentinel only under it. Never echo a credential; materialise secrets only as the runbook directs (`docs/runbooks/release-signing.md` §1–§2).

**Copyright and attribution.** Follow `CODINGSTANDARDS-COPYRIGHT.md` for headers. No AI attribution, "Generated with" text or co-author trailer in a commit, PR title or PR body (`${HOME}/.agents/rules/global-hard-rules.md`).

**Shared defaults (restated).** Strict TDD, tests first; one writer per task (`tdd-rust-writer`), PR fixes by `pr-fix-rust-writer`; coverage 90/90 non-zero, never excluded/lowered/vacuous; the oracle is the pinned tree, behaviour not vibes, every row citing the pin `30185f52…` and repo commit `f798259…`, never `main`; fixtures from the pin with snapshots/exact asserts; the pinned edition, MSRV and dated nightly, stated once and used everywhere; `#![forbid(unsafe_code)]` and no `unwrap`/`expect`/`panic` in library code; library-first dependencies with exact pins, promoted on first use, and the rejected list above; branch `topic/re7-lifecycle-install`, one PR, squash-merge, delete the branch, `Gate success` required; no deferral, only `BLOCKING:`; a scope change updates the plan and the design decision list in the same PR.

---

## Validation gate

Run the shared merge gate in this order. It is copied from `CI-AND-RELEASE.md` §4.1 and is the same gate the PR runs. Every command must exit 0.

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

RE7-specific assertions. Every command must exit 0.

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

# RT69/RT70/RT71/RT72/RT73: the frozen selectors.
# The PARITY "-P unit:" prefix names the unit tier; unit tests run in nextest's
# default profile because RS-15 defines only the functional/integration/scaling/ui
# profiles. Do not add a [profile.unit] just to literalise the shorthand.
cargo nextest run --locked -E 'test(uds32_state_paths_anton_cu)'
cargo nextest run --locked -P functional -E 'test(ui14_desktop_access_file)'
cargo nextest run --locked -P integration -E 'test(up08_launch_agent_identity) | test(uds27_watchdog_rebind_status) | test(uds26_server_start_stderr) | test(ui12_desktop_access_toggle) | test(ui13_permission_guidance)'
cargo nextest run --locked -P integration -E 'test(up::launchd_sigkill_restart) | test(up::state_mode_matrix) | test(up::coexistence_original_app) | test(up::install_uninstall_bootstrap) | test(up::single_instance_lock)'
```

The TCC lane is the one documented exception. `up09_tcc_reidentity`, invoked by the RT74 lifecycle gate suite, and the TCC re-prompt half run on `anton-tcc-arm64` in the `tcc-integration` job with the LaunchServices-launched signed bundle. It is release-blocking but **not** a required PR context, is never a `needs:` input to the `Gate success` aggregator, and a `Gate success` URL is not evidence for it (`CI-AND-RELEASE.md` §2.1, §4.5). Run it there:

```sh
cargo nextest run --locked -P integration -E 'test(up09_tcc_reidentity)'
```

If the lane cannot register the service or hold the grant, register a temporary signed test bundle in the integration lane; if the runner still cannot, move the evidence to the golden host and record `OPEN-7` with the exact host requirement in the PR body. Never `#[ignore]` the test, never filter it, and never mark the lane green without the run.

**All commands above must exit 0 and `Gate success` must be green without the TCC lane; the TCC lane must be green or `OPEN-7` with the named host requirement.**

---

## Definition of done

- `RT69`–`RT74` and `RT116` are all done, each acceptance list is satisfied, and each named test is in the gate. No task is partially landed.
- Every parity row this epic leaves green reads `match` or `fixed` and cites its fixture/test: `uds26_server_start_stderr` (`fixed`, `D-03`, already landed), `uds27_watchdog_rebind_status` (`match`, already landed in RE5 RT57), `uds32_state_paths_anton_cu` (`fixed`, `D-06`, already landed), `ui12_desktop_access_toggle` (`match`), `ui13_permission_guidance` (`match`), `ui14_desktop_access_file` (`fixed`, `D-21`), `up08_launch_agent_identity` (`fixed`, `D-11`), `up09_tcc_reidentity` (`match`). No row is `mismatch` or unresolved.
- Row ownership: `uds26_server_start_stderr` (`fixed`, `D-03`) and `uds32_state_paths_anton_cu` (`fixed`, `D-06`) already landed and are green; RE7 RT70/RT72 re-run them as regression rather than re-flipping them. `ui12_desktop_access_toggle` (`match`) is a non-§1 UI row and flips in RE7; RE1 and RE6 do not claim it.
- Coverage is 90% line and 90% branch with non-zero raw counts; the only exclusion is `src/main.rs`; the coverage summary is committed to the PR body.
- `Gate success` is green on the PR head with the branch up to date with `main`, and the aggregator does not depend on `tcc-integration`. `tcc-integration` is green or `OPEN-7` with the host requirement and is never a silent pass. No required job is skipped; no test is `#[ignore]`d, filtered or excluded from its gate lane (the TCC half runs in `tcc-integration`).
- The launch-agent plist lints, carries `ProcessType = Interactive` and `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]`, carries no `MachServices`, and matches the bundled destination in `CI-AND-RELEASE.md` §5.2. The state root is 0700; socket, token, settings and desktop-access are 0600; the token is never logged.
- The crate README(s) for any touched crate that already has one are updated with the lifecycle/install fact; do not create a new README to satisfy this line. `docs/runbooks/permissions-and-tcc.md` and the other runbooks are RT96's; record a finding for RT96 rather than editing them.
- `RT71`'s OS-aware guide routes below macOS 27.3 to the legacy Accessibility pane and on macOS 27.3 and later to `+` → **Choose App** under Privacy & Security → System & App Protection Override, never instructing, requesting or requiring Bypass System Protections; `Q15` is verified on the golden host with the observed deep link or the Privacy and Security root fallback, no invented URL and no scope-probe API; `RT74`'s lifecycle gate suite invokes `up09_tcc_reidentity` with the LaunchServices-launched signed bundle.
- No `BLOCKING:` remains unresolved; the two entry blockers are cleared before task 1. No `TODO`, `TBD`, "later" or `todo!()` exists in the changed code or docs.
- The PR body carries the task checklist, the parity evidence, the coverage summary, the `OPEN-*` decisions with evidence, the `## Phase 7 evidence` links and the `tcc-integration` result. No AI attribution.

---

## Finish

Hand back, in the PR body and to the caller:

1. **Branch and PR link.** `topic/re7-lifecycle-install`; the PR URL; the squash-merge state or the reason it is not merged.
2. **Pinned toolchain date.** The exact stable version, the `[workspace.package] rust-version` read from the root `Cargo.toml`, the dated `NIGHTLY`, and the `macos-15` / `anton-tcc-arm64` host facts.
3. **Stable seams.** The `LaunchAgent` API (`register`/`unregister`/`status`, `LaunchAgentError`), the `PermissionRuntime` (`ensure`/`guide`), the `InstallPaths`/mode-write primitives, and the lifecycle state machine (startup order, shutdown, watchdog status). Name the module paths and the typed errors.
4. **Parity evidence.** One line per owned row: row id, status, test selector, fixture or host evidence. State explicitly that `up08` is `fixed` by `D-11`, `ui14` by `D-21`, and `up09` is `match`.
5. **OPEN decisions.** Each `OPEN-*` with the option chosen, the evidence and the contract updated in the same PR (especially `OPEN-1`'s plist path, `OPEN-2`'s `target_impl` reconciliation and `DESIGN.md` Q15's deep-link verification or Privacy and Security root fallback).
6. **TCC lane.** The `anton-tcc-arm64` run link (LaunchServices-launched signed bundle) or the temporary-signed-bundle run on the integration lane, or `OPEN-7` with the exact host requirement and the last green commit.
7. **If blocked.** Report the exact `BLOCKING:` line, the last green commit on the branch, and what the owner must decide or provision. Do not claim a pass, do not stub the missing signed build or fixture, and do not merge a red or partially green epic.

---

## Addendum — 2026-12-20 (RE7 status and resolutions)

Paired with the sheet's §12 Addendum — 2026-12-20; the sheet is the contract and carries the full resolutions.

- **Status:** DONE — merged to `main` via PR #27 (squash `3cb17a8`; branch `topic/re7-lifecycle-install` deleted); RT69–RT74 and RT116 landed.
- **Entry blockers:** both resolved (see the Entry condition above). The host runs macOS 27.4 (26D5036g) arm64 (recorded drift).
- **OPEN-1…OPEN-7 + Q15:** all resolved as recorded in the sheet's §12 Addendum — 2026-12-20; Q15 verified on the host with the `privacy_and_security_root` fallback (no deep link found, no URL invented).
- **Scope amendment (OPEN-5):** RE7 owns the RE6 shell defect fixes (`tdd-swift-writer`); the sheet §1/§8 owner split is amended accordingly.
- **RT69 plist:** adds `KeepAlive = {SuccessfulExit: false}` (restart after abnormal exit, R-101) alongside the six frozen facts; `up::launchd_sigkill_restart` proved a `RunAtLoad`-only job is not relaunched after `SIGKILL`.
- **RT70:** startup order is root 0700 → lock (0600) → token/approval → bind → chmod 0600 → start line; SIGTERM/SIGINT drive the stop flag (installed via `signals::install_shutdown_handlers` with a guard that restores dispositions on drop); pending cancel via `Connection::close_with_clock(session.pending_mut(), clock)`; the single `LifecycleHook` seam is proven at the hook boundary by the server tests and the no-op hook; the real recording pipeline is RE8.
- **RT71/RT72/RT116 (historical; superseded 2026-12-31 zero-FDA revision):** the permissions payload previously included `full_disk_access` and FDA tokens `granted`/`denied`/`absent`; it is now `{state, accessibility, screen_recording, input_monitoring:"not_required"}`, `permissions.ensure` takes `{needs_ax, needs_screen, timeout_ms?}` and replies `{ok, accessibility, screen_recording, input_monitoring}` (no `needs_fda`, no `full_disk_access`, no `SystemPolicyAllFiles` recovery, no `webdriver_plist_denied`); `status.get.desktop_access` is `{"state":"available","enabled":<bool>}` / `{"state":"unknown"}` (unreadable file only); desktop-access gate returns `desktop_access_denied` before the handler; token handling is already-landed RT12/RE5.
- **RT74 / CI:** no `tcc-integration` job is added (`anton-tcc-arm64` not registered) — `OPEN-7`; `up09_tcc_reidentity` runs in the default integration profile (ad-hoc-signed probe bundle, LaunchServices) and the golden-host evidence is linked in the PR body; logout/login survival is recorded as `OPEN-7`.
- **Phase 5 review fixes:** pipelined frame drain + scratch buffer; dead-pid stale-lock reclaim; temp nonce retry; `Versioned` single-parse reads; typed signal errors with disposition restore; waiter stop seam + cached OS version; seam-only `full_disk_access: "unknown"` (removed with the `full_disk_access` field, 2026-12-31); per-run `launchd_sigkill_restart` label; Swift shared `GuideReply.parse`, non-`granted` = missing, separated `openError`, Privacy & Security root fallback.

**Supersession note (2026-12-28):** `OPEN-7` is CLOSED and `O-13` is RESOLVED: the self-hosted
runner `markmacmini-2` is registered and online since 2026-12-27 (`anton-tcc-arm64` label), the
`tcc-integration` job landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`), the first
green lane run on `main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration
success), and pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) was green
including the lane. The `OPEN-7` / no-`tcc-integration`-job wording above and in the 2026-12-20
addendum (`RT74 / CI`) is the historical record.
