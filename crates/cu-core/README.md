# cu-core

`cu-core` holds the platform-independent contracts for the Anton-CU service.

## What lives here

- `platform`: the six core platform traits and the `ObservationProvider`
  extension seam. The signatures use only core types, so the crate builds on
  every target and links no macOS framework.
- `observation`: the observation-plane contracts shared by the AX, renderer and
  snapshot layers — `bounds` (4,000 nodes, depth 63, 2,097,152 attribute bytes,
  5 s deadline), `truncation` reasons, `render` (header, body and node page),
  `snapshot` (model, layout constants, memory-only `ObservedSnapshotStore` with
  pinning and no entry TTL), `page` (60 s lease and eight-step `read_page`
  validation) and `binding` (pre-input refusal with the 120-byte stale error).
- `clock` and `paths`: the monotonic clock and state-path traits the service
  injects in tests.
- `uds`: the `ANTON-CU-UDS-1` frame codec, connection helper, handshake token
  check, JSON wire keys, result envelope and runtime token.
- `tools`: the frozen 21-tool catalog. Each tool module owns its typed `Args`
  and input schema (properties, required fields, enums, defaults and numeric
  bounds). `tools::registry` holds tag order, catalog order metadata, the
  unknown-tool sentinel `0x15` and the `unknown tool: <name>` refusal.
  `tools::alias` holds the canonical alias map and the generic key set.
  `tools::control_panel` holds the two pseudo-tool literals and their single
  reply. `tools::system_state` holds the three system-state subscription tools,
  their per-owner/shared-observer registry and newest-reason/revision
  notifications.
- `result`: shared result metadata carried by permission failures
  (`PermissionRecovery`).
- `test_platform`: the deterministic platform fake, compiled under `cfg(test)`
  or the `test-platform` feature.

## Tests

Unit tests live beside their modules in `tests.rs` files and run through the
`unit` nextest profile. Functional tests live under `tests/functional` and
integration tests under `tests/integration`; fixture-backed tests read the
committed captures under `fixtures/kimicu-0.7.10/` and run TCC-free against the
platform seam and fake.

```sh
cargo build -p cu-core --locked
cargo test -p cu-core --locked
cargo nextest run -p cu-core --locked                 # default profile
cargo nextest run -p cu-core -P functional --locked
cargo nextest run -p cu-core -P integration --locked
```
