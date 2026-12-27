# cu-service

`cu-service` builds the `anton-cu` binary and holds the service edge: CLI verbs, the UDS listener,
the per-connection loop, the `hello`/`invoke` dispatch and the tool handlers.

## What lives here

- `lib`: the library target exposing `pub mod admin`, `pub mod bootstrap`, `pub mod lifecycle`,
  `pub mod mcp`, `pub mod recording` and `pub mod watchdog` so the binary and the
  functional/integration selectors share them; the `anton-cu` binary is kept.
- `main`: the `anton-cu` binary entry point (`service`, `mcp` and `update` verbs; the `update`
  verb is the short-lived update helper landed in RE9 `RT94`).
- `cli`: command-verb parsing and dispatch.
- `server`: binds `runtime.sock` (mode `0600`), writes the
  `anton-cu runtime: listening on UDS\n` start line, creates or reads the `0600` runtime token and
  the distinct `0600` `runtime.approval` secret, and serves each connection on its own thread.
- `watchdog`: the RE5 15 s UDS listener watchdog (`Watchdog`, `SharedWatchdogStatus`) — checks the
  listen fd and socket dev/ino, backs off `min(0.5 · 2^retry, 30) s`, and reports the
  `stopped`/`rebinding`/`listening` status vocabulary with `listen-fd-invalid` and
  `path-missing-or-replaced` reasons.
- `dispatch`: the `hello` handshake (protocol `ANTON-CU-UDS-1`, version 1, constant-time token
  compare, optional UUID fields), the `invoke` gate order (request id, session, method, duplicate
  guard, approval, deadline, arguments) and the handoff to handlers. The frozen 21-method list and
  14-key capability map live here (the `requires_approval_token` value follows the on-by-default
  policy). It also carries the `type: "admin"` boundary gated by the injected app-identity
  predicate (tool-tier peers are refused every admin op); the peer policy is `cu-macos::codesign`.
- `admin`: the RE3 RT34 memory-only `PreviewStore` and the `preview.get` admin op — one bounded
  frame per live session, cleared at session end, never persisted, and mapped to `live` (frame),
  `waiting` (no live session) or `unavailable` (absent/ended session or undecodable frame);
  `preview.get` never captures. RE12 RT150 binds the fake-session seam to the real producer: the
  recording coordinator marks the session live at start, captures one display frame immediately
  and at 1 Hz while live through `HandlerPlatform::recording_capture()`, caps stored JPEG frames at
  `PREVIEW_MAX_FRAME_BYTES` (6,290,688 bytes so the base64 reply fits the 8 MiB body cap), clears
  the session on stop, discard, limit expiry, shutdown and recovery, and the server shares the
  coordinator's store (`preview_store()`) across connections. RE5 RT53 adds the 11-op frozen admin table (`ADMIN_OPS`: the 11
  XPC-replacement ops of the 17-op frozen set), `AdminOp` parsing/routing, and `status.get` with
  honest fields — runtime version, watchdog status, permissions, desktop access, detected agents
  and recording state from the existing platform and service seams, while update reports typed
  `unknown` in that seam; RE9 lands the `update.check`/`update.prepare` handlers, the
  `cu-core::update` engine and the `anton-cu update` helper.
- `recording` (`crates/cu-service/src/recording.rs`): the RE8 recording coordinator —
  `RecordingState`, `StartReply`/`StatusReply`, consent-gated start, stop, discard and status over
  the single-session lock and session store,
  the 1800 s setting-driven time limit, the action journal and task attribution, the preview
  frame producer (`RecordingPipelineOptions::with_preview`/`with_capture`, `with_preview_timer`,
  `preview_store()`), and the `RecordingHook` that recovers interrupted sessions on startup and
  finalises a live session once on shutdown.
- `mcp`: the RE5 MCP stdio front-end modules — `server` (line-delimited JSON-RPC 2.0 stdio loop),
  `tools` (the 21-tool surface), `result` (tool-vs-transport error mapping), `observe` (the
  128-entry Surface-keyed `ObservationStateTracker`, RD-18), `recording` (the four recording tool
  names and `elicitation/create` consent gate, mapped in RE8 RT86 to the admin `recording.*` ops)
  and `client` (the `ANTON-CU-UDS-1` UDS client with the front-end-only 180 s default deadline and
  the `call_admin` envelope builder).
- `handlers`: the engine-edge tool handlers (`list_apps`, `list_windows`, `get_window`,
  `get_app_state`, `get_window_state`, `launch_app`, `activate_window`, `system_state`) and the
  `control_panel.*` pseudo-tool reply. Per-connection memory-only state (`EngineState`: snapshot
  store, window bindings, shared system-state subscription registry, preview store) lives here.
  `HandlerPlatform::capture()` wires the RE3 capture seam into the observation handlers, which
  attach the primary screenshot plus at most three extra windows (`mode: "ax"` attaches nothing).
- `handlers::system_state`: `subscribe_system_state`, `get_system_state` and
  `unsubscribe_system_state` over the shared subscription registry.

In production the handlers call `cu-core` contracts through the `cu-macos` `MacApps`
implementation of `HandlerPlatform`. The crate carries `#![forbid(unsafe_code)]` and
`#![deny(clippy::disallowed_types)]`.

## Ownership

`cu-service` owns the daemon/UDS edge and the handler wiring. It does not own the tool
schemas/catalog (`cu-core::tools`), the observation contracts (`cu-core::observation`), the wire
codec (`cu-core::uds`) or the platform traits/implementation (`cu-core::platform`, `cu-macos`).

## Build and tests

```sh
cargo build -p cu-service --locked
cargo test -p cu-service --locked
cargo nextest run -p cu-service --locked               # default profile
cargo nextest run -p cu-service -P functional --locked
cargo nextest run -p cu-service -P integration --locked
```

Unit tests live beside their modules in `tests.rs` files (`admin`, `cli`, `server`, `watchdog`,
`recording`, `mcp/client`, `mcp/observe`, `mcp/recording`, `mcp/result`, `mcp/server`, `mcp/tools`,
`dispatch`, `handlers`, `main`). Functional tests live under `tests/functional` (`uds.rs`,
`uds09.rs`, `uds12.rs`, `mcp.rs` — the RE5 `uds::` and `mcp::` selectors over a real local socket,
including `mcp05_recording_tools_and_consent`; `rec.rs` holds `rec16_service_consent`,
`rec17_action_journal_filename` and `rec19_preview_frame_producer`) and integration tests under
`tests/integration` (`ws01.rs`, `uds26.rs`, `uds.rs`, `mcp.rs`, and `rec.rs` with
`rec11_session_lock_and_recovery`, `rec14_time_limit_1800` and `rec18_task_attribution`).
`cu_service::admin::rt34_preview_frame_store` and the recording preview cases in
`recording::tests` run in the default profile.
