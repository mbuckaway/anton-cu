# 16-fixture-verifier

**Probe:** RT07 — offline verifier for the committed fixture tree.
**Status:** PASS (behaviour and both negative cases observed). No network is used.
**Run:** 2026-12-13 on the capture host.
**Evidence kind:** shell runs of `scripts/fixtures-verify.sh` against the real tree and two
throwaway copies.

## Command and behaviour

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
exit=0
```

**Updated (2026-12-14):** the same verifier now passes over the expanded tree:
`fixtures-verify: OK (30 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)`.
The probe record above keeps the 2026-12-13 observation (18 fixtures) as run.

The script (`#!/bin/bash`, `set -euo pipefail`, Bash 3.2 compatible) takes an optional
fixture root, defaulting to `fixtures/kimicu-0.7.10`. It:

1. requires the root and `manifest.json`; validates the pin block (40-hex `repo_commit`, 64-hex
   `binary_sha256`, non-empty `runtime_version`);
2. re-hashes each pinned artifact under `artifacts/` against `pin.artifacts`;
3. compares `manifest.fixtures[].path` with every `*.json` under the root except `manifest.json`,
   so a missing **or extra** file fails;
4. fails on an empty fixture selection;
5. re-hashes every listed fixture and checks `kind` is `runtime`, `static` or `mockup`;
6. prints one `OK (N fixtures, runtime …, pin …)` line. No curl, no network call.

## Manifest shape

`fixtures/kimicu-0.7.10/manifest.json` has two top-level blocks:

```json
{
  "pin": { "repo_commit": "<40-hex>", "binary_sha256": "<64-hex>",
           "runtime_version": "0.7.10", "artifacts": { "<name>": "<sha256>" } },
  "fixtures": [ { "path": "<relative>", "sha256": "<sha256>", "kind": "runtime|static|mockup",
                  "capture": "<provenance>", "asserts": "<assertion>", "row": "<parity row>" } ]
}
```

The pin records evidence commit `bc3567cf…`, binary `30185f52…7398`, runtime `0.7.10`, four
artifacts and 18 fixtures at the probe (30 fixtures on 2026-12-14; the pin block is unchanged).
`docs/PARITY.md:62` keeps oracle commit `f798259…` as the ancestor and source of evidence commits,
so the two commit values are consistent; the binary SHA-256 matches.

## Three runs

| Run | Command | Observed | Exit |
|---|---|---|---|
| Clean pass | `bash scripts/fixtures-verify.sh` | `OK (18 fixtures, runtime 0.7.10, pin bc3567cf…)` | 0 |
| One-byte tamper | temp copy, append one space to `uds/hello-0.7.10.json`, run with that root | `FAIL: uds/hello-0.7.10.json hash a07723d2… != pinned 86f346f0…` | 1 |
| Empty selection | temp root with the same pin and `"fixtures": []`, no other JSON | `FAIL: empty fixture selection` | 1 |

The negative runs used `/tmp` copies; the repository tree was not modified. A missing or extra
JSON file fails at the manifest/tree diff step (code path read, not separately run).

## Decision / blocking

- `scripts/fixtures-verify.sh` is the single canonical verifier (`docs/PROJECTPLAN.md` RT07 and
  Phase-0 Exit; `docs/PARITY.md` §Capture). Every probe's acceptance runs it; do not add a second
  name or skip it.
- It is the local Phase-0 gate step. CI's `docs` job runs `scripts/check-docs.sh` only
  (`docs/CI-AND-RELEASE.md` §3.1), so it is not yet wired into CI; that is outside this task's
  acceptance. No blocking item: a hash failure means the tree and manifest disagree, and both are
  updated in the same change.

## Dependents

Every Phase-0 probe record (`RT01`–`RT08`) and the Phase-0 Exit; RE5 `RT57`, RE8 and RE10 `RT98`
also invoke it as the fixture gate.
