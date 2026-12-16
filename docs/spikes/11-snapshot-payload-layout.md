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

| Disputed item | Resolved value | Evidence |
|---|---|---|
| `AxSnapshot` size | **0x78** bytes | 11-field struct; field 0 of `Entry` copies `arg1+0x00 … arg1+0x78` (`docs/re/notes/snapshot-entry.md:177`) |
| `AxSnapshot.nodes` | **+0x50** | `nodes.getter@0x10005a860` loads `[x20, #0x50]`; `nodes.modify@0x10005a890` adds `#0x50` |
| `Entry` | **0x98** bytes | `ObservedSnapshotStore.Entry` metadata accessor `0x10028afb4` (`VWOc` `0x10028b7e4`; `docs/re/notes/snapshot-entry.md:169-184`) |
| Page lease | **+0xa0** on the observation state object | `ObservedSnapshotStore` layout `+0xa0..+0xef` (`deinit@0x10028a73c`; `docs/re/notes/snapshot-entry.md:154`) |
| Action target | **+0x10** on the observation state object | `ObservedSnapshotStore` current action target (`entry(pid:)@0x100289bf0` leaves it untouched; `docs/re/notes/snapshot-entry.md:94,154`) |
| `NodeAttrs` size | **0xa0** bytes | `AXTree.NodeAttrsVSgWOi0_@0x10003d1e8` zero-fills the 0xa0 bytes plus the tag byte (`docs/re/notes/ax-build-nodes.md:139,219`) |
| Refcounted fields | `0x10, 0x20, 0x48, 0x50, 0x58, 0x70` | `Entry.Vwxx` within field 0 (`docs/re/notes/snapshot-entry.md:182`) |

`NodeAttrs` 0xa0 is a size, not an offset — the two numbers must not be conflated.

## Decision

The target adopts `AxSnapshot` as **0x78** bytes with `nodes` at **+0x50**, `Entry` as **0x98**
bytes, and the page lease at **+0xa0** and action target at **+0x10** on the observation state
object. `B-7` is resolved by this fixture together with `docs/spikes/10-ax-depth.md`. `U-22` cites
this fixture; `ax12` is `match` (fixture confirms `nodes` at +0x50), and the RE2 `RT28` gate test
`ax::ax12_snapshot_payload_layout` landed in the default gate.

## What depends on it

- `RT17` (RE2) — freezes the observation schemas; paging fields follow this layout.
- `RT28` (RE2) — authors `ax12`, the paging/binding fixtures and the lease-expiry cases. `U-22`
  closed there with the green `ax12` gate test.
- `RT21` (RE2) — snapshot store and pinning; `publish` clears the page lease.
- `RE6` shell preview — renders paged nodes from this shape.
