# Anton-CU — project plan

| Item | Value |
|---|---|
| Project | Anton-CU — a local-only macOS desktop-control service for AI agents, ported from KimiCU 0.7.10 |
| Repo | `mbuckaway/anton-cu` |
| Sources | `docs/source-inventory.md` (KimiCU 0.7.6 historical fact base); `docs/PARITY.md` (177-row cutover gate; 0.7.10 oracle sha256 `30185f52…398`), pinned to commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`); `artifacts/*.json`; `mockups/**` |
| Lens | macOS 14+ deployment floor, golden host the adopted macOS 27.3 (26C60) arm64 host with the recorded accepted deviations from the macOS 14 recipe (RD-20), one local machine, local-only; Rust workspace (`cu-core` / `cu-macos` / `cu-service`) plus a thin SwiftUI shell (`apps/AntonCU`); no telemetry, no cloud; the browser bridge is a UI seam only |
| Status | **Plan of record.** RE1 is **DONE** (merged to `main` via PR #14 with `Gate success` green; branch deleted): the Phase-0 evidence records `10`–`16` and `18`, the Rust workspace (`crates/cu-core`, `crates/cu-macos`, `crates/cu-service`), the Swift shell skeleton (`apps/AntonCU`), the merge gate (`.github/workflows/ci.yml`), `scripts/fixtures-verify.sh` and the `fixtures/kimicu-0.7.10/` tree exist; the RE1 audit is remediated. **RE2 — Observation plane is DONE** (merged to `main` via PR #15 with `Gate success` green on the PR head; squash-merged; branch deleted): all 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed at merge with 746 tests green, coverage 96.58% lines / 95.31% branches (4560/618), 30 fixtures verified, and the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is in `docs/spikes/17-observation-plane.md`, with real-AX conformance remaining ENTRY for the `tcc-integration` lane. **Remediation merged:** the 2026-12-16 supermoon audit (39 items) remediation phases 1–4 are on `main` via PR #17 (`2ef6490`, squash; branch deleted) — 945 tests in the default nextest profile, 34 fixtures verified (31 at merge plus three RE3 static screenshot fixtures), RD-23/D-23 and RT11A added, CI-1 Swift line-budget fix applied. **RE3 — Screenshots and attachments is IMPLEMENTED ON BRANCH on `topic/re3-screenshots` (PR #18 pending merge; the branch includes `origin/main` via a clean merge):** RT29–RT34 implementation is complete with 1082 tests passed, 0 skipped, coverage 92.73% lines (7184/7747) / 92.12% branches (958/1040), 34 fixtures verified, and PARITY §6 13/13 rows (12 match, 1 fixed); golden-host real-SCK conformance was executed 2026-12-17 and is GREEN with the signed temp bundle `ca.buckaway.anton-cu.harness` (display 2048x857, subregion 320x200, window 989x646, all `status: ok`; evidence in `docs/spikes/05-screencapturekit.md`), auth-dialog masking remains proven by the TCC-free `shot06` seam/fixture test (no live auth dialog used), and the `tcc-integration` GitHub job is planned/not present (O-13). RE4+ remain Not started. Every remaining task below is an obligation with a named proof, not a claim. |

**Companion specs:** `docs/REQUIREMENTS.md` (`R-01`..`R-121`, the frozen requirement register this plan decomposes), `docs/ARCHITECTURE.md` (RD-1..RD-23, planes, flows), `docs/DESIGN.md` (the how: crates, concurrency, data contract, tests), `docs/PARITY.md` (`RFR-1`..`RFR-13`, ten matrices, divergences, unverified register, blocking), `docs/ANTON-CU-DESIGN-AND-FLOW.md` §14–§15 (flows and design requirements), `docs/CI-AND-RELEASE.md` (merge gate and release pipeline), `mockups/README.md`, `mockups/src/screens/control-spec.json`, the generated `docs/ui-control-registry.json` (frozen UI contract, schema 2, 120 controls), and `docs/ui/README.md` + its UI document set (the UI build contract; see §2.3).

**Plan realism.** This is a strangler port, not a rewrite deadline. There is no source tree, no oracle and no test suite to port (Gap 2); the port therefore moves seam by seam, and each seam flips only when its parity rows read `match` or `fixed` and its named gate test is green. "Phase done" means the Exit gate passes, never that the code compiles or the calendar ran out. Sizes are T-shirt estimates and task counts, not dates: 123 tasks of roughly one writer-day each, 11 phases, one critical path through the observe → act → verify core. Anything the pinned evidence cannot settle is carried as an `OPEN:` with options or a `BLOCKING:` with the exact decision needed — never as "later".

---

## 1. High-Level Overview

**What is being built.** Anton-CU is a per-user service plus a menu-bar shell. An agent observes the desktop, acts on it and verifies the effect through one local control plane. The product is one signed binary in the roles `service`, `mcp` and `update`, one authenticated AF_UNIX socket (`ANTON-CU-UDS-1`), 21 frozen tools, a SwiftUI presentation shell with nine UI surfaces (six panel routes plus three floating surfaces, 120 registered controls), opt-in local recording, and user-initiated updates from GitHub Releases.

**Fixed vocabulary.** These words have one meaning in every document and task:

| Word | Meaning |
|---|---|
| **Service** | The per-user `anton-cu service` process: UDS server, admission gate, dispatcher, handlers, observation store, recording controller, update engine |
| **Shell** | `AntonCU.app`, SwiftUI/AppKit, `LSUIElement`, a UDS client that draws only |
| **MCP front-end** | A separate invocation (`anton-cu mcp`), one per agent host, JSON-RPC 2.0 line-delimited stdio, a UDS client; never in-process with the engine |
| **Plane** | A capability family: control plane (UDS/admin/MCP), observation, capture, input, recording, update |
| **Seam** | One wire object, tool, capture path, input path, recording path or panel surface with a parity row and a gate test |
| **Walking skeleton** | One job end-to-end through every layer it will ever cross: `hello` → `invoke` → `list_apps` → typed result → shell status |
| **Parity row** | A row in `PARITY.md`; status `match` / `fixed` / `mismatch` / `unverified` |
| **Cutover** | A seam flipping from `unverified`/`mismatch` to `match`/`fixed` with its named gate test green |
| **Admin tier** | UDS `type:"admin"` messages, `admin_version:1`, app-identity peers only (RD-4A) |
| **Fixture** | A committed, hashed evidence file under `fixtures/kimicu-0.7.10/<area>/` that pins one observed contract |

**Build philosophy.** One engine, one gate, one protocol. Observation before input, because input cannot be correct without a snapshot and a lease. Walking skeleton before any feature, because the plane, peer gate, envelope, engine and shell transport must be proven together before the first tool is believed. Every fact becomes a fixture; every divergence becomes an RD; every task leaves a test in the merge gate.

### 1.1 MVP vs post-port

**MVP (this plan, RE1–RE10).** The 21 tools plus two pseudo-tools; `ANTON-CU-UDS-1` over a 0600 socket with a 0600 token and signature-checked peers; the MCP stdio front-end; bounded accessibility observation and paging; ScreenCaptureKit screenshots with attachments; cursor-safe background input across all ten input tools; the service-side consent and local HUD for recording; nine shell routes and onboarding; the opt-in `Use Safari MCP` agent-configuration writer (RD-15); launch-agent lifecycle and install/uninstall; signed, notarized, round-trip-proven GitHub Releases; user-initiated updater with rollback; zero telemetry, no TCP listener and no loopback listener, with one user-initiated `TcpStream` client to the service's own `safaridriver` child (R-120).

**Post-port (not decomposed here).** `cu-windows` and `cu-linux` implementing the same six platform traits; a browser bridge as a separate, loopback-only, authenticated component with its own doc set; the attachment `sha256` field as the registered target-only divergence (RD-12/D-19); richer recording playback is **not planned at all** — the source has no playback engine.

**Never.** Telemetry, analytics, crash reporting, remote configuration, background update polls, TCP/LAN control, a vendor agent kernel, prompt orchestration, model hosting, or a second transport.

### 1.2 Scope, exclusions, change control

**In scope now.** Exactly `REQUIREMENTS.md` rows `R-01`..`R-121` (active). The source of truth for source behaviour is `docs/source-inventory.md`; for target design, `docs/ARCHITECTURE.md`; for cutover status, `docs/PARITY.md`.

**Excluded, with the decision recorded.** 47 telemetry surfaces and 56 browser-bridge surfaces, zero retained (`source-inventory.md:731-781`); the browser bridge survives only as route `04-browser-bridge` (`R-85`, RD-10); the recording playback engine does not exist and is not invented (Gap 62); the XPC/Mach surface is deliberately replaced by the UDS admin tier (RD-2, RD-4A); `KIMICU_SETUP_ALLOW_UNSIGNED` is not carried (`DESIGN.md` §2.3).

**Change control.** A new requirement takes the next free `R-id` in its band (`R-19A`, `R-59A`) and a new task takes a letter suffix (`RT42A`) with the *next free* trace number if a new `RFR` were ever added; no existing id is renumbered. A new epic is not created for a subsystem: if a new outcome is needed, it enters the register as `RE11` only after an architecture decision. Deferral is not a status: work is either decomposed now, raised as `OPEN: <question> — <options> — <evidence>`, or raised as `BLOCKING: <decision/dependency> — <exact decision needed>`. No task may start behind an unresolved governing probe, and every blocking item names the dependent phase (§7.3).

**Figures.** `docs/diagrams/01-context.mmd` … `08-panel-routes.mmd` (index in `ARCHITECTURE.md` §10) are the picture set; this plan does not restate them.

---

## 2. EPICS

An epic here is an **operator outcome**, not a subsystem. Each is INVEST at scale: independent enough to sequence, valuable on its own, sized to one phase, testable through its Exit gate.

### 2.1 Register

| Epic | Outcome | Size | Phase | Owns | Status |
|---|---|---|---|---|---|
| `RE1` | An agent can connect to the real socket, call `list_apps`, and see the result in the shell; CI is green on the walking skeleton | XL | 0–1 | Workspace and crate skeleton; protocol/framing; paths and token; UDS bind/accept/send; hello + invoke + `list_apps`; shell transport; merge gate | DONE |
| `RE2` | An agent can observe any app or window: bounded AX tree, rendered text, snapshot id, page lease, list/get window and app tools | L | 2 | `cu-macos::ax`, `cu-core::observation`, `cu-core::tools` (catalog), `list_windows` / `get_window` / `get_app_state` / `get_window_state` / `launch_app` / `activate_window` | DONE — merged via PR #15; branch deleted |
| `RE3` | An agent can see the screen: window, app, region and display captures with masks and JPEG attachments | M | 3 | `cu-macos::capture`, `cu-core::screenshot`/`attachment`, preview frame store | IMPLEMENTED ON BRANCH — golden-host conformance green, PR #18 pending merge |
| `RE4` | An agent can act safely: click, type, key, scroll, set, select, secondary action, paste, drag and drag-paths, verified and cursor-safe | XL | 4 | `cu-macos::input`/`skylight`, `cu-core::input`, ten input tools, context-menu recovery, burst context | Not started |
| `RE5` | A full client can use the complete control plane: cancel, deadlines, menu handoff, peer signatures, approval, admin ops and the MCP front-end | L | 5 | `cu-core::uds` (dispatch, cancel, deadline, pending, menu, peer, approval, admin), `cu-service::mcp` | Not started |
| `RE6` | A user can operate Anton-CU from the menu bar: nine routes and 120 registered controls, onboarding, permissions, agent connections, and the opt-in `Use Safari MCP` writer that configures four agents and enables Safari automation | L | 6 | `apps/AntonCU` panel, routes, onboarding, preview route, snapshot tests; `cu-core::agentconfig`, `cu-macos` agent detection and `cu-macos::webdriver` | Not started |
| `RE7` | Anton-CU survives login, restart and reinstall: launch agent, TCC re-prompt, mode-correct state, watchdog and uninstall | M | 7 | `cu-macos::launchd`/`permissions`/`paths`, service lifecycle, install/coexistence | Not started |
| `RE8` | A user can record a consented, visible, filtered and local session, and stop or discard it | XL | 8 | `cu-core::record`, `cu-service::recording`, HUD, MCP recording tools | Not started |
| `RE9` | A user can install a signed, notarized, verified release and update it deliberately, with rollback | L | 9 | Packaging, signing/notarization, checksums/minisign, release guard, round-trip, updater | Not started |
| `RE10` | The gate is closed: zero unverified/mismatch rows, all blockers decided, 1.0 rehearsed and documented | L | 10 | `debug_tap`, blocking RDs, fixture closure, security sweep, rollback drill, cutover record | Not started |
| `RE11` | The UI build contract stays wired and drift-gated: every UI doc referenced from the plan and epics, the trace matrix current, and the reference check green through 1.0 | S | 6–10 (continuous) | UI doc trace matrix, reference gate, cross-doc audit, index upkeep, 1.0 lock | Not started |

### 2.2 Epic → deliverables → depends-on

| Epic | Deliverables (the artifacts that must exist) | Depends on |
|---|---|---|
| `RE1` | Cargo workspace + Swift package; `docs/spikes/` Phase-0 evidence set + `scripts/fixtures-verify.sh`; `.github/workflows/ci.yml` with the `Gate success` aggregator; `FrameCodec`, hello, invoke, `list_apps`; shell status card; `-P integration: ws01::ws01_hello_invoke_list_apps` | Phase-0 spike records (`docs/spikes/`) |
| `RE2` | AX traversal/read/render; snapshot store and 60 s page lease; the catalog with 21 schemas and aliases; six observation/activation tools and three system-state tools (`RT17A`); ax01–ax19 gate tests | `RE1` |
| `RE3` | ScreenCaptureKit capture, masks, JPEG, five-key attachments; shot01–shot13 gate tests; preview frame store | `RE2` |
| `RE4` | Pid-scoped delivery + SkyLight; ten input tools; editor-write ladder; context-menu recovery; burst; in01–in24 gate tests | `RE2`, `RE3` |
| `RE5` | Full UDS dispatch/cancel/deadline/menu/peer/approval/admin; MCP stdio front-end; uds01–uds33 + mcp01–mcp07 gate tests | `RE1`–`RE4` |
| `RE6` | Nine routes (120 registered controls), navigation, onboarding, agent connections (four agents), the `Use Safari MCP` writer, the Full-Disk-Access-gated Safari plist write with the Restart-Safari dialog, preview route; route snapshot suite; 3,000-line gate | `RE5` |
| `RE7` | Launch agent, TCC runtime including the Full Disk Access probe, mode-correct state, watchdog, install/uninstall, coexistence; up08/up09 + lifecycle integration tests | `RE6` |
| `RE8` | Consent + session + sources + normalise + filter + redact + storage + limit + HUD; rec01–rec18 gate tests | `RE4`, `RE5`, `RE6` |
| `RE9` | `release.yml` guard, signed/notarized/stapled assets, `SHA256SUMS` + minisign, round-trip job, updater; up01–up10 gate tests | `RE7`, `RE8` |
| `RE10` | `debug_tap` gated; blocking RDs; U-01…U-50 audited green; security sweep; rollback drill; cutover record and 1.0 notes | `RE1`–`RE9` |
| `RE11` | UI-contract trace matrix; check-docs UI-reference check; cross-doc conformance audit; index upkeep; 1.0 UI lock | `RE6`, `RE10` |

---

### 2.3 UI contract references

The shell and its controls are specified by the ten `docs/ui/` documents. Each epic cites the subset
it consumes; RE6 and RE11 cite all ten. `scripts/check-docs.sh` check 4 enforces the references.

| Doc | Purpose | Referenced from |
|---|---|---|
| `docs/ui/README.md` | index, authority, naming, security | ARCHITECTURE, DESIGN, PROJECTPLAN, RE1, RE6, RE11 |
| `docs/ui/UI-INVENTORY.md` | controls, roles, states, ids | ARCHITECTURE §4.3, DESIGN §6.8, RE1, RE6, RE10, RE11 |
| `docs/ui/UI-DATA-MAP.md` | service op / shell-state bindings | ARCHITECTURE §4.3, DESIGN §6.8, RE2–RE11 |
| `docs/ui/UI-BEHAVIOUR.md` | focus, keyboard, VoiceOver | ARCHITECTURE §4.3, DESIGN §6.8, RE2–RE11 |
| `docs/ui/UI-DESIGN-SYSTEM.md` | tokens, icons, materials, motion | ARCHITECTURE §4.3, DESIGN §6.8, RE6, RE11 |
| `docs/ui/UI-COPY-DECK.md` | copy and error text | ARCHITECTURE §4.3, DESIGN §6.8, RE6–RE11 |
| `docs/ui/UI-GEOMETRY.md` | panel/HUD/preview geometry | ARCHITECTURE §4.3, DESIGN §6.8, RE1, RE2, RE3, RE6–RE11 |
| `docs/ui/UI-LOCALISATION.md` | string catalog and extensible localisation (English ships; the language picker appears when more than one localization is present) | ARCHITECTURE §4.3, DESIGN §6.8, RE6, RE11 |
| `docs/ui/UI-GAP-REGISTER.md` | closed decisions and residuals | ARCHITECTURE §4.3, DESIGN §6.8, RE5, RE6, RE7, RE8, RE10, RE11 |
| `docs/ui/UI-PLATFORM-SEAM.md` | portable vs macOS-only surface | ARCHITECTURE §4.3, DESIGN §6.8, RE6, RE11 |

## 3. PHASES

Every phase is a **vertical slice**: it crosses service, core, platform and (where applicable) shell, and it delivers one operator-observable outcome. A phase is never "the schema phase" or "the API phase". Each phase carries `Owner`, `Entry`, `Prove`, `Exit`. Phase 0 is the de-risk spike gate; Phase 1 is the walking skeleton; nothing in a later phase starts before its Entry is true.

### Phase 0 — De-risk spike gate (`RE1`)

**Owner:** `tech-lead-re` (probe execution) with `cu-core` and `cu-macos` reviewers.
**Entry:** the pinned evidence set is present (`docs/source-inventory.md`, `docs/PARITY.md`, `artifacts/*.json`, `mockups/**`) and the tree is committed at the pin (F-9 closes); the plan's golden host is the macOS 27.3 (26C60) arm64 host adopted with the recorded accepted deviations from the macOS 14 recipe — macOS 27.3 (26C60) instead of macOS 14, network on, and the daily-use user (RD-20; `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md:94-98`); fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items (`docs/spikes/15-golden-host.md:5-8,49-57`); macOS 14 remains the deployment floor; the default `macos-15` gate uses the platform seam, `test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`).
**Prove:** each probe in `docs/spikes/NN-<slug>.md` records what was run, the observed result, the fixture produced, the decision it unblocks, and any `BLOCKING:` — including failed probes, which are never deleted.

**Exit:**
- `docs/spikes/` holds `00-README.md`, the seven capability spikes (01–07) and the evidence records numbered 10–16 and 18 (RT01–RT08), each with an evidence path, a status (`PASS`, `PASS (n/m checks; remainder deferred to RTnn)`, or `FAIL`) and the decision it unblocks.
- Every captured fixture is under `fixtures/kimicu-0.7.10/<area>/`, listed in `manifest.json` with a SHA-256, and `scripts/fixtures-verify.sh` passes offline from a clean checkout.
- The AX depth/payload conflicts (`U-20`, `U-22`, `B-7`), recording privacy (`U-39`, `U-41`, `U-42`, `B-8`), MCP state bound (`U-11`, `B-1`) and `debug_tap` policy (`B-5`) each have a recorded PASS result, an RD, or a `BLOCKING:` that names the dependent phase: B-7 is resolved by the 2026-12-14 re-disassembly fixtures (depth 63; `nodes` +0x50), B-8 by RD-17, B-1 by RD-18 and B-5 by RD-19/D-22; no `BLOCKING:` remains. Attachment `sha256` (`B-3`) and the `drag_paths`/desktop-access divergences (`B-11`) are already resolved by RD-12, RD-13 and RD-14.
- `scripts/fixtures-verify.sh` fails on a tampered fixture (negative test), and no application code exists yet.

### Phase 1 — Walking skeleton (`RE1`)

**Owner:** `tech-lead-core`.
**Entry:** Phase 0 Exit passes; the fixtures needed by framing, hello and `list_apps` are committed; the macOS runner label and toolchain pins are available.
**Prove:** a real shell connects to a real service over the real socket, completes `hello`, invokes `list_apps` with a positive deadline, receives the typed result, and renders the service status and app count; the same flow is a gate test, and the gate is green on `main`.

**Exit:**
- `-P integration: ws01::ws01_hello_invoke_list_apps` drives the real socket on the golden host: `hello` → `invoke` → `list_apps` → envelope with `id`/`request_id`/`session_id`, and the shell renders the reply.
- `Gate success` is the only required check and is green; every heavy job runs or the aggregator fails (a skipped job is red).
- Coverage is ≥90% line **and** ≥90% branch with non-zero counts on the workspace, and the only exclusion is `src/main.rs`.
- No tool other than `list_apps` is registered; `hello.methods` advertises the frozen 21 names but the dispatcher refuses unimplemented tools with a typed error.
- The Swift shell builds, passes its smoke test, and stays inside the line budget.

### Phase 2 — Observation plane (`RE2`)

**Owner:** `tech-lead-platform` (AX) with `tech-lead-core` (store/render).
**Entry:** Phase 1 Exit; the depth and payload fixtures (`RT01`, `RT02`) are committed, so the phase's first task `RT17` can freeze the 21 names, schemas and tag order before any observation handler depends on them.
**Prove:** `get_app_state` on a synthetic 4,000-node tree returns a rendered page, a UUID snapshot id, truncation reasons and a page lease; paging within 60 s succeeds, the 61st second returns the exact stale-page string, and a foreign `snapshot_id` is refused before any action.

**Exit:**
- `ax01`–`ax19` gate tests are green; the six fixture-gated rows (`U-20`–`U-25`) are closed by RT28 from the RT01/RT02 evidence, or the phase is blocked and no input task starts.
- The 4,000-node/depth-63/2 MiB/5 s fixture truncates at the documented boundary with `truncated: true [reasons]`.
- `readPage` returns all six byte-exact failures in the pinned validation order; an expired lease zeroes and requires a new page.
- `list_windows`, `get_window`, `launch_app`, `activate_window` pass their success and refusal fixtures; `launch_app` never raises.
- The shell display of a rendered tree or a stale-page error is **not** an RE2 deliverable: the UI contract makes the shell an `admin`-only UDS client that never parses an observation (`docs/ui/UI-DATA-MAP.md` §1); the display is deferred to the UI contract / RE11 (sheet §11 item 5).

### Phase 3 — Screenshots and attachments (`RE3`)

**Owner:** `tech-lead-platform` (capture).
**Entry:** Phase 2 Exit; Screen Recording is granted to the signed Anton-CU bundle on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) launched via LaunchServices; the capture preflight case is reachable on that host, while the default `macos-15` gate uses the platform seam, `test-platform` fake and committed fixtures.
**Prove:** a window capture with a synthetic auth dialog present returns a JPEG attachment with the dialog blanked, the five source keys plus the RD-12 `sha256`, and a correct `byte_length`; a capture without the permission throws immediately.

**Exit:**
- `shot01`–`shot13` gate tests are green — including `shot08_pixel_payload` (`U-27`) from the `screenshots/pixel-payload.json` fixture — and `U-26`–`U-28` are closed by the RT30–RT32 fixtures, or the phase is blocked.
- The attachment dict has the five source keys (`id`, `screenshot_id`, `mime_type`, `byte_length`, `data_base64`) plus `sha256` over the decoded image bytes (RD-12/D-19).
- The auth-dialog mask test proves `com.apple.SecurityAgent` and `com.apple.LocalAuthentication.UIAgent` windows are blanked.
- An 8 MiB+ encoded response produces `response_too_large` and then a close if still oversize.
- `get_app_state` attaches at most three extra windows and ships a partial result with a warning when the 10 s cap is hit.

### Phase 4 — Input plane (`RE4`)

**Owner:** `tech-lead-input`.
**Entry:** Phase 2 and Phase 3 Exit; the input delivery fixtures (`RT34`, `RT36`, `RT44`) are either committed or explicitly recorded as `unverified` with a named fixture and a blocking note; Accessibility is granted to the signed bundle on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) through Privacy & Security → System & App Protection Override → `+` → Choose App (RD-21, RD-22), launched via LaunchServices; the default `macos-15` gate keeps the seam, fake and fixtures.
**Prove:** a bound `click` and a bound `type_text` drive a synthetic app, the effect is verified by readback, an unverifiable delivery reports `unverifiable` and is not retried, and a static scan finds no `CGEventPost(`, no IOHID and no cursor warp in the workspace.

**Exit:**
- `in01`–`in24` gate tests are green; `U-29`–`U-33`, `U-35`–`U-36` and `U-50` are closed by the RT37–RT47 fixtures (`U-34` is retired by RD-19/D-22 and `in18` is `fixed`; RT97 implements the release-gated tap), or the phase is blocked.
- Static test: no `CGEventPost(`, no `CGWarpMouseCursorPosition`, no IOHID symbol; the only post is `CGEventPostToPid`.
- The editor-write ladder refuses a pending write without a `format == "text"` continuation and never clears the field on failure.
- `drag_paths` refuses on cursor intrusion or button-down, does not roll back a mid-batch abort, and reports `delivered/total`.
- The context-menu recovery aborts within 2.5 s when identity, cursor or button counters change.

### Phase 5 — Control surfaces (`RE5`)

**Owner:** `tech-lead-core` (UDS) with `tech-lead-security` (peer/approval).
**Entry:** Phase 1–Phase 4 Exit; the Phase-0 UDS probe (`RT05`) has pinned the token, deadline and approval facts; a signed test peer exists on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) launched via LaunchServices.
**Prove:** an unsigned same-user client is rejected at accept; a signed app-identity client completes `hello`; an agent client can `invoke` a tool but is refused every admin op; `cancel` and deadline expiry each complete exactly once; the MCP front-end performs the same tool call over UDS and exits on EOF.

**Exit:**
- `uds01`–`uds33` gate tests are green (`match` or `fixed`); the fixed rows carry their D-entries; no Mach service or NSXPC symbol is present.
- Peer tests prove signed acceptance, unsigned rejection, the override's absence from release, and a 32-byte audit-token read.
- The admin tier's frozen ops are reachable only from the app identity; unknown op → `invalid_request`; `admin_version:1` is stable.
- `mcp01`–`mcp07` are green, including line-delimited JSON-RPC, the 21-tool surface, tool-vs-transport error separation and the over-UDS transport.
- `cancel`/deadline/disconnect complete a request exactly once and emit one interruption JSON line.

### Phase 6 — Menu-bar app and onboarding (`RE6`)

**Owner:** `tech-lead-ui`.
**Entry:** Phase 5 Exit; the UI control spec is frozen in `mockups/src/screens/control-spec.json`; `docs/ui-control-registry.json` (schema 2, 120 controls) is generated, not hand-edited; the OS-aware permission guide copy, routing and accessibility labels are frozen in the `docs/ui/` contract (RD-21, RD-22); the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (RD-20).
**Prove:** a click on the status item opens Dashboard; every route is reachable and returns with Back; the onboarding card returns to the route that raised it; a snapshot test per route matches the frozen test ids.

**Exit:**
- Nine route snapshot tests are green and all 120 registered controls are accessibility identifiers.
- The language picker (`choose-language`) appears on Settings & updates only when the bundle offers more than one localization; with English only it is hidden, and a language choice persists shell-locally through `host:set-language`.
- The presenter is one `LSUIElement` with one status item; there is no Dock icon and no dropdown menu.
- The browser route performs no install, poll, WebSocket or network call (static assertion).
- The onboarding flow completes two steps, renders the service-returned OS-aware guide variant (never instructing Bypass System Protections; RD-21, RD-22), and returns to the raising route.
- The Swift line-count gate is green; the shell contains no tool or observation logic.
- `U-46` is answered by RT60/RT68 (route heights from the measured `docs/ui/UI-GEOMETRY.md`/`ui-measurements.json`, case names the frozen slugs) and closes when `fixtures/kimicu-0.7.10/ui/panel-navigation.json` lands; RT103 re-runs it.
- The `Use Safari MCP` toggle (`toggle-safari-mcp`, `safari-mcp-status`) is off by default; on, it configures only detected agents — Claude Code, Codex, Gemini and Kimi Code — through the per-agent adapters, refuses a conflict with a diff, and never overwrites a user entry (RD-15; R-116–R-119).
- The same toggle performs the Safari write through `mcp.safari.enable`: Full Disk Access is checked first, the plist is backed up, written atomically and read back, and a missing grant refuses with `webdriver_plist_denied` (RD-16; R-121).
- When Safari is running after a write, the Restart-Safari dialog (`restart-safari-dialog`) is shown with Later / Check Again / Open Safari, and the probe is not run until Safari restarts.
- The `Safari automation` line (`safari-automation-status`, `check-safari-automation`) reports `Not verified` / `Checking…` / `Disabled` / `Enabled` / `Unknown` from a user-initiated probe, stays separate from the toggle, never runs `safaridriver --enable`, and never renders a missing value or a failed handshake as "off" (R-120, RT113).
- The UI doc gates are green: `node scripts/gen-ui-registry.mjs --check` and `bash scripts/check-docs.sh` run in the merge gate; `bash scripts/capture-mockups.sh` (18 screenshots, zero console errors) and `node scripts/measure-mockups.mjs --check` are green in the epic's validation and add no workflow job.

### Phase 7 — Lifecycle and install (`RE7`)

**Owner:** `tech-lead-platform` with `tech-lead-release`.
**Entry:** Phase 6 Exit; the Developer ID identity and a signed build exist; the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) can hold TCC grants across a restart for the signed bundle launched via LaunchServices under Choose App scoping (RD-21, RD-22).
**Prove:** first launch registers the agent; the service starts at load, is killed with `SIGKILL`, and is restarted by launchd; the socket and token are 0600 under a 0700 root; uninstall removes the agent; the original app can coexist without sharing a namespace.

**Exit:**
- Launch-agent integration test: `RunAtLoad`, `[anton-cu, service]`, no `MachServices`, restart after abnormal exit.
- Mode assertions: state root 0700, socket/token/settings/desktop-access 0600, lock file enforced single instance.
- TCC re-prompt test: a re-signed build launched via LaunchServices receives no inherited grant, the Choose App per-app grant path is exercised (RD-21, RD-22), and the onboarding path handles it.
- Full Disk Access probe test: `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` on `~/Library/WebDriver` maps `EPERM` to denied and `ENOENT` to absent, `stat` is never used as the probe, and a denied grant refuses the Safari write with `webdriver_plist_denied` (RD-16; R-77).
- Install/uninstall test: drag install, first-launch bootstrap, uninstall removes the agent and does not touch recordings without the user's choice.
- Coexistence test: distinct bundle, label, socket, token and recordings root; no state migration.
- The desktop-access file uses the versioned envelope fixed by RD-14/D-21 (`U-49` retired); RT72/RT73 and the `ui12` test prove the 0600 mode and the enabled/disabled semantics.

### Phase 8 — Record and replay (`RE8`)

**Owner:** `tech-lead-recording` with `tech-lead-security` (privacy).
**Entry:** Phase 4, Phase 5 and Phase 6 Exit; the privacy fixtures from RT03 are committed (captured 2026-12-14; B-8 resolved by RD-17); Accessibility and Input Monitoring state is known on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20).
**Prove:** a consented session records synthetic input and AX events into `events.jsonl` with `schemaVersion: 2`, the HUD shows elapsed time, Stop finalises `session.json`, Discard removes the directory, and no event leaves the machine.

**Exit:**
- `rec01`–`rec18` gate tests are green; `U-37`–`U-42` are closed by the RT77–RT80 fixtures and gate tests (the recording privacy fixtures were captured 2026-12-14; B-8 is resolved by RD-17); consent refusal from a tool-tier peer is green.
- Privacy fixtures prove the disposition order, private-browsing markers, redactor rules and secure-input payload handling before any recording row flips.
- The 1800 s limit fires once on an injected monotonic clock and finalises with an end reason.
- A second start is refused; an interrupted session is marked interrupted at next start, never complete.
- The HUD is floating, non-activating and always offers Stop and Discard with confirmation.
- No upload, no telemetry and no network call exists anywhere in the recording path.

### Phase 9 — Distribution and update (`RE9`)

**Owner:** `tech-lead-release`.
**Entry:** Phase 7 and Phase 8 Exit; the Developer ID Application and Developer ID Installer certificates, notarization credentials, minisign public key and secret are provisioned as named CI secrets and identity variables; `release.yml` exists.
**Prove:** a tag on `main` builds, signs, notarizes, staples, checksums, signs the checksums, publishes exactly four assets (`anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` with two lines, `SHA256SUMS.minisig`), and a fresh host re-downloads and verifies both containers; the updater moves N → N+1 and rolls back a forced failure.

**Exit:**
- Release guard: tag equals the root workspace version, commit is an ancestor of `origin/main`, `Gate success` is green; dispatch cannot mint a new tag.
- Round-trip: minisign verified before digests; the `.dmg` leg verifies signature, Gatekeeper, stapled ticket, `CFBundleShortVersionString` and `--version`; the `.pkg` leg verifies `pkgutil --check-signature` (Developer ID Installer), `spctl --assess --type install`, `stapler validate`, and the expanded payload's app signature/version/`anton-cu --version`; both negative tests fail closed.
- Exactly four assets are published (the `.pkg` is now a required release asset per owner direction 2026-12-17, signed with the Developer ID Installer identity and installing `AntonCU.app` to `/Applications`), and a missing asset fails the job.
- Updater e2e on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) with the signed bundle launched via LaunchServices: check → verify → stage → journal → apply → restart → healthy; forced failure restores the previous bundle.
- A live recording or in-flight operation blocks apply and the UI says so; no background poll exists (test).
- `U-48` is closed by RT93/RT95: update state files and the recovery journal have pinned schemas.

### Phase 10 — Parity closure and 1.0 (`RE10`)

**Owner:** `tech-lead-program`.
**Entry:** Phase 1–Phase 9 Exit; every `fixed` row recorded so far cites an RD and a D-entry; the open blocking items and implementation-time `OPEN`s (including `Q15`) are enumerated in §7.3 and owned by RT98.
**Prove:** the `PARITY.md` gate summary reads zero `mismatch` and zero `unverified`; every `R-id` has at least one green gate test; a rollback and coexistence rehearsal passes; the cutover record is published.

**Exit:**
- `PARITY.md` ten-matrix total: 0 `mismatch`, 0 `unverified`; every `fixed` row has an RD, a D-entry and a regression test.
- All `R-01`..`R-121` active rows map to at least one green test; the two retired rows are excluded by design.
- The containment, no-telemetry, no-unsigned-peer and coverage gates are green on the release commit.
- Rollback/coexistence rehearsal passes on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) with the signed bundle launched via LaunchServices, and the previous bundle is retired only after one healthy session.
- `README`/`STATUS` and the runbooks describe the shipped state; no doc claims a not-yet-built fact.

---

## 4. DETAILED TASK BREAKDOWN

**`[KIND]` legend.** `NEW` = new target code or document with no source counterpart. `PORT` = reproduces an observed source contract (behaviour, bytes, bounds) in the target. `INFRA` = workspace, CI, packaging, signing or release plumbing. `TEST` = fixtures, probes, conformance suites and gate tests that are the deliverable. `DOC` = a document, register or runbook that is the deliverable. A `PORT` task still uses TDD; "port" describes the obligation, not the method.

**Task contract.** Each bullet is atomic (one writer agent, about one day, at most five acceptance criteria), names its writer agent, ends with exactly one trace pointer to an `RFR-n` defined in `PARITY.md`, and rolls up to exactly one epic. Every acceptance list is a *means of proof*, not an intention. Code tasks are TDD: the named failing test is committed first (Red), made to pass (Green), cleaned up (Refactor), and the phase gate validates coverage at 90% line and 90% branch. A task whose owner agent does not exist is a defect. A conjunctive title is allowed when its parts share one seam, one writer and one trace pointer, and the acceptance list names a test for each part (RT09, RT12, RT31, RT32 and RT93 are the accepted cases); any other conjunction is split.

**Source anchors per task group.** Every task that owns a module, crate, wire surface or table cites the inventory fact base; the anchor is recorded once per task group here and the bullet's `RFR-n` row in `PARITY.md` carries the same `source_oracle`. Tasks not listed are `INFRA`/`DOC` or conformance work whose boundary is named by the tasks they test.

| Source boundary (`docs/source-inventory.md`) | Owning tasks |
|---|---|
| UDS transport, framing, lifecycle, watchdog, status (30–54) | RT05, RT11, RT13, RT48, RT49, RT57, RT70 |
| Message dispatch, errors, hello/invoke/cancel/finish_cell (56–75) | RT14, RT48, RT49, RT50, RT52, RT56 |
| Peer policy, tokens, approval (77–86) | RT51, RT52, RT57 |
| Admission gate (88–96) | RT48, RT49 |
| Deadline, interruption, pending registry (98–116) | RT49 |
| Snapshot store, page lease, pinning (118–132) | RT21, RT22, RT23, RT28 |
| Burst context (134–141) | RT47 |
| Service-handler entry (143–149) | RT14, RT53 |
| Dispatch table and 21 tool contracts (158–217) | RT14, RT17, RT24–RT27, RT37–RT45, RT97 |
| Alias map and result envelope (219–264) | RT17, RT56 |
| AX capture, attribute read, rendering (279–309) | RT18, RT19, RT20, RT28 |
| Electron/Chromium classification (311–317) | RT27 |
| Snapshot payload and screenshot anchors (319–330) | RT02, RT21, RT28 |
| ScreenCaptureKit and attachments (332–359) | RT29–RT33 |
| Input substrate, SkyLight, signed keyboard (363–376) | RT35 |
| Input preflight, per-tool behaviour, context menu (378–426) | RT36, RT37–RT47 |
| Lifecycle, state layout, permissions, desktop access (430–475) | RT06, RT69–RT73, RT75 |
| Panel routes, menu owners, install/update (477–516) | RT59–RT68, RT107–RT116, RT93–RT95 |
| Recording sources, normalise, filter, storage (520–584) | RT75–RT86, RT102 |
| Recording control surfaces (586–595) | RT86 |
| Telemetry/browser-bridge exclusions (599–642) | RT65, RT104 |
| Gaps, exclusions, evidence provenance (646–827) | RT01–RT08, RT98–RT103, RT106 |

### RE1 — Walking skeleton (Phase 0 + Phase 1)

- **RT01 [TEST]** AX depth bound probe. Re-disassemble the pinned binary read-only and resolve depth 63 vs 64; commit `fixtures/kimicu-0.7.10/ax/depth-bound.json`. *Acceptance:* `docs/spikes/10-ax-depth.md` records the command, observed boundary, evidence path and the RD-5 decision (63); the fixture is hashed in `manifest.json`; `scripts/fixtures-verify.sh` passes; the U-20 row cites the fixture. *RFR-7.* `shell-code-writer`.
- **RT02 [TEST]** Snapshot payload layout probe. Resolve the `AxSnapshot`/`Entry` offset conflict (`nodes` +0x50 vs +0xa0) by one read-only re-disassembly; commit `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`. *Acceptance:* the spike records every disputed offset and the resolved layout; the fixture is hashed; `scripts/fixtures-verify.sh` passes; U-22 cites the fixture. *RFR-7.* `shell-code-writer`.
- **RT03 [TEST]** Recording privacy probe. Capture the `RecordDisposition` encoding, the redactor patterns/replacement token, and secure-input payload handling into `fixtures/kimicu-0.7.10/recording/{disposition-map,redactor,secure-input}.json`. *Acceptance:* the fixtures record the recovered raw values and the bounded evidence (captured 2026-12-14; B-8 resolved by RD-17: `[class:2][payload:6]` disposition encoding, 13-rule English-script redactor table, secure-input no-text rule); `docs/spikes/12-recording-privacy.md` records PASS and names the dependent tasks (RT79/RT80, audited by RT102). *RFR-10.* `shell-code-writer`.
- **RT04 [TEST]** State-schema probe. Pin the update state files and recovery-journal schema into `fixtures/kimicu-0.7.10/update/`, and record the desktop-access filename/`UnifiedState` shape and the `drag_paths` result envelope as source facts or registered target divergences (RD-14, RD-13). *Acceptance:* each pinned fixture is committed and hashed; the spike records which decisions are source facts vs target choices; `scripts/fixtures-verify.sh` passes; `U-48` cites its fixture, while `U-49` and `U-17` stay retired under RD-14/RD-13. *RFR-12.* `shell-code-writer`.
- **RT05 [TEST]** UDS dynamic probe. On the golden host, exercise framing, the hello token, absent `deadline_ms`, approval exemption and same-user peer acceptance against the pinned build; record the transcript and fixtures under `fixtures/kimicu-0.7.10/uds/`. *Acceptance:* the probe is read-only and re-runnable; the transcript pins each observed byte/count; discrepancies with `artifacts/kimicu-uds-protocol.json` are recorded as findings; `docs/spikes/14-uds-probe.md` names U-01…U-11 statuses. *RFR-1.* `shell-code-writer`.
- **RT06 [TEST]** Golden-host TCC probe. Record the macOS 27.3 (build 26C60) arm64 host adopted as the plan's golden host (RD-20) and its recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user), prove a rebuilt signed bundle launched via LaunchServices re-prompts for Accessibility and Screen Recording, and record the Input Monitoring probe state (Gap 46). *Acceptance:* the adopted host and its recorded accepted deviations are recorded in `docs/spikes/15-golden-host.md` and `docs/spikes/17-observation-plane.md:94-98` with macOS 14 retained as the deployment floor (RD-20); fixed display scaling and synthetic-app provisioning are not treated as accepted deviations and remain host-preparation/RT06 items (`docs/spikes/15-golden-host.md:5-8,49-57`); the grant matrix (before/after re-sign) remains `ENTRY` for RE7 until the signed bundle's Choose App grant is observed (RD-21, RD-22) without `TCC.db` access, `tccutil` or `sudo`; the input-monitoring raw string is recorded as observed or explicitly missing; no user data, key material or secret is captured. *RFR-11.* `shell-code-writer`.
- **RT07 [TEST]** Offline fixture verifier. Implement `scripts/fixtures-verify.sh` over `fixtures/kimicu-0.7.10/manifest.json` (per-file SHA-256) and a negative test that rejects a tampered byte. *Acceptance:* a clean checkout verifies offline with no network; a one-byte append fails non-zero naming the file; an empty fixture selection fails non-zero; the verifier runs as a local Phase-0/gate step (its negative cases are re-runnable in `scripts/fixtures-verify-selftest.sh`), while the CI `docs` job stays `scripts/check-docs.sh` only (`CI-AND-RELEASE.md` §3.1). *RFR-1.* `shell-code-writer`.
- **RT08 [TEST]** Control-surface de-risk probe. Pin the MCP observation-state bound/eviction (U-11/B-1) and the debug-tap availability fact (U-34/B-5) into fixtures and a decision record, and implement the `debug_tap` availability gate (feature `debug-tap`, release method list omits `debug_tap`; core predicate `cu-core::tools::debug_tap::available`). *Acceptance:* `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` and `…/input/debug-tap-availability.json` are committed; the recovered tracker is 128 entries keyed by Surface with oldest-revision eviction, session-scoped (RD-18, B-1 resolved; U-11 test lands in RE5 `RT55`); B-5 is resolved by RD-19/D-22 (release-disabled behind the `debug-tap` feature, no env override; availability gate in RT08; tap body in RE10 `RT97`) and `in18` is fixed with U-34 retired. *RFR-4.* `shell-code-writer`.
- **RT09 [INFRA]** Workspace, crate skeleton and platform seam. Create the Cargo workspace (`cu-core`, `cu-macos`, `cu-service`), the Swift package at `apps/AntonCU`, the root `[workspace.package] version`, a pinned toolchain and `deny.toml`, and define the platform seam in `cu-core`: the six core traits (Observation, Capture, Input, Permissions, Process and windows, Security and installation) plus the clock and path traits, with no macOS type in any signature. *Acceptance:* `cargo metadata` lists the three crates and the app package builds; `cargo check --workspace --locked` passes on arm64; the one-way dependency graph is asserted by a test (`cu-core` has no `cu-macos` dependency); no `TcpListener`/`UdpSocket`/`NWListener` symbol exists; the `test-platform` fake implements all eight traits and a cross-target compile assert (`cargo check -p cu-core --target aarch64-unknown-linux-gnu`) proves the seam is macOS-free. *RFR-1.* `config-writer` (manifests) + `tdd-rust-writer` (traits, mocks, failing test).
- **RT10 [INFRA]** Merge gate. Write `.github/workflows/ci.yml` with the ordered gate (fmt → clippy `-D warnings` → rustdoc → nextest + count assert → 90/90 llvm-cov + count assert → `cargo deny` → `cargo machete` → MSRV → Swift build/test/format/lint/line budget → docs integrity → UI registry drift) and an `if: always()` `Gate success` aggregator. *Acceptance:* the aggregator fails on a skipped, cancelled or failed heavy job; no trigger-level `paths:` exists; `main` is PR-only in the documented settings; the local gate script reproduces the same order. *RFR-1.* `config-writer`.
- **RT11 [PORT]** Protocol, framing and wire codec. Implement `FrameCodec` (4-byte LE `u32` + opaque JSON, `MAX_BODY = 8 MiB`), the result envelope, `WireKeys` snake_case mapping and `RpcId` type preservation. *Acceptance:* `uds01_frame_header_roundtrip` is red first and green; `uds03_body_cap_close_no_reply` and `uds07_result_envelope_keys` pass; the wire golden is generated from `artifacts/kimicu-uds-protocol.json`, not hand-copied. *RFR-1.* `tdd-rust-writer`.
- **RT11A [PORT]** Shared response cap and envelope hydration. Implement the over-limit fallback and hydration in `crates/cu-core/src/uds/response.rs`: `prepare` enforces the 8 MiB limit and emits `{ok:false, error_code:"response_too_large", error:<300-byte text>}` merged with `id`/`request_id`/`session_id` (still over limit or encode failure closes); `ResultEnvelope::from_value`/`hydrate` moves `image_b64` and `screenshots` into attachments (five keys plus `sha256` over the decoded bytes per RD-12/D-19; per-window ids `screenshot:<window_id>` with fallback index, `window_id` fallback `0`, dedupe against the top-level `screenshot_id`). *Acceptance:* `uds06_response_too_large_fallback` and `uds07_result_envelope_keys` are red first and green; `test_response_prepare_one_byte_over_limit_returns_fixture_fallback`, `test_response_prepare_over_limit_omits_absent_optional_ids_and_preserves_string_id`, `test_response_prepare_removes_image_b64_before_sizing` and the hydration tests pass; only `crates/cu-core/src/uds/response.rs` (non-test) mentions `response_too_large`; fixture `uds/response-too-large.json` is read by the gate test; U-02 retired. *RFR-1.* `tdd-rust-writer`.
- **RT12 [PORT]** Paths, token and `secure_eq`. Implement `InstallPaths` (`~/Library/Application Support/AntonCU/`, 0700 root; `runtime.sock`, `runtime.token`, `runtime.sock.lock`, 0600) and the constant-time token compare. *Acceptance:* `uds32_state_paths_anton_cu` and `uds10_token_compare` are red first and green; token length differences fail without a data-dependent early exit; the token is a 36-byte UUID and is absent from every diagnostic line. *RFR-3.* `tdd-rust-writer`.
- **RT13 [PORT]** UDS server and connection I/O. Bind and chmod the socket, accept one connection per readiness event, receive 64 KiB per event with a partial-frame accumulator, send non-blocking with the 10 ms × ~200 EAGAIN budget, enforce the 8 MiB cap, and write the start line. *Acceptance:* `uds02_chunked_partial_frame`, `uds04_send_stall_drop`, `uds05_send_eagain_budget` and `uds26_server_start_stderr` are red first and green; a stalled client is dropped with the pinned line; `recv <= 0` closes with no retry. *RFR-1.* `tdd-rust-writer`.
- **RT14 [PORT]** Hello, invoke and `list_apps` end-to-end. Implement the `hello` handshake, the minimal `invoke` admission, the dispatcher and the `list_apps` handler over `cu-macos::apps` (workspace scan, `NSWorkspace`, running-wins dedupe, name sort, pid 0 for not-running). *Acceptance:* `uds09_hello_gate` and `uds12_hello_reply_and_capabilities` are red first and green; `sch01_list_apps` and `res03_list_envelopes` pass; an unimplemented tool is refused with a typed error, never panics. *RFR-5.* `tdd-rust-writer`.
- **RT15 [PORT]** Shell walking skeleton. Build the `MenuBarExtra` status item, the `NSPanel` shell and the `UDSClient` actor (lazy connect, request correlation, bounded reconnect), and render service status plus the `list_apps` count. *Acceptance:* the Swift smoke test drives a fake UDS server; the shell performs no tool logic and no persistence; an unreachable service renders a typed error, not a spinner forever; the line budget holds. *RFR-11.* `tdd-swift-writer`.
- **RT16 [TEST]** Walking-skeleton gate test. Author `-P integration: ws01::ws01_hello_invoke_list_apps` on the real socket and wire it into the gate. *Acceptance:* the test fails before RT14 lands and passes after; it asserts `id`/`request_id`/`session_id`, the 21-name method list, the capability map and the typed `list_apps` value; `Gate success` is green on `main`; coverage is ≥90/90. *Trace:* `PROJECTPLAN.md` §3 Phase 1 Exit (no `PARITY.md` row). `tdd-rust-writer`.
- **RT16A [PORT/DOC]** Oracle re-pin and 21-tool contract. Re-capture the three artifacts from the installed 0.7.10 build, freeze the three system-state tools, and cascade the 21-tool surface, the sentinel `0x15`, the fixture root and the pin through the plan set. *Acceptance:* `artifacts/*.json` equal the live `hello`/`tools/list` capture; `uds34`–`uds36` and `sch26`–`sch28` are defined and cited; `docs/KIMICU-HOW-IT-WORKS.md` stays historical; `scripts/check-docs.sh` and `node scripts/gen-ui-registry.mjs --check` are green. *RFR-5.* `shell-code-writer` + `docs-writer`.

### RE2 — Observation plane (Phase 2)

- **RT17 [PORT]** Tool catalog, schemas, aliases and pseudo-tools. Implement the frozen 21-name catalog, per-tool schemas/defaults/bounds, the alias map, the generic key set, tag-order dispatch and the unknown-tool sentinel (`0x15`). *Acceptance:* `sch01`–`sch28` pass except fixture-open rows (`sch02`, `sch22`, `sch23`, `sch26`–`sch28`); `sch21_alias_map` and `sch24_tag_vs_catalog_order` are green; `control_panel.open`/`open_bu` preserve the exact literals and one-reply contract; catalog order is metadata only. *RFR-5.* `tdd-rust-writer`.
- **RT17A [PORT]** System-state subscription tools. Implement `subscribe_system_state`, `get_system_state` and `unsubscribe_system_state` over the observation store and a shared observer: per-(observation context, connection) ownership, idempotent reuse, newest-reason/revision-only notifications, and last-subscriber teardown. *Acceptance:* `uds34`–`uds36` and `sch26`–`sch28` are red first and green; a foreign `subscription_id` is refused typed; notifications never carry screen contents or text values; the observer stops after its last subscriber. *RFR-5.* `tdd-rust-writer`.
- **RT18 [PORT]** Traversal budget and capture bounds. Implement `TraversalBudget` with 4,000 nodes, depth 63, 2,097,152 attribute bytes, a 5 s monotonic deadline, per-node cancellation and the exact truncation reasons. *Acceptance:* `ax01_capture_budgets` and `ax03_truncation_reasons` are red first and green; a 4,000-node synthetic tree truncates once with `truncated: true [reasons]`; cancellation wins over the deadline; the clock is injected, not wall time. *RFR-7.* `tdd-rust-writer`.
- **RT19 [PORT]** AX reader and attribute semantics. Implement one multi-attribute copy per node, the 0.2 s messaging timeout, the eight string attributes, CFBoolean-only booleans, typed position/size/frame, tri-state focus and always-fetched action names. *Acceptance:* `ax04_attribute_semantics` and `ax05_system_reader_timeout` are red first and green; a single-name read failure yields the type-5 asymmetry; the live-provider timeout is fixture-gated (`ax06`), not assumed. *RFR-7.* `tdd-rust-writer`.
- **RT20 [PORT]** Observation renderer. Implement the app-state header/identity lines, surface/flag/truncation lines, bounds and screenshot legends, the `windows.count >= 2` block, and the node page with indentation, fencing and `\n` escaping. *Acceptance:* `ax07_render_header`, `ax08_render_flags_bounds_windows` and `ax09_render_node_page` are red first and green; output is byte-compared to the fixture; negative `offset`/`limit` return typed `RenderError::NegativeOffset`/`RenderError::NegativeLimit` instead of the source trap (D-23/RD-23). *RFR-7.* `tdd-rust-writer`.
- **RT21 [PORT]** Snapshot store and pinning. Implement one entry per pid, UUID `publish`, `capturedAt`, lease clearing, `invalidate` and the pinned-resolution rule (pinned target preferred when pid and observed id match). *Acceptance:* `ax11_snapshot_store_pinning` and `ax13_publish_invalidate` are red first and green; no entry TTL exists; invalidate clears a matching action target; snapshots never touch disk. *RFR-7.* `tdd-rust-writer`.
- **RT22 [PORT]** Page lease and paging. Implement the 60 s lease, the eight-step `readPage` validation order, the six byte-exact failures and offset/limit bounds; make `limit` enforcement fixture-gated (`U-24`). *Acceptance:* `ax14_page_lease_order`, `ax15_page_failure_strings` and `ax17_binding_and_page_args` are red first and green; expiry zeroes the lease and returns the exact stale-page string; `offset > 0` without a snapshot id is refused; negative `offset`/`limit` return typed `RenderError::NegativeOffset`/`NegativeLimit` instead of the source trap (D-23/RD-23). *RFR-7.* `tdd-rust-writer`.
- **RT23 [PORT]** Binding refusal before input. Implement `snapshot_id + index + screenshot_id (+ window_id)` validation, 120-byte stale/foreign error, pid/window/app selector checks and the 60 s age gate, exposed to input handlers. *Acceptance:* a foreign snapshot id and an expired lease are both refused before any delivery call (spy platform trait); the error text is byte-exact; a valid binding resolves the pinned element. *RFR-7.* `tdd-rust-writer`.
- **RT24 [PORT]** Window inspection tools. Implement `list_windows` pid → app → all scope precedence with sub-1×1 and non-layer-0 filtering and area-desc/name sort, and `get_window` with the `AXStandardWindow` supplement and `stale_window` handling. *Acceptance:* `sch02_list_windows` (or its fixture-open marker), `sch03_get_window`, `res04_get_window_stale` and `ax19`'s window sub-case are red first and green; `window_id == 0` and decode failure share the pinned error; no implicit launch happens in `get_window`. *RFR-5.* `tdd-rust-writer`.
- **RT25 [PORT]** App lifecycle tools. Implement `launch_app` with `activates=false` and the 2 s wait, and `activate_window` by window id or pid with front-pid capture/re-read and `foreground_changed`. *Acceptance:* `sch04_launch_app`, `sch07_activate_window` and `in19_activate_effect_literal` are red first and green; launch never raises; the activation effect literal is fixture-gated, not a decompiler artefact; window binding survives for the next action. *RFR-9.* `tdd-rust-writer`.
- **RT26 [PORT]** `get_app_state`. Implement the gate order, `mode`/`view`, snapshot publish, rendered text, pagination state, the 10 s capture cap, the ≤3 extra-window rule and the ~40-field result. *Acceptance:* `sch05_get_app_state`, `ax19_capture_cap_and_extras` and `res05_get_app_state_shape` are red first and green except subshape rows (`U-16`); `mode=image` skips AX and is fixture-gated for publish (`U-25`); a permission failure returns the recovery record. *RFR-7.* `tdd-rust-writer`.
- **RT27 [PORT]** `get_window_state` and Chromium classification. Implement the adapter to `get_app_state`, the bug-compatible `include_screenshot/include_text` guard, the three local error strings, app classification flags and conditional Chromium priming. *Acceptance:* `sch06_get_window_state` and `ax10_chromium_flags` are red first and green; the guard rejects exactly `include_screenshot == Some(false) && include_text != Some(true)`; priming runs only on the snapshot path. *RFR-7.* `tdd-rust-writer`.
- **RT28 [TEST]** Observation conformance suite. Author every ax01–ax19 fixture/test, including U-20–U-25 from the RT01/RT02 evidence, the 4,000-node scaling case, lease expiry, stale binding and page failure strings. *Acceptance:* all ax01–ax19 rows are green in the default gate (no filter); a row that cannot be pinned blocks the phase, it is not left open; the 4,000-node case is a scaling fixture inside the integration tier; the rendered tree and stale-page failure are proven at the service boundary — the shell is admin-only and parses no observation, so no shell display binding is added (`docs/ui/UI-DATA-MAP.md` §1; Phase 2 Exit bullet 5). *RFR-7.* `tdd-rust-writer`.

### RE3 — Screenshots and attachments (Phase 3)

- **RT29 [PORT]** Capture preflight, modes and geometry. Implement `CGPreflightScreenCaptureAccess` immediate failure, the five modes in tag order, the shareable-content query flags and display/crop geometry errors; the real-AX preflight proof runs from the signed Anton-CU bundle launched via LaunchServices on the adopted golden host (RD-20), while the default `macos-15` gate uses the seam, `test-platform` fake and committed fixtures. *Acceptance:* `shot01_permission_preflight`, `shot02_capture_modes`, `shot03_shareable_content` and `shot04_geometry_and_crop_errors` are red first and green; no prompt/retry exists; the two query booleans are exact; the real-AX preflight proof uses the signed bundle launched via LaunchServices, and a direct shell child is not accepted as proof. *RFR-8.* `tdd-rust-writer`.
- **RT30 [PORT]** Stream configuration and single-shot capture. Implement backing-scale sizing with overflow/NaN guards, `showsCursor=0`, shadow flags, `sourceRect` for subregions, single-shot capture and the leased pool only for `maintainWindowCapture && window != nil`. *Acceptance:* `shot05_stream_configuration` and `shot13_lease_pool` are red first and green (pool semantics fixture-gated); no upscale exists; a sub-1×1 region fails typed. *RFR-8.* `tdd-rust-writer`.
- **RT31 [PORT]** Masking, crop and JPEG. Blank `com.apple.SecurityAgent` and `com.apple.LocalAuthentication.UIAgent` windows before encode, crop after capture, encode JPEG per `detail`, and carry `CaptureResult` with the blank flag. *Acceptance:* `shot06_auth_dialog_masking` and `shot07_jpeg_detail` are red first and green (quality fixture-gated); masking happens before encode; pixel payload production (`shot08_pixel_payload`, `U-27`) is fixture-gated from `screenshots/pixel-payload.json` and fails typed rather than guessing the base64 source or blank-flag derivation. *RFR-8.* `tdd-rust-writer`.
- **RT32 [PORT]** Attachment assembly and response cap. Implement the five source keys plus the RD-12 `sha256` on the top-level attachment, per-window `screenshot:<window_id>` ids with dedupe, and the 8 MiB `response_too_large` path. *Acceptance:* `shot09_top_level_attachment`, `shot10_per_window_attachment`, `shot11_attachment_sha256` and `shot12_response_cap` are red first and green; `sha256` is computed over the decoded image bytes (RD-12/D-19); `byte_length` is the decoded length. *RFR-8.* `tdd-rust-writer`.
- **RT33 [PORT]** Wire screenshots into observation. Attach the primary screenshot and at most three extra-window attachments to `get_app_state`/`get_window_state`, with the partial-result warning at the 10 s cap. *Acceptance:* an end-to-end `get_app_state` returns `tree_text` and attachments in one typed result; the extra-window cap is exact; dedupe matches `shot10`; a masked auth dialog is absent from the returned image. *RFR-8.* `tdd-rust-writer`.
- **RT34 [PORT]** Preview frame store and `preview.get`. Hold the latest bounded frame per live session in memory, serve it through the admin handler, and clear it at session end. *Acceptance:* a fake session test proves latest-frame-only, memory-only and clear-on-end; the admin gate is applied (and is proven again in RT53); an absent session returns `unavailable`, not a stale frame. *RFR-8.* `tdd-rust-writer`.

### RE4 — Input plane (Phase 4)

- **RT35 [PORT]** Input substrate. Implement pid-scoped `CGEventPostToPid` delivery, the SkyLight `dlopen`/`dlsym` bundle with 27 lazily resolved symbols, the optional signed-keyboard path, and typed degradation on a missing symbol. *Acceptance:* `in01_post_to_pid_only` is red first and green; a static test finds no `CGEventPost(`, no IOHID symbol and no cursor warp; a missing SkyLight symbol returns a typed failure and never a global post; the cursor never moves in the integration trace. *RFR-9.* `tdd-rust-writer`.
- **RT36 [PORT]** Input preflight. Implement `bad args` collapse, the AX/permission gate with `PermissionRecovery`, `prepareExplicitActionWindow`, the pending-editor-write ladder (tags 0–4) and the `isReplay` predicate with the `clear` asymmetry; the Accessibility proof runs from the signed bundle launched via LaunchServices on the adopted golden host (RD-20) with Choose App scoping (RD-21, RD-22). *Acceptance:* `in02_decode_and_gate` and `in20_pending_editor_ladder` are red first and green; a relaunched app starts clean; continuation requires an `edit` with `format == "text"`; every caller returns the preflight failure verbatim; the Accessibility grant proof uses the signed bundle launched via LaunchServices with Choose App scoping (RD-20, RD-21, RD-22), a shell child attributed to its responsible parent is not proof, and Bypass System Protections is never instructed. *RFR-9.* `tdd-rust-writer`.
- **RT37 [PORT]** `click`. Implement channel validation before input, the auto route order, explicit-channel bypass, indexed AX press, anchor/burst validation, delivery, verification and the no-auto-repeat rule. *Acceptance:* `sch08_click` and `in03_click_routing_order` are red first and green; the 41-byte channel error is exact; an unconfirmed effect is `ok:true, verified:false, effect:"unverifiable"` and is not retried; delivery timing is fixture-gated (`U-29`). *RFR-9.* `tdd-rust-writer`.
- **RT38 [PORT]** `type_text`. Implement the pre-read, adaptive write, raw → normalised → placeholder-stripped verification, one AX redelivery plus 1.2 s re-read, and the `verified`/`verification_required`/`used_backend` fields. *Acceptance:* `sch09_type_text` and `in05_type_verify_ladder` are red first and green; failure never clears the field or raises the app; a coordinate input that cannot verify adoption skips auto-submit. *RFR-9.* `tdd-rust-writer`.
- **RT39 [PORT]** `press_key`. Implement Unicode-whitespace tokenisation, single/batch routing by token count, `space` spelling, ordered batch dispatch, menu-command shortcuts as menu items, the open-panel baseline and verified Select All for `ctrl+a`. *Acceptance:* `sch10_press_key` and `in06_key_tokenisation_and_routing` are red first and green; background is the default and `activate:true` is the only raise path; an inter-key timing fixture (`U-30`) is required before the timing row flips. *RFR-9.* `tdd-rust-writer`.
- **RT40 [PORT]** `scroll`. Implement the <0.002 occlusion test, the park/focus/resolve path, the 0.8 s sleep, scroll, lease release and unpark-on-error, plus the pinned worker errors. *Acceptance:* `sch11_scroll` and `in08_scroll_park_and_thresholds` are red first and green; unpark runs on the error path; `scroll needs {index} or {x,y}` is exact. *RFR-9.* `tdd-rust-writer`.
- **RT41 [PORT]** `set_value`. Implement the native-sheet fast path, CEF role re-dispatch as `type_text`, staged Electron replacement, non-Electron focus-click plus `AXValue`, and the 2.0 s/0.1 s readback with the exact mismatch text. *Acceptance:* `sch12_set_value` and `in09_set_value_readback` are red first and green; the Electron order is fixture-gated (`U-31`); a mismatch is reported, never blindly retried. *RFR-9.* `tdd-rust-writer`.
- **RT42 [PORT]** AX element actions. Implement `select_text` (text-wins-over-range, `start`+`length`, `{ok:true}`-only) and `perform_secondary_action` (three-pass action match, native-sheet guard, same-window ownership, ~400 ms menu verification with `unverifiable`). *Acceptance:* `sch13_perform_secondary_action`, `sch14_select_text`, `in11_select_text_semantics` and `in12_secondary_action_menu` are red first and green; `selected_text` stays nil; the menu-not-observed text is byte-exact. *RFR-9.* `tdd-rust-writer`.
- **RT43 [PORT]** `paste`. Implement format lowercasing/allow-list, window precedence, live text-focus ownership, snapshot value/selection capture, renderer preparation within depth 64, identity revalidation and delivery. *Acceptance:* `sch16_paste` and `in13_paste_precedence_and_format` are red first and green; the format error is exact; delivery/clipboard restore is fixture-gated (`U-32`); a focus loss refuses instead of pasting elsewhere. *RFR-9.* `tdd-rust-writer`.
- **RT44 [PORT]** `drag`. Implement the title-bar gate (inside window, `dy ≤ min(height, 56.0)`, corner and 29-role rejections), `AXPosition` write, 50 ms wait, ≥2.0 pt two-axis verification and synthetic fallback reporting `background_targeted`. *Acceptance:* `sch15_drag` and `in15_drag_titlebar_gate` are red first and green; the synthetic path is fixture-gated (`U-33`); a failed move never reports success. *RFR-9.* `tdd-rust-writer`.
- **RT45 [PORT]** `drag_paths`. Implement full preflight, 2.0 s anchor freshness, the default-on cursor guard with 0.1 s re-sampling, front-gated activation, per-stroke limits and non-rollback mid-batch abort. *Acceptance:* `sch17_drag_paths` and `in17_drag_paths_cursor_guard` are red first and green; the result carries `delivered/total/ms` and the top-level `ok` fixed by RD-13/D-20 (`U-17` retired); a button-down or cursor intrusion refuses. *RFR-9.* `tdd-rust-writer`.
- **RT46 [PORT]** Context-menu recovery. Implement the 2.5 s deadline, the SPI/identity/front-window/button gates, the annotated-session listen-only tap, 20 ms maintenance and idempotent stop. *Acceptance:* `in21_context_menu_recovery` is red first and green; the tap predicates (type 0x15, field 0x40 = 0xf102, field 0x49 = pid, field 0x47 non-zero) are exact; a cursor move ≥1.0 pt or a button press aborts. *RFR-9.* `tdd-rust-writer`.
- **RT47 [PORT]** Burst context. Implement the decision ladder, tag set 0–8, invalidation mask, reuse refresh and `ANTON_CU_BURST_CONTEXT_MS` default 2000 ms. *Acceptance:* `in22_burst_decision_ladder` and `in23_burst_verify_after` are red first and green; tag 3 does not invalidate; the clock source is fixture-gated (`U-50`) and a mismatch is a finding, not a guess. *RFR-9.* `tdd-rust-writer`.

### RE5 — Control surfaces (Phase 5)

- **RT48 [PORT]** Invoke gate. Implement the complete `invoke` gate order, duplicate refusal, unknown/unauthenticated type behaviour, the error vocabulary and envelope closing rules, and the admission gate's bounds: one tool at a time, ~25 ms bounded lock slices, a 256-entry job queue and a 32-pending-requests-per-connection cap. *Acceptance:* `uds08_envelope_and_message_types`, `uds15_invoke_gate_order` and `uds19_pending_and_logical_close` are red first and green; an invalid optional `recording_task_id` closes with the exact message; the gate order is asserted through which error wins; a test drives 257 queued jobs and 33 pending requests and refuses the excess with a typed error, and lock acquisition is observed at ~25 ms slices. *RFR-2.* `tdd-rust-writer`.
- **RT49 [PORT]** Request lifecycle. Implement positive `deadline_ms`, the first-wins completion latch, deadline expiry text, `cancel`, disconnect fan-out and one interruption JSON line per request. *Acceptance:* `uds14_cancel`, `uds17_deadline_expiry_once` and `uds18_interruption_json_line` are red first and green; reply and deadline cannot both fire; a disconnect cancels pending with `disconnected`. *RFR-2.* `tdd-rust-writer`.
- **RT50 [PORT]** Menu-owner handoff. Implement the 72-char two-UUID registry, `finish_cell` create/adopt rules keyed by `recording_task_id`, the live-owner + no-in-flight preconditions, `preserve_context_menu` and cleanup on close. *Acceptance:* `uds13_finish_cell` and `uds28_menu_owner_token` are red first and green; an invalid owner is `invalid_menu_owner` and closes; the registry has no TTL and no capacity limit, matching the source. *RFR-2.* `tdd-rust-writer`.
- **RT51 [PORT]** Peer gate and SecCode policy. Implement `getpeereid` against `getuid`, the 32-byte `LOCAL_PEERTOKEN` read, team/bundle/designated-requirement evaluation, and the release-compiled-out unsigned override. *Acceptance:* `uds21_peer_signature_gate` and `uds22_peer_audit_token` are red first and green; `uds23` is fixture-gated (`U-08`); a release binary does not contain the override string; an unsigned peer is closed with no reply. *RFR-3.* `tdd-rust-writer`.
- **RT52 [PORT]** Approval policy and dynamic capabilities. Implement the `requires_approval_token` gate with `list_apps`/`get_app_state` exempt, constant-time compare, `approval_required`, and the 14-key capability map with the policy-driven flag. *Acceptance:* `uds25_approval_policy` is red first and green (exempt set fixture-gated, `U-09`); `uds12` capability keys are exact; `get_window_state` requires the token until Q14 resolves. *RFR-3.* `tdd-rust-writer`.
- **RT53 [PORT]** Admin tier. Implement `type:"admin"`, `admin_version:1`, the frozen admin ops, the app-identity gate, `status.get`, `desktop_access.set`, permission ops, recording ops, `preview.get` and update ops; the RD-15 `mcp.safari.get`/`mcp.safari.set` ops are additive and land with `RT107`. *Acceptance:* `uds33_admin_messages` is red first and green; a tool-tier agent peer is refused every op; an unknown op is `invalid_request`; `status.get` reports runtime status, permissions, desktop access, agents, recording and update state. *RFR-2.* `tdd-rust-writer`.
- **RT54 [PORT]** MCP stdio front-end. Implement the line-delimited JSON-RPC 2.0 loop, the 21-tool surface, one UDS session per process, tool-vs-transport error separation, the 180 s default deadline, and exit on EOF. *Acceptance:* `mcp01_line_delimited_jsonrpc`, `mcp02_twenty_one_tool_surface`, `mcp03_tool_vs_transport_error` and `mcp07_mcp_over_uds` are red first and green; no engine is linked in-process; a crashed front-end loses only its own session. *RFR-4.* `tdd-rust-writer`.
- **RT55 [PORT]** MCP observation-state tracker. Implement the recovered `ServiceIPC.ObservationStateTracker` (RD-18): session-scoped tracker with 128 entries keyed by Surface, `nextRevision: UInt64`, an `NSLock`, and oldest-revision eviction (`min(by:)`/`removeValue`) after insert when the count exceeds `maxEntries`. *Acceptance:* `mcp04_observation_state_bound` is red first and green against `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`; memory is bounded under repeated observations; eviction removes the minimum-revision entry; no cap is invented. *RFR-4.* `tdd-rust-writer`.
- **RT56 [PORT]** Wire-key and `id` golden. Implement the snake_case mapping test and `RpcId` preservation across envelope, deadline reply and error paths. *Acceptance:* `uds29_wire_key_naming` and `uds20_rpc_id_type_preservation` are red first and green; a numeric id stays numeric and JSON null is echoed, not stringified; the golden is generated from the committed protocol artifact. *RFR-2.* `tdd-rust-writer`.
- **RT57 [TEST]** UDS conformance suite. Author/execute the uds01–uds33 gate suite, including signed/unsigned peers, the admin refusal matrix and the no-Mach-service assertion. *Acceptance:* all 33 rows are green; every `fixed` row cites its D-entry and RD; a row that cannot be pinned blocks the phase rather than staying `unverified`; no test is `#[ignore]`d or filtered out of the default run. *RFR-1.* `tdd-rust-writer`.
- **RT58 [TEST]** MCP conformance suite. Author/execute mcp01–mcp07, including EOF exit, malformed input, the recording-tool surface (later wired in RE8) and the no-telemetry assertion. *Acceptance:* all seven rows are green; stdout carries protocol output only; `mcp06_no_tool_call_telemetry` proves no event is emitted. *RFR-4.* `tdd-rust-writer`.

### RE6 — Menu-bar app and onboarding (Phase 6)

- **RT59 [PORT]** Shell skeleton and navigation core. Implement the `LSUIElement` app, `MenuBarExtra` status item, self-sizing `NSPanel`, `UDSClient` actor, route stack, Back and remembered destination. *Acceptance:* a click toggles the panel and there is no dropdown; a fake service drives status; reconnect uses bounded backoff; the shell has no tool logic and no service-state write; the line budget holds. *RFR-11.* `tdd-swift-writer`.
- **RT60 [PORT]** Route registry and frozen identity. Implement the nine route cases, slugs, titles, per-route heights and accessibility identifiers: slugs, titles and controls from `mockups/src/screens/control-spec.json`, heights from the measured `docs/ui/UI-GEOMETRY.md` (`docs/ui/ui-measurements.json`); generate `docs/ui-control-registry.json` (120 controls). *Acceptance:* every frozen test id exists as an accessibility identifier; the nine titles match the registry (route 04 is **"Browser bridge"**, F-1); the registry is generated, never hand-edited; `ui01`–`ui11` route identity tests pass; the `U-46` fixture records the heights and case names. *RFR-11.* `tdd-swift-writer`.
- **RT61 [PORT]** Dashboard route. Implement the Computer apps and Browser bridge rows, four detected agents, the Restart-Safari dialog, permissions-required row, version/update state and the frozen test ids. *Acceptance:* `ui01_panel_dashboard` is green; the security line renders the loopback/no-cloud posture; `status.get` is requested on open and after an action, never while hidden; turning on `Use Safari MCP` while Safari runs opens the dialog, and Check Again re-reads the launch date without probing. *RFR-11.* `tdd-swift-writer`.
- **RT62 [PORT]** Computer apps route. Implement the desktop-access toggle, Accessibility / Screen Recording / Input Monitoring / Full Disk Access rows, the capability list and the "off blocks new requests but lets in-progress finish" warning. *Acceptance:* `ui02_computer_apps` and `ui12_desktop_access_toggle` are green; the toggle reflects the service truth and renders a typed write error; the Full Disk Access row opens `?Privacy_AllFiles` and never grants anything; the shell never decides a permission. *RFR-11.* `tdd-swift-writer`.
- **RT63 [PORT]** Onboarding route. Implement the floating card, OS-aware System Settings guide and copy variant (R-70, R-72; RD-21, RD-22), drag-the-app hint, two-step "I've turned it on" → "Finish & apply", relaunch hint, the guide-only Full Disk Access row and return to the raising route. *Acceptance:* the Swift tests are committed red first and green (Red → Green → Refactor), with `ui03_permissions_onboarding` and `ui13_permission_guidance` green; the onboarding renders the service-returned OS-aware copy and guide variant for the current macOS version (R-70, R-72; RD-21, RD-22); the copy never instructs Bypass System Protections; the 0.5 s/240 s waiter is rendered, not reimplemented, and Full Disk Access is named but not polled; the guide returns to its origin. *RFR-11.* `tdd-swift-writer`.
- **RT64 [PORT]** Agent connections route. Implement detected/none, four per-agent rows and switches, restart hint, the copyable MCP stdio block and the Kimi Code config block. *Acceptance:* `ui05_agent_connections` is green; the copied block matches the shipped front-end invocation; the Kimi block shows `mcpServers["safari-mcp"]` with no `type`/`transport` and the "start a new session" hint; the connect switch is copy-only (Q12, amended by RD-15: the `Use Safari MCP` toggle is the only writer) and never edits third-party config. *RFR-11.* `tdd-swift-writer`.
- **RT65 [PORT]** Browser bridge route, presentation only. Implement the four states, browser picker, advanced section, loopback/authenticated line and frozen test ids. *Acceptance:* `ui04_browser_bridge_presentation_only` is green; a static test proves no install, poll, WebSocket or network call; the route reads no bridge status source other than a local file if one exists, else `not-installed`. *RFR-11.* `tdd-swift-writer`.
- **RT66 [PORT]** Proposal routes. Implement the settings/updates and security screens: launch at login, menu-bar icon, conditional language picker (`choose-language`), user-initiated update check, About, and the read-only security posture. *Acceptance:* `ui08_settings_updates` and `ui09_security_local_only` are green; the six update states render; the security screen is read-only and cites no live network state; the language picker is visible only when more than one localization is present, hidden with English only, and persists the choice shell-locally through `host:set-language`. *RFR-11.* `tdd-swift-writer`.
- **RT67 [PORT]** Operation preview route. Implement waiting / live / unavailable, paused secondary preview, retry and the local-only caption, fed by `preview.get`. *Acceptance:* `ui07_operation_preview` is green; a missing frame renders `unavailable`, not a stale image; retry issues one request and does not poll. *RFR-11.* `tdd-swift-writer`.
- **RT68 [TEST]** Shell snapshot suite and contract gates. Author one snapshot test per route (nine), the accessibility-id assertions, the UI-registry drift check and the 3,000-line gate. *Acceptance:* every route snapshot is green on the macOS runner; a changed test id fails both the snapshot and the registry check; the line budget fails the gate; a static check finds no tool or observation logic in Swift. *RFR-11.* `tdd-swift-writer`.
- **RT107 [PORT]** Agent registry, detection and ownership resolution. Port the source's detection — Claude Code, Codex, Gemini — through the `cu-core::agentconfig` contract and `cu-macos` host/CLI detection, and add Kimi Code as a fourth signal; classify an existing `safari-mcp` entry as `absent`/`equivalent`/`conflict` and expose it through `mcp.safari.get`. *Acceptance:* `agentconfig::detect_and_resolve` is red first and green; the three ported signals still detect their hosts; an absent host is skipped with no file created; a user entry is classified `conflict` and never rewritten; detection uses only the documented CLI/file signals and never prompts; `Kimi.app` is not a Kimi Code signal. *RFR-13.* `tdd-rust-writer`.
- **RT108 [PORT]** Claude Code adapter. Implement detection with `claude mcp get safari-mcp`, the write `claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`, and disable as `get` → compare `command`/`args` → `claude mcp remove --scope user safari-mcp`. *Acceptance:* `agentconfig::claude_code` is red first and green; a missing CLI reports and leaves the agent copy-only; remove runs only when the entry matches what Anton-CU wrote; a differing entry is a conflict with a diff. *RFR-13.* `tdd-rust-writer`.
- **RT109 [PORT]** Codex adapter. Implement the `~/.codex/config.toml` adapter with `toml_edit`: write `[mcp_servers.safari-mcp]` with `command = "/usr/bin/safaridriver"` and `args = ["--mcp"]`, and treat `enabled = false` as a soft off. *Acceptance:* `agentconfig::codex` is red first and green; unrelated tables, keys and comments survive the edit; soft off sets `enabled = false` without deleting the table; the table is removed only when it matches what Anton-CU wrote. *RFR-13.* `tdd-rust-writer`.
- **RT110 [PORT]** Gemini adapter. Implement the comment-preserving JSONC adapter for `~/.gemini/settings.json`: `mcpServers["safari-mcp"] = { command, args }` with **no** `type` field. *Acceptance:* `agentconfig::gemini` is red first and green; comments and unrelated keys survive; no `type` key is emitted; an untrusted `~/.gemini` (symlink, foreign owner, group/world-writable) is refused with no partial write. *RFR-13.* `tdd-rust-writer`.
- **RT111 [PORT]** Dashboard toggle, admin surface and status line. Implement `toggle-safari-mcp` and `safari-mcp-status`, the `mcp.safari.get`/`mcp.safari.set` admin ops, the off-by-default state, and the on-state line naming the configured agents plus the Safari pane. *Acceptance:* `mcp.safari.get`/`set` are app-identity only; the toggle writes through the service, never a file; off removes only entries Anton-CU wrote; the status names Settings ▸ Advanced ▸ Show features for web developers and Settings ▸ Developer ▸ Allow remote automation; the `ui01` snapshot is green for the two new ids. *RFR-13.* `tdd-rust-writer`.
- **RT112 [TEST]** Journal, rollback, conflict and Q12 acceptance. Author the journal/rollback/conflict suite: journal at `~/Library/Application Support/AntonCU/agent-setup.json` (0600, no secrets), backup + atomic write + read-back + rollback, conflict diff, and removal-only-if-ours. *Acceptance:* a forced read-back mismatch rolls back byte-for-byte; a conflict leaves the user file untouched and reports a diff; the journal contains no token or secret; the Q12 amendment (per-agent switches copy-only; this toggle the only writer) is asserted; `RFR-13` gate tests are green. *RFR-13.* `tdd-rust-writer`.
- **RT113 [PORT]** Safari automation probe. Implement `mcp.safari.check` and the Dashboard `safari-automation-status` / `check-safari-automation` controls: on user action spawn `/usr/bin/safaridriver -p 0`, poll `GET /status` up to ~3 s, `POST /session` with `browserName: safari`, classify `Disabled` on `session not created` plus `/Allow remote automation/i`, `Enabled` on a session id and `Unknown` otherwise, then `DELETE /session/{id}` and terminate the driver. *Acceptance:* `safari_automation::probe` is red first and green; a missing or `false` plist value renders `Not verified`, never "off", and a timeout renders `Unknown`, never `Disabled` (a running Safari can accept the request and then time out after ~30 s); the enabled path opens one automation window, deletes the session and always terminates the driver; `--enable` appears nowhere, no Safari container preference is read, and the status stays independent of the `Use Safari MCP` toggle; the `ui01` snapshot is green for the two probe ids. *RFR-13.* `tdd-rust-writer` (probe); `tdd-swift-writer` for the two dashboard controls.
- **RT114 [PORT]** Kimi Code adapter. Implement the `cu-macos::agentconfig` Kimi adapter: resolve `$KIMI_CODE_HOME` from the service's environment else `~/.kimi-code`; detect `bin/kimi` or `kimi` on `PATH` and confirm with `kimi --version`; merge `mcpServers["safari-mcp"] = { command: "/usr/bin/safaridriver", args: ["--mcp"] }` into the user-scope `mcp.json` with no `type` and no `transport`; preserve every sibling server and top-level key; refuse an unparsable file (comments, trailing commas, BOM) and an untrusted directory; remove only an entry that is ours. *Acceptance:* `agentconfig::kimi_code` is red first and green; the real `mcp.json` shape round-trips with siblings intact; a conflicting entry is a diff plus refusal; `/Applications/Kimi.app` and the unscoped npm package are not treated as signals; the UI states "start a new session or restart Kimi Code". *RFR-13; R-117.* `tdd-rust-writer`.
- **RT115 [PORT]** Safari automation write and Restart dialog. Implement `mcp.safari.enable` and the `restart-safari-dialog` controls: probe Full Disk Access, back up the plist, write `AllowRemoteAutomation = true` atomically, read it back, roll back on mismatch, journal the outcome, then show the dialog (Later / Check Again / Open Safari) when Safari is running; Check Again reads the launch date only. *Acceptance:* `webdriver::write_and_restart_state` is red first and green; a read-back mismatch restores the backup byte-for-byte; `EPERM` yields `webdriver_plist_denied` with no partial write; a restarting Safari flips the dialog to the "restarted" note without probing; `--enable` and `sudo` appear nowhere. *RFR-13; R-121.* `tdd-rust-writer` (write); `tdd-swift-writer` (dialog).

### RE7 — Lifecycle and install (Phase 7)

- **RT69 [PORT]** Launch agent identity and registration. Implement the bundled plist (`io.github.mbuckaway.anton-cu.service`, `[anton-cu, service]`, `RunAtLoad=true`, no `MachServices`), `SMAppService` register/unregister and status. *Acceptance:* `up08_launch_agent_identity` is red first and green; the plist carries no Mach service; registration survives a logout/login; a typed error is returned for a failed registration. *RFR-12.* `tdd-rust-writer`.
- **RT70 [PORT]** Service lifecycle. Implement startup (lock, bind, chmod, state root), shutdown (stop accept, cancel pending, finalise recording, remove socket, release lock) and the 15 s watchdog with rebind backoff and status vocabulary. *Acceptance:* `uds27_watchdog_rebind_status` is red first and green; a second instance is refused by the lock; a deleted socket path triggers `path-missing-or-replaced` rebind; shutdown leaves no socket. *RFR-1.* `tdd-rust-writer`.
- **RT71 [PORT]** TCC runtime. Implement probes without prompts, the 0.5 s/240 s waiter returning current values, OS-aware guide routing (below macOS 27.3 the Accessibility pane; on macOS 27.3 and later Privacy & Security → System & App Protection Override with `+` → Choose App, never Bypass System Protections; RD-21, RD-22), the guide entry points and the input-monitoring advisory. *Acceptance:* the Rust tests are committed red first and green (Red → Green → Refactor) at the 90% line and 90% branch coverage floor, with `ui13_permission_guidance` and `up09_tcc_reidentity` green; the guide returns the OS-aware variant per RD-21 and RD-22 and never names Bypass System Protections; the System and App Protection Override pane deep link is verified on the adopted golden host (RD-20) in RE7, recording the observed URL or the Privacy and Security root fallback (`Q15`), with no URL or scope-probe API invented (the public trust probe does not report grant scope); a timeout returns current values, not an error; a re-signed build launched via LaunchServices receives no inherited grant. *RFR-11.* `tdd-rust-writer`.
- **RT116 [PORT]** Full Disk Access probe and guide. Implement the `cu-macos::permissions` Full Disk Access probe and `permissions.ensure{needs_fda}`: `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)` on `~/Library/WebDriver`, `EPERM` → denied, `ENOENT` → absent, anything else → error; never `stat`. Wire the `open-full-disk-access-settings` control to `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`. *Acceptance:* `permissions::full_disk_access_probe` is red first and green; `stat` is asserted not to be the probe; a denied grant yields `webdriver_plist_denied` with a recovery record and no retry loop; the guide opens the pane and never grants anything. *RFR-11; R-77.* `tdd-rust-writer`.
- **RT72 [PORT]** Mode-correct state. Implement 0700 root and 0600 socket/token/settings/desktop-access, exclusive-lock plus temp-and-rename writes, token rotation and the single-instance lock. *Acceptance:* mode assertions run in the integration suite; a failed rename leaves the old file intact; a version mismatch aborts the write; the token is never logged. *RFR-3.* `tdd-rust-writer`.
- **RT73 [PORT]** Install lifecycle. Implement first-launch bootstrap, drag-install expectations, uninstall (remove agent, leave user recordings unless chosen), distinct identifiers and no state migration. *Acceptance:* an install/uninstall integration test passes; the original app and Anton-CU share no bundle, label, socket, token, state directory or recordings root; no original recording is imported; TCC re-prompts. *RFR-12.* `tdd-rust-writer`.
- **RT74 [TEST]** Lifecycle gate suite. Author the launchd restart test (`SIGKILL` → relaunch), the mode matrix, the `up09_tcc_reidentity` invocation and the coexistence test. *Acceptance:* the tests are committed red first and green; the suite owns the `up09_tcc_reidentity` invocation; the default `macos-15` gate runs the platform-seam, `test-platform` fake and fixtures half while the real-AX/TCC half remains ENTRY for the planned self-hosted `tcc-integration` lane (planned runner target `anton-tcc-arm64`), with the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) recorded in `docs/spikes/17-observation-plane.md` (RD-20), never `#[ignore]`d; a skipped TCC half is recorded as `OPEN` with the host requirement; the phase report links each test. *RFR-12.* `tdd-rust-writer`.

### RE8 — Record and replay (Phase 8)

- **RT75 [PORT]** Recording consent and admin lifecycle. Implement service-side `consent:true` enforcement, tool-tier refusal, single-session lock, and the `recording.start/stop/discard/status` admin ops. *Acceptance:* `rec16_service_consent` is red first and green; a start without consent is refused; a second start is refused; every op is app-identity only. *RFR-10.* `tdd-rust-writer`.
- **RT76 [PORT]** Capture sources. Implement the event-tap recorder, AX observer, window watcher, tree differ, selection reader and target resolver with recorder-pid self-event dropping. *Acceptance:* `rec01_event_tap_recorder` and `rec02_ax_observer_and_tree_diff` are red first and green; the browser capture source is absent; capture bounds match `ax01` (4,000/63/2 MiB/5 s); `debug_tap` is not reused as the recorder. *RFR-10.* `tdd-rust-writer`.
- **RT77 [PORT]** Normaliser and keyboard reducer. Implement per-session suppression of repeated keys, duplicate clicks/inputs, ineffective clicks, duplicate navigation and selection re-emissions, plus printable-run coalescing and `flush()`. *Acceptance:* `rec03_normalizer_windows` is red first and green with the tuning fixture (`U-37`); a repeated key inside the window is suppressed; `flush()` emits the pending event exactly once. *RFR-10.* `tdd-rust-writer`.
- **RT78 [PORT]** Event and persisted row. Implement the 25-field `RecordedEvent`, `PersistedEvent` with `schemaVersion:2`, string timestamp, nested records and the lossless projector with URL redaction on write. *Acceptance:* `rec04_recorded_event_and_persisted_row` is red first and green; a golden JSONL row byte-compares; `rec05_event_kind_literals` is fixture-gated (`U-38`) and no raw string is guessed. *RFR-10.* `tdd-rust-writer`.
- **RT79 [PORT]** Recording filter. Implement the filter fields, disposition order, private-browsing dual signals and surface classification, with the recovered disposition encoding from RT03 (RD-17; `recording/disposition-map.json`). *Acceptance:* `rec06_filter_fields` and `rec07_disposition_order` are red first and green; `rec08_private_browsing_and_surfaces` is fixture-gated (`U-40`); own-pid suppression is exact; a missing marker list cannot record private content silently. *RFR-10.* `tdd-rust-writer`.
- **RT80 [PORT]** Redaction and secure input. Implement the 13 English-script redactor rules/tokens and the secure-input no-text rule from RT03 (RD-17; `recording/redactor.json`, `recording/secure-input.json`), URL/text redaction on write, and emit `text_input` with `secureInput:true` and no text. *Acceptance:* `rec09_redactor_rules` and `rec10_secure_input_payload` are red first and green; a secure field never writes plaintext; a redaction fixture byte-compares; no fallback redactor ships. *RFR-10.* `tdd-rust-writer`.
- **RT81 [PORT]** Recording storage. Implement per-session directories, `events.jsonl` append/offset/truncate/replace, `session.json`, the session lock and the Anton-CU recordings root. *Acceptance:* `rec12_jsonl_store` and `rec13_storage_root_anton_cu` are red first and green; an append returns its byte offset; a partial tail truncates; no file escapes the recordings root. *RFR-10.* `tdd-rust-writer`.
- **RT82 [PORT]** Session lifecycle. Implement finalise, discard, interrupted-session recovery, shutdown finalisation and the single-live-session rule. *Acceptance:* `rec11_session_lock_and_recovery` is red first and green; an interrupted session is marked interrupted at next start; discard removes the directory only after confirmation; a clean stop writes the end reason. *RFR-10.* `tdd-rust-writer`.
- **RT83 [PORT]** Recording limit. Implement the 1800 s default on the monotonic clock, the setting read and the expiry end reason. *Acceptance:* `rec14_time_limit_1800` is red first and green with an accelerated clock; expiry fires once; a user Stop before expiry wins; the limit is a setting, not a constant. *RFR-10.* `tdd-rust-writer`.
- **RT84 [PORT]** Action journal. Implement `recording_task_id` binding, scoped receipts and `actions.jsonl` with `beginSession`/`begin`/`started`/`finish`/`endSession` plus queue/byte/pending caps. *Acceptance:* `rec18_task_attribution` and `rec17_action_journal_filename` are red first and green; a mismatched session id drops the event; a repeat request returns the cached receipt; the journal filename is port-defined and documented. *RFR-10.* `tdd-rust-writer`.
- **RT85 [PORT]** HUD. Implement the floating, draggable, non-activating pill with elapsed timer, Stop, Discard and destructive confirmation, driven by `recording.status`. *Acceptance:* `rec15_hud_controls` is green; the HUD never activates the app; Stop and Discard are available for the whole session; the timer is local and does not poll the service per tick. *RFR-10.* `tdd-swift-writer`.
- **RT86 [PORT]** MCP recording tools. Implement `event_stream_start`, `event_stream_status`, `event_stream_stop`, `event_stream_start_task` and the `elicitation/create` consent prompt over the MCP front-end. *Acceptance:* `mcp05_recording_tools_and_consent` is red first and green; a denied consent never starts; the four tool names are exact; the front-end is still a UDS client. *RFR-4.* `tdd-rust-writer`.

### RE9 — Distribution and update (Phase 9)

- **RT87 [INFRA]** Release assembly. Implement `scripts/release-macos.sh --assemble-only`: arm64 Rust and Swift builds, `AntonCU.app` with `Info.plist` (`LSUIElement`, arm64-only), bundled launch-agent plist, `--version` and structural asserts. *Acceptance:* the gate runs the script with `--version 0.0.0` and it succeeds; a non-arm64 binary, a missing plist key or a missing agent plist fails; the app runs `--version` from a temp prefix. *RFR-12.* `config-writer`.
- **RT88 [INFRA]** Sign the app inside-out. Sign frameworks, dylibs, helper and app with the Developer ID Application certificate, hardened runtime and a secure timestamp. *Acceptance:* `codesign --verify --deep --strict` exits 0; `codesign -dvvv` shows `flags=0x10000(runtime)` and the Developer ID authority; no entitlements are added; a nested binary left unsigned fails the assert. *RFR-12.* `config-writer`.
- **RT89 [INFRA]** Notarized packaging. Submit the app, staple it; build/sign/notarize/staple the DMG; build the PKG (a required release asset per owner direction 2026-12-17) from the stapled app with `productbuild --component dist/AntonCU.app /Applications --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp`, then notarize and staple it. *Acceptance:* `xcrun stapler validate` passes for app, DMG and PKG; `spctl --assess` accepts the app (`--type execute`), the DMG (`--type open`) and the PKG (`--type install`); `pkgutil --check-signature` shows `Developer ID Installer:`; the DMG contains the stapled app and the PKG payload expands to the stapled app installing `AntonCU.app` to `/Applications`; `hdiutil verify` passes. *RFR-12.* `config-writer`.
- **RT90 [INFRA]** Checksum publish. Write `SHA256SUMS` over the `.dmg` and `.pkg` (two lines), sign it with minisign, publish exactly the four assets, and assert the exact asset set. *Acceptance:* `SHA256SUMS` names the `.dmg` and `.pkg` and nothing else; `SHA256SUMS.minisig` verifies with `packaging/minisign.pub`; a missing or extra asset fails the job; the secret key exists only as a 0600 temp file in the signing job. *RFR-12.* `config-writer`.
- **RT91 [INFRA]** Release guard. In `.github/workflows/release.yml`, implement tag==root workspace version, ancestor-of-`main`, `Gate success` on the commit, and dispatch-as-rerun (never a new tag). *Acceptance:* a tag on a red or non-ancestor commit fails before build; a leaf-crate version read cannot satisfy the check; dispatch cannot mint a tag; `CFBundleVersion` is the commit count; the guard runs only in `.github/workflows/release.yml` and no other workflow can mint a tag. *RFR-12.* `config-writer`.
- **RT92 [TEST]** Round-trip proof. On a fresh host, download only published assets, verify minisign **then** digests, exercise both the DMG leg and the PKG leg, and run both negative tests. *Acceptance:* signature is checked before digests; the DMG leg verifies signature, Gatekeeper, stapled ticket, `CFBundleShortVersionString` and `--version`; the PKG leg verifies `pkgutil --check-signature` (Developer ID Installer), `spctl --assess --type install`, `stapler validate`, and the expanded payload's app signature/version/`anton-cu --version`; a byte-appended artifact (DMG or PKG) fails shasum; a modified `SHA256SUMS` fails minisign. *RFR-12.* `shell-code-writer`.
- **RT93 [PORT]** Update intake, environment overrides and dependency surface. Implement the user-initiated GitHub Releases check, the `ANTON_CU_UPDATE_*` environment overrides (`ANTON_CU_UPDATE_MANIFEST`, `ANTON_CU_UPDATE_STATE_DIR`, `ANTON_CU_NO_UPDATE_CHECK`; D-12) with no `KIMI_CU_*` key accepted, checksum/signature verification before use, staging under a temp prefix, backup and recovery journal, and no third-party updater framework; no background poll. *Acceptance:* `up01_no_background_poll`, `up02_verify_before_apply` and `up03_stage_backup_rollback` are red first and green; a signature mismatch aborts typed; no request carries user or machine data; `up04` is fixture-gated (`U-48`); `up05_update_env_prefix` reads only the `ANTON_CU_` prefix and `up06_no_sparkle` proves no Sparkle or other third-party updater dependency is present, both red first and green. *RFR-12.* `tdd-rust-writer`.
- **RT94 [PORT]** Update apply. Implement the short-lived `update` helper: stop the agent, swap the bundle, restart the agent, verify health, retain the previous bundle until one healthy session, roll back on any failure. *Acceptance:* a forced failure restores the backup, re-registers the agent and reports typed; no unattended retry exists; a downgrade that cannot read the schema refuses; the journal and backup are cleaned only after the healthy session. *RFR-12.* `tdd-rust-writer`.
- **RT95 [PORT]** Update fence. Implement the recording/in-flight fence for apply and the six update states (checking, available, verifying, applying, failed, up to date) in the settings route. *Acceptance:* `up07_update_fenced_by_activity` and `up10_update_ui_states` are red first and green; a live recording blocks apply and the UI says so; a completed operation does not block; there is no poll while idle. *RFR-12.* `tdd-swift-writer`.
- **RT96 [DOC]** Release runbooks. Write/refresh `docs/runbooks/release-signing.md`, `local-development.md`, `permissions-and-tcc.md` and `protocol-compatibility.md`, plus the release checklist. *Acceptance:* each runbook states Status, Decides, Applies-to, Companions and the machine-backed pins; the manual fallback runs the same script and requires owner approval; the checklist matches the workflow steps one-for-one. *RFR-12.* `docs-writer`.

### RE10 — Parity closure and 1.0 hardening (Phase 10)

- **RT97 [PORT]** `debug_tap` tap body, release-gated. Implement the session listen-only tap, mask selection, `/tmp` log, auto-stop and failure text behind the `debug-tap` feature; the availability gate is already implemented in RT08 (feature `debug-tap`, release method list omits `debug_tap`; core predicate `cu-core::tools::debug_tap::available`). *Acceptance:* the tap body is red first and green; a release build without the flag does not expose the tool; the feature cannot be enabled by an environment variable in release; the availability decision is recorded in RD-19/D-22 (`in18` already `fixed`; U-34 retired). *RFR-9.* `tdd-rust-writer`.
- **RT98 [DOC]** Resolve the blocking divergences. B-1 (MCP tracker), B-5 (`debug_tap`), B-7 (AX depth/payload), B-8 (recording privacy) and B-10 (doc set) are resolved — RD-18, RD-19/D-22, RD-5 with the 2026-12-14 fixtures, RD-17 (captured 2026-12-14); carry those and the resolved B-3 (`sha256`; RD-12) and B-11 (`drag_paths` `ok`, desktop-access envelope; RD-13/RD-14) decisions forward without reopening them, and record any rejected option. *Acceptance:* every blocking item has a decision, an RD id, a D-entry or an explicit exclusion; every `fixed` row cites its RD; `scripts/check-docs.sh` passes with unique ids; no source id is aliased. *RFR-6.* `docs-writer`.
- **RT99 [TEST]** UDS/result parity audit. Re-run `U-01`…`U-19` (EAGAIN budget, oversize text, token compare, deadline default, RpcId, approval set, SecCode mapping, OkResult field set, error-code catalogue and the rest), independently of the phase suites. *Acceptance:* every named fixture exists and is hashed; each gate test runs in the default gate; a residual unverified row is re-authored here and blocks the audit; the audit report is committed. *RFR-1.* `tdd-rust-writer`.
- **RT100 [TEST]** Observation/screenshot parity audit. Re-run `U-20`…`U-28` (depth, payload layout, page strings, image mode, page limit, live-provider timeout, JPEG, pixel payload, lease pool). *Acceptance:* a one-level depth difference or a payload offset difference is visible in a fixture, not a comment; every row is green; `shot`/`ax` totals are re-stated; a residual row is re-authored here and blocks the audit. *RFR-7.* `tdd-rust-writer`.
- **RT101 [TEST]** Input parity audit. Re-run `U-29`…`U-36` and `U-50` (click delivery, key timing, set-value Electron, paste delivery, drag synthetic, debug-tap, activate literal, burst clock/tag 3). *Acceptance:* every fixture is an event trace or a byte capture, not prose; the no-auto-repeat test passes; every row is green; a residual row is re-authored here and blocks the audit. *RFR-9.* `tdd-rust-writer`.
- **RT102 [TEST]** Recording parity audit. Re-run `U-37`…`U-42` (normaliser tuning, event-kind literals, disposition map, filter defaults, redactor, secure input). *Acceptance:* a private-browsing/redaction fixture proves the privacy behaviour; a guessed raw enum is a finding; every row is green; the fixtures contain synthetic data only. *RFR-10.* `tdd-rust-writer`.
- **RT103 [TEST]** UI/update parity audit. Re-run `U-46` and `U-48` (route heights, update state schemas) and confirm `U-49` stays retired under RD-14/D-21. *Acceptance:* route heights come from the mockup measurements; update state files have pinned schemas; the desktop-access file keeps the RD-14 versioned envelope; every active row is green. *RFR-11.* `tdd-swift-writer`.
- **RT104 [INFRA]** 1.0 dependency sweep. Run and pin the no-TCP-listener/no-telemetry static scan, `cargo deny`, `cargo machete`, the workspace 90/90 coverage gate, docs integrity and UI-registry drift; assert the unsigned override is absent from the release binary. *Acceptance:* every step is a required gate job; an introduced `TcpListener` or telemetry dependency fails, and a planted `TcpListener` inside `cu-macos::safari_automation` fails the same scan; the coverage floor is 90 line and 90 branch with non-zero counts; the only exclusion is `src/main.rs`. *RFR-1.* `config-writer`.
- **RT105 [TEST]** Rollback rehearsal. On the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) with the signed bundle launched via LaunchServices, install N, update to N+1, force a rollback, uninstall/reinstall, and run side-by-side with the original without shared state. *Acceptance:* rollback restores the previous bundle and agent, leaves the state directory intact and marks an interrupted recording interrupted; uninstall removes the agent; no namespace is shared; the rehearsal record is checked into `docs/spikes/`. *RFR-12.* `shell-code-writer`.
- **RT106 [DOC]** Cutover record. Publish the parity gate summary (zero mismatch, zero unverified), the RD/divergence index, the shipped-state `README`/`STATUS` correction and the 1.0 release notes. *Acceptance:* every doc claim is either a present fact or marked as a planned exit criterion; no `TBD`/`TODO`/"later" remains; every active `R-id` is cited by at least one green test; the two retired rows are excluded by design. *RFR-12.* `docs-writer`.


### RE11 — UI contract conformance (Phase 6–10, continuous)

- **RT117 [DOC]** UI-contract trace matrix. Keep `PROJECTPLAN` §2.3, `docs/ui/README.md`, the
  ARCHITECTURE §4.3 and DESIGN §6.8 tables, and every epic reference block in sync with the
  canonical ten. *Acceptance:* all ten docs in the matrix; every epic has a non-empty subset; no
  unknown UI doc; the matrix is updated in the same PR as any UI-doc or control change. *RFR-11.*
  `docs-writer`.
- **RT118 [INFRA]** UI-doc reference check (maintenance). Maintain `check-docs.sh` check 4: the ten
  canonical docs exist and appear in ARCHITECTURE, DESIGN, PROJECTPLAN, RE6, RE11 and
  `docs/ui/README.md`; every epic sheet and prompt has a UI-reference block with only canonical
  names; empty input fails. *Acceptance:* check 4 exits 0 on the tree and 1 on a removed-reference
  or empty fixture. *RFR-11.* `shell-code-writer`.
- **RT119 [TEST]** Cross-doc conformance audit. Run the plan-create Phase 5 finder/refuter/judge/
  completeness loop over architecture, design, plan, epics and UI docs; fix every surviving finding;
  record dispositions in `REVIEW-FINDINGS.md`. *Acceptance:* zero new findings; every disposition
  recorded. *RFR-11.* `docs-writer` (the review swarm is dispatched by the main session, not a
  writer).
- **RT120 [DOC]** Epic/index upkeep. Keep the RE11 sheet/prompt, `00-README` status board,
  execution-prompt index and dependency table current. *Acceptance:* 1:1 sheet/prompt; RE11 row and
  dependency; no orphan index row. *RFR-11.* `docs-writer`.
- **RT121 [DOC]** 1.0 UI-contract lock (at RE10 exit). Before the 1.0 cutover, re-run check 4 and
  the registry/geometry gates, freeze the dated trace matrix, and update `README`/`STATUS`/`TODO`.
  *Acceptance:* gates green; matrix dated and committed; no stale current-state count. *RFR-11.*
  `docs-writer`.

---

## 5. CROSS-CUTTING

### 5.1 Testing, TDD and coverage

| Tier | Technique | What it proves | Owning tasks |
|---|---|---|---|
| Unit | `cargo test` in `cu-core` against traits/fakes | framing, codecs, alias map, gate order, lease math, bounds, filter decisions, error mapping | RT11, RT12, RT17–RT23, RT36–RT47, RT52–RT56, RT78–RT84 |
| Property | generated frames, lengths, JSON shapes, path arrays | malformed input closes or fails typed; no panic or unbounded allocation | RT11, RT13, RT17, RT45 |
| Functional | real UDS server + fake platform + loopback client | handshake, invoke, cancel, deadline, duplicate, oversize, admin refusal, watchdog with a fake clock | RT13–RT16, RT48–RT58 |
| Integration | adopted golden host (macOS 27.3 26C60 arm64, RD-20) or planned self-hosted `tcc-integration` lane on `anton-tcc-arm64`; real platform; default `macos-15` gate uses seam, `test-platform` fake and fixtures | AX capture, screenshots, masks, input delivery, TCC, signed/unsigned peers, socket/token modes | RT18–RT34, RT37–RT47, RT51, RT57, RT69–RT74, RT92 |
| Scaling | large fixtures | 4,000-node tree, depth-63 boundary, 2 MiB text, 8 MiB frame, 500-path drag, 64 connections | RT18, RT22, RT28, RT45, RT83 |
| UI | Swift snapshot tests + accessibility identifiers | nine routes, HUD, preview, onboarding; frozen test ids | RT59–RT68, RT85 |
| Security | static scan, `cargo deny`, mode assertions | no TCP listener, no telemetry dependency, 0600 files, unsigned rejection, override absent | RT10, RT51, RT72, RT104 |
| Release | update round trip | verify, stage, apply, restart, rollback | RT87–RT95, RT105 |

**TDD is non-negotiable for `cu-core`, `cu-service` and `cu-macos`.** Every code task commits its named failing test first (Red), makes it pass (Green), refactors without changing behaviour (Refactor), then validates through the gate. A handler lands with its success case and at least one refusal case. The single coverage floor is **90% line and 90% branch**, with non-zero raw counts and no exclusions beyond `src/main.rs`; it is never lowered, never skipped and never satisfied by a filtered suite. The Swift shell is exempt from the Rust floor but must pass the route snapshot suite and the 3,000-line gate.

**No oracle, no self-assertion.** The source has no tests (Gap 2); fixtures are authored from committed artifacts and the pin, and a self-asserting round-trip test is not evidence. A parity row is never `unverified` without a named fixture and a named gate test. A test that is `#[ignore]`d, filtered out, feature-gated off or excluded from the default run does not exist for gate purposes.

### 5.2 The merge gate

The gate is the merge gate: `main` is PR-only, the required check is exactly `Gate success`, and a green check with nothing run is a failure. The ordered gate is `cargo fmt --check` → `cargo clippy --all-targets --locked -- -D warnings` → `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked` → `cargo nextest list` count assert + `cargo nextest run --locked` → `cargo llvm-cov --branch` 90/90 + jq count assert → `cargo deny check` → `cargo machete` → `cargo hack check --rust-version --workspace` → Swift build/test/format/lint/assemble/line budget → `scripts/check-docs.sh` → `node scripts/gen-ui-registry.mjs --check`. Every heavy job is a `needs:` of the aggregator; trigger-level `paths:`/`paths-ignore:` are banned; `continue-on-error` is banned; a skipped heavy job is red. The release pipeline is tag-driven and never tags a red commit. Full policy is `CI-AND-RELEASE.md`; this plan adds no job.

### 5.3 Security and containment

- **No public inbound, one egress.** The only listener is the 0600 AF_UNIX socket; no TCP listener, no loopback listener, no UDP, Mach service, Bonjour or relay. The only TCP client is the user-initiated `TcpStream` to the service's own `safaridriver` child, in `cu-macos::safari_automation` only (RT113; R-120). The only other egress is the user-initiated, verified GitHub Releases download (RT90/RT92/RT93).
- **Deny floor.** Same-uid, 32-byte audit token, SecCode team/bundle/designated-requirement policy, constant-time token compare, and no error frame to an unauthenticated peer (RT51, RT56).
- **Admin tier.** App-identity only; agents cannot toggle desktop access, record, preview or update (RT53).
- **No silent fallback.** Missing SkyLight, permission, signature or stale reference fails typed; input is pid-scoped only (RT35, RT36).
- **Secrets and storage.** Token 0600/0700/never logged; signing key only as a 0600 CI temp file; recordings 0600 under a 0700 root; screenshots never persisted; preview frames memory-only (RT12, RT32, RT72, RT81).
- **Static gates.** `TcpListener`, `UdpSocket` or `NWListener` anywhere in the workspace, `TcpStream` or `NWConnection` outside `cu-macos::safari_automation`, or an HTTP-server or telemetry dependency in the three crates fails the build; the probe module carries the single module-level allow and a planted-`TcpListener` test (RT104; R-115).

### 5.4 Migration and coexistence

There is **no state migration**: the port creates its own state root and token and imports no original recording. It can coexist with the original v0.7.10 because bundle, launch label, socket, token, state directory and recordings root are distinct; TCC grants do not transfer and each app re-prompts. Only one application should drive the desktop at a time; the port never stops, disables or edits the original. Recordings from the original are not imported (RT73, RT105). The state schema is forward-only within a minor version: a downgrade that cannot read the stored version refuses and reports, never guesses or discards.

### 5.5 Rollout and cutover

A seam flips only when all four conditions hold: its parity rows read `match` or `fixed`; its named gate test is in the merge gate and green including failure paths; the rollback path is rehearsed; and no identity is shared with the original. Phases 2–8 each end with a seam-level cutover check; Phase 10 is the product-level cutover. A release is not a deploy: nothing is pushed to a machine; users install and update explicitly.

### 5.6 Engineering standards

Rust: rustfmt, clippy `-D warnings`, rustdoc `-D warnings`, MSRV pinned, no async runtime, no unsafe without a named FFI justification, one-way crate graph. Swift: swiftformat and `swiftlint --strict`, snapshot tests, accessibility identifiers, presentation-only, and a line budget the gate reads from one pinned value (`3000`) rather than a duplicated literal. Docs: relative links resolve, every frozen id defined once and cited, UI registry generated. Tasks: one writer agent, ≤5 acceptance criteria, one trace pointer, and the `file:line` inventory anchor recorded in the §4 task-group table where the task owns a boundary. IDs: never renumber; additions append (`RT42A`, `R-19A`); a task maps to exactly one epic.

### 5.7 WBS-100% traceability check

**How the check was run.** Extract every active `R-id` from `REQUIREMENTS.md`; extract every `RTnn` from §4 and its owning `### RE…` block; assert each active `R-id` appears in at least one task acceptance/trace context; assert each task appears under exactly one epic; assert epic task counts sum to the total. Two retired requirement rows (`R-47`, `R-76`) are excluded by design. The result: **109 active requirements, 123 tasks, 11 epics, 0 orphan requirements, 0 multi-parent tasks.**

| Epic | Tasks | Count |
|---|---|---:|
| `RE1` | RT01–RT16, RT16A | 17 |
| `RE2` | RT17–RT28, RT17A | 13 |
| `RE3` | RT29–RT34 | 6 |
| `RE4` | RT35–RT47 | 13 |
| `RE5` | RT48–RT58 | 11 |
| `RE6` | RT59–RT68, RT107–RT115 | 19 |
| `RE7` | RT69–RT74, RT116 | 7 |
| `RE8` | RT75–RT86 | 12 |
| `RE9` | RT87–RT96 | 10 |
| `RE10` | RT97–RT106 | 10 |
| `RE11` | RT117–RT121 | 5 |
| **Total** | | **123** |

**Requirement → task map.** Every active requirement is listed; a task may cover several requirements, and every task rolls up to exactly one epic above.

| R-id | Covering task(s) | R-id | Covering task(s) |
|---|---|---|---|
| R-01 | RT53, RT58, RT104 | R-56 | RT41 |
| R-02 | RT13, RT51, RT104 | R-57 | RT42 |
| R-03 | RT51, RT57 | R-58 | RT43 |
| R-04 | RT12, RT56 | R-59 | RT44, RT45 |
| R-05 | RT51 | R-60 | RT75, RT85, RT86 |
| R-06 | RT90, RT92, RT93 | R-61 | RT76 |
| R-07 | RT53 | R-62 | RT77 |
| R-08 | RT35, RT46, RT97 | R-63 | RT78 |
| R-09 | RT12, RT32, RT72, RT81 | R-64 | RT79 |
| R-10 | RT09, RT13, RT54, RT69 | R-65 | RT80 |
| R-11 | RT11 | R-66 | RT81 |
| R-12 | RT13, RT49 | R-67 | RT82 |
| R-13 | RT14, RT52 | R-68 | RT83 |
| R-14 | RT48 | R-69 | RT84, RT86 |
| R-15 | RT48, RT50 | R-70 | RT63, RT71 |
| R-16 | RT49, RT54 | R-71 | RT71 |
| R-17 | RT49 | R-72 | RT63, RT71 |
| R-18 | RT70 | R-73 | RT53, RT62 |
| R-19 | RT48, RT49 | R-74 | RT64 |
| R-20 | RT14, RT17, RT54, RT55, RT97 | R-75 | RT71, RT73 |
| R-21 | RT17 | R-80 | RT59, RT60 |
| R-22 | RT17 | R-81 | RT60 |
| R-23 | RT24 | R-82 | RT59, RT63 |
| R-24 | RT25 | R-83 | RT61 |
| R-25 | RT26, RT27 | R-84 | RT62 |
| R-26 | RT11, RT26 | R-85 | RT65 |
| R-27 | RT24, RT26 | R-86 | RT64 |
| R-28 | RT97 | R-87 | RT60, RT85 |
| R-29 | RT17 | R-88 | RT67 |
| R-30 | RT18 | R-89 | RT66 |
| R-31 | RT19 | R-90 | RT59 |
| R-32 | RT20 | R-91 | RT10, RT68 |
| R-33 | RT21 | R-92 | RT60, RT68, RT117–RT121 |
| R-34 | RT22 | R-93 | RT59 |
| R-35 | RT23 | R-94 | RT59, RT62 |
| R-36 | RT22 | R-100 | RT09, RT69, RT73, RT93 |
| R-37 | RT27 | R-101 | RT69, RT70 |
| R-38 | RT26 | R-102 | RT88, RT89, RT90 |
| R-39 | RT47 | R-103 | RT91 |
| R-40 | RT29 | R-104 | RT92 |
| R-41 | RT29 | R-105 | RT93, RT94 |
| R-42 | RT29, RT30, RT31 | R-106 | RT95 |
| R-43 | RT31 | R-107 | RT94, RT105 |
| R-44 | RT32 | R-108 | RT73, RT105 |
| R-45 | RT13, RT32 | R-110 | RT09, RT18, RT29, RT35 |
| R-46 | RT34, RT67 | R-111 | RT09 |
| R-50 | RT35 | R-112 | RT18, RT29 |
| R-51 | RT36 | R-113 | RT09, RT17 |
| R-52 | RT37 | R-114 | RT09, RT97 |
| R-53 | RT38 | R-115 | RT10, RT104 |
| R-54 | RT39 | — | — |
| R-55 | RT40 | — | — |
| R-116 | RT111 | R-118 | RT112 |
| R-117 | RT108, RT109, RT110, RT114 | R-119 | RT111, RT115 |
| R-120 | RT113 | — | — |
| R-74 | RT64, RT107 | R-83 | RT61 |
| R-84 | RT62 | R-86 | RT64 |
| R-77 | RT116 | R-121 | RT115 |

**Requirement amendments (no new ids).** `R-70` and `R-72` are amended in place by `RD-21` and `RD-22` — the OS-aware app-control guide route and never-Bypass clause and the service-returned onboarding guide variant — and `R-75` by `RD-20`–`RD-22`, including the grant identity that follows the LaunchServices-launched signed bundle (`RD-20`), with no new or renumbered `R-id` (`R-01`..`R-121` unchanged). Golden-host adoption is `RD-20`, recorded in the `RT06`, `RT29`, `RT36`, `RT71`, `RT74` and `RT105` trace context.

**Reverse check.** Every task has a trace pointer to one of `RFR-1`..`RFR-13` (all defined in `PARITY.md`) and a writer agent: `tdd-rust-writer`, `tdd-swift-writer`, `shell-code-writer`, `config-writer`, `docs-writer`. No task cites an undefined `RFR`; no task cites an `R-id` that is absent from `REQUIREMENTS.md`; no requirement is covered only by a retired row.

### 5.8 Operations, diagnostics and budgets

There is no telemetry, so operations are local: compact JSON lines on stderr for failures and interruptions only (request id, method, error code, stage timings), captured by launchd; typed failures rendered in the shell; recordings are the only persistent activity record and are opt-in. The service is idle with no client; the 15 s socket watchdog is the only periodic work. Budgets are contractual: 8 MiB frame, 64 KiB receive, ~2 s send stall, 15 s watchdog, 30 s rebind cap, 0.2 s AX messaging timeout, 5 s traversal, 4,000 nodes/63 depth/2 MiB text, 10 s `get_app_state` cap, 60 s page lease, 2000 ms burst, 2.5 s context-menu recovery, 2.0 s/0.1 s editor readback, 1800 s recording limit. A budget change is a design decision with an RD, not a tuning commit.

### 5.9 Rehearsal and rollback

Before Phase 10 exits: a forced-update rollback on the adopted golden host (macOS 27.3 build 26C60 arm64, RD-20) with the signed bundle launched via LaunchServices, an uninstall/reinstall, a side-by-side run with the original, and a live-recording interruption during apply. Rollback restores the previous bundle, re-registers the agent, restarts the service and leaves the state directory untouched; a recording interrupted by rollback is marked interrupted, never complete. The previous bundle and recovery journal are retained until one successful session, then deleted. No rehearsal is satisfied by a local `cargo run`; each is a recorded host run in `docs/spikes/`.

---

## 6. Risk register

Risk ids use the **`PR-` prefix**, not `R-`, because `R-01`..`R-121` is the requirement namespace in `REQUIREMENTS.md` (id-namespaces.md risk-prefix rule). No risk aliases a requirement.

| ID | Risk | Mitigation | Trigger |
|---|---|---|---|
| PR-1 | A parity row stays `unverified` at a phase Exit and blocks cutover. | Phase 0 fixtures; the phase suites close U-01…U-50; RT99–RT103 audit every matrix; a phase cannot exit with an unnamed unverified row. | A row is `unverified` without a named fixture and gate test, or the phase report lists one. |
| PR-2 | There is no source oracle or test suite, so fixtures could be fabricated or self-asserting. | Fixture manifest + offline `scripts/fixtures-verify.sh`; source-side assertions in probes; byte-exact comparisons; parity review. | A fixture lacks a source-side observation, or a test asserts its own output. |
| PR-3 | AX depth 63/64 and snapshot payload offsets disagree (Gap 3, Gap 4, B-7 — resolved 2026-12-14). | RT01/RT02 fixtures captured from 0.7.10; RD-5 selects 63; source agrees (match). | The probe and RD-5 disagree, or `node_count`/truncation changes with a one-level shift. |
| PR-4 | Recording privacy semantics (disposition map, redactor, secure input) were unrecovered (B-8). | Fixtures captured 2026-12-14 and RD-17 fixes the rules; RT77–RT80 tests close the rows; RT102 audits them; no guess ships. | A privacy row flips without its fixture-backed test or a guessed rule is encoded. |
| PR-5 | Signing, notarization and TCC grants fail on CI or the adopted golden host. | Pinned runners, named secrets, release runbook, local gate, round-trip job; default `macos-15` gate uses seam/fake + fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, and real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`); host facts and the recorded accepted deviations (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items) recorded (RD-20; `docs/spikes/15-golden-host.md`, `17-observation-plane.md`); signed bundle launched via LaunchServices with Choose App scoping (RD-21, RD-22). | Notarization or stapling fails, a grant does not survive a re-signed build, or legacy-pane or Bypass guidance is relied on. |
| PR-6 | The Swift shell grows beyond presentation into business logic or the line budget. | `LSUIElement` + UDS-only review; 3,000-line gate; static check for tool/observation logic. | The line gate fails, or Swift parses a snapshot/decides a permission. |
| PR-7 | Scope creep into browser-bridge functionality or a playback engine. | RD-10 and Gap 62 recorded as exclusions; route 04 presentation-only; no bridge dependency. | An extension, WebSocket, relay or playback symbol appears in the tree. |
| PR-8 | Clients expect the removed XPC/Mach surface. | UDS admin tier + documented migration; D-04/D-14; docs state the removal. | A client targets `ai.kimi.cu.service` or a `MachServices` key appears. |
| PR-9 | An input path silently falls back to global posting or cursor movement. | Static test for `CGEventPost(`/IOHID/warp; typed degradation; integration trace. | Any global post or cursor warp exists, or a missing symbol falls back. |
| PR-10 | Recording starts without consent or records private/secure content. | Service-side consent assertion; privacy fixtures; secure-input redaction; tool-tier refusal. | A start without `consent:true` succeeds, or a private/secure field writes plaintext. |
| PR-11 | Update apply or rollback leaves the machine broken. | RT92 round-trip, RT94 backup/journal, RT105 forced-failure rehearsal; previous bundle retained. | A forced rollback does not restore the bundle/agent, or a healthy session is not reached. |
| PR-12 | Peer policy is too permissive (unsigned accepted) or too strict (all clients rejected). | Signed/unsigned integration tests; audit-token test; release override absence; allow-list from the app identity. | An unsigned peer is admitted in a release test, or the app-identity peer is refused. |
| PR-13 | The CI gate goes green with nothing run. | `if: always()` aggregator; non-zero test/coverage asserts; no trigger `paths:`; no default-profile filter. | A heavy job is skipped but `Gate success` is green, or a zero-test run passes. |
| PR-14 | Golden-host drift makes AX/screenshot fixtures unstable. | One golden host (macOS 27.3 26C60 arm64, RD-20) adopted with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14 remains the deployment floor), structural goldens, hashed manifest; default gate uses seam/fake + fixtures; re-capture on OS change. | A golden changes without a fixture PR. |
| PR-15 | Sizing optimism: a "one-day" task spans four modules. | Task contract (atomic, ≤5 criteria, one agent); phase Exit review; split with a letter suffix when discovered. | A task lists more than one boundary or more than five acceptance criteria. |
| PR-16 | The Full Disk Access grant does not reach the process that performs the Safari write (the launch-agent child), or is lost on a re-sign or update, so `mcp.safari.enable` always refuses. | RT115/RT116 assert the probe from the service process, not the shell; a denied grant is `webdriver_plist_denied` with the pane guide, never a silent failure; the user-run helper stays documented as the zero-grant fallback; the implementation spike must prove the grant before the write ships. | The signed app holds Full Disk Access but the service's probe still returns `EPERM`, or an update loses the grant. |

---

## 7. Milestones and sizing

### 7.1 Milestones

| Milestone | Content | T-shirt | Critical path |
|---|---|---|---|
| `M0` | Phase 0 gate: probes RT01–RT08, fixtures, manifest/verify, blocking triage | S | M0 → M1 |
| `M1` | Walking skeleton: workspace/CI, framing, token, server, hello/invoke/`list_apps`, shell, e2e gate | M | M1 → M2 |
| `M2` | Observation plane: AX budget/read/render, snapshot/lease/binding, six app/window/observation tools | L | M2 → M3 |
| `M3` | Screenshots: capture, masks, JPEG, five-key attachments, preview store | M | M3 → M4 |
| `M4` | Input plane: substrate, preflight/editor safety, ten input tools, context menu, burst | L | M4 → M5 |
| `M5` | Control surfaces: full UDS, peers, approval, admin tier, MCP front-end | L | M5 → M6 |
| `M6` | Menu-bar app: nine routes, navigation, onboarding, agents, Safari MCP configuration and the Full-Disk-Access-gated Safari write, preview, snapshots | M | M6 → M7 / M6 → M8 |
| `M7` | Lifecycle/install: launch agent, TCC, modes, watchdog, install/uninstall/coexistence | M | M7 → M9 |
| `M8` | Recording: consent, sources, normalise, filter, redact, storage, limit, HUD, MCP tools | L | M8 → M9 |
| `M9` | Distribution/update: assembly, sign, notarize, checksums, round-trip, updater, rollback | M | M9 → M10 |
| `M10` | Parity closure: `debug_tap`, RDs, fixture closure, security sweep, rehearsal, cutover record | M | M10 |

### 7.2 Sizing and sequencing

- **Total:** 11 epics, 11 phases (0–10), 123 tasks. Sizes are T-shirt estimates for one writer agent at roughly one task-day; they are not calendar commitments.
- **Critical path:** M0 → M1 → M2 → M3 → M4 → M5 → M6 → {M7, M8} → M9 → M10. Observation precedes screenshots because attachments need a snapshot; screenshots precede input because verification reads back a frame; input precedes control surfaces because the full UDS must carry real handlers; the shell follows the control plane; lifecycle (M7) and recording (M8) both follow the shell and run in parallel, because Phase 8's Entry is Phase 4/5/6 Exit; distribution (M9) needs both lifecycle and recording Exit.
- **Parallelisable after M6:** RE7 (lifecycle) and the RE9 release skeleton (RT87–RT92) can run concurrently with RE8 once the control plane is stable, provided no phase Exit is declared early. The RE10 parity audits (RT99–RT103) can start per matrix as soon as that matrix's fixtures and tests exist.
- **Buffer:** Phase 0 and Phase 10 carry the schedule buffer. A failed probe consumes buffer in Phase 0, never in a port phase; an unresolved fixture consumes buffer in Phase 10, never a silent row flip.
- **Definition of done:** a task is done when its named test is in the merge gate and green, its acceptance list is satisfied, and its trace pointer and owner are present. A phase is done when its `Exit` gate passes. A milestone is done when its phase Exit passes and its evidence is committed.

### 7.3 Decisions: open, blocking and resolved

These are carried from the owning documents; a resolution cites the owning RD and D-entry, never a widened task.

- **RESOLVED B-1 (RD-18).** The MCP observation-state tracker is recovered from 0.7.10: `ServiceIPC.ObservationStateTracker` defaults to 128 entries keyed by Surface, tracks `nextRevision` under an `NSLock` scoped by `sessionID`, and evicts the minimum-revision entry when full. Fixture `mcp/observation-state-bound.json` captured 2026-12-14; RE5 `RT55` pins the target test; U-11 stays active until that test lands.
- **RESOLVED B-3 (RD-12).** The design and architecture promise attachment SHA-256 (`DESIGN:110,346,397`; `ANTON-CU-DESIGN-AND-FLOW.md:449`; `ARCHITECTURE:226`), and the source never populates it (Gap 34). RD-12 registers the target-only `sha256` key; `shot11` is `fixed` (D-19) with its own regression test (F-3).
- **RESOLVED B-5 (RD-19/D-22).** `debug_tap` is listed in the 0.7.10 tool list with no observed runtime guard; the target release-disables it behind the `debug-tap` Cargo feature with no environment override and omits it from the release method list. Fixture `input/debug-tap-availability.json` captured 2026-12-14; `in18` is `fixed` (D-22); U-34 is retired; RE10 `RT97` implements the release-gated port.
- **RESOLVED B-7 (RD-5, fixtures).** The 0.7.10 re-disassembly confirms depth 63 (`AXTree.dump@0x100038470`: `cmp x9, #0x3f; b.gt` at `0x100038c28`/`0x100038db4`; node cap `cmp #0xf9f`) and `AxSnapshot.nodes` at `+0x50` (`nodes.getter@0x10005a860`; the `+0xa0` reading is the `PageLease` field of the state object). Fixtures `ax/depth-bound.json` and `ax/snapshot-payload-layout.json` captured 2026-12-14; source agrees with RD-5 (match); U-20/U-22 were closed by the RE2 `RT28` tests (`ax::ax02_depth_bound`, `ax::ax12_snapshot_payload_layout`) merged in PR #15.
- **RESOLVED B-8 (RD-17).** Recording privacy is recovered (2026-12-14): the `[class:2][payload:6]` disposition encoding over `0x00`/`0x01`/`0x02`/`0x43`/`0x80` with bits 6–7 decoded by `reason.getter`; the ordered 13-rule English-script redactor table (one CJK source rule excluded) with its seven replacement tokens and validators; and the secure-input rule (`text_input` with `secureInput:true` has no text). Fixtures `recording/{disposition-map,redactor,secure-input}.json` capture them; `rec07`/`rec09`/`rec10` (U-39/U-41/U-42) stay `unverified` until RE8 `RT79`/`RT80` tests land (audited by RE10 `RT102`).
- **RESOLVED B-11 (RD-13/RD-14).** `DESIGN` §2.3 chose two target-side divergences: `drag_paths` returns `ok` (source struct lacks it; U-17) and the desktop-access file gets a versioned envelope (source schema unknown; U-49). RD-13 registers the top-level `ok` (D-20) and RD-14 the versioned envelope (D-21); both rows are `fixed` (F-10).
- **RESOLVED (RD-20).** The plan's golden host is the macOS 27.3 (build 26C60) arm64 host adopted with the recorded accepted deviations from the macOS 14 recipe: macOS 27.3 (26C60) instead of macOS 14, network on, and the daily-use user (`docs/spikes/15-golden-host.md`; `docs/spikes/17-observation-plane.md:94-98`). Fixed display scaling and synthetic-app provisioning were not accepted as deviations and remain host-preparation/RT06 items (`docs/spikes/15-golden-host.md:5-8,49-57`). macOS 14 remains the deployment floor; the default `macos-15` gate uses the platform seam, `test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`), not a GitHub CI job.
- **RESOLVED (RD-21/RD-22).** The macOS 27.3 app-control grant path is Privacy & Security → System & App Protection Override with `+` → **Choose App** for the signed app, and Bypass System Protections is never instructed, requested, required or relied on. The service returns the OS-aware guide variant and the shell renders it, with `probe` and `ensure` no-prompt and timeout semantics unchanged. The development host's broad override is a recorded test-host fact only, never a product path. Implemented by RE6 `RT63` and RE7 `RT71`; the override pane deep link stays open as `Q15`.

- **OPEN: Is `get_window_state` exempt from the approval token?** — options: require the token by default (current plan) or reproduce the source's observed exemption — `DESIGN.md` Q14; `PARITY.md` U-09.
- **OPEN: Does `invoke` inherit the 180 s default when `deadline_ms` is absent?** — options: require a positive deadline at the service and supply 180 s only in the front-end, or inherit 180 s in the service — `DESIGN.md` Q5; `PARITY.md` U-05.
- **OPEN: Is the recording limit enforced by wall clock or monotonic uptime, and is 1800 s the default?** — options: 1800 s on the monotonic clock (current plan) or a different cap if a source constant is later recovered — `DESIGN.md` Q9; `PARITY.md` D-17.
- **OPEN: Does the browser-route status file exist for a future bridge?** — options: show `not-installed` unconditionally, or read a local status file if one is ever written — `DESIGN.md` Q11; RD-10.
- **OPEN: Is the Safari Developer-features toggle still required once Anton-CU writes the plist key?** — options: keep Settings ▸ Advanced ▸ Show features for web developers as a user prerequisite (current docs), or drop it if a spike proves the key alone suffices — RD-16; `R-119`; `runbooks/safari-automation.md`.
- **OPEN: Does the Full Disk Access grant reach the launch-agent child that performs the Safari write?** — options: grant the app and rely on the responsible-process identity (current design), or fall back to the user-run helper if the spike shows the child is denied — RD-16; `PR-16`; `R-77`.
- **OPEN (implementation-time): Q15 — what is the System and App Protection Override deep link on macOS 27.3, and does a public probe expose grant scope?** — options: verify the pane link on the adopted golden host in RE7 `RT71` and record the observed URL, or fall back to the Privacy and Security root if no deep link exists; record scope visibility as a limitation if no public API exists, and invent no URL or scope-probe API because the public trust probe does not report whether a grant came from Choose App or the broad override — `DESIGN.md` Q15; RD-20, RD-21, RD-22; RE7 `RT71`.

### 7.4 Plan status at this revision

Phase 0 has run and RE1 is **DONE** (merged to `main` via PR #14 with `Gate success` green; branch deleted): `docs/spikes/` holds the capability records `01`–`07` and the evidence records `10`–`18`; `scripts/fixtures-verify.sh`, the `fixtures/kimicu-0.7.10/` tree, the Rust workspace (`crates/cu-core`, `crates/cu-macos`, `crates/cu-service`), the Swift shell skeleton (`apps/AntonCU`) and `.github/workflows/ci.yml` are committed on `main`; the RE1 audit is remediated.

**RE2 — Observation plane is DONE** (merged to `main` via PR #15 with `Gate success` green on the PR head; squash-merged; branch `topic/re2-observation-plane` deleted): all 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed at merge with 746 tests green, coverage 96.58% lines / 95.31% branches (4560/618) — above the ≥90% line and ≥90% branch floor — 30 fixtures verified, and the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true` — no secrets) is recorded in `docs/spikes/17-observation-plane.md`, while real-AX conformance remains ENTRY for the `tcc-integration` lane. **RE3 — Screenshots and attachments is IMPLEMENTED ON BRANCH on `topic/re3-screenshots` (branch includes `origin/main` via a clean merge; PR #18 pending merge; 1082 tests, 92.73%/92.12%, 34 fixtures; golden-host real-SCK conformance green 2026-12-17)**; RE4+ remain **Not started**. Every remaining task above is an obligation with a named proof, and no port task may start behind a governing probe that has not passed. The CI tool pins O-1/O-2/O-3/O-6/O-10 and the earlier O-4/O-5/O-7 closures (toolchain pins in `ci.yml`/`Cargo.toml`/`rust-toolchain.toml`; SwiftLint 0.65.1, SwiftFormat 0.64.7 checksum-verified; Xcode/Node image defaults printed in CI; branch-protection rule `Gate success`, strict, 0 approvals, no bypass, force pushes and deletions off) are closed (`CI-AND-RELEASE.md` §2.2, §4.5, §11).

**Remediation merged (2026-12-16, `topic/re1-re2-remediation`, PR #17).** The 2026-12-16 supermoon audit (39 items) remediation phases 1–4 are done and merged on `main` via PR #17 (`2ef6490`, squash; branch deleted). Current verification on `main`: 945 tests listed in the default nextest profile (`cargo nextest list --locked`), 34 fixtures verified (`scripts/fixtures-verify.sh`: 31 at PR #17 merge plus the three RE3 static screenshot fixtures on `topic/re3-screenshots`), RD-23/D-23 (typed render errors) and RT11A (shared response cap and envelope hydration, U-02 retired) added, CI-1 Swift line-budget fix applied, and the local PARITY selector check documented in `docs/CI-AND-RELEASE.md` §9. The 746-test / 30-fixture figures above are the PR #15 merge snapshot. **RE3 — Screenshots and attachments is IMPLEMENTED ON BRANCH on `topic/re3-screenshots` (branch includes `origin/main` via a clean merge; PR #18 pending merge):** RT29–RT34 implementation is complete — 1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) / 92.12% branches (958/1040); 34 fixtures verified; PARITY §6 13/13 rows (12 match + 1 fixed, `shot11`/D-19) with U-26/U-27/U-28 closed. Golden-host real-SCK conformance was executed 2026-12-17 and is GREEN with the signed temp bundle `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok; display 2048x857, `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`; subregion 320x200, `byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window 989x646, `byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; all `status: ok`; commands and `codesign` evidence in `docs/spikes/05-screencapturekit.md` (no image bytes printed/persisted). Auth-dialog masking remains proven by the TCC-free seam/fixture test `shot06` (no live auth dialog used); the `tcc-integration` GitHub job remains planned/not present (O-13); the leased-window path tracks the pool lease around single-shot `SCScreenshotManager` (not full leased `SCStream`); `PreviewStore` is shared across connections but the RT34 fake-session seam remains until RE8; the admin gate seam remains RE5 `RT53`. What remains for RE3: merging PR #18 and the post-merge status-board update.

**Documentation roll-in (RD-20..RD-22).** The golden host is the macOS 27.3 (build 26C60) arm64 host adopted with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items); macOS 14 remains the deployment floor; the default `macos-15` gate uses seam/fake + fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, while real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`). The OS-aware app-control guide path and fine-grained per-app posture are RD-21/RD-22, with `Q15` open for verification in RE7 `RT71`. IDs and counts are 123 tasks, `RT121`, `R-121`, `RD-23`, `Q15`, and RE4+ remain **Not started**.
