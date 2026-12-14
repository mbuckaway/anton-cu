# 17-control-surfaces

**Probe:** RT08 — de-risk the MCP observation-state bound and the `debug_tap` availability fact.
**Status:** BLOCKING (B-1) for the observation-state bound; the B-5 decision path is recorded for
`debug_tap`.
**Run:** 2026-12-13 on the capture host.
**Evidence kind:** 0.7.10 `tools/list` plus a decompilation search, pinned in
`fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` and
`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`.
## Command

The hello/tools-list probe in `14-uds-probe.md`; a read-only decompilation search for
observation-state, bound and eviction symbols; the 0.7.6 `debug_tap` note.

## Observation-state bound — BLOCKING B-1

Observed (`fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`):

```json
{ "kind": "static",
  "observed": { "bound": null, "eviction": null },
  "note": "the 0.7.10 tools/list exposes no observation-state tracker; no source bound is recovered",
  "blocking": "BLOCKING B-1 — the MCP observation-state bound/eviction is unrecovered (U-11)" }
```

- The 0.7.10 `tools/list` exposes 21 tools and none is an observation-state tracker
  (`uds/hello-0.7.10.json`). No source symbol, numeric cap or eviction policy was recovered.
- The contract exists only as design prose (`docs/ANTON-CU-DESIGN-AND-FLOW.md:275`,
  `docs/PARITY.md:234`). This is the F-7 class: prose without a recovered symbol.
- **Decision:** do not invent a cap. Resolve B-1 in one of two ways:
  1. implement the tracker in the source first and pin it with a test that fixes the bound and
     eviction, then capture that as a fixture; or
  2. amend the design so the tracker contract drops out of RFR-4.
- **Named dependents:** RE5 `RT55` stops on `BLOCKING: MCP observation-state bound — … (B-1; U-11)`;
  `mcp04_observation_state_bound` stays `unverified` until one path above lands. U-11 is the
  register entry; `docs/PARITY.md` §Blocking carries the same item.

## `debug_tap` availability — B-5 decision path

Observed (`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`):

```json
{ "kind": "static",
  "observed": { "tool_listed": true,
                "runtime_guard": "none observed in 0.7.6 decompilation" },
  "decision_path": "B-5: target release-disables the tap behind the debug-tap feature; RD still owed by RT97/RT98",
  "asserts": "debug_tap is present in the 0.7.10 tool list; release gating is a target decision, not a source fact" }
```

- `debug_tap` is in the 0.7.10 hello `methods` list and in the 21-name `tools/list`
  (`uds/hello-0.7.10.json`), matching `artifacts/kimicu-uds-protocol.json`'s `tools` array.
- No runtime release guard was observed in the 0.7.6 decompilation; the availability fact is
  "listed", not "gated".
- **Decision path B-5:** the target release-disables the tap behind the `debug-tap` feature at
  build time; release gating is a target choice, not a parity fact. The RD and the `D-nn`
  registration are still owed by **RT97** (port the release-gated tap) and **RT98** (register the
  divergence decision). The dependent row is `in18`/U-34.
- No source change and no fixture flip is made here.

## Decision / blocking

- `BLOCKING B-1` is open and belongs to RE5/`RT55`; this record supplies the exact missing-evidence
  reason (no symbol, no bound, no eviction) and the two acceptable resolutions.
- B-5 is a recorded decision path, not a resolved divergence: RT97/RT98 must land the RD before
  `in18`/U-34 can be called `fixed`.
- The verifier passes for both fixtures; no fixture hashes a guessed value.

## Dependents

RE5 `RT55` (B-1), RE10 `RT97`/`RT98` (B-5, and `RT99`/`RT103` audits), and the RE1 Phase-0 Exit
that requires this record. The MCP front-end contract in RFR-4 is blocked until B-1 is decided.
