# Anton-CU — architecture

| Item | Value |
|---|---|
| Repo | `mbuckaway/anton-cu` |
| Status | Target architecture. The original application's source is not in this workspace; the fact base is behaviour-level (`docs/source-inventory.md:733`). The target sources live in `crates/` and `apps/AntonCU/`. |
| Ports | macOS-only for this plan: macOS 14+ arm64 first. Windows and Linux follow later behind the same `cu-core` traits; their platform crates are owned by other agents. |
| Region | One local machine. No region, no cloud, no server. |

**Companion documents.** `docs/source-inventory.md` — the fact base. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — the target design narrative. `docs/DESIGN.md` — the how. `docs/ui/README.md` — the UI build contract index; its set is `UI-INVENTORY.md` (controls), `UI-DATA-MAP.md` (service bindings), `UI-BEHAVIOUR.md` (focus/VoiceOver), `UI-DESIGN-SYSTEM.md` (tokens/icons/motion), `UI-COPY-DECK.md` (copy), `UI-GEOMETRY.md` (measured geometry), `UI-LOCALISATION.md` (string catalog), `UI-GAP-REGISTER.md` (decisions and residuals) and `UI-PLATFORM-SEAM.md` (portable vs macOS-only surface). `docs/runbooks/mockups-to-mac-app.md` is the path from a frozen mockup set to a signed Mac app. `mockups/README.md` — UI routes, states and test ids.

**Precedence.** For observed source behaviour, `docs/source-inventory.md` wins. For target design, this document wins. For implementation detail, `docs/DESIGN.md` wins. Inside this document, the RD register in §1.1 wins over prose.

> **Review corrections**
> - The original trusted channel was XPC. This port removes NSXPC entirely and keeps one authenticated UDS control plane (RD-2). Every XPC parity row is `fixed`, never `match`.
> - `RD-7` and `RD-10` are cited by the fact base but were previously undefined (`docs/source-inventory.md:730`); both are defined here.
> - The depth-bound conflict (`docs/source-inventory.md:666`) is resolved to 63 (RD-5).
> - The wire-key casing gap (`docs/source-inventory.md:674`) is resolved to snake_case (RD-5A).
> - The token-comparison contradiction (`docs/source-inventory.md:669`) is resolved to constant-time compare (RD-2).

## 1. Purpose and scope

Anton-CU is a local-only desktop-control service for AI agents on macOS. An agent observes the desktop, acts on it, and verifies the effect through one local control plane. The product is a menu-bar app plus a per-user service: no cloud, no account, no telemetry, no TCP or loopback listener and no remote client.

**In scope now**

- The 21 tools: observation (`list_apps`, `list_windows`, `get_window`, `get_app_state`, `get_window_state`), system state (`subscribe_system_state`, `get_system_state`, `unsubscribe_system_state`), activation (`launch_app`, `activate_window`), input (`click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths`) and diagnostic (`debug_tap`) (`docs/source-inventory.md:173-193`; the three system-state tools are the 0.7.10 addition, `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json`).
- `ANTON-CU-UDS-1` over a 0600 Unix socket with a 0600 runtime token (RD-2).
- An MCP stdio front-end as a separate invocation and a UDS client (RD-4).
- Bounded accessibility observation, screenshot attachments and background input (RD-5, RD-6).
- Opt-in local recording (RD-8).
- A SwiftUI shell: menu bar, nine UI surfaces (six panel routes plus the floating onboarding card and guide panel, HUD and preview) (RD-3).
- User-initiated update from GitHub Releases (RD-9).

**Out of scope**

- Browser-bridge functionality: no extension, relay daemon, WebSocket, store or CDN install. Only the `Browser bridge` panel route seam is in scope (RD-10).
- Telemetry, analytics, crash reporting, remote configuration, background update polls and every cloud dependency (RD-7).
- TCP, loopback listeners, LAN discovery, wildcard binds and remote clients.
- Windows and Linux implementations. Their crates must be able to implement the same core traits; no platform type may leak into `cu-core`.
- A vendor agent kernel and a deterministic playback engine. The source has no playback engine (`docs/source-inventory.md:725`).

### 1.1 Architecturally-significant decisions

| ID | Decision |
|---|---|
| RD-1 | **Workspace crates.** `crates/cu-core` owns protocol, state and tool contracts; `crates/cu-macos` owns the platform implementation; `crates/cu-service` owns the daemon, the UDS server and the MCP front-end; `apps/AntonCU` is the SwiftUI shell and is presentation only, built to the frozen UI contract in [`docs/ui/README.md`](ui/README.md). The core/platform seam exists now because Windows and Linux are assigned to other agents. |
| RD-2 | **One authenticated local control plane.** `ANTON-CU-UDS-1` over a 0600 Unix socket, a 0600 runtime token compared in constant time, and peer-audit-token code-signature validation performed from Rust. There is no NSXPC and no Mach service. The original XPC trusted channel is deliberately not ported; its parity rows are `fixed`. |
| RD-2A | **Autostart and socket ownership (extension).** A per-user launch agent, registered by the app, starts the service with `RunAtLoad` and restarts it after an abnormal exit. The service binds, chmods and watches the socket itself. launchd socket activation is not used, so bind ownership stays in Rust and behaves the same on Windows and Linux. |
| RD-3 | **Thin SwiftUI shell.** The shell is a UDS client only: `NSStatusItem` + `NSPanel` host, onboarding card, guide panel, HUD, preview, built to the frozen UI contract in [`docs/ui/README.md`](ui/README.md). It owns presentation state only — route stack, focus, selection, window size and visibility — and holds no tool logic, no observation logic, no permission decision and no persistence beyond that view state. Design goal: about 3,000 lines of production Swift (a guideline tracked in review, not a gate). |
| RD-4 | **Capability stays in the service.** The MCP stdio front-end is a separate invocation of the same binary and a UDS client; it does not link the engine in-process. |
| RD-4A | **Admin messages are not tools (extension).** Status, permission, desktop-access, recording and update operations use UDS `admin` messages outside the frozen 21-tool method set. Admin messages are accepted only from peers matching the Anton-CU app identity. |
| RD-5 | **Observation contract.** A snapshot id plus element index plus screenshot id binds an action; the saved accessibility page lease lives 60 s; entries are held per pid with pinning; capture is bounded to about 4,000 nodes, depth 63, 2 MiB of attribute text and about 5 s. |
| RD-5A | **Wire casing is frozen (extension).** UDS JSON keys are snake_case verbatim as observed. Rust and Swift in-memory names may be camelCase, but the wire mapping is explicit and tested; the wire wins. |
| RD-6 | **Background, cursor-safe input.** Input uses `CGEventPostToPid` and a runtime-loaded SkyLight layer via `dlopen`/`dlsym`; there is no global post, no IOHID and no cursor warp. Effects are verified and stale references are refused before input. |
| RD-7 | **No telemetry, no TCP listener, one egress.** No telemetry, analytics, crash reporting, remote config or update poll; no TCP listener and no loopback listener. The two user-initiated TCP-client exemptions are the single `std::net::TcpStream` in `cu-macos::safari_automation` to the service's own `safaridriver` child (R-120) and the GitHub Releases HTTPS download implemented with `ureq` in `cu-service::update` only (RD-9); `cu-core` carries no network client. The only network egress is that user-initiated GitHub Releases download. |
| RD-8 | **Recording is opt-in, visible, stoppable, filtered and local.** Storage only under `~/Library/Application Support/AntonCU/recordings/`; recordings are never uploaded. |
| RD-9 | **Distribution.** GitHub Releases; Developer ID Application and Developer ID Installer certificates, no privileged helper; notarized and stapled `.app` in a `.dmg` and a signed, notarized, stapled `.pkg` installing `AntonCU.app` to `/Applications` (**PKG is now a required release asset per owner direction 2026-12-17**); the repository also carries the Homebrew tap cask `Casks/anton-cu.rb` (tap `mbuckaway/anton-cu`) installing the same `.pkg` from its GitHub Releases URL (`brew install --cask mbuckaway/anton-cu/anton-cu`, R-108A); no distribution `.zip` (ZIP removed per owner decision 2026-12-17); hardened runtime; `SHA256SUMS` (two lines: DMG + PKG) plus minisign; arm64; macOS-only distribution for this plan; user-initiated update. |
| RD-10 | **Browser bridge excluded.** No extension, daemon, installer or relay. The `Browser bridge` panel route and its four states are a presentation seam only. |
| RD-11 | **Identifiers.** Bundle `io.github.mbuckaway.anton-cu`; launch label `io.github.mbuckaway.anton-cu.service`; protocol `ANTON-CU-UDS-1`; environment prefix `ANTON_CU_`. |
| RD-12 | **Attachment integrity.** Anton-CU populates `sha256` on every attachment; the source declares the key but never populates it (`docs/source-inventory.md:364-366,697`). Deliberate target divergence; the attachment parity rows are `fixed`. |
| RD-13 | **`drag_paths` result envelope.** The target result adds a top-level `ok`; the source result struct omits it although its schema promises it (`docs/source-inventory.md:681`). Deliberate target divergence; the row is `fixed`. |
| RD-14 | **Desktop-access file envelope.** `desktop-access.json` uses a versioned envelope; the source schema is unrecovered (`docs/source-inventory.md:713`; Q6). Deliberate target divergence, already required by R-73; the row is `fixed`. |
| RD-15 | **Agent MCP configuration writer — local, opt-in.** The Dashboard's `Use Safari MCP` toggle writes a `safari-mcp` stdio entry (`command = /usr/bin/safaridriver`, `args = ["--mcp"]`) into the user-scope config of detected agents through per-agent adapters (Claude Code CLI, Codex `toml_edit`, Gemini JSONC, Kimi Code plain-JSON merge). Ownership is classified absent/equivalent/conflict; a user entry is never overwritten and a conflict shows a diff and is refused. Every write is journalled at `~/Library/Application Support/AntonCU/agent-setup.json` with backup, atomic write, read-back verification and rollback; removal touches only an entry that still matches what Anton-CU wrote. Anton-CU never wraps, spawns, proxies or bundles Apple's Safari MCP server and never runs `safaridriver --enable`. **Safari automation detection (extension).** There is no read-only API for Safari's Allow remote automation state: `safaridriver --diagnose` is a logging flag, not a status probe; `--enable` mutates and asks for a password (never run); the private `WebDriver.framework` exposes no public state API; and Safari's container preferences are TCC-gated. Detection is a two-step ladder. The **hint** is the boolean `AllowRemoteAutomation` in `~/Library/WebDriver/com.apple.Safari.plist`; `true` is a positive hint, while missing or `false` is never rendered as "off" (that file is also `--enable`'s authorisation cache, and the Safari 27 checkbox may not write it; writing it *does* enable the setting — verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1: write the key, quit Safari fully (Cmd+Q), reopen it, then the probe returns a session id, with `safaridriver --enable` not needed; `docs/runbooks/safari-automation.md`). The **authoritative** answer comes only from the user-initiated `mcp.safari.check` op: spawn `/usr/bin/safaridriver -p 0`, poll `GET /status` for about 3 s, then `POST /session` with `{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}`. A non-2xx `value.error == "session not created"` with a message matching `/Allow remote automation/i` is `Disabled`; a session id is `Enabled`; a timeout (a running Safari can accept the request and then time out after ~30 s) or any other answer is `Unknown`, never `Disabled`. Amends Q12. |
| RD-16 | **Safari automation write and Full Disk Access.** The service, not the shell (RD-3, R-90), performs the write: `mcp.safari.enable` checks Full Disk Access, backs up `~/Library/WebDriver/com.apple.Safari.plist`, writes `AllowRemoteAutomation = true` atomically, reads the value back, rolls back on mismatch and journals the outcome in the same file as RD-15. `~/Library/WebDriver` is gated by TCC `kTCCServiceSystemPolicyAllFiles`: `stat` succeeds without the grant, so the probe is `open(O_RDONLY\|O_DIRECTORY\|O_CLOEXEC)` — `EPERM` is a denial (`webdriver_plist_denied`), `ENOENT` means the directory does not exist yet. The grant cannot be prompted; the panel opens `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` and the user adds the app. After a successful write a running Safari still holds the old value, so the panel shows a **Restart Safari** dialog (instruct + Check Again; Anton-CU does not quit another app, which would need the Automation grant) and does not probe until Safari has restarted. Banned in both the app and the helper: `safaridriver --enable`, `sudo`, and reading or writing Safari's container preferences. |
| RD-17 | **Recording privacy (recovered).** `RecordFilter.disposition(for:)@0x1001f0308` / `disposition(pid:app:window:)@0x1001f0660` returns the constants `0x00@0x1001f06f8`, `0x80@0x1001f08ac/0x1001f08ec/0x1001f09cc`, `0x43@0x1001f09a4`, `0x02@0x1001f09bc`, `0x01@0x1001f09e4`; `RecordDisposition.reason.getter@0x1001efe4c` decodes bits 6–7 (`ubfx w8,w0,#6,#2`; class 0/1 → `w0 & 0x3f`, any other class → 4); reflection case names are `record`/`suppressed`/`dropped`, and the five `SuppressionReason` raw strings are `application_excluded`, `private_browsing_excluded`, `url_excluded`, `url_policy_blocked`, `browser_capture_private_page_excluded`. `Redactor.redactLines@0x10020bd48` / `@0x10020c334` applies 14 ordered rules in the source; the target adopts the 13 English-script rules (bearer; AWS `AKIA`/`ASIA`; `sk-`; `gh*`/`github_pat`/`xox`/`AIza`/Stripe/`eyJ`; English `key=value` password/secret/token, which preserves the key/separator and replaces the value; national-ID validated by `isValidChineseID`; phone; credit card validated by `passesLuhn`) and excludes the source's one CJK key=value rule by the English-only product decision with the seven replacement tokens `" [REDACTED_BEARER_TOKEN]"`, `[REDACTED_AWS_ACCESS_KEY]`, `[REDACTED_API_KEY]`, `[REDACTED_SECRET]`, `[REDACTED_ID_NUMBER]`, `[REDACTED_PHONE]`, `[REDACTED_CREDIT_CARD]`. Secure input uses `MacCapture.SecureInputProbing` / `SystemSecureInputProbe.ownerPID()@0x100125d68` / `RecordingCoordinator.pollSecureInput@0x10011ad90` with probe key `kCGSSessionSecureInputPID` and `RecordedEvent.secureInput: Bool?`; a `text_input` with `secureInput: true` carries no text. The target implements the recovered rules; fixtures `fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json` capture them, and RE8 `RT79`/`RT80` pin them (RE10 `RT102` audits them). |
| RD-18 | **MCP observation-state tracker (recovered).** `ServiceIPC.ObservationStateTracker.init(maxEntries:)@0x10029da6c` defaults `maxEntries` to 128 (caller `0x1000d58dc`: `mov w0,#0x80`). State is `entries: [Surface: Entry]`, `nextRevision: UInt64`, an `NSLock` and a `sessionID`, so the tracker is session-scoped. After an insert, when the entry count exceeds `maxEntries`, the tracker removes the minimum-revision entry (`min(by:)@0x10029e990`, `removeValue(forKey:)@0x10029ea28`). Methods include `decorate@0x10029dc18` and `reset@0x1002a6a04`. The target reproduces this tracker; fixture `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` pins it; RE5 `RT55` pins the target test. |
| RD-19 | **`debug_tap` is release-disabled.** The shipped 0.7.10 build lists `debug_tap` in `hello.methods` and the 21-tool `tools/list` with no observed runtime guard (`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`). Anton-CU release-disables the tap behind the `debug-tap` Cargo feature, with no environment override; the tool is absent from the release method list. Registered as D-22; the availability gate is implemented in RT08 (feature `debug-tap`, release method list omits `debug_tap`; core predicate `cu-core::tools::debug_tap::available`); the tap body is implemented in RE10 `RT97`. |
| RD-20 | **Golden-host adoption.** The macOS 27.3 (build 26C60) arm64 host is adopted as the plan's golden host with the recorded accepted deviations from the macOS 14 recipe: macOS 27.3 (26C60) instead of macOS 14, network on, and the daily-use user (`docs/spikes/17-observation-plane.md:99-103`, `docs/spikes/15-golden-host.md:5-8,49-57`). Fixed display scaling and synthetic-app provisioning were not accepted as deviations; they remain host-preparation/RT06 items. macOS 14 remains the deployment floor. Host OS drift (recorded 2026-12-18, confirmed 2026-12-20): the adopted host now runs macOS 27.4 (26D5036g) arm64; the drift is recorded and does not change the host model. The default `macos-15` gate uses the platform seam, the `test-platform` fake and committed fixtures. The golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`), not a GitHub CI job (superseded 2026-12-27: the `tcc-integration` job now exists in `.github/workflows/ci.yml`; superseded 2026-12-28: the lane is green on `main` CI run `52227710399` on `edfed53` (PR #39 squash `edfed53`), pre-merge validation run `52222684623` on branch head `c9bb2b9`; `OPEN-7` closed). Host facts: G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only, no key material or secrets recorded), signed harness `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app` with hardened runtime, and grants that follow the LaunchServices-launched signed bundle rather than a shell child attributed to its responsible parent. No `TCC.db` access, no `tccutil` grant path and no `sudo`. |
| RD-21 | **macOS 27.3 app-control grant path.** Below macOS 27.3 the guide opens Privacy and Security → Accessibility (`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`; legacy `com.apple.preference.security?Privacy_Accessibility` fallback). On macOS 27.3 and later the guide returns `pane` `system_app_protection_override` (`override_pane_verified: true`, Q15 re-resolved 2026-12-31) and opens `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`, which measured reports confirm opens the pane titled **System & App Protection Override** on 27.3+; the copy instructs `+` → **Choose App** for the signed Anton-CU app. Screen Recording opens `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture`. The Privacy and Security root URL remains only as a fallback when the modern URL fails to open (evidence: `docs/spikes/28-settings-deep-links-macos-27-4.md`). The service produces the guide variant and the shell renders it; `probe` and `ensure` keep their no-prompt and timeout semantics. The public trust probe does not report whether a grant came from Choose App or the broad override, so no scope-probe API is invented. **Guide panel (2026-12-31, permission-guide plan Decisions 3/7).** The guide is guidance only: the user performs every toggle; the app never grants, prompts, auto-clicks or adds itself to a permission list (no TCC prompt API, no `TCC.db`, no `tccutil` grant path, no `sudo`, no private API, never **Bypass System Protections**). The first-run card auto-opens at launch and never opens System Settings; the guide panel is started only by an explicit user action (dashboard `grant-permissions`, or the card's Open Settings/Allow) and is a non-activating floating panel docked 16 pt beneath the System Settings window (matched by window owner PID whose `NSRunningApplication.bundleIdentifier` is `com.apple.systempreferences`, docked from `kCGWindowBounds` only — `kCGWindowName` is never read, so tracking requires no Accessibility or Screen Recording grant; screen-clamped and centered on the main screen when Settings is absent, re-docking when Settings reopens). While visible it refreshes with an immediate `permissions.ensure` probe (`needs_ax:false, needs_screen:false, needs_fda:true`) every 0.5 s — only while visible, never while hidden — and advances Accessibility → Screen Recording → Done (1 s Done hold, a design choice). `Finish & apply` on the Screen Recording step terminates and relaunches the app; closing the guide restores the remembered route. **Amendment to runbook rules 3 and 4 and G-4 (Decision 7; R-71/R-72):** once the guide is user-started and visible, the Accessibility → granted flip opens the next required Screen Recording pane once; launch, card-only and hidden states still never open System Settings, and no prompt API is called from a timer or any path. |
| RD-22 | **Fine-grained permission posture.** The supported grant path on macOS 27.3 and later is per-app **Choose App** scoping for the signed Anton-CU app. **Bypass System Protections** is never instructed, requested, required or relied on. The development host's broad override is a recorded test-host fact only, never a product path. |
| RD-23 | **Typed render errors.** The renderer returns typed `RenderError::NegativeOffset` and `RenderError::NegativeLimit` for a negative node-page `offset` or `limit` instead of the 0.7.10 Swift `Collection.dropFirst`/`prefix` precondition trap (`fixtures/kimicu-0.7.10/ax/render-node-page.json`). The target follows the no-panic policy and aligns with the RE3 typed-trap policy (source arithmetic traps become typed errors). Registered as D-23; parity rows `ax09_render_node_page` and `ax16_page_limit_validation` are `fixed`. |
| RD-24 | **Strict invoke deadline.** The service requires a positive `deadline_ms` on `invoke` and supplies no default; an absent or non-positive `deadline_ms` is refused with `invalid_request` (`deadline_ms must be a positive integer`). The 180 s default is MCP-front-end-only. The source accepted an absent deadline per `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json`; registered as D-24; parity row `uds16_deadline_gate_and_default` is `fixed`. |
| RD-25 | **Approval on by default against a distinct secret.** `requires_approval_token` defaults to true (a deliberate tightening over the source's false per `fixtures/kimicu-0.7.10/uds/approval-policy.json`) and is compared in constant time against a distinct 0600 `~/Library/Application Support/AntonCU/runtime.approval` secret (36-byte UUID, mirroring the source `approvalTokenPath`; distinct from `runtime.token`; never logged, echoed or fixtured). The exempt set is `list_apps` and `get_app_state`; `get_window_state` requires the token. Registered as D-25; parity row `uds25_approval_policy` is `fixed`. |
| RD-26 | **Swift line-budget goal and O-14 layout (extension).** The ~3,000-line Swift target (RD-3, O-10) is a design goal tracked in review — not a hard gate, and not asserted by tests or CI (updated 2026-12-20). It covers production Swift sources only: `apps/AntonCU/Sources/**/*.swift` and `apps/AntonCU/Packages/ShellKit/Sources/**/*.swift` (tests excluded). The RE6 O-14 layout lands `apps/AntonCU/project.yml`, the local `Packages/ShellKit` package, `Sources/AntonCU/Resources/Localizable.xcstrings` and the two test runs; RE9's release path runs the pinned XcodeGen 2.49.1 archive in `release.yml` `build-sign` (O-14 closed), while the merge gate still runs the SwiftPM test invocations. |
| RD-27 | **Golden-host drift (macOS 27.4 / build 26D5036g).** The capture/golden host has drifted from RD-20's adopted macOS 27.3 (build 26C60) to macOS 27.4 (build 26D5036g) on the same arm64 host; accepted evidence `docs/spikes/25-golden-host-drift.md` (2026-12-23). Structural goldens are green on the drifted host (fixtures verify, ShellKit tests, representative AX/screenshot/recording structural tests) and no fixture re-capture was needed (`fixtures/kimicu-0.7.10/manifest.json` and the pinned binary SHA-256 are unchanged). The macOS 14 deployment floor is unchanged; the TCC/permission path (RD-21/RD-22) is unchanged and unaffected; real-AX conformance remains the planned `tcc-integration` lane (`OPEN-7`), not the default gate (superseded 2026-12-27: the `tcc-integration` job now exists in `.github/workflows/ci.yml`; superseded 2026-12-28: the lane is green on `main` CI run `52227710399` on `edfed53` (PR #39 squash `edfed53`), pre-merge validation run `52222684623` on branch head `c9bb2b9`; `OPEN-7` closed; it remains not the default gate). |
| RD-28 | **Single-lease mutual exclusion across lease kinds.** Recording and maintenance share one `activity.lease` carrying `kind` under `<state_dir>/upgrade-activity/`, published atomically via a private temp file, a held exclusive advisory lock and a hard link; a stale owner is reclaimed only while the reclaimer holds the exclusive lock on the stale lease inode and re-verifies that the path still names that inode. The two-file check-then-publish scheme is rejected because concurrent recording and maintenance acquirers could both win; one lease makes cross-kind exclusion atomic. Registered as D-31; regression test `test_fence_cross_kind_concurrent_acquire_has_one_winner`; parity row `up07_update_fenced_by_activity` remains `match`. |
| RD-29 | **Input seam — U-31 Electron `set_value` (`electron_clear`/`electron_type`).** The source staged Clear→Type closure body (`0x100399bbc`) and its event bytes are unrecovered (`docs/spikes/26-input-seam-recovery.md` §1; fixture `input/set-value-electron.json` records no Electron trace). The target wires `electron_clear`/`electron_type` to the recovered pid-scoped background keyboard primitives (Cmd+A then Delete for clear; Unicode text injection for type) with no activation, global post, HID or cursor warp, preserving the staged Clear→Type order, the legacy `ANTON_CU_SET_VALUE_AXWRITE_FIRST=0` path, readback verification and the pinned timing constants. Rejected option: fabricate unrecovered closure/event bytes. Registered as D-32; parity row `in10_set_value_electron_path` is `fixed`. |
| RD-30 | **Input seam — U-33 `drag` synthetic fallback (`post_bg_drag_outlined`).** The source `bgDrag`/`dragEventSpecs` field bytes and interpolation schedule are unrecovered (`docs/spikes/26-input-seam-recovery.md` §2; fixture `input/drag-synthetic.json` pins one NSEvent sequence). The target freezes the fixture-pinned pid-scoped mouse sequence (left down, interpolated dragged moves, left up; button 0, click-state 1), forwards `hold_ms`/`step_ms`, defaults `steps` to 10, and keeps the SkyLight gate, balanced activation and pid-scoped-only delivery. Rejected option: fabricate unrecovered event bytes or claim field-level parity from a single trace. Registered as D-33; parity row `in16_drag_synthetic_fallback` is `fixed`. |
| RD-31 | **Input seam — U-51 `secondary_action` (`native_sheet_blocked`/`observe_open_menu`/`pending_guard`).** The source `NativeSheetContext.inspect`/`observeOpenMenu` internals and the semantic-menu pending-guard operation payload are unrecovered (`docs/spikes/26-input-seam-recovery.md` §3; fixture `input/secondary-action-menu.json` keeps `inspect_body: null` and `observe_open_menu_body: null`). The target uses the recovered predicates — target/host window `AXSheets` state, cached snapshot `AXMenu` role, `Operation::Other` pending guard — returns `Some(bool)` from the production seam in both observation paths, and keeps the exact strings, the 5-observe/4×80 ms poll and the `unverifiable` outcome. Rejected option: fabricate the unrecovered predicate internals or message literals. Registered as D-34; parity row `in12_secondary_action_menu` is `fixed`. |
| RD-32 | **Input seam — U-52 `paste` (`write_clipboard_for_format` and renderer preparation).** The source pasteboard type map for `md`/`html`, the html byte-safe limit and the `pastePreparationIsBound`/`completeRendererPreparation`/`SyntheticActivation.begin` bodies are unrecovered (`docs/spikes/26-input-seam-recovery.md` §4; fixture `input/paste-refusals.json`). The target keeps `text` on `NSPasteboardTypeString`, returns typed `PlatformError::Unavailable` for `md`/`html`/unknown formats without writing, wires the frozen unbound-focus-preparation contract (`preparation_is_bound=false`, `begin_activation=false`, no-op preparation), and preserves the allow-list, refusal strings, depth-64 `AXWebArea` gate and delivery transaction. Rejected option: fabricate the pasteboard UTI map or activation bytes from a single literal/symbol names. Registered as D-35; parity row `in13_paste_precedence_and_format` is `fixed`. |
| RD-33 | **Input seam — U-53 `drag_paths` stroke delivery (`system_deliver_stroke`).** The source `bgDragPaths` engine body and event-level trace are unrecovered (`docs/spikes/26-input-seam-recovery.md` §5; fixture `input/drag-paths-stroke.json` has `event_level_trace: null`). The target freezes the schema-level stroke contract over pid-scoped delivery — one left mouse-down, one dragged move per supplied waypoint in order (intermediate dwell at least 35 ms), one left mouse-up — forwarding `hold_ms`/`step_ms`/`steps`, preserving every waypoint, keeping full preflight, anchor freshness 2.0 s, cursor guard default on, non-rolled-back mid-batch abort and `paths[i]: ` prefixes. Rejected option: fabricate an unrecovered CGEvents/NSEvents byte stream or timing constants. Registered as D-36; parity row `in17_drag_paths_cursor_guard` is `fixed`. |
| RD-34 | **CI workflow change — the self-hosted `tcc-integration` lane.** `.github/workflows/ci.yml` gains one job, `tcc-integration` (RE12 `RT155`; the completion plan's only new CI job): `runs-on: anton-tcc-arm64` (the self-hosted arm64 macOS runner, the one self-hosted exception), non-PR only (`if: github.event_name != 'pull_request'`, so `push` to `main` and `workflow_dispatch`), and deliberately outside the merge gate — not a `needs:` of `gate`, not read by the aggregator, not a required context, no `continue-on-error`, and no trigger-level `paths:` filter. It is release-blocking through `docs/CI-AND-RELEASE.md` §8, not a merge gate. Sanctioned by `docs/CI-AND-RELEASE.md` §2.1, §3.1 and §4.3 (the one self-hosted exception; a job-level `if:` on a non-gate job); recorded per §4.4 (a `.github/workflows/` change needs an RD and a reviewer note in the PR). Until `RT155` lands there is still no `tcc-integration` job in `ci.yml` and no runner registered (`OPEN-7`). Superseded 2026-12-27: the `tcc-integration` job (`TCC integration`, steps T0–T7) now exists in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and the self-hosted runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner v2.339.1 at `/Users/mark/actions-runner`, LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) is registered and verified online on the arm64 macOS 27.4 host (`docs/runbooks/permissions-and-tcc.md` §1d). Superseded 2026-12-28: the lane is green on `main` — CI run `52227710399` (push, head `edfed53`, PR #39 squash `edfed53`) has `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` all success (steps T0–T7); pre-merge validation run `52222684623` (`workflow_dispatch`, branch head `c9bb2b9`) was green including the lane. `OPEN-7` is closed and `O-13` is resolved. The rationale and the release-blocking, not-a-merge-gate posture are unchanged. |
| RD-35 | **`screenshots_for` capture-error propagation.** The source 0.7.10 swallows `CaptureError`: the primary capture goes through optional `BoundedScreenshot?` and the per-window loop skips the nil result (`docs/re/notes/get-app-state.md:141-148,218`; `docs/re/pdg/get-app-state.c:3978` is the function's only `swift_errorRelease`), so the renderer prints `- screenshot: none — no image attached` and no `error` or `screenshot_error_code` is written. The target diverges: a primary `Err` or an extra-window `Err` makes `screenshots_for` return `Result::failure(error.to_string())` (`ok:false`, defaults plus `error`), with no silent swallow. Capture stops at the first failing window, mirroring `capture_extras` on a non-timeout error. `CaptureError` Display stays verbatim (`Message`/`Crop`); `PermissionDenied` prints `"screen recording permission denied"`. No `error_code`, `screenshot_error_code` or recovery is invented. A failure publishes no snapshot. The 10 s cap partial-success break and the ≤ 3 extras limit stay unchanged. Rationale: a hidden capture failure reports apparent success with missing images, and typed failure matches the capture/readback mapping (`capture_primary`, `capture_extras`, `readback_capture`) and `docs/DESIGN.md:665` ("No fallback; report typed failure"). Rejected option: keep the source swallow-to-nil behaviour, rejected because it hides real failures. Registered as D-38; parity row `Shot/attachment` (`shot09`) is `fixed`; unit tests `test_get_app_state_screenshots_for_capture_seam_ok_and_error_paths`, `test_get_app_state_screenshots_for_message_error_uses_display_text`, `test_get_app_state_screenshots_for_crop_error_uses_display_text`, `test_get_app_state_screenshots_for_permission_denied_uses_display_text`, `test_get_app_state_full_mode_primary_capture_failure_returns_failure_without_publish`, `test_get_app_state_full_mode_extra_capture_failure_returns_failure_without_publish`, `test_get_app_state_image_mode_capture_failure_returns_failure`. |
| RD-36 | **`list_apps` usage metadata (`include_usage` / `sort_by_usage`).** The 0.7.10 symbol table proves both flags exist: `ToolRouter.listApps(_: Data, installedAppURLs: () -> [URL], usageMetadata: (URL) -> AppUsageMetadata?) -> ListAppsResult` with `usage #1 (for: URL?, entry: inout AppEntry)` and the `closure #5 (AppEntry, AppEntry) -> Bool` sort comparator (`docs/re/data/sym-addr-demangled-all.txt:6306-6310`); `AppUsageCatalog.metadata(at: URL) -> AppUsageMetadata?` (`:8198-8203`); `AppUsageMetadata {lastUsedDate: Date?, useCount: Int?}` (`:8891-8904`); `AppEntry.last_used_date: String?` and `AppEntry.use_count: Int?` (`:15422-15464`); `ListAppsArgs.init(running_only:include_usage:sort_by_usage:)` (`:7137-7155`). The target implements both flags over a read-only seam: `cu-core::platform::AppUsage {last_used_date: Option<String>, use_count: Option<i64>}` and the default `ProcessAndWindows::app_usage(bundle_id)` seam (`None` keeps non-macOS and test implementations compiling); `AppEntry` adds `last_used_date` and `use_count` with `#[serde(default, skip_serializing_if = "Option::is_none")]`, so an entry without usage serialises the old four keys byte-identically. `cu-macos` resolves the bundle (running app `NSRunningApplication.bundleURL` first, else the installed roots) and reads `kMDItemLastUsedDate` / `kMDItemUseCount` synchronously through `NSMetadataItem` behind the injectable `UsageMetadataSource` trait (no network, no subprocess, read-only). Missing bundle, missing attribute or unavailable Spotlight returns `None`, and the keys stay omitted ("when available"). `include_usage=true` calls `app_usage` once per entry and stamps the present fields; omitted or `false` never calls the seam. The source `last_used_date` string format is unrecovered because the symbol evidence stores a `Date?` in `AppUsageMetadata` and a `String?` in `AppEntry`; the target formats **ISO 8601 UTC with seconds precision** (for example `2026-12-27T12:34:56Z`) in the `cu-macos` seam, so reverse lexicographic string order is chronological. `sort_by_usage=true` with `include_usage=true` sorts with a stable comparator: any entry with at least one usage field before entries with none; then `use_count` descending with `Some` before `None`; then `last_used_date` descending with `Some` before `None`; a full tie returns `Ordering::Equal` so the platform name and bundle-id order stays. `sort_by_usage=true` without `include_usage` is a no-op that keeps the default order and reads no usage metadata, because no source error string exists for that combination. Rejected options: a `mdfind`/`mdls` subprocess (slower, textual, not the source shape), and a bad-args error for `sort_by_usage` without `include_usage` (no recovered string). The live description is the byte oracle (`crates/cu-core/src/tools/descriptions.rs:13`; `fixtures/kimicu-0.7.10/tools/schema-descriptions.json:171`) and does not change; the `PARITY.md` `list_apps` row carries the flags and this decision; unit tests cover the core seam (`crates/cu-core/src/tools/tests.rs`, `crates/cu-core/src/platform/tests.rs`) and the macOS seam (`crates/cu-macos/src/apps/tests.rs`). |
| RD-37 | **AX framework inspection.** Electron/CEF classification is framework-first, mirroring the recovered source signature `AXTree.inspectBundleFrameworks(_:inspectCEF:inspectElectron:directoryEntries:bundleIdentifier:)` (`0x100036524`, `docs/re/data/sym-addr-demangled-all.txt:27114`) and `MacCapture.AppFrameworks.inspect(_:directoryEntries:bundleIdentifier:)` (`0x10010bd90`, `docs/re/data/sym-addr-demangled.txt:239-251`). The pure `cu-macos::ax::chromium::inspect_bundle_frameworks` takes injected `directory_entries` and `bundle_identifier` closures and reads `<bundle>/Contents/Frameworks` for the exact entry names `Electron Framework.framework` (`is_electron`) and `Chromium Embedded Framework.framework` (`has_cef`); a missing bundle URL or unreadable listing returns both false with `available: false`. `BundleInfoSource` is the injectable host seam (`bundle_url`, `directory_entries`, `bundle_identifier`) over `NSRunningApplication::bundleURL`, `std::fs::read_dir` and `NSBundle::bundleWithPath`, and the shared `classify_app_pid` helper wires the same pid-to-classification path into `LiveObservation::classify_app`/`capture_snapshot`, `input/set_value`, `input/type_text` and `input/scroll` so observation flags and input routing agree. When inspection is available, its `is_electron`/`has_cef` results are authoritative and the marker heuristics are not merged with a logical OR; only when inspection is unavailable does the mac layer fall back to `classify_app_label` (`ELECTRON_MARKERS`, `CEF_BUNDLE_MARKERS`), because the fixture apps carry no real `.app` bundles and the label seam exposes only bundle id and localized name. `has_chromium_input_surface = is_electron \|\| has_cef \|\| browser_bundle_matches(bundle_id)` keeps the recovered `isChromiumBrowserBundle` (`0x100045d24`) bundle-id evidence; the display-name marker stays as the documented approximation. The source's exact fallback order and the source use of the `bundleIdentifier` closure are unrecovered (no decompiled note exists); the target records its chosen fallback order and invents no bytes. Fixture `fixtures/kimicu-0.7.10/ax/bundle-frameworks.json` (manifest row `ax10`); tests `-P functional: ax::ax10_bundle_frameworks` and `crates/cu-macos/src/ax/chromium/tests.rs`. |
| RD-38 | **Clipboard — non-text refusal and pending restore (U-32 `in14`; U-52 `in13`).** The source `ClipboardTransaction` snapshots all pasteboard item dictionaries (`previousItems: [[NSPasteboardType: Data]]`), can inherit a pending snapshot across back-to-back pastes (`PendingClipboardRestorationRegistry.inheritedPrevious(for:currentGeneration:)`), and restores at shutdown only when the board change count is unchanged (`restoreAllIfUnchanged()`; `docs/re/notes/p4-paste-helpers.md:56-99`; the exact changeCount capture point and `finish` false condition are unrecovered). The target stores only plain text (`ClipboardState { text, generation }`, `crates/cu-macos/src/input/paste_deliver.rs:66-73`) and refuses a paste with typed `PlatformError::Unavailable` before any write when the board carries any non-text type (`pasteboard_is_plain_text_only`, `crates/cu-macos/src/ffi.rs:1899-1906`), so it never clears a clipboard it cannot restore; write/post failure still restores immediately, and a successful post registers the saved snapshot for the shutdown restore, which now runs through the `cu-service` lifecycle `ClipboardRestoreHook` (`crates/cu-service/src/lifecycle.rs`, registered in `crates/cu-service/src/main.rs`) and restores only when the board generation is unchanged. Non-text full-pasteboard preservation/restore remains a frozen target-only safety divergence, and `inheritedPrevious` chain-inheritance is not implemented (back-to-back pastes keep separate pending entries). Rejected option: guessing pasteboard UTI/data maps, retaining arbitrary clipboard payloads, or clearing an unsnapshottable non-text board. Registered as D-39; unit tests `test_paste_deliver_shutdown_restore_with_restores_unchanged_and_skips_changed`, `test_paste_deliver_shutdown_restore_with_none_generation_matches_none_expectation`, `test_paste_deliver_shutdown_restore_with_empty_registry_returns_default`, `test_lifecycle_clipboard_restore_hook_restores_unchanged_entry`, `test_lifecycle_clipboard_restore_hook_skips_changed_board`. |
| RD-39 | **Preview route 07 stack limit and timings (Gap 55; `ui07`; `PARITY.md:519`).** The source preview `limit`, first-frame-timeout and idle-dismissal fields have no recovered values (`docs/source-inventory.md:719`; `docs/re/data/rea-dispatch.json`), so no source bytes are invented. The target freezes its own values. Refresh is **1 Hz while visible** and is implemented in the shell: `PreviewModel` (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewWindow.swift`; refresh loop and default sleeper in `Preview/PreviewRefresh.swift`) fetches `preview.get` once on open, then once per second while visible, through the injected `refreshInterval` and `refreshSleep` seam; it stops on `preview-close` or hide (the loop task is cancelled and the frames are dropped) and while `unavailable` renders, including a transport error. `preview-retry` is the only way back: it issues one fetch and resumes the loop only when the reply is not `unavailable`; `preview-retry-paused` stays one-shot. Stack cap **3** with a **4 px** inter-preview gap, where a fourth request replaces the oldest, are the frozen design values for a future multi-preview stack (`docs/ui/UI-GEOMETRY.md` §6.2, §10); v1 renders one floating preview with the paused card inside it (`UI-D-13` non-goal) and the shell does not stack. **No first-frame timeout**: the state is driven solely by the service reply — `waiting` until a decodable live frame arrives, `unavailable` on an undecodable frame or a transport error. **No idle dismissal timer**: dismissal is `preview-close` or hide. The eight control ids and states are unchanged. Rejected options: invent source `limit`/timeout values or add a background poll. Shell tests: `PreviewRefreshLoopTests`, `PreviewRefreshRetryTests`, `PreviewRouteTests`, `PreviewLifecycleReviewTests`. |
| RD-40 | **`permissions.guide` grant-scope visibility — accepted public-API constraint (Q15; `ui13`; `up09`; `DESIGN.md:448,787`).** The public TCC trust probes used without prompting — `AXIsProcessTrustedWithOptions` with `kAXTrustedCheckOptionPrompt: false` (Accessibility) and `CGPreflightScreenCaptureAccess` (Screen Recording) — return only a Boolean grant state and do not report whether a grant came from per-app Choose App scoping (macOS 27.3+ System & App Protection Override) or the broad machine-wide override; no supported public API exposes the scope, and TCC.db, `tccutil`, `sudo` and private/SPI APIs are out of bounds. The target therefore keeps `permissions.guide` at `{ok, variant, pane, permissions}`: `variant` is `legacy_accessibility` below macOS 27.3 and `system_app_protection_override` on 27.3+; `pane` is `accessibility` (legacy) or `system_app_protection_override` (27.3+, Q15 re-resolved 2026-12-31 with the modern extension URL, `override_pane_verified: true`; `privacy_and_security_root` only as fallback); no scope field, scope-probe API or new admin op is added and `admin_version` stays 1; the guide instructs `+` → **Choose App** for the signed Anton-CU app and never instructs, requests, requires or relies on **Bypass System Protections** (RD-21, RD-22). Scope visibility remains a documented accepted limitation. Rejected option: private TCC queries or inferring scope from pane state. |
| RD-41 | **CI job trim (2026-12-27).** The rustdoc (`cargo doc`) step and the optional `core-linux` job are removed from `.github/workflows/ci.yml` by owner decision. Rationale: the repository has no docs gates and rustdoc correctness stays a review matter; the `core-linux` job was `continue-on-error`, not a `needs:` of `gate`, failing on a Linux-only assertion (no signal) while Linux/Windows apps are out of scope. What changes: `ci.yml` jobs become `lint`, `test`, `swift`, `ui-registry` and `gate`; no required check changes (branch protection stays exactly `Gate success`), no coverage floor, `deny.toml` or exclusion-regex change, and `cargo deny`/`machete`/MSRV/clippy/fmt are unchanged. What is lost: the informational Linux portability signal for `cu-core` and the rustdoc-warning check (a future cross-platform lane adds its own). Recorded per `docs/CI-AND-RELEASE.md` §4.4 (a `.github/workflows/` change needs an RD and a reviewer note in the PR). |
| RD-42 | **`describe_node` exact format frozen as the documented heuristic.** The 0.7.10 `AXTree.AxSnapshot.describe` output format (`0x100066604`) is unrecovered; fixture `fixtures/kimicu-0.7.10/ax/render-node-page.json` records `describe()` as out of scope. The target freezes the current documented heuristic in `crates/cu-macos/src/ax/traverse.rs`: the first non-empty of `title`, `description` and `value` renders as `ROLE "<text>"`, otherwise `ROLE`, with the role falling back to `AXUnknown` when absent or empty. No source byte is invented; a later audit that recovers the source format supersedes this decision. |

The three letter-suffixed ids are additions; no id was renumbered. RD-12 to RD-19 are appended after RD-11, RD-20 to RD-23 after RD-19, RD-24 to RD-25 after RD-23, RD-26 after RD-25, and RD-27 to RD-33 after RD-26 (`RD-27`/`RD-28` and the five input-seam contracts `RD-29`…`RD-33` added by RE10 `RT143`/`RT101`); no existing id was renumbered or reused. RD-34 to RD-42 are appended after RD-33 and all minted: RD-34 is the `tcc-integration` workflow change recorded by RE12 `RT155`; RD-35 is minted by RE12 `RT151` (`screenshots_for` capture-error propagation); RD-36 is minted by RE12 `RT152` (`list_apps` usage metadata); RD-37 is minted by RE12 `RT153` (AX framework inspection); RD-38 is minted by RE12 `RT154` (clipboard non-text refusal and pending restore); RD-39 is minted by RE12 `RT154` (preview route 07 refresh, stack and timing targets); RD-40 is minted by RE12 `RT154` (`permissions.guide` grant-scope visibility — accepted public-API constraint); RD-41 is the 2026-12-27 CI job trim, which removes the rustdoc (`cargo doc`) step and the optional `core-linux` job from `.github/workflows/ci.yml` (recorded per `docs/CI-AND-RELEASE.md` §4.4; `ci.yml` jobs become `lint`, `test`, `swift`, `ui-registry`, `gate`); RD-42 is the `describe_node` exact-format heuristic, frozen by RE12 `RT153` because the source format is unrecovered (`crates/cu-macos/src/ax/traverse.rs`). Historical note (CI-1, 2026-12-16): the Swift line-budget scans excluded the gitignored `apps/AntonCU/.build/` tree with `-not -path '*/.build/*'`; the scans were removed on 2026-12-20 when the budget became a design goal (RD-26).

### 1.2 Quality attributes and trade-offs

| Attribute | Design response | Trade-off accepted |
|---|---|---|
| Local-only containment | One AF_UNIX plane, signature-checked peers, no TCP or loopback listener, no telemetry, one egress path | No cross-machine control and no hosted convenience |
| Cursor safety | Post to a pid only; never move the real pointer | Some apps ignore synthetic pid events; those calls report `unverifiable` instead of falling back to unsafe global input |
| Boundedness | Node, depth, byte, time, frame, backoff and deadline budgets are core constants | Deep or huge trees truncate and require paging |
| Correctness under agents | Snapshot binding, page lease, pinning, typed errors, verified effects | Agents must re-observe rather than reuse stale indices |
| Thin presentation | Swift speaks only UDS and draws | A new UI surface needs a service capability, not a Swift shortcut |
| Portability | `cu-core` has no platform types; `cu-macos` implements traits | One extra crate boundary and trait indirection |
| Changeability | Small crates, one engine, one protocol, frozen names | No per-surface protocols or bespoke front-end shortcuts |

## 2. System context

Anton-CU runs on one Mac for one logged-in user. The trust boundary is the machine plus the user's TCC grants (`docs/ANTON-CU-DESIGN-AND-FLOW.md:142`). No remote actor exists.

| Actor or system | Role | Trust |
|---|---|---|
| Local user | Grants TCC permissions, toggles desktop access, starts and stops recording, asks for updates | The authority |
| macOS TCC and window server | Accessibility, Screen Recording, input delivery, capture | OS-enforced |
| Local agent host | An MCP host or a direct UDS client that calls tools | Admitted by socket, token and signature policy |
| GitHub Releases | Release assets plus checksum and signature files | Untrusted transport; every asset is verified before use |
| Anton-CU | Menu-bar shell plus per-user service | Signed Anton-CU bundle |

Three context rules are absolute:

1. Nothing listens beyond the user's Unix socket: there is no TCP listener, no loopback listener and no Mach service (RD-2, RD-7). The workspace's only direct `TcpStream` is the user-initiated probe to the service's own `safaridriver` child (§7.2); the only other network client is the user-initiated GitHub Releases HTTPS download via `ureq` in `cu-service::update` (RD-9). The excluded browser bridge is the only component that would ever have used loopback, and it is not built (RD-10).
2. Every observation, input and recording path is local. No event, screenshot, tree, keystroke or recording leaves the machine (RD-7).
3. The only egress is a user-initiated HTTPS download of release assets, verified before use (RD-9).

The source's process model was one binary in two roles — accessory app and per-user daemon — with XPC and UDS entry points converging on one handler (`docs/source-inventory.md:447,451,454`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:110-136`). Anton-CU keeps that shape: one binary, the roles `service` and `mcp`, one UDS entry point.

Figure: `docs/diagrams/01-context.mmd`.

## 3. Planes and containers

| Container | Process | Language | Owns | Talks to |
|---|---|---|---|---|
| `AntonCU.app` shell | One `LSUIElement` app | Swift, SwiftUI/AppKit | Menu-bar item, panel route stack, onboarding card, guide panel, HUD, operation preview, update UI | UDS client |
| `anton-cu service` | Per-user launch agent process | Rust (`cu-service`, `cu-core`, `cu-macos`) | UDS server, admission, tool engine, observation store, recording controller, update engine | UDS server, platform layer, state directory |
| `anton-cu mcp` | Separate invocation, one per agent host | Rust, same binary | JSON-RPC 2.0 line-delimited stdio, MCP tool surface, UDS client session | Agent host on stdio, service over UDS |
| Platform layer | Linked into the service | Rust FFI over macOS frameworks | AX, ScreenCaptureKit, input, TCC, launch and activation, code-signing, paths | macOS |

The browser bridge is not a container. It is a route seam in the shell (RD-10).

**Why one plane.** The original ran XPC for trusted clients and UDS for agents, with the same handler behind both (`docs/source-inventory.md:199-200`). Two transports meant two peer models, two lifecycle models and two test surfaces. RD-2 collapses them: shell, MCP front-end and local agents all use `ANTON-CU-UDS-1`. The trusted-client distinction survives as signature policy and as the admin tier (RD-4A), not as a second transport.

**Container lifecycle.**

- The app registers the per-user launch agent; the agent starts the service at load and restarts it after an abnormal exit (RD-2A). The service binds `~/Library/Application Support/AntonCU/runtime.sock` with mode 0600 and creates or reads `runtime.token` with mode 0600 (`docs/source-inventory.md:462`).
- The service runs a 15 s watchdog: it checks the listen fd and the socket path and rebinds when the fd is invalid or the path is missing or replaced. Rebind backoff is `min(0.5 * 2^retry, 30) s` (`docs/source-inventory.md:51-52`). Status is `stopped`, `rebinding` or `listening` (`docs/source-inventory.md:53`).
- The shell connects lazily on panel open, HUD action or preview; it reconnects with bounded backoff. It runs no background poll while the panel is closed.
- The MCP front-end connects on the first tool call, keeps one session for the process lifetime, and exits on stdin EOF (`docs/ANTON-CU-DESIGN-AND-FLOW.md:272-277`).
- No container binds a TCP or loopback port; the only listener is the AF_UNIX socket. The only workspace `TcpStream` is the user-initiated probe to the service's own `safaridriver` child (§7.2); the only other network client is the user-initiated GitHub Releases HTTPS download via `ureq` in `cu-service::update` (RD-9). This is a review rule and a static gate, not a runtime option (RD-7).

**Why the service owns the bind.** XPC's on-demand start disappears with XPC. The alternatives were launchd socket activation or a service that binds itself. RD-2A chooses the latter: the bind, chmod, watchdog and rebind logic stay one code path in Rust, are testable on all three platforms, and do not depend on launchd-specific socket semantics. The cost is a resident per-user daemon started at login, which is the same trust and footprint class as the original.

Figure: `docs/diagrams/02-containers.mmd`.

## 4. Component map

### 4.1 Crates and dependency rules

| Crate | Modules | Owns | Must not |
|---|---|---|---|
| `crates/cu-core` | `protocol`, `wire`, `uds`, `tools`, `observation`, `platform`, `session`, `pending`, `menuowners`, `admission`, `record`, `update`, `agentconfig`, `result`, `error`, `clock`, `paths`, `access` | Wire types and the frame/connection state machine in `cu-core::uds` (generic over `Read` + `Write`), the platform seam (`platform`: six core traits plus `ObservationProvider`), 21-tool catalog/schemas/alias map under `cu-core::tools`, session and pending state, menu-owner tokens, admission gate, cancellation tokens, observation model/bounds/snapshots/page lease/binding under `cu-core::observation`, recording pipeline, agent MCP configuration journal, ownership classification and adapters, the pure update engine under `cu-core::update` (check, verify with `minisign-verify`, apply state machine, state schemas, `ANTON_CU_UPDATE_*` env, activity fence), typed results and errors | Depend on `cu-macos`, link AppKit, AX, ScreenCaptureKit, Security, any macOS type, or add a network client |
| `crates/cu-macos` | `ax`, `capture`, `input`, `skylight`, `ctxmenu`, `apps`, `windows`, `permissions`, `webdriver`, `safari_automation`, `launchd`, `lock`, `lease`, `signals`, `codesign`, `record`, `agentconfig`, `paths` | AX reads and traversal, ScreenCaptureKit and JPEG encode, mask rules, `CGEventPostToPid`, SkyLight loading, app and window resolution, TCC probes, the Safari plist writer and Full Disk Access probe, the user-initiated safaridriver probe, agent registration, agent-host paths and CLI detection (Claude Code, Codex, Gemini, Kimi Code), peer audit token and SecCode validation, the lease descriptor identity check, advisory `flock` and process start time helpers (`codesign` and `lease` are safe wrappers over the single `ffi.rs` module, RS-7) | Expose macOS types across its public API except through core traits and opaque handles |
| `crates/cu-service` | `main`, `server`, `dispatch`, `watchdog`, `lifecycle`, `bootstrap`, `handlers`, `admin`, `recording`, `update`, `mcp` | The `anton-cu` binary (`service`, `mcp`, `update`), accept loop, connection lifecycle over `cu-core::uds`, deadlines and cancellation, 21 handlers, admin messages (`settings.get`/`settings.set`, `update.check`/`update.prepare`), recording controller with the recording activity lease, update composition (`GitHubReleases` over the only `ureq` client, `UpdateManager`, `MacUpdatePlatform`, the short-lived `anton-cu update` helper), MCP stdio loop | Put engine logic in the shell or a second protocol |
| `apps/AntonCU` | `App`, `StatusItem`, `Panel`, `Routes`, `Onboarding`, `Permissions` (guide panel, Settings tracker, drag source), `HUD`, `Preview`, `UDSClient` | Menu-bar access, route stack, onboarding card, guide panel, HUD, preview, drawing, local view state | Decide tool behaviour, parse snapshots, hold permissions state as truth, or write the state directory |

Dependency direction is one-way:

```
apps/AntonCU  --ANTON-CU-UDS-1-->  crates/cu-service
                                     |-- crates/cu-core
                                     |-- crates/cu-macos
                                            |-- crates/cu-core
```

`cu-core` is the contract both sides of the platform seam share. `cu-macos` implements core traits. `cu-service` composes them. The Swift app depends on neither Rust crate; its only contract is the protocol (RD-1, RD-3).

### 4.2 Engine pipeline

Every surface converges on one engine (`docs/ANTON-CU-DESIGN-AND-FLOW.md:359-374`):

1. **Context entry** — parse arguments and caller context, build the cancellation token and deadline.
2. **Router entry** — cancellation check, desktop-access gate, recording and activity wrapper.
3. **Admission gate** — one execution at a time; drain maintenance at depth zero; cancellation checked before dispatch (`docs/source-inventory.md:92-96`).
4. **Dispatch** — per-tool handler selected by the frozen tag order, not the catalog order (`docs/source-inventory.md:195-200`).
5. **Handler** — observation, activation or input through `cu-core` contracts and `cu-macos` traits.
6. **Result** — `ok`, `verified`, `effect`, `verification_required`, `error_code` (`docs/source-inventory.md:258-262`).

The pipeline is identical for UDS `invoke` and for the MCP front-end; both are UDS clients after RD-2/RD-4. There is no second engine and no direct engine call from Swift.

**Admin tier (RD-4A).** `admin` messages are routed by the dispatcher but do not enter the 21-tool catalog. They carry `type: "admin"`, `op`, `id`, `session_id` and `args`, and reuse the response envelope. The ops are frozen here (17): `status.get`, `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `mcp.safari.enable`, `recording.start`, `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare`. The shell routes launch-at-login and menu-bar-icon writes through `settings.set`; the `Use Safari MCP` toggle routes through `mcp.safari.set` (RD-15) and the Safari write through `mcp.safari.enable` (RD-16); it never writes service state directly (RD-3). Admin ops are refused for peers that do not match the Anton-CU app identity, so a local agent cannot toggle desktop access, reconfigure another agent, start a recording, or drive an update even after it is admitted for tools. The admin surface has its own version field, `admin_version: 1`; adding an op is additive. The service caches agent detection per host home, so `status.get` and `mcp.safari.get` do not respawn host CLIs; `mcp.safari.set` refreshes and invalidates that cache, and `status.get {refresh_agents:true}` / `mcp.safari.get {refresh:true}` force a fresh detection (the Agents route's rescan uses it). `settings.get` returns the effective `{ok, launch_at_login, menu_bar_icon, recording_limit_s}` without writing an absent file; `settings.set` accepts a non-empty partial update of `launch_at_login`/`menu_bar_icon`, preserves `recording_limit_s` and the envelope `version`, and refuses unknown keys or a malformed file with `invalid_request`. `update.check` and `update.prepare` drive the user-initiated trust chain and return the typed update errors; the short-lived `anton-cu update` helper (spawned by the third UI press) is fenced by the recording/maintenance activity lease and by the inherited maintenance descriptor (`ANTON_CU_RECORDING_MAINTENANCE_FD`), so a live recording or in-flight operation blocks apply with `update_blocked_recording` / `update_blocked_operation` (RD-9; RT93/RT94/RT129). `preview.get` serves the memory-only `PreviewStore`: while a recording session is live, the `RecordingCoordinator` feeds the connection-shared store through the platform capture seam — one display frame at start and at 1 Hz while live, capped so the base64 reply fits the 8 MiB body cap, cleared on every stop path — and the server uses the coordinator's store when a coordinator exists (RT150).

**Peer and binding gates.** The accept loop runs `cu-macos::codesign` (a safe wrapper over the
`ffi.rs` bindings, RS-7) and stores the derived `PeerTier` (`Admin` or `Tool`) on the connection.
The dispatcher checks `peer_tier == Admin` at the `type:"admin"` boundary before op routing; an
admin refusal carries `error_code:"unauthorized"`. Input handlers call `BindingContext` and
`deliver_indexed_action` before delivery: a stale or foreign binding returns the byte-exact
120-byte `STALE_BINDING_ERROR` with no delivery call, and only calls supplying `snapshot_id`,
`index` or `screenshot_id` are bound (`window_id`-only calls keep live-window validation).

### 4.3 Presentation shell

The shell has six drawing components and one transport component:

| Component | Responsibility |
|---|---|
| `StatusItem` | `NSStatusItem` template status item in the `NSStatusItem` + `NSPanel` host; a click opens the panel, there is no dropdown menu (`docs/ANTON-CU-DESIGN-AND-FLOW.md:286`) |
| `Panel` | Compact self-sizing `NSPanel` with a route stack, back button and per-route height |
| `Routes` | The nine surfaces below; no route holds business state beyond presentation |
| `Onboarding` | Floating permission card (first-run; never opens System Settings) and the non-activating guide panel docked beneath System Settings; Accessibility → Screen Recording → Done; two-step finish |
| `HUD` | Draggable, non-activating recording pill with elapsed timer, Stop and Discard |
| `Preview` | Floating operation preview: waiting, live, unavailable |
| `UDSClient` | One actor: connect, handshake, request correlation, response decode, reconnect with backoff |

The nine UI surfaces (six panel routes and three floating surfaces) and their frozen route identity (`mockups/README.md:63-71`, `docs/source-inventory.md:490-500`):

| # | Route | Purpose | Backend |
|---|---|---|---|
| 01 | `01-panel-dashboard` | Computer apps and Browser bridge rows, `Use Safari MCP` toggle with per-agent status (Claude Code, Codex, Gemini, Kimi Code), Safari automation status with a user-initiated check, the Restart-Safari dialog, permission row, version and update state | `status.get`, `update.check`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `mcp.safari.enable` |
| 02 | `02-computer-apps` | Desktop-access toggle, permission status rows including Full Disk Access, capability list | `desktop_access.set`, `permissions.ensure`, `permissions.guide` (used on macOS 27.3+ to resolve the pane for `open-accessibility-settings`) |
| 03 | `03-permissions-onboarding` | Floating route surface: the first-run onboarding card plus the non-activating guide panel docked beneath System Settings (Accessibility → Screen Recording → Done); Accessibility, Screen Recording and the Full Disk Access guide; finish and apply relaunches the app | `permissions.guide`, `permissions.ensure` (immediate probe and 0.5 s guide refresh) |
| 04 | `04-browser-bridge` | Browser bridge states: not installed, verifying, connected, failed | None in this port (RD-10); Q11 |
| 05 | `05-agent-connections` | Detected agents (Claude Code, Codex, Gemini, Kimi Code), per-agent copy-only switches, copyable MCP stdio block and the Kimi Code config block; the only config writer is the Dashboard toggle | `status.get`; the write is route 01's `mcp.safari.set` (RD-15; Q12) |
| 06 | `06-recording-hud` | Recording timer, Stop, Discard with confirmation | `recording.*` admin ops |
| 07 | `07-operation-preview` | Waiting, live, unavailable; paused secondary preview; retry | `preview.get` (memory-only frame) |
| 08 | `08-settings-updates` | General settings, launch at login, menu-bar icon, conditional language picker (visible when more than one localization is available), user-initiated three-press update (check, download/prepare, apply), About | `status.get`, `settings.get`, `settings.set`, `update.check`, `update.prepare`, and the local `anton-cu update` helper on the third press |
| 09 | `09-security-local-only` | Read-only local-only posture: permissions, no telemetry, no TCP or loopback listener, bridge excluded (RD-10) | `status.get` |

Routes 08 and 09 are Anton-CU additions, not recovered UI (`mockups/README.md:73-75`). Route case names and heights are not recovered (`docs/source-inventory.md:711`); the shell owns layout and Q7 records the resolution, with the measured heights frozen in [`docs/ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md). The onboarding card and guide panel (route 03's two-card floating surface), HUD and preview are floating surfaces, not entries in the route stack. The presentation contract is `mockups/src/screens/control-spec.json` (schema 2; 130 controls, route 03 = 18, 318 copy keys), generated into `docs/ui-control-registry.json` and [`docs/ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md); its test ids become accessibility identifiers. A Swift line-budget design goal tracks RD-3 (RD-26).

The shell renders from the UI build contract, one document per concern:

| Concern | Document |
|---|---|
| Index and change process | [`docs/ui/README.md`](ui/README.md) |
| Control inventory, roles, states, ids | [`docs/ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md) |
| Service op / shell-state bindings | [`docs/ui/UI-DATA-MAP.md`](ui/UI-DATA-MAP.md) |
| Focus, keyboard, VoiceOver | [`docs/ui/UI-BEHAVIOUR.md`](ui/UI-BEHAVIOUR.md) |
| Tokens, icons, materials, motion | [`docs/ui/UI-DESIGN-SYSTEM.md`](ui/UI-DESIGN-SYSTEM.md) |
| Copy and error text | [`docs/ui/UI-COPY-DECK.md`](ui/UI-COPY-DECK.md) |
| Panel/HUD/preview geometry | [`docs/ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md) |
| String catalog (English ships; additional languages by resource) | [`docs/ui/UI-LOCALISATION.md`](ui/UI-LOCALISATION.md) |
| Closed UI decisions and residuals | [`docs/ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md) |
| Portable vs macOS-only surface | [`docs/ui/UI-PLATFORM-SEAM.md`](ui/UI-PLATFORM-SEAM.md) |

`docs/ui/README.md` lists the same set; the cross-doc conformance epic RE11 keeps the references current and verifies them by review (no automated docs gate; the docs gate was removed 2026-12-21).

Figure: `docs/diagrams/08-panel-routes.mmd`.

### 4.4 Platform layer

`cu-macos` implements six core traits. The set is the portability seam; Windows and Linux implement the same six.

| Trait | macOS implementation | Facts the implementation must keep |
|---|---|---|
| Observation | AXUIElement multi-attribute reads, 0.2 s messaging timeout, traversal budget | One multi-copy per node; 4000 nodes, depth 63, 2 MiB text, 5 s monotonic deadline; cancellation polled per node and wins over the deadline (`docs/source-inventory.md:291-306`) |
| Capture | ScreenCaptureKit single-shot, ImageIO JPEG, crop and mask | Screen-recording preflight throws immediately without prompting; `showsCursor` off; auth dialog windows masked (`docs/source-inventory.md:344-356`) |
| Input | `CGEventPostToPid`, SkyLight via `dlopen`/`dlsym`, optional signed keyboard; `cu-macos::input` owns the delivery seams (type_text, scroll, set_value, select_text, secondary_action, paste, drag, drag_paths, key batch, click) | No global post, no IOHID, no cursor warp; missing SkyLight symbols degrade, never fall back to global post; `in10`/`in12`/`in13`/`in16`/`in17` rows were resolved as `fixed` under RD-29…RD-33 / D-32…D-36 (RE10 `RT101`), with the unrecovered source bodies registered as target-contract divergences (`docs/source-inventory.md:380-384`) |
| Permissions | TCC probes and the polling waiter | Probe without prompting; timeout returns current values, not an error (`docs/source-inventory.md:470-475`) |
| Process and windows | Workspace launch, pid resolution, window list, app classification | Launch never activates; window identity is pid plus window id; Chromium flags are load-bearing (`docs/source-inventory.md:206-212,323-325`) |
| Security and installation | Peer audit token, SecCode checks, launch agent registration; `cu-macos::codesign` is a safe wrapper over the single `ffi.rs` module (RS-7) | 32-byte `LOCAL_PEERTOKEN` (zeroed); every configured team/bundle/designated-requirement criterion must match; `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`; per-user agent, no privileged helper (`docs/source-inventory.md:81-86,447-454`) |

The AX observation seam is `ObservationProvider` in `cu-core::platform` (per-node attribute reads, messaging timeout, Chromium classification/priming, snapshot capture and readback); `cu-macos::ax` implements it, and app listing is folded into the Process and windows trait rather than a seventh trait (`AppLister` was folded into `ProcessAndWindows`).

Two additional core utilities — a monotonic clock and path resolution — are tiny traits so tests can inject them. No other platform abstraction is introduced.

All platform FFI lives in the single `cu-macos::ffi` module (RS-7); `cu-macos::codesign` is the safe accept-time wrapper (getpeereid + getuid, 32-byte `LOCAL_PEERTOKEN` with zeroing, full-match SecCode policy, `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`, `require_peer_token` on the absent-token path, unsigned-override gating with release absence) and `cu-macos::input` owns the input delivery seams. The production macOS seams for `in10` (set_value Electron Clear→Type), `in16` (background drag), `in12` (secondary_action native-sheet/menu observation), `in13` (paste renderer preparation and md/html formats) and `in17` (drag_paths stroke delivery), plus the `set_value` native-sheet/focus-click branches, lived in `crates/cu-macos/src/input/set_value.rs`, `crates/cu-macos/src/input/secondary_action.rs`, `crates/cu-macos/src/input/paste_deliver.rs` and `crates/cu-macos/src/input/drag_paths_deliver.rs`. RE10 `RT101` wired the five input production seams to the fixture-pinned target contracts and closed those rows (`in10`, `in12`, `in13`, `in16`, `in17`; `U-31`, `U-51`, `U-52`, `U-53`, `U-33`) as `fixed` under RD-29…RD-33 / D-32…D-36; the unrecovered source bodies remain registered divergences. A real signed-peer positive test remains golden-host ENTRY (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).

Figure: `docs/diagrams/03-components.mmd`.

## 5. Data architecture

The wire and on-disk contracts are frozen here. `docs/DESIGN.md` §6 carries the field-level tables and the versioning rules.

### 5.1 Wire contract

| Object | Shape | Rules |
|---|---|---|
| Frame | 4-byte little-endian length, then JSON body | No type or tag byte; 8 MiB body cap; declared length over the cap closes with no error frame (`docs/source-inventory.md:34,37`) |
| Receive | 64 KiB `recv` per readiness event | One recv per event; `recv <= 0` closes (`docs/source-inventory.md:35-36`) |
| Send | Non-blocking, `EAGAIN` retried at 10 ms for about 2 s | A stalled client is dropped and closed (`docs/source-inventory.md:40`) |
| `hello` | `type`, `id?`, `protocol`, `versions`, `token`, optional `observation_context`, `recording_task_id`, `context_menu_owner`, `client_name` | Requires protocol name `ANTON-CU-UDS-1`, version 1, token match; invalid recording task id is an error and close; `client_name` is trimmed, blank/absent becomes `"unknown"`, stored on the session and not echoed (`docs/source-inventory.md:61-63`) |
| `hello` reply | `id`, `ok`, `protocol`, `version`, `runtime_version`, `session_id`, `observation_context`, `methods`, `capabilities`, optional `context_menu_owner`, optional `service_identity` | `methods` is 20 names by default / 21 with the `debug-tap` feature (release list omits `debug_tap`; RD-19/D-22); `capabilities` is the 14-key map; `service_identity` is the optional lowercase hex SHA-256 of the running executable (`docs/source-inventory.md:62,73`; enum order per `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json`) |
| `invoke` | `type`, `id`, `request_id`, `session_id`, `method`, `arguments`, `deadline_ms`, `approval_token?` | Gate order: non-empty request id, session match, method, duplicate id, approval when policy requires, positive deadline, args re-encode (`docs/source-inventory.md:66`) |
| `cancel` | `type`, `request_id`, `session_id` | Unknown or mismatched request is `request_not_found`; a hit cancels input and replies `cancelled` (`docs/source-inventory.md:65`) |
| `finish_cell` | `type`, optional `preserve_context_menu` | Requires a live menu owner and no in-flight request (`docs/source-inventory.md:64`) |
| Result | `id`, `ok`, `request_id`, `session_id`, `value`, `attachments[]`, optional `error`, `error_code` | `id` is echoed as received; nil optionals are omitted (`docs/source-inventory.md:42,256`) |
| Attachment | `id`, `screenshot_id`, `window_id?`, `mime_type`, `byte_length`, `data_base64`, `sha256` | Five keys observed in the source; Anton-CU populates `sha256` on every attachment (RD-12; `docs/DESIGN.md` §2.3) (`docs/source-inventory.md:364-366`) |
| Admin | `type: "admin"`, `admin_version`, `op`, `id`, `session_id`, `args` | Frozen op set in §4.2; app-identity peers only (RD-4A) |

Wire keys are snake_case verbatim (RD-5A). Tool names, result keys, error codes and recorded filenames are never renamed. The capability map is the 14 observed keys, including `moves_real_pointer:false`, `supports_audio_recording:false` and `requires_approval_token` from policy (`docs/source-inventory.md:73`).

### 5.2 Observation data model

| Concept | Rule |
|---|---|
| Snapshot | Per-pid entry with a minted UUID snapshot id, capture time, nodes, windows, primary window id, truncation flag and reasons (`docs/source-inventory.md:122-132`) |
| Binding | An action references `snapshot_id` plus `index` plus `screenshot_id`, optionally `window_id`; a stale or foreign binding is refused before input |
| Page lease | Saved accessibility page lives 60 s from start; expiry yields the byte-exact stale-page error and requires a new page (`docs/source-inventory.md:127,129`) |
| Pinning | An action target per pid pins the observed id so the next action resolves the same element even if the tree shifted (`docs/source-inventory.md:124`) |
| Paging | `offset` 0..4000, `limit` 1..1000 default 120; `offset > 0` requires a snapshot id; paging requires `mode=ax` and an explicit app or pid (`docs/source-inventory.md:306`) |
| Capture bounds | 4000 nodes, depth 63, 2,097,152 UTF-8 bytes of attribute text, 5 s monotonic traversal deadline, 0.2 s AX messaging timeout (`docs/source-inventory.md:132,292-296,303`) |
| Screenshot | JPEG attachment, window or region capture, auth-dialog masking, blank flag; at most 3 extra windows per `get_app_state`, 10 s capture cap (`docs/source-inventory.md:344-356`) |
| Burst context | Optional reuse of the front window for rapid steps: default 2000 ms, frame epsilon 2.0, invalidated by key, anchor, frame or window change (`docs/source-inventory.md:138-141`) |

Snapshots, anchors, leases and burst contexts are memory only. They do not survive a service restart, and no snapshot is written to disk.

### 5.3 On-disk state

| Path | Mode | Owner | Contents |
|---|---|---|---|
| `~/Library/Application Support/AntonCU/` | 0700 | Service | State root |
| `…/runtime.sock` | 0600 | Service | AF_UNIX stream listener |
| `…/runtime.token` | 0600 | Service | 36-byte UUID token, no trailing data (`docs/source-inventory.md:462`) |
| `…/runtime.approval` | 0600 | Service | 36-byte UUID approval secret, distinct from `runtime.token`, mirroring the source `approvalTokenPath` (RD-25); never logged, echoed or fixtured |
| `…/runtime.sock.lock` | 0600 | Service | Single-instance bind lock |
| `…/settings.json` | 0600 | Service | Launch-at-login, UI preferences, recording limit |
| `…/desktop-access.json` | 0600 | Service | Desktop-access toggle, versioned envelope (RD-14; Q6) |
| `…/recordings/<session>/events.jsonl` | 0700 dir, 0600 file | Service | One JSON object per line, `schemaVersion: 2` (`docs/source-inventory.md:564`) |
| `…/recordings/<session>/session.json` | 0600 | Service | Session id, start and end, end reason, paths, suppressed counts, task-only flag (`docs/source-inventory.md:587`) |
| `…/recordings/<session>/actions.jsonl` | 0600 | Service | Agent action journal sidecar; filename is port-defined because the source name is unknown (`docs/source-inventory.md:596,729`) |
| `…/agent-setup.json` | 0600 | Service | Agent MCP configuration journal: agent, scope, path, hash of what Anton-CU wrote, outcome (RD-15) |
| `…/backups/<name>.<timestamp>.bak` | 0700 dir, 0600 file | Service | Pre-write backups of agent config and of the Safari plist |
| `~/Library/WebDriver/com.apple.Safari.plist` | file mode | **Safari / TCC** | External, TCC-protected (`kTCCServiceSystemPolicyAllFiles`). Anton-CU writes only `AllowRemoteAutomation`; a missing or `false` value is never read as "off" (RD-16) |

Settings and desktop-access writes take an exclusive file lock and use write-to-temp plus rename. There is no database, no cache directory and no log directory that holds user content. The recordings path is the only user-content store (RD-8). The Safari plist is the only file Anton-CU writes outside its own state root, it is owned by Safari's TCC domain rather than by Anton-CU, and every write is backed up first (RD-16; PR-16).

### 5.4 Retention and lifecycle

- Snapshots, anchors and leases are dropped on service exit and invalidated on a new publish.
- The runtime token lives until the app is reinstalled or the user rotates it (Q3). It is never logged.
- Recordings live until the user discards or deletes them. A stopped session is finalised; a discarded session directory is removed; an interrupted session is marked interrupted at next start, never silently presented as complete (`docs/source-inventory.md:589`).
- Settings and desktop access are small JSON documents; there is no migration machinery beyond a version field.
- No telemetry buffer, event queue or upload spool exists to retain anything.

## 6. Key runtime flows

### Flow 1 — UDS tool call

1. Client connects and sends `hello` with the protocol, version 1 and the token.
2. The server checks the same-user peer, compares the token in constant time, reads the peer audit token and applies the signature policy (RD-2).
3. The reply carries `session_id`, the methods list (20 names by default, 21 with the `debug-tap` feature; release list omits `debug_tap`) and the capability map.
4. Client sends `invoke` with a request id, tool, arguments and a positive `deadline_ms`.
5. The dispatcher checks session, tool name, duplicate request id, approval policy and deadline, registers a pending record and starts the deadline timer (`docs/source-inventory.md:66`).
6. The engine admits, dispatches, runs the handler and builds the typed result.
7. The completion latch makes the first reply win; the deadline cannot also reply.
8. The response carries `value` and attachments; an oversize response becomes `response_too_large` or a close (`docs/source-inventory.md:41`).

Failure paths: `unauthorized`, `invalid_request`, `duplicate_request`, `approval_required`, `deadline_exceeded`, `cancelled`; a dropped connection cancels pending requests with `disconnected` (`docs/source-inventory.md:54,74`). Figure: `docs/diagrams/04-uds-tool-call.mmd`.

### Flow 2 — MCP tool call

1. The agent host writes one JSON-RPC request line to the front-end's stdin.
2. The front-end parses it, resolves the tool and arguments, and ensures a UDS session and handshake.
3. It sends `invoke` with a fresh request id and a positive deadline; when the agent omits a deadline, the front-end supplies the 180 s default that the source applied at its context entry (`docs/source-inventory.md:103`; Q5).
4. The service runs the same engine as Flow 1 and returns the result and attachments.
5. The front-end writes one JSON-RPC response line to stdout. Malformed input becomes a JSON-RPC error; EOF exits the process (`docs/source-inventory.md:277`).

The front-end never links the engine (RD-4). A crashed or exited front-end loses only its own session; the service and other clients continue. Figure: `docs/diagrams/05-mcp-tool-call.mmd`.

### Flow 3 — Observe, act, verify

1. `get_app_state` captures a bounded tree, publishes a snapshot and mints a snapshot id, and saves a 60 s page lease (`docs/source-inventory.md:130`).
2. The reply carries rendered text, the snapshot id, the screenshot id and pagination state.
3. An action references the snapshot id, an element index and a screenshot id.
4. Before any input, the service validates the binding, the lease age and the pinned target; a stale or foreign reference is refused (`docs/source-inventory.md:126,131`).
5. Input posts to the target pid only; the handler verifies the effect by readback, movement, menu observation or screenshot (`docs/source-inventory.md:399-411`).
6. The result reports `ok`, `verified`, `effect` and `verification_required`; unconfirmed delivery is `unverifiable`, never a silent success (`docs/source-inventory.md:258-262`).

Failure paths: expired page lease, stale window, stale screenshot, desktop access off, permission missing, deadline, cancellation. Figure: `docs/diagrams/06-observe-act-verify.mmd`.

### Flow 4 — Recording

1. Recording starts from a consented MCP request: an agent calls `event_stream_start` or `event_stream_start_task`, the MCP front-end prompts with `elicitation/create`, and only an accepted answer forwards `recording.start{consent:true}` to the service (RD-8; Q8). The shell has no start control (UI-GAP-REGISTER G-12) and only renders the HUD from `recording.status`.
2. The service acquires the single-session lock, creates the session directory, arms the event tap and the AX observer, and replies with the session id and start time (`docs/source-inventory.md:583-597`).
3. The shell shows the HUD with a local elapsed timer; the HUD is non-activating and draggable.
4. Events are enriched with resolved app/window/target context (frontmost app, window info and focused target for tap events; selection context for AX notifications, with the AX observer following the frontmost pid), normalised, filtered and redacted; while a secure-input owner is live the pipeline stamps `secureInput:true` and writes no keyboard text; only record decisions reach `events.jsonl`; the action journal records agent tool calls (`docs/source-inventory.md:554-579`). While the session is live the preview producer also captures one display frame at start and at 1 Hz into the memory-only `PreviewStore`, capped so the `preview.get` reply fits the 8 MiB body cap (RT150).
5. Stop finalises `session.json` and clears the preview session; Discard confirms, removes the directory and clears the preview session; limit expiry and shutdown finalise and clear it too. The 1800 s default limit finalises the session and tells the user (Q9).
6. No event is uploaded; the recordings path is local only.

Figure: `docs/diagrams/07-recording.mmd`.

### Flow 5 — Panel route lifecycle

1. A status-item click opens the panel at Dashboard.
2. Dashboard opens Computer apps and Browser bridge through their trailing chevrons, Agent connections through its link, and Settings through the gear; Settings opens Security; each pushed route returns with Back.
3. Dashboard `grant-permissions` starts the permission guide: it hides the main panel, opens the first unmet System Settings pane and shows the guide panel; the onboarding card's Open Settings/Allow action also starts the guide, and Computer apps' `open-accessibility-settings` opens the service-returned pane. Finishing or closing returns to the remembered route that raised it (`docs/source-inventory.md:507-510`; RD-21 says what never opens Settings).
4. Recording and operation preview are floating surfaces over the desktop, not route entries; they appear and disappear without changing the route stack.
5. The panel requests `status.get` on open and after an action; it does not poll while hidden.

Route identity and test ids are frozen by `mockups/src/screens/control-spec.json` and generated into `docs/ui-control-registry.json`. Figure: `docs/diagrams/08-panel-routes.mmd`.

### Flow 6 — Agent MCP configuration

1. The user turns on `Use Safari MCP` on Dashboard; the toggle is off by default.
2. The shell sends `mcp.safari.set{enabled:true}`; the service detects Claude Code, Codex, Gemini and Kimi Code host installations and paths (agent detection is cached per host; `mcp.safari.set` refreshes and invalidates it, and `status.get {refresh_agents:true}` / `mcp.safari.get {refresh:true}` force fresh detection for a rescan).
3. For each detected agent the adapter classifies the existing `safari-mcp` entry as `absent`, `equivalent` or `conflict`. A conflict shows a diff and is refused; a user entry is never overwritten.
4. Absent → write, and record ownership in the journal. Claude Code goes through `claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`; Codex through `~/.codex/config.toml` (`toml_edit`, `[mcp_servers.safari-mcp]`); Gemini through `~/.gemini/settings.json` (comment-preserving JSONC, `mcpServers["safari-mcp"] = { command, args }`, no `type` field); Kimi Code through `$KIMI_CODE_HOME/mcp.json` when the service's environment sets it, else `~/.kimi-code/mcp.json` (plain JSON merge, no `type` and no `transport`, every sibling server preserved; Kimi reads it at session start).
5. Each write is journalled at `~/Library/Application Support/AntonCU/agent-setup.json`, backed up, written atomically, read back and rolled back on mismatch. Disable removes only an entry that still matches what Anton-CU wrote; Codex uses `enabled = false` as a soft off.
6. The service enables Safari automation itself through `mcp.safari.enable` (RD-16): probe Full Disk Access; on `EPERM` refuse with `webdriver_plist_denied` and guide the user to System Preferences ▸ Privacy & Security ▸ Full Disk Access; otherwise back up `~/Library/WebDriver/com.apple.Safari.plist`, write `AllowRemoteAutomation = true` atomically, read it back, roll back on mismatch and journal the outcome. The service never runs `safaridriver --enable` and never wraps, spawns or proxies Apple's Safari MCP server.
7. If Safari is running, it still holds the previous value, so the panel shows the Restart-Safari dialog ("Restart Safari to finish enabling Safari automation": Later / Check Again / Open Safari) instead of probing. Anton-CU does not quit Safari for the user; that would need the Automation grant. When Safari is not running the panel says the change applies the next time Safari opens.
8. The Dashboard's `Safari automation` line is independent of the toggle: an off toggle means "no agent config written", not "automation off". A missing plist or a `false` value is `Not verified`, never "off"; the `Check status` button sends `mcp.safari.check`, which spawns `/usr/bin/safaridriver -p 0`, polls `GET /status`, and classifies a `POST /session` handshake as `Disabled` (non-2xx, `session not created`, `/Allow remote automation/i`), `Enabled` (session id) or `Unknown` (timeout or anything else — a running Safari can accept the request and then time out after ~30 s, which is `Unknown`, never `Disabled`). The enabled path opens a brief Safari automation window and may launch Safari; the disabled path has no side effect; the driver is deleted and terminated either way. Figure: none.

## 7. Security and containment

### 7.1 Trust model

Two authorization tiers share one plane:

- **Tool tier** — any peer admitted by the peer gate may send `hello`, `invoke`, `cancel` and `finish_cell`.
- **Admin tier** — `admin` messages require a peer whose code signature matches the Anton-CU app identity (RD-4A). The shell and the MCP front-end qualify because they are the same signed binary; an arbitrary agent client does not.

The runtime token is a shared secret readable by any same-user process with filesystem access. It is necessary but not sufficient: the peer audit token plus SecCode policy is what keeps an unrelated same-user process out unless the explicit developer override is enabled (Q4). This is the source's practical gate (`docs/source-inventory.md:81-86`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:236-240`).

### 7.2 No public inbound, one egress

- The only listener is an `AF_UNIX` stream socket in the state directory, mode 0600. No process in this design binds a TCP or loopback port; the excluded browser bridge is the only component that would ever have used loopback, and it is not built (RD-10).
- There is no TCP listener, no loopback listener, no Mach service, no Bonjour, no LAN discovery and no relay.
- The first TCP client is the Safari automation probe (R-120): one user-initiated `TcpStream` from `cu-macos::safari_automation` to the ephemeral port of the service's own `safaridriver` child. It connects, binds nothing, carries no user data and runs only on an explicit `mcp.safari.check`; the module holds the single `#[allow(clippy::disallowed_types)]`, and that allow ships nowhere else (RD-15). The Safari plist write (RD-16) is a local file write, not egress.
- The second TCP-client exemption and the only other egress is the user-initiated HTTPS request to GitHub Releases for update assets, implemented with `ureq` (`native-tls`) in `cu-service::update` only (RD-9). It carries no user or machine data — only `User-Agent: anton-cu/<current_version>` — binds no listener, and runs only on an explicit `update.check`, `update.prepare` or apply action. `cu-core` carries no network client; its `update::verify` uses the in-process `minisign-verify` crate (the release pipeline separately pins the `minisign` CLI 2.0.1).
- Static gates: a workspace scan fails on `TcpListener`, `UdpSocket` or `NWListener` anywhere, on `TcpStream` or `NWConnection` outside `cu-macos::safari_automation`, and on an HTTP server dependency in `cu-core`, `cu-service` or `cu-macos`; `cargo deny` rejects network server crates and telemetry dependencies. A planted `TcpListener` in the probe module fails the same scan (RT104).

### 7.3 Deny floor

1. `accept` then `getpeereid`; the peer euid must equal the real user id (`getuid`, not `geteuid`). `cu-macos::codesign` is the safe wrapper over the `ffi.rs` bindings (RS-7).
2. Read the 32-byte `LOCAL_PEERTOKEN`; a short or failed read is a rejection and the buffer is zeroed.
3. The SecCode policy requires every configured criterion (team, bundle id, designated requirement) to match; identity requests `kSecCSRequirementInformation` and validates with `SecStaticCodeCheckValidity` before reading signing information. The default app identity is team `XYXZZT45G4` plus bundle `io.github.mbuckaway.anton-cu`; `require_peer_token` is consumed on the absent-token path. An unsigned same-user peer is rejected unless `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` **and** (`dev-allow-unsigned` feature or a debug build) (Q4). The release binary carries neither string (`strings`/`nm` count 0), guarded by `scripts/release-macos.sh`.
4. Compare the handshake token in constant time; length differences fail without a data-dependent early exit.
5. Reject and close. Rejection logs `rejected peer uid=<n>` or `rejected peer identity`; no error frame is sent to an unauthenticated peer (`docs/source-inventory.md:81`). A real signed-peer positive test remains a golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).

### 7.4 Edge verification

| Edge | Check |
|---|---|
| Frame | Declared length at most 8 MiB; short or malformed JSON closes with no reply (`docs/source-inventory.md:34-37,60`) |
| Envelope | Object with a string `type`; before `hello`, an unknown type is `unauthorized`; after `hello` it is `invalid_request` |
| Handshake | Protocol name, version 1, token; invalid optional fields are `invalid_request` |
| Invoke | Non-empty request id, matching session, known tool, not duplicate, approval when required, positive deadline (`docs/source-inventory.md:66`) |
| Arguments | Re-encode through the schema; decode failure is a typed `bad args` result for input tools (`docs/source-inventory.md:391`) |
| Observation | Binding, lease age, pid, window and app selector validated before use (`docs/source-inventory.md:126`) |
| Response | Over 8 MiB re-encodes as `response_too_large`; still oversize closes (`docs/source-inventory.md:41`) |

### 7.5 Operator gate

- **TCC** — Accessibility and Screen Recording are probed without prompting; the app guides but never bypasses TCC. Below macOS 27.3 the guide opens Privacy & Security → Accessibility (`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`); on macOS 27.3 and later the service returns `pane` `system_app_protection_override` (`override_pane_verified: true`, Q15 re-resolved 2026-12-31, `docs/spikes/28-settings-deep-links-macos-27-4.md`) and the guide opens the same modern URL, which measured reports confirm opens the pane titled **System & App Protection Override**, with the copy instructing `+` → **Choose App** for the signed Anton-CU app (RD-21); Screen Recording opens `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture`, and the legacy `com.apple.preference.security` URL and the `privacy_and_security_root` pane remain only as fallback when the modern URL fails to open. The guide is guidance only: the user performs every toggle; the guide panel is user-started (first-run launch and the card-only first run never open System Settings), and only a user-started, visible guide may open the next required pane when a permission flips to granted (runbook rules 3/4 and G-4 amendment, RD-21). **Bypass System Protections** is never instructed, requested, required or relied on (RD-22). There is no TCC prompt API, no `TCC.db` access, no `tccutil` grant path, no `sudo` and no private API. Input Monitoring is advisory unless a feature needs it (`docs/ANTON-CU-DESIGN-AND-FLOW.md:318-353`).
- **Full Disk Access** — there is no prompt API. The app probes `~/Library/WebDriver` with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` and, when it gets `EPERM`, opens System Settings ▸ Privacy & Security ▸ Full Disk Access and refuses the Safari write with `webdriver_plist_denied`. `stat` is not a probe: it succeeds without the grant. The grant is all-or-nothing on macOS 27.2 (RD-16; PR-16).
- **Desktop access** — a separate persisted toggle; desktop-driving tools are refused with `desktop_access_denied` when off. Turning it off blocks new requests and lets an in-progress operation finish (`docs/source-inventory.md:481-483`).
- **Recording** — start requires an admin request carrying explicit consent; the HUD is visible for the whole session; stop and discard are always available (RD-8; Q8).
- **Update** — check, download and apply are user actions; a live recording or in-flight operation blocks apply (RD-9; Q13).

### 7.6 Secrets and storage

| Secret | At rest | In memory | In logs |
|---|---|---|---|
| Runtime token | 0600 file, 36-byte UUID | Compared constant-time; never copied into a reply | Never |
| Update trust root | `packaging/minisign.pub` embedded in the app; the secret key exists only as a CI secret and never enters the repo or app | `minisign-verify` (in-process crate) verifies `SHA256SUMS` before any per-asset digest; the release pipeline separately pins the `minisign` CLI 2.0.1 | Public key only |
| Update state, status, recovery journal and staging | `update-state.json`, `auto-upgrade-status.json`, `update-recovery.json` are 0600 in a 0700 state dir; staging is `$TMPDIR/kimi-cu-upgrade-<UUID>` mode 0700, removed on a failed prepare and after the healthy-session cleanup on a successful apply; the journal holds paths, versions, file identities and phase | Read for recovery; the update helper writes the one-line JSON result and status | No user content; no secrets echoed |
| Update activity lease | `<state_dir>/upgrade-activity/{recording.lease,maintenance.lease}` 0600 in a 0700 directory, each `{pid, startedAt, uid}`; the inherited maintenance descriptor is validated by device/inode/owner uid against `maintenance.lease` via `ANTON_CU_RECORDING_MAINTENANCE_FD`; leases publish atomically via a locked private temp file hard-linked to the lease name (the lock is held for the lease lifetime); stale-owner reclaim runs only while holding the exclusive advisory lock on the stale lease inode and after re-verifying the path still names that inode, so only one concurrent acquirer wins; `LeasePlatform::process_alive` compares the process start time to `startedAt` to reject pid reuse (pid-only fallback when the start time is unavailable); apply is fenced (`update.prepare` is not) | Held while a recording or apply is live | Owner metadata only |
| Recording content | 0600 under the recordings path; the live session also holds `recording.lease` | Filtered and redacted before write | Never |
| Screenshots | Never persisted by the service | Base64 in a response attachment | Never |

### 7.7 Blast radius and failure posture

The service runs as the user, not root. The launch agent is per-user; no privileged helper or system extension exists (RD-9). The `.pkg` is a Developer ID Installer-signed container that installs `AntonCU.app` to `/Applications`; it contains no scripts and no privileged helper, and it does not change how the service runs. A compromised service can do what the user can do through TCC, which is why the input surface is pid-scoped, observation is bounded, references are validated, and recording is opt-in.

When a permission, token, signature or verification check fails, the operation is refused with a typed error. There is no fallback to a less safe path — in particular, a missing SkyLight symbol never causes a global event post (`docs/ANTON-CU-DESIGN-AND-FLOW.md:662-663`).

| Threat | Mitigation |
|---|---|
| Untrusted local process connects to the socket | Same-uid peer, audit token, SecCode policy, token in constant time, unsigned override off |
| Malicious web page reaches a local service | No browser bridge, no TCP listener and no loopback listener; the bridge route is a static seam (RD-10) |
| Prompt-injected agent tries a destructive action | Desktop-access gate, typed failure, verified effects, admin tier reserved for app-identity peers |
| Token theft from the state directory | 0600 file, mode-0700 directory, signature requirement, rotation (Q3) |
| Tampered update | SHA-256 plus minisign verification before staging; staged bundle identity verified; backup and rollback (RD-9) |
| Stale reference drives the wrong element | Snapshot binding, 60 s page lease, pinning, stale errors before input (RD-5) |

### 7.8 Supply chain

Releases are built from a tagged commit on arm64 macOS, signed with a Developer ID Application certificate, hardened at runtime, notarized and stapled; the `.pkg` is signed with the Developer ID Installer identity, notarized and stapled, and installs `AntonCU.app` to `/Applications`. Assets are the `.dmg`, the required `.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and its minisign signature `SHA256SUMS.minisig` (four assets). PKG is now a required release asset per owner direction 2026-12-17. The repository is also a Homebrew tap carrying `Casks/anton-cu.rb` (tap `mbuckaway/anton-cu`); the cask installs that same required `.pkg` from its GitHub Releases URL (`brew install --cask mbuckaway/anton-cu/anton-cu`, R-108A), and each publish run rewrites its `version`/`sha256` from the verified `SHA256SUMS`, runs `brew style` and an offline audit, and opens the cask update PR. No distribution `.zip` is shipped (owner decision 2026-12-17); there is no privileged helper, system extension or kernel extension. There is no Sparkle feed, no auto-update and no remote configuration. The update client verifies the minisign signature over `SHA256SUMS` with the embedded `packaging/minisign.pub` through the in-process `minisign-verify` crate before reading or accepting any per-asset SHA-256, stages privately, and keeps a recovery journal and activity lease for rollback; the only HTTP client is `ureq` in `cu-service::update` (RD-9). The release pipeline separately pins the `minisign` CLI 2.0.1 for signing and round-trip verification. The release guard sets `CFBundleVersion` to the commit count (O-9 closed), and the release assembles `apps/AntonCU` through the pinned XcodeGen 2.49.1 archive path in `release.yml`/`scripts/release-macos.sh` (O-14 closed). Distribution for this plan is macOS-only; Windows and Linux follow later behind the same core traits (RD-1).

## 8. Deployment and coexistence

### 8.1 Artifacts

| Artifact | Contents | Verification |
|---|---|---|
| `anton-cu-<version>-arm64.dmg` | Notarized `AntonCU.app` with the bundled launch agent plist | Developer ID Application signature, notarization ticket, SHA-256 |
| `anton-cu-<version>-arm64.pkg` | Developer ID Installer-signed product archive installing the notarized, stapled `AntonCU.app` to `/Applications` (PackageInfo identifier `io.github.mbuckaway.anton-cu`) | `pkgutil --check-signature`, `spctl --assess --type install`, notarization ticket, SHA-256 |
| `SHA256SUMS` | One line per distribution artifact (the `.dmg` and the `.pkg`; two lines) | Compared before use |
| `SHA256SUMS.minisig` | minisign signature over `SHA256SUMS` | Verified with the project public key |
| Source archive | Tagged source, no prebuilt binary | Optional, user choice |

A release publishes four assets: the `.dmg`, the `.pkg`, `SHA256SUMS` and `SHA256SUMS.minisig`. PKG is now a required release asset per owner direction 2026-12-17 (signed with the Developer ID Installer identity, notarized and stapled, installs `AntonCU.app` to `/Applications`). No distribution `.zip` is shipped (removed per owner decision 2026-12-17). There is no privileged helper, no system extension and no kernel extension (RD-9). The release guard sets `CFBundleVersion` from the commit count (`git rev-list --count`, O-9 closed), and the app is assembled through the pinned XcodeGen 2.49.1 archive path in `release.yml`/`scripts/release-macos.sh` (O-14 closed); the `minisign` CLI is pinned to 2.0.1, checksum-verified.

**Homebrew cask install channel (R-108A).** The repository is also a Homebrew tap carrying `Casks/anton-cu.rb` (tap `mbuckaway/anton-cu`). The cask has `depends_on arch: :arm64` and `macos: :sonoma` (macOS 14 or newer) and its `url` is the required GitHub Releases `.pkg`, `https://github.com/mbuckaway/anton-cu/releases/download/v<version>/anton-cu-<version>-arm64.pkg`; the `pkg` stanza installs it and `uninstall pkgutil: "io.github.mbuckaway.anton-cu"` removes the app and its receipt. Install with `brew install --cask mbuckaway/anton-cu/anton-cu`; upgrade and uninstall with `brew upgrade --cask anton-cu` / `brew uninstall --cask anton-cu`. Each publish run rewrites the cask `version` and `sha256` from the verified `SHA256SUMS`, runs `brew style` and an offline `brew audit --cask` from a temporary trusted tap, and opens or updates the `chore(release): update the Homebrew cask to <version>` PR. The cask is an install channel for the same signed, notarized, stapled `.pkg` asset — it adds no release asset and does not replace the round-trip proof (R-104). Distribution for this plan is macOS-only; Windows and Linux implementations follow later behind the same core traits (RD-1).

### 8.2 Install and registration

1. Install is one of three channels for the same release: (a) Homebrew — `brew install --cask mbuckaway/anton-cu/anton-cu` installs the GitHub Releases `.pkg` through the tap cask in `Casks/anton-cu.rb` (R-108A); the cask declares arm64 and macOS 14 (Sonoma) or newer; `brew upgrade --cask anton-cu` upgrades it and `brew uninstall --cask anton-cu` removes the app and its `pkgutil` receipt `io.github.mbuckaway.anton-cu`; (b) the `.pkg` — installs `AntonCU.app` to `/Applications`; or (c) the `.dmg` — mount and drag `AntonCU.app` to `/Applications`.
2. First launch registers the per-user launch agent via `SMAppService` and writes the bundled plist reference. The service starts at load (RD-2A).
3. The service creates the state directory with mode 0700 and the token if absent; the app opens the panel at Dashboard.
4. TCC grants are requested through the onboarding guide, which follows the service-returned OS variant: the modern Privacy & Security extension URL for Accessibility below macOS 27.3, and on macOS 27.3 and later `pane` `system_app_protection_override` (`override_pane_verified: true`; Q15 re-resolved 2026-12-31, `docs/spikes/28-settings-deep-links-macos-27-4.md`) with the copy naming System & App Protection Override and `+` → **Choose App** (RD-21; RD-22); the legacy/root fallback applies only when the modern URL fails to open. First-run launch shows the card only and never opens System Settings; once the user starts the guide and it is visible, a permission flip may open the next required pane (runbook rules 3/4 and G-4 amendment). Grants follow the LaunchServices-launched signed bundle identity, not a shell child attributed to its responsible parent (RD-20). A Developer ID signature change re-prompts; grants are never inherited from another app (`docs/source-inventory.md:475`).
5. Uninstall removes the launch agent; no state migration from the original application occurs and no original recording is imported (R-108; §8.4).

### 8.3 Update procedure (user-initiated)

1. **Check** — the user presses `Check for updates` on route 08 (`settings-check-updates`), which sends `update.check`. The service queries the GitHub Releases latest-release API (`https://api.github.com/repos/mbuckaway/anton-cu/releases/latest`) with only `User-Agent: anton-cu/<current_version>` — no machine, user or usage data — verifies the minisign signature over `SHA256SUMS` with the embedded `packaging/minisign.pub` (in-process `minisign-verify`) before reading any per-asset digest, and persists `update-state.json`. `ANTON_CU_NO_UPDATE_CHECK` returns up to date without network; `ANTON_CU_UPDATE_MANIFEST` serves a fixture release tree. There is no background poll and no scheduled check.
2. **Prepare (second press)** — the shell sends `update.prepare` with the cached `{version, asset_url, sha256, signature_url}`. The service re-verifies the signature and argued digest, downloads the DMG only from the GitHub Releases download URL, verifies its SHA-256, stages it under `$TMPDIR/kimi-cu-upgrade-<UUID>` (mode 0700), mounts the DMG read-only with `hdiutil`, copies the app with `ditto`, verifies its signature, bundle id and version, and writes the 0600 `update-recovery.json` journal in `beforeSwap` (with `ownerPID` of the preparing process and the monotonic clock reading in `ownerStartedAt`). `update.prepare` is not fenced; the activity fence is checked at apply. A signature or checksum mismatch aborts with a typed error before any state or staging write, and any failed prepare removes its staging directory. Success returns `{"ok":true,"state":"available","staged":true}` and the shell label moves to `Apply update`.
3. **Apply (third press)** — the shell spawns the short-lived `anton-cu update` helper (`Contents/MacOS/anton-cu update`, bounded timeout). The helper reads the recovery journal, refuses an unreadable stored update-state or journal schema (including a downgrade) with `update_schema_unreadable` before any platform call, and validates the activity fence: if `ANTON_CU_RECORDING_MAINTENANCE_FD` names an inherited maintenance descriptor it must match `upgrade-activity/maintenance.lease` by device/inode and owner uid, otherwise the helper requires and acquires `maintenance.lease`. A live recording or another maintenance lease refuses with `update_blocked_recording` / `update_blocked_operation` without changing the bundle; the shell shows the blocked copy and keeps the prepared update staged. (`update.prepare` is not fenced; the fence guards apply.) Otherwise the helper stops the launch agent, backs up the bundle (`<name>.update-backup`), updates the journal phase, swaps the staged app, restarts the agent with `launchctl bootstrap` (and a `kickstart` fallback when already loaded), verifies one healthy session (socket present, `anton-cu --version` matches, agent loaded), and only then removes the backup, the journal and the staging directory and writes `auto-upgrade-status.json`. It prints one JSON line `{"ok":true}` or `{"ok":false,"error_code":"..."}` and exits.
4. **Rollback** — any apply failure restores the backup, restarts the agent and records a failed status and `rollbackPending` journal; a downgrade or unreadable schema refuses rather than guessing. A failed prepare removes its staging directory; rollback keeps the backup and journal safe rather than deleting them. The failure is typed; there is no unattended retry and no background poll (`docs/ANTON-CU-DESIGN-AND-FLOW.md:561-593`; Q13).
5. **UI states** — the frozen six states are `checking`, `available`, `verifying`, `applying`, `failed` and `up-to-date` at `settings-updates.update-state`; the one `settings-check-updates` control carries the three labels `Check for updates` → `Download update` → `Apply update` and the additive `staged` field from `update.prepare` drives the `Apply update` label.

### 8.4 Coexistence with the original application

Anton-CU and the original v0.7.10 can be installed side by side:

- Distinct bundle id, launch label, socket, token, state directory and recordings path (RD-11). No file or launchd namespace is shared.
- Distinct code identity, so TCC grants do not transfer and each app re-prompts.
- Only one application should drive the desktop at a time. The port does not stop, disable or modify the original; that remains a user choice.
- Shadow comparison runs are observation-only or run on a dedicated host; two controllers injecting input into one session is an invalid test.
- There is no state migration. Recordings from the original are not imported; the port starts with an empty recordings directory.

### 8.5 Rollback and release discipline

- Release tags are cut only from a green commit; the tag version equals the app version.
- A release is not a deploy: nothing is pushed to a machine. Users install and update explicitly.
- Rollback keeps the previous `.app` and the recovery journal until the new version has served one successful session; the healthy-session cleanup then removes the backup, journal and staging directory. A failed prepare removes its staging directory. The state directory schema is forward-only within a minor version; a downgrade that cannot read the settings version refuses rather than guessing.

## 9. Cross-cutting

### 9.1 Observability

There is no telemetry, no analytics and no crash reporting (RD-7). Local diagnostics are compact JSON lines on stderr: request id, method, error code and stage timings, emitted only for failures and interruptions (`docs/source-inventory.md:105`). launchd captures stderr; the service does not create a user-content log directory. The shell shows typed failures in the panel. Recording is the only persistent activity record, and it is opt-in.

### 9.2 Error and result taxonomy

- Transport and admission errors use the eight frozen codes plus `response_too_large` (`docs/source-inventory.md:74-75`).
- Tool failures use stable `error_code` values such as `stale_window`, `native_sheet_guard`, `ax_window_move` and `desktop_access_denied` (`docs/source-inventory.md:390,684`).
- Permission failures carry a recovery record naming the permission, entry point and retry-after (`docs/source-inventory.md:392`).
- Design-addition failures are typed too: `webdriver_plist_denied` when Full Disk Access is missing (no retry, guide only) and `safari_restart_required` when Safari has not been restarted since the write (`docs/DESIGN.md` §7.1).
- Update failures use the documented codes `update_signature_mismatch`, `update_checksum_mismatch`, `update_download_failed`, `update_staging_failed`, `update_apply_failed`, `update_schema_unreadable`, `update_blocked_recording`, `update_blocked_operation` and `update_not_prepared`; they abort or roll back and never retry unattended (`docs/DESIGN.md` §6.4, §7.1).
- `ok` means the call executed; `verified` means a postcondition was positively observed; `effect` is the qualitative outcome; `unverifiable` means delivered but not confirmed (`docs/source-inventory.md:258-262`).

`docs/DESIGN.md` §7 owns the full taxonomy and retry policy.

### 9.3 Retention

| Data | Retention |
|---|---|
| Snapshots, leases, anchors, burst context | Memory only; dropped at exit or invalidation |
| Pending requests | Until completion, cancellation, or disconnect |
| Recordings | Until the user discards or deletes them |
| Preview frames | Latest frame per live session, memory only; cleared at session end |
| Runtime token | Until reinstall or rotation |
| Diagnostics | stderr only, captured by launchd; no service-managed retention |
| Update staging and backup | Staging is removed after a failed prepare and after the healthy-session cleanup on a successful apply; the backup is retained until one successful session after apply and removed with the journal on that cleanup (rollback keeps the backup/journal path safe); `auto-upgrade-status.json` is retained for diagnosis |
| Recording/maintenance activity leases | Held for the live recording or apply and removed on release; a stale lease whose owner process is gone is reclaimed on the next check |

### 9.4 Performance and liveness budgets

| Budget | Value | Consequence |
|---|---|---|
| Frame body | 8 MiB | Oversize closes or becomes `response_too_large` |
| Receive chunk | 64 KiB | One recv per readiness event |
| Send stall | about 2 s (10 ms x about 200) | Client dropped |
| Socket watchdog | 15 s | Rebind on invalid fd or replaced path |
| Rebind backoff | 0.5 s doubling to 30 s | No hot loop |
| AX messaging timeout | 0.2 s per read | One slow node cannot hang a call indefinitely |
| Traversal deadline | 5 s monotonic | `time_cap` truncation reason |
| Capture bounds | 4000 nodes, depth 63, 2 MiB text | `truncated: true [reasons]` |
| `get_app_state` capture | 10 s cap, at most 3 extra windows | Result ships partial with a warning |
| Page lease | 60 s | Stale page error, re-observe |
| Burst context | 2000 ms default | Rapid steps reuse only a matching frame |
| Context-menu recovery | 2.5 s | Bounded recovery, then give up |
| Editor readback | 2.0 s at 0.1 s polls | Unverified write is reported, not retried blindly |

The service is idle when no client is connected: the only periodic work is the 15 s socket watchdog. There is no poll of the network, the filesystem or the desktop.

### 9.5 Portability and change

- New OS support means implementing the six core platform traits and the `ObservationProvider` seam in a new crate, not forking the core (RD-1; `docs/ANTON-CU-DESIGN-AND-FLOW.md:622-623`).
- Protocol changes are additive: new capability keys and new admin ops are allowed; existing names, framing and semantics are frozen. A breaking change requires a new protocol name.
- The shell can be replaced without touching the service, because its only contract is the protocol (RD-3).
- The browser bridge can return later as a separate component with its own doc set, provided it stays authenticated and local. A future bridge is the only component allowed to open a loopback listener, and only with its own security review; today no TCP or loopback listener exists and the panel route seam is presentation only (RD-10).

## 10. Diagram index

The `.mmd` source is authoritative. Rendered `.svg`/`.png` are generated artifacts; this change writes the sources only.

| # | File | What it shows |
|---|---|---|
| 01 | `docs/diagrams/01-context.mmd` | C4 level 1: local user, agent host, TCC, GitHub Releases, Anton-CU, and the excluded network surfaces |
| 02 | `docs/diagrams/02-containers.mmd` | C4 level 2: shell, service, MCP front-end, launch agent, platform layer, state store, bridge seam |
| 03 | `docs/diagrams/03-components.mmd` | C4 level 3: crate graph, core modules, service modules, platform implementations, shell components |
| 04 | `docs/diagrams/04-uds-tool-call.mmd` | Sequence: `hello` to `invoke` to handler to typed result plus attachments over UDS |
| 05 | `docs/diagrams/05-mcp-tool-call.mmd` | Sequence: agent MCP host to stdio front-end to UDS to engine and back |
| 06 | `docs/diagrams/06-observe-act-verify.mmd` | Sequence: bounded capture, snapshot and page lease, bound action, verification or stale refusal |
| 07 | `docs/diagrams/07-recording.mmd` | Sequence: consent, start, filtered capture, local JSONL, stop and discard |
| 08 | `docs/diagrams/08-panel-routes.mmd` | State diagram of the nine UI surfaces (six panel routes and the three floating surfaces) |
