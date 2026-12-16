# 13-state-schema

**Status:** PASS (4/4 state-file checks; the update-state and recovery-journal schemas stay unobserved and the desktop-access source schema is unrecovered, so `U-48` stays open).
**Probe:** pin the update state and recovery-journal schemas, and record the desktop-access and
`drag_paths` shapes as either source facts or registered target choices (`RT04`; `U-48`, `D-20`,
`D-21`).
**Evidence kind:** runtime probe of the installed 0.7.10 — a read-only `stat` of the state root. No
static re-disassembly was used for the update files.
**Recorded:** 2026-12-13.

## Citation

Fixture: `fixtures/kimicu-0.7.10/update/state-schemas.json` (manifest row `up04`), `"kind":
"runtime"`, `state_root` `~/Library/Application Support/KimiCU/`.

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
```

The fixture is the record of the stat: each entry has `"present": false` and `"size": null`, which is
what the probe observed. Absence is evidence; an empty file would have had a size.

## Observed values

Files checked under the state root, verbatim:

- `update-state.json` — `"present": false`, `"size": null`
- `auto-upgrade-status.json` — `"present": false`, `"size": null`
- `pending-upgrade.txt` — `"present": false`, `"size": null`
- `manual-upgrade-v2.lock` — `"present": false`, `"size": null`

Fixture `observed`: `"no update state file exists on this host; the 0.7.10 app has not run its
updater, so the schema stays unobserved; the recovery journal is recorded unobserved/unrecovered
with no file and schema null"`. Fixture `open`: `"U-48"`.

The fixture records the recovery journal explicitly under `recovery_journal`: `"file": null`,
`"present": false`, `"schema": null`, and `"observed": "unobserved/unrecovered: no
recovery-journal file was present on this host and no schema was captured"`. No schema is
claimed. `U-48` stays unverified and is deferred to RE9 `RT93`/`RT95` (and the RE10 `RT103`
audit), per `docs/PARITY.md` U-48.

One further fact is an absence, recorded as such:

- The **desktop-access** source schema is unrecovered (`U-49` remains retired under RD-14; the
  filename and `UnifiedState` shape were never observed).

## Decision

`U-48` stays unverified (deferred to RE9 `RT93`/`RT95`; the RE10 `RT103` audit re-reads it). No
update-state or recovery-journal schema is pinned, and none is fabricated from the plan's prose; the
fixture records the absent files and the unobserved/unrecovered recovery-journal entry (`file:
null`, `schema: null`). The task that needs the fixture stops at `U-48` rather than guessing field
names.

The two shapes that are target choices, not facts:

- **RD-14 (desktop-access envelope).** The target writes `desktop-access.json` as a versioned
  envelope `{version, enabled, updated_at}`. The source schema is unrecovered; this is a deliberate
  target divergence and its parity row is `fixed`, not `match`.
- **RD-13 (`drag_paths` result envelope).** The target adds a top-level `ok` to the result. The source
  struct omits `ok` even though its schema advertises it; the divergence is deliberate and the row is
  `fixed`. `U-17` stays retired.

Neither choice is evidence about what 0.7.10 wrote. They are recorded here so a later reader does not
mistake either envelope for an observed source fact.

## What depends on it

- `RT93` (RE9) — update intake. `up04` is fixture-gated on `U-48`; with no state file observed, the
  row stays unverified and the schema cannot be claimed. `U-48` names the recovery-journal schema
  too; the fixture records it explicitly as unobserved/unrecovered with no file and schema null.
- `RT95` (RE9) — update fence and the six update UI states, which read the same state files
  (`U-48` deferred here for the state-file gate).
- `RT72` (RE7) — mode-correct state; writes the RD-14 envelope with 0600 mode.
- `RT45` (RE4) — `drag_paths`; returns the RD-13 top-level `ok`.
- `RT103` (RE10) — UI/update parity audit; re-reads `U-48` and the retired `U-49`.
- `RE9` — entry requires the `RT04` fixture committed and hashed; the update schemas remain open
  until `U-48` is closed on a host where the updater has run.
