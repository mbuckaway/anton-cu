# 13-state-schema

**Status:** PASS (4/4 state-file checks; `U-48` closed 2026-12-22 by static schema recovery from the
installed 0.7.10 binary; the desktop-access source schema remains unrecovered under RD-14).
**Probe:** pin the update state and recovery-journal schemas, and record the desktop-access and
`drag_paths` shapes as either source facts or registered target choices (`RT04`, RE9 `RT131`; `U-48`,
`D-20`, `D-21`).
**Evidence kind:** runtime probe of the installed 0.7.10 (a read-only `stat` of the state root on
2026-12-13) plus static disassembly of the installed 0.7.10 binary on 2026-12-22 (Swift
`CodingKeys`/`encode`/`init(from:)` functions via `r2ghidra`; see `docs/re/pdg/` and the addresses
below). The binary pin is unchanged: Mach-O arm64, sha256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`.
**Recorded:** 2026-12-13 (runtime); 2026-12-22 (static schema recovery).

## Citation

Fixture: `fixtures/kimicu-0.7.10/update/state-schemas.json` (manifest row `up04`), `"kind":
"runtime"`, `state_root` `~/Library/Application Support/KimiCU/`.

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (49 fixtures, runtime 0.7.10, pin bc3567cf...)
```

The fixture is the record of the runtime stat: each inspected entry has `"present": false` and
`"size": null`, which is what the probe observed. Absence is evidence; an empty file would have had a
size. The static fields are recorded under `schemas` and `static_file_names`.

## Observed values

Runtime stat of the state root on 2026-12-13, verbatim:

- `update-state.json` — `"present": false`, `"size": null`
- `auto-upgrade-status.json` — `"present": false`, `"size": null`
- `pending-upgrade.txt` — `"present": false`, `"size": null`
- `manual-upgrade-v2.lock` — `"present": false`, `"size": null`

Static schema recovery from the installed 0.7.10 binary on 2026-12-22:

- **`update-state.json`** — `kimi_cu.UpdateCheck.State` (`CodingKeys` at `0x1005af8bc`,
  `encode(to:)` `0x1005adc30`, `init(from:)` `0x1005afa40`, `saveState` `0x1005af2c0`):
  `{latestVersion: String, checkedAt: Double, sourceID: String?}`.
- **`auto-upgrade-status.json`** — `kimi_cu.AutoUpdater.Outcome` (`CodingKeys` `0x1004bc818`,
  `encode(to:)` `0x1004b9318`, `init(from:)` `0x1004bc90c`; nested keys `_0` at
  `0x1004b968c`/`0x1004b9790`): `{"succeeded":{"_0":"<String>"}}` or
  `{"failed":{"_0":"<String>"}}`.
- **`pending-upgrade.txt`** — `kimi_cu.Upgrade.markerPath` (`0x100541278`): a marker file, not a
  JSON schema.
- **`update-recovery.json`** — `kimi_cu.UpdateJournal.State` (`CodingKeys` `0x1005c1778`,
  `encode(to:)` `0x1005bb468`, `init(from:)` `0x1005c1b10`):
  `{ownerPID: Int32, ownerStartedAt: Double, backup: String, destination: String, previousApp:
  String?, original: Identity?, candidate: Identity, phase: Phase}` with `Phase` raw values
  `beforeSwap`, `newServicePending`, `rollbackPending`, `committed` (`Phase.init(rawValue:)`
  `0x1005c13b8`, cases at `0x100704f20`).
- **Legacy journal shape** — `kimi_cu.UpdateJournal.LegacyState` (`CodingKeys` `0x1005c20a8`,
  `encode(to:)` `0x1005bb6d8`, `init(from:)` `0x1005c2378`): `{ownerPID, ownerStartedAt, backup,
  destination, phase, targetVersion}`.
- **`UpdateJournal.Identity`** — keys `device`, `inode`, `birthSeconds`, `open-runtime-directory`
  (`CodingKeys` `0x1005c1414`; the last value is the string at `0x100612910`). The field types beyond
  the key names were not settled and are recorded as `unobserved` in the fixture.
- **Helper identity** — `kimi_cu.AutoUpdater.HelperIdentity` (`CodingKeys` `0x1004bc5c0`,
  `encode(to:)` `0x1004b91fc`, `init(from:)` `0x1004bc6c4`): `{pid: Int32, ownerStartedAt: Double}`.
- **Other observed file names** — `update-recovery.unresolved.json` (and the prefix
  `update-recovery.unresolved-`), `manual-upgrade.lock`, `manual-upgrade.pid`, `auto-upgrade.pid`,
  `cancel-auto-upgrade`, `upgrade-activity` (the recording lease area).

Fixture `observed`: `"no update state file exists on this host; the 0.7.10 app has not run its
updater. The field-level schemas were recovered statically from the installed 0.7.10 binary ..."`.
Fixture `open`: `"none: U-48 schema fields recovered; fields whose types were not settled are marked
unobserved and are target-versioned only by a proposed D-entry"`.

One further fact is an absence, recorded as such:

- The **desktop-access** source schema is unrecovered (`U-49` remains retired under RD-14; the
  filename and `UnifiedState` shape were never observed).

## Decision

`U-48` is **closed**: the update state, status and recovery-journal schemas are pinned in the fixture
from the installed 0.7.10 binary. `UpdateJournal.Identity`'s `device`/`inode`/`birthSeconds` types
were not settled by the evidence and are marked `unobserved`; if the target needs a concrete type
there, it is a target-versioned field recorded as a proposed D-entry (RD-14 precedent), never
fabricated as a source fact. *(RE10 RT98, 2026-12-23: the opaque JSON-value choice is now registered
as **D-26** in `docs/PARITY.md` §Divergences.)*

The two shapes that are target choices, not facts (unchanged):

- **RD-14 (desktop-access envelope).** The target writes `desktop-access.json` as a versioned
  envelope `{version, enabled, updated_at}`. The source schema is unrecovered; this is a deliberate
  target divergence and its parity row is `fixed`, not `match`.
- **RD-13 (`drag_paths` result envelope).** The target adds a top-level `ok` to the result. The source
  struct omits `ok` even though its schema advertises it; the divergence is deliberate and the row is
  `fixed`. `U-17` stays retired.

Neither choice is evidence about what 0.7.10 wrote. They are recorded here so a later reader does not
mistake either envelope for an observed source fact.

## What depends on it

- `RT93` (RE9) — update intake; `up04_update_state_schemas` asserts the fixture-pinned schemas.
- `RT95` (RE9) — update fence and the six update UI states, which read the same state files.
- `RT72` (RE7) — mode-correct state; writes the RD-14 envelope with 0600 mode.
- `RT45` (RE4) — `drag_paths`; returns the RD-13 top-level `ok`.
- `RT103` (RE10) — UI/update parity audit; re-reads `U-48` (closed) and the retired `U-49`.
- `RE9` — entry requires the `RT04` fixture committed and hashed; the update schemas are pinned in
  `fixtures/kimicu-0.7.10/update/state-schemas.json`.
