# 10-ax-depth

**Status:** PASS — the traversal cap is 63, not 64.
**Probe:** resolve the AX traversal depth bound before any tree capture is specified (`RT01`; `ax02`,
`U-20`, `B-7`).
**Evidence kind:** static re-disassembly of the historical 0.7.6 build, retained as evidence. This is
not a runtime probe of the installed 0.7.10, and the fixture was not re-derived from 0.7.10.
**Recorded:** 2026-12-13.

## Citation

Fixture: `fixtures/kimicu-0.7.10/ax/depth-bound.json` (manifest row `ax02`). Its `note_reference`
points at `docs/re/notes/ax-build-nodes.md:216,243,301`. The numbers were checked against that note:

```console
$ sed -n '216p;243p;301p' docs/re/notes/ax-build-nodes.md
| `0x0` (depth) | `mov x2, #0x0` before `bl AXTree.dump` | traversal starts at relative depth 0 |
| `cmp x8, #0x3f` = **63** | walker `adds x8, depth, #1; cmp x8, #0x3f; b.gt` | maximum traversal depth |
8. Node cap 4000 and depth cap 63 live in the walker, not here; the text cap 2 MiB lives in

$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
```

## Observed values

From `fixtures/kimicu-0.7.10/ax/depth-bound.json`, verbatim:

- `"function": "AXTree.dump"`
- `"depth_start": 0`
- `"compare": "cmp x8, #0x3f"`
- `"max_depth": 63`
- `"asserts": "the traversal cap is 63, not 64"`

The comparison is against `0x3f`, which is 63, after the walker increments depth
(`adds x8, depth, #1`). A cap of 64 would compare against `0x40`; the binary does not.

The committed protocol artifact disagrees with the binary. In
`artifacts/kimicu-uds-protocol.json` the value is `"axMaxDepth": 64`. The notes say the cap is 63;
the artifact says 64. The fixture settles that conflict in favour of the binary.

## Decision

`RD-5` selects **depth 63** for the target. `cu-macos::ax::MAX_DEPTH` must be 63, and the truncation
reason and `node_count` follow from that bound.

This does not flip the `ax02` parity row. The row stays `unverified` until `RT28` authors
`ax::ax02_depth_bound`; the fixture supplies the expected value, not a green test. Against the binary
note the target at 63 will read `match`. Against the artifact's 64 it will read `fixed`, and the
divergence must be registered rather than silently inherited — the artifact is not the oracle.

The evidence's limit is the build it came from: 0.7.6, not the pinned 0.7.10. Any later claim that
0.7.10 itself caps at 63 needs its own read-only check of that binary.

## What depends on it

- `RT28` (RE2) — writes `ax02_depth_bound` and the depth case of the 4,000-node scaling fixture.
  `U-20` closes there.
- `RE2` observation plane — `MAX_DEPTH`, truncation reasons and `node_count` in every `get_app_state`
  and `get_window_state` reply.
- `RT76` (RE8) — capture sources must match `ax01` bounds, including depth 63.
