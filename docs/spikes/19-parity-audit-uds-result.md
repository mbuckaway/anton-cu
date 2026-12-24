# 19-parity-audit-uds-result

**Probe:** RE10 `RT99` — UDS/result parity audit.
**Status:** PASS — U-01…U-19 green; U-12/U-13/U-14/U-16/U-18/U-19 are ready to flip to `match`;
U-07/U-10/U-17 remain retired with their resolving RD/D-entry. No `unverified` or `mismatch` row remains
in matrices 1–4 after the row flips below.
**Run:** 2026-12-23 on the golden host (`aarch64-apple-darwin`, Rust 1.100.0, cargo-nextest).
**Evidence kind:** static and live fixtures under `fixtures/kimicu-0.7.10/` plus gate tests in the
default nextest profile.

## Commands

- `cargo nextest run --locked` — full default profile (no `-P` filter).
- `cargo nextest run --locked -E '<exact audit list>'` — the 20 tests covering U-01…U-19.
- `cargo nextest run -P unit --locked -E 'binary_id(cu-core) & test(=tools::tests::schema::sch02_list_windows)'`
- `cargo nextest run -P unit --locked -E 'binary_id(cu-core) & test(=tools::tests::schema::sch22_generic_key_set)'`
- `cargo nextest run -P unit --locked -E 'binary_id(cu-core) & test(=result::tests::res::res08_error_code_catalogue)'`
- `cargo nextest run -P functional --locked -E 'binary_id(cu-core::functional) & test(=schema::sch23_tool_descriptions)'`
- `cargo nextest run -P functional --locked -E 'binary_id(cu-core::functional) & test(=res::res05_get_app_state_shape)'`
- `cargo nextest run -P functional --locked -E 'binary_id(cu-core::functional) & test(=res::res07_select_text_echo)'`
- `cargo fmt --all -- --check`
- `cargo clippy --all-targets --locked -- -D warnings`
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`
- `cargo nextest run --locked -p cu-core -p cu-macos -p cu-service`
- `bash scripts/fixtures-verify.sh`

## Exact audit test list (quoted)

```sh
cargo nextest run --locked -E 'test(=result::tests::res::res01_okresult_field_set) | test(=result::tests::res::res02_result_semantics) | test(=result::tests::res::res08_error_code_catalogue) | test(=tools::tests::schema::sch02_list_windows) | test(=tools::tests::schema::sch22_generic_key_set) | test(=uds::handshake::tests::uds10_token_compare) | test(=res::res05_get_app_state_shape) | test(=res::res06_drag_paths_envelope) | test(=res::res07_select_text_echo) | test(=schema::sch23_tool_descriptions) | test(=uds05_send_eagain_budget) | test(=uds::uds06_response_too_large_fallback) | test(=uds::uds20_rpc_id_type_preservation) | test(=uds::uds29_wire_key_naming) | test(=mcp::mcp04_observation_state_bound) | test(=uds::uds16_deadline_gate_and_default) | test(=uds::uds21_peer_signature_gate) | test(=uds::uds23_peer_seccode_mapping) | test(=uds::uds25_approval_policy) | test(=uds::uds11_token_provenance)'
```

Result: **20 tests run, 20 passed, 4702 skipped** (nextest profile `default`).

Selector resolution (`cargo nextest list --locked`): each named selector resolves to exactly one test:

| Row | Test | Binary |
|---|---|---|
| U-01 | `uds05_send_eagain_budget` | `cu-core::functional` |
| U-02 | `uds::uds06_response_too_large_fallback` | `cu-core::functional` |
| U-03 | `uds::handshake::tests::uds10_token_compare` | `cu-core` |
| U-04 | `uds::uds11_token_provenance` | `cu-service::integration` |
| U-05 | `uds::uds16_deadline_gate_and_default` | `cu-service::functional` |
| U-06 | `uds::uds20_rpc_id_type_preservation` | `cu-core::functional` |
| U-07 | `uds::uds21_peer_signature_gate` (retired) | `cu-service::functional` |
| U-08 | `uds::uds23_peer_seccode_mapping` | `cu-service::functional` |
| U-09 | `uds::uds25_approval_policy` | `cu-service::functional` |
| U-10 | `uds::uds29_wire_key_naming` (retired) | `cu-core::functional` |
| U-11 | `mcp::mcp04_observation_state_bound` | `cu-service::functional` |
| U-12 | `tools::tests::schema::sch02_list_windows` | `cu-core` |
| U-13 | `tools::tests::schema::sch22_generic_key_set` | `cu-core` |
| U-14 | `schema::sch23_tool_descriptions` | `cu-core::functional` |
| U-15 | `result::tests::res::res01_okresult_field_set`, `res02_result_semantics` | `cu-core` |
| U-16 | `res::res05_get_app_state_shape` | `cu-core::functional` |
| U-17 | `res::res06_drag_paths_envelope` (retired) | `cu-core::functional` |
| U-18 | `res::res07_select_text_echo` | `cu-core::functional` |
| U-19 | `result::tests::res::res08_error_code_catalogue` | `cu-core` |

## Fixture hashes

```text
00d76704ccfc6fba7790c087dfa5d13e1719d7c59b6ef00df11e2d928bed0939  fixtures/kimicu-0.7.10/tools/list-windows-extra-args.json
c496d66437dd14b3d48d8797ec5dcd4628c0aae8b227e607f58839f7366657c6  fixtures/kimicu-0.7.10/tools/alias-acceptance.json
7290a1bf5b26afd713052a15a7ea9bd65dec09bc9efb6e147ee5d9af52e044b0  fixtures/kimicu-0.7.10/tools/schema-descriptions.json
a45b1ea4f5718dd1cbf3a347ae140bc9962fd18be401c38c7e1036da0ec7c142  fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json
ad52002f644cd5fe9127b750d06ab55c68c95fcd59bdb17b4e051b70c38da7b9  fixtures/kimicu-0.7.10/result/select-text-envelope.json
3c9e308daab981ff17737b1a62dce4c58bc5d6f9b799d83a271c36a33bd74045  fixtures/kimicu-0.7.10/result/error-code-catalogue.json
```

All six are present in `fixtures/kimicu-0.7.10/manifest.json`; `bash scripts/fixtures-verify.sh` exits 0
with `OK (57 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)`.

## Test authoring / red evidence

Tests were written first (RS-14). The initial run of
`cargo nextest run -P unit --locked -E 'binary_id(cu-core) & test(=tools::tests::schema::sch02_list_windows)'`
failed to compile (exit 101) with unresolved imports/fields for the new gate surfaces:
`cu-core::result::ErrorCode`, `cu-core::tools::get_app_state::{AppStateNode, BoundedScreenshot}`,
the new `GetAppStateResult` coding fields, and `cu-core::tools::description_for`. The tests then went
green against the fixture-backed implementation below.

### Fixture-backed changes and production fixes

- **U-12 `sch02_list_windows`** (`crates/cu-core/src/tools/tests.rs`): reads
  `tools/list-windows-extra-args.json`; proves the shared `get_app_state::Args` decode succeeds with
  all ten extra observation arguments plus an unknown key, returns only `pid`/`app`, and that a wrong
  typed `pid` or invalid `mode` returns `ListWindowsError::InvalidArguments` whose envelope equals the
  fixture's `{"ok":false,"windows":[],"error":"invalid window listing arguments"}`. The target already
  decoded and ignored extras; no production change was needed.
- **U-13 `sch22_generic_key_set`** (`crates/cu-core/src/tools/tests.rs`): reads
  `tools/alias-acceptance.json`; asserts the 12-key generic set equals the fixture's
  `generic_key_set` and is contained in every one of the 21 tool native key lists; asserts the 16-key
  alias map matches and normalises per fixture; records `window`, `scroll.direction` and `scroll.pages`
  as **unrecovered (null meaning, no decoded field)** and asserts the target leaves them unmapped
  (`scroll::Args` decodes them as ignored unknown keys). No production change was needed.
- **U-14 `sch23_tool_descriptions`** (`crates/cu-core/tests/functional/schema.rs`): reads the live
  `tools/schema-descriptions.json` byte oracle (F-5) and asserts all 21 exact UTF-8 description
  strings, wire order, no mojibake, and real `×`/`—`/`…`/`→` code points. **Production fix:**
  added `crates/cu-core/src/tools/descriptions.rs` (21 live strings, `lookup`), exposed
  `cu_core::tools::description_for`, and wired `crates/cu-service/src/mcp/tools.rs::entry` to serve
  `description` for known tools (recording tools and unknown names stay unchanged). The schema
  surface remains description-free; the artifact's mojibake descriptions are still excluded.
- **U-16 `res05_get_app_state_shape`** (`crates/cu-core/tests/functional/res.rs`): reads
  `result/get-app-state-subshapes.json`; asserts the 44 `GetAppStateResult` coding keys, the 14
  `AppStateNode` keys and 11 `BoundedScreenshot` keys (full and minimal optional omission), and the
  `observation_scope`/`active_surface`/`active_surface_title`/`parent_window_id`/`is_modal` shapes.
  Unrecovered value vocabularies stay `null` in the fixture and are not guessed. **Production fix:**
  added `AppStateNode` and `BoundedScreenshot` and extended `GetAppStateResult` with the recovered
  44-key shape; `into_value` serialises the same struct.
- **U-18 `res07_select_text_echo`** (NEW, `crates/cu-core/tests/functional/res.rs`): reads
  `result/select-text-envelope.json`; proves success serialises to exactly `{"ok":true}` even when the
  host returns a selected string, `selected_text` is always nil, `snapshot_id` is decoded into the
  request but never read, and the `bad args` / no-cached-snapshot / missing-text-or-range failure
  shapes match the fixture. Records the fixture's schema-promise mismatch
  (`Content selections echo selected_text.`) without copying the promise.
- **U-19 `res08_error_code_catalogue`** (NEW, `crates/cu-core/src/result/tests.rs`): reads
  `result/error-code-catalogue.json`; asserts the 19 recovered `error_code` values and round-trips
  them as JSON strings; asserts `complete=false`; asserts `ax_window_move` and `unverifiable` are
  excluded effect/status values (not catalogue error codes; `OkResult.effect` carries them); asserts
  an unknown future string remains representable via `ErrorCode::Unknown`. **Production fix:** added
  `cu-core/src/result.rs::ErrorCode` with all 19 variants, `ALL`, `as_str`, `from_wire`, and string
  serde. Existing `ObservedErrorCode` stays unchanged for compatibility with the existing input-plane
  tests.

## Retired entries confirmed (sheet acceptance #5)

- **U-07** `uds21_peer_signature_gate` — **Retired**, resolved by RD-2/Q4; source permissive default
  recorded in **D-13** (`docs/PARITY.md:632,708`). Row `uds21` is `fixed` under D-13.
- **U-10** `uds29_wire_key_naming` — **Retired**, resolved by **RD-5A** (`docs/PARITY.md:711`).
  Row `uds29` is `match`.
- **U-17** `res06_drag_paths_envelope` — **Retired**, resolved by **RD-13 (D-20)**
  (`docs/PARITY.md:639,718`). Row `res06` is `fixed` under D-20.

None was reopened; all three audit tests pass in the quoted list.

## Row flips to apply in `docs/PARITY.md` (parent docs task)

1. **Line 314 (Tools/schema `list_windows`)** — status `unverified` → `match`; contract:
   decodes `ServiceIPC.GetAppStateArgs`, reads only `pid`/`app`, silently ignores extra observation
   args and unknown JSON keys, and a decode throw returns
   `{"ok":false,"windows":[],"error":"invalid window listing arguments"}`; rationale: **U-12 closed**
   with fixture `tools/list-windows-extra-args.json` (SHA-256 `00d76704…0939`) and gate test
   `schema::sch02_list_windows` (RE10 RT99).
2. **Line 334 (Tools/alias `alias`)** — status `unverified` → `match`; contract records the 12-key
   generic set accepted by all 21 tools, `window` accepted with meaning/mapping **unrecovered (null)**,
   `scroll.direction`/`scroll.pages` native-only with meaning/mapping **unrecovered (null)**, and the
   16-entry alias map; rationale: **U-13 closed** with fixture `tools/alias-acceptance.json`
   (SHA-256 `c496d664…57c6`) and gate test `schema::sch22_generic_key_set`.
3. **Line 335 (Tools/schema `cu-core::mcp::descriptions`)** — status `unverified` → `match`;
   target_impl: `crates/cu-core/src/tools/descriptions.rs::lookup` / `tools/mod.rs::description_for`;
   `crates/cu-service/src/mcp/tools.rs::entry`; contract: MCP `tools/list` serves the live fixture's
   exact UTF-8 descriptions for all 21 tools (no mojibake); input schemas remain description-free;
   rationale: **U-14 closed** with fixture `tools/schema-descriptions.json`
   (SHA-256 `7290a1bf…44b0`) and gate test `schema::sch23_tool_descriptions`.
4. **Line 356 (Result/bespoke `get_app_state`)** — status `unverified` → `match`; target_impl
   `cu-core/src/tools/get_app_state.rs::{Result, AppStateNode, BoundedScreenshot}`; contract itemises
   the 44 coding keys, 14 `AppStateNode` fields, 11 `BoundedScreenshot` fields, and the
   `observation_scope` (`String?` @0xa0, value format unrecovered/null) and
   `active_surface`/`active_surface_title`/`parent_window_id`/`is_modal` shapes; remove
   "Node/screenshot/observation_scope sub-shapes are not itemised" and "U-16 stays open"; rationale:
   **U-16 closed** with fixture `result/get-app-state-subshapes.json`
   (SHA-256 `a45b1ea4…c142`) and gate test `res::res05_get_app_state_shape`.
5. **Line 358 (Result/bespoke `select_text`)** — status `unverified` → `match`; correct target_impl
   from the stale `cu-core/src/tools/select_text.rs::Result` to
   `cu-core/src/input/select_text.rs` + `cu-core/src/result.rs::OkResult` (the schema description's
   echo promise is a source-side mismatch, not the target contract); rationale: **U-18 closed** with
   fixture `result/select-text-envelope.json` (SHA-256 `ad52002f…a7b9`) and gate test
   `res::res07_select_text_echo`.
6. **Line 359 (Result/errors `result`)** — status `unverified` → `match`; contract: the 19 recovered
   `error_code` values (`unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`,
   `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`, `response_too_large`,
   `disconnected`, `feature_disabled`, `invalid_arguments`, `target_not_found`,
   `observer_unavailable`, `subscription_capacity`, `subscription_not_found`, `stale_window`,
   `permission_required`, `native_sheet_guard`); `ax_window_move` and `unverifiable` are
   effect/status values, not `error_code`; `complete=false` and unknown values remain strings;
   rationale: **U-19 closed** with fixture `result/error-code-catalogue.json`
   (SHA-256 `3c9e308d…4045`) and gate test `res::res08_error_code_catalogue`.
7. **Line 341 Tools/**Total**:** `28 rows · 25 match · 0 fixed · 0 mismatch · 3 unverified` →
   **`28 rows · 28 match · 0 fixed · 0 mismatch · 0 unverified`**; rationale
   `unverified = none (U-12, U-13, U-14 closed in RE10 RT99)`.
8. **Line 360 Result/**Total**:** `8 rows · 4 match · 1 fixed · 0 mismatch · 3 unverified` →
   **`8 rows · 7 match · 1 fixed · 0 mismatch · 0 unverified`**; rationale
   `unverified = none (U-16, U-18, U-19 closed in RE10 RT99); fixed = D-20`.
9. **Unverified register lines 713–715, 717, 719–720:** mark U-12, U-13, U-14, U-16, U-18, U-19
   **Closed** (RE10 RT99, 2026-12-23) with their fixture + gate test, e.g.
   `| U-12 | \`sch02_list_windows\` | **Closed** — resolved by \`tools/list-windows-extra-args.json\` and gate test \`-P unit: schema::sch02_list_windows\` (RE10 RT99, 2026-12-23) | ... | ... |`
   Keep U-07/U-10/U-17 retired lines unchanged.
10. **Gate summary lines 569–602:**
    - Line 569: `138 \`match\` · 28 \`fixed\` · 0 \`mismatch\` · 11 \`unverified\`` →
      **`144 \`match\` · 28 \`fixed\` · 0 \`mismatch\` · 5 \`unverified\`**; update the following prose
      from "the 11 unverified rows (the remaining tools, result and input)" to "the 5 unverified
      rows (the remaining input rows)" and note the six closures.
    - Table matrix 3 (line 594): `28 | 25 | 0 | 0 | 3` → **`28 | 28 | 0 | 0 | 0`**.
    - Table matrix 4 (line 595): `8 | 4 | 1 | 0 | 3` → **`8 | 7 | 1 | 0 | 0`**.
    - Table Total (line 602): `177 | 138 | 28 | 0 | 11` → **`177 | 144 | 28 | 0 | 5`**.
11. **ID integrity lines 927–936 and 951–954:** update "thirteen retired (unchanged) + thirty-six
    closed (30 numbered + 6 addenda)" to **42 closed total: 36 numbered closed
    (30 prior + U-12, U-13, U-14, U-16, U-18, U-19) plus 6 addenda**; change the active numbered
    list from 11 entries (`U-12…U-19` included) to the remaining 5: `U-31`, `U-33`, `U-51`, `U-52`,
    `U-53`; update the completeness count string accordingly (60 U = 13 retired + 42 closed + 5
    active).

## Restated matrices 1–4 (after the flips)

| # | Matrix | Rows | match | fixed | mismatch | unverified |
|---|---|---:|---:|---:|---:|---:|
| 1 | UDS control plane | 36 | 24 | 12 | 0 | 0 |
| 2 | MCP stdio front-end | 7 | 5 | 2 | 0 | 0 |
| 3 | Tool schemas and alias map | 28 | 28 | 0 | 0 | 0 |
| 4 | Result envelope | 8 | 7 | 1 | 0 | 0 |

Matrices 1–4 total: **79 rows · 64 match · 15 fixed · 0 mismatch · 0 unverified**
(36+7+28+8 = 79; 24+5+28+7 = 64; 12+2+0+1 = 15).

Overall gate summary after the six flips: **177 rows · 144 `match` · 28 `fixed` · 0 `mismatch` ·
5 `unverified`** (the five remaining input rows U-31, U-33, U-51, U-52, U-53).
Arithmetic: 144 + 28 + 5 = 177. Previously 138 + 28 + 11 = 177; six unverified → match.

**Closing note (2026-12-24):** the `5 unverified` line above was the intermediate state after RT99;
the final RE10 gate summary after RT99–RT103 and RT146 is 144 `match` · 33 `fixed` ·
0 `mismatch` · 0 `unverified` (177 rows, 57 fixtures).

## Validation results

- `cargo fmt --all -- --check` — PASS.
- `cargo clippy --all-targets --locked -- -D warnings` — PASS (only the pre-existing `cu-macos`
  `toml_edit` semver-metadata manifest warning).
- `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked` — PASS.
- `cargo nextest run --locked -p cu-core -p cu-macos -p cu-service` — **4722 tests run, 4722 passed,
  0 skipped**. An earlier parallel plain `cargo nextest run --locked` hit a transient failure in
  `up::up09_tcc_reidentity` (cu-service integration); the test passed alone and the full run passed on
  repeat.
- `bash scripts/fixtures-verify.sh` — exit 0 (`OK (57 fixtures ...)`).

## Caveats

- **U-13** leaves `window`, `scroll.direction` and `scroll.pages` meaning/mapping **unrecovered**
  (`null` in the fixture); the target asserts acceptance and non-mapping without guessing semantics.
- **U-19** records `complete=false`: the 19-value enum is the recovered set, not a proven exhaustive
  catalogue; `ErrorCode::Unknown(String)` keeps unknown wire strings representable, and
  `ax_window_move`/`unverifiable` are asserted as effect/status values rather than `error_code`.
- **U-16** leaves `observation_scope` value format and `active_surface_payload` value vocabulary
  **unrecovered** (`null`); the test asserts only the recovered field shapes and types.
- **U-14** description bytes come from the live `tools/list` fixture, never from the mojibake
  `artifacts/tool-schemas.json` descriptions; the artifact exclusion check stays green.
- `docs/PARITY.md` was not edited by this task; the row/summary edits above are handed to the parent
  docs task.
