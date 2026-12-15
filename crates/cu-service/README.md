# cu-service

`cu-service` builds the `anton-cu` binary and holds the service edge: CLI verbs, the UDS listener,
the per-connection loop, the `hello`/`invoke` dispatch and the tool handlers.

## What lives here

- `main`: the `anton-cu` binary entry point (`service`, `mcp` and `update` verbs; `mcp` and
  `update` currently return the typed "not implemented" refusal).
- `cli`: command-verb parsing and dispatch.
- `server`: binds `runtime.sock` (mode `0600`), writes the
  `anton-cu runtime: listening on UDS\n` start line, creates or reads the `0600` runtime token, and
  serves each connection on its own thread.
- `dispatch`: the `hello` handshake (protocol `ANTON-CU-UDS-1`, version 1, constant-time token
  compare, optional UUID fields), the `invoke` gate order (request id, session, method, duplicate
  guard, deadline, arguments) and the handoff to handlers. The frozen 21-method list and 14-key
  capability map live here.
- `handlers`: the engine-edge tool handlers (`list_apps`, `list_windows`, `get_window`,
  `get_app_state`, `get_window_state`, `launch_app`, `activate_window`, `system_state`) and the
  `control_panel.*` pseudo-tool reply. Per-connection memory-only state (`EngineState`: snapshot
  store, window bindings, shared system-state subscription registry) lives here.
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

Unit tests live beside their modules in `tests.rs` files (`cli`, `server`, `dispatch`, `handlers`,
`main`). Functional tests live under `tests/functional` (`uds.rs`, `uds09.rs`, `uds12.rs` over a
real local socket) and integration tests under `tests/integration` (`ws01.rs`, `uds26.rs`).
