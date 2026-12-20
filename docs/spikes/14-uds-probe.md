# 14-uds-probe

**Probe:** RT05 — read-only UDS dynamic probe against the pinned KimiCU 0.7.10 build.
**Status:** PASS for the probe set; U-04/U-05/U-06/U-09 are closed by RE5 (`uds16` fixed
D-24/RD-24, `uds25` fixed D-25/RD-25; `PARITY.md:617-624`) and U-11 is closed by RE5 `RT55`. U-01 and
U-03 are verified at 0.7.10 by static re-derivation (2026-12-16) and their capture tests
(`uds05`/`uds10` `match`); U-02's `uds/response-too-large.json` fixture is complete at 0.7.10
(300-byte error text) and `uds06` is `match` after RT11A (`prepare` and gate test landed); U-08 is
retired by the RE1–RE4 remediation PR #23 (`uds23` `fixed`, `uds23_peer_seccode_mapping` green;
target policy D-13/RD-2 requires all configured criteria to match, validates with
`SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`, and gates the unsigned override behind
`ANTON_CU_ALLOW_UNSIGNED_PEERS=1` plus `dev-allow-unsigned` or a debug build, absent from the release
binary; signed-peer positive proof remains golden-host ENTRY).
**Run:** 2026-12-13 on the capture host (`15-golden-host.md`); static re-derivation 2026-12-16.
**Evidence kind:** runtime probes (unmodified 0.7.10 service) plus 0.7.10 static re-disassembly and
the retained historical 0.7.6 notes; requests and replies are pinned in `fixtures/kimicu-0.7.10/uds/`.

## Command

The re-runnable probe is `scripts/uds-probe.sh` (Bash 3.2; same-user Python socket client inside).
It reads the runtime token file, sends `hello`, then a read-only `invoke` of `list_apps` with
`request_id`, `session_id` and `deadline_ms`, and prints both replies. It makes no writes and no
network call.

```console
$ scripts/uds-probe.sh
$ scripts/uds-probe.sh --socket "/tmp/anton-cu/runtime.sock" \
    --token "/tmp/anton-cu/runtime.token" --protocol ANTON-CU-UDS-1
```

Defaults: socket `~/Library/Application Support/KimiCU/runtime.sock`, token the sibling
`runtime.token`, protocol `KimiCU-UDS-1`. `--socket`, `--token` and `--protocol` override them;
`ANTON_CU_RUNTIME_SOCKET`, `ANTON_CU_RUNTIME_TOKEN` and `ANTON_CU_RUNTIME_PROTOCOL` set the same
values from the environment.

The original 2026-12-13 capture used the same framing: a same-user Python socket client read
`~/Library/Application Support/KimiCU/runtime.token` and wrote `u32 LE length + JSON` frames to
`.../runtime.sock`; nothing was written to the app and no network call was made. Pairs are pinned in `uds/hello-0.7.10.json`,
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
- **Finding (reconciled):** `artifacts/kimicu-uds-protocol.json` `dynamicVerification.result`
  says `hello ok; invoke list_apps returned feature_disabled (Computer app access is off) at
  capture time`, and `list_apps_observed` records the same `feature_disabled` refusal. The
  artifact now matches the capture `ok:false`/`feature_disabled`; the fixtures and artifact
  agree.

## Static re-derivation (2026-12-16)

Read-only disassembly of the pinned 0.7.10 binary re-derived the three static fixtures:

- **U-01 — EAGAIN retry budget:** `RuntimeSocketConnection.send(_:)@0x1002f7008` retries
  `EAGAIN` at `10 ms` for `200` sleeps (retry cap `1999`, `2.0 s` budget), then drops the client.
  `fixtures/kimicu-0.7.10/uds/send-eagain-budget.json` records the evidence addresses and the
  static `0_7_10_verified: true` flag (the historical 0.7.6 address is `0x1002d3214`).
- **U-03 — token compare:** `RuntimeSocketConnection.secureEqual(_:_:)@0x1002fd0d0` (call site in
  `handle` at `0x1002f6bec`) is a constant-time XOR/length compare over UTF-8 views.
  `fixtures/kimicu-0.7.10/uds/hello-token-compare.json` records the 0.7.10 address and
  `0_7_10_verified: true`; the runtime wrong-token refusal/close probe is retained as
  historical/unverified and was not re-probed in this pass.
- **U-02 — `response_too_large`:** `RuntimeResponseEncoding.prepare(_:limit:)@0x1002e7618` uses
  the 8 MiB limit, error code `response_too_large` (18 bytes), and a **300-byte** error text
  (not 229 bytes as in 0.7.6) with SHA-256
  `3188d06c520c3a5152217c518483dec7ce2d00e70aa0cebbf26edb9de4e4bafd`; the merged keys
  `id`, `request_id` and `session_id` are present.
  `fixtures/kimicu-0.7.10/uds/response-too-large.json` records all of this from 0.7.10.
  RT11A landed `crates/cu-core/src/uds/response.rs::prepare` and the gate test
  `uds::uds06_response_too_large_fallback`; U-02 is resolved and `uds06` is `match`.

## U-01…U-11 statuses (`pinned` = fixture captures the fact; `partial` = cases open;
`retired` = no fixture; `resolved` = fixture read by a gate test)

| U | Subject | Fixture | Status |
|---|---|---|---|
| U-01 | EAGAIN retry budget | `uds/send-eagain-budget.json` | resolved (0.7.10 static verified: send `@0x1002f7008`, 10 ms × 200 sleeps, retry cap 1999, 2.0 s, then drop); `test_uds05_capture_matches_the_eagain_budget` reads it; `uds05` `match`, U-01 retired |
| U-02 | `response_too_large` text | `uds/response-too-large.json` | resolved (RT11A): 300-byte error text with SHA-256 committed and merged `id`/`request_id`/`session_id` keys present (`prepare@0x1002e7618`); `prepare` and the gate test `uds::uds06_response_too_large_fallback` landed; `uds06` `match`, U-02 retired |
| U-03 | Token compare | `uds/hello-token-compare.json` | resolved (0.7.10 static verified: `secureEqual@0x1002fd0d0`, call site `0x1002f6bec`, constant-time XOR/length compare); runtime refusal/close probe retained historical/unverified; `test_uds10_capture_matches_the_token_compare` reads it; `uds10` `match`, U-03 retired |
| U-04 | Token provenance | `uds/runtime-token-provenance.json` | closed — RE5 `uds11_token_provenance` (`uds11` `match`; RE5 RT57; `PARITY.md:621`) |
| U-05 | Deadline default | `uds/invoke-deadline-default.json` | closed — RE5 `uds16_deadline_gate_and_default` (`uds16` `fixed`, D-24/RD-24; RE5 RT49/RT57; `PARITY.md:622`) |
| U-06 | `RpcId` type | `uds/id-type-preservation.json` | closed — RE5 `uds20_rpc_id_type_preservation` (`uds20` `match`; RE5 RT56/RT57; `PARITY.md:623`) |
| U-07 | Peer signature gate | — | retired (RD-2/Q4; source default in D-13) |
| U-08 | SecCode mapping | `uds/peer-policy-seccode-errors.json` | retired — resolved by the fixture and gate test `-P functional: uds::uds23_peer_seccode_mapping` (RE1–RE4 remediation, PR #23); `uds23` is `fixed`; target policy D-13/RD-2 requires every configured criterion to match and validates identity with `SecStaticCodeCheckValidity` plus `kSecCSRequirementInformation`; unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` and (`dev-allow-unsigned` feature or debug build) and is absent from release; signed-peer positive proof remains golden-host ENTRY |
| U-09 | Approval exempt set | `uds/approval-policy.json` | closed — RE5 `uds25_approval_policy` (`uds25` `fixed`, D-25/RD-25; RE5 RT52/RT57; `PARITY.md:626`) |
| U-10 | Wire-key naming | — | retired (RD-5A) |
| U-11 | MCP state bound | `mcp/observation-state-bound.json` | closed — RE5 `mcp04_observation_state_bound` (`mcp04` `match`; RE5 RT55/RT58; `PARITY.md:628`) |

## Decision / blocking

- The capture tests read `U-01`/`U-03`/`U-02`'s fixtures, so `uds05`/`uds10`/`uds06` are `match`
  and U-01/U-03/U-02 are retired; U-08 is retired by the RE1–RE4 remediation PR #23 (`uds23`
  `fixed`, `uds23_peer_seccode_mapping` green); remaining rows flip only with a green gate test in
  the same change (`docs/PARITY.md` §Capture step 5). `U-02`'s fixture is complete at 0.7.10 and
  RT11A landed the target `prepare` path and gate test; `U-04`/`U-05`/`U-06`/`U-09` are closed in RE5
  (`uds11` `match`, `uds16` `fixed` D-24/RD-24, `uds20` `match`, `uds25` `fixed` D-25/RD-25;
  `PARITY.md:617-624`; `Q5`/`Q14` resolved), and `U-11` is closed by RE5 `RT55` (`mcp04` `match`).
- The permissive peer gate is recorded as observed, not copied; RD-2/D-13 fix the target posture:
  all configured SecCode criteria must match, the default app identity is team `XYXZZT45G4` plus
  bundle `io.github.mbuckaway.anton-cu`, and the unsigned override
  (`ANTON_CU_ALLOW_UNSIGNED_PEERS=1` plus `dev-allow-unsigned` or debug build) is absent from the
  release binary.

## Dependents

RE5 (`RT48`–`RT56`, `RT99`), RE1 `RT13`/`RT14`, and the Phase-0 Exit that requires this record and
the hashed fixtures.
