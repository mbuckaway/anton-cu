# cu-macos

`cu-macos` implements the macOS platform side of the Anton-CU platform seam defined by
[`cu-core`](../cu-core/README.md). It holds the AppKit-backed implementations for the current
RE1/RE2 slice and exposes no macOS type across its public API beyond core traits and opaque
handles.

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

## Ownership

The crate owns platform implementations only. Protocol, the frozen tool catalog, the observation
store/renderer/paging/binding contracts and the platform traits live in `cu-core`
(`crates/cu-core`); the daemon and UDS edge live in `cu-service` (`crates/cu-service`). The crate
carries `#![forbid(unsafe_code)]` and `#![deny(clippy::disallowed_types)]`.

## Build and tests

```sh
cargo build -p cu-macos --locked
cargo test -p cu-macos --locked
cargo nextest run -p cu-macos --locked                 # default profile
cargo nextest run -p cu-macos -P functional --locked
cargo nextest run -p cu-macos -P integration --locked
```

Unit tests live beside their modules in `tests.rs` files (`apps`, `ax/attrs`, `ax/read`,
`ax/chromium`). Functional tests live under `tests/functional` (`ax.rs`) and integration tests under
`tests/integration` (`ax.rs`). They run TCC-free against the `cu-core` platform seam, the
`test-platform` fake and injected clocks; fixture-backed tests read the committed captures under
`fixtures/kimicu-0.7.10/ax/`.
