# 12-recording-privacy

**Status:** BLOCKING — B-8: the numeric→case map, the redactor rules and the secure-input handling are unrecovered.
**Probe:** capture the recording privacy semantics before the filter, redactor and secure-input code
is written (`RT03`; `U-39`, `U-41`, `U-42`, `B-8`).
**Evidence kind:** static. The disposition map is from the historical 0.7.6 decompilation; the
redactor and secure-input fixtures record `"source": "not recovered"` and hold no values. No runtime
probe of the installed 0.7.10 produced privacy evidence. Synthetic data only.
**Recorded:** 2026-12-13.

## Citation

Fixtures: `fixtures/kimicu-0.7.10/recording/disposition-map.json`,
`fixtures/kimicu-0.7.10/recording/redactor.json`,
`fixtures/kimicu-0.7.10/recording/secure-input.json` (manifest rows `rec07`, `rec09`, `rec10`).

The disposition fixture cites `docs/re/pdg/pdg-recordfilter_disp.c` and
`pdg-recordfilter_pid.c:63`. The keep path was read back:

```console
$ sed -n '61,63p' docs/re/pdg/pdg-recordfilter_pid.c
                        sym....sSaySSGWOs(&iStack_78);
                        sym.imp.swift_bridgeObjectRelease(iVar8);
                        return 0x43;

$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
```

## Observed values

`disposition-map.json`, verbatim:

- `"pid_path_keep": "0x43"` — the own-pid path returns 67 and keeps the event.
- `"default_drop": "0x80"` — 128 is the default and drops the event.
- `"case_values_recorded_by_the_sheet": ["0x00", "0x43", "0x02", "0x01", "0x80"]`
- `"mapping_complete": false`
- `"blocking": "BLOCKING B-8 — the full numeric→case mapping is unrecovered"`

`0x00`, `0x02` and `0x01` are raw values. The target's filter order expects cases such as excluded
app, excluded URL domain, blocked URL domain, missing app, private browsing, non-external-browser and
private-window marker, but the fixture does not say which raw value maps to which. Assigning them by
position would invent a contract.

`redactor.json`, verbatim: `"patterns": null`, `"replacement_token": null`, with
`"blocking": "BLOCKING B-8 — redactor rules are unrecovered; RE8 cannot cut over on a guess"`.

`secure-input.json`, verbatim: `"secure_input_handling": null`, with
`"blocking": "BLOCKING B-8 — secure-input payload handling is unrecovered"`.

## Decision

No decision is possible for the redactor or secure-input handling. The target does not pick a
pattern set, a replacement token, or a drop/redact/store-empty rule for secure fields. Doing so
would ship a privacy guess.

For dispositions, only two facts carry: `0x43` keeps on the own-pid path, `0x80` drops as default.
The target's disposition order is a design decision documented elsewhere; the raw encoding stays
unmapped until B-8 is closed.

## What depends on it

- `RT79` (RE8) — recording filter. `rec07_disposition_order` cannot be pinned without the full map;
  `RE8` does not start this task while B-8 is open.
- `RT80` (RE8) — redaction and secure input. `rec09_redactor_rules` and `rec10_secure_input_payload`
  stay blocked; a secure field must never write plaintext, so no guess is safe.
- `RT101` (RE10) — input parity audit; stops on the B-8 line when the privacy fixtures are absent.
- `RE8` — entry requires the three fixtures committed and verified; with B-8 open the epic stops
  before `RT79` and the Phase 8 Exit cannot be claimed.
