# 11-snapshot-payload-layout

**Status:** PASS — the disputed `nodes` offset resolves to the +0xa0 layout.
**Probe:** settle the `AxSnapshot`/`Entry` offset conflict (`nodes` at +0x50 in two notes, +0xa0 in a
third) before paging and binding are specified (`RT02`; `ax12`, `U-22`, `B-7`).
**Evidence kind:** static re-disassembly of the historical 0.7.6 snapshot struct, retained as
evidence. This is not a runtime probe of the installed 0.7.10.
**Recorded:** 2026-12-13.

## Citation

Fixture: `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (manifest row `ax12`). Its
`note_reference` is `docs/re/notes/snapshot-entry.md:94,154,182; docs/re/notes/ax-build-nodes.md:139,219`.
The cited lines were read back:

```console
$ sed -n '94p;154p;182p' docs/re/notes/snapshot-entry.md
   invalidated-PID set at `+0xf8`, the current action target at `+0x10`, or the page lease at `+0xa0`.
| `+0xa0 … +0xef` | `PageLease?` (10 words) | live page lease returned by `readPage`; `publish` destroys/zeroes it: `*(unaff_x20 + 0xa8) = 0; … sym.…PageLease…WOe(*piVar5);` |
Refcounted members released by `Vwxx` inside field 0 are at `+0x10, +0x20, +0x48, +0x50, +0x58, +0x70`

$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
```

## Observed values

From `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`, verbatim:

- `"page_lease_offset": "0xa0"`
- `"page_lease_words": 10`
- `"node_attrs_size": 160`
- `"action_target_offset": "0x10"`
- `"refcounted_fields": ["0x10", "0x20", "0x48", "0x50", "0x58", "0x70"]`
- `"asserts": "the page lease lives at +0xa0 and NodeAttrs is 0xa0 bytes; the disputed nodes offset resolves to the +0xa0 layout"`

`+0xa0` plus 10 words is `+0xa0…+0xef`, so the lease has a fixed 80-byte range. The refcounted
fields released by `Vwxx` sit at `+0x10, +0x20, +0x48, +0x50, +0x58, +0x70`; `+0x50` is one of those
refcounted slots. The re-disassembly resolves the earlier `nodes` +0x50 reading in favour of the
+0xa0 layout. `NodeAttrs` is 160 bytes, which is `0xa0` — a size, not an offset; the two numbers are
different quantities and must not be conflated.

## Decision

The target adopts the **+0xa0 layout**: the page lease sits at `+0xa0` (10 words), `NodeAttrs` is
160 bytes, and the `nodes` array is not at `+0x50`. `U-22` cites this fixture.

Consequence for parity, without flipping the row: `ax12_snapshot_payload_layout` stays `unverified`
until `RT28` authors it. If the target struct matches the +0xa0 layout, the row reads `match`. If
the target had followed the +0x50 reading, the row would be a `fixed` divergence needing a
registered `D` entry. No row is marked `match` on the strength of the fixture alone.

Limit: this is 0.7.6 evidence. The pinned 0.7.10 struct was not re-disassembled for this record.

## What depends on it

- `RT17` (RE1) — freezes the observation schemas; paging fields follow this layout.
- `RT28` (RE2) — authors `ax12`, the paging/binding fixtures and the lease-expiry cases. `U-22`
  closes there.
- `RT21` (RE2) — snapshot store and pinning; `publish` clears the page lease, so the +0xa0 lease
  range is its concern.
- `RE6` shell preview — renders paged nodes from this shape; it does not parse offsets itself.
