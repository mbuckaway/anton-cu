# 12-recording-privacy

**Status:** PASS — B-8 resolved (RD-17). The disposition encoding, the 13-rule English-script redactor table (one CJK source rule excluded) and
the secure-input no-text rule were recovered from the pinned 0.7.10 binary on 2026-12-14 and are
committed in `fixtures/kimicu-0.7.10/recording/`; the target implements the recovered rules in RE8 `RT79`/`RT80` (not implemented at this revision).
**Probe:** `RT03`; the recovered rules are pinned by RE8 `RT79`/`RT80`, audited by RE10 `RT102`,
and the rows `rec07`/`rec09`/`rec10`.
**Evidence kind:** static re-disassembly of the pinned 0.7.10 binary
(sha256 `30185f52…7398`) plus the shipped prompt guidance. Synthetic data only.
**Recorded:** 2026-12-14.

## Citation

Fixtures: `fixtures/kimicu-0.7.10/recording/disposition-map.json`,
`fixtures/kimicu-0.7.10/recording/redactor.json`,
`fixtures/kimicu-0.7.10/recording/secure-input.json` (manifest rows `rec07`, `rec09`, `rec10`).

The disposition fixture cites `docs/re/pdg/pdg-recordfilter_disp.c` and
`pdg-recordfilter_pid.c:63` as historical corroboration. The keep path was read back:

```console
$ sed -n '61,63p' docs/re/pdg/pdg-recordfilter_pid.c
                        sym....sSaySSGWOs(&iStack_78);
                        sym.imp.swift_bridgeObjectRelease(iVar8);
                        return 0x43;

$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (18 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
```

## Observed values

`disposition-map.json`:

- `RecordFilter.disposition(for:)@0x1001f0308` and
  `RecordFilter.disposition(pid:app:window:)@0x1001f0660` return the constants
  `0x00@0x1001f06f8`, `0x80@0x1001f08ac/0x1001f08ec/0x1001f09cc`, `0x43@0x1001f09a4`,
  `0x02@0x1001f09bc`, and `0x01@0x1001f09e4`.
- `RecordDisposition.reason.getter@0x1001efe4c` decodes bits 6–7
  (`ubfx w8,w0,#6,#2`; class 0 or 1 → `w0 & 0x3f`, any other class → 4). Bits 6–7 are the
  disposition class; bits 0–5 are the payload/reason tag.
- Reflection case names are `record`, `suppressed`, `dropped`; the five `SuppressionReason` raw
  strings are `application_excluded`, `private_browsing_excluded`, `url_excluded`,
  `url_policy_blocked`, `browser_capture_private_page_excluded`.
- The per-case byte mapping is pinned by RE8 `RT79` with a live recording.

`redactor.json`:

- `RecordReplayCore.Redactor.redactLines@0x10020bd48` and `@0x10020c334` carry 14 ordered rules in
  the source; the target adopts the 13 English-script rules: bearer; AWS `AKIA`/`ASIA`; `sk-` API
  keys; GitHub tokens/PAT/Slack/Google `AIza`/Stripe/`eyJ`; English `key=value` password/secret/token;
  national ID validated by `isValidChineseID`; phone; credit card validated by `passesLuhn`. The
  source's one CJK key=value rule is excluded by the English-only product decision.
- The key-value rules preserve the matched key and separator and replace only the value with
  `[REDACTED_SECRET]`. Replacement tokens are `" [REDACTED_BEARER_TOKEN]"`,
  `[REDACTED_AWS_ACCESS_KEY]`, `[REDACTED_API_KEY]`, `[REDACTED_SECRET]`,
  `[REDACTED_ID_NUMBER]`, `[REDACTED_PHONE]`, `[REDACTED_CREDIT_CARD]`.
- `redactLines` maps each line through `redact(String)`; the rule table and validators are pinned
  by RE8 `RT80`.

`secure-input.json`:

- `MacCapture.SecureInputProbing`, `MacCapture.SystemSecureInputProbe.ownerPID()@0x100125d68`,
  and `MacCapture.RecordingCoordinator.pollSecureInput@0x10011ad90`; the probe key is
  `kCGSSessionSecureInputPID` and the event field is `RecordedEvent.secureInput: Bool?`.
- The shipped rule: a `text_input` with `secureInput: true` carries no text because it was typed
  into a password field. The target event is emitted with `secureInput: true` and no text payload;
  RE8 `RT80` pins it.

## Decision

RD-17 adopts the recovered rules verbatim: the `[class:2][payload:6]` disposition encoding over
the recovered constants, the ordered 13-rule English-script redactor table with its replacement tokens and
validators, and the secure-input no-text rule. The fixtures are committed synthetic-and-static
evidence; the target tests for `rec07`/`rec09`/`rec10` remain RE8 `RT79`/`RT80` until
those tests land, so the rows stay `unverified` but B-8 is closed and no guess is required.

## What depends on it

- `RT79` (RE8) — recording filter: implement the recovered disposition encoding; `rec07_disposition_order`
  pins it against the committed fixture.
- `RT80` (RE8) — redaction and secure input: implement the 13 English-script rules and their
  replacement tokens, and the no-text rule for `secureInput:true`; `rec09_redactor_rules` and
  `rec10_secure_input_payload` pin them against the committed fixtures (`docs/PARITY.md` U-41/U-42
  map both `rec09` and `rec10` to `RT80`).
- `RT102` (RE10) — recording parity audit: re-runs `U-37`…`U-42`, including the redactor and
  secure-input rules (`rec09`/`rec10`).
- `RE8` — entry requires the three fixtures committed and verified (they are); the rows flip only
  when their RE8 gate tests are green.
