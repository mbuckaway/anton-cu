# Anton-CU — architecture

| Item | Value |
|---|---|
| Repo | `mbuckaway/anton-cu` |
| Status | Target architecture. The original application's source is not in this workspace; the fact base is behaviour-level (`docs/source-inventory.md:718`). The target sources live in `crates/` and `apps/AntonCU/`. |
| Ports | macOS 14+ arm64 first. Windows and Linux later behind the same `cu-core` traits; their platform crates are owned by other agents. |
| Region | One local machine. No region, no cloud, no server. |

**Companion documents.** `docs/source-inventory.md` — the fact base. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — the target design narrative. `docs/DESIGN.md` — the how. `docs/ui/README.md` — the UI build contract index; its set is `UI-INVENTORY.md` (controls), `UI-DATA-MAP.md` (service bindings), `UI-BEHAVIOUR.md` (focus/VoiceOver), `UI-DESIGN-SYSTEM.md` (tokens/icons/motion), `UI-COPY-DECK.md` (copy), `UI-GEOMETRY.md` (measured geometry), `UI-LOCALISATION.md` (string catalog), `UI-GAP-REGISTER.md` (decisions and residuals) and `UI-PLATFORM-SEAM.md` (portable vs macOS-only surface). `docs/runbooks/mockups-to-mac-app.md` is the path from a frozen mockup set to a signed Mac app. `mockups/README.md` — UI routes, states and test ids.

**Precedence.** For observed source behaviour, `docs/source-inventory.md` wins. For target design, this document wins. For implementation detail, `docs/DESIGN.md` wins. Inside this document, the RD register in §1.1 wins over prose.

> **Review corrections**
> - The original trusted channel was XPC. This port removes NSXPC entirely and keeps one authenticated UDS control plane (RD-2). Every XPC parity row is `fixed`, never `match`.
> - `RD-7` and `RD-10` are cited by the fact base but were previously undefined (`docs/source-inventory.md:717`); both are defined here.
> - The depth-bound conflict (`docs/source-inventory.md:653`) is resolved to 63 (RD-5).
> - The wire-key casing gap (`docs/source-inventory.md:661`) is resolved to snake_case (RD-5A).
> - The token-comparison contradiction (`docs/source-inventory.md:656`) is resolved to constant-time compare (RD-2).

## 1. Purpose and scope

Anton-CU is a local-only desktop-control service for AI agents on macOS. An agent observes the desktop, acts on it, and verifies the effect through one local control plane. The product is a menu-bar app plus a per-user service: no cloud, no account, no telemetry, no TCP or loopback listener and no remote client.

**In scope now**

- The 21 tools: observation (`list_apps`, `list_windows`, `get_window`, `get_app_state`, `get_window_state`), system state (`subscribe_system_state`, `get_system_state`, `unsubscribe_system_state`), activation (`launch_app`, `activate_window`), input (`click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `perform_secondary_action`, `paste`, `drag`, `drag_paths`) and diagnostic (`debug_tap`) (`docs/source-inventory.md:165-185`; the three system-state tools are the 0.7.10 addition, `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json`).
- `ANTON-CU-UDS-1` over a 0600 Unix socket with a 0600 runtime token (RD-2).
- An MCP stdio front-end as a separate invocation and a UDS client (RD-4).
- Bounded accessibility observation, screenshot attachments and background input (RD-5, RD-6).
- Opt-in local recording (RD-8).
- A SwiftUI shell: menu bar, nine UI surfaces (six panel routes plus the floating onboarding card, HUD and preview) (RD-3).
- User-initiated update from GitHub Releases (RD-9).

**Out of scope**

- Browser-bridge functionality: no extension, relay daemon, WebSocket, store or CDN install. Only the `Browser bridge` panel route seam is in scope (RD-10).
- Telemetry, analytics, crash reporting, remote configuration, background update polls and every cloud dependency (RD-7).
- TCP, loopback listeners, LAN discovery, wildcard binds and remote clients.
- Windows and Linux implementations. Their crates must be able to implement the same core traits; no platform type may leak into `cu-core`.
- A vendor agent kernel and a deterministic playback engine. The source has no playback engine (`docs/source-inventory.md:712`).

### 1.1 Architecturally-significant decisions

| ID | Decision |
|---|---|
| RD-1 | **Workspace crates.** `crates/cu-core` owns protocol, state and tool contracts; `crates/cu-macos` owns the platform implementation; `crates/cu-service` owns the daemon, the UDS server and the MCP front-end; `apps/AntonCU` is the SwiftUI shell and is presentation only, built to the frozen UI contract in [`docs/ui/README.md`](ui/README.md). The core/platform seam exists now because Windows and Linux are assigned to other agents. |
| RD-2 | **One authenticated local control plane.** `ANTON-CU-UDS-1` over a 0600 Unix socket, a 0600 runtime token compared in constant time, and peer-audit-token code-signature validation performed from Rust. There is no NSXPC and no Mach service. The original XPC trusted channel is deliberately not ported; its parity rows are `fixed`. |
| RD-2A | **Autostart and socket ownership (extension).** A per-user launch agent, registered by the app, starts the service with `RunAtLoad` and restarts it after an abnormal exit. The service binds, chmods and watches the socket itself. launchd socket activation is not used, so bind ownership stays in Rust and behaves the same on Windows and Linux. |
| RD-3 | **Thin SwiftUI shell.** The shell is a UDS client only: `MenuBarExtra`, `NSPanel`, onboarding card, HUD, preview, built to the frozen UI contract in [`docs/ui/README.md`](ui/README.md). It owns presentation state only — route stack, focus, selection, window size and visibility — and holds no tool logic, no observation logic, no permission decision and no persistence beyond that view state. Design goal: about 3,000 lines of production Swift (a guideline tracked in review, not a gate). |
| RD-4 | **Capability stays in the service.** The MCP stdio front-end is a separate invocation of the same binary and a UDS client; it does not link the engine in-process. |
| RD-4A | **Admin messages are not tools (extension).** Status, permission, desktop-access, recording and update operations use UDS `admin` messages outside the frozen 21-tool method set. Admin messages are accepted only from peers matching the Anton-CU app identity. |
| RD-5 | **Observation contract.** A snapshot id plus element index plus screenshot id binds an action; the saved accessibility page lease lives 60 s; entries are held per pid with pinning; capture is bounded to about 4,000 nodes, depth 63, 2 MiB of attribute text and about 5 s. |
| RD-5A | **Wire casing is frozen (extension).** UDS JSON keys are snake_case verbatim as observed. Rust and Swift in-memory names may be camelCase, but the wire mapping is explicit and tested; the wire wins. |
| RD-6 | **Background, cursor-safe input.** Input uses `CGEventPostToPid` and a runtime-loaded SkyLight layer via `dlopen`/`dlsym`; there is no global post, no IOHID and no cursor warp. Effects are verified and stale references are refused before input. |
| RD-7 | **No telemetry, no TCP listener, one egress.** No telemetry, analytics, crash reporting, remote config or update poll; no TCP listener and no loopback listener. The only TCP client is one user-initiated `TcpStream` from `cu-macos::safari_automation` to the service's own `safaridriver` child (R-120); the only other network egress is a user-initiated GitHub Releases download. |
| RD-8 | **Recording is opt-in, visible, stoppable, filtered and local.** Storage only under `~/Library/Application Support/AntonCU/recordings/`; recordings are never uploaded. |
| RD-9 | **Distribution.** GitHub Releases; Developer ID Application and Developer ID Installer certificates, no privileged helper; notarized and stapled `.app` in a `.dmg` and a signed, notarized, stapled `.pkg` installing `AntonCU.app` to `/Applications` (**PKG is now a required release asset per owner direction 2026-12-17**); no distribution `.zip` (ZIP removed per owner decision 2026-12-17); hardened runtime; `SHA256SUMS` (two lines: DMG + PKG) plus minisign; arm64; user-initiated update. |
| RD-10 | **Browser bridge excluded.** No extension, daemon, installer or relay. The `Browser bridge` panel route and its four states are a presentation seam only. |
| RD-11 | **Identifiers.** Bundle `io.github.mbuckaway.anton-cu`; launch label `io.github.mbuckaway.anton-cu.service`; protocol `ANTON-CU-UDS-1`; environment prefix `ANTON_CU_`. |
| RD-12 | **Attachment integrity.** Anton-CU populates `sha256` on every attachment; the source declares the key but never populates it (`docs/source-inventory.md:356-358,684`). Deliberate target divergence; the attachment parity rows are `fixed`. |
| RD-13 | **`drag_paths` result envelope.** The target result adds a top-level `ok`; the source result struct omits it although its schema promises it (`docs/source-inventory.md:668`). Deliberate target divergence; the row is `fixed`. |
| RD-14 | **Desktop-access file envelope.** `desktop-access.json` uses a versioned envelope; the source schema is unrecovered (`docs/source-inventory.md:700`; Q6). Deliberate target divergence, already required by R-73; the row is `fixed`. |
| RD-15 | **Agent MCP configuration writer — local, opt-in.** The Dashboard's `Use Safari MCP` toggle writes a `safari-mcp` stdio entry (`command = /usr/bin/safaridriver`, `args = ["--mcp"]`) into the user-scope config of detected agents through per-agent adapters (Claude Code CLI, Codex `toml_edit`, Gemini JSONC, Kimi Code plain-JSON merge). Ownership is classified absent/equivalent/conflict; a user entry is never overwritten and a conflict shows a diff and is refused. Every write is journalled at `~/Library/Application Support/AntonCU/agent-setup.json` with backup, atomic write, read-back verification and rollback; removal touches only an entry that still matches what Anton-CU wrote. Anton-CU never wraps, spawns, proxies or bundles Apple's Safari MCP server and never runs `safaridriver --enable`. **Safari automation detection (extension).** There is no read-only API for Safari's Allow remote automation state: `safaridriver --diagnose` is a logging flag, not a status probe; `--enable` mutates and asks for a password (never run); the private `WebDriver.framework` exposes no public state API; and Safari's container preferences are TCC-gated. Detection is a two-step ladder. The **hint** is the boolean `AllowRemoteAutomation` in `~/Library/WebDriver/com.apple.Safari.plist`; `true` is a positive hint, while missing or `false` is never rendered as "off" (that file is also `--enable`'s authorisation cache, and the Safari 27 checkbox may not write it; writing it *does* enable the setting — verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1: write the key, quit Safari fully (Cmd+Q), reopen it, then the probe returns a session id, with `safaridriver --enable` not needed; `docs/runbooks/safari-automation.md`). The **authoritative** answer comes only from the user-initiated `mcp.safari.check` op: spawn `/usr/bin/safaridriver -p 0`, poll `GET /status` for about 3 s, then `POST /session` with `{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}`. A non-2xx `value.error == "session not created"` with a message matching `/Allow remote automation/i` is `Disabled`; a session id is `Enabled`; a timeout (a running Safari can accept the request and then time out after ~30 s) or any other answer is `Unknown`, never `Disabled`. Amends Q12. |
| RD-16 | **Safari automation write and Full Disk Access.** The service, not the shell (RD-3, R-90), performs the write: `mcp.safari.enable` checks Full Disk Access, backs up `~/Library/WebDriver/com.apple.Safari.plist`, writes `AllowRemoteAutomation = true` atomically, reads the value back, rolls back on mismatch and journals the outcome in the same file as RD-15. `~/Library/WebDriver` is gated by TCC `kTCCServiceSystemPolicyAllFiles`: `stat` succeeds without the grant, so the probe is `open(O_RDONLY\|O_DIRECTORY\|O_CLOEXEC)` — `EPERM` is a denial (`webdriver_plist_denied`), `ENOENT` means the directory does not exist yet. The grant cannot be prompted; the panel opens `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` and the user adds the app. After a successful write a running Safari still holds the old value, so the panel shows a **Restart Safari** dialog (instruct + Check Again; Anton-CU does not quit another app, which would need the Automation grant) and does not probe until Safari has restarted. Banned in both the app and the helper: `safaridriver --enable`, `sudo`, and reading or writing Safari's container preferences. |
| RD-17 | **Recording privacy (recovered).** `RecordFilter.disposition(for:)@0x1001f0308` / `disposition(pid:app:window:)@0x1001f0660` returns the constants `0x00@0x1001f06f8`, `0x80@0x1001f08ac/0x1001f08ec/0x1001f09cc`, `0x43@0x1001f09a4`, `0x02@0x1001f09bc`, `0x01@0x1001f09e4`; `RecordDisposition.reason.getter@0x1001efe4c` decodes bits 6–7 (`ubfx w8,w0,#6,#2`; class 0/1 → `w0 & 0x3f`, any other class → 4); reflection case names are `record`/`suppressed`/`dropped`, and the five `SuppressionReason` raw strings are `application_excluded`, `private_browsing_excluded`, `url_excluded`, `url_policy_blocked`, `browser_capture_private_page_excluded`. `Redactor.redactLines@0x10020bd48` / `@0x10020c334` applies 14 ordered rules in the source; the target adopts the 13 English-script rules (bearer; AWS `AKIA`/`ASIA`; `sk-`; `gh*`/`github_pat`/`xox`/`AIza`/Stripe/`eyJ`; English `key=value` password/secret/token, which preserves the key/separator and replaces the value; national-ID validated by `isValidChineseID`; phone; credit card validated by `passesLuhn`) and excludes the source's one CJK key=value rule by the English-only product decision with the seven replacement tokens `" [REDACTED_BEARER_TOKEN]"`, `[REDACTED_AWS_ACCESS_KEY]`, `[REDACTED_API_KEY]`, `[REDACTED_SECRET]`, `[REDACTED_ID_NUMBER]`, `[REDACTED_PHONE]`, `[REDACTED_CREDIT_CARD]`. Secure input uses `MacCapture.SecureInputProbing` / `SystemSecureInputProbe.ownerPID()@0x100125d68` / `RecordingCoordinator.pollSecureInput@0x10011ad90` with probe key `kCGSSessionSecureInputPID` and `RecordedEvent.secureInput: Bool?`; a `text_input` with `secureInput: true` carries no text. The target implements the recovered rules; fixtures `fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json` capture them, and RE8 `RT79`/`RT80` pin them (RE10 `RT102` audits them). |
| RD-18 | **MCP observation-state tracker (recovered).** `ServiceIPC.ObservationStateTracker.init(maxEntries:)@0x10029da6c` defaults `maxEntries` to 128 (caller `0x1000d58dc`: `mov w0,#0x80`). State is `entries: [Surface: Entry]`, `nextRevision: UInt64`, an `NSLock` and a `sessionID`, so the tracker is session-scoped. After an insert, when the entry count exceeds `maxEntries`, the tracker removes the minimum-revision entry (`min(by:)@0x10029e990`, `removeValue(forKey:)@0x10029ea28`). Methods include `decorate@0x10029dc18` and `reset@0x1002a6a04`. The target reproduces this tracker; fixture `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` pins it; RE5 `RT55` pins the target test. |
| RD-19 | **`debug_tap` is release-disabled.** The shipped 0.7.10 build lists `debug_tap` in `hello.methods` and the 21-tool `tools/list` with no observed runtime guard (`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`). Anton-CU release-disables the tap behind the `debug-tap` Cargo feature, with no environment override; the tool is absent from the release method list. Registered as D-22; the availability gate is implemented in RT08 (feature `debug-tap`, release method list omits `debug_tap`; core predicate `cu-core::tools::debug_tap::available`); the tap body is implemented in RE10 `RT97`. |
| RD-20 | **Golden-host adoption.** The macOS 27.3 (build 26C60) arm64 host is adopted as the plan's golden host with the recorded accepted deviations from the macOS 14 recipe: macOS 27.3 (26C60) instead of macOS 14, network on, and the daily-use user (`docs/spikes/17-observation-plane.md:94-98`, `docs/spikes/15-golden-host.md:5-8,49-57`). Fixed display scaling and synthetic-app provisioning were not accepted as deviations; they remain host-preparation/RT06 items. macOS 14 remains the deployment floor. Host OS drift (recorded 2026-12-18, confirmed 2026-12-20): the adopted host now runs macOS 27.4 (26D5036g) arm64; the drift is recorded and does not change the host model. The default `macos-15` gate uses the platform seam, the `test-platform` fake and committed fixtures. The golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`), not a GitHub CI job. Host facts: G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only, no key material or secrets recorded), signed harness `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app` with hardened runtime, and grants that follow the LaunchServices-launched signed bundle rather than a shell child attributed to its responsible parent. No `TCC.db` access, no `tccutil` grant path and no `sudo`. |
| RD-21 | **macOS 27.3 app-control grant path.** Below macOS 27.3 the guide opens Privacy and Security → Accessibility (`x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`). On macOS 27.3 and later the guide opens Privacy and Security → System and App Protection Override and instructs `+` → **Choose App** for the signed Anton-CU app. The service produces the guide variant and the shell renders it; `probe` and `ensure` keep their no-prompt and timeout semantics. The override pane deep link was verified on the golden host in RE7 `RT71` (macOS 27.4): no verified deep link exists, so the guide uses the Privacy and Security root fallback (`docs/DESIGN.md` Q15 resolved). The public trust probe does not report whether a grant came from Choose App or the broad override, so no scope-probe API is invented. |
| RD-22 | **Fine-grained permission posture.** The supported grant path on macOS 27.3 and later is per-app **Choose App** scoping for the signed Anton-CU app. **Bypass System Protections** is never instructed, requested, required or relied on. The development host's broad override is a recorded test-host fact only, never a product path. |
| RD-23 | **Typed render errors.** The renderer returns typed `RenderError::NegativeOffset` and `RenderError::NegativeLimit` for a negative node-page `offset` or `limit` instead of the 0.7.10 Swift `Collection.dropFirst`/`prefix` precondition trap (`fixtures/kimicu-0.7.10/ax/render-node-page.json`). The target follows the no-panic policy and aligns with the RE3 typed-trap policy (source arithmetic traps become typed errors). Registered as D-23; parity rows `ax09_render_node_page` and `ax16_page_limit_validation` are `fixed`. |
| RD-24 | **Strict invoke deadline.** The service requires a positive `deadline_ms` on `invoke` and supplies no default; an absent or non-positive `deadline_ms` is refused with `invalid_request` (`deadline_ms must be a positive integer`). The 180 s default is MCP-front-end-only. The source accepted an absent deadline per `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json`; registered as D-24; parity row `uds16_deadline_gate_and_default` is `fixed`. |
| RD-25 | **Approval on by default against a distinct secret.** `requires_approval_token` defaults to true (a deliberate tightening over the source's false per `fixtures/kimicu-0.7.10/uds/approval-policy.json`) and is compared in constant time against a distinct 0600 `~/Library/Application Support/AntonCU/runtime.approval` secret (36-byte UUID, mirroring the source `approvalTokenPath`; distinct from `runtime.token`; never logged, echoed or fixtured). The exempt set is `list_apps` and `get_app_state`; `get_window_state` requires the token. Registered as D-25; parity row `uds25_approval_policy` is `fixed`. |
| RD-26 | **Swift line-budget goal and O-14 layout (extension).** The ~3,000-line Swift target (RD-3, O-10) is a design goal tracked in review — not a hard gate, and not asserted by tests or CI (updated 2026-12-20). It covers production Swift sources only: `apps/AntonCU/Sources/**/*.swift` and `apps/AntonCU/Packages/ShellKit/Sources/**/*.swift` (tests excluded). The RE6 O-14 layout lands `apps/AntonCU/project.yml`, the local `Packages/ShellKit` package, `Sources/AntonCU/Resources/Localizable.xcstrings` and the two test runs; `xcodegen generate` is not run in the live gate until RE9's archive/signing (O-14). |

The three letter-suffixed ids are additions; no id was renumbered. RD-12 to RD-19 are appended after RD-11, RD-20 to RD-23 after RD-19, and RD-24 to RD-25 after RD-23, with RD-26 appended after RD-25; no existing id was renumbered or reused. Historical note (CI-1, 2026-12-16): the Swift line-budget scans excluded the gitignored `apps/AntonCU/.build/` tree with `-not -path '*/.build/*'`; the scans were removed on 2026-12-20 when the budget became a design goal (RD-26).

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

Anton-CU runs on one Mac for one logged-in user. The trust boundary is the machine plus the user's TCC grants (`docs/ANTON-CU-DESIGN-AND-FLOW.md:122`). No remote actor exists.

| Actor or system | Role | Trust |
|---|---|---|
| Local user | Grants TCC permissions, toggles desktop access, starts and stops recording, asks for updates | The authority |
| macOS TCC and window server | Accessibility, Screen Recording, input delivery, capture | OS-enforced |
| Local agent host | An MCP host or a direct UDS client that calls tools | Admitted by socket, token and signature policy |
| GitHub Releases | Release assets plus checksum and signature files | Untrusted transport; every asset is verified before use |
| Anton-CU | Menu-bar shell plus per-user service | Signed Anton-CU bundle |

Three context rules are absolute:

1. Nothing listens beyond the user's Unix socket: there is no TCP listener, no loopback listener and no Mach service (RD-2, RD-7). The one TCP client is the user-initiated `TcpStream` to the service's own `safaridriver` child (§7.2). The excluded browser bridge is the only component that would ever have used loopback, and it is not built (RD-10).
2. Every observation, input and recording path is local. No event, screenshot, tree, keystroke or recording leaves the machine (RD-7).
3. The only egress is a user-initiated HTTPS download of release assets, verified before use (RD-9).

The source's process model was one binary in two roles — accessory app and per-user daemon — with XPC and UDS entry points converging on one handler (`docs/source-inventory.md:439,443,446`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:100-116`). Anton-CU keeps that shape: one binary, the roles `service` and `mcp`, one UDS entry point.

Figure: `docs/diagrams/01-context.mmd`.

## 3. Planes and containers

| Container | Process | Language | Owns | Talks to |
|---|---|---|---|---|
| `AntonCU.app` shell | One `LSUIElement` app | Swift, SwiftUI/AppKit | Menu-bar item, panel route stack, onboarding card, HUD, operation preview, update UI | UDS client |
| `anton-cu service` | Per-user launch agent process | Rust (`cu-service`, `cu-core`, `cu-macos`) | UDS server, admission, tool engine, observation store, recording controller, update engine | UDS server, platform layer, state directory |
| `anton-cu mcp` | Separate invocation, one per agent host | Rust, same binary | JSON-RPC 2.0 line-delimited stdio, MCP tool surface, UDS client session | Agent host on stdio, service over UDS |
| Platform layer | Linked into the service | Rust FFI over macOS frameworks | AX, ScreenCaptureKit, input, TCC, launch and activation, code-signing, paths | macOS |

The browser bridge is not a container. It is a route seam in the shell (RD-10).

**Why one plane.** The original ran XPC for trusted clients and UDS for agents, with the same handler behind both (`docs/source-inventory.md:191-192`). Two transports meant two peer models, two lifecycle models and two test surfaces. RD-2 collapses them: shell, MCP front-end and local agents all use `ANTON-CU-UDS-1`. The trusted-client distinction survives as signature policy and as the admin tier (RD-4A), not as a second transport.

**Container lifecycle.**

- The app registers the per-user launch agent; the agent starts the service at load and restarts it after an abnormal exit (RD-2A). The service binds `~/Library/Application Support/AntonCU/runtime.sock` with mode 0600 and creates or reads `runtime.token` with mode 0600 (`docs/source-inventory.md:454`).
- The service runs a 15 s watchdog: it checks the listen fd and the socket path and rebinds when the fd is invalid or the path is missing or replaced. Rebind backoff is `min(0.5 * 2^retry, 30) s` (`docs/source-inventory.md:51-52`). Status is `stopped`, `rebinding` or `listening` (`docs/source-inventory.md:53`).
- The shell connects lazily on panel open, HUD action or preview; it reconnects with bounded backoff. It runs no background poll while the panel is closed.
- The MCP front-end connects on the first tool call, keeps one session for the process lifetime, and exits on stdin EOF (`docs/ANTON-CU-DESIGN-AND-FLOW.md:261-267`).
- No container binds a TCP or loopback port; the only listener is the AF_UNIX socket, and the only TCP client is the user-initiated `TcpStream` to the service's own `safaridriver` child (§7.2). This is a review rule and a static gate, not a runtime option (RD-7).

**Why the service owns the bind.** XPC's on-demand start disappears with XPC. The alternatives were launchd socket activation or a service that binds itself. RD-2A chooses the latter: the bind, chmod, watchdog and rebind logic stay one code path in Rust, are testable on all three platforms, and do not depend on launchd-specific socket semantics. The cost is a resident per-user daemon started at login, which is the same trust and footprint class as the original.

Figure: `docs/diagrams/02-containers.mmd`.

## 4. Component map

### 4.1 Crates and dependency rules

| Crate | Modules | Owns | Must not |
|---|---|---|---|
| `crates/cu-core` | `protocol`, `wire`, `uds`, `tools`, `observation`, `platform`, `session`, `pending`, `menuowners`, `admission`, `record`, `agentconfig`, `result`, `error`, `clock`, `paths`, `access` | Wire types and the frame/connection state machine in `cu-core::uds` (generic over `Read` + `Write`), the platform seam (`platform`: six core traits plus `ObservationProvider`), 21-tool catalog/schemas/alias map under `cu-core::tools`, session and pending state, menu-owner tokens, admission gate, cancellation tokens, observation model/bounds/snapshots/page lease/binding under `cu-core::observation`, recording pipeline, agent MCP configuration journal, ownership classification and adapters, typed results and errors | Depend on `cu-macos`, link AppKit, AX, ScreenCaptureKit, Security, or any macOS type |
| `crates/cu-macos` | `ax`, `capture`, `input`, `skylight`, `apps`, `windows`, `permissions`, `webdriver`, `launchd`, `lock`, `signals`, `codesign`, `agentconfig`, `paths` | AX reads and traversal, ScreenCaptureKit and JPEG encode, mask rules, `CGEventPostToPid`, SkyLight loading, app and window resolution, TCC probes, the Safari plist writer and Full Disk Access probe, agent registration, agent-host paths and CLI detection (Claude Code, Codex, Gemini, Kimi Code), peer audit token and SecCode validation (`codesign` is a safe wrapper over the single `ffi.rs` module, RS-7) | Expose macOS types across its public API except through core traits and opaque handles |
| `crates/cu-service` | `main`, `server`, `dispatch`, `watchdog`, `lifecycle`, `bootstrap`, `handlers`, `admin`, `recording`, `update`, `mcp` | The `anton-cu` binary, accept loop, connection lifecycle over `cu-core::uds`, deadlines and cancellation, 21 handlers, admin messages, recording controller, update engine, MCP stdio loop | Put engine logic in the shell or a second protocol |
| `apps/AntonCU` | `App`, `StatusItem`, `Panel`, `Routes`, `Onboarding`, `HUD`, `Preview`, `UDSClient` | Menu-bar access, route stack, onboarding card, HUD, preview, drawing, local view state | Decide tool behaviour, parse snapshots, hold permissions state as truth, or write the state directory |

Dependency direction is one-way:

```
apps/AntonCU  --ANTON-CU-UDS-1-->  crates/cu-service
                                     |-- crates/cu-core
                                     |-- crates/cu-macos
                                            |-- crates/cu-core
```

`cu-core` is the contract both sides of the platform seam share. `cu-macos` implements core traits. `cu-service` composes them. The Swift app depends on neither Rust crate; its only contract is the protocol (RD-1, RD-3).

### 4.2 Engine pipeline

Every surface converges on one engine (`docs/ANTON-CU-DESIGN-AND-FLOW.md:327-342`):

1. **Context entry** — parse arguments and caller context, build the cancellation token and deadline.
2. **Router entry** — cancellation check, desktop-access gate, recording and activity wrapper.
3. **Admission gate** — one execution at a time; drain maintenance at depth zero; cancellation checked before dispatch (`docs/source-inventory.md:92-96`).
4. **Dispatch** — per-tool handler selected by the frozen tag order, not the catalog order (`docs/source-inventory.md:187-192`).
5. **Handler** — observation, activation or input through `cu-core` contracts and `cu-macos` traits.
6. **Result** — `ok`, `verified`, `effect`, `verification_required`, `error_code` (`docs/source-inventory.md:250-254`).

The pipeline is identical for UDS `invoke` and for the MCP front-end; both are UDS clients after RD-2/RD-4. There is no second engine and no direct engine call from Swift.

**Admin tier (RD-4A).** `admin` messages are routed by the dispatcher but do not enter the 21-tool catalog. They carry `type: "admin"`, `op`, `id`, `session_id` and `args`, and reuse the response envelope. The ops are frozen here (17): `status.get`, `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `mcp.safari.enable`, `recording.start`, `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare`. The shell routes launch-at-login and menu-bar-icon writes through `settings.set`; the `Use Safari MCP` toggle routes through `mcp.safari.set` (RD-15) and the Safari write through `mcp.safari.enable` (RD-16); it never writes service state directly (RD-3). Admin ops are refused for peers that do not match the Anton-CU app identity, so a local agent cannot toggle desktop access, reconfigure another agent, start a recording, or drive an update even after it is admitted for tools. The admin surface has its own version field, `admin_version: 1`; adding an op is additive. The service caches agent detection per host home, so `status.get` and `mcp.safari.get` do not respawn host CLIs; `mcp.safari.set` refreshes and invalidates that cache, and `status.get {refresh_agents:true}` / `mcp.safari.get {refresh:true}` force a fresh detection (the Agents route's rescan uses it).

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
| `StatusItem` | `MenuBarExtra`-backed status item; a click opens the panel, there is no dropdown menu (`docs/ANTON-CU-DESIGN-AND-FLOW.md:271-274`) |
| `Panel` | Compact self-sizing `NSPanel` with a route stack, back button and per-route height |
| `Routes` | The nine surfaces below; no route holds business state beyond presentation |
| `Onboarding` | Floating permission card docked beside System Settings; two-step finish |
| `HUD` | Draggable, non-activating recording pill with elapsed timer, Stop and Discard |
| `Preview` | Floating operation preview: waiting, live, unavailable |
| `UDSClient` | One actor: connect, handshake, request correlation, response decode, reconnect with backoff |

The nine UI surfaces (six panel routes and three floating surfaces) and their frozen route identity (`mockups/README.md:52-62`, `docs/source-inventory.md:482-497`):

| # | Route | Purpose | Backend |
|---|---|---|---|
| 01 | `01-panel-dashboard` | Computer apps and Browser bridge rows, `Use Safari MCP` toggle with per-agent status (Claude Code, Codex, Gemini, Kimi Code), Safari automation status with a user-initiated check, the Restart-Safari dialog, permission row, version and update state | `status.get`, `update.check`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `mcp.safari.enable` |
| 02 | `02-computer-apps` | Desktop-access toggle, permission status rows including Full Disk Access, capability list | `desktop_access.set`, `permissions.ensure`, `permissions.guide` (used on macOS 27.3+ to resolve the pane for `open-accessibility-settings`) |
| 03 | `03-permissions-onboarding` | Floating card plus System Settings guide; Accessibility, Screen Recording and the Full Disk Access guide; finish and apply | `permissions.guide` |
| 04 | `04-browser-bridge` | Browser bridge states: not installed, verifying, connected, failed | None in this port (RD-10); Q11 |
| 05 | `05-agent-connections` | Detected agents (Claude Code, Codex, Gemini, Kimi Code), per-agent copy-only switches, copyable MCP stdio block and the Kimi Code config block; the only config writer is the Dashboard toggle | `status.get`; the write is route 01's `mcp.safari.set` (RD-15; Q12) |
| 06 | `06-recording-hud` | Recording timer, Stop, Discard with confirmation | `recording.*` admin ops |
| 07 | `07-operation-preview` | Waiting, live, unavailable; paused secondary preview; retry | `preview.get` (memory-only frame) |
| 08 | `08-settings-updates` | General settings, launch at login, menu-bar icon, conditional language picker (visible when more than one localization is available), user-initiated update check, About | `status.get`, `settings.get`, `settings.set`, `update.check`, `update.prepare` |
| 09 | `09-security-local-only` | Read-only local-only posture: permissions, no telemetry, no TCP or loopback listener, bridge excluded (RD-10) | `status.get` |

Routes 08 and 09 are Anton-CU additions, not recovered UI (`mockups/README.md:61-66`). Route case names and heights are not recovered (`docs/source-inventory.md:698`); the shell owns layout and Q7 records the resolution, with the measured heights frozen in [`docs/ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md). The onboarding card, HUD and preview are floating surfaces, not entries in the route stack. The presentation contract is `mockups/src/screens/control-spec.json` (schema 2), generated into `docs/ui-control-registry.json` and [`docs/ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md); its test ids become accessibility identifiers. A Swift line-budget design goal tracks RD-3 (RD-26).

The shell renders from the UI build contract, one document per concern:

| Concern | Document |
|---|---|
| Control inventory, roles, states, ids | [`docs/ui/UI-INVENTORY.md`](ui/UI-INVENTORY.md) |
| Service op / shell-state bindings | [`docs/ui/UI-DATA-MAP.md`](ui/UI-DATA-MAP.md) |
| Focus, keyboard, VoiceOver | [`docs/ui/UI-BEHAVIOUR.md`](ui/UI-BEHAVIOUR.md) |
| Tokens, icons, materials, motion | [`docs/ui/UI-DESIGN-SYSTEM.md`](ui/UI-DESIGN-SYSTEM.md) |
| Copy and error text | [`docs/ui/UI-COPY-DECK.md`](ui/UI-COPY-DECK.md) |
| Panel/HUD/preview geometry | [`docs/ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md) |
| String catalog (English ships; additional languages by resource) | [`docs/ui/UI-LOCALISATION.md`](ui/UI-LOCALISATION.md) |
| Closed UI decisions and residuals | [`docs/ui/UI-GAP-REGISTER.md`](ui/UI-GAP-REGISTER.md) |
| Portable vs macOS-only surface | [`docs/ui/UI-PLATFORM-SEAM.md`](ui/UI-PLATFORM-SEAM.md) |
| Index and change process | [`docs/ui/README.md`](ui/README.md) |

`docs/ui/README.md` lists the same set; the cross-doc conformance epic RE11 keeps the references current and verifies them by review (no automated docs gate; the docs gate was removed 2026-12-21).

Figure: `docs/diagrams/08-panel-routes.mmd`.

### 4.4 Platform layer

`cu-macos` implements six core traits. The set is the portability seam; Windows and Linux implement the same six.

| Trait | macOS implementation | Facts the implementation must keep |
|---|---|---|
| Observation | AXUIElement multi-attribute reads, 0.2 s messaging timeout, traversal budget | One multi-copy per node; 4000 nodes, depth 63, 2 MiB text, 5 s monotonic deadline; cancellation polled per node and wins over the deadline (`docs/source-inventory.md:283-298`) |
| Capture | ScreenCaptureKit single-shot, ImageIO JPEG, crop and mask | Screen-recording preflight throws immediately without prompting; `showsCursor` off; auth dialog windows masked (`docs/source-inventory.md:336-348`) |
| Input | `CGEventPostToPid`, SkyLight via `dlopen`/`dlsym`, optional signed keyboard; `cu-macos::input` owns the delivery seams (type_text, scroll, set_value, select_text, secondary_action, paste, drag, drag_paths, key batch, click) | No global post, no IOHID, no cursor warp; missing SkyLight symbols degrade, never fall back to global post; `in10`/`in12`/`in13`/`in16`/`in17` production seams are stubbed or return typed `PlatformError::Unavailable` (documented residual limitation) (`docs/source-inventory.md:372-376`) |
| Permissions | TCC probes and the polling waiter | Probe without prompting; timeout returns current values, not an error (`docs/source-inventory.md:462-467`) |
| Process and windows | Workspace launch, pid resolution, window list, app classification | Launch never activates; window identity is pid plus window id; Chromium flags are load-bearing (`docs/source-inventory.md:198-204,315-317`) |
| Security and installation | Peer audit token, SecCode checks, launch agent registration; `cu-macos::codesign` is a safe wrapper over the single `ffi.rs` module (RS-7) | 32-byte `LOCAL_PEERTOKEN` (zeroed); every configured team/bundle/designated-requirement criterion must match; `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`; per-user agent, no privileged helper (`docs/source-inventory.md:81-86,443-446`) |

The AX observation seam is `ObservationProvider` in `cu-core::platform` (per-node attribute reads, messaging timeout, Chromium classification/priming, snapshot capture and readback); `cu-macos::ax` implements it, and app listing is folded into the Process and windows trait rather than a seventh trait (`AppLister` was folded into `ProcessAndWindows`).

Two additional core utilities — a monotonic clock and path resolution — are tiny traits so tests can inject them. No other platform abstraction is introduced.

All platform FFI lives in the single `cu-macos::ffi` module (RS-7); `cu-macos::codesign` is the safe accept-time wrapper (getpeereid + getuid, 32-byte `LOCAL_PEERTOKEN` with zeroing, full-match SecCode policy, `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`, `require_peer_token` on the absent-token path, unsigned-override gating with release absence) and `cu-macos::input` owns the input delivery seams. The production macOS seams for `in10` (set_value Electron Clear→Type), `in16` (background drag), `in12` (secondary_action native-sheet/menu observation), `in13` (paste renderer preparation and md/html formats) and `in17` (drag_paths stroke delivery), plus the `set_value` native-sheet/focus-click branches, are stubbed and injected-seam-only: `crates/cu-macos/src/input/set_value.rs:343-359`, `crates/cu-macos/src/input/secondary_action.rs:732-792`, `crates/cu-macos/src/input/paste_deliver.rs:443-452,1209-1225` and `crates/cu-macos/src/input/drag_paths_deliver.rs:460-464`. Their fixtures and gate tests exist or are named, so those rows (`in10`, `in12`, `in13`, `in16`, `in17`; `U-31`, `U-51`, `U-52`, `U-53`, `U-33`) remain residual `unverified` (owner: RE4 follow-up / RE10 parity audit). A real signed-peer positive test remains golden-host ENTRY (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).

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
| Result | `id`, `ok`, `request_id`, `session_id`, `value`, `attachments[]`, optional `error`, `error_code` | `id` is echoed as received; nil optionals are omitted (`docs/source-inventory.md:42,248`) |
| Attachment | `id`, `screenshot_id`, `window_id?`, `mime_type`, `byte_length`, `data_base64`, `sha256` | Five keys observed in the source; Anton-CU populates `sha256` on every attachment (RD-12; `docs/DESIGN.md` §2.3) (`docs/source-inventory.md:356-358`) |
| Admin | `type: "admin"`, `admin_version`, `op`, `id`, `session_id`, `args` | Frozen op set in §4.2; app-identity peers only (RD-4A) |

Wire keys are snake_case verbatim (RD-5A). Tool names, result keys, error codes and recorded filenames are never renamed. The capability map is the 14 observed keys, including `moves_real_pointer:false`, `supports_audio_recording:false` and `requires_approval_token` from policy (`docs/source-inventory.md:73`).

### 5.2 Observation data model

| Concept | Rule |
|---|---|
| Snapshot | Per-pid entry with a minted UUID snapshot id, capture time, nodes, windows, primary window id, truncation flag and reasons (`docs/source-inventory.md:122-132`) |
| Binding | An action references `snapshot_id` plus `index` plus `screenshot_id`, optionally `window_id`; a stale or foreign binding is refused before input |
| Page lease | Saved accessibility page lives 60 s from start; expiry yields the byte-exact stale-page error and requires a new page (`docs/source-inventory.md:127,129`) |
| Pinning | An action target per pid pins the observed id so the next action resolves the same element even if the tree shifted (`docs/source-inventory.md:124`) |
| Paging | `offset` 0..4000, `limit` 1..1000 default 120; `offset > 0` requires a snapshot id; paging requires `mode=ax` and an explicit app or pid (`docs/source-inventory.md:298`) |
| Capture bounds | 4000 nodes, depth 63, 2,097,152 UTF-8 bytes of attribute text, 5 s monotonic traversal deadline, 0.2 s AX messaging timeout (`docs/source-inventory.md:132,284-288,295`) |
| Screenshot | JPEG attachment, window or region capture, auth-dialog masking, blank flag; at most 3 extra windows per `get_app_state`, 10 s capture cap (`docs/source-inventory.md:336-348`) |
| Burst context | Optional reuse of the front window for rapid steps: default 2000 ms, frame epsilon 2.0, invalidated by key, anchor, frame or window change (`docs/source-inventory.md:138-141`) |

Snapshots, anchors, leases and burst contexts are memory only. They do not survive a service restart, and no snapshot is written to disk.

### 5.3 On-disk state

| Path | Mode | Owner | Contents |
|---|---|---|---|
| `~/Library/Application Support/AntonCU/` | 0700 | Service | State root |
| `…/runtime.sock` | 0600 | Service | AF_UNIX stream listener |
| `…/runtime.token` | 0600 | Service | 36-byte UUID token, no trailing data (`docs/source-inventory.md:454`) |
| `…/runtime.approval` | 0600 | Service | 36-byte UUID approval secret, distinct from `runtime.token`, mirroring the source `approvalTokenPath` (RD-25); never logged, echoed or fixtured |
| `…/runtime.sock.lock` | 0600 | Service | Single-instance bind lock |
| `…/settings.json` | 0600 | Service | Launch-at-login, UI preferences, recording limit |
| `…/desktop-access.json` | 0600 | Service | Desktop-access toggle, versioned envelope (RD-14; Q6) |
| `…/recordings/<session>/events.jsonl` | 0700 dir, 0600 file | Service | One JSON object per line, `schemaVersion: 2` (`docs/source-inventory.md:551`) |
| `…/recordings/<session>/session.json` | 0600 | Service | Session id, start and end, end reason, paths, suppressed counts, task-only flag (`docs/source-inventory.md:574`) |
| `…/recordings/<session>/actions.jsonl` | 0600 | Service | Agent action journal sidecar; filename is port-defined because the source name is unknown (`docs/source-inventory.md:583,716`) |
| `…/agent-setup.json` | 0600 | Service | Agent MCP configuration journal: agent, scope, path, hash of what Anton-CU wrote, outcome (RD-15) |
| `…/backups/<name>.<timestamp>.bak` | 0700 dir, 0600 file | Service | Pre-write backups of agent config and of the Safari plist |
| `~/Library/WebDriver/com.apple.Safari.plist` | file mode | **Safari / TCC** | External, TCC-protected (`kTCCServiceSystemPolicyAllFiles`). Anton-CU writes only `AllowRemoteAutomation`; a missing or `false` value is never read as "off" (RD-16) |

Settings and desktop-access writes take an exclusive file lock and use write-to-temp plus rename. There is no database, no cache directory and no log directory that holds user content. The recordings path is the only user-content store (RD-8). The Safari plist is the only file Anton-CU writes outside its own state root, it is owned by Safari's TCC domain rather than by Anton-CU, and every write is backed up first (RD-16; PR-16).

### 5.4 Retention and lifecycle

- Snapshots, anchors and leases are dropped on service exit and invalidated on a new publish.
- The runtime token lives until the app is reinstalled or the user rotates it (Q3). It is never logged.
- Recordings live until the user discards or deletes them. A stopped session is finalised; a discarded session directory is removed; an interrupted session is marked interrupted at next start, never silently presented as complete (`docs/source-inventory.md:576`).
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
5. The front-end writes one JSON-RPC response line to stdout. Malformed input becomes a JSON-RPC error; EOF exits the process (`docs/source-inventory.md:269`).

The front-end never links the engine (RD-4). A crashed or exited front-end loses only its own session; the service and other clients continue. Figure: `docs/diagrams/05-mcp-tool-call.mmd`.

### Flow 3 — Observe, act, verify

1. `get_app_state` captures a bounded tree, publishes a snapshot and mints a snapshot id, and saves a 60 s page lease (`docs/source-inventory.md:130`).
2. The reply carries rendered text, the snapshot id, the screenshot id and pagination state.
3. An action references the snapshot id, an element index and a screenshot id.
4. Before any input, the service validates the binding, the lease age and the pinned target; a stale or foreign reference is refused (`docs/source-inventory.md:126,131`).
5. Input posts to the target pid only; the handler verifies the effect by readback, movement, menu observation or screenshot (`docs/source-inventory.md:391-403`).
6. The result reports `ok`, `verified`, `effect` and `verification_required`; unconfirmed delivery is `unverifiable`, never a silent success (`docs/source-inventory.md:250-254`).

Failure paths: expired page lease, stale window, stale screenshot, desktop access off, permission missing, deadline, cancellation. Figure: `docs/diagrams/06-observe-act-verify.mmd`.

### Flow 4 — Recording

1. Recording starts from a consented MCP request: an agent calls `event_stream_start` or `event_stream_start_task`, the MCP front-end prompts with `elicitation/create`, and only an accepted answer forwards `recording.start{consent:true}` to the service (RD-8; Q8). The shell has no start control (UI-GAP-REGISTER G-12) and only renders the HUD from `recording.status`.
2. The service acquires the single-session lock, creates the session directory, arms the event tap and the AX observer, and replies with the session id and start time (`docs/source-inventory.md:570-584`).
3. The shell shows the HUD with a local elapsed timer; the HUD is non-activating and draggable.
4. Events are normalised, filtered and redacted; only record decisions reach `events.jsonl`; the action journal records agent tool calls (`docs/source-inventory.md:541-566`).
5. Stop finalises `session.json`; Discard confirms and removes the directory. The 1800 s default limit finalises the session and tells the user (Q9).
6. No event is uploaded; the recordings path is local only.

Figure: `docs/diagrams/07-recording.mmd`.

### Flow 5 — Panel route lifecycle

1. A status-item click opens the panel at Dashboard.
2. Dashboard opens Computer apps and Browser bridge through their trailing chevrons, Agent connections through its link, and Settings through the gear; Settings opens Security; each pushed route returns with Back.
3. Dashboard or Computer apps can raise the permissions onboarding card; finishing returns to the route that raised it (`docs/source-inventory.md:494-497`).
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

The runtime token is a shared secret readable by any same-user process with filesystem access. It is necessary but not sufficient: the peer audit token plus SecCode policy is what keeps an unrelated same-user process out unless the explicit developer override is enabled (Q4). This is the source's practical gate (`docs/source-inventory.md:81-86`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:219-226`).

### 7.2 No public inbound, one egress

- The only listener is an `AF_UNIX` stream socket in the state directory, mode 0600. No process in this design binds a TCP or loopback port; the excluded browser bridge is the only component that would ever have used loopback, and it is not built (RD-10).
- There is no TCP listener, no loopback listener, no Mach service, no Bonjour, no LAN discovery and no relay.
- The only TCP client is the Safari automation probe (R-120): one user-initiated `TcpStream` from `cu-macos::safari_automation` to the ephemeral port of the service's own `safaridriver` child. It connects, binds nothing, carries no user data and runs only on an explicit `mcp.safari.check`; the module holds the single `#[allow(clippy::disallowed_types)]`, and that allow ships nowhere else (RD-15). The Safari plist write (RD-16) is a local file write, not egress.
- The only other egress is a user-initiated HTTPS request to GitHub Releases for update assets. It carries no user or machine data and runs only on an explicit user action (RD-7, RD-9).
- Static gates: a workspace scan fails on `TcpListener`, `UdpSocket` or `NWListener` anywhere, on `TcpStream` or `NWConnection` outside `cu-macos::safari_automation`, and on an HTTP server dependency in `cu-core`, `cu-service` or `cu-macos`; `cargo deny` rejects network server crates. A planted `TcpListener` in the probe module fails the same scan (RT104).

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
| Arguments | Re-encode through the schema; decode failure is a typed `bad args` result for input tools (`docs/source-inventory.md:383`) |
| Observation | Binding, lease age, pid, window and app selector validated before use (`docs/source-inventory.md:126`) |
| Response | Over 8 MiB re-encodes as `response_too_large`; still oversize closes (`docs/source-inventory.md:41`) |

### 7.5 Operator gate

- **TCC** — Accessibility and Screen Recording are probed without prompting; the app guides but never bypasses TCC. Below macOS 27.3 the guide opens Privacy & Security → Accessibility; on macOS 27.3 and later it opens Privacy & Security → System & App Protection Override and instructs `+` → **Choose App** for the signed Anton-CU app, with a Privacy and Security root fallback until the pane deep link is verified (RD-21; Q15). **Bypass System Protections** is never instructed, requested, required or relied on (RD-22). There is no `TCC.db` access, no `tccutil` grant path and no `sudo`. Input Monitoring is advisory unless a feature needs it (`docs/ANTON-CU-DESIGN-AND-FLOW.md:301-321`).
- **Full Disk Access** — there is no prompt API. The app probes `~/Library/WebDriver` with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` and, when it gets `EPERM`, opens System Settings ▸ Privacy & Security ▸ Full Disk Access and refuses the Safari write with `webdriver_plist_denied`. `stat` is not a probe: it succeeds without the grant. The grant is all-or-nothing on macOS 27.2 (RD-16; PR-16).
- **Desktop access** — a separate persisted toggle; desktop-driving tools are refused with `desktop_access_denied` when off. Turning it off blocks new requests and lets an in-progress operation finish (`docs/source-inventory.md:473-475`).
- **Recording** — start requires an admin request carrying explicit consent; the HUD is visible for the whole session; stop and discard are always available (RD-8; Q8).
- **Update** — check, download and apply are user actions; a live recording or in-flight operation blocks apply (RD-9; Q13).

### 7.6 Secrets and storage

| Secret | At rest | In memory | In logs |
|---|---|---|---|
| Runtime token | 0600 file, 36-byte UUID | Compared constant-time; never copied into a reply | Never |
| Update signatures | Public keys shipped in the app | Used to verify assets | Public data only |
| Recording content | 0600 under the recordings path | Filtered and redacted before write | Never |
| Screenshots | Never persisted by the service | Base64 in a response attachment | Never |

### 7.7 Blast radius and failure posture

The service runs as the user, not root. The launch agent is per-user; no privileged helper or system extension exists (RD-9). The `.pkg` is a Developer ID Installer-signed container that installs `AntonCU.app` to `/Applications`; it contains no scripts and no privileged helper, and it does not change how the service runs. A compromised service can do what the user can do through TCC, which is why the input surface is pid-scoped, observation is bounded, references are validated, and recording is opt-in.

When a permission, token, signature or verification check fails, the operation is refused with a typed error. There is no fallback to a less safe path — in particular, a missing SkyLight symbol never causes a global event post (`docs/ANTON-CU-DESIGN-AND-FLOW.md:623-624`).

| Threat | Mitigation |
|---|---|
| Untrusted local process connects to the socket | Same-uid peer, audit token, SecCode policy, token in constant time, unsigned override off |
| Malicious web page reaches a local service | No browser bridge, no TCP listener and no loopback listener; the bridge route is a static seam (RD-10) |
| Prompt-injected agent tries a destructive action | Desktop-access gate, typed failure, verified effects, admin tier reserved for app-identity peers |
| Token theft from the state directory | 0600 file, mode-0700 directory, signature requirement, rotation (Q3) |
| Tampered update | SHA-256 plus minisign verification before staging; staged bundle identity verified; backup and rollback (RD-9) |
| Stale reference drives the wrong element | Snapshot binding, 60 s page lease, pinning, stale errors before input (RD-5) |

### 7.8 Supply chain

Releases are built from a tagged commit on arm64 macOS, signed with a Developer ID Application certificate, hardened at runtime, notarized and stapled; the `.pkg` is signed with the Developer ID Installer identity, notarized and stapled, and installs `AntonCU.app` to `/Applications`. Assets are the `.dmg`, the required `.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and its minisign signature `SHA256SUMS.minisig` (four assets). PKG is now a required release asset per owner direction 2026-12-17. No distribution `.zip` is shipped (owner decision 2026-12-17); there is no privileged helper, system extension or kernel extension. There is no Sparkle feed, no auto-update and no remote configuration. The update client verifies checksum and signature before use and keeps a recovery journal for rollback (RD-9).

## 8. Deployment and coexistence

### 8.1 Artifacts

| Artifact | Contents | Verification |
|---|---|---|
| `anton-cu-<version>-arm64.dmg` | Notarized `AntonCU.app` with the bundled launch agent plist | Developer ID Application signature, notarization ticket, SHA-256 |
| `anton-cu-<version>-arm64.pkg` | Developer ID Installer-signed product archive installing the notarized, stapled `AntonCU.app` to `/Applications` | `pkgutil --check-signature`, `spctl --assess --type install`, notarization ticket, SHA-256 |
| `SHA256SUMS` | One line per distribution artifact (the `.dmg` and the `.pkg`; two lines) | Compared before use |
| `SHA256SUMS.minisig` | minisign signature over `SHA256SUMS` | Verified with the project public key |
| Source archive | Tagged source, no prebuilt binary | Optional, user choice |

A release publishes four assets: the `.dmg`, the `.pkg`, `SHA256SUMS` and `SHA256SUMS.minisig`. PKG is now a required release asset per owner direction 2026-12-17 (signed with the Developer ID Installer identity, notarized and stapled, installs `AntonCU.app` to `/Applications`). No distribution `.zip` is shipped (removed per owner decision 2026-12-17). There is no privileged helper, no system extension and no kernel extension (RD-9).

### 8.2 Install and registration

1. The user mounts the `.dmg` and drags `AntonCU.app` to `/Applications`, or installs the `.pkg`, which places `AntonCU.app` in `/Applications`.
2. First launch registers the per-user launch agent via `SMAppService` and writes the bundled plist reference. The service starts at load (RD-2A).
3. The service creates the state directory with mode 0700 and the token if absent; the app opens the panel at Dashboard.
4. TCC grants are requested through the onboarding guide, which follows the service-returned OS variant: the legacy Accessibility pane below macOS 27.3 and Privacy & Security → System & App Protection Override with `+` → **Choose App** on macOS 27.3 and later (RD-21; RD-22). Grants follow the LaunchServices-launched signed bundle identity, not a shell child attributed to its responsible parent (RD-20). A Developer ID signature change re-prompts; grants are never inherited from another app (`docs/source-inventory.md:467`).

### 8.3 Update procedure (user-initiated)

1. **Check** — the user selects Check for updates; the service queries GitHub Releases for this repository. No machine or usage data is sent.
2. **Download and verify** — assets, `SHA256SUMS` and the minisign signature are fetched; a checksum or signature mismatch aborts with a typed error.
3. **Stage** — the new bundle is assembled in a temporary directory and its identity and signature are verified again.
4. **Prepare** — the service writes a recovery journal and a backup reference, then reports ready. A live recording or in-flight operation blocks this step (RD-9).
5. **Apply** — the shell spawns the short-lived `anton-cu update` helper. The helper stops the agent, replaces the bundle and restarts the agent; the previous bundle is kept until the new one reports healthy (Q13).
6. **Rollback** — any failure restores the backup, restarts the agent and reports the failure. There is no unattended retry and no background poll (`docs/ANTON-CU-DESIGN-AND-FLOW.md:556-573`; Q13).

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
- Rollback keeps the previous `.app` and the recovery journal until the new version has served one successful session. The state directory schema is forward-only within a minor version; a downgrade that cannot read the settings version refuses rather than guessing.

## 9. Cross-cutting

### 9.1 Observability

There is no telemetry, no analytics and no crash reporting (RD-7). Local diagnostics are compact JSON lines on stderr: request id, method, error code and stage timings, emitted only for failures and interruptions (`docs/source-inventory.md:105`). launchd captures stderr; the service does not create a user-content log directory. The shell shows typed failures in the panel. Recording is the only persistent activity record, and it is opt-in.

### 9.2 Error and result taxonomy

- Transport and admission errors use the eight frozen codes plus `response_too_large` (`docs/source-inventory.md:74-75`).
- Tool failures use stable `error_code` values such as `stale_window`, `native_sheet_guard`, `ax_window_move` and `desktop_access_denied` (`docs/source-inventory.md:382,671`).
- Permission failures carry a recovery record naming the permission, entry point and retry-after (`docs/source-inventory.md:384`).
- Design-addition failures are typed too: `webdriver_plist_denied` when Full Disk Access is missing (no retry, guide only) and `safari_restart_required` when Safari has not been restarted since the write (`docs/DESIGN.md` §7.1).
- `ok` means the call executed; `verified` means a postcondition was positively observed; `effect` is the qualitative outcome; `unverifiable` means delivered but not confirmed (`docs/source-inventory.md:250-254`).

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
| Update staging and backup | Until one successful session after apply, then deleted |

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

- New OS support means implementing the six core platform traits and the `ObservationProvider` seam in a new crate, not forking the core (RD-1; `docs/ANTON-CU-DESIGN-AND-FLOW.md:595-596`).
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
