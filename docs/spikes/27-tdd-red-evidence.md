# 27-tdd-red-evidence

**Probe:** RE10 TDD red-first evidence record — the observed red failures for `RT97`, `RT135`,
`RT136`, `RT141`, `RT146`, `RT99`, `RT101`, `RT103`/`RT134`, the `RT105` fixes, and `RT139`/`RT147`.
**Status:** RECORDED — this is the red-first evidence observed during development on
`topic/re10-parity-hardening`; every named test or assertion failed before its green change landed.
**Run:** 2026-12-23/24 on `topic/re10-parity-hardening`.
**Evidence kind:** observed test failure output and compile errors from development runs; recorded
from the task runs, not reconstructed from a later tree.

**Branch-history note.** The branch is squashed/combined, so red tests and green code share commits;
the repository history does not contain separate red-then-green commits for each task. This record
is the observed red evidence for those tasks. Each entry states the failing test, check or compile
error observed before the corresponding implementation landed, and the green resolution.

## Observed red-first evidence by task

| Task | Red test / check | Observed red signal | Green resolution |
|---|---|---|---|
| `RT97` | `test_dispatch_invoke_debug_tap_feature_off_returns_unknown_tool`; new cu-macos `MacDebugTap` unit tests (mask table, refusal string) | New cu-service test failed `left: "unsupported method", right: "unknown tool: debug_tap"`; cu-macos tests failed to compile against the missing `MacDebugTap`/mask API | Tap, handler and registration gate landed; dispatch refusal became `unknown tool: debug_tap` and the existing pinned expectation was updated |
| `RT135` | `up04_update_state_schemas`, `up10_update_ui_states`, `up07_update_fenced_by_activity`, launchd `target_impl` assertions | `up07` failed with `owner["kind"]` `Null` vs `recording`; compile errors for `HelperIdentity`/`LegacyState`/`validate_inherited_maintenance_lease` | `HelperIdentity`/`LegacyState` and the `validate_inherited_maintenance_lease` path landed; extended assertions became green |
| `RT136` | `test_fence_cross_kind_concurrent_acquire_has_one_winner` | New cross-kind concurrency test failed `left: 2, right: 1` winners before the single-lease fix | Single `activity.lease` carrying `kind` (RD-28/D-31) makes cross-kind exclusion atomic; test passes with one winner |
| `RT141` | `rec11_stale_identifier_scan_includes_production_swift_sources` | Failed before the scan was widened to production Swift sources | Scan widened to production Swift sources (and the release app binary); test passes |
| `RT146` | Localized-sort assertion in `test_apps_merge_sorts_by_localized_case_insensitive_name`; `BoundedScreenshot`/`EncodeError`/cache-wiring tests | Localized-sort test failed `left: ["zeta", "äpple"], right: ["äpple", "zeta"]`; compile errors for `BoundedScreenshot`/`EncodeError`/cache wiring | `merge_apps` sorts with localized case-insensitive compare; `EncodeError` `ERROR_ENCODE` branch, `ShareableContentCache` wiring and `BoundedScreenshot` layout re-verification landed |
| `RT99` | New UDS/result audit tests | Compile errors against unresolved `ErrorCode`/`AppStateNode`/`BoundedScreenshot`/`description_for`/new result fields | Missing types, accessors and result fields landed; audit test list green |
| `RT101` | Seam and audit tests for the five outlined input seams | Compile errors against missing seam helpers: `drag_plan`/`post_bg_drag_with`; `electron_clear_with`/`electron_type_with`/`system_seams_with`; `snapshot_exposes_open_menu`/`native_sheet_blocked_with`/`semantic_pending_guard_with`; frozen paste helpers; `WAYPOINT_DWELL`/`deliver_stroke_with`/`plan_stroke` | Seam helpers and the five production wirings landed (RD-29…RD-33 / D-32…D-36); seam tests green |
| `RT103` / `RT134` | `AgentRegistrarTests`, `AppShellTests` | Failed on the missing `AgentLaunchNotice`/statuses/copy key; the `.notFound` outcome was `.notFound` with `registeredCount 0` before the register fix | `AgentLaunchNotice`, `AgentRegistrationStatus`, the `state.launch-agent.unregistered` copy key and `.notFound` registration landed; tests green |
| `RT105` fixes | `test_launchd_map_status_not_found_returns_not_registered`; `test_update_mac_start_agent_not_registered_registers_and_waits_for_socket`; `test_update_mac_start_agent_registered_kickstart_not_loaded_resubmits_and_waits` | First failed with unresolved `SM_STATUS_NOT_FOUND`; second failed with unresolved `MockLaunchAgentRunner`/`with_launch_agent`; third failed `left: Err(ApplyFailed), right: Ok(())` | `SM_STATUS_NOT_FOUND`/notFound registration mapping, the mock launch-agent runner seam, and the kickstart-not-loaded re-submit fallback landed; the rehearsal record (`24-rollback-rehearsal.md`) is PASS after the three fixes |
| `RT139` / `RT147` | Release-workflow and release-shell negative harness cases | Negative harness cases failed before the script asserts landed | Entitlements/stapler/`SHA256SUMS`/PKG-identifier asserts (`RT139`) and Developer ID type/`--verify-app` plist asserts (`RT147`) landed; negative harness green |

## Notes

- The observed red signals above are the failures recorded while each task was being implemented on
  the combined branch; the branch squashes/recombines the red test and green implementation into the
  same commits, so this record — not a red-commit sequence in history — is the red evidence.
- Documentation tasks (`RT98`, `RT106`, `RT137`, `RT138`, `RT140`, `RT142`–`RT145`) use review against
  the tree as their red/green signal, and the remaining audit/infra tasks use their audit/gate signal
  per the sheet §4 TDD protocol; no test-failure output is claimed for them here.
- `RT105`'s own red state is the forced-failure rehearsal (`docs/spikes/24-rollback-rehearsal.md`):
  the rehearsal initially failed on the three product defects listed above before the fixes made the
  rollback and restart path pass.
