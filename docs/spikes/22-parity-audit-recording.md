# 22-parity-audit-recording

**Probe:** RE10 `RT102` — Recording parity audit (`U-37`…`U-42`, matrix 8, privacy negatives).
**Status:** PASS — the six named gate tests and the matrix-8 Rust gate tests are green, the disposition map is read as raw bytes (not an ordinal), the private-browsing/redaction/secure-input fixtures and production-pipeline tests prove privacy end-to-end, the recording fixtures are synthetic/static only, and matrix 8 reconciles with `docs/PARITY.md` §Gate summary.
**Run:** 2026-12-23 on branch `topic/re10-parity-hardening`.
**Evidence kind:** committed recording fixtures (hashed below and verified against `manifest.json`), the pinned 0.7.10 recovery notes (RD-17/B-8), and fresh default-profile nextest runs.

## Commands and results

| Command | Result |
|---|---|
| `cargo nextest list --locked` | Discovery of the exact gate-test names after RT137's selector corrections |
| `cargo nextest run --locked -E 'test(/(^|::)(rec03_normalizer_windows\|rec05_event_kind_literals\|rec07_disposition_order\|rec08_private_browsing_and_surfaces\|rec09_redactor_rules\|rec10_secure_input_payload)$/)'` | PASS — 6 tests run, 6 passed, 4716 skipped |
| `cargo nextest run --locked -E 'test(/(^|::)(rec01_event_tap_recorder\|rec02_ax_observer_and_tree_diff\|rec03_normalizer_windows\|rec04_recorded_event_and_persisted_row\|rec05_event_kind_literals\|rec06_filter_fields\|rec07_disposition_order\|rec08_private_browsing_and_surfaces\|rec09_redactor_rules\|rec10_secure_input_payload\|rec11_session_lock_and_recovery\|rec12_jsonl_store\|rec13_storage_root_anton_cu\|rec14_time_limit_1800\|rec16_service_consent\|rec17_action_journal_filename\|rec18_task_attribution\|test_recording_pipeline_secure_probe_mismatch_strips_keyboard_text\|test_recording_pipeline_private_browsing_window_is_suppressed\|test_recording_pipeline_redactor_redacts_text_on_write\|test_recording_pipeline_secure_input_key_down_strips_text\|test_recording_pipeline_secure_probe_owner_none_preserves_keyboard_text)$/)'` | PASS — 22 tests run, 22 passed, 4700 skipped |
| `bash scripts/fixtures-verify.sh` | PASS — 57 fixtures verified, runtime 0.7.10 |
| `cargo fmt --all -- --check` | PASS — no formatting difference |
| `cargo clippy --all-targets --locked -- -D warnings` | PASS — no lint error (the pre-existing `cu-macos` manifest semver-metadata warning remains) |
| `cargo nextest run --locked -p cu-core -p cu-macos -p cu-service` | PASS — 4722 tests passed, 0 skipped |

## Exact quoted audit test list

`U-37`…`U-42` (6 named gate tests):

1. `cu-core::functional rec::rec03_normalizer_windows` (U-37, `recording/normalizer-tuning.json`)
2. `cu-core record::event::tests::rec05_event_kind_literals` (U-38, `recording/event-kinds.json`)
3. `cu-core record::filter::tests::rec07_disposition_order` (U-39, `recording/disposition-map.json`)
4. `cu-core record::filter::tests::rec08_private_browsing_and_surfaces` (U-40, `recording/filter-defaults.json`)
5. `cu-core record::redact::tests::rec09_redactor_rules` (U-41, `recording/redactor.json`)
6. `cu-core::functional rec::rec10_secure_input_payload` (U-42, `recording/secure-input.json`)

Full matrix-8 Rust audit list (17 matrix rows + 5 production privacy-pipeline tests = 22 tests):

1. `cu-macos::integration rec::rec01_event_tap_recorder`
2. `cu-macos::integration rec::rec02_ax_observer_and_tree_diff`
3. `cu-core::functional rec::rec03_normalizer_windows`
4. `cu-core record::event::tests::rec04_recorded_event_and_persisted_row`
5. `cu-core record::event::tests::rec05_event_kind_literals`
6. `cu-core record::filter::tests::rec06_filter_fields`
7. `cu-core record::filter::tests::rec07_disposition_order`
8. `cu-core record::filter::tests::rec08_private_browsing_and_surfaces`
9. `cu-core record::redact::tests::rec09_redactor_rules`
10. `cu-core::functional rec::rec10_secure_input_payload`
11. `cu-service::integration rec::rec11_session_lock_and_recovery`
12. `cu-core::functional rec::rec12_jsonl_store`
13. `cu-core record::store::tests::rec13_storage_root_anton_cu`
14. `cu-service::integration rec::rec14_time_limit_1800`
15. `cu-service::functional rec::rec16_service_consent`
16. `cu-service::functional rec::rec17_action_journal_filename`
17. `cu-service::integration rec::rec18_task_attribution`
18. `cu-service recording::tests::test_recording_pipeline_private_browsing_window_is_suppressed`
19. `cu-service recording::tests::test_recording_pipeline_redactor_redacts_text_on_write`
20. `cu-service recording::tests::test_recording_pipeline_secure_probe_mismatch_strips_keyboard_text`
21. `cu-service recording::tests::test_recording_pipeline_secure_input_key_down_strips_text`
22. `cu-service recording::tests::test_recording_pipeline_secure_probe_owner_none_preserves_keyboard_text`

`rec15` (`Rec/hud`) is the Swift `rec15_hud_controls` / `ui06_recording_hud_route` row and is
not part of the Rust audit list.

## Fixture hashes

Every listed hash was recomputed from the file bytes and compared with
`fixtures/kimicu-0.7.10/manifest.json` (all OK); `scripts/fixtures-verify.sh` also exits 0
(57 fixtures).

| Fixture | SHA-256 |
|---|---|
| `recording/normalizer-tuning.json` | `836531ac9f29a47d9817e8cb30b5bf9544d3c9917a04ccb2fcf8eee14e8c7081` |
| `recording/event-kinds.json` | `1b4ae1eb71e25c3bf06259488845168b042fc74859554f9736c5117a9f84d9fe` |
| `recording/disposition-map.json` | `3016de35862cc2938f9e3bb2d328b65680b8c7242171632a9e6a66d24fbcedfd` |
| `recording/filter-defaults.json` | `ff06cedb11d50915f72def84787a69f204b6b52fda1f8883cc6ef8fda7d14492` |
| `recording/redactor.json` | `a7925f8257f3826ed62f07f5ffd643050eaa533b48286b1b60d81b6b5d13ddf4` |
| `recording/secure-input.json` | `d6f50a4f2fb8248800aaef4854691e22e02af73957f357876c32456917952329` |
| `recording/golden-row.jsonl` | `65f1566d9ecb223ea6969ea843e982f764f73ea9d98e6c561ed2c80222cc554a` |

## Raw-byte disposition map (not an ordinal)

`rec07_disposition_order` parses the hex keys of
`observed.return_constants_0x1001f0660_path` in `recording/disposition-map.json` with
`fixture_hex_keys` (`u8::from_str_radix(..., 16)` on the key after `0x`), sorts them, and
asserts equality with `RecordDisposition::RECOVERED_RAW_VALUES = [0x00, 0x01, 0x02, 0x43, 0x80]`.
`RecordDisposition` stores the raw `u8`; `from_raw` derives `recorded` from bits 6–7
(`((raw >> 6) & 0x03) >= 2`), and `reason()` decodes class 0/1 payload bits 0–5 or payload
tag 4 otherwise (`0x00` → application_excluded, `0x01` → private_browsing_excluded,
`0x02` → url_excluded, `0x43` → url_policy_blocked, `0x80`/`0xc0` → browser-capture private
page). The fixture's own `full_case_name_to_byte_mapping` is `not recovered` and the test
does not infer one; no ordinal case number is used. **Not a finding.**

## Privacy end-to-end evidence

| Privacy behaviour | Fixture / test | Evidence |
|---|---|---|
| Private-window filtering and surface classification | `recording/filter-defaults.json`; `rec08_private_browsing_and_surfaces` | The four English markers (`incognito`, `inprivate`, `private browsing`, `private window`) are read from the fixture; each suppresses an external-browser title (`PRIVATE_BROWSING_EXCLUDED`); 24 external browser IDs, 2 Kimi Work IDs and 8 system-excluded apps match domain constants; surface classifier covers WebExternal/WebInApp/Native; empty marker list fails closed (OPEN-6). |
| Redactor rules on write | `recording/redactor.json`; `rec09_redactor_rules` | The 13 English-script rules, seven replacement tokens and validators are asserted against the fixture; ordered application and all rule tests run; `assert_no_plaintext_left` proves bearer/AWS/API/GitHub/Slack/Google/Stripe/JWT/key=value/national-ID/phone/card samples are all replaced; the excluded CJK rule stays excluded by the English-only decision. |
| Secure-input payload | `recording/secure-input.json`; `rec10_secure_input_payload` | Probe key `kCGSSessionSecureInputPID` and `RecordedEvent.secureInput: Bool?` match the fixture; a `text_input` with `secureInput:true` persists with `text = None`, `key = None` and no plaintext; a non-secure input is redacted on the write path; `restore` returns stored values as-is; projected navigation URLs strip query/fragment/userinfo. |
| Consent refusal (negative) | `rec16_service_consent` (`cu-service::functional`) | `recording.start` with missing consent and with `consent:false` both return `ok:false`, `error_code:"consent_required"`, no session directory is created, and status stays `idle`; tool-tier peers are refused (`unauthorized`) and admin ops require the admin tier. |
| Private window in the production pipeline (negative) | `test_recording_pipeline_private_browsing_window_is_suppressed` | A Safari event with a `Private Browsing` window title produces 0 persisted events and `suppressedEventCounts.private_browsing_excluded = 1` in `session.json`. |
| Secure field in the production pipeline (negative) | `test_recording_pipeline_secure_probe_mismatch_strips_keyboard_text`, `test_recording_pipeline_secure_input_key_down_strips_text`, `test_recording_pipeline_secure_probe_owner_none_preserves_keyboard_text` | With probe owner pid 99 and event pid 7, a text-input row persists `secureInput:true` with no `text`/plaintext and no key plaintext; with probe owner `None` the keyboard text is preserved (control). |
| Redaction in the production pipeline | `test_recording_pipeline_redactor_redacts_text_on_write` | A `password=` value is redacted in the persisted pipeline row. |

## Synthetic-data check

Scanned all seven files under `fixtures/kimicu-0.7.10/recording/` for email addresses
(`local@domain.tld`) and absolute user-home paths (`/Users/<name>`, `/home/<name>`,
`C:\Users\<name>`): **0 matches** in every file. `golden-row.jsonl` uses
`com.example.app` / `example.com` and synthetic identifiers; the other fixtures contain
static 0.7.10 string constants, regex definitions, hex addresses and bundle-id lists with no
user-entered content. Conclusion: **synthetic/static only**, no real-user content.

## Matrix 8 restatement

| Matrix | Rows | match | fixed | mismatch | unverified |
|---|---:|---:|---:|---:|---:|
| 8 — Recording | 18 | 14 | 4 | 0 | 0 |

The fixed rows are `rec13` (D-10 / RD-11, storage root), `rec14` (D-17 / RD-8, 1800 s
limit), `rec16` (D-16 / RD-8, service consent) and `rec17` (D-18 / RD-8, `actions.jsonl`).
These totals reconcile with `docs/PARITY.md` §Gate summary row 8
(18 → 14/4/0/0). The §Gate summary grand total remains
177 rows · 138 `match` · 28 `fixed` · 0 `mismatch` · 11 `unverified`, with no change to
matrix 8.

**Closing note (2026-12-24):** the `11 unverified` figure above is the pre-hardening snapshot; the
final RE10 gate summary is 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified` (177 rows,
57 fixtures).

## Documented limitations and residual

- `U-37`…`U-42` are closed; no residual unverified recording row remains.
- `recording/golden-row.jsonl` is a schema-derived target regression row with synthetic
  values built from the pinned 0.7.10 persisted layouts and `event-kinds.json` (manifest
  kind `static`, row `rec04`), not a runtime capture; this is already recorded in the
  matrix 8 rationale.
- The CJK `key=value` redactor rule source rule is excluded by the documented English-only
  product decision (RD-17); `recording/redactor.json` records the exclusion.
- `rec15` (`Rec/hud`) is owned by the Swift `tdd-swift-writer` / UI tests and is outside
  this Rust audit list.

## Not run by this task

Unit coverage sweep (`cargo llvm-cov` and the 90/90 gate), the category/doctest audits,
`cargo deny`, `cargo machete`, `cargo hack`, `cargo semver-checks`, Miri/sanitizers,
mutation testing, the reproducible-build check, scaling (`cargo bench`) and the advisory LCS
remain for the plan-owned sweep.
