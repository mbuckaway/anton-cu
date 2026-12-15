# 17-observation-plane

**Probe:** RE2 — Phase-2 observation-plane conformance record (`RT28`; `ax01`–`ax19`; `U-20`–`U-25`;
RT17A `U-50A`–`U-50F`).
**Status:** PASS for the default gate — every `ax01`–`ax19`, `uds34`–`uds36` and `sch26`–`sch28` row
is `match` in `docs/PARITY.md`, backed by committed fixtures and default-run tests. The golden-host
ENTRY/bootstrap record is below; real-AX conformance remains ENTRY for the `tcc-integration` lane
and is not a GitHub CI job, not a CI gate pass; the
`ax18`/`U-25` and system-state live probes returned `feature_disabled` from the 0.7.10 service, so
their fixtures record static evidence plus the unresolved fields.
**Run:** 2026-12-14 on the golden host (macOS 27.3, build 26C60, arm64).
**Evidence kind:** default-gate tests over the `cu-core` platform seam, the `test-platform` fake and
the injected `MockClock` (TCC-independent); committed fixtures under `fixtures/kimicu-0.7.10/`
verified by `scripts/fixtures-verify.sh` (30 fixtures); plus the golden-host signing/Accessibility
entry record.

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
| `ax09_render_node_page` | `fixtures/kimicu-0.7.10/ax/render-node-page.json` | `-P unit: ax::ax09_render_node_page` | `match` |
| `ax10_chromium_flags` | — (fake provider) | `-P functional: ax::ax10_chromium_flags` | `match` |
| `ax11_snapshot_store_pinning` | — (in-memory store) | `-P functional: ax::ax11_snapshot_store_pinning` | `match` |
| `ax12_snapshot_payload_layout` | `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` | `-P integration: ax::ax12_snapshot_payload_layout` | `match` (`U-22` closed) |
| `ax13_publish_invalidate` | — (in-memory store) | `-P functional: ax::ax13_publish_invalidate` | `match` |
| `ax14_page_lease_order` | — (in-memory store + injected clock) | `-P functional: ax::ax14_page_lease_order` | `match` |
| `ax15_page_failure_strings` | `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` | `-P functional: ax::ax15_page_failure_strings` | `match` (`U-23` closed) |
| `ax16_page_limit_validation` | `fixtures/kimicu-0.7.10/ax/readpage-limit.json` | `-P functional: ax::ax16_page_limit_validation` | `match` (`U-24` closed) |
| `ax17_binding_and_page_args` | — (unit) | `-P unit: ax::ax17_binding_and_page_args` | `match` |
| `ax18_image_mode_publish` | `fixtures/kimicu-0.7.10/ax/image-mode-publish.json` | `-P functional: ax::ax18_image_mode_publish` | `match` (`U-25` closed for the proven skip/no-publish contract) |
| `ax19_capture_cap_and_extras` | — (fake provider + injected clock) | `-P integration: ax::ax19_capture_cap_and_extras` | `match` |

`ax/render-app-state.json` and `ax/render-node-page.json` were captured 2026-12-14 from the 0.7.10
`__cstring` pool and the recovered render rules with synthetic input/expected output (R-1 resolved);
the renderer tests byte-compare those cases. `res::res03_list_envelopes` also landed in
`crates/cu-core/src/tools/tests.rs` (row `res03` remains `match`).

## `U-20`–`U-25` closures

| U | Row | Fixture | What the fixture pins | Gate test |
|---|---|---|---|---|
| `U-20` | `ax02_depth_bound` | `fixtures/kimicu-0.7.10/ax/depth-bound.json` | `AXTree.dump@0x100038470` caps depth with `adds x9, depth, #1; cmp x9, #0x3f; b.gt` (`#0x3f` = 63) and nodes with `cmp #0xf9f` (4,000); RD-5 selects 63 and the binary agrees. | `-P functional: ax::ax02_depth_bound` |
| `U-21` | `ax06_live_provider_timeout` | `fixtures/kimicu-0.7.10/ax/liveax-timeout.json` | `AXTree.LiveAXProvider.attrs` has no `AXUIElementSetMessagingTimeout` call/import and no `0x3e4ccccd` (0.2f) immediate; contrasting `MacCapture.SystemAXReader.read` sets 0.2f (`0x3e4ccccd`) at `0x1000f7684` before reads. | `-P functional: ax::ax06_live_provider_timeout` |
| `U-22` | `ax12_snapshot_payload_layout` | `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` | `AxSnapshot.nodes` getter `@0x10005a860` loads `[x20, #0x50]` and modify `@0x10005a890` adds `#0x50`; `NodeAttrs` is `0xa0` bytes; `Entry` remains `0x98`; `PageLease` at `+0xa0` is a separate observation-state field. | `-P integration: ax::ax12_snapshot_payload_layout` |
| `U-23` | `ax15_page_failure_strings` | `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` | The six page-failure strings byte-exact in the 0.7.10 `__cstring` pool with lengths 85/54/70/88/35/88 and the eight-step `readPage` check order (`ttl_seconds` 60.0, `0x404e000000000000`). | `-P functional: ax::ax15_page_failure_strings` |
| `U-24` | `ax16_page_limit_validation` | `fixtures/kimicu-0.7.10/ax/readpage-limit.json` | `AXPageRequest.error` rejects `limit` outside 1..1000 (including `limit=0`) with the 32-byte `limit must be between 1 and 1000`; absent `limit` skips the check and the schema default is 120; `readPage` never reads `limit` and validates only the offset bound; `renderNodePage` clamps (`dropFirst`/`prefix`) and returns empty for `limit == 0` or `offset >= count`; negatives trap. | `-P functional: ax::ax16_page_limit_validation` |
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
  test asserts the proven part only.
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
  items.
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
  bootstrap/grant facts and claims no host conformance run.
- **Review note (user-requested).** Long-term the Anton-CU app must use a more fine-grained
  permission set (macOS 27.3 Choose Apps / per-app scoping) instead of Bypass System Protections,
  because that setting is extremely broad. This needs review before the app relies on the global
  override. *(Superseded by the 2026-12-15 resolution note below: resolved by `RD-21`/`RD-22` —
  the supported path is per-app **Choose App** scoping for the signed Anton-CU app; Bypass System
  Protections is a recorded test-host fact only and never a product path.)*

## Verification commands

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (30 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)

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
