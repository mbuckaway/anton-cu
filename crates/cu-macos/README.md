# cu-macos

`cu-macos` implements the macOS platform side of the Anton-CU platform seam defined by
[`cu-core`](../cu-core/README.md). It holds the AppKit-backed implementations for the RE1–RE8
slice and exposes no macOS type across its public API beyond core traits and opaque handles.

## What lives here

- `apps`: `MacApps`, the `ProcessAndWindows`, `Permissions`, `Clock` and `ObservationProvider`
  implementation over AppKit and the three application roots (`/Applications`,
  `/System/Applications`, `~/Applications`). It scans `.app` bundles, merges running apps from
  `NSWorkspace` (a running app wins on its bundle id), sorts by localized name then bundle id, and
  implements `launch_app`, `frontmost_pid` and `activate_application`.
- `ax`: the accessibility observation layer.
  - `ax::TraversalBudget` / `TraversalMode`: node, depth, byte and time capture budget using the
    `cu-core::observation::bounds` constants (4,000 nodes, depth 63, 2,097,152 attribute bytes,
    5 s deadline) and the injected `Clock`.
  - `ax::attrs`: the recovered attribute semantics (eight string attributes, CFBoolean-only
    `AXEnabled`/`AXFocused`, geometry typing, always-fetched action names).
  - `ax::read`: `SystemAXReader` (sets the 0.2 s `AXUIElementSetMessagingTimeout` before reads)
    and `LiveProvider` (the 0.7.10 live provider does not set the timeout; recorded as
    `LIVE_PROVIDER_SETS_MESSAGING_TIMEOUT = false`).
  - `ax::chromium`: `ChromiumObservation`, composing classification, conditional priming and
    capture over injected callbacks.
- `capture`: the ScreenCaptureKit capture path implementing `cu-core`'s `Capture` trait.
  - `capture::mod`: `preflight` (`CGPreflightScreenCaptureAccess()` only; no prompt, retry or
    timer) and `capture(request)` dispatch into the five modes.
  - `capture::mode` / `query` / `geometry`: the five modes in tag order, the shareable-content
    query (exclude-desktop `false`, on-screen-only `true`), and display intersection/crop error
    mapping. `mode::select_panel_proxy_window` routes the panel-proxy capture mode to the proxy
    window by id, with `panel proxy window <id> not found` on a miss; `capture::system::plan_capture`
    applies that routing for `WindowByIdIgnoringShadows`.
  - `capture::stream` / `pool`: stream configuration and the leased window-capture pool.
  - `capture::mask` / `encode`: auth-dialog masking (both bundle ids) before crop and encode, and
    JPEG encoding through ImageIO with the `standard`/`high` caps and no upscale.
  - `capture::system`: live ScreenCaptureKit/CoreGraphics system queries.
- `input`: the RE4 pid-scoped delivery modules — `mod`, `post` (`CGEventPostToPid` only, never a
  global post), `click_deliver`, `key_batch`, `paste_deliver`, `drag_deliver`,
  `drag_paths_deliver`, `type_text`, `scroll`, `set_value`, `select_text`, `secondary_action`, and
  `signed_keyboard` (the optional signed-keyboard path with typed degradation on a missing
  symbol). No `CGEventPost`, IOHID symbol or cursor warp exists in the crate.
- `skylight`: the runtime-loaded SkyLight bundle holding 9 named symbols of the 27-symbol contract
  (11 names unresolved, per Gap 42; `SYMBOL_CONTRACT_SIZE=27`, `UNRESOLVED_SYMBOL_COUNT=11`) with
  the `canReleaseTemporaryKeyFocus` / `isAvailable` availability gate (`0x100438948` /
  `0x100438964`) and typed `missing_symbol` failure.
- `ctxmenu`: the annotated-session listen-only context-menu tap.
- `codesign`: the RT51 safe accept-time wrapper over `ffi.rs` — `getpeereid`/`getuid`, the 32-byte
  `LOCAL_PEERTOKEN` audit token and the full-match `SecCode` policy
  (`SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`), gating the `PeerTier`
  (`Admin`/`Tool`) the dispatcher enforces (uds21–uds24; the signed-peer positive proof remains
  golden-host ENTRY).
- `safari_automation`: the user-initiated, Full Disk Access free Safari automation probe — a free
  loopback port picked by one short-lived `TcpListener` bind to `127.0.0.1:0` that is dropped
  before spawn, `/usr/bin/safaridriver -p <port>`, the `GET /status` poll, `POST /session`,
  session `DELETE` and driver termination, with stderr classification of the not-enabled driver
  failures (not configured / `--enable` / authenticate). It never reads or writes Safari's
  WebDriver plist and needs no TCC permission; the `webdriver` module and plist write are gone
  (RT113; RD-16).
- `agentconfig`: agent detection and the user-scope adapters for Claude Code, Codex, Gemini and
  Kimi Code, with the ownership journal (RT107–RT112/RT114).
- `permissions`: the TCC `PermissionRuntime` (probe without prompting, the 0.5 s/240 s waiter,
  OS-aware guide routing, the `AXIsProcessTrustedWithOptions` no-prompt probe; RT71).
- `launchd`: `LaunchAgent` register/unregister/status over `SMAppService.agent(plistName:)`, the
  typed `LaunchAgentError`, and the plist identity constants (RT69).
- `lock`: `SingleInstanceLock` over `flock(LOCK_EX|LOCK_NB)` on `runtime.sock.lock` (RT70).
- `signals`: the async-signal-safe SIGTERM/SIGINT shutdown flag `sigaction` installs for the
  server's accept loop (RT70).
- `record`: the RE8 recording FFI surface (OPEN-2: one file) — the event tap (`MacEventTapRecorder`)
  and AX observer (`MacAXCaptureObserver`) implementations and the `SystemSecureInputProbe`
  (`kCGSSessionSecureInputPID` owner lookup), with the named unsafe FFI in `ffi.rs` and the safe
  decision logic over injected callbacks.
- `ffi`: the single platform FFI module (RS-7). It holds the real ScreenCaptureKit Objective-C
  runtime wrappers, ImageIO/CoreGraphics bindings, the ServiceManagement `SMAppService` bindings,
  the `flock`/`sigaction` bindings and the CoreGraphics/SkyLight input bindings
  behind safe helpers, with one unsafe block per foreign operation and a `// SAFETY:`
  justification; unit tests drive the decision logic through injected callbacks TCC-free.

## Ownership

The crate owns platform implementations only. Protocol, the frozen tool catalog, the observation
store/renderer/paging/binding contracts and the platform traits live in `cu-core`
(`crates/cu-core`); the daemon and UDS edge live in `cu-service` (`crates/cu-service`). The crate
carries `#![deny(unsafe_code)]` (not `forbid`) so that the single `ffi` module can carry
`#![expect(unsafe_code, reason = "macOS platform FFI (RS-7)")]`; no other module may use `unsafe`.
It also carries `#![deny(unsafe_op_in_unsafe_fn)]`, `#![deny(clippy::disallowed_types)]`,
`#![deny(clippy::undocumented_unsafe_blocks)]` and `#![deny(clippy::multiple_unsafe_ops_per_block)]`.
`cu-core` and `cu-service` stay `#![forbid(unsafe_code)]`.

## Build and tests

```sh
cargo build -p cu-macos --locked
cargo test -p cu-macos --locked
cargo nextest run -p cu-macos --locked                 # default profile
cargo nextest run -p cu-macos -P functional --locked
cargo nextest run -p cu-macos -P integration --locked
```

Unit tests live beside their modules in `tests.rs` files (`apps`, `ax/attrs`, `ax/read`,
`ax/chromium`, `capture`, `capture::encode`, `capture::geometry`, `capture::mask`,
`capture::mode`, `capture::pool`, `capture::query`, `capture::stream`, `capture::system`,
`input`, `codesign`, `safari_automation`, `agentconfig`, `permissions`, `launchd`, `lock`,
`signals`, `record`, `ffi`). Functional tests live under `tests/functional` (`ax.rs`, `shot.rs`) and
integration tests under `tests/integration` (`ax.rs`, `rec.rs`, `shot.rs`); the RE8 record tests
live in `tests/integration/rec.rs` (`rec01_event_tap_recorder`, `rec02_ax_observer_and_tree_diff`)
and run grant-free in the default gate through the injected tap/AX seams and mock clock. The RE4
input-plane gate tests live in `cu-core` (`in::`/`res::`) and the `cu-macos::input` unit tests cover
the delivery helpers. They run TCC-free against the `cu-core` platform seam, the `test-platform`
fake and injected clocks; fixture-backed tests read the committed captures under
`fixtures/kimicu-0.7.10/ax/`, `fixtures/kimicu-0.7.10/screenshots/` (`shot01`–`shot13`,
including the JPEG encode, pixel-payload and lease-pool fixtures), `fixtures/kimicu-0.7.10/input/`
(the RE4 input fixtures; the six runtime-gated ones were captured 2026-12-18) and
`fixtures/kimicu-0.7.10/recording/` (the six RE8 recording fixtures). The default gate capture
tests exercise the compiled/linked SCK FFI and the ImageIO/CoreGraphics paths without TCC; real
ScreenCaptureKit golden-host conformance was executed 2026-12-17 and is green (display, subregion
and window cases; evidence in `docs/spikes/05-screencapturekit.md`). Auth-dialog masking remains
proven by the TCC-free `shot06` seam/fixture test (no live auth dialog used).
