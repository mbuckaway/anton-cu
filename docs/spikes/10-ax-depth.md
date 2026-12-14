# 10-ax-depth

**Status:** PASS — the traversal cap is 63, not 64 (re-disassembled on the 0.7.10 binary).
**Probe:** resolve the AX traversal depth bound before any tree capture is specified (`RT01`; `ax02`,
`U-20`, `B-7`).
**Evidence kind:** read-only re-disassembly of the pinned 0.7.10 binary
(sha256 `30185f52…7398`), cross-checked against the historical 0.7.6 note.
**Recorded:** 2026-12-14.

## Citation

```console
$ nm -arch arm64 /Applications/KimiCU.app/Contents/MacOS/kimi-cu | grep AXTree4dump
0000000100038470 t _$s6AXTree4dump...
$ objdump -d --no-show-raw-insn --disassemble-symbols='<mangled AXTree.dump>' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
100038c14:  adds x9, x8, #0x1
100038c28:  cmp  x9, #0x3f
100038c2c:  b.gt ...
100038c38:  cmp  x8, #0xf9f        ; node cap 4000
100038db4:  cmp  x8, #0x3f         ; second walker path
```

Fixture: `fixtures/kimicu-0.7.10/ax/depth-bound.json` (manifest row `ax02`).

## Observed values

- `AXTree.dump@0x100038470` caps depth after the increment: `adds x9, depth, #1; cmp x9, #0x3f; b.gt`
  at `0x100038c28`, repeated at `0x100038db4`.
- Node cap: `cmp #0xf9f` (3999) with `b.hi` at `0x100038c38` and `0x100038dc4` → 4,000 nodes.
- `"max_depth": 63`, `"depth_start": 0`, `"max_nodes": 4000`.

The comparison is against `0x3f` (63), not `0x40` (64). The artifact field
`artifacts/kimicu-uds-protocol.json` (`observation.axMaxDepth`) says 64 and is treated as a stale
capture note; the binary is the oracle.

## Decision

`RD-5` selects **depth 63** for the target; the source agrees (`match`). `B-7` is resolved by this
fixture and the snapshot-layout fixture (`docs/spikes/11-snapshot-payload-layout.md`). The `ax02`
row stays `unverified` until `RT28` authors `ax::ax02_depth_bound`; the fixture supplies the expected
value, not a green test.

## What depends on it

- `RT28` (RE2) — writes `ax02_depth_bound` and the depth case of the 4,000-node scaling fixture.
  `U-20` closes there.
- `RE2` observation plane — `MAX_DEPTH`, truncation reasons and `node_count`.
- `RT76` (RE8) — capture sources match the `ax01` bounds, including depth 63.
