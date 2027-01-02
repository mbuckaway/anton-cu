# Anton-CU — design

| Item | Value |
|---|---|
| Status | Target design. The fact base is `docs/source-inventory.md`; the target architecture is `docs/ARCHITECTURE.md`. |
| Companions | `docs/ARCHITECTURE.md` (RD register, planes, flows), `docs/source-inventory.md` (evidence), `docs/ANTON-CU-DESIGN-AND-FLOW.md` (narrative), `docs/ui/README.md` (the UI build contract index) and its set — `UI-INVENTORY`, `UI-DATA-MAP`, `UI-BEHAVIOUR`, `UI-DESIGN-SYSTEM`, `UI-COPY-DECK`, `UI-GEOMETRY`, `UI-LOCALISATION`, `UI-GAP-REGISTER`, `UI-PLATFORM-SEAM` — and `mockups/README.md` (UI) |
| Platform | macOS-only for this plan (macOS 14+ arm64 first); Windows and Linux follow later behind the same core traits |

**Purpose.** This document is the how. It turns the architecture into implementable decisions: port strategy, crate layout, concurrency, the frozen data contract, errors, tests, migration and the open questions an implementer must not guess.

> **Review corrections**
> - The original had two transports and one handler. The port keeps one handler and one transport (RD-2).
> - "Port" here means behaviour and contract, not source: the original application's source is not in this workspace (`docs/source-inventory.md:733`); the target sources (`crates/` and `apps/AntonCU/`) now exist.
> - The source has no oracle and no test suite (`docs/source-inventory.md:665`). Parity rows are authored from committed contracts, never discovered from a golden transcript.
> - Recordings use a new state root; nothing is imported from the original application.

## 1. Purpose and non-goals

**Purpose**

- Give an agent a reliable observe, act and verify loop on macOS through one local control plane.
- Keep the capability in one engine, the presentation in one thin shell, and the platform behind six core traits plus the `ObservationProvider` observation seam.
- Make every boundary explicit: wire names, limits, error codes, permissions and storage.
- Make the port testable without an oracle by turning every observed fact into a fixture and every divergence into a recorded decision.

**Non-goals**

- No cloud, account, telemetry, analytics, crash reporting, remote configuration or update poll (RD-7).
- No TCP listener, no loopback listener, LAN mode, wildcard bind or remote client.
- No browser-bridge functionality; the panel route is a seam only (RD-10).
- No vendor agent kernel, no prompt orchestration and no model hosting.
- No deterministic playback engine; the source has none (`docs/source-inventory.md:725`).
- No Windows or Linux implementation in this phase; only the seam they will use.
- No UI framework migration beyond the thin SwiftUI shell (RD-3).
- No synthetic cursor overlay: the service posts no cursor warp (RD-6) and the shell draws no cursor (`UI-D-13`).
- No second detail window: the preview is one floating window whose paused surface is a card inside it (`preview-paused`), not a companion window (`UI-D-13`).
- No binary compatibility with the original application's private state or signatures.

## 2. Port strategy

### 2.1 Strangler, not big-bang

The port replaces behaviour seam by seam. A seam is a wire object, a tool, a capture path, an input path, a recording path or a panel surface. Each seam has a parity row and a gate test; the seam is not "done" because code compiles.

A seam flips only when all four conditions hold:

1. Its parity rows read `match` or `fixed`; no owned row is `mismatch` or `unverified`.
2. Its gate test is in the merge gate and green, including the failure paths.
3. The rollback path is rehearsed: previous bundle, previous agent registration, state directory intact.
4. No identity is shared with the original: distinct bundle, launch label, socket, token, state directory and recordings root (RD-11).

The first vertical slice is a walking skeleton: `hello` plus `invoke` of `list_apps` over the real socket, with the shell showing service status, one gate test per step, and no other tool implemented. It proves the plane, the peer gate, the envelope, the engine and the shell transport before any observation or input code exists.

### 2.2 Port order

Proven, low-risk cores first; each step leaves a runnable service.

| Step | Seam | Why first | Exit evidence |
|---|---|---|---|
| 1 | Framing, envelopes, `hello`, response envelope | Every later seam rides on it | Conformance tests against the committed protocol artifact |
| 2 | Sessions, pending registry, menu owners, deadline, cancel | The lifecycle every tool depends on | Duplicate, cancel, deadline and disconnect tests |
| 3 | Admission gate and dispatcher | Serialises execution and protects every handler | Gate order and maintenance-drain tests |
| 4 | Observation: AX capture, snapshot store, page lease, pinning, paging | Input cannot be correct without it | 4000-node fixture, lease expiry, stale binding |
| 5 | Screenshot capture and attachments | Completes the observe half | JPEG shape, masks, size cap, extra-window cap |
| 6 | Input: activation, click, type, keys, scroll, set, select, secondary action, paste, drag, drag_paths | Highest risk; needs 4 and 5 | Per-tool success and refusal fixtures, cursor-safety checks |
| 7 | Recording pipeline and HUD control ops | Depends on observation and input events | Filter, redaction, session finalise, discard |
| 8 | MCP stdio front-end, admin ops, shell routes, update | Edge surfaces over a proven engine | End-to-end MCP call, nine route snapshots, update rollback |

`debug_tap`'s availability gate is implemented in RT08 behind the `debug-tap` Cargo feature (the release method list omits `debug_tap`; core predicate `cu-core::tools::debug_tap::available`); the tap body was implemented in RE10 `RT97` and stays release-gated. The browser route is built with the shell but has no backend (RD-10; Q11).

### 2.3 Disposition

| Source component | Evidence | Disposition | Target | Note |
|---|---|---|---|---|
| UDS framing and connection state machine, server, watchdog, rebind | `docs/source-inventory.md:30-54` | Ported | `cu-core::uds` (`frame`, `conn`), `cu-service::server` | Behaviour preserved; the frame/connection state machine lives in `cu-core::uds` over `Read` + `Write`, the accept loop and bind watch stay in the service, wire types in the core; bind owned by the service (RD-2A) |
| `hello`, `invoke`, `cancel`, `finish_cell` | `docs/source-inventory.md:60-67` | Ported | `cu-core::uds` (`conn`, `handshake`, `invoke`, `cancel`, `menu`), `cu-core::session` | Gate order preserved; admin tier added beside it (RD-4A) |
| XPC Mach services and XPC peer validation | `docs/source-inventory.md:451-454` | Dropped | — | Replaced by the UDS peer gate (RD-2); parity rows `fixed` |
| Shared service-handler entry | `docs/source-inventory.md:147-149` | Ported | `cu-service::dispatcher` | One entry behind UDS only |
| 21-tool engine and dispatch table | `docs/source-inventory.md:173-200` | Ported | `cu-service::handlers`, `cu-core::tools` (`registry`, `alias`, `control_panel`, `<tool>`) | Tag order frozen; catalog order is metadata only |
| Alias map and tool schemas | `docs/source-inventory.md:229-247` | Ported | `cu-core::tools::alias` | Names verbatim; snake_case wire (RD-5A) |
| Admission gate and maintenance queue | `docs/source-inventory.md:92-96` | Ported | `cu-core::admission` | Bounded lock waits preserved |
| Deadline, cancellation, interruption records | `docs/source-inventory.md:102-106` | Ported | `cu-core::pending` | First-wins completion latch |
| Pending registry and menu-owner tokens | `docs/source-inventory.md:112-116,516-520` | Ported | `cu-core::pending`, `cu-core::menuowners` | Opaque 72-char token preserved |
| Snapshot store, page lease, pinning, burst context | `docs/source-inventory.md:122-141` | Ported | `cu-core::observation` (`snapshot`, `page`, `binding`) | Depth 63 (RD-5; Q1) |
| AX capture and text rendering | `docs/source-inventory.md:291-317` | Ported | `cu-macos::ax`, `cu-core::observation::render` | Multi-attribute reads, 0.2 s timeout, bounds |
| Chromium/Electron flags and priming | `docs/source-inventory.md:323-325` | Ported | `cu-macos::apps` | Flags are load-bearing for routing |
| ScreenCaptureKit capture, JPEG, masks | `docs/source-inventory.md:344-367` | Ported | `cu-macos::capture` | Auth dialog masks preserved |
| Input substrate: `CGEventPostToPid`, SkyLight | `docs/source-inventory.md:380-384` | Ported | `cu-macos::input`, `cu-macos::skylight` | No global post, no cursor warp (RD-6) |
| Context-menu recovery | `docs/source-inventory.md:417-424` | Ported | `cu-macos::input::ctxmenu` | 2.5 s deadline, guard conditions preserved |
| Pending editor writes | `docs/source-inventory.md:430-434` | Ported | `cu-core::input` state machine | Decision ladder and replay predicate |
| Recording capture, normalise, filter, redact, JSONL | `docs/source-inventory.md:542-597` | Ported | `cu-core::record`, `cu-service::recording` | Consent enforced by the service (Q8) |
| Recording action journal | `docs/source-inventory.md:596` | Ported | `cu-service::recording` | Sidecar of agent tool calls |
| Recording playback | `docs/source-inventory.md:725` | Not ported | — | Did not exist; not invented |
| Browser bridge: extension, relay, installer | `docs/source-inventory.md:630-640` | Dropped | `apps/AntonCU` route seam only | RD-10 |
| Telemetry: app, daemon, extension stacks | `docs/source-inventory.md:617-628` | Dropped | — | RD-7; zero retained surfaces |
| MCP stdio front-end | `docs/source-inventory.md:276-277` | Rewritten | `cu-service::mcp` | UDS client, not XPC client (RD-4) |
| Menu-bar app, panel, onboarding, HUD | `docs/source-inventory.md:490-500` | Rewritten | `apps/AntonCU` | SwiftUI, presentation only (RD-3; Q7) |
| Updater | `docs/source-inventory.md:526-528` | Rewritten | `cu-core::update` + `cu-service::update` | Pure check/verify/apply/state/env/fence engine in `cu-core`; `GitHubReleases` (`ureq` + native-tls), `UpdateManager`, `MacUpdatePlatform` and the `anton-cu update` helper in `cu-service`; in-process `minisign-verify` crate; user-initiated GitHub Releases only (RD-9; Q13) |
| `debug_tap` | `docs/source-inventory.md:223` | Ported, gated | `cu-core::tools::debug_tap`, `cu-service::handlers` | Availability gate implemented in RT08 (`debug-tap` feature, release method list omits `debug_tap`); tap body implemented in RE10 `RT97`; release-disabled unless explicitly enabled |
| Permissions flow and TCC probes | `docs/source-inventory.md:470-475` | Ported | `cu-macos::permissions`, shell onboarding | Probe without prompting |
| Desktop-access settings | `docs/source-inventory.md:481-483` | Ported | `cu-service::admin`, `cu-macos::paths` | New versioned schema (RD-14; Q6) |
| Launch agent and registration | `docs/source-inventory.md:449-450` | Rewritten | `cu-macos::launchd` | No MachServices; service binds (RD-2A) |
| Agent detection and connect toggles | `docs/source-inventory.md:496` | Partial | `cu-service::admin`, `cu-core::agentconfig` | Per-agent switches stay copy-only; the separate `Use Safari MCP` toggle is the only writer, through `mcp.safari.get`/`mcp.safari.set` and the per-agent adapters (RD-15; Q12) |

Deliberate wire divergences from the source, each recorded as `fixed` with the deciding RD rather than silently matched:

| Divergence | Decision | Why |
|---|---|---|
| No XPC transport; every client is UDS | RD-2 | Both source transports converged on one handler (`docs/source-inventory.md:199-200`); the port keeps the handler and one authenticated plane |
| Token compared in constant time | RD-2 | The source evidence contradicts itself (`docs/source-inventory.md:669`) |
| Wire keys snake_case, explicitly mapped | RD-5A | The source's mapping strategy is unknown (`docs/source-inventory.md:674`) |
| Attachment `sha256` populated | RD-12 | Declared but never populated in the source (`docs/source-inventory.md:697`); every attachment carries a digest over the decoded bytes so integrity is checkable locally |
| `drag_paths` result carries a top-level `ok` | RD-13 | The source result struct omits it while its schema promises it (`docs/source-inventory.md:681`); `ok` is uniform across every other tool result |
| Recording start requires a service-side consent assertion | Q8 | The source enforced consent only in one front-end (`docs/source-inventory.md:724`) |
| Desktop-access file has a versioned envelope | RD-14 | The source schema is unrecovered (`docs/source-inventory.md:713`); R-73 already requires the write to be versioned (Q6) |

## 3. Crate graph and workspace layout

### 3.1 Graph

```
apps/
  AntonCU/                     SwiftUI shell, presentation only, UDS client
crates/
  cu-core/                     protocol, state, tools, observation model, recording, errors
  cu-macos/                    AX, capture, input, permissions (OS-aware guide routing, RD-21), launchd, code-signing
  cu-service/                  binary anton-cu: server, dispatcher, handlers, admin, mcp, cli, update

apps/AntonCU  --ANTON-CU-UDS-1-->  cu-service
                                      |-- cu-core
                                      |-- cu-macos
                                             |-- cu-core
```

Rules:

- `cu-core` has no platform dependency and no network dependency. `cu-core::update` is pure: `check` (release version, deterministic GitHub asset URLs, `SHA256SUMS` and minisign trust chain, offline fixture source/fetcher), `verify` (in-process `minisign-verify = "=0.3.2"` plus SHA-256), `apply` (apply state machine and `UpdatePlatform` seam), `state` (`update-state.json`, `auto-upgrade-status.json`, `update-recovery.json`), `env` (`ANTON_CU_UPDATE_*`) and `fence` (recording/maintenance activity leases). No HTTP client is linked into `cu-core`.
- `cu-macos` depends on `cu-core`; it implements the six core traits and the `ObservationProvider` seam and returns core types. `cu-macos::lease` wraps the `fstat`/`stat` identity check for the inherited maintenance lease descriptor.
- `cu-service` depends on both; it is the only crate that composes platform and core. It is also the only crate that carries an HTTP client: `ureq = "=2.12.1"` with `native-tls` implements `GitHubReleases` (`ReleaseSource` + `ReleaseFetcher`) and the `anton-cu update` helper's `MacUpdatePlatform` in `cu-service/src/update.rs`. The release pipeline pins the separate `minisign` CLI 2.0.1 (checksum-verified) for signing and round-trip verification; the app never invokes the CLI and verifies in-process with the `minisign-verify` crate against the embedded `packaging/minisign.pub`.
- The frame codec and the per-connection state machine live in `cu-core::uds` (`frame`, `conn`, `handshake`, `invoke`, `cancel`, `deadline`, `pending`, `response`), written against `Read` + `Write` so the same state machine runs over a socket, a duplex pipe or an in-memory buffer in tests; the accept loop, socket bind, the 15 s watchdog and the admin tier stay in `cu-service` (`server`, `watchdog`, `admin`); wire types and their snake_case mapping live in `cu-core` (`protocol`, `wire`); the peer audit token and SecCode policy live in `cu-macos::codesign`. There is no `cu-macos::uds::peer`; the platform crate never frames or routes a message.
- The Swift app depends on neither; it speaks the wire only.
- Windows and Linux crates (`cu-windows`, `cu-linux`, owned elsewhere) depend on `cu-core` and implement the same six traits. No core API changes for them.

### 3.2 Target layout

Amended in RE2 to the implemented module layout. Where an earlier revision of this sketch differed
from a `PARITY.md` `target_impl` cell (`catalog.rs`/`dispatch.rs` vs `tools/`, `observe/` and
`bounds.rs` vs `observation/`, `cu-macos/src/ax.rs` vs `ax/`), the `PARITY.md` cell wins and this
section follows it; there are never two paths for one symbol.

```
crates/cu-core/src/
  protocol.rs      envelope, hello, invoke, result wire types
  wire.rs          serde types, snake_case mapping, fixtures
  uds/             frame, conn (generic over Read + Write), handshake, token,
                   json, response (invoke/cancel/deadline/menu/diagnostics in RE5)
  tools/           mod, registry (21 tools, tag order, dispatch, unknown-tool
                   sentinel 0x15), alias (alias map, generic keys), control_panel
                   (pseudo-tools), system_state, <tool>.rs (one module per tool)
  observation/     mod, bounds (capture and traversal bounds), truncation, render,
                   snapshot/{mod,store} (store and pinning), page (lease/paging),
                   binding (refusal before input)
  platform.rs      six core platform traits + ObservationProvider seam
  test_platform.rs test-platform fake implementing the seam
  session.rs       session id, observation context, connection state
  pending.rs       pending requests, deadlines, completion latch
  menuowners.rs    opaque menu-owner tokens
  admission.rs     recursive gate, job queue, maintenance drain
  input/           channels, effect and verification types, editor-write ladder
  record/          mod, consent, session, source, tap, ax, event, normalise, filter,
                   redact, secure_input, store, limit, journal, attribution
                   (the RE8 implemented recording modules)
  update/          mod (UpdateError), check (ReleaseSource/ReleaseFetcher traits,
                   GitHub asset URLs, fixture source/fetcher), verify (minisign-verify
                   + SHA-256), apply (UpdatePlatform seam, state machine, journal
                   builder), state (update-state/auto-upgrade-status/recovery-journal
                   schemas), env (ANTON_CU_UPDATE_*), fence (recording/maintenance
                   activity leases; ANTON_CU_RECORDING_MAINTENANCE_FD), fake
                   (test-platform update double)
  agentconfig/     agent paths, journal, ownership classification, adapters
  result.rs        ok, verified, effect, verification_required
  error.rs         transport, policy, tool and platform errors
  clock.rs         monotonic clock trait
  paths.rs         state path trait

crates/cu-macos/src/
  ffi.rs           single macOS platform FFI module (RS-7): every C/Objective-C call
                   and raw pointer; safe decision helpers over injected callbacks;
                   crate root `#![deny(unsafe_code)]`, one module-level `#[expect]`
  apps.rs          live ProcessAndWindows/Clock/Permissions/ObservationProvider:
                   CGWindowListCopyWindowInfo, CGPreflightScreenCaptureAccess and
                   AXIsProcessTrusted probes, AX supplemental windows, injectable seams
  ax/              mod (TraversalBudget, MAX_DEPTH, MAX_NODES), attrs (multi-attribute
                   copy), read (system reader, 0.2 s timeout), live (LiveObservation
                   over AxSeams/SystemAXReader), traverse (bounded tree walker),
                   chromium (classification, priming)
  record.rs        event tap, AX observer and secure-input probe FFI (RE8; OPEN-2:
                   one FFI file for event tap + AX observer + secure-input probe)
  lease.rs         lease descriptor identity helpers (`fstat`/`stat` via the single
                   FFI module): fd identity, path identity, owner-uid match, current uid
                   (RE9 RT129)
  capture/         ScreenCaptureKit capture, JPEG encode, masks (RE3)
  input/           pid-scoped input delivery, SkyLight, context-menu recovery (RE4)
  permissions.rs   permission probes, waiter and OS-aware guide routing (RD-21, RE7)
  agentconfig.rs, launchd.rs, codesign.rs, paths.rs, lock.rs, signals.rs
                   (implemented by their owning epics, RE3–RE9)

crates/cu-service/src/
  main.rs          service | mcp | update | session and per-tool CLI subcommands
  cli/             command (clap 4.6.10 tree, tool-argument mapping), dispatch
                   (session loop, consent prompt, attachment files), mod
  server.rs        bind, chmod, accept loop
  watchdog.rs      15 s fd and path check, rebind with backoff
  dispatcher.rs    validate, admit, deadline, cancel, reply
                   (the connection state machine lives in cu-core::uds)
  handlers/        mod + one module per tool (thin wire adapters over cu-core)
  admin.rs         status, permissions, desktop access, recording, update, settings
  recording.rs     coordinator, session lock, stores, recording activity lease
  update.rs        GitHubReleases (ureq), UpdateManager, MacUpdatePlatform,
                   MacLeasePlatform, the anton-cu update helper, inherited-fd check
  mcp.rs           JSON-RPC line loop, UDS client
```

### 3.3 Source to target mapping

| Source fact | Target |
|---|---|
| `RuntimeSocketServer` and connection lifecycle (`docs/source-inventory.md:30-54`) | `cu-service::server`, `conn`, `watchdog` |
| `RuntimeInvokeRequest` and response envelope (`docs/source-inventory.md:276`) | `cu-core::protocol`, `wire` |
| 21-tag dispatch table (`docs/source-inventory.md:173-193`) | `cu-core::tools` (`registry`), `cu-service::handlers` |
| `ToolExecutionGate` (`docs/source-inventory.md:92-96`) | `cu-core::admission` |
| `ObservedSnapshotStore`, `PageLease` (`docs/source-inventory.md:122-132`) | `cu-core::observation` (`snapshot`, `page`) |
| `AXTree`, `TraversalBudget` (`docs/source-inventory.md:291-306`) | `cu-macos::ax` |
| `Screenshot.Screenshot.capture` (`docs/source-inventory.md:344-356`) | `cu-macos::capture` |
| `BackgroundInput`, SkyLight wrappers (`docs/source-inventory.md:380-384`) | `cu-macos::input`, `skylight` |
| `PermissionFlow` (`docs/source-inventory.md:470-475`) | `cu-macos::permissions` (Accessibility and Screen Recording only; no Full Disk Access probe — RD-16) |
| `RecordingPipeline`, `JSONLStore` (`docs/source-inventory.md:558-597`) | `cu-core::record`, `cu-service::recording` |
| `ControlPanelPresenter`, routes (`docs/source-inventory.md:490-500`) | `apps/AntonCU` |
| `LaunchAgent.install` (`docs/source-inventory.md:449-450`) | `cu-macos::launchd` |
| Telemetry and browser bridge (`docs/source-inventory.md:617-640`) | No target; excluded |

### 3.4 Async boundary

There is no async runtime. The workload is a handful of local clients, one admitted tool at a time, and platform APIs that are either blocking C calls or callback-based. A thread model is simpler to reason about, simpler to cancel, and avoids a runtime in a menu-bar service.

| Context | Model | Notes |
|---|---|---|
| UDS accept | One blocking thread with a poll timeout | Also runs the 15 s watchdog tick |
| Per connection | One reader thread | Bounded number of connections; reader closes on `recv <= 0` |
| Writes | Serialized per connection by a send lock | Called from the dispatcher thread |
| Engine | One worker thread with a bounded job queue | Serial execution by design; maintenance drains at depth zero |
| Deadline | One timer thread with a small wheel | First-wins completion latch per request |
| Recording | One tap thread with a run loop plus one pipeline thread | Tap and observer callbacks feed a channel |
| MCP | One blocking stdio loop thread | One request line in, one response line out |
| Platform callbacks | Channel plus timeout per call | ScreenCaptureKit completion, AX notifications, tap callbacks |
| Platform FFI | Synchronous calls confined to the single `cu-macos::ffi` module | Live AX, window-list and permission probes sit behind injectable seams; `#![deny(unsafe_code)]` at the crate root with one module-level `#[expect]` (RS-7) |
| Swift shell | Main actor plus one UDS actor | UI never blocks on the socket |

The boundary rule: a platform callback never runs engine code on its own thread. It resolves a channel; the engine or the recording pipeline consumes it. Cancellation is a plain atomic flag plus the platform's own stop call.

The live macOS platform layer (`cu-macos::ffi`) binds AX, `CGWindowListCopyWindowInfo`, `AXIsProcessTrusted` and `CGPreflightScreenCaptureAccess` synchronously behind injected seams; it adds no async runtime.

### 3.5 Feature flags

| Flag | Default | Purpose | Release rule |
|---|---|---|---|
| `dev-allow-unsigned` | off | Permit unsigned same-user peers for development tests | Compiled out of release; also requires both `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` and either this feature or a debug build; the release binary carries neither string (`strings`/`nm` count 0; Q4) |
| `debug-tap` | off | Enable the `debug_tap` tool | Release-disabled behind the `debug-tap` Cargo feature with no environment override (RD-19, D-22); availability gate implemented in RT08 (`cu-core::tools::debug_tap::available`; release method list omits `debug_tap`); tap body implemented in RE10 `RT97` |
| `test-platform` | off | Fake platform traits for functional tests | Test builds only |

There are no default features. The release profile forbids `dev-allow-unsigned`; the gate asserts the binary does not contain the override string. Swift has no feature flags beyond `DEBUG` for mock data.

**`debug_tap` / OPEN-3 resolved (RE10, 2026-12-23).** The `debug-tap` Cargo feature is the only gate: no environment variable enables the feature or the tool in a release build (an earlier "unless `ANTON_CU_ENABLE_DEBUG_TAP=1`" sentence is withdrawn under change control). The release method list omits `debug_tap`; debug builds expose it only through the feature. `ANTON_CU_TAP_MOUSE_ONLY=1` does not enable the tool — it only selects the mouse-only event-tap mask when the `debug-tap` feature is already on. Recorded as `RD-19` / `D-22` (`docs/ARCHITECTURE.md` §1.1; `docs/PARITY.md` §Blocking B-5); the tap body is RE10 `RT97`.

The MCP front-end's observation-state tracker is bounded at 128 entries keyed by observation `Surface`, with oldest-revision eviction and session scoping (RD-18; `docs/ARCHITECTURE.md` §1.1).

## 4. Design review and consolidation

Seven source-inventory passes were collapsed into one design. This section records what forced each consolidation and the boundary rules that keep it consolidated.

**Target.** One core crate with the protocol and contracts, one platform crate per OS, one service binary with the verbs `service`, `mcp`, `update` and `session` plus the per-tool CLI subcommands, one presentation shell, one protocol and one engine. The rules below keep that shape from drifting back into per-surface designs.

### 4.1 Evidence to decision

| Evidence | Fact | Forced decision |
|---|---|---|
| Two transports, one handler (`docs/source-inventory.md:199-200`) | XPC and UDS converged on `ServiceHandler` | One UDS plane and one dispatcher (RD-2) |
| 21 tags, two orderings (`docs/source-inventory.md:195-200`; the three 0.7.10 system-state tools extend both) | Only tag order is load-bearing | Freeze tag order in the catalog; catalog order is display metadata |
| Wire keys are snake_case while interfaces are camelCase (`docs/source-inventory.md:674`) | No coding-key strategy recovered | Freeze snake_case on the wire (RD-5A; Q2) |
| Capture bounds 4000 / 63 / 2 MiB / 5 s (`docs/source-inventory.md:292-296`) | Bounds are the contract | Bounds live in `cu-core::observation::bounds`, not in a handler |
| Input is pid-scoped (`docs/source-inventory.md:380`) | No global post, no cursor warp | Input trait exposes only pid-scoped delivery (RD-6) |
| Page lease 60 s; snapshots have no TTL (`docs/source-inventory.md:123,127`) | Two different lifetimes | Model them separately; never collapse to one TTL |
| Consent enforced only in a front-end (`docs/source-inventory.md:724`) | Service accepts a start without consent | Service requires an admin consent assertion (Q8) |
| No oracle and no tests (`docs/source-inventory.md:665`) | Parity cannot be discovered | Author fixtures from committed artifacts; parity rows are reviewed |
| Telemetry default-on, no opt-out (`docs/source-inventory.md:617-628`) | Three independent stacks | Zero telemetry; no opt-out to design (RD-7) |
| Bridge had unauthenticated local control (`docs/source-inventory.md:639`) | Security findings | Exclude the bridge; route seam only (RD-10) |
| Updater had no Sparkle symbols and background state files (`docs/source-inventory.md:526-528`) | Custom background updater | User-initiated download, verify, stage, rollback (RD-9) |
| XPC grants do not transfer across code identity (`docs/source-inventory.md:475`) | TCC binds to the signature | Expect re-prompt; never assume inherited grants |

### 4.2 Boundary rules

1. **No platform type in the core.** If a core signature needs an `AXUIElement`, a `CGImage` or an `NSWindow`, the design is wrong.
2. **One engine, one gate.** Every tool call, including MCP, enters the same dispatcher and the same admission gate.
3. **Wire names are contracts.** Tool names, result keys, error codes, capability keys, recorded filenames and protocol name are verbatim. Changes are additive.
4. **Swift draws, Rust decides.** The shell may format, lay out and cache view state; it may not interpret a snapshot, decide a permission, or write service state.
5. **No second transport.** A new client uses UDS. A new surface uses a tool or an admin op.
6. **No silent fallback.** A missing SkyLight symbol, a missing permission, a failed signature and a stale reference all fail typed; none degrade to a less safe path.
7. **Bounded everything.** Frames, nodes, depth, bytes, time, retries, backoff, queues and recordings have explicit caps.
8. **Every divergence is recorded.** A parity row is `fixed` with an RD and a rationale, never quietly `match`.

### 4.3 Implementation decisions — RE1–RE4 audit remediation (2026-12-18)

These are prose decisions recorded by the RE1–RE4 audit remediation (PR #23); they add no frozen
ID.

- **Peer policy and admin identity (RT51; Q4 fallback (a), hardened).** `cu-macos::codesign` is a
  safe wrapper over the `ffi.rs` bindings (RS-7). Admission checks `getpeereid` against `getuid`
  and reads the 32-byte `LOCAL_PEERTOKEN` (buffer zeroed). The SecCode policy requires **every**
  configured criterion (team, bundle id, designated requirement) to match; identity requests
  `kSecCSRequirementInformation` and validates with `SecStaticCodeCheckValidity` before reading
  signing information. `require_peer_token` is consumed on the absent-token path. The default app
  identity is team `XYXZZT45G4` and bundle `io.github.mbuckaway.anton-cu`. The unsigned override
  requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` **and** (`dev-allow-unsigned` feature or a debug
  build); the release binary carries neither string (`strings`/`nm` count 0). A reject logs
  `rejected peer uid=<n>` or `rejected peer identity` and closes with no reply. A signed-peer
  positive proof remains a golden-host ENTRY limitation; `uds21`/`uds23` use injected `PeerProbe`
  identities plus real unsigned rejection/override tests on the socket.
- **Admin gate and error contract (part of RT53).** The dispatcher checks `peer_tier == Admin` at
  the `type:"admin"` boundary before op routing; an admin refusal carries
  `error_code:"unauthorized"`, an unknown op returns `invalid_request`, `preview.get` reads
  `args.session_id` only, a non-string `args.session_id` is `invalid_request`, and the top-level
  `session_id` must equal the authenticated session. The 11-op handler table and `status.get`
  honest fields landed in RE5 `RT53`; `preview.get` semantics stay RT34.
- **Binding enforcement (RE2 RT23 / RE4 RT36).** `BindingContext` and `deliver_indexed_action` are
  wired into the input handlers. Only calls supplying `snapshot_id`, `index` or `screenshot_id`
  are bound; a `window_id`-only call keeps live-window validation. A refusal returns the
  byte-exact 120-byte `STALE_BINDING_ERROR` and makes no delivery call.
- **Environment-key prefix.** All new target keys use the `ANTON_CU_*` prefix (RD-11): the peer
  policy keys `ANTON_CU_RUNTIME_*`, the unsigned override `ANTON_CU_ALLOW_UNSIGNED_PEERS`, the
  burst TTL `ANTON_CU_BURST_CONTEXT_MS`, and the drag-paths cursor guard
  `ANTON_CU_DRAG_PATHS_CURSOR_ABORT`. `KIMI_CU_*` names remain provenance only.
- **Lock poison recovery — deviation from `CODINGSTANDARDS-RUST.md:278`.** The standard says to
  treat a poisoned lock as a bug and call `expect`; the remediation replaced library
  `.expect("a poisoned lock is a bug")` sites with inline `PoisonError::into_inner` recovery and
  tests at every site. This is an explicit, owner-approved deviation recorded through the
  remediation plan, not standard conformance.
- **Input seam disposition (`in10`/`in16`).** The production `MacSetValueHost::system` Electron
  callbacks (`electron_clear`/`electron_type`) and the `MacDragHost::system` synthetic path are
  wired to the fixture-pinned target contracts under RD-29/D-32 and RD-30/D-33 (RE10 `RT101`), so
  `in10`/`U-31` and `in16`/`U-33` are closed as `fixed`; the unrecovered source bodies remain
  registered divergences. Non-text full-pasteboard preservation/restore remains a frozen
  limitation under RD-38 and D-39; pending clipboard restore is implemented at shutdown through
  the `cu-service` lifecycle hook, which restores the saved snapshot only when the board
  generation is unchanged.

## 5. Concurrency and liveness

### 5.1 Threads and ownership

| Thread | Count | Owns | Wakes on | Stops on |
|---|---|---|---|---|
| Main | 1 | CLI verb dispatch (`service`, `mcp` or `update`) | Start | Process exit |
| Accept and watchdog | 1 | Listen fd, connection acceptance, 15 s health tick | Readiness or timer | Shutdown signal |
| Connection reader | 1 per client | Read buffer, framing state | Socket readability | EOF, protocol close, shutdown |
| Engine worker | 1 | Job queue, admission depth, maintenance | Job submit | Shutdown after drain |
| Timer | 1 | Per-request deadline entries | Earliest deadline | Shutdown |
| Recording tap | 1 | Event tap, AX observers, run loop | System events | Stop or discard |
| Recording pipeline | 1 | Normaliser, filter, redactor, JSONL writer | Event channel | Session end |
| MCP loop | 1 per front-end process | stdin lines, UDS session | stdin readability | EOF |
| Swift UI | 1 main actor | Windows, routes, drawing | User input, status replies | App quit |
| Swift UDS | 1 actor | Socket, correlation, reconnect | Requests and replies | App quit |

There is no thread pool and no work stealing. One admitted tool at a time is a feature, not a limitation: it is what makes desktop input deterministic.

### 5.2 Invariants

- A connection is authenticated once; the session id never changes for the life of the connection.
- A request id is unique among in-flight requests per connection; a duplicate is refused.
- A request completes exactly once; the first completion (reply, deadline, cancel, disconnect) wins.
- The gate depth is incremented before a handler runs and decremented after; maintenance drains only at depth zero.
- The socket is bound by one process; the lock file enforces single-instance.
- No thread holds the gate while waiting on a socket write or a platform callback.
- A recording session lock allows one live session; a second start is refused.

### 5.3 Cancellation and deadlines

- Every admitted request carries a cancellation token and a deadline.
- Cancellation is polled inside AX traversal per node, inside capture stages, and inside input loops; cancel wins over deadline (`docs/source-inventory.md:298`).
- A deadline reply marks the request completed before I/O, so the timer and the handler cannot both reply (`docs/source-inventory.md:116`).
- Cancelling input calls the input-session cancel path; a stale input must not continue after a deadline (`docs/source-inventory.md:106`).
- Disconnect cancels all pending requests on that connection with `disconnected` and closes the input session (`docs/source-inventory.md:54`).
- The MCP front-end supplies a 180 s deadline when the agent omits one; the daemon still rejects a non-positive deadline (Q5).

### 5.4 Backpressure and liveness

- The job queue is bounded (256). A full queue refuses with `invalid_request` and a clear reason; it never grows without limit.
- Pending requests per connection are bounded (32); a 33rd in-flight request is refused.
- Outbound writes are non-blocking with a roughly 2 s stall budget, then the client is dropped (`docs/source-inventory.md:40`).
- Responses over 8 MiB become `response_too_large`, then close if still oversize (`docs/source-inventory.md:41`).
- The watchdog rebinds on an invalid fd or a replaced path with exponential backoff capped at 30 s (`docs/source-inventory.md:51-52`).
- The service is idle without clients; the only periodic work is the watchdog. No poll of network, desktop or filesystem exists.
- Shutdown stops accepting, cancels pending, finalises a live recording as interrupted, removes the socket, releases the lock and exits. Startup marks unfinished recordings as interrupted (`docs/source-inventory.md:589`).

Deadlock avoidance: fixed lock order (connection send lock, then session lock, never the reverse), bounded gate acquisition in about 25 ms slices (`docs/source-inventory.md:94`), platform callbacks through channels with timeouts, and no blocking call while holding the gate.

## 6. Data and serialization contract (frozen)

### 6.1 Framing and transport

| Property | Value |
|---|---|
| Socket | AF_UNIX stream, `~/Library/Application Support/AntonCU/runtime.sock`, 0600 |
| Frame | 4-byte little-endian body length, then UTF-8 JSON; no tag byte |
| Body cap | 8 MiB (8,388,608 bytes); over-cap closes with no error frame |
| Receive | 64 KiB per readiness event, one recv per event |
| Send | Non-blocking; `EAGAIN` retried at 10 ms for about 2 s, then drop |
| Oversize reply | Re-encode as `{ok:false, error_code:"response_too_large"}`; still oversize closes |
| Encoding | JSON object, snake_case keys; absent optionals are omitted, and a null is only echoed where the client sent one (the `id`) |

### 6.2 Handshake

Request fields: `type:"hello"`, `id?`, `protocol:"ANTON-CU-UDS-1"`, `versions:[1]`, `token`, optional `observation_context` (UUID), `recording_task_id` (UUID), `context_menu_owner`, and `client_name` (trimmed; blank/absent becomes `"unknown"`, stored on the session and not echoed).

Reply fields: `id`, `ok:true`, `protocol`, `version:1`, `runtime_version`, `session_id`, `observation_context`, `methods` (20 names by default / 21 with the `debug-tap` feature; release list omits `debug_tap`), `capabilities` (14 keys), optional `context_menu_owner`, optional `service_identity` (lowercase hex SHA-256 of the running executable).

Capability keys, all observed and all frozen (`docs/source-inventory.md:73`): `state_diff`, `attachments`, `moves_real_pointer` (always false), `observation_contexts`, `snapshot_binding`, `foreground_fallback_supported`, `supports_cancellation`, `requires_approval_token`, `supports_audio_recording` (always false), `supports_window_objects`, `supports_app_policy` (always false), `supports_plain_text_paste`, `supports_rich_paste`, `context_menu_handoff`.

### 6.3 Tool messages

| Message | Fields and rules |
|---|---|
| `invoke` | `request_id` non-empty, `session_id` matches, `method` in the 21, no duplicate, `approval_token` when policy requires, `deadline_ms > 0`, `arguments` object; args are re-encoded through the schema |
| `cancel` | `request_id` and `session_id` must match ours; unknown is `request_not_found`; a hit replies `cancelled` |
| `finish_cell` | Live menu owner and no in-flight request; optional `preserve_context_menu`; replies `{id, ok}` |
| Result | `id`, `ok`, `request_id`, `session_id`, `value`, `attachments`; `error` and `error_code` only on failure |
| Attachment | `id`, `screenshot_id`, optional `window_id`, `mime_type`, `byte_length`, `data_base64`, `sha256` (populated on every attachment; RD-12) |

`invoke` also accepts the additive optional `context` object carrying `context.recording_task_id` (a UUID validated through the existing UUID check); no protocol version change.

Approval policy: `requires_approval_token` defaults to true (a deliberate tightening over the source's false; D-25/RD-25); the token is compared in constant time against a distinct 0600 `~/Library/Application Support/AntonCU/runtime.approval` secret (source `approvalTokenPath`), never logged, echoed or fixtured. `list_apps` and `get_app_state` are exempt; all other tools, including `get_window_state`, require the token. Failure is `approval_required` (`docs/source-inventory.md:86`).

**Local CLI client.** `anton-cu` is also a local command-line client built with `clap` 4.6.10. Every MCP tool has a kebab-case subcommand mirroring the frozen tool name (`list-apps`, `get-app-state`, `event-stream-start`, …): 24 subcommands in a release build (20 invoke tools plus the 4 recording tools) and 25 with the `cu-service/debug-tap` feature. The global flags are `--deadline-ms` (default 180000), `--attachment-dir <DIR>` (writes returned image attachments as files and adds `attachment_files` to `--json` output) and `--json` (one compact line instead of the pretty object). `anton-cu session` reads tool subcommand lines from stdin over one persistent UDS connection so snapshot-bound sequences share one snapshot context, and remembers the recording session id across lines. Recording subcommands return `recording consent denied` and forward nothing unless consent is granted by an interactive TTY prompt or the explicit `--consent` flag. Tool and admin dispatch reuses the same `UdsClient`/`ToolClient` paths as the MCP front-end and adds no admin op; `get_app_state` now reports the primary capture dimensions (`- screenshot: W×H px` in the rendered text and `screenshot_width`/`screenshot_height` on the result) when capture succeeds, keeping the D-38 failure path.

**MCP attachment delivery.** MCP `tools/call` results are the MCP `CallToolResult` envelope: `content` is one `text` block holding the compact JSON of the tool payload and `isError` is true when the payload has `ok:false`. When the UDS reply carries attachments they are folded into the payload as `attachments` (including `data_base64`) and omitted when empty; a reply without attachments leaves the payload unchanged.

### 6.4 Admin messages

`type:"admin"`, `admin_version: 1`, `op`, `id`, `session_id`, `args`; reply uses the result envelope.

| Op | Args | Result |
|---|---|---|
| `status.get` | `refresh_agents?` (bool) | Runtime version, status, permissions, desktop access, detected agents, recording state, and update. `update` is currently hard-coded `{"state":"unknown"}` in `admin.rs`; the shell's update state comes from `update.check`, `update.prepare` and the `anton-cu update` helper, not from `status.get`. Without `refresh_agents:true` the cached per-host agent detection report is used; `true` forces fresh detection; a non-bool is `invalid_request`. `permissions` is the object `{state, accessibility, screen_recording, input_monitoring}` (`input_monitoring: "not_required"` advisory; `{"state":"unavailable"}` without a runtime; no `full_disk_access` field). `desktop_access` is `{"state":"available","enabled":<bool>}` when the state file is readable or absent (absent → default enabled true, UI-INVENTORY default) and `{"state":"unknown"}` only when it exists and cannot be read |
| `settings.get` | — | `{ok:true, launch_at_login:<bool>, menu_bar_icon:<string>, recording_limit_s:<u64>}` with effective defaults `true` / `shield` / `1800` when keys or the file are absent; `settings.json` is a version-1 envelope with optional `recording_limit_s`, `launch_at_login` and `menu_bar_icon`. An absent or legacy file returns defaults without writing; a malformed or version-mismatched file is never rewritten and returns `invalid_request`; without a wired state root the op keeps the honest `not_implemented` fallback |
| `settings.set` | Partial settings object (`launch_at_login?` bool, `menu_bar_icon?` one of `a-mark`/`shield`/`grid`; at least one field) | Merges the partial update into `settings.json` under the exclusive lock with an atomic 0600 write, preserving the envelope `version` and any stored `recording_limit_s` (neither `version` nor `recording_limit_s` is writable through this op), and returns the same effective `{ok, launch_at_login, menu_bar_icon, recording_limit_s}` object. Unknown keys, non-object args, an empty patch, an invalid icon or a malformed/version-mismatched existing file return `invalid_request`; the shell never writes `settings.json` directly, routes launch-at-login through `settings.set` only, has no menu-bar icon chooser, and ignores the retained wire `menu_bar_icon` field (the Anton mark is the fixed identity) |
| `permissions.ensure` | `needs_ax`, `needs_screen`, `timeout_ms?` | Current permission values `{ok:true, accessibility:<bool>, screen_recording:<bool>, input_monitoring:"not_required"}`; there is no `needs_fda` argument and no `full_disk_access` field (RD-16). `needs_ax`/`needs_screen` are the waiter conditions: satisfied → immediate reply; otherwise the 0.5 s / 240 s waiter; a timeout returns the current values with `ok:true` (never an error). |
| `permissions.guide` | `kind` | Guide shown with the additive result fields `variant` and `pane` for the host OS, and current values. `variant` is one of `legacy_accessibility` or `system_app_protection_override`; `pane` is a pane token, one of `accessibility`, `system_app_protection_override`, or `privacy_and_security_root` (never a raw URL). Below macOS 27.3 `variant` is `legacy_accessibility` and `pane` is `accessibility` (Privacy & Security → Accessibility). On macOS 27.3 and later `variant` is `system_app_protection_override` and `pane` is `system_app_protection_override`; the guide targets Privacy & Security → System & App Protection Override via `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`, instructing `+` → **Choose App** for the signed Anton-CU app and never instructing, requesting, requiring or relying on **Bypass System Protections** (RD-21, RD-22). `Q15` was re-resolved on macOS 27.4 (`docs/spikes/28-settings-deep-links-macos-27-4.md`): the system preference extension exports the `Privacy_Accessibility` query anchor (verified in the installed binary) and measured reports confirm the modern URL opens the pane titled System & App Protection Override on 27.3+, so `override_pane_verified: true`; `privacy_and_security_root` remains only the fallback when the modern URL fails to open. Screen Recording uses `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture` (the 27.4 copy names the panes **System & App Protection Override** and **Screen & System Audio Recording**). The public trust probe does not report grant scope, so no scope-probe API is invented; scope visibility remains a recorded limitation (RD-40). The result also carries `permissions` with `accessibility`, `screen_recording` and `input_monitoring`. No new admin op is added and `admin_version` stays 1. |
| `desktop_access.set` | `enabled` | Persisted value or typed write error |
| `recording.start` | `consent:true`, `task_only?` | `{ok, session_id, started_at_ms}`; refusal codes `consent_required` / `session_busy` |
| `recording.stop` | `session_id` | Finalised session summary; `invalid_session` when unknown |
| `recording.discard` | `session_id`, `confirm:true` | Directory removed; refused without `confirm:true` |
| `recording.status` | — | `{state: "recording" \| "idle", session_id?, started_at_ms?, end_reason?}` (OPEN-5 minimal reply) |
| `preview.get` | `session_id?` | Latest bounded preview frame for the live session, or unavailable; memory only |
| `mcp.safari.get` | `refresh?` (bool) | Detected agents and, per agent, the `safari-mcp` ownership state (`absent`, `equivalent`, `conflict`) and whether the entry is Anton-CU's. Without `refresh:true` the cached per-host agent detection report is used; `true` forces fresh detection; a non-bool is `invalid_request` |
| `mcp.safari.set` | `enabled`, `agents?` | Journal id plus a per-agent result (`written`, `already_equivalent`, `removed`, `skipped_absent`) or a typed `conflict`/refusal with a diff; never overwrites a user entry (RD-15) |
| `mcp.safari.check` | — | FDA-free Safari automation probe for the Dashboard status line: picks a free loopback port, spawns `/usr/bin/safaridriver -p <port>`, polls `GET /status`, sends `POST /session` with the Safari capability, and returns `state` (`disabled`, `enabled` or `unknown`) plus `label` and `user_initiated:true`; the `Allow remote automation` gate or a startup stderr not-configured/`--enable`/authenticate message is `disabled`, a session id is `enabled`, timeout/other is `unknown`; it never reads Safari's WebDriver plist, never runs `--enable` and uses no private API (§6.4A) |
| `update.check` | — | User-initiated release check; the only request headers are `User-Agent: anton-cu/<current_version>` (no user, machine or usage data). Available → `{"ok":true,"state":"available","version","asset_url","sha256","signature_url"}`; up to date → `{"ok":true,"state":"up-to-date"}`; failure → `{"ok":false,"state":"failed","error_code","error"}` with a documented update error code. The service fetches the GitHub Releases latest tag (`https://api.github.com/repos/mbuckaway/anton-cu/releases/latest`), verifies the minisign signature over `SHA256SUMS` with the embedded `packaging/minisign.pub` before reading the per-asset SHA-256, and persists `update-state.json` with `latestVersion`, `checkedAt` (monotonic `Clock` seconds from the process's monotonic clock origin, not Unix epoch time) and `sourceID` (`github-releases` or `fixture`). `ANTON_CU_NO_UPDATE_CHECK` returns `up-to-date` without network; `ANTON_CU_UPDATE_MANIFEST` points the source/fetcher at a fixture release tree |
| `update.prepare` | `version`, `asset_url`, `sha256`, `signature_url` (all non-empty strings; missing/empty/non-string → `invalid_request`) | Re-verifies the minisign signature over `SHA256SUMS`, compares the argued `sha256` with the signed digest, fetches the DMG (only from the GitHub Releases download prefix), verifies its SHA-256, stages it under `$TMPDIR/anton-cu-upgrade-<UUID>` (mode 0700), extracts and verifies the app bundle (codesign, bundle id `io.github.mbuckaway.anton-cu`, expected version), and writes the `update-recovery.json` journal (`beforeSwap`) with mode 0600, with `ownerPID` set to the preparing process id and `ownerStartedAt` from the monotonic clock. `update.prepare` is not fenced: the recording/maintenance fence is validated at apply. Success → `{"ok":true,"state":"available","staged":true}` (the additive `staged` field); any signature/checksum failure aborts typed before any state or staging write; other failures return the documented update error code (a failed prepare removes its staging directory) |

Admin ops are refused for tool-tier peers (RD-4A): the dispatcher checks `peer_tier == Admin` at the `type:"admin"` boundary before op routing, and an admin refusal carries `error_code:"unauthorized"`. Unknown ops are `invalid_request`; `preview.get` reads `args.session_id` only, a non-string `args.session_id` is `invalid_request`, and the top-level `session_id` must equal the authenticated session. Adding an op is additive and does not change `admin_version` unless the envelope changes. The 11-op handler table landed in RE5 `RT53`: `status.get` reports runtime version, watchdog status and permissions from the existing platform seams; recording is served by the RE8 coordinator (§6.4), while the update field remains the hard-coded `{"state":"unknown"}` token in `admin.rs` (update state is tracked through `update.check`, `update.prepare` and the helper, not `status.get`); `preview.get` semantics stay RT34. Agent detection is cached per host home, so repeated `status.get` and `mcp.safari.get` calls do not respawn `claude mcp get` / `kimi --version`; `mcp.safari.set` refreshes detection and invalidates the cache after applying (and mutation invalidates it), while `mcp.safari.check` does not touch agent detection. `refresh_agents` and `refresh` are additive optional args: `admin_version` stays 1, and a non-bool value is `invalid_request`.

**Three-press update UI contract.** The shell has one multi-state update control (`settings-updates.settings-check-updates`, test id `settings-check-updates`) with three presses and no separate apply/download control. Press 1 sends `update.check` (state `checking`); an `available` reply caches `{version, asset_url, sha256, signature_url}` and moves the button to its `Download update` label; `up-to-date` clears any pending update; a failed reply renders `failed` with `error.unexpected` and keeps no pending update. Press 2 sends `update.prepare` with the cached payload (state `verifying`); `update.prepare` is not fenced (the activity fence is checked at apply); a reply of `{"ok":true,"state":"available","staged":true}` sets the shell's staged flag and moves the label to `Apply update`; a failure renders `failed`, retains the cached payload, and the next press retries `update.prepare` without re-running `update.check`. Press 3 spawns the short-lived `anton-cu update` helper (`Contents/MacOS/anton-cu update`, 120 s timeout) and renders `applying`; the helper prints one JSON line (`{"ok":true}` or `{"ok":false,"error_code":"..."}`). On `ok` the shell refreshes `status.get` (whose `update` field is currently hard-coded `{"state":"unknown"}`; the shell's update presentation comes from the check/prepare/helper results), clears the pending/staged update and renders `up-to-date`. The blocked helper codes `update_blocked_recording` and `update_blocked_operation` render the existing `state.update.blocked-recording` / `state.update.blocked-operation` copy on the `update-state` badge while keeping the staged payload and the enabled `Apply update` label; other helper failures render `failed` with `error.unexpected`. No check, prepare or apply runs on a timer or in the background.

**Documented update error codes.** Every update failure is typed with a stable `error_code`: `update_signature_mismatch` (minisign signature did not verify over `SHA256SUMS`), `update_checksum_mismatch` (argued or per-asset SHA-256 differs), `update_download_failed` (fetch/URL/JSON failure), `update_staging_failed` (staging, extraction or journal write failure), `update_apply_failed` (apply state machine failure after rollback, or invalid/mismatched inherited maintenance descriptor), `update_schema_unreadable` (stored `update-state.json` or `update-recovery.json` cannot be decoded; downgrade refusal), `update_blocked_recording` (live recording lease), `update_blocked_operation` (another maintenance lease), and `update_not_prepared` (no recovery journal). The helper writes `auto-upgrade-status.json` as `{"succeeded":{"_0":"<version>"}}` or `{"failed":{"_0":"<error_code>"}}` and never retries unattended. A successful healthy-session cleanup removes the backup, the recovery journal and the staging directory; a failed prepare removes its staging directory, and a rollback leaves the backup and journal in place for recovery.

**Recording/update activity lease (RT129).** The leasing primitives live in `cu-core::update::fence`: `<state_dir>/upgrade-activity/` (mode 0700) holds one `activity.lease` (mode 0600) carrying `{pid, startedAt, uid, kind}` shared by both the recording and maintenance kinds (D-31/RD-28). A live recording acquires the recording-kind lease on `recording.start` and releases it on stop, discard, limit expiry, shutdown or source failure; a recording start while a maintenance-kind lease is live fails with `session_busy`. `update.prepare` is not fenced; the fence is validated when the helper applies. The `anton-cu update` helper validates an inherited maintenance descriptor when `ANTON_CU_RECORDING_MAINTENANCE_FD` is set (the fd must resolve to the same device/inode as `activity.lease` and be owned by the current uid; any invalid value or mismatch is `update_apply_failed`), otherwise it requires and acquires the maintenance-kind lease, refusing `update_blocked_recording` or `update_blocked_operation`. Each lease is published atomically: the owner record is written to a private temp file, locked with an exclusive advisory lock, and hard-linked to the lease name (failing if a lease already exists); the lock stays held for the lease lifetime and the kernel releases it on process exit. A stale lease whose owner process is gone is reclaimed only while the reclaimer holds the exclusive lock on the stale lease inode and after re-verifying that the path still names that inode, so two concurrent acquirers cannot both win. `LeasePlatform::process_alive` compares the process start time recorded in `startedAt` (Unix-epoch seconds from `process_started_at`, with pid-only fallback when the platform cannot read it) so a recycled pid is not mistaken for the original live owner. `cu-macos::lease` performs the `fstat`/`stat` identity check, the `flock` advisory lock and the `proc_pidinfo` process start time lookup through the single FFI module.

### 6.4A Agent MCP configuration writer (RD-15; Q12)

The Dashboard `Use Safari MCP` toggle is off by default and is the only writer of third-party agent
config; the per-agent connect switches on routes 01 and 05 stay copy-only. Turning it on does one
thing: it writes one `safari-mcp` stdio entry — `command = /usr/bin/safaridriver`,
`args = ["--mcp"]` — into the user-scope config of each detected agent. It does **not** enable Safari
automation: there is no Safari write (RD-16); when automation is not enabled the toggle's `mcp.safari.set`
call is followed by the Safari setup dialog, which is guidance only. Other agents stay copy-only.

**Detection is ported, not invented.** The source already discovered local agents and reported them in
the panel; Claude Code, Codex and Gemini are the three it detected (`R-83`;
`docs/source-inventory.md:492,496`). This port keeps those three signals as they are and adds **Kimi Code**
as a fourth, using Kimi's own data directory and `kimi` binary. What is genuinely new is the *writer*:
the source detected agents but wrote no config, so the adapters, the ownership classification and the
journal below are the design addition (RD-15). Keep the two halves separate when reading this section —
adding an agent means adding a detection signal and an adapter row; it does not mean re-deriving how
detection works.

| Agent | Detection | Adapter | User-scope location | Entry | Disable |
|---|---|---|---|---|---|
| Claude Code | `claude mcp get safari-mcp` | its CLI | user scope, via the `claude` binary | `claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp` | `get`, compare `command`/`args`, then `claude mcp remove --scope user safari-mcp` |
| Codex | `~/.codex/config.toml` or the `codex` binary | `toml_edit` | `~/.codex/config.toml` | `[mcp_servers.safari-mcp]` with `command` and `args` | `enabled = false` (soft off), then remove the table only if it is ours |
| Gemini | `~/.gemini/settings.json` | comment-preserving JSONC | `~/.gemini/settings.json` | `mcpServers["safari-mcp"] = { command, args }` — no `type` field at all | remove the entry only if it is ours |
| Kimi Code | `$KIMI_CODE_HOME` when the service's environment sets it, else `~/.kimi-code`: `bin/kimi` present or `kimi` on `PATH`, confirmed with `kimi --version` | plain JSON merge (Kimi has no `mcp` subcommand; `/mcp-config` is TUI-only) | `$KIMI_CODE_HOME/mcp.json` or `~/.kimi-code/mcp.json` — user scope only, never project-level `.kimi-code/mcp.json` or `.mcp.json` | `mcpServers["safari-mcp"] = { command, args }` — no `type`, no `transport` (stdio is inferred from `command`); every sibling server and top-level key preserved; Kimi reads it at session start | remove the entry only if it is ours; no soft-off (`enabled: false` stays Codex-only) |
| Any other agent | host presence only | none | — | — | copy-only; never written |

`/Applications/Kimi.app` is not Kimi Code: it is the desktop chat product, bundle
`com.moonshot.kimichat`, and it does not read `~/.kimi-code/mcp.json`. The unscoped npm package
`kimi-code` is third-party, and `KimiCU.app` is an MCP server, not a CLI — none of the three is a
detection signal. Kimi's user file is plain JSON, so comments, trailing commas or a BOM make the whole
file unreadable for Kimi itself: the adapter fails closed and never reformats it.

**Ownership.** Before any write the adapter classifies the existing entry:

- `absent` — no `safari-mcp` entry; write it and record ownership in the journal.
- `equivalent` — same `command` and `args`; no write, adopt ownership so a later disable can remove it.
- `conflict` — any other entry; show the user a diff and refuse. A user's entry is never overwritten,
  renamed or merged.

**Write contract.** Each write goes to a temporary file in the same directory, then an atomic rename;
the adapter reads back and compares, and rolls back from the backup on any mismatch. The journal at
`~/Library/Application Support/AntonCU/agent-setup.json` records agent, scope, path, the exact
bytes/hash Anton-CU wrote, timestamp and outcome; disable removes only an entry that still matches what
Anton-CU wrote. A pre-existing user entry is never removed.

**Security.** The journal holds paths, hashes and ownership state only — no tokens, secrets, clipboard
or prompt text — and is written 0600 under the user's Application Support directory. All work is local:
no network, no subprocess beyond the detected agent CLI, and the service never logs config contents.

**Failure states.** Agent absent → skipped, no file created. Conflict → diff shown and refused; the
other agents still proceed. CLI missing (Claude Code installed but `claude` not on `PATH`) → report and
leave that agent copy-only. Untrusted Gemini folder (`~/.gemini` or the settings file is a symlink, not
owned by the user, or group/world-writable) → refuse the write and report; no partial write. Untrusted
Kimi folder or an unparsable `mcp.json` (symlink, not owned by the user, group/world-writable, comments,
trailing commas, a BOM) → refuse and report; Kimi would fail to read the file too, so Anton-CU does not
"fix" it. Safari automation setup is independent of the agent config: a disabled automation state opens
the setup dialog and never blocks the agent entries.

**Q12 amendment.** The per-agent connect switches remain copy-only; this toggle is the only agent
config writer. Anton-CU never wraps, spawns, proxies or bundles Apple's Safari MCP server and never
runs `safaridriver --enable`. It does **not** enable Safari automation (RD-16). Safari automation is
enabled manually by the user with no TCC or Full Disk Access grant: Safari ▸ Settings ▸ Advanced ▸
**Show features for web developers**, then Safari ▸ Settings ▸ Developer ▸ **Allow remote automation
and external agents** (older builds label it "Allow remote automation"), then quit Safari fully (⌘Q)
and reopen it. Optional fallback: the user pastes `/usr/bin/safaridriver --enable` into Terminal and
enters their administrator password; Anton-CU provides the literal command for Copy command only — it
never opens Terminal, never runs `--enable`, never uses `sudo`, and never asks for or stores
credentials. When automation is not enabled after the toggle calls `mcp.safari.set`, the shell opens
the `safari-setup-dialog` ("Enable Safari automation"): 3-step `safari-automation-steps`,
`open-safari-settings` (opens Safari), `safari-driver-optional`, `copy-safaridriver-enable` (copies
the literal `/usr/bin/safaridriver --enable`), `close-safari-setup`, and `safari-setup-done`
("I've enabled it", which opens the Restart-Safari dialog). The Browser bridge Safari card carries
`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable` and a 5th optional step.

**Detecting Safari automation (`mcp.safari.check`; R-120).** There is no read-only API that reports
whether Safari's **Allow remote automation** is on: `safaridriver --diagnose` only raises log verbosity,
`--enable` mutates the setting and asks for a password, the private `WebDriver.framework` exposes no
public state accessor, and Safari's container preferences are TCC-gated. The Dashboard therefore shows
a status it can prove, not a guess. Anton-CU never reads or writes
`~/Library/WebDriver/com.apple.Safari.plist`; the probe is Full-Disk-Access-free and needs no TCC
permission.

*The user enables it, not Anton-CU.* There is no service Safari write: `mcp.safari.enable` is removed
(the frozen admin set is 16 ops) and the probe never runs `--enable`. The Safari Developer-features
setting is the manual path above; the optional Terminal fallback is copy-only and user-run. Anton-CU
never opens Terminal, never uses `sudo`, and never asks for or stores credentials.

*Restart Safari.* A running Safari keeps the previous automation state and a probe would only time
out, so the panel shows a dialog after setup: "Restart Safari to finish enabling Safari automation",
with Later, Check Again and Open Safari. Anton-CU does not quit Safari for the user —
`NSRunningApplication.terminate()` is an Apple Event and would need the Automation grant, and a
signal would lose private windows and in-flight downloads. Check Again re-evaluates only
`NSRunningApplication.launchDate`; it does not probe. The restarted Safari is then verified only by
the user-initiated `Check status`.

*Authoritative probe — user-initiated only.* `mcp.safari.check` runs the probe service-side:

1. pick a free loopback port (one short-lived `TcpListener` bind to `127.0.0.1:0`, dropped before
   spawn, never accepting) and spawn `/usr/bin/safaridriver -p <port>` (no `--enable`, no `--diagnose`);
2. poll `GET /status` for up to about 3 s until the driver answers;
3. `POST /session` with `{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}`;
4. classify: 2xx with a session id → `Enabled`; non-2xx with `value.error == "session not created"` and
   a `value.message` matching `/Allow remote automation/i`, or a driver startup stderr message that
   says the driver is not configured, asks for `--enable`, or fails authentication → `Disabled`; a
   timeout (a running Safari can accept the request and then time out after ~30 s, `requesting new
   automation session` → `The session timed out while connecting to a Safari instance`), spawn failure
   or any other answer → `Unknown` — never `Disabled`;
5. clean up: `DELETE /session/{id}` on the enabled path, then terminate the driver process.

`GET /status` alone is not a detector: it answers `ready` even when automation is off, which is why the
`POST /session` handshake is the discriminator. The probe never reads Safari's WebDriver plist.

*Side effects and cleanup.* The disabled path is side-effect free. The enabled path opens a Safari
automation window and may launch Safari if it is not running, so the probe never runs on a timer: the
`Check status` button is the only trigger and the UI says "Checking opens a brief Safari automation
window when it is enabled." The probe holds the machine's single WebDriver session slot, so a live user
Selenium session makes it report `Unknown` rather than queue; the driver process is always terminated
(a `defer`/drop guard), and the probe connects only to that child's ephemeral loopback port — the only
bind is the dropped free-port picker (RD-7).

*UI states.* `Not verified` (default: no check has run), `Checking…` (probe in flight, button disabled),
`Disabled`, `Enabled`, `Unknown`. The Dashboard line is `Safari automation: <badge>` beside the
`Check status` button, and it is kept **separate** from the `Use Safari MCP` toggle: an off toggle means
"no agent config is written", not "automation is disabled". The setup dialog and Browser bridge Safari
card copy carry the manual-enable steps and the copy-only `/usr/bin/safaridriver --enable` command.

*Security.* No `safaridriver --enable`, no read or write of Safari's WebDriver plist or container
preferences, no private API and no elevation. The probe is local, short-lived and sends nothing
anywhere.

### 6.5 Observation and recording shapes

- Binding: `snapshot_id` plus `index` plus `screenshot_id`, optional `window_id`; all four are strings or integers as observed, never coerced across types. Only calls supplying `snapshot_id`, `index` or `screenshot_id` are bound; a `window_id`-only call keeps live-window validation; a refusal returns the byte-exact 120-byte `STALE_BINDING_ERROR` before any delivery call.
- Snapshot: UUID `snapshot_id`, pid, app, node count, truncation flag and reasons, nodes, windows, primary window id.
- Screenshot dimensions: a successful primary `get_app_state` capture populates the rendered screenshot line as `- screenshot: W×H px` and the pixel legend (and `screenshot_width`/`screenshot_height` on the result); an absent or failed capture keeps `- screenshot: none — no image attached` and the D-38 typed-failure path.
- Page lease: pid, page id, filter, bundle, app selector, start time; valid while `0 <= now - start < 60 s`.
- Burst context: pid, window, observation context, anchor, frame; TTL default 2000 ms, override with `ANTON_CU_BURST_CONTEXT_MS`.
- Recording event: one JSON object per line, `schemaVersion: 2`, string timestamp, 25-field normalised record; `events.jsonl`, `session.json`, `actions.jsonl` — the port-defined action-journal filename (D-18) with caps on queued items, bytes and pending actions.
- Session record: id, start and end, end reason, paths, suppressed counts, `task_only`, `consent_source` (OPEN-5).
- Recording limit: `recording_limit_s` settings key, default 1800 s enforced on the monotonic clock; expiry finalises the session with an end reason (Q9, OPEN-4).
- Secure input: the Rust field is `secure_input`; the persisted `events.jsonl` JSON key is `secureInput` (source camelCase, nested under `keyboard` in the persisted row); payload text is redacted before write, the flag and structure remain (Q10). While the secure-input probe reports a live owner (`kCGSSessionSecureInputPID`), the recording pipeline stamps `secure_input = Some(true)` on events regardless of the event target pid, and persisted keyboard rows carry no `text`/`keyEquivalent` (the secure-input fixture rule). Tap events are enriched with resolved app/window/focused-target context before filtering, so `RecordFilter` suppresses system-excluded applications and private-browsing windows in the production capture path.
- Preview frames: the latest bounded screenshot per live session is held in memory only and served by `preview.get`; it is cleared when the session ends. The recording coordinator's preview producer marks the session live at start, captures one display-mode frame immediately and at 1 Hz while live through the platform `Capture` seam, and stores only JPEG frames up to `PREVIEW_MAX_FRAME_BYTES` (6,290,688 bytes, so the base64 reply envelope stays under the 8 MiB `MAX_BODY` cap); a capture error or an over-cap or non-JPEG frame keeps the prior frame, and `preview.get` never captures. Every termination path clears the preview session: stop, discard, limit expiry, shutdown finalise and startup recovery. Live-proof disposition (two halves): the capture half is the production ScreenCaptureKit path proven live by `scripts/capture-conformance.sh` in the lane; the coordinator-to-store-to-`preview.get` half is proven by the functional test `rec19_preview_frame_producer` with `rt34_preview_frame_store` (RT150).
- Settings: `settings.json` with a version field (`version: 1`) and optional `recording_limit_s` (default 1800), `launch_at_login` (default true) and `menu_bar_icon` (default `shield`, allow-list `a-mark`/`shield`/`grid`); the shell ignores `menu_bar_icon` (no menu-bar icon chooser; the Anton mark is the fixed identity) while the wire field is retained; desktop access: `desktop-access.json` with `{version, enabled, updated_at}`.
- Update state: `update-state.json` (`{latestVersion, checkedAt, sourceID?}`), `auto-upgrade-status.json` (`{"succeeded":{"_0":"<version>"}}` or `{"failed":{"_0":"<error_code>"}}`) and `update-recovery.json` (`{ownerPID, ownerStartedAt, backup, destination, previousApp?, original?, candidate, phase}` with `phase` `beforeSwap`/`newServicePending`/`rollbackPending`/`committed` and `Identity` keys `device`, `inode`, `birthSeconds`, `open-runtime-directory`; the first three identity values are unobserved types carried as opaque JSON values) are 0600 atomically written files in the 0700 state directory. `checkedAt` and `ownerStartedAt` are the monotonic `Clock` reading in seconds from the process's monotonic clock origin (not Unix epoch time); `ownerPID` is the id of the process that prepared (wrote) the recovery journal. Staging passes the delete-on-success/cleanup contract of §6.4: a failed prepare removes its staging directory and a successful apply removes it after the healthy-session cleanup. `upgrade-activity/activity.lease` holds the single kind-tagged activity lease (see §6.4).

### 6.6 Versioning and compatibility

- Protocol name changes only on a breaking change; `version` stays 1 while fields are additive.
- Unknown keys are ignored on read and never invented on write.
- Unknown capability keys are ignored; clients must gate on the keys they know.
- New tools are not added to the 21 without a protocol decision; a new capability is an admin op or a new protocol version.
- Stored JSON has a version field. A reader that cannot understand a newer version refuses and reports, rather than guessing.
- Settings and desktop-access writes are conditional on the loaded version and use an exclusive lock plus temp-and-rename; a version mismatch aborts the write.
- There are no server callbacks or subscriptions. Every result is a reply to a request; the shell calls `status.get` only while the panel is visible.
- Tool names, result keys, error codes and recorded filenames are never localised (RD-5A). English ships as the only language in this project; the shell ships the `en` string catalog. Adding a language later is a catalog/resource-only change, and the Settings language picker appears when more than one localization is available.

### 6.7 Serialization pitfalls to test

- The `id` field is echoed exactly as received, including JSON null, not re-typed.
- The token comparison is constant-time and length-safe (Q3).
- `screenshot_id` fallback is the literal `"screenshot"` when absent; per-window attachment ids use `"screenshot:<window_id>"` and dedupe against the top-level id (`docs/source-inventory.md:364-365`).
- `sha256` is computed over the decoded image bytes, not the base64 text.
- Non-finite floats are rejected when encoding frames and paths; JSON has no NaN.
- A frame length that is short, huge or non-monotonic closes the connection without a reply.

### 6.8 UI presentation contract

The shell is presentation-only (RD-1, RD-3) and renders from the UI build contract, not from ad-hoc
code constants. The ten documents and their concern:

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

RE11 keeps the cross-doc references current and verifies them by review (no automated docs gate; the docs gate was removed 2026-12-21).

## 7. Error taxonomy and retry

### 7.1 Classes

| Class | Codes or shape | Source | Retry policy |
|---|---|---|---|
| Transport | Silent close, `response_too_large` | `docs/source-inventory.md:74-75` | Reconnect; no automatic resend of an in-flight tool call |
| Authentication | `unauthorized` (handshake or admin-tier refusal) | Same | Fix token or signature; never retry blindly |
| Protocol | `invalid_request` (including unknown admin op and non-string `args.session_id`), `duplicate_request`, `request_not_found` | Same | New request id; correct the field |
| Policy | `approval_required`, `desktop_access_denied` | Same; `docs/source-inventory.md:482` | Obtain approval or enable desktop access, then retry |
| Deadline and cancel | `deadline_exceeded`, `cancelled` | Same | Re-observe before retrying input |
| Menu ownership | `invalid_menu_owner` | Same | Acquire or refresh an owner |
| Tool | `stale_window`, stale or foreign binding (`STALE_BINDING_ERROR`, 120 B), `native_sheet_guard`, `ax_window_move`, `unverifiable` | `docs/source-inventory.md:390` | Re-list or re-observe; `unverifiable` requires a screenshot check |
| Permission | Recovery record `{permission, entrypoint, retry_after}` | `docs/source-inventory.md:392` | Guide the user, then retry after the stated delay |
| Platform | AX error, capture error, missing SkyLight symbol | `docs/source-inventory.md:305,352,381` | No fallback; report typed failure |
| Recording | `session_busy`, `invalid_session`, `consent_required`, `write_failure`, `limit_expired`, `journal_cap`, `traversal` | `docs/DESIGN.md` §6.4; `docs/runbooks/protocol-compatibility.md:266-269` | Stop the live session, supply consent or fix storage/path |
| Update | `update_signature_mismatch`, `update_checksum_mismatch`, `update_download_failed`, `update_staging_failed`, `update_apply_failed`, `update_schema_unreadable`, `update_blocked_recording`, `update_blocked_operation`, `update_not_prepared` | RD-9 | Abort; roll back; no unattended retry; blocked recordings/operations leave the prepared update staged and report the blocked copy |

### 7.2 Typed outcomes

- `ok` — the call executed without a typed failure.
- `verified` — a postcondition was positively observed; nil is not false.
- `effect` — `content_mismatch`, `foreground_targeted`, `background_targeted`, `unverifiable`.
- `verification_required` — `"screenshot"` when the caller must confirm visually.
- `error_code` — stable machine discriminator on typed failures.
- `user_intervened` — set when the user's own input invalidated the action.

The port does not retry a tool on the caller's behalf. An agent retries only after re-observation, with a fresh request id. Internal retries exist only where they are invisible and bounded: send `EAGAIN`, socket rebind, permission polling, and editor readback within its 2 s window.

### 7.3 Precedence

1. Authentication and protocol checks run before anything else.
2. Admission checks (desktop access, approval, deadline) run before a handler.
3. Binding and stale-reference checks run before input.
4. Cancellation wins over deadline; deadline wins over a late handler result.
5. The completion latch makes the first terminal outcome final. A late handler result is dropped, not sent.

## 8. Testing design

### 8.1 Tiers

| Tier | Technique | What it proves | In the gate |
|---|---|---|---|
| Unit | `cargo test` in `cu-core` with fake traits | Framing, codecs, alias map, gate order, lease math, bounds, filter decisions, error mapping | Yes |
| Property | Generated frames, lengths, JSON shapes, path arrays | Malformed input closes or fails typed; no panic, no unbounded allocation | Yes |
| Functional | Real UDS server, fake platform, loopback client | Handshake, invoke, cancel, deadline, duplicate, oversize, attachments, admin refusal, watchdog with a fake clock | Yes |
| Integration | Golden macOS host, real platform; default gate uses the platform seam, `test-platform` fake and committed fixtures | AX capture, screenshots, masks, input delivery, TCC paths, signed and unsigned peers, socket and token modes | Default `macos-15` gate proves the seam, fake and fixture paths; the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, and real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`), not a GitHub CI job (RD-20) |
| Scaling | Large fixtures | 4000-node tree, depth 63 boundary, 2 MiB text, 8 MiB frame, 500-path drag, 64 connections | Yes |
| Shadow | Side-by-side scenario scripts against the original on an isolated host | Behavioural parity of observation and refusal paths | Manual, per release |
| UI | Swift snapshot tests plus accessibility identifiers | Nine routes, HUD, preview, onboarding; frozen test ids | Yes, on the macOS runner |
| Security | Static scan, `cargo deny`, mode assertions | No TCP, no telemetry dependency, 0600 files, unsigned rejection, dev override absent | Yes |
| Release | Update round trip | Checksum and signature verify, apply and rollback | Yes, per release |

### 8.2 Coverage, TDD and parity

- TDD for `cu-core` and `cu-service`: red, green, refactor, validate. A handler lands with its success case and at least one refusal case.
- Coverage floor is 90 line and 90 branch for `cu-core`, `cu-service` and `cu-macos`, with a non-zero test count and only `crates/cu-service/src/main.rs` excluded. The Swift shell is exempt from the Rust floor but must pass the route snapshot suite; the ~3,000-line Swift budget is a design goal tracked in review (not a gate).
- Parity rows use the fixed schema `area | module | contract | source_oracle | target_impl | target_tests | tier | status | rationale`; `source_oracle` is `<binary>:<symbol>@<address>` plus the committed artifact line.
- There is no oracle. Fixtures are authored from the committed UDS protocol, tool-schema and dispatch artifacts listed under "Evidence provenance" in `docs/source-inventory.md`, and from the inventory itself; a self-asserting round-trip test is not acceptable evidence.
- Status vocabulary: `match`, `fixed`, `mismatch`, `unverified`. `fixed` requires an RD and a rationale; `mismatch` and `unverified` block the seam.
- A parity row is never `unverified` without naming the fixture and the gate test that will prove it.

### 8.3 Fixtures and the golden host

- One golden host: macOS 27.3 (build 26C60), arm64, adopted as the plan's golden host with the recorded accepted deviations from the macOS 14 recipe — macOS 27.3 (26C60) instead of macOS 14, network on, and the daily-use user (`docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md:99-103`). Fixed display scaling and synthetic-app provisioning were not accepted; they remain host-preparation/RT06 items (`docs/spikes/15-golden-host.md:5-8,49-57`). macOS 14 remains the deployment floor (RD-20). Host OS drift (recorded 2026-12-18, confirmed 2026-12-20): the same adopted golden host now runs **macOS 27.4 (26D5036g)** arm64; the drift is recorded, RID/RD-20's host identity is unchanged, and the fixtures that name 27.3 (26C60) remain the historical capture record.
- The default `macos-15` gate proves AX conformance through the `cu-core` platform seam, the `test-platform` fake and committed fixtures. The golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance remains ENTRY for the `tcc-integration` lane (planned self-hosted lane target `anton-tcc-arm64`), not a GitHub CI job (RD-20).
- Signed-bundle grants follow the LaunchServices-launched signed bundle identity, not a shell child attributed to its responsible parent. The golden-host harness is the signed bundle `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app` with hardened runtime; the G2 identity is `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only; no key material or secrets recorded) (RD-20).
- AX and screenshot goldens are host-specific; they pin structure and bounds, not exact pixels where the OS version changes rendering.
- TCC grants are never inherited from another signature; the integration suite starts by asserting the current grant state.
- Fixture limitations stay recorded, not guessed: `ax18`/`U-25` leaves `mode_image_leaves_prior_snapshot_or_index_usable` as `null` (`handler_observed: false`), and the live `feature_disabled` runtime probes for `mode=image`/`mode=ax` and the system-state tools record static evidence plus unresolved fields (`docs/spikes/17-observation-plane.md`).
- Recording tests use synthetic events and a synthetic app; no user data enters a fixture.
- Fixture manifests record a SHA-256 per file; an offline verify re-checks them.
- Visual-conformance capture is own-code and needs no TCC grant: `scripts/capture-app.sh` launches the built app with a verification hook (`ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark`, `ANTON_CU_CAPTURE_WINDOW=<png path>`) and the app writes a PNG of its own window through `WindowCapture` (in-process layer render primary for layer-backed views, `cacheDisplay` fallback; no `/usr/sbin/screencapture` or subprocess). `scripts/visual-conformance.sh` runs the capture then `scripts/compare-ui-captures.swift` (png/jpg, retina normalization, route 03 card/guide, route 07 top-left crop review-only, `--self-test`). The latest live comparison was 14 PASS (deltas 11.1–19.9) and 6 REVIEW (03 card/guide: host permission state differs; 07 primary: state differs in the mockup), overall PASS. The guide capture uses the presenter-only `showPermissionGuideForVerification` path, which presents the guide without probing or opening a System Settings pane.

## 9. Migration and coexistence

### 9.1 No state migration

- The port creates its own state root and token. Nothing is read from the original application's directories, and no original recording is imported.
- A user can run both applications, but only one should drive the desktop at a time. The port never disables, stops or edits the other app.
- TCC grants re-prompt because the code identity differs (`docs/source-inventory.md:475`).
- Settings and desktop-access files are new; their schemas are versioned from day one (Q6).

### 9.2 Cutover gate

A seam does not flip until:

1. Every parity row it owns reads `match` or `fixed`; no `mismatch` or `unverified`.
2. The gate tests pass on the golden host, including refusals and cancellation.
3. The shell route that exposes it has a snapshot test with frozen identifiers.
4. The rollback rehearsal passes: previous bundle, previous agent, state intact.
5. The security gate confirms no TCP or loopback listener, no telemetry dependency, 0600 socket and token, and unsigned peers rejected.

### 9.3 Rollback

- Keep the previous `.app` (`<name>.update-backup`) and the `update-recovery.json` journal until the new version has served one successful session (Q13). The helper writes `auto-upgrade-status.json` as `succeeded`/`failed` and removes the backup and journal only after the healthy-session check.
- Rollback restores the bundle, re-registers the agent, restarts the service and leaves the stored settings, recordings and schema untouched (the recovery journal records `rollbackPending` and `auto-upgrade-status.json` records the failed code). The helper refuses an unreadable stored update-state/journal schema with `update_schema_unreadable` before any platform call.
- The state schema is forward-only within a minor version. A downgrade that cannot read the stored version refuses with `update_schema_unreadable` and tells the user; it never rewrites or discards data.
- A live recording blocks update apply through the recording-kind `upgrade-activity/activity.lease` (the helper returns `update_blocked_recording`); another maintenance-kind lease blocks with `update_blocked_operation`. If a rollback happens mid-session, the session is marked interrupted, not complete.

## 10. Rejected alternatives

| Rejected | Why |
|---|---|
| **Full-Rust AppKit shell** (`objc2`/AppKit for the menu bar, panel, HUD) | It duplicates the platform UI bindings the OS already ships, enlarges the unsafe FFI surface, slows UI iteration and makes the shell harder to replace. SwiftUI is the shortest correct path for the `NSStatusItem` + `NSPanel` host, the onboarding card and the HUD; RD-3 keeps it thin and line-capped. |
| **NSXPC / XPC trusted channel** | A second transport means a second peer model, Mach service registration, two lifecycle models and two test surfaces, while both paths already converged on one handler. One UDS plane with signature-checked peers is smaller and equally strict (RD-2). |
| TCP or loopback HTTP control API | Broadens exposure, needs an HTTP auth and origin model, and contradicts RD-7. There is no cross-process need that AF_UNIX does not meet. |
| Engine linked into the Swift app | Agents need a long-lived service without the app window open, and permissions should survive UI restarts. A daemon also gives one admission gate. |
| MCP server embedded in the daemon | stdio lifetime belongs to the agent host; a wedged or exited agent must not affect other clients. A separate invocation is a UDS client (RD-4). |
| Porting the browser bridge | Out of scope, and the source bridge had unauthenticated local control and broad extension permissions (`docs/source-inventory.md:639`). Only the UI seam is kept (RD-10). |
| Telemetry with an opt-out | The prohibition is absolute (RD-7); an opt-out still creates the channel, the identity and the failure mode. |
| Sparkle or any background updater | RD-9 requires user-initiated updates and forbids polls; a background updater is also a persistent network and privilege surface. |
| launchd socket activation | Ties bind semantics to launchd, splits socket ownership from the code that watches and rebinds it, and has no analogue on Windows or Linux (RD-2A). |
| Sharing the original state directory or token | Breaks identity isolation, risks cross-app control and makes TCC and rollback ambiguous (RD-11). |
| Webview or code-generated UI from the mockups | Not a native menu-bar app, adds a runtime and a browser engine, and weakens the local-only posture. The mockups are design references, not shipped code. |
| SQLite for settings and sessions | No query volume justifies it; JSON plus an exclusive lock and atomic rename is smaller and inspectable. |
| An async runtime (tokio) in the service | The workload is a few local clients and one admitted tool at a time; a thread model is simpler, easier to cancel and avoids a runtime in a menu-bar process. |
| Relying on **Bypass System Protections** as the grant path | It is a broad machine-wide override, not per-app scoping. The supported path on macOS 27.3 and later is per-app **Choose App** for the signed Anton-CU app; Bypass is never instructed, requested, required or relied on (RD-22). |

## 11. Open questions

| # | Question | Owner | Resolution path |
|---|---|---|---|
| Q1 | Is the capture depth bound 63 or 64? The binary note says 63; the artifact says 64 (`docs/source-inventory.md:666`). | `cu-macos` | Fix 63 per RD-5; add a synthetic 64-deep tree fixture asserting truncation at 63; record the artifact drift in the parity row. |
| Q2 | Which casing and coding-key strategy is canonical on the wire? (`docs/source-inventory.md:674`) | `cu-core` | RD-5A freezes snake_case; build a codec golden from the committed UDS protocol artifact; keep camelCase in memory only. |
| Q3 | Is the wire token the file contents verbatim, and when does it rotate? (`docs/source-inventory.md:673`) | `cu-service` | Adopt the 36-byte UUID file contents verbatim; rotate on reinstall or explicit user action; test mode 0600 and constant-time compare. |
| Q4 | What is the default peer allow-list, and is an unsigned override allowed? (`docs/source-inventory.md:671-672`) | `cu-macos` security | Default to the app's Developer ID designated requirement plus explicit bundle and team allow-lists; unsigned override off in release; capture source policy facts before marking the row `fixed`. |
| Q5 | **Resolved (D-24/RD-24).** Does `invoke` inherit the 180 s default when `deadline_ms` is absent? (`docs/source-inventory.md:670`) | `cu-core` | `invoke` requires a positive deadline; the service supplies no default; the MCP front-end supplies 180 s; the source accepted an absent deadline per `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json`; recorded as `fixed` under D-24/RD-24. |
| Q6 | What is the desktop-access filename and schema? (`docs/source-inventory.md:713`) | `cu-service` | Adopt `desktop-access.json` with `{version, enabled, updated_at}`; exclusive lock plus atomic rename; parity row `fixed`. |
| Q7 | What are the panel route enum and per-route heights? (`docs/source-inventory.md:711`) | `apps/AntonCU` | **Resolved.** The route enum stands — the nine frozen ids are the panel's only routes, and 03/06/07 are content-sized floating surfaces outside the stack (03 is the first-run onboarding card plus the non-activating guide panel, two 430-wide cards; 06 the HUD; 07 the preview). Per-route heights and scroll policy are measured, not chosen, and are frozen in [`docs/ui/UI-GEOMETRY.md`](ui/UI-GEOMETRY.md); the shell sets each route's content size from the table below and keeps one snapshot golden per route. |
| Q8 | Where is recording consent enforced? The source enforces it only in a front-end (`docs/source-inventory.md:724`). | `cu-service` | Require `consent:true` on the admin start, refuse tool-tier peers, prompt in the MCP front-end, require an interactive TTY prompt or explicit `--consent` from the CLI recording subcommands (a non-TTY without `--consent` forwards nothing), and test the refusal. |
| Q9 | Is the recording limit 1800 s, and which clock enforces it? (`docs/source-inventory.md:721`) | `cu-service` | Setting with a 1800 s default; monotonic clock; expiry finalises with an end reason; test with an injected clock. |
| Q10 | How is secure input recorded? Only the flag is proven (`docs/source-inventory.md:728`). | `cu-core` recording | Stamp the Rust field `secure_input` while the secure-input probe reports a live owner (`owner_pid()` is `Some`), independent of the event target pid; persisted as the JSON key `secureInput` (source camelCase, nested under `keyboard` in the persisted row), with keyboard `text`/`keyEquivalent` stripped and payload text redacted; tap/AX events are enriched with resolved app/window/target context before filtering so excluded apps and private windows suppress in the production path; verify with the secure-field fixture and production-path tests; document in `session.json`. |
| Q11 | What feeds the Browser bridge route while the bridge is out of scope? (`docs/source-inventory.md:642-651`) | `apps/AntonCU` | Read only a bridge status file if a future bridge writes one; otherwise show `not-installed`; no socket, no HTTP, no polling (RD-10). |
| Q12 | What does an agent-connection "connect" toggle change? (`docs/source-inventory.md:496`) | `cu-service` | **Amended by RD-15 and RD-16.** The per-agent connect switches stay copy-only; the Dashboard `Use Safari MCP` toggle is the only writer. It configures detected agents at user scope through per-agent adapters (Claude Code CLI, Codex `toml_edit`, Gemini JSONC, Kimi Code plain-JSON merge), classifies each entry absent/equivalent/conflict, never overwrites a user entry, and journals, backs up, reads back and rolls back every write. The toggle configures agent entries only; it does not enable Safari automation. Safari automation is enabled manually in Safari Settings with no TCC or Full Disk Access grant (RD-16): when the automation state is not `enabled`, the toggle opens the `safari-setup-dialog` (3-step instructions, Open Safari Settings, optional copy-only `/usr/bin/safaridriver --enable` command, Close, I've enabled it), and I've enabled it opens the Restart-Safari dialog. Anton-CU never opens Terminal, never runs `safaridriver --enable`, never uses `sudo` or handles credentials, and never wraps, spawns or proxies Apple's Safari MCP server. |
| Q13 | **Resolved (RE9 RT93/RT94/RT131).** What is the update commit choreography and journal schema? (`docs/source-inventory.md:714`) | `cu-service` | Journal schema pinned by `fixtures/kimicu-0.7.10/update/state-schemas.json` (`update-recovery.json` fields and `beforeSwap`/`newServicePending`/`rollbackPending`/`committed` phases). The shell has one three-press control (`update.check` → `update.prepare` with additive `staged:true` → spawn `anton-cu update` helper); `update.prepare` is not fenced, a failed prepare removes its staging directory, and `ownerPID` is the preparing process id with `checkedAt`/`ownerStartedAt` from the monotonic `Clock` (seconds from the process's monotonic clock origin, not Unix epoch). The helper stops the agent, backs up, swaps, restarts (`launchctl bootstrap` fallback), verifies one healthy session, cleans up only then (backup, journal and staging directory are removed after the healthy session), and rolls back on failure; a live recording or in-flight operation blocks apply via the activity lease (`update_blocked_recording`/`update_blocked_operation`), stale-lease reclamation holds the exclusive advisory lock on the stale lease inode and re-verifies that the path still names that inode before unlink, so only one concurrent owner wins; `LeasePlatform::process_alive` compares process start time to `startedAt` (pid-only fallback when unavailable). `up03_stage_backup_rollback` exercises apply and forced-failure rollback with the fake platform; the golden-host rehearsal is the release-path proof. |
| Q14 | **Resolved (D-25/RD-25).** Should `get_window_state` be exempt from the approval token? (`docs/source-inventory.md:690`) | `cu-service` | The target requires the token for `get_window_state`; approval is on by default against the distinct 0600 `runtime.approval` secret; recorded as `fixed` under D-25/RD-25. |
| Q15 | **Resolved (RE7 `RT71`, 2026-12-20); re-resolved 2026-12-31 (record 28).** What is the System and App Protection Override deep link on macOS 27.3, and does a public probe expose grant scope? | `cu-macos` | Re-resolved on macOS 27.4 (build `26D5036l`): the system preference extension (`com.apple.settings.PrivacySecurity.extension`) exports the query anchors `Privacy_Accessibility` and `Privacy_ScreenCapture` (verified in the installed binary), and independent measured reports on 27.3+ confirm `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` opens the pane titled **System & App Protection Override**; no separate override token exists. The service therefore sets `override_pane_verified: true` and returns `pane` `system_app_protection_override` on macOS 27.3+; `privacy_and_security_root` remains only the fallback when the modern URL fails to open. Scope visibility remains a limitation: the public trust probe does not report Choose App versus the broad override, so no scope-probe API is invented (RD-21, RD-40). Evidence: `docs/spikes/28-settings-deep-links-macos-27-4.md`. |

Questions Q1 to Q15 are owned by the named component. An answer that changes a wire shape or a security gate also updates `docs/ARCHITECTURE.md` in the same change.

### Q7 resolution — panel geometry and shell-owned presentation state

The nine route ids, their order and their membership in the stack are frozen by R-81 and R-82; what was open was the height. The mockup set was measured (1280 × 800 canvas, light and dark, body `scrollHeight` against `clientHeight`) and the result is now the contract, not a proposal (`docs/ui/ui-measurements.json`, re-checked by `node scripts/measure-mockups.mjs --check`). A panel route's height is `2 + header (62, or 78 with a back row) + body + footer (44 or 0)`; the frozen height is the natural height clamped to 736.

| Route | Surface | Frozen size | Body (scroll / client) | Policy |
|---|---|---|---|---|
| 01 `01-panel-dashboard` | panel, dashboard width | 420 × 736 | 712 / 628 | scrolls inside the body — 84 px clipped |
| 02 `02-computer-apps` | panel, wide | 560 × 683 | 560 / 560 | fixed — exact fit, no indicator |
| 04 `04-browser-bridge` | panel, wide | 560 × 736 | 701 / 612 | scrolls inside the body — 25 px clipped (R-82 / `Route.swift`) |
| 05 `05-agent-connections` | panel, wide | 560 × 736 | 855 / 612 | scrolls inside the body — 243 px clipped |
| 08 `08-settings-updates` | panel, wide | 560 × 639 | 559 / 559 | fixed — exact fit, no indicator |
| 09 `09-security-local-only` | panel, wide | 560 × 676 | 596 / 596 | fixed — exact fit, no indicator |
| 03 / 06 / 07 | floating card + single guide panel / HUD / preview | content-sized: 430 wide (first-run card; guide panel); 319 × 42; 320 × 278 primary and 280 × 210 paused | fits | never scrolls |

Only routes 01, 04 and 05 overflow and scroll inside the body; 02, 08 and 09 match their approved mockup panel heights and do not scroll. The panel has one scroll container, the body; header and footer never move, and the whole window never scrolls. Route 01's overflow is the only one with a proposed copy-fit remediation, and it is recorded as a proposal, not applied (`docs/ui/UI-GEOMETRY.md` §4).

Three presentation rules ride with the same decision and are shell state, not service state (RD-3, R-90). **Preview refresh is 1 Hz while visible**: one `preview.get` per second while `07` is on screen, stopping on close, on hide and while `unavailable` renders, with retry the only way back (`docs/ui/UI-DATA-MAP.md` §5; RD-39). **Onboarding auto-opens once per install**: after first launch, and only while a required permission is missing; the shell persists `onboarding.completed` in its own `UserDefaults` domain and writes it when the card is applied or dismissed, so the card never reopens on its own (`docs/ui/UI-GAP-REGISTER.md` `G-13`). First-run auto-open shows the card only and never opens System Settings. **The guide panel refreshes at 0.5 s only while visible**: the guide panel is a single non-activating floating panel (the first-run card is the separate first-run surface), started only by an explicit user action (dashboard `grant-permissions`, or the card's Open Settings/Allow), which probes first and short-circuits when both required permissions are already granted (nothing opens); otherwise it docks 16 pt to the left or right of the System Settings window within the screen `visibleFrame` (never below), top-aligned with Settings (tracked by owner PID/bundle id `com.apple.systempreferences` and `kCGWindowBounds` only, never `kCGWindowName`; clamped within the visible frame and never below; centered on the main screen when Settings is absent and re-docked when it reopens). The 27.4 copy names System & App Protection Override and Screen & System Audio Recording. While visible it runs an immediate `permissions.ensure` probe (`needs_ax:false, needs_screen:false`) and then polls every 0.5 s through an injectable sleep/clock seam in `PermissionGuideModel` under `ShellKit/Permissions/` (never a `Timer` in `Onboarding/`); the service remains the probe authority. It advances Accessibility → Screen Recording → Done (1 s Done hold, a design choice); a user-started, visible guide opens the next required Screen Recording pane once when Accessibility flips to granted (runbook rules 3/4 and G-4 amendment; launch, card-only and hidden states never open Settings); `Finish & apply` on Screen Recording terminates and relaunches the app; closing restores the remembered route. Guidance only: the user performs every toggle — no programmatic grant, prompt API, private API, `TCC.db`, `sudo` or **Bypass System Protections**. Route captures use the verification-only `showPermissionGuideForVerification` presenter, which shows the guide without probing or opening a System Settings pane and has no user-facing entry point. None of these rules caches permission truth across launches, and none adds a service op.
