# 18-control-surfaces

**Probe:** RT08 — de-risk the MCP observation-state bound and the `debug_tap` availability fact.
**Status:** PASS — B-1 resolved by RD-18 (observation-state tracker: 128 entries keyed by Surface,
oldest-revision eviction, session-scoped) and B-5 resolved by RD-19/D-22 (`debug_tap` is
release-disabled behind the `debug-tap` Cargo feature with no environment override). The target
tests remain RE5 `RT55` and RE10 `RT97`.
**Run:** 2026-12-14 on the capture host.
**Evidence kind:** 0.7.10 `tools/list` plus a decompilation search, pinned in
`fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` and
`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`.

## Command

The hello/tools-list probe in `14-uds-probe.md`; a read-only decompilation search for
observation-state, bound and eviction symbols; the historical `debug_tap` note.

## Observation-state tracker — resolved (RD-18)

Observed (`fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`, captured 2026-12-14):

- `ServiceIPC.ObservationStateTracker.init(maxEntries:)@0x10029da6c` defaults `maxEntries` to 128;
  the caller `0x1000d58dc` loads `mov w0,#0x80`.
- State is `entries: [Surface: Entry]`, `nextRevision: UInt64`, an `NSLock` and a `sessionID`, so
  the tracker is session-scoped.
- Eviction: after insert, when the entry count exceeds `maxEntries`, the tracker selects the
  minimum-revision entry (`min(by:)@0x10029e990`) and removes it (`removeValue(forKey:)@0x10029ea28`).
- Methods: `decorate@0x10029dc18`, `reset@0x1002a6a04`, plus `scope(arguments:)`,
  `nodeDelivery(arguments:)` and `stripInternalHandleKeys(from:)`.
- **Decision (RD-18):** the target tracker is 128 entries keyed by observation Surface with
  oldest-revision eviction and session scoping. RE5 `RT55` pins it with
  `mcp04_observation_state_bound`; U-11 stays active until that target test lands.

## `debug_tap` availability — resolved (RD-19 / D-22)

Observed (`fixtures/kimicu-0.7.10/input/debug-tap-availability.json`, captured 2026-12-14):

- `debug_tap` is in the 0.7.10 hello `methods` list and in the 21-name `tools/list`
  (`uds/hello-0.7.10.json`), matching `artifacts/kimicu-uds-protocol.json`'s `tools` array.
- No runtime release guard was observed in decompilation; the availability fact is "listed", not
  "gated".
- **Decision (RD-19, registered as D-22):** the target release-disables the tap behind the
  `debug-tap` Cargo feature with no environment override; the tool is absent from the release
  method list. `in18` is `fixed` against D-22; U-34 is retired; RE10 `RT97` implements the
  release-gated port.

## Decision / closing

- B-1 and B-5 are closed by RD-18 and RD-19/D-22; U-34 is retired and `in18` is `fixed`, while
  U-11 remains active until its RE5 `RT55` target test is green.
- The verifier passes for both fixtures; no fixture hashes a guessed value.

## Dependents

RE5 `RT55` (B-1, U-11), RE10 `RT97`/`RT98` (B-5/D-22, and `RT99`/`RT103` audits), and the RE1
Phase-0 Exit that requires this record.

## Resolution (2026-12-15)

[`../DESIGN.md`](../DESIGN.md) carries the cross-references for `RD-18` (observation-state tracker)
and `RD-19`/`D-22` (release-gated `debug_tap`). The observed results and decisions above are
unchanged.
