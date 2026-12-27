# 20-parity-audit-observation-screenshot

**Probe:** RE10 `RT100` — Observation/screenshot parity audit (`U-20`…`U-28`, matrices 5 and 6, RT146 limitation closures).
**Status:** PASS — all matrix-5 and matrix-6 gate tests are green, the fixture-backed depth/offset assertions read fixture bytes, RT146's four limitation closures are present and green, and matrices 5–6 reconcile with `docs/PARITY.md` §Gate summary.
**Run:** 2026-12-23 on branch `topic/re10-parity-hardening`.
**Evidence kind:** committed fixtures (hashed below and verified against `manifest.json`), the pinned 0.7.10 recovery notes, and fresh default-profile nextest runs.

## Commands and results

| Command | Result |
|---|---|
| `cargo nextest list --locked` | Discovery of the exact gate-test names |
| `cargo nextest run --locked -E 'test(/^ax::ax(01_capture_budgets\|02_depth_bound\|03_truncation_reasons\|04_attribute_semantics\|05_system_reader_timeout\|06_live_provider_timeout\|07_render_header\|08_render_flags_bounds_windows\|09_render_node_page\|10_chromium_flags\|11_snapshot_store_pinning\|12_snapshot_payload_layout\|13_publish_invalidate\|14_page_lease_order\|15_page_failure_strings\|16_page_limit_validation\|17_binding_and_page_args\|18_image_mode_publish\|19_capture_cap_and_extras\|28_scaling_4000_boundary_truncates_once_and_renders_reason)$\|^shot::shot(01_permission_preflight\|02_capture_modes\|03_shareable_content\|04_geometry_and_crop_errors\|05_stream_configuration\|06_auth_dialog_masking\|07_jpeg_detail\|08_pixel_payload\|09_top_level_attachment\|10_per_window_attachment\|11_attachment_sha256\|12_response_cap\|13_lease_pool)$\|test_ax_scaling_bounds_match_the_depth_and_payload_fixtures/)'` | PASS — 26 tests run, 26 passed, 4696 skipped |
| `cargo nextest run --locked -E 'test(/::(ax::ax(03_truncation_reasons\|07_render_header\|08_render_flags_bounds_windows\|09_render_node_page\|17_binding_and_page_args)\|shot::shot(09_top_level_attachment\|10_per_window_attachment\|11_attachment_sha256))$/)'` | PASS — 8 tests run, 8 passed, 4714 skipped |
| `cargo nextest run --locked -E 'test(/(test_apps_(merge_sorts_by_localized_case_insensitive_name\|merge_sorts_by_name_case_insensitive\|running_apps_from_keeps_accessory_app_with_window\|running_apps_from_drops_accessory_app_without_window\|running_apps_from_filters_and_maps_entries\|is_targetable_accepts_an_accessory_app_with_a_window\|is_targetable_rejects_an_accessory_app_without_window)\|test_get_window_state_encode_error_returns_29_byte_error\|test_get_window_state_encode_error_debug_and_display\|test_get_window_state_encode_observation_args_rejects_unserializable_value\|test_screenshot_bounded_screenshot_fixture_matches_field_layout\|test_screenshot_bounded_screenshot_wire_shape_matches_fixture\|test_system_geometry_from_parts_maps_sorts_and_skips_incomplete_windows\|test_system_capture_cache_reuses_content_for_same_geometry\|test_system_capture_cache_refreshes_on_geometry_mismatch\|test_system_capture_cache_evicts_on_ttl\|test_system_capture_cache_propagates_load_error\|test_system_capture_path_uses_the_geometry_validated_cache)$/)'` | PASS — 17 tests run, 17 passed, 4705 skipped |
| `cargo nextest run --locked -E 'test(/shot::shot13_lease_pool$/)'` | PASS — 1 test run, 1 passed, 4721 skipped (after fixture-backed tick assertion) |
| `bash scripts/fixtures-verify.sh` | PASS — 57 fixtures verified, runtime 0.7.10 |
| `cargo fmt --all -- --check` | PASS — no formatting difference |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS — no lint error (the pre-existing `cu-macos` manifest semver-metadata warning remains) |
| `cargo nextest run --locked -p cu-core -p cu-macos -p cu-service` | PASS — 4722 tests passed, 0 skipped |

The two audit commands cover the 32 matrix-5/matrix-6 gate tests plus the two extra
`ax` scaling-boundary tests (`ax28_scaling_4000_boundary_truncates_once_and_renders_reason` and
`test_ax_scaling_bounds_match_the_depth_and_payload_fixtures`) = 34 tests, all green.

## Exact quoted audit test list

Matrix 5 — Observation and accessibility (19 rows, 19 tests):

1. `cu-macos::integration ax::ax01_capture_budgets`
2. `cu-macos::functional ax::ax02_depth_bound`
3. `cu-core observation::truncation::tests::ax::ax03_truncation_reasons`
4. `cu-macos::functional ax::ax04_attribute_semantics`
5. `cu-macos::functional ax::ax05_system_reader_timeout`
6. `cu-macos::functional ax::ax06_live_provider_timeout`
7. `cu-core observation::render::tests::ax::ax07_render_header`
8. `cu-core observation::render::tests::ax::ax08_render_flags_bounds_windows`
9. `cu-core observation::render::tests::ax::ax09_render_node_page`
10. `cu-macos::functional ax::ax10_chromium_flags`
11. `cu-core::functional ax::ax11_snapshot_store_pinning`
12. `cu-core::integration ax::ax12_snapshot_payload_layout`
13. `cu-core::functional ax::ax13_publish_invalidate`
14. `cu-core::functional ax::ax14_page_lease_order`
15. `cu-core::functional ax::ax15_page_failure_strings`
16. `cu-core::functional ax::ax16_page_limit_validation`
17. `cu-core observation::page::tests::ax::ax17_binding_and_page_args`
18. `cu-macos::functional ax::ax18_image_mode_publish`
19. `cu-macos::integration ax::ax19_capture_cap_and_extras`

Matrix 6 — Screenshots and attachments (13 rows, 13 tests):

1. `cu-macos::integration shot::shot01_permission_preflight`
2. `cu-macos::functional shot::shot02_capture_modes`
3. `cu-macos::functional shot::shot03_shareable_content`
4. `cu-macos::functional shot::shot04_geometry_and_crop_errors`
5. `cu-macos::functional shot::shot05_stream_configuration`
6. `cu-macos::integration shot::shot06_auth_dialog_masking`
7. `cu-macos::functional shot::shot07_jpeg_detail`
8. `cu-macos::functional shot::shot08_pixel_payload`
9. `cu-core attachment::tests::shot::shot09_top_level_attachment`
10. `cu-core attachment::tests::shot::shot10_per_window_attachment`
11. `cu-core attachment::tests::shot::shot11_attachment_sha256`
12. `cu-core::integration shot::shot12_response_cap`
13. `cu-macos::integration shot::shot13_lease_pool`

Extra scaling evidence (2 tests):

- `cu-core::integration ax::ax28_scaling_4000_boundary_truncates_once_and_renders_reason`
- `cu-core::integration ax::test_ax_scaling_bounds_match_the_depth_and_payload_fixtures`

## U-20…U-28 disposition

| ID | Row / gate test | Fixture | Result |
|---|---|---|---|
| U-20 | `ax02_depth_bound` (+ `test_ax_scaling_bounds_match_the_depth_and_payload_fixtures`) | `ax/depth-bound.json` | `match` — depth 63 and node cap 4000 fixture-backed |
| U-21 | `ax06_live_provider_timeout` | `ax/liveax-timeout.json` | `match` — live provider has no timeout call/0.2f immediate; system reader sets 0x3e4ccccd |
| U-22 | `ax12_snapshot_payload_layout` | `ax/snapshot-payload-layout.json` | `match` — nodes offset +0x50, `NodeAttrs` 0xa0, `Entry` 0x98, page lease 0xa0, action target 0x10 parsed from fixture |
| U-23 | `ax15_page_failure_strings` | `ax/page-failure-strings.json` | `match` — six failure strings and lengths 85/54/70/88/35/88 read from fixture; eight-step check order |
| U-24 | `ax16_page_limit_validation` | `ax/readpage-limit.json` | `fixed` (D-23 / RD-23) — limit 1..1000 and default 120 fixture-backed; typed negative offset/limit errors replace the source trap |
| U-25 | `ax18_image_mode_publish` | `ax/image-mode-publish.json` | `match` on the proven skip/no-publish contract — `mode=image` skips AX capture, publish and cache; prior-snapshot/index usability remains `null` behind `feature_disabled` |
| U-26 | `shot07_jpeg_detail` | `screenshots/jpeg-encode.json` | `match` — 2048/1536 caps, quality 0.8 with −0.2 retry, 921,600 B budget, ImageIO calls and imports read from fixture |
| U-27 | `shot08_pixel_payload` | `screenshots/pixel-payload.json` | `match` — `Data.base64EncodedString(options: [])` site at `0x1003f6410`, `isBlank` stddev < 1.5 |
| U-28 | `shot13_lease_pool` | `screenshots/lease-pool.json` | `match` — idle 30.0 s, deadline now+30, sweep keeps now < deadline, 1 s maintenance tick, maximumEntries 4 |

## Fixture hashes

Every listed hash was recomputed from the file bytes and compared with
`fixtures/kimicu-0.7.10/manifest.json` (all OK); `scripts/fixtures-verify.sh` also exits 0
(57 fixtures).

| Fixture | SHA-256 |
|---|---|
| `ax/depth-bound.json` | `0a2cbd7e89f6fb37e6979fa65b55a8dd6d907186d427a6fe012f3eae15974f2c` |
| `ax/image-mode-publish.json` | `560989c9bd66b9f76ed11794e0eed6b199a7cea146928d82588dd2a723ffc97f` |
| `ax/liveax-timeout.json` | `9b3340978075ba023a8ea0b7b21d7112aef8d5238bdd40e3cf40f3a26e443ae0` |
| `ax/page-failure-strings.json` | `2fc0d011d80e95dc4c7f1bb9d4ef1e2998bf364003823418ade4bc946d4d79c9` |
| `ax/readpage-limit.json` | `61cb64bc07ea4a8180f23014c85e4a01dae0af8195635d2d9b4b5a29e02ee7f5` |
| `ax/render-app-state.json` | `27d8ad29e4136e94f8d1ecc62ae6d6bcff13cae53a7ccb9438cf57115ad23dc9` |
| `ax/render-node-page.json` | `2b624aa399cd0e0b94a8b0bc54365c5fc0867fa72eedee655dae9794f0614207` |
| `ax/snapshot-payload-layout.json` | `3aabc7816f26d5a087708adc0c38e263fb4f62110cd2a68d36e6fa0dd5d4e883` |
| `ax/scaling-4000.json` | `fac2add98b4bf63bb1c466ad21c25d7089838c7e989a6ae2a2163e861d8eb128` |
| `screenshots/jpeg-encode.json` | `ea73354a3e4291cd004df754c56ddf3d020866ad0b6d96764d901b287e5cf25c` |
| `screenshots/lease-pool.json` | `f738f3f3444c7dcc3abd7a02008be55d15157fb8f0c545b0119fc71f17a3219e` |
| `screenshots/pixel-payload.json` | `ac3d7ba59ec0570aeba6db228c0e005ffc634eb6a2fb5e5118fb8f56d53247b1` |
| `result/get-app-state-subshapes.json` | `a45b1ea4f5718dd1cbf3a347ae140bc9962fd18be401c38c7e1036da0ec7c142` |

## Fixture-backed depth and payload assertions

- **Depth (one-level difference fails).** `ax::ax02_depth_bound` reads
  `fixtures/kimicu-0.7.10/ax/depth-bound.json` and asserts the fixture contains
  `"max_depth": 63` and `"max_nodes": 4000` plus the recovered `#0x3f` / `#0xf9f`
  compare immediates, then equates `MAX_DEPTH`, `MAX_NODES` and `CaptureBounds::default()`
  to 63 / 4000 and asserts `depth_allowed(63)` and `!depth_allowed(64)`.
  `ax::test_ax_scaling_bounds_match_the_depth_and_payload_fixtures` parses
  `observed.max_depth` and `observed.max_nodes` from the same fixture and compares them
  with `MAX_DEPTH` / `MAX_NODES`. A fixture value of 64 fails both tests.
- **Payload layout offset (offset difference fails).** `ax::ax12_snapshot_payload_layout`
  parses `observed.nodes_offset`, `node_attrs_size`, `page_lease_offset` and
  `action_target_offset` from `ax/snapshot-payload-layout.json` with `parse_hex`, then
  asserts `parse_hex(nodes_offset) == 0x50 == NODES_OFFSET`, the getter/modify `#0x50`
  evidence, `node_attrs_size == 0xa0`, `action_target_offset == 0x10`, and
  `page_lease_offset` starts with `0xa0`. A fixture offset of `0x58` fails the equality
  between the parsed fixture offset and `NODES_OFFSET`. Both tests read fixture bytes;
  neither copies a fixture constant only into a comment.
- **Test-only strengthening (shot13).** `shot13_lease_pool` previously asserted
  `MAINTENANCE_TICK_MS == 1_000` without reading the tick from the fixture. It now first
  asserts that `observed.reuse_and_expiry.maintenance_loop` contains
  `sleeps 1_000_000_000 ns (1 s) per tick`, then asserts the constant. No production code
  changed; the test passes alone (`1 passed`) and the full suite is green. A fixture tick
  other than 1 s now fails the assertion.

## RT146 — four `match`-row limitation closures

| Limitation | Closure | Tests (all green) |
|---|---|---|
| `list_apps` accessory-app window-pid filter and localized case-insensitive sort | `RunningAppView` now carries `accessory`; `running_window_pids()` reads `CGWindowListCopyWindowInfo` owner pids; `is_targetable` keeps accessory apps only when they own a window; `merge_apps` sorts with `NSString::localizedCaseInsensitiveCompare` and breaks ties by bundle id | `test_apps_running_apps_from_keeps_accessory_app_with_window`, `test_apps_running_apps_from_drops_accessory_app_without_window`, `test_apps_running_apps_from_filters_and_maps_entries`, `test_apps_is_targetable_accepts_an_accessory_app_with_a_window`, `test_apps_is_targetable_rejects_an_accessory_app_without_window`, `test_apps_merge_sorts_by_name_case_insensitive`, `test_apps_merge_sorts_by_localized_case_insensitive_name` |
| `get_window_state` `ERROR_ENCODE` fallible branch | `encode_observation_args` is a fallible production path (`serde_json::to_vec(...).map_err(|_| EncodeError)`); `run` delegates through `run_with_encoder(context, args, encode_observation_args)`; a failed encode returns `GetAppStateResult::failure(ERROR_ENCODE)` (29 bytes) before the observation engine runs | `test_get_window_state_encode_error_returns_29_byte_error`, `test_get_window_state_encode_error_debug_and_display`, `test_get_window_state_encode_observation_args_rejects_unserializable_value` |
| `ShareableContentCache` wiring | `capture::system::capture` now resolves content through a thread-local `GeometryValidatedCache<SystemShareableContent, ShareableContentGeometry>` via `with_cached_content` and `system_geometry()` (on-screen windows + online displays), replacing the direct `fetch_shareable_content()` call; `ShareableContentCache` remains the public wrapper with `current_geometry` | `test_system_geometry_from_parts_maps_sorts_and_skips_incomplete_windows`, `test_system_capture_cache_reuses_content_for_same_geometry`, `test_system_capture_cache_refreshes_on_geometry_mismatch`, `test_system_capture_cache_evicts_on_ttl`, `test_system_capture_cache_propagates_load_error`, `test_system_capture_path_uses_the_geometry_validated_cache` |
| `BoundedScreenshot` internal layout re-verification | `test_screenshot_bounded_screenshot_fixture_matches_field_layout` matches the fixture's 11 coding keys, field types, optionality, offsets (`0x00`…`0x60`) and encodings; `test_screenshot_bounded_screenshot_wire_shape_matches_fixture` round-trips the wire shape and omits nil optionals | `test_screenshot_bounded_screenshot_fixture_matches_field_layout`, `test_screenshot_bounded_screenshot_wire_shape_matches_fixture` |

## Matrix 5–6 restatement

| Matrix | Rows | match | fixed | mismatch | unverified |
|---|---:|---:|---:|---:|---:|
| 5 — Observation / accessibility | 19 | 17 | 2 | 0 | 0 |
| 6 — Screenshots / attachments | 13 | 12 | 1 | 0 | 0 |
| **5–6 combined** | **32** | **29** | **3** | **0** | **0** |

The fixed rows are `ax09` and `ax16` (D-23 / RD-23) in matrix 5, and `shot11` (D-19 / RD-12)
in matrix 6. These totals reconcile with `docs/PARITY.md` §Gate summary rows 5 and 6
(19 → 17/2/0/0 and 13 → 12/1/0/0); the §Gate summary grand total remains
177 rows · 138 `match` · 28 `fixed` · 0 `mismatch` · 11 `unverified`, with no change to
matrices 5 and 6.

**Closing note (2026-12-24):** the `11 unverified` figure above is the pre-hardening snapshot; the
final RE10 gate summary is 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified` (177 rows,
57 fixtures).

## Documented limitations and residual

- **`ax18` prior-snapshot/index usability.** The live probe returned `feature_disabled`;
  `ax/image-mode-publish.json` records
  `mode_image_leaves_prior_snapshot_or_index_usable: null` (no guess). The `match` contract
  is the proven part: `mode=image` skips AX capture and does not publish a snapshot or
  register a cached index. Limitation recorded in `docs/spikes/17-observation-plane.md`
  §Runtime-probe limitations.
- **Live masked-auth-dialog proof.** `shot06_auth_dialog_masking` exercises the masking logic
  with constructed windows in the integration tier; the live masked-auth-dialog proof is
  owned by the `tcc-integration` lane (matrix 6 rationale).
- **`screenshots_for` `CaptureError` swallowing.** Remains an RE3 follow-up owned limitation
  per matrix 6 rationale.
  **Superseded 2026-12-27 by RE12 `RT151` (RD-35 / D-38):** `screenshots_for` now returns
  `Result::failure(error.to_string())` for a primary or extra-window `CaptureError`; the
  limitation above is historical.
- **Shot/query cache wired.** The geometry-validated capture cache is now on the capture path
  (RT146); the pre-RT146 "not wired" limitation no longer applies in code.
- **PARITY wording discrepancy (report only; `docs/PARITY.md` not edited).** The matrix
  rationales at `docs/PARITY.md:313` (list_apps), `:318` (get_window_state), `:407`
  (Shot/query), `:412` (Shot/result) and `:418` (Shot total) still carry the pre-RT146
  "owner: RE10 parity audit" limitation text (`to_lowercase()` sort, `#[cfg(test)]`-only
  `ERROR_ENCODE`, cache not wired, layout not re-verified). The code and tests above close
  those four limitations; the rationales need a docs-writer/PARITY follow-up.
  **Reconciliation (2026-12-26):** the follow-up landed under RE10 `RT146`; those rationales now carry
  the closure text at `docs/PARITY.md:315` (list_apps), `:320` (get_window_state), `:409`
  (Shot/query), `:414` (Shot/result) and `:420` (Shot total), and the gate summary at
  `docs/PARITY.md:67` records the closure. The pre-RT146 wording above is retained as the historical
  note.

## Not run by this task

Unit coverage sweep (`cargo llvm-cov` and the 90/90 gate), the category/doctest audits,
`cargo deny`, `cargo machete`, `cargo hack`, `cargo semver-checks`, Miri/sanitizers,
mutation testing, the reproducible-build check, scaling (`cargo bench`) and the advisory LCS
remain for the plan-owned sweep.
