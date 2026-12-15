# 11-snapshot-payload-layout

**Status:** PASS — `nodes` is at +0x50 in the 0.7.10 `AxSnapshot`; the +0xa0 reading is the page lease
on a different object.
**Probe:** settle the `AxSnapshot`/`Entry` offset conflict before paging and binding are specified
(`RT02`; `ax12`, `U-22`, `B-7`; RE2 `RT28` gate test `ax::ax12_snapshot_payload_layout`).
**Evidence kind:** read-only re-disassembly of the pinned 0.7.10 binary
(sha256 `30185f52…7398`), cross-checked against the historical 0.7.6 notes.
**Recorded:** 2026-12-14.

## Citation

```console
$ objdump -d --no-show-raw-insn --disassemble-symbols='_$s6AXTree10AxSnapshotV5nodesSayAA0B4NodeVGvg' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
10005a860:  ldr x0, [x20, #0x50]
$ objdump -d --no-show-raw-insn --disassemble-symbols='_$s6AXTree10AxSnapshotV5nodesSayAA0B4NodeVGvM' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
10005a890:  add x1, x20, #0x50
```

Fixture: `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (manifest row `ax12`).

## Observed values

- `nodes_offset`: **0x50** — the 0.7.10 `nodes.getter@0x10005a860` loads `[x20, #0x50]` and
  `nodes.modify@0x10005a890` adds `#0x50`.
- `page_lease_offset`: **0xa0** — a distinct field of the observation state object
  (`docs/re/notes/snapshot-entry.md:94,154`), not `AxSnapshot.nodes`.
- `node_attrs_size`: 0xa0 bytes (a size, not an offset — the two numbers must not be conflated).
- `action_target_offset`: 0x10; refcounted fields at `0x10, 0x20, 0x48, 0x50, 0x58, 0x70`.
- `Entry` remains 0x98.

## Decision

The target adopts `nodes` at **+0x50** and the page lease at **+0xa0** on the state object. `B-7` is
resolved by this fixture together with `docs/spikes/10-ax-depth.md`. `U-22` cites this fixture;
`ax12` is `match` (fixture confirms `nodes` at +0x50), and the RE2 `RT28` gate test
`ax::ax12_snapshot_payload_layout` landed in the default gate.

## What depends on it

- `RT17` (RE2) — freezes the observation schemas; paging fields follow this layout.
- `RT28` (RE2) — authors `ax12`, the paging/binding fixtures and the lease-expiry cases. `U-22`
  closed there with the green `ax12` gate test.
- `RT21` (RE2) — snapshot store and pinning; `publish` clears the page lease.
- `RE6` shell preview — renders paged nodes from this shape.
