# cu-core

`cu-core` holds the platform-independent contracts for the Anton-CU service.

## What lives here

- `platform`: the six core platform traits, the `ObservationProvider`
  extension seam and the `Capture` trait (RE3 RT29) consuming the core-only
  request/result/error types from `screenshot`, plus the RE4 `InputEvent`
  widening and the `EventBoundary` trait (`post_to_pid`, `post_to_pid_skylight`,
  `post_global` refusal and the `post_event_to_pid` helper). The signatures use
  only core types, so the crate builds on every target and links no macOS
  framework.
- `config`: the single environment-read seam `env_value` (shared config helper;
  clippy `disallowed-methods` keeps every call site visible).
- `screenshot`: the RE3 capture seam types — `CaptureMode` (the five source
  modes in tag order), `ScreenshotRequest`, `CaptureError`, `CaptureResult`
  and `ScreenshotDetail` (`standard`/`high` with the 2048/1536 caps). No macOS
  type crosses this API.
- `observation`: the observation-plane contracts shared by the AX, renderer and
  snapshot layers — `bounds` (4,000 nodes, depth 63, 2,097,152 attribute bytes,
  5 s deadline), `truncation` reasons, `render` (header, body and node page),
  `snapshot` (model, layout constants, memory-only `ObservedSnapshotStore` with
  pinning and no entry TTL), `page` (60 s lease and eight-step `read_page`
  validation) and `binding` (pre-input refusal with the 120-byte stale error).
- `clock` and `paths`: the monotonic clock and state-path traits the service
  injects in tests.
- `attachment`: screenshot attachment assembly (RE3 RT32) — `Attachment`,
  `top_level`, `per_window` as the single source of truth for the five source
  keys (`id`, `screenshot_id`, `mime_type`, `byte_length`, `data_base64`) plus
  the target-only RD-12 `sha256` over the decoded image bytes (`D-19`);
  re-exported from `uds::response` with the shared 8 MiB cap unchanged.
- `uds`: the `ANTON-CU-UDS-1` frame codec, connection helper, handshake token
  check, JSON wire keys, result envelope and runtime token, plus the RE5
  control-surface contracts — `uds::{dispatch, invoke, pending, cancel,
  deadline, menu, approval, diagnostics}` and the generated `uds::json`
  wire-key golden (`uds::json::wire_keys_golden`, with `RpcId` type
  preservation).
- `admission`: the RE5 admission gate — `Admission`, the bounded ~25 ms lock
  slices (`LOCK_SLICE`), the 256-entry job queue (`JOB_QUEUE_CAPACITY`) and
  the 32-pending-requests-per-connection cap (`MAX_PENDING_PER_CONNECTION`).
- `tools`: the frozen 21-tool catalog. Each tool module owns its typed `Args`
  and input schema (properties, required fields, enums, defaults and numeric
  bounds). `tools::registry` holds tag order, catalog order metadata, the
  unknown-tool sentinel `0x15` and the `unknown tool: <name>` refusal.
  `tools::alias` holds the canonical alias map and the generic key set.
  `tools::control_panel` holds the two pseudo-tool literals and their single
  reply. `tools::system_state` holds the three system-state subscription tools,
  their per-owner/shared-observer registry and newest-reason/revision
  notifications.
- `input`: the RE4 input-plane contracts — `mod.rs` (`Cancellation`, `StopReason`, `LoopContext`
  and the shared cancellation/deadline poll), shared preflight (`bad args` collapse,
  AX/permission gate, `PermissionRecovery`, `prepareExplicitActionWindow`), the pending-editor-write decision
  ladder (`isReplay` clear asymmetry), per-tool routing/verification for the ten input tools
  (`click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`, `secondary_action`,
  `paste`, `drag`, `drag_paths`), the moved `input::drag_paths::Result` envelope, context-menu
  recovery and burst context. Platform delivery stays behind the traits and the `EventBoundary`
  seam; no platform type crosses this API.
- `record`: the RE8 recording modules — `consent` (service-side consent decision, D-16), `session`
  (session metadata, lock and interrupted-session recovery), `source`, `tap` (event-tap recorder
  contract) and `ax` (AX observer, window watcher, tree diff, bounded selection/target reads),
  `event` (25-field `RecordedEvent` and `schemaVersion: 2` persisted-row projector), `normalise`
  (event normaliser and keyboard reducer), `filter` (record filter, disposition order and surface
  classification), `redact` (ordered redactor rules), `secure_input` (secure-input probe and no-text
  rule), `store` (per-session JSONL and metadata store), `limit` (1800 s monotonic time limit),
  `journal` (`actions.jsonl` action journal and caps) and `attribution` (task id binding and scoped
  receipts). The module carries no platform type; the macOS FFI lives in `cu-macos::record`.
- `result`: `OkResult` (RE4 RT35A; the 18 coding keys captured in
  `fixtures/kimicu-0.7.10/result/okresult-fieldset.json`, nil optionals omitted) and shared
  result metadata carried by permission failures (`PermissionRecovery`).
- `error`: `ToolFailure` (`BadArgs`, `Permission`, `Preflight` with optional `ObservedErrorCode`),
  the typed preflight/input failure carrying the literal error text (`RE4 RT36`).
- `test_platform`: the deterministic platform fake, compiled under `cfg(test)`
  or the `test-platform` feature.

## Tests

Unit tests live beside their modules in `tests.rs` files and run through the
`unit` nextest profile (including `result/tests.rs` for `res01_okresult_field_set`
and `res02_result_semantics`, the RE4 input tests, and the RE5 `uds::json`
wire-key golden and `uds::approval`/`uds::menu`/`uds::invoke` unit tests).
Functional tests live under `tests/functional` and integration tests under
`tests/integration` (`shot.rs` holds the RE3 `shot::shot*` attachment/response-cap
selectors; `res.rs` holds `res06_drag_paths_envelope`, `in.rs` holds the
input-plane selectors, and `uds.rs` holds the RE5 `uds::` control-plane
selectors including `uds20_rpc_id_type_preservation`); fixture-backed tests
read the committed captures under `fixtures/kimicu-0.7.10/` and run TCC-free
against the platform seam and fake.

```sh
cargo build -p cu-core --locked
cargo test -p cu-core --locked
cargo nextest run -p cu-core --locked                 # default profile
cargo nextest run -p cu-core -P functional --locked
cargo nextest run -p cu-core -P integration --locked
```
