# 17-observation-plane

**Probe:** RE2 — Phase-2 observation-plane conformance record (`RT28`; `ax01`–`ax19`; `U-20`–`U-25`;
RT17A `U-50A`–`U-50F`).
**Status:** PASS for the default gate — every `ax01`–`ax19`, `uds34`–`uds36` and `sch26`–`sch28` row
is `match` or `fixed` in `docs/PARITY.md` (`ax09`/`ax16` are `fixed` by D-23/RD-23), backed by
committed fixtures and default-run tests. The golden-host
ENTRY/bootstrap record is below; real-AX conformance is **PASS** on the golden host (`RT157`,
2026-12-27; see the real-AX conformance record at the end of this file), and the `tcc-integration`
lane is in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) with the first green lane
run on `main` `52227710399` (head `edfed53`, 2026-12-28; T5 ax-conformance, T6 auth-mask) and
pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) — superseding the
earlier pending/not-a-CI-job status (`RT163`, 2026-12-28; `O-13`/`OPEN-7` closed); the
golden-host RT06 host-preparation items are closed by disposition 2026-12-28 (`RT160`: host macOS
27.4 build 26D5036l arm64, native 3440x1440 display, synthetic targets provisioned per run; see
`docs/spikes/15-golden-host.md` §RT160 resolution / closeout); the
`ax18`/`U-25` and system-state live probes returned `feature_disabled` from the 0.7.10 service, so
their fixtures record static evidence plus the unresolved fields.
**Run:** 2026-12-14 on the golden host (macOS 27.3, build 26C60, arm64).
**Evidence kind:** default-gate tests over the `cu-core` platform seam, the `test-platform` fake and
the injected `MockClock` (TCC-independent); committed fixtures under `fixtures/kimicu-0.7.10/`
verified by `scripts/fixtures-verify.sh` (45 fixtures at this record; 58 current); plus the
golden-host signing/Accessibility entry record.

## Default-gate conformance (`ax01`–`ax19`)

Every row runs in the default nextest profile (no filter; `docs/CI-AND-RELEASE.md` §4.2). "—" means
the test uses the platform seam, fake provider or in-memory model with no fixture file.

| Row | Fixture | Gate test selector | Disposition |
|---|---|---|---|
| `ax01_capture_budgets` | — (test-platform fake + injected clock) | `-P integration: ax::ax01_capture_budgets` | `match` |
| `ax02_depth_bound` | `fixtures/kimicu-0.7.10/ax/depth-bound.json` | `-P functional: ax::ax02_depth_bound` | `match` (`U-20` closed) |
| `ax03_truncation_reasons` | — (unit) | `-P unit: ax::ax03_truncation_reasons` | `match` |
| `ax04_attribute_semantics` | — (fake node provider) | `-P functional: ax::ax04_attribute_semantics` | `match` |
| `ax05_system_reader_timeout` | — (injected reader callbacks) | `-P functional: ax::ax05_system_reader_timeout` | `match` |
| `ax06_live_provider_timeout` | `fixtures/kimicu-0.7.10/ax/liveax-timeout.json` | `-P functional: ax::ax06_live_provider_timeout` | `match` (`U-21` closed) |
| `ax07_render_header` | `fixtures/kimicu-0.7.10/ax/render-app-state.json` | `-P unit: ax::ax07_render_header` | `match` |
| `ax08_render_flags_bounds_windows` | `fixtures/kimicu-0.7.10/ax/render-app-state.json` | `-P unit: ax::ax08_render_flags_bounds_windows` | `match` |
| `ax09_render_node_page` | `fixtures/kimicu-0.7.10/ax/render-node-page.json` | `-P unit: ax::ax09_render_node_page` | `fixed` (D-23/RD-23) |
| `ax10_chromium_flags` | — (fake provider) | `-P functional: ax::ax10_chromium_flags` | `match` |
| `ax11_snapshot_store_pinning` | — (in-memory store) | `-P functional: ax::ax11_snapshot_store_pinning` | `match` |
| `ax12_snapshot_payload_layout` | `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` | `-P integration: ax::ax12_snapshot_payload_layout` | `match` (`U-22` closed) |
| `ax13_publish_invalidate` | — (in-memory store) | `-P functional: ax::ax13_publish_invalidate` | `match` |
| `ax14_page_lease_order` | — (in-memory store + injected clock) | `-P functional: ax::ax14_page_lease_order` | `match` |
| `ax15_page_failure_strings` | `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` | `-P functional: ax::ax15_page_failure_strings` | `match` (`U-23` closed) |
| `ax16_page_limit_validation` | `fixtures/kimicu-0.7.10/ax/readpage-limit.json` | `-P functional: ax::ax16_page_limit_validation` | `fixed` (D-23/RD-23; `U-24` closed) |
| `ax17_binding_and_page_args` | — (unit) | `-P unit: ax::ax17_binding_and_page_args` | `match` |
| `ax18_image_mode_publish` | `fixtures/kimicu-0.7.10/ax/image-mode-publish.json` | `-P functional: ax::ax18_image_mode_publish` | `match` (`U-25` closed for the proven skip/no-publish contract) |
| `ax19_capture_cap_and_extras` | — (fake provider + injected clock) | `-P integration: ax::ax19_capture_cap_and_extras` | `match` |

`ax/render-app-state.json` and `ax/render-node-page.json` were captured 2026-12-14 from the 0.7.10
`__cstring` pool and the recovered render rules with synthetic input/expected output (R-1 resolved);
the renderer tests byte-compare those cases. The 2026-12-16 remediation records the negative-offset
and negative-limit divergence in `ax/render-node-page.json` (`target_divergence`; D-23/RD-23) and
adds the synthetic `ax/scaling-4000.json` fixture to `manifest.json` (45 fixtures total after RE6 added `ui/panel-navigation.json`);
`ax28_scaling_4000_boundary_truncates_once_and_renders_reason` gates the 4,000-node boundary.
`res::res03_list_envelopes` also landed in `crates/cu-core/src/tools/tests.rs` (row `res03` remains
`match`).

## `U-20`–`U-25` closures

| U | Row | Fixture | What the fixture pins | Gate test |
|---|---|---|---|---|
| `U-20` | `ax02_depth_bound` | `fixtures/kimicu-0.7.10/ax/depth-bound.json` | `AXTree.dump@0x100038470` caps depth with `adds x9, depth, #1; cmp x9, #0x3f; b.gt` (`#0x3f` = 63) and nodes with `cmp #0xf9f` (4,000); RD-5 selects 63 and the binary agrees. | `-P functional: ax::ax02_depth_bound` |
| `U-21` | `ax06_live_provider_timeout` | `fixtures/kimicu-0.7.10/ax/liveax-timeout.json` | `AXTree.LiveAXProvider.attrs` has no `AXUIElementSetMessagingTimeout` call/import and no `0x3e4ccccd` (0.2f) immediate; contrasting `MacCapture.SystemAXReader.read` sets 0.2f (`0x3e4ccccd`) at `0x1000f7684` before reads. | `-P functional: ax::ax06_live_provider_timeout` |
| `U-22` | `ax12_snapshot_payload_layout` | `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` | `AxSnapshot.nodes` getter `@0x10005a860` loads `[x20, #0x50]` and modify `@0x10005a890` adds `#0x50`; `NodeAttrs` is `0xa0` bytes; `Entry` remains `0x98`; `PageLease` at `+0xa0` is a separate observation-state field. | `-P integration: ax::ax12_snapshot_payload_layout` |
| `U-23` | `ax15_page_failure_strings` | `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` | The six page-failure strings byte-exact in the 0.7.10 `__cstring` pool with lengths 85/54/70/88/35/88 and the eight-step `readPage` check order (`ttl_seconds` 60.0, `0x404e000000000000`). | `-P functional: ax::ax15_page_failure_strings` |
| `U-24` | `ax16_page_limit_validation` | `fixtures/kimicu-0.7.10/ax/readpage-limit.json` | `AXPageRequest.error` rejects `limit` outside 1..1000 (including `limit=0`) with the 32-byte `limit must be between 1 and 1000`; absent `limit` skips the check and the schema default is 120; `readPage` never reads `limit` and validates only the offset bound; `renderNodePage` clamps (`dropFirst`/`prefix`) and returns empty for `limit == 0` or `offset >= count`; negative values return typed `RenderError::NegativeOffset`/`NegativeLimit` in the target (D-23/RD-23) instead of the source trap. | `-P functional: ax::ax16_page_limit_validation` |
| `U-25` | `ax18_image_mode_publish` | `fixtures/kimicu-0.7.10/ax/image-mode-publish.json` | Static note: `mode=image` skips AX capture and the publish/store step and registers no cached indexes; the 0.7.10 binary has inline `image` comparison sites (`0x1003efa3c`, `0x1003f4710`) near the publish path. The runtime probe returned `feature_disabled`; `mode_image_leaves_prior_snapshot_or_index_usable` is `null` and stays unresolved. | `-P functional: ax::ax18_image_mode_publish` |

`U-25` is closed in the matrix for the **proven skip/no-publish contract**; whether `mode=image`
leaves a prior snapshot or cached index usable is not proven and is recorded as unresolved in the
fixture (`handler_observed: false`, `mode_image_leaves_prior_snapshot_or_index_usable: null`). No
guess is encoded.

## `U-50A`–`U-50F` closures (RT17A)

| ID | Row | Fixtures | Gate test selector | What is pinned |
|---|---|---|---|---|
| `U-50A` | `uds34_subscribe_system_state` | `fixtures/kimicu-0.7.10/tools/subscribe-system-state.json`, `fixtures/kimicu-0.7.10/tools/subscribe-system-state-schema.json` | `-P functional: uds::uds34_subscribe_system_state` | Result keys (`ok`, `subscription_id`, `state`), state/frontmost/focus key sets, error strings (`invalid system state subscription arguments` 43 B, `no target app for system state subscription` 43 B, `invalid_arguments`, `target_not_found`), idempotent reuse of `subscription_id`, no history/screen/text fields; schema equality and hello hash `9a5eae88…0aa46`. |
| `U-50B` | `uds35_get_system_state` | `fixtures/kimicu-0.7.10/tools/get-system-state.json`, `fixtures/kimicu-0.7.10/tools/get-system-state-schema.json` | `-P functional: uds::uds35_get_system_state` | Latest-snapshot-only read (`subscription_id` required), owner/connection scope, foreign/missing id refusal (`system state subscription was not found for this client` 55 B, `subscription_not_found`), decode refusal (`get_system_state requires a valid subscription_id` 49 B); schema equality and hello hash `4fe69cf8…4bc9ebf7`. |
| `U-50C` | `uds36_unsubscribe_system_state` | `fixtures/kimicu-0.7.10/tools/unsubscribe-system-state.json`, `fixtures/kimicu-0.7.10/tools/unsubscribe-system-state-schema.json` | `-P functional: uds::uds36_unsubscribe_system_state` | Remove-token and last-subscriber teardown (`removeLocked` → `LiveSystemStateObserver.invalidate`), foreign/missing id refusal, decode refusal (`unsubscribe_system_state requires a valid subscription_id` 57 B); schema equality and hello hash `4fe69cf8…4bc9ebf7`. |
| `U-50D` | `sch26_subscribe_system_state_schema` | `fixtures/kimicu-0.7.10/tools/subscribe-system-state-schema.json` | `-P unit: schema::sch26_subscribe_system_state_schema` | Schema object equality with the shipped 0.7.10 catalog and the hello `tools/list` canonical schema hash. |
| `U-50E` | `sch27_get_system_state_schema` | `fixtures/kimicu-0.7.10/tools/get-system-state-schema.json` | `-P unit: schema::sch27_get_system_state_schema` | Schema object equality with the shipped 0.7.10 catalog and the hello `tools/list` canonical schema hash. |
| `U-50F` | `sch28_unsubscribe_system_state_schema` | `fixtures/kimicu-0.7.10/tools/unsubscribe-system-state-schema.json` | `-P unit: schema::sch28_unsubscribe_system_state_schema` | Schema object equality with the shipped 0.7.10 catalog and the hello `tools/list` canonical schema hash. |

## Runtime-probe limitations

- `fixtures/kimicu-0.7.10/ax/image-mode-publish.json` — the read-only UDS probes for
  `get_app_state` with `mode=image` and `mode=ax` both returned `feature_disabled` (`Computer app
  access is off...`); `handler_observed` is `false`, and
  `mode_image_leaves_prior_snapshot_or_index_usable` is `null`. The fixture records the static
  note/0.7.10 binary evidence for the skip/no-publish contract and lists the unresolved fields; the
  test asserts the proven part only. **RT154 note (2026-12-27):** the live prior-snapshot/index probe
  could not run: `/Applications/KimiCU.app` 0.7.10 is installed, but no KimiCU service is listening
  (`~/Library/Application Support/KimiCU/runtime.sock` is a stale socket) and Computer app access is
  off (`~/.kimi-cu/cua-settings.json` is `{"enabled_domains":[]}`). The prerequisite is an owner-run
  KimiCU 0.7.10 service with Computer app access temporarily enabled
  (`{"enabled_domains":["computer-use"]}`, restored to `[]` afterwards) plus an extended probe that
  chains `get_app_state` `mode=ax` → `mode=image` → prior `snapshot_id` pagination and an indexed
  action bound to the prior snapshot/index. `mode_image_leaves_prior_snapshot_or_index_usable`
  remains `null` by design and no value is guessed; the proven skip/no-publish contract is
  unchanged.
- `fixtures/kimicu-0.7.10/tools/subscribe-system-state.json`, `get-system-state.json` and
  `unsubscribe-system-state.json` — the live service refused tool invocations with
  `feature_disabled` before reaching the handler (`handler_reached: false`); `hello` succeeded and
  `methods_include_system_state_tools` is `true`. The fixtures record the static disassembly,
  error-string, key-set and shipped-catalog evidence, while runtime-only facts (repeat/foreign
  replies, notification payload retention, last-subscriber teardown observation) stay in each
  fixture's `unresolved` list. No value is guessed.

## Golden-host / real-AX ENTRY record

- **Host.** This host is adopted as the golden host for RE2: macOS 27.3 (build 26C60), arm64,
  daily-use user `mark`, network on. The recorded accepted deviations from the macOS 14 recipe in
  `15-golden-host.md` are macOS 27.3/26C60 vs macOS 14, network on and the daily-use user; fixed
  display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06
  items. *(Superseded 2026-12-28 by `RT160`: RT06 is closed by disposition — host macOS 27.4
  (26D5036l) arm64, native 3440x1440 display, synthetic targets provisioned per run; see
  `15-golden-host.md` §RT160 resolution / closeout.)*
- **Signing identity.** G2 `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` from
  `~/traillens-signing` (public path only; no key material, passphrase or secret is recorded; the
  older G1 set is not used).
- **Signed harness.** Bundle `ca.buckaway.anton-cu.harness` at `~/Applications/Anton-CU Harness.app`
  (executable `Contents/MacOS/AXProbe`), signed with the G2 Developer ID Application identity and
  hardened runtime (`flags=0x10000(runtime)`).
- **Accessibility grant.** On macOS 27.3 the Accessibility pane is split (assistive-technology
  only); the user granted the signed harness under Privacy & Security → System & App Protection
  Override (Bypass System Protections). No `TCC.db` edits, no `tccutil`, and no `sudo` were used.
- **Trust observation.** `AXIsProcessTrusted() == true` when the harness is launched via
  LaunchServices; direct shell execution reports `false` because the responsible process is `kimi`.
  These are grant facts for the signed harness, not a fabricated conformance pass.
- **Gate split.** The GitHub CI default gate (`macos-15`) has no TCC, so real-AX conformance is
  **not** run in the default gate. The default gate proves `ax01`–`ax19` through the `cu-core`
  platform seam, the `test-platform` fake and injected clock, with committed fixtures supplying the
  expected values. The real-AX run is an additional golden-host check and remains ENTRY for the
  TCC-dependent lane (`O-13` in `docs/CI-AND-RELEASE.md`); this record states only the proven
  bootstrap/grant facts and claims no host conformance run. *(Superseded 2026-12-28 by `RT163`:
  the `tcc-integration` lane is in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`),
  real-AX conformance passed on the golden host (`RT157`, 2026-12-27; record below), and the first
  green lane run on `main` is `52227710399` (head `edfed53`, 2026-12-28; T5 ax-conformance), with
  pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`); `O-13`/`OPEN-7`
  closed.)*
- **Review note (user-requested).** Long-term the Anton-CU app must use a more fine-grained
  permission set (macOS 27.3 Choose Apps / per-app scoping) instead of Bypass System Protections,
  because that setting is extremely broad. This needs review before the app relies on the global
  override. *(Superseded by the 2026-12-15 resolution note below: resolved by `RD-21`/`RD-22` —
  the supported path is per-app **Choose App** scoping for the signed Anton-CU app; Bypass System
  Protections is a recorded test-host fact only and never a product path.)*

## Verification commands

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (45 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)

$ cargo nextest run --locked
# default profile, no filter: every selector above runs in the same default gate
```

## Resolution (2026-12-15)

The host recorded above is adopted as the plan's golden host by `RD-20`. The user-requested
fine-grained permission review noted under the golden-host entry record is resolved by `RD-21` and
`RD-22`: below macOS 27.3 the guide opens Privacy and Security → Accessibility; on macOS 27.3 and
later it opens Privacy and Security → System and App Protection Override and instructs `+` →
**Choose App** per-app scoping for the signed Anton-CU app. The broad machine-wide override is
forbidden as a product path and is a recorded test-host fact only. The override pane deep link is
unproven and recorded as `Q15` in [`../DESIGN.md`](../DESIGN.md) §11, verified on the golden host in
RE7 `RT71` with a Privacy and Security root fallback; no scope-probe API is invented. See
[`../DESIGN.md`](../DESIGN.md) §3.1, §6.4, §8.3 and §11 (`Q15`) and
[`../runbooks/permissions-and-tcc.md`](../runbooks/permissions-and-tcc.md) §1a. The observed results
above are unchanged.

## Live macOS platform layer record (2026-12-16)

- **What landed.** The live macOS platform layer now sits behind the single FFI module
  `crates/cu-macos/src/ffi.rs` (`#![deny(unsafe_code)]` at crate level, one module-level
  `#[expect(unsafe_code, reason = "macOS platform FFI (RS-7)")]`, one unsafe operation per
  `// SAFETY:` block, `unsafe_op_in_unsafe_fn`, `clippy::undocumented_unsafe_blocks` and
  `clippy::multiple_unsafe_ops_per_block` denied). Public `cu-macos` APIs keep exposing only
  `cu-core` types and plain Rust values. The pinned direct dependencies are the already-locked
  `objc2-core-foundation =0.3.2` and `objc2-core-graphics =0.3.2`.
- **Seams exercised by the default gate.** `Permissions::status` maps the
  `AXIsProcessTrusted` / `CGPreflightScreenCaptureAccess` probes through an injectable `ProbeSeam`
  (all four combinations unit-tested); `MacApps::windows` maps `CGWindowListCopyWindowInfo` fields
  through safe helpers; `supplemental_windows` maps the AX application window list with a 0.2 s
  messaging timeout; `ObservationProvider` delegates to `LiveObservation` over injected
  `AxSeams`/`SystemAXReader` callbacks with the generic `TraversalBudget` tree walker; and
  `activate_application` passes both pid and `window_id` to an injectable activation seam whose
  default uses AX attribute writes only (no `NSApplication` activation that raises and no global
  event post). The RT18 byte-cap fix now enforces the 2 MiB attribute cap in Standard traversal
  while the 5 s deadline stays Raw-only.
- **Default gate remains TCC-free.** All new default-gate unit tests drive the safe mapping,
  errors and traversal branches through injected callbacks/probes; no test prompts for TCC, edits
  `TCC.db`, runs `tccutil`, calls `sudo`, or calls a live AX/window-server API. Real signed-bundle
  AX and Screen-Recording conformance remains **ENTRY** for the planned `tcc-integration` lane; no
  golden-host conformance run was performed or claimed in this record. *(Superseded 2026-12-28 by
  `RT163`: the `tcc-integration` lane is in `.github/workflows/ci.yml` since PR #39 (squash
  `edfed53`) and runs the live proofs as steps T2–T7; the first green lane run on `main` is
  `52227710399` (head `edfed53`, 2026-12-28), with pre-merge `workflow_dispatch` validation run
  `52222684623` (head `c9bb2b9`).)*
- **Local checks run.** No live `AXIsProcessTrusted()` or `CGPreflightScreenCaptureAccess()` check
  was run for this record. A read-only local `CGWindowListCopyWindowInfo` key-shape check was run
  with temporary Swift scripts `/tmp/cgkeys.swift` and `/tmp/cgkeys2.swift` (on-screen window keys
  are the `kCGWindow*` strings and bounds keys are `X`, `Y`, `Width`, `Height`; it returned 12
  on-screen windows on this host). It did not prompt for TCC and is recorded only as a key-shape
  check, not as a permission or conformance result.
- **Miri limitation.** The FFI decision helpers are unit-tested through injected callbacks, but the
  thin real extern bindings cannot be executed under Miri because Miri cannot call foreign
  functions; no Miri run was performed and the sweep Miri item remains outstanding.

## RE3 capture FFI note (2026-12-16)

- **What landed.** The ScreenCaptureKit capture wrappers and ImageIO/CoreGraphics C bindings
  landed in the same single unsafe module `crates/cu-macos/src/ffi.rs` (`objc2 =0.6.5` /
  `block2 =0.6.2` direct exact pins, framework links), with the same TCC-free default-gate
  posture: default-gate unit tests exercise TCC-free ImageIO JPEG encode/roundtrip and
  CoreGraphics RGBA conversion/downscale, and no test prompts for TCC or calls a live capture
  API.
- **Golden-host real-SCK conformance executed 2026-12-17 and GREEN.** Real ScreenCaptureKit/ImageIO
  capture was executed on the golden host using the signed temp bundle
  `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened
  runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices). Display (2048x857,
  `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`), subregion (320x200,
  `byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`) and window 2023 (989x646,
  `byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`) all returned `status: ok` with
  preflight ok; `codesign` confirmed `Identifier=ca.buckaway.anton-cu.harness`,
  `flags=0x10000(runtime)`, `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, valid
  on disk and satisfying the Designated Requirement. Auth-dialog masking remains proven by the
  TCC-free seam/fixture test `shot06_auth_dialog_masking` (no live auth dialog used); the
  `tcc-integration` GitHub job remains planned/not present (`O-13`). Full commands, results and
  scope are recorded in [`05-screencapturekit.md`](05-screencapturekit.md) (Phase 7 conformance
  record). *(Superseded 2026-12-28 by `RT163`: the `tcc-integration` job is in
  `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and the first green lane run on
  `main` is `52227710399` (head `edfed53`, 2026-12-28; T2 capture-conformance, T6 auth-mask; all
  required jobs success), with pre-merge `workflow_dispatch` validation run `52222684623` (head
  `c9bb2b9`); `O-13`/`OPEN-7` closed.)*

## Real-AX conformance record (RT157, 2026-12-27)

- **What landed.** Pure bounds checks in `crates/cu-macos/src/ax/conformance.rs`
  (`cu_macos::ax::conformance`; unit tests `ax::conformance::tests::test_ax_conformance_*` in the
  default gate) check a captured `AxSnapshot` and its serialized payload: tree depth <= 63
  (`MAX_DEPTH`), pagination `offset` 0..=4000 and `limit` 1..=1000 with `offset > 0` requiring a
  non-empty `snapshot_id`, serialized `nodes` count <= 4000 (`MAX_NODES`), serialized payload
  <= 8 MiB (`cu_core::uds::frame::MAX_BODY`), and the `nodes` shape per
  `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (`AxSnapshot` 0x78 bytes, `nodes` at
  +0x50, `NodeAttrs` 0xa0 bytes). Each bound returns a typed `BoundCheck` record. The runner
  `crates/cu-macos/examples/ax_conformance.rs`, driven by `scripts/ax-conformance.sh`, builds and
  launches the synthetic AppKit target `scripts/ax-target.m`, signs the temporary bundle
  `ca.buckaway.anton-cu.harness` with the G2 Developer ID Application identity and launches it
  through LaunchServices, captures one live AX tree through `MacApps` (`LiveObservation::system`
  / `ObservationProvider::capture_snapshot`), and prints only counts, depths, sizes, per-bound
  results and a status.
- **Golden-host run executed 2026-12-27 and PASS.** Command:
  `DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" scripts/ax-conformance.sh --output /tmp/ax-conformance.json`
  exited 0 with `status: ok`, `node_count: 60`, `max_depth: 6`, `payload_bytes: 4438` and every
  bound passed: `tree_depth` observed 6 (limit 63), `pagination_offset` observed 0 (0..=4000),
  `pagination_limit` observed 120 (1..=1000), `pagination_snapshot_id` observed 0 (offset 0 needs
  no snapshot id), `serialized_nodes` observed 60 (limit 4000), `payload_bytes` observed 4438
  (limit 8388608), `nodes_shape` observed 0 violations. The run printed no tree text or app data
  and used no TCC prompt, no `TCC.db` edit and no `sudo`.
- **ENTRY -> PASS.** Real-AX conformance is PASS on the golden host as of 2026-12-27. The result
  is a host-run record, not a CI run id: the `tcc-integration` GitHub job is still pending
  (`RT155`, `O-13`), and the default gate stays TCC-free, where the bounds are proven by the
  `ax::conformance::tests` unit tests. *(Superseded 2026-12-28 by `RT163`: the `tcc-integration`
  job is in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and runs this check as step
  T5; the first green lane run on `main` is `52227710399` (head `edfed53`, 2026-12-28; T0–T7 and
  all required jobs success), with pre-merge `workflow_dispatch` validation run `52222684623`
  (head `c9bb2b9`); `O-13`/`OPEN-7` closed. The 2026-12-27 golden-host host-run record above is
  preserved, and the default gate stays TCC-free.)*
