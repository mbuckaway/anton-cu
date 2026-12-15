# 14-uds-probe

**Probe:** RT05 — read-only UDS dynamic probe against the pinned KimiCU 0.7.10 build.
**Status:** PASS for the probe set; partial on U-02/U-05/U-06/U-08/U-09; U-01 and U-03 are resolved
by their 2026-12-13 fixtures and capture tests (`uds05`/`uds10` `match`); U-11 is resolved by RD-18
and its 2026-12-14 fixture, recorded in `18-control-surfaces.md`, with the target test in RE5 `RT55`.
**Run:** 2026-12-13 on the capture host (`15-golden-host.md`).
**Evidence kind:** runtime probes (unmodified 0.7.10 service) plus static 0.7.6 re-disassembly;
requests and replies are pinned in `fixtures/kimicu-0.7.10/uds/`.

## Command

A same-user Python socket client read `~/Library/Application Support/KimiCU/runtime.token` and
wrote `u32 LE length + JSON` frames to `.../runtime.sock`; nothing was written to the app and no
network call was made. Pairs are pinned in `uds/hello-0.7.10.json`,
`uds/hello-token-compare.json`, `uds/runtime-token-provenance.json`,
`uds/invoke-deadline-default.json`, `uds/id-type-preservation.json`, `uds/approval-policy.json`,
`uds/peer-policy-seccode-errors.json`, `uds/body-cap-close-no-reply.json`.

## Observed

- **Hello:** `ok:true`, `KimiCU-UDS-1`, version 1, `runtime_version` `0.7.10`, UUID
  `session_id`/`observation_context`, 21 methods, 14 capability keys, `service_identity`
  `30185f52…7398` (`uds/hello-0.7.10.json`); `tools/list` has the same 21 names plus schemas.
- **Wrong token:** `ok:false`, `error_code:unauthorized`, `invalid runtime protocol, version, or
  token`; the connection closes after the reply (`uds/hello-token-compare.json`).
- **Numeric id:** `"id": 42` is echoed as the JSON number `42`, not a string (`uds/id-type-preservation.json`).
- **Absent `deadline_ms`:** accepted and dispatched, no `invalid_request`; the typed
  `feature_disabled` refusal follows because the tool refuses before doing work, so the default is
  unobservable (`uds/invoke-deadline-default.json`; `deadline_ms:1000` behaves the same).
- **`finish_cell` without a menu owner:** `invalid_request` with `finish_cell requires a live menu
  owner and no in-flight requests` (`docs/source-inventory.md:64`; string at
  `docs/execution-prompts/RE1-walking-skeleton.md:404-405`). Recorded here; no separate fixture.
- **Declared length 8,388,609 (8 MiB + 1):** zero reply bytes, connection closed, no error frame
  (`uds/body-cap-close-no-reply.json`).
- **Token/peer:** the token file is a 36-byte UUID, mode `0600`, sent verbatim; an unsigned
  same-user `python3` peer is admitted (`uds/runtime-token-provenance.json`,
  `uds/peer-policy-seccode-errors.json`).
- **Approval policy:** `requires_approval_token` is `false`; `list_apps`/`get_app_state` are
  exempt; `invoke` without a token is admitted (`uds/approval-policy.json`).
- **`list_apps`:** `ok:false`, `feature_disabled`, `Computer app access is off. Enable it in the
  Kimi Computer Use menu to continue.` while Computer app access is off
  (`uds/id-type-preservation.json`, `uds/invoke-deadline-default.json`).
- **Finding:** `artifacts/kimicu-uds-protocol.json` `dynamicVerification.result` says
  `invoke list_apps ok`, but the capture is `ok:false`/`feature_disabled`; the fixtures win.

## U-01…U-11 statuses (`pinned` = fixture captures the fact; `partial` = cases open;
`retired` = no fixture; `resolved` = fixture read by a gate test)

| U | Subject | Fixture | Status |
|---|---|---|---|
| U-01 | EAGAIN retry budget | `uds/send-eagain-budget.json` | resolved (static 0.7.6: 10 ms × 200 sleeps, retry cap 1999, ~2.0 s, then drop); `test_uds05_capture_matches_the_eagain_budget` reads it; `uds05` `match`, U-01 retired |
| U-02 | `response_too_large` text | `uds/response-too-large.json` | partial (229-byte text/prefix pinned from 0.7.6; merged id keys absent) |
| U-03 | Token compare | `uds/hello-token-compare.json` | resolved (runtime refusal/close + constant-time XOR/length static fact); `test_uds10_capture_matches_the_token_compare` reads it; `uds10` `match`, U-03 retired |
| U-04 | Token provenance | `uds/runtime-token-provenance.json` | pinned (36-byte UUID, mode 0600, verbatim) |
| U-05 | Deadline default | `uds/invoke-deadline-default.json` | partial (absent accepted; no-timer vs 180 s unobservable) |
| U-06 | `RpcId` type | `uds/id-type-preservation.json` | partial (numeric `42` pinned; string/null not exercised) |
| U-07 | Peer signature gate | — | retired (RD-2/Q4; source default in D-13) |
| U-08 | SecCode mapping | `uds/peer-policy-seccode-errors.json` | partial (unsigned peer admitted; OSStatus mapping unrecovered) |
| U-09 | Approval exempt set | `uds/approval-policy.json` | partial (`requires_approval_token:false`; `get_window_state` unresolved) |
| U-10 | Wire-key naming | — | retired (RD-5A) |
| U-11 | MCP state bound | `mcp/observation-state-bound.json` | fixture captured 2026-12-14 (RD-18); U-11 remains active until RE5 `RT55` target test |

## Decision / blocking

- The capture tests read `U-01`/`U-03`'s fixtures, so `uds05`/`uds10` are `match` and U-01/U-03 are
  retired; remaining rows flip only with a green gate test in the same change
  (`docs/PARITY.md` §Capture step 5). U-05/U-09 stay open with `Q5`/`Q14`.
- The permissive peer gate is recorded as observed, not copied; RD-2/D-13 fix the target posture.

## Dependents

RE5 (`RT48`–`RT56`, `RT99`), RE1 `RT13`/`RT14`, and the Phase-0 Exit that requires this record and
the hashed fixtures.
