# Review findings — Anton-CU planning doc set

Round-by-round record of the adversarial review of the doc set. Findings are grouped by
disposition. This is the skill's own review swarm (plan-create Phase 5/7), not the user-invoked
`plan-review` skill.

## Round 1 — finder swarm (6 disjoint surfaces)

Six `adversarial-reviewer` agents audited disjoint surfaces, each with an evidence-backed
refutation pass (candidate findings were self-refuted where the evidence contradicted them).
Survivors below are the confirmed findings.

### Edited inline

Findings were fixed in the cited documents by five single-writer fixer agents over disjoint file
sets; representative dispositions (full detail in the cited files):

- **Attachment `sha256`** — now `RD-12` (deliberate target divergence; source omits it). Resolved
  `B-3`; `PARITY.md` `shot11` is `fixed` (`D-19`); `REQUIREMENTS.md` `R-44` updated.
- **`drag_paths` `ok`** — now `RD-13`; `PARITY.md` `res06` `fixed` (`D-20`); `U-17` retired.
- **Desktop-access versioned envelope** — now `RD-14`; `U-49` retired (`D-21`); `R-73` cites it.
- **Browser bridge exclusion** — the design narrative, architecture, requirements, parity, CI,
  provenance docs and mockup copy now all mark the bridge excluded (`RD-10`) with only the
  `Browser bridge` presentation-only route; the two WebBridge docs are provenance-only.
- **Route title** — frozen title is `Browser bridge` (matches `mockups/src/screens/registry.ts`).
- **Settings writes** — `settings.get` / `settings.set` added to the RD-4A admin op set; the shell
  never writes service state directly.
- **CI release correctness** — added a `Release success` aggregator, tag-new/immutability guards,
  annotated-tag peeling, `core-linux` non-zero count assert, §5.8 round-trip checks, argv/chmod
  fixes, Swift `NWListener` scan, unsigned-override `strings`/`nm` assert, and step-level `if:` ban.
- **WBS-100%** — closed RE9 `up05`/`up06`, R-19 admission bounds, R-110 six core traits, RE1
  self-dependency, Phase 2 entry, `shot08`, and the milestone/line-budget/map gaps.
- **UI registry generator** — comment stripping, `^[a-z0-9-]+$` validation, diff sign fix, and a
  self-test; JSON regenerated (9 screens / 83 controls).
- **Parity citations** — the four `match` rows that cited only gitignored `docs/re/notes` gained
  committed citations; counts corrected to 108 match / 21 fixed / 42 unverified; stray citations
  and wrong line references fixed.
- **Use Safari MCP toggle** — a post-review design addition that amends Q12: the Dashboard toggle
  (off by default) is the only writer of third-party agent config, through per-agent adapters
  (Claude Code CLI, Codex `toml_edit`, Gemini JSONC) with absent/equivalent/conflict ownership and a
  journal + backup + read-back + rollback contract. Recorded as `RD-15`, `RFR-13`, `R-116`–`R-119`
  and `RT107`–`RT112`; the per-agent connect switches stay copy-only. Anton-CU never wraps, spawns
  or proxies Apple's Safari MCP server.
- **Safari automation status** — a post-review design addition (2026-12-12): the Dashboard's
  `Safari automation` line and `Check status` button (`R-120`, `RT113`, the `mcp.safari.check` admin
  op). There is no read-only API for Safari's "Allow remote automation" (`--diagnose` is a logging flag,
  `--enable` mutates, the private `WebDriver.framework` exposes no state, the container prefs are
  TCC-gated), so the line is a `~/Library/WebDriver/com.apple.Safari.plist` hint plus a user-initiated
  `POST /session` probe; a missing hint or a failed handshake is never rendered as "off". UI registry
  regenerated (9 screens / 90 controls).
- **Safari automation recipe — verified** (2026-12-12, Safari 27.2.1 / macOS 27.2.1): writing
  `AllowRemoteAutomation = true` into `~/Library/WebDriver/com.apple.Safari.plist` **does** enable the
  setting; the sequence that works is write the plist, then quit Safari fully (Cmd+Q) and reopen it,
  after which the WebDriver probe (`safaridriver -p <port>` + `POST /session`) returns a session id
  (`probe: ENABLED (session C065A7D1-…)`); `safaridriver --enable` was not needed. Safari 27.2 labels
  the checkbox **Allow remote automation and external agents**. A *running* Safari can accept the
  request and then time out after ~30 s (`The session timed out while connecting to a Safari
  instance`), which is `Unknown`, not "not enabled" — which is why `scripts/enable-safari-mcp.sh` now
  distinguishes `TIMED OUT / UNKNOWN` (HTTP `000` / curl `28`) from the literal
  `Allow remote automation` gate message. `~/Library/WebDriver` is a protected/TCC location, so the
  helper is user-run. Recorded in `R-120`, RD-15, `DESIGN.md` §6.4A, the `UI-CONTRACT` route-04 card
  (now four steps) and the new `docs/runbooks/safari-automation.md`; the registry counts are unchanged
  (9 screens / 90 controls). Historical: superseded 2026-12-31 — the plist write/Full Disk Access path
  is removed by the zero-FDA Safari setup design (`mcp.safari.check` is FDA-free and never reads the
  plist; automation is user-enabled in Safari Settings); see the 2026-12-31 zero-FDA round below.
- **Safari helper — Kimi Code config option** (2026-12-12): `scripts/enable-safari-mcp.sh` gained a
  `kimi` / `kimi-remove` action and a `--kimi` flag (with `enable` / `all` / `disable`) that add or
  remove the `safari-mcp` stdio entry (`/usr/bin/safaridriver --mcp`) in Kimi Code's
  `~/.kimi-code/mcp.json` — which Kimi Code reads at startup, so a new session is needed. The helper
  merges into `mcpServers` and preserves other servers, backs the file up, writes atomically, keeps
  mode `0600`, and refuses (rather than overwrites) a `safari-mcp` entry with different values.
  Tested against a temporary `mcp.json` (add, idempotent re-add, conflict refusal, remove);
  `KIMI_MCP_FILE` overrides the path for tests.
- **Kimi Code becomes a fourth agent adapter** (2026-12-12): `R-117`/`RD-15`/`DESIGN.md` §6.4A now
  cover Kimi Code at user scope — `$KIMI_CODE_HOME/mcp.json` when the service's environment sets it,
  else `~/.kimi-code/mcp.json`; a plain JSON merge with no `type`/`transport`; detection by
  `bin/kimi` or `kimi` on `PATH` plus `kimi --version`, with `/Applications/Kimi.app` explicitly
  rejected as a signal; an unparsable or untrusted file refused with no partial write. UI: the
  `agent-kimi` / `toggle-agent-kimi` rows and a Kimi config block on route 05. `RT114` added;
  requirements 107 → 109, tasks 113 → 116.
- **Safari automation is written by Anton-CU, not only observed** (2026-12-12): `RD-16`, `R-121`,
  `R-77` and `RT115`/`RT116` make the service the writer (`mcp.safari.enable`), gated on Full Disk
  Access (`kTCCServiceSystemPolicyAllFiles`, probed with `open(O_RDONLY|O_DIRECTORY|O_CLOEXEC)`, never
  `stat`), with a backup, atomic write, read-back, rollback and journal. This reverses the earlier
  "Anton-CU never turns it on" disposition above: that text is kept as history, and the runbook,
  `DESIGN.md` §6.4A, `README.md` and `KIMI-WEBBRIDGE-EXTENSION.md` now say the product performs the
  write. The user-run helper remains the zero-grant manual fallback. FDA is all-or-nothing on macOS
  27.2, which the UI copy states; `PR-16` tracks the launch-agent grant risk. Historical: superseded
  2026-12-31 — the zero-FDA Safari setup design removes the FDA probe, the plist write/backup and
  `mcp.safari.enable` (frozen admin ops 16: 11 + 5); `PR-16`/`RT161` are closed as superseded; see
  the 2026-12-31 zero-FDA round below.
- **Restart-Safari dialog** (2026-12-12): `restart-safari-dialog`, `check-safari-restart`,
  `dismiss-restart-safari`, `open-safari` on route 01. Instruct + Check Again only: quitting Safari
  for the user would need the Automation grant plus `NSAppleEventsUsageDescription`, and a signal
  would lose private windows and downloads. Check Again re-reads `launchDate` and never probes.
  UI registry regenerated (**9 screens / 101 controls**, from 90).
- **Control spec frozen at 119 controls, schema 2** (2026-12-12): `mockups/src/screens/control-spec.json`
  is the single UI source — 119 controls (26/11/9/19/16/7/8/10/13 by screen), schema `version: 2` —
  generated into `docs/ui-control-registry.json` and `docs/ui/UI-INVENTORY.md`. The frozen `docs/ui/`
  set is `README`, `UI-INVENTORY`, `UI-DATA-MAP`, `UI-DESIGN-SYSTEM`, `UI-BEHAVIOUR`, `UI-COPY-DECK`,
  `UI-GEOMETRY`, `UI-LOCALISATION` and `UI-GAP-REGISTER`, with `node scripts/gen-ui-registry.mjs
  --check` and `node scripts/measure-mockups.mjs --check` as the drift checks (the geometry check is a
  local/epic gate, not a merge-gate step). All thirteen previously unfrozen UI points are closed
  (`UI-CONTRACT.md` §6; `ui/UI-GAP-REGISTER.md`). The **83**, **90** and **101** control figures
  recorded earlier in this file are historical counts from intermediate revisions, not the current
  contract; the per-route section is now `UI-CONTRACT.md` §3 and the generated inventory, not the
  retired §4 tables.

### Resolved via AskUserQuestion

None in round 1 — the architecture forks (UI stack, arm64, 1.0 scope) were settled before the
review and recorded in `ARCHITECTURE.md` / `PROJECTPLAN.md`.

### BLOCKING

Remaining blockers are all owner- or evidence-gated and do not block the doc set itself:

- `PARITY.md B-1` — MCP observation-state bound is prose-only in the source; needs a source
  re-derivation or a design amendment.
- `PARITY.md B-5` — `debug_tap` release-gating needs an explicit decision (target chose
  release-disabled; needs an RD).
- `PARITY.md B-7` — AX depth (63 vs 64) and snapshot `nodes` offset need a read-only
  re-disassembly before `U-20`/`U-22` fixtures can be authored.
- `PARITY.md B-8` — recording privacy semantics (disposition map, redactor, secure input) are
  unrecovered; the recording surface cannot cut over until they are.
- `PARITY.md B-10` — the doc set and fixtures are untracked at the pin (F-9); a clean clone cannot
  reproduce parity capture. Closed by committing the doc set (Phase 8).
- `CI-AND-RELEASE.md SIGN-1` — the six signing secrets and the identity variable are absent on the
  host and in the repo; the first signed release is gated on the owner adding them.

### Refuted

Candidate findings dropped by the finders' own refutation pass included the "108 vs 109 match
rows" (resolved to 108 after RD-12/13/14 moved rows to `fixed`), the "XPC still a live channel"
and "bridge excluded" false-positive claims, and several UI/registry false positives now corrected.

## Over-engineering check

`none` after round 1. The fixes removed speculative surface (bridge, `ws://` address, manifest-key
claim) rather than adding it; the crate seam and the 90/90 gate are present requirements (Windows/
Linux by other agents; the global Rust gate); the 12-section epic sheets/prompts are the plan-create
contract.

## Round 2 — completeness critic (final gate)

A `completeness-critic` audited all 51 Markdown files, both scripts, and the rendered diagrams. It
found 21 gaps (1 P0, 6 P1, 14 P2). All P0/P1 and the material P2s were dispositioned in a
single-writer fix pass; the docs-integrity check that has since been removed (2026-12-21) verified
them.

- **P0 — B-10 closure ambiguity** — RE1/RE8/RE10 disagreed on who closes B-10 (doc set untracked at
  the pin). Canonical: B-10 is closed by the plan's close-out commit (Phase 8), which precedes RE1;
  no epic closes it.
- **P1 — docs-integrity blind spot** — the docs-integrity check (since removed 2026-12-21) scanned
  `docs/**/*.md` + `README.md` + `mockups/README.md` (recursive), asserted non-empty input, and
  checked duplicate definitions and orphans for RD/RFR/RE/RT ids.
- **P1 — CI gate bootstrap deadlock** — the merge gate no longer calls `scripts/release-macos.sh`
  (a RE9 deliverable); assembly/signing live only in `release.yml` `build-sign`.
- **P1 — residual `Browser connection`** — removed from the two diagrams (`.mmd` + regenerated
  `.svg`/`.png`), `PROJECTPLAN.md`, `RE6` sheet, and `UI-CONTRACT.md` (the frozen id
  `toggle-browser-connection` is kept, label changed).
- **P1 — README reachability** — added a `## Planning documents` section indexing all ten plan
  deliverables, runbooks, spikes, and epic artifacts.
- **P2 — runbook §-references, `.agents/` companion paths, `fixtures-verify` vs `.sh` naming,
  `G-`/`OPEN-` namespace scoping, stale spike note, mockup subtitle over-claim, RE6 §-references** —
  all corrected; the canonical fixture-verifier name is `scripts/fixtures-verify.sh`.

The docs-integrity check passed (the check was removed 2026-12-21): links OK (51 files, 81 links),
UI registry OK, ids OK (145 ids defined once and cited); `node scripts/gen-ui-registry.mjs --check` → 0.

## Confidence

**95%.** Two review rounds dispositioned every P0/P1 and the material P2s; the parity arithmetic
(108 match / 21 fixed / 42 unverified, 171 rows) is re-parsed and consistent; crate names, route
title, artifact names, and the ID register are clean; the docs-integrity check (since removed
2026-12-21) proved links, registry drift, and ID integrity. Residual risk is the five evidence-gated
blockers (B-1, B-5, B-7, B-8, B-10-pre-commit) and the owner-supplied signing credentials (`SIGN-1`),
none of which invalidates the plan.

## Round — UI doc wiring conformance (2026-12-13)

Ran the plan-create finder/refuter/completeness review over the UI-doc wiring change (ARCHITECTURE,
DESIGN, PROJECTPLAN, REQUIREMENTS R-92, all 11 epic sheets/prompts, the RE11 pair, and the
UI-reference check (then check 4; the docs-integrity script was removed 2026-12-21)). Four finders
returned findings; every P0/P1 was resolved inline.

### Edited inline

- **Check numbering.** The UI-reference check was **check 4** of the docs-integrity script (since
  removed 2026-12-21; id definition = 5, orphan = 6); all 77 doc references were corrected from
  "check 6" to "check 4", and RE11's id-check lines were corrected to 5/6.
- **Stale RE11 starting state.** The RE11 sheet/prompt claimed "five checks, no epic blocks, no
  index rows"; corrected to the then-current state (the UI-reference check existed, blocks and index
  rows were present), and RE11 stays Not started for the recurring audit/lock tasks only.
- **§2.3 subset vs epic blocks.** The "Referenced from" column was corrected to match the actual
  per-epic blocks (README RE1/RE6/RE11; GEOMETRY excludes RE4/RE5; DATA-MAP/BEHAVIOUR include RE10;
  GAP includes RE6; COPY-DECK RE6–RE11).
- **Weak check.** The UI-reference check (since removed 2026-12-21) then asserted: exactly ten
  canonical files; each referenced from ARCHITECTURE/DESIGN/PROJECTPLAN/RE6/RE11/README; every epic
  sheet and prompt carries a `docs/ui/` block; and no epic names a non-canonical UI doc. Negative and
  empty fixtures pass/fail accordingly.
- **Naming blind spot.** The naming scan now includes `STATUS.md` and `TODO.md`.
- **Copy/naming.** RE6 "Kimi row" → "Kimi Code row"; RE11 prompt runtime wording aligned to RD-7
  (no telemetry, no TCP listener, one user-initiated release download); prompt UI-contract heading
  standardised to `### UI contract (read first)`.

### Refuted

- "The UI-reference check is check 6" — it was check 4 in the script (since removed 2026-12-21).
- "No epic sheet/prompt outside RE11 carries a UI-reference block" — all 11 do.
- "Neither index carries the RE11 row" — both do.
- "check 6 enforces each epic's block with only canonical names" — the original check only grepped
  the whole file; the strengthened UI-reference check then enforced block presence and canonical
  names.

### Over-engineering check

None. The check was inline in the docs-integrity script (no separate script; removed 2026-12-21);
the per-epic `### 2.1` block is required by the self-contained epic-prompt contract. RE11 is
cross-cutting, not a fabricated phase.

### Confidence

**95%.** Counts (121 tasks / 11 epics / 11 phases), the ten-doc set (R-92), RT117–RT121, and the
reference gate were verified by the docs-integrity check (since removed 2026-12-21) and the finder
swarm. Residual risk is confined to the eight recorded UI residuals in
`docs/ui/UI-GAP-REGISTER.md` §4, none of which this change introduces. Superseded 2026-12-28: the
recorded UI residuals are dispositioned — `RC-05` Quit control closed by RE12 `RT164`, `RC-06`
HUD origin persistence closed by `RT165`, `RE6-O4` closed under fallback (a) by `RT166`; `OPEN-1`
and `PR-16` remain PENDING owner-run spikes `RT162`/`RT161` (the agent session lacks Full Disk
Access; procedures in `docs/runbooks/safari-automation.md`); see the 2026-12-28 closeout round
below. Superseded 2026-12-31: `PR-16`/`RT161` are closed as superseded by the zero-FDA Safari setup
design; `OPEN-1` stays copy-only and `RT162` remains the one open owner-run Safari Settings checkbox
verification (see the 2026-12-31 zero-FDA round at the end of this file).

## Round — epic-prompt gap closure (2026-12-13)

A 17-agent review of the eleven execution prompts (one reviewer per prompt plus six cross-cutting
reviewers) found gate commands that cannot run, entry conditions that cannot be true, an ownership
conflict, stale check-count claims and UI items with no owning task. Five plan-review finders,
thirteen refuters and a confidence audit reviewed this fix plan. The plan was approved and applied.

### Edited inline

- **Malformed jq count assert.** Replaced the `][].testcases` form with
  `[."rust-suites"[].testcases | length]` in seven prompt sites, eight task-sheet sites and the CI
  `core-linux` row. RE3/RE7/RE9/RE10, CI §4.1/§9 and the local-development runbook already carried
  the valid form and were left unchanged. RE4's exact-count asserts were preserved.
- **RE1 entry.** HEAD equality became `git merge-base --is-ancestor f798259 HEAD`. Added the oracle
  build gate: KimiCU 0.7.6 and `47eef14…` or `BLOCKING: ORACLE-BUILD`. The current host runs 0.7.10,
  recorded as an open entry condition, not a pass.
- **RE1 placement.** `ws01` runs in CI's `test` job on `macos-15`; the PARITY-row misname and the
  "Phase 8" close-out phrase were corrected; `fixtures-verify.sh` was moved out of the CI
  documentation job (that job was later removed 2026-12-21).
- **RE4 entry.** Removed `cu-core/src/input/` from the precondition, since RT35 creates it.
- **RE6 ownership.** The prompt now splits `tdd-swift-writer` (RT59–RT68 and the Swift halves of
  RT111/RT113/RT115) from `tdd-rust-writer` (RT107–RT115). The sheet scope guard allows the named
  Rust modules only. The writer table includes RT115.
- **RE10 counts.** The audit covers `R-01`…`R-121` and 109 active rows. RD-16 exists, so the next
  free RD is the one after it. Assertion F uses `dist/AntonCU.app` with `set -e` and a `test -f`.
  (Superseded 2026-12-24: the active requirement count is **110** — `R-01`…`R-121` plus `R-108A`;
  `R-47`/`R-76` retired/excluded by design — see `docs/PROJECTPLAN.md` §5.7.)
- **RE11.** The UI-reference check was described as the existing check everywhere; RT118
  characterizes and maintains it; the two fixtures append a bogus document and strip one epic's
  block, asserting the UI-reference-check diagnostic; RT121 records the lock-before-tag rule.
- **RE7.** DoD covers RT116; the plist asserts add `ProcessType` and `AssociatedBundleIdentifiers`;
  the TCC fallback is recorded.
- **RE8.** `rec15_hud_controls` moves to `swift test`, `ui06_recording_hud_route` is named, and
  `PARITY.md:410` records the Swift invocation.
- **RE9.** Blocks B and C are fail-loud; the test id is `settings-updates.update-state`; the Swift
  coverage claim and the premature minisign gate are removed.
- **RE5.** The override evidence is source-level with the release scan owned by RE9; D-07/D-08,
  ARCHITECTURE §4.4, UI-BEHAVIOUR §2.2 and the menu-owner block are cited.
- **RE3.** The four refusal cases are restored; the "five opens" count, the commit wording and the
  TCC dispatch route are corrected.
- **RE4.** U-36 and `input/burst-tag3.json` are added; the resolved `ANTON_CU_*` keys and the TCC row
  split are recorded.
- **UI ownership.** G-13 lands in RT63, motion and chrome ownership in RT59/RT68, `preview-paused`
  and the copy/geometry citations in the RE6 tasks.
- **Containment.** One rule now covers `R-115`, RD-7, ARCHITECTURE §2/§3/§7.2, PROJECTPLAN
  §1.1/§5.3, CI O-12 and the four prompt ban lists: listeners are banned everywhere; one
  user-initiated `TcpStream` client to the service's own `safaridriver` child is allowed in
  `cu-macos::safari_automation`, with a single module allow and a planted-listener test.
- **Dependency drift.** Removed the duplicated dependency columns from both `00-README` indexes.
  `PROJECTPLAN` §2.2 is the single source.
- **Stale check counts.** Replaced "five checks"/"check 6" UI-reference claims across RE3, RE7, RE9,
  RE10 and RE11.

### Refuted

- "RE3/RE7/RE9/RE10 carry the malformed jq assert." Their form is
  `[."rust-suites"[].testcases | length]`, which `jq` compiles and returns `true` on the fixture.
- "`git diff --check` is vacuous." It runs before the per-phase commits on a non-empty working-tree
  diff.

### Over-engineering check

None. The dependency columns were deleted instead of policed by a new script; no new id, gate,
script, phase or task was added.

### Verification

The docs-integrity check (removed 2026-12-21) → 0 (65 files, 270 links, 10 UI docs, 164 ids);
`node scripts/gen-ui-registry.mjs --check` → 0; `cd mockups && npm run typecheck && npm run build`
→ 0; the malformed-jq grep finds nothing; 121 unique `RT` ids and 11 register rows hold.

### Confidence

**95%.** The blocker set was verified by command and file reads; the plan review refuted two false
findings and resolved twelve surviving P1 defects before approval. Residual risk is line drift in
the edited prompts and the optional geometry check, which is recorded as an `OPEN` when
`playwright-cli` is absent.

## Round — RE2 spike and macOS 27.3 permissions roll-in (2026-12-15)

Scope: rolling `docs/spikes/17-observation-plane.md`, `docs/spikes/18-control-surfaces.md` and the
macOS 27.3 permissions review into `ARCHITECTURE.md`, `DESIGN.md`, `REQUIREMENTS.md`,
`PROJECTPLAN.md`, `CI-AND-RELEASE.md`, `PARITY.md`, the UI docs, runbooks, spikes, `STATUS.md`,
`TODO.md`, and the RE3–RE11 task sheets and execution prompts.

### Edited inline

- **Plan review (pre-execution).** Five finders (correctness, completeness, standards, test
  architecture, structure) plus refuters and a judge reviewed the plan before approval. The judge
  folded two proposed requirement IDs and two proposed task IDs into in-place amendments of `R-70`,
  `R-72`, `R-75`, `RT63` and `RT71`. The final plan adds only `RD-20`–`RD-22` and `Q15`; confidence
  re-scored 94% (approvable).
- **Round 1 (5 adversarial reviewers, 41 files).** Fixed inline:
  - `SIGN-1`, CI host/lane text and RE7 credential statements now distinguish the G2 identity on the
    golden host from the absent signed `AntonCU.app` build, CI secrets and notarization credentials.
  - `RD-20` and all dependent docs narrowed to the recorded accepted deviations (macOS 27.3/26C60 vs
    macOS 14, network on, daily-use user). Fixed display scaling and synthetic-app provisioning are
    recorded as unhosted/RT06 host-preparation items, not accepted deviations. Real-AX conformance
    is recorded as ENTRY for the planned `tcc-integration` lane; the golden-host ENTRY/bootstrap
    record is the signing/Accessibility proof in spike 17.
  - RE7 entry no longer requires a recorded `RT06` PASS (the record is ENTRY and the re-sign proof
    is a Phase 7 task). `OPEN-8` was removed in favour of `Q15` directly.
  - `permissions.guide` additive result fields frozen as `variant` (`legacy_accessibility` |
    `system_app_protection_override`) and `pane` (`accessibility` |
    `system_app_protection_override` | `privacy_and_security_root`, never a raw URL), with the
    27.3+ `privacy_and_security_root` fallback until `Q15` is verified in `RT71` (superseded
    2026-12-31: Q15 re-resolved with the modern `Privacy_Accessibility` override link —
    `system_app_protection_override` on 27.3+, root fallback only;
    `docs/spikes/28-settings-deep-links-macos-27-4.md`). `UI-DATA-MAP`
    matches, and route `02` now lists `permissions.guide`.
  - Runbook §2/§3/§8 and `UI-CONTRACT`, `UI-BEHAVIOUR`, `UI-DATA-MAP`, `UI-GEOMETRY` corrected for
    OS-variant guide hints, the below-27.3 legacy pane, service-owned polling and OS-aware
    `open-accessibility-settings`.
  - Epic sheet/prompt parity gaps closed (RE4 legacy branch, RE6 `RFR-11`, RE8 `RT06` reference,
    RE10 `Q15` OPEN, RE3/RE4/RE8/RE10 spike references) and stale golden-host wording harmonized
    across all prompts/sheets, the `PARITY` capture-host row and source-anchor line references.
  - `docs/spikes/15-golden-host.md`, `00-README.md` and `17-observation-plane.md` annotated to mark
    historical probe states (identity count, pending review) as superseded by the 2026-12-15
    decisions without altering observed results.
  - `R-70`/`R-72`/`R-75`, `PROJECTPLAN` §5.7 mapping and the RE6 `RT63` trace harmonized. Task count
    remains 123 and no R, RT, RFR or D id was added or renumbered.
  - Namespace table in `docs/epic-task-sheets/00-README.md` updated to `RD-1`..`RD-22`,
    `D-01`..`D-22`, `Q1`..`Q15`. The `PARITY` ui02 row gained the target-only RD-21/RD-22 note.
    Stale `RD-1`..`RD-19`, `D-01`..`D-21`, `Q1`..`Q14` ranges and the record `10`–`18` list were
    corrected in the touched docs.
- **Round 2 (completeness critic, final gate).** No P0 remained after the fixes above. The last
  targeted range and parity notes were applied in place.

### BLOCKING

- None. `Q15` (macOS 27.3 override-pane deep link and grant-scope visibility) remains an
  implementation-time OPEN owned by `cu-macos`, resolved in RE7 `RT71` with the Privacy and Security
  root fallback. No URL or scope-probe API is invented. (Superseded 2026-12-31: Q15 is re-resolved
  with the modern `Privacy_Accessibility` extension deep link — `override_pane_verified: true`, pane
  `system_app_protection_override` on 27.3+, root fallback only;
  `docs/spikes/28-settings-deep-links-macos-27-4.md`.)

### Over-engineering check

None. No new requirement, task, admin op, control id or registry entry was added. The roll-in adds
only `RD-20`–`RD-22` and `Q15`, reuses `permissions.guide` additively with `admin_version: 1`, and
keeps the 120 control ids and the task count at 123. One edit to `UI-GEOMETRY.md` was prose-only.

### Verification

The docs-integrity check (removed 2026-12-21) → 0 (74 files, 276 links, 9 screens / 120 controls,
172 ids defined once and cited). `node scripts/gen-ui-registry.mjs --check` → 0.
`bash scripts/fixtures-verify.sh` → 0 (30 fixtures). `git diff --check` → 0. All changed files are
Markdown. No code, workflow, mockup, fixture or registry file changed.

### Confidence

**94%.** The decisions are grounded in the recorded spike and review files. Every review finding
was checked against the repo and resolved or recorded. Residual risk is line drift in the edited
epic prompts and the override-pane deep link (`Q15`; verified and re-resolved 2026-12-31 in
`docs/spikes/28-settings-deep-links-macos-27-4.md`, superseding the earlier unverified state).

## Round — 2026-12-16 supermoon audit remediation (phases 1–4, `topic/re1-re2-remediation`)

A 2026-12-16 supermoon audit recorded 39 items; remediation phases 1–4 are done and merged to `main`
via PR #17 (`2ef6490`, squash; branch `topic/re1-re2-remediation` deleted). This round finishes the
remediation docs and CI configuration without touching `crates/` or Cargo files. Post-merge state:
945 tests in the default nextest profile and 34 fixtures verified (31 at merge plus the three RE3
static screenshot fixtures added on `topic/re3-screenshots`).

### Added and changed

- **RD-23 / D-23 — typed render errors.** `ARCHITECTURE.md` §1.1 adds RD-23 after RD-22 (negative
  `offset`/`limit` return `RenderError::NegativeOffset`/`RenderError::NegativeLimit` instead of the
  source Swift trap; aligns with the no-panic and RE3 typed-trap policies) and updates the range note
  to RD-20..RD-23 with the CI-1 gate note. `PARITY.md` adds D-23, marks `ax09_render_node_page` and
  `ax16_page_limit_validation` `fixed`, and records the source trap vs target typed error.
  `fixtures/kimicu-0.7.10/ax/render-node-page.json` gains `target_divergence` and its manifest hash
  is refreshed (`2b624aa3…4207`). The RE2 sheet/prompt RT20/RT22 and `docs/spikes/17-observation-plane.md`
  match; the namespace table is `RD-1..RD-23`, `D-01..D-23`.
- **RT11A — shared response cap and envelope hydration.** `PROJECTPLAN.md` §4 adds RT11A after RT11
  (`prepare`, 8 MiB fallback, `image_b64`/`screenshots` hydration with five keys plus `sha256`,
  per-window ids, `window_id` fallback 0, dedupe). `PARITY.md` `uds06` flips `unverified` → `match`
  (U-02 retired) and `uds07` records `ResultEnvelope::from_value` hydration; the gate summary is
  120 `match` · 25 `fixed` · 32 `unverified`; `docs/spikes/14-uds-probe.md` and `docs/spikes/00-README.md`
  record U-02 resolved.
- **Phase 4 observation-plane evidence.** `PARITY.md` rows `ax14`–`ax19`, `sch05`, `sch06` and
  `res05` gain rationale/evidence for page-lease wiring, `ax_filter`/`view`, the withheld warning,
  failure/image empty-value keys, `ax/scaling-4000.json` (31 fixtures), the `ax19` window sub-case
  and the service-boundary test; row statuses stay unchanged (`res05` remains `unverified` for U-16).
- **CI-1 — Swift line-budget fix and selector check.** All `find apps/AntonCU -name '*.swift'` gate
  copies now exclude `*/.build/*` (`.github/workflows/ci.yml` step 9, `CI-AND-RELEASE.md` §4.1/§9,
  runbook §3, every epic sheet/prompt, `UI-DATA-MAP.md`); `CI-AND-RELEASE.md` O-10 and `ARCHITECTURE.md`
  §1.1 record the fix. `CI-AND-RELEASE.md` §9 and the local-development runbook document the
  local-only PARITY selector check against `cargo nextest list --locked` (landed rows only;
  future-epic rows remain obligations).
- **Docs roll-in.** `DESIGN.md` §3.2/§3.4 records the single `cu-macos::ffi` module and the live
  AX/window/permission implementation; `PROJECTPLAN.md`, `STATUS.md`, `TODO.md`, `docs/spikes/16-fixture-verifier.md`,
  `docs/spikes/17-observation-plane.md` and the RE2 sheet use 31 fixtures at PR #17 merge (945
  tests and 34 fixtures after PR #17 plus the three RE3 static screenshot fixtures); PR #17 merged
  via squash (`2ef6490`).

### Verification

- The docs-integrity check (removed 2026-12-21) → 0 (`links OK (74 files, 276 relative links)`, UI
  registry OK, naming OK, UI doc references OK (10 docs), `ids OK (174 cited ids defined once and
  cited)`).
- `bash scripts/fixtures-verify.sh` → 0 (`fixtures-verify: OK (31 fixtures, runtime 0.7.10, pin
  bc3567cf1f4e6be44d87fa15e3e1638010de77b9)`).
- `bash scripts/fixtures-verify-selftest.sh` → 0 (`OK (tampered and empty cases rejected)`).
- `node scripts/gen-ui-registry.mjs --check` → 0 (9 screens, 120 controls).
- `cargo nextest list --locked` → 945 tests after PR #17 + RE3 Phase 0 fixtures (916 at PR #17
  merge); local selector check → 22 landed selectors, exit 0;
  local Swift line scan → 2,415 lines; `git diff --check` → 0.
- No `crates/` or Cargo files were changed by this docs/CI task.

## Round — 2026-12-16 RE3 screenshots execution (RT29–RT34, `topic/re3-screenshots`)

RE3 implementation is complete on `topic/re3-screenshots`; the PR is pending and **not** merged.
Landed on the branch:

- `cu-core/src/screenshot.rs` (`CaptureMode`, `ScreenshotRequest`, `CaptureError`, `CaptureResult`)
  and the `Capture` trait seam in `cu-core/src/platform.rs`.
- `cu-macos/src/capture/{mod,mode,query,geometry,stream,pool,mask,encode,system}.rs` with real
  ScreenCaptureKit Objective-C runtime wrappers and ImageIO/CoreGraphics bindings confined to the
  single unsafe module `crates/cu-macos/src/ffi.rs` (direct exact pins `objc2 = "=0.6.5"`,
  `block2 = "=0.6.2"`).
- `cu-core/src/attachment.rs`: the five source keys plus RD-12 `sha256` over decoded image bytes
  (D-19), re-exported from `uds/response.rs`; the shared 8 MiB cap is unchanged.
- RT33 capture seam in `RunContext`/`HandlerPlatform` and `get_app_state`/`get_window_state`
  attachment wiring (primary plus at most three extras; `mode: "ax"` attaches nothing).
- RT34 `cu-service/src/lib.rs` + `admin.rs` memory-only `PreviewStore` and `preview.get` admin op
  with the app-identity gate and `live` / `waiting` / `unavailable` state mapping.

Verification (measured this session): default nextest run 1068 tests passed, 0 skipped; coverage on
the canonical nightly command 92.73% lines (7177/7740) / 92.12% branches (958/1040); 34 fixtures
verified (`scripts/fixtures-verify.sh`); all 13 `shot::shot*` selectors plus
`rt33_observation_attachments` and `rt34_preview_frame_store` present in the default run. PARITY §6
reads 13/13 rows (12 match + 1 fixed, `shot11`/D-19), 0 unverified/mismatch; U-26/U-27/U-28 closed.
All unsafe remains only in `ffi.rs`; no telemetry or network was added and no image is persisted or
logged.

**Honest limitation at the 2026-12-16 snapshot — real-SCK golden-host conformance pending
(superseded 2026-12-17).** At the 2026-12-16 implementation snapshot, real ScreenCaptureKit
capture/mask golden-host conformance had not been executed: the unsigned test process reported
`CGPreflightScreenCaptureAccess() == false`, and the signed harness `ca.buckaway.anton-cu.harness`
had no capture runner; the SCK FFI was compiled/linked and the ImageIO/CoreGraphics paths were
unit-tested TCC-free, and the `tcc-integration` GitHub job was planned and not present (O-13) — superseded 2026-12-28: the lane landed in PR #39 (squash `edfed53`) on the self-hosted `anton-tcc-arm64` runner `markmacmini-2` and is green on `main` in CI run `52227710399`; `O-13`/`OPEN-7` RESOLVED/CLOSED. No
golden-host pass was claimed at that snapshot. The executed/green record is below.

## Round — 2026-12-17 RE3 golden-host conformance and merge-main reconciliation

`topic/re3-screenshots` now includes `origin/main` via a clean merge commit (PR #18 merged to
`main` via squash `1be4b58`; branch deleted).

- **Verification on the merged branch:** default nextest run **1082 tests passed, 0 skipped**;
  canonical coverage **92.73% lines (7184/7747) / 92.12% branches (958/1040)**; **34 fixtures
  verified**; PARITY §6 13/13 rows (12 match + 1 fixed, `shot11`/D-19); all 13 `shot::shot*`
  selectors plus `rt33_observation_attachments` and `rt34_preview_frame_store` in the default run.
- **Golden-host real-SCK conformance executed 2026-12-17 and GREEN** with the signed temp bundle
  `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4), hardened
  runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices). Commands:
  `DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"
  scripts/capture-conformance.sh --output /tmp/re3-capture-conformance.json` and
  `... --window-id 2023 --output /tmp/re3-capture-conformance-window.json`. Results: preflight ok;
  display 2048x857, `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`; subregion
  320x200, `byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window 989x646,
  `byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; all `status: ok`. Bundle
  `codesign`: `Identifier=ca.buckaway.anton-cu.harness`, `flags=0x10000(runtime)`,
  `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, valid on disk and satisfies
  Designated Requirement. No image bytes were printed or persisted. Full record in
  `docs/spikes/05-screencapturekit.md`.
- **Honest scope:** real SCK/ImageIO capture is exercised for display, subregion and window;
  auth-dialog masking remains proven by the TCC-free seam/fixture test `shot06_auth_dialog_masking`
  (no live auth dialog used). The `tcc-integration` GitHub job remains planned/not present (O-13;
  superseded 2026-12-28: the lane landed in PR #39, squash `edfed53`, on runner `markmacmini-2`
  and is green on `main` in CI run `52227710399`; `O-13`/`OPEN-7` closed);
  this is a recorded golden-host run. The leased-window path tracks the pool lease around
  single-shot `SCScreenshotManager` (not full leased `SCStream`); `PreviewStore` is shared across
  connections but the RT34 fake-session seam remains until RE8; the admin gate seam then remained
  RE5 `RT53` (historical; the gate landed at the dispatcher boundary in PR #23 and RT53 re-proves
  the 11-op admin table).

**Closing note (2026-12-17):** PR #18 squash-merged to `main` as `1be4b58` (all 8 CI checks green
including `Gate success`); branch `topic/re3-screenshots` deleted locally and on the remote; RE3 is
DONE.

## Round — 2026-12-17 RE4 input plane implementation (RT35–RT47 + RT35A + RT47A, `topic/re4-input-plane`)

RE4 implementation is complete on `topic/re4-input-plane`; the PR is pending and **not** merged (not
DONE). All 15 tasks landed: the pid-scoped input substrate (`CGEventPostToPid` only, SkyLight
`dlopen`/`dlsym` bundle, optional signed keyboard), shared preflight (`bad args` collapse, AX gate,
`PermissionRecovery`, `prepareExplicitActionWindow`), pending-editor-write ladder, `ToolFailure`,
the ten input tools (`click`, `type_text`, `press_key`, `scroll`, `set_value`, `select_text`,
`perform_secondary_action`, `paste`, `drag`, `drag_paths`) and their service handlers, context-menu
recovery, burst context, `OkResult` (RT35A), and the minimal `activate_window::Result.effect` slot
(RT47A).

- **Docs/parity:** `docs/PARITY.md` §4 `res01` flipped to `match` (`U-15` closed; fixture
  `result/okresult-fieldset.json`, gate test `res::res01_okresult_field_set`), `res02` target
  corrected to `cu-core/src/result.rs::OkResult` with its landed test, `res06` records its landed
  regression test; §7 `in04`/`in07`/`in10`/`in14`/`in16`/`in19` remain `unverified` with honest
  `BLOCKING:` entries, the `in19` path cells are corrected, §4 totals read 4 match/1 fixed/3
  unverified, §7 17 match/1 fixed/6 unverified, and the Gate summary 126 match/25 fixed/26
  unverified over 177 rows; `U-36` and `U-50` were closed statically by RT47. `docs/PROJECTPLAN.md`
  adds `RT35A`/`RT47A` (RE4 count 13 → 15), the legacy docs-integrity script's `ALLOWED_IDS` gained
  them (script removed 2026-12-21), `docs/CI-AND-RELEASE.md` records the fixed `tcc-integration`
  selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17 grant-dependent rows; `in18` excluded) with
  no `ci.yml` edit or job (O-13; superseded 2026-12-28: the `tcc-integration` lane landed in
  PR #39, squash `edfed53`, and is green on `main` in CI run `52227710399`; `O-13`/`OPEN-7`
  closed), and the RE4 sheet/prompt corrections are applied.
- **Verification (measured 2026-12-17 on the branch, HEAD after the review fix batch B):**
  `cargo nextest run --locked` → **1871 passed, 0 skipped** in the default nextest profile; 17
  present `in::` rows in the epic's selector (23 owned, 6 fixture-gated absent); 3 `res::` tests
  present (`res01`, `res02`, `res06`); `bash scripts/fixtures-verify.sh` → OK (37 fixtures);
  coverage from `target/coverage-summary.json` **92.78% lines (12876/13878) / 90.88% branches
  (1685/1854)**; the docs-integrity check (removed 2026-12-21) → 0;
  `node scripts/gen-ui-registry.mjs --check` → 0.
- **Honest limitation — 6 un-captured runtime fixtures:** `U-29` (`in04`), `U-30` (`in07`), `U-31`
  (`in10`), `U-32` (`in14`), `U-33` (`in16`) and `U-35` (`in19`) were not captured because this host
  has no live TCC grant and KimiCU's Computer-app access is off; the 6 selectors are absent and
  their parity rows stay `unverified` with `BLOCKING: U-nn — runtime golden-host fixture requires a
  live TCC grant / Computer-app access; not captured; no fixture invented`. `U-36` (`in23`) and
  `U-50` (`in22`) were captured statically and closed. Epic-authored fixtures = 3
  (`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`); the
  manifest now holds 37 fixtures. No Rust code or tests were changed by this docs/CI bookkeeping
  task.

## Round — 2026-12-17 RE4 input plane review and fix batch B (HEAD `2270043`, `topic/re4-input-plane`)

RE4 was reviewed with a three-specialist review swarm (code standards/ownership, security/safety,
test/parity), followed by fix batch B on the branch. Fixed findings:

- shared preflight and pending-writes wiring across the input tools;
- handler clock via `platform.clock()` instead of reading the wall clock directly;
- permissive seam defaults replaced with typed-ish refusals and `unmeasured` outcomes;
- click channel validation plus full argument forwarding and paired down/up events;
- context-menu maintain/stop wiring, and tap run-loop source/enable/invalidate/synchronized
  teardown;
- persistent burst cache;
- `drag_paths` `Result` moved into the `input` module;
- static-scan gate test (no `CGEventPost(`, no IOHID, no cursor warp);
- encode-failure typed errors and `type_text` delivery error mapping;
- `Debug` derives and the poisoned-lock pattern;
- environment reads through the shared `config::env_value` helper with clippy
  `disallowed-methods`;
- `MacApps::launch_date_bits`;
- dead helper removal;
- mockall boundaries for the platform seams.

Honest open/follow-up findings (recorded, not hidden):

- **P2 — `in13` refusal fixture:** the six paste refusal strings are verified from source
  notes/tests and statically present in the pinned binary, but they are not yet backed by a
  committed fixture (the source only in gitignored `docs/re/` notes; static fixture
  `input/paste-refusals.json` or U-32 capture still pending). No unconsumed fixture was invented.
- **Documented deviation:** `EventBoundary` vs the planned `Input` trait widening — the landed seam
  is `EventBoundary` (pid-scoped post + Skylight channel + global-post refusal) in
  `cu-core/src/platform.rs`, while the planned `Input` trait remains the basic post seam; recorded
  as a deviation rather than silently widening `Input`.
- **Documented exclusion:** mac closure-seam `mockall` exclusions (the macOS closure seams are not
  mockall-auto-mocked) are documented in the crate.
- **Gate record on HEAD after fix batch B:** local fmt, clippy, doc, nextest (1871 passed, 0
  skipped), coverage (92.78%/90.88%), MSRV, hack, fmt, `gen-ui-registry --check`,
  `fixtures-verify` and Swift build+test all pass. SwiftFormat and SwiftLint are not installed
  locally; CI runs them.

## Round — 2026-12-18 RE1–RE4 audit remediation

Four `delivery-auditor` agents audited the landed epics RE1–RE4 on `main` and found 33 missed-work
items, 1 regression item and 20 carried deltas (RE1: 3 missed + 1 regression + 6 deltas; RE2: 5
missed + 7 deltas; RE3: 10 missed + 5 deltas; RE4: 15 missed + 2 deltas). The remediation lands on
`topic/re1-re4-audit-remediation` before RE5 starts.

**Verification state (Phase 8 final, PR #23 open):** 2685 tests in the default nextest profile
(0 skipped), 44 fixtures verified (`scripts/fixtures-verify.sh`), workspace coverage 91.52% lines
(17638/19273) and 92.13% branches (2633/2858) on `nightly-2026-12-01` with the only exclusion
`src/main.rs`; local canonical gate all exit 0 (`fmt`, `clippy -D warnings`, `doc -D warnings`,
`nextest`, coverage jq, `cargo deny`, `cargo machete`, `cargo hack --rust-version`, Swift
build/test/format/lint line budget, `gen-ui-registry --check`, `fixtures-verify`,
`cargo nextest run --locked uds::`, release build free of the unsigned override strings, no
library `.expect`); CI run `50438886783` on PR #23 is green including `Gate success`. RE1–RE4
remain DONE, and RE5 stays Not started until PR #23 merges (RT51 peer gate and the RT53
admin-gate/preview/admin error contract have landed in PR #23; the other RE5 tasks remain).

### RE1 audit (3 missed, 1 regression)

- **Regression — `hello.methods` 20 vs 21 (`uds12`).** Fixed in Phase 1: `registry::TAG_ORDER`
  and `active_methods()` assert the 21-name `methodsInEnumOrder` list from
  `artifacts/kimicu-uds-protocol.json` in order, the expected 20-list is derived from the artifact
  in `uds12`/`ws01`, and D-22 documents 20 default / 21 with the `debug-tap` feature.
- **`list_apps` usage flags unimplemented (Medium).** Recorded as a documented limitation; owner
  RE2 follow-up. The `include_usage`/`sort_by_usage` argument decode and schema exist; the usage
  metadata path is not implemented.
- **RE1 record-range finding (refuted).** Refuted: `RE1-walking-skeleton.md` already reads
  records `10`–`16` and `18`; no edit was needed.
- **Carried deltas (RE1).** RT06 golden-host TCC probe → RE7; U-11/`mcp04` → RE5 `RT55`;
  U-04/05/06/08/09 → RE5 (U-08 retired by this remediation via D-13/RD-2 and
  `uds/peer-policy-seccode-errors.json`); U-39/41/42 → RE8; U-48 → RE9; U-03 historical
  unrecorded owner.

### RE2 audit (5 missed, 7 carried deltas)

- **RT23 binding never wired (High).** Fixed in Phase 2: `BindingContext` and
  `deliver_indexed_action` are wired into the input handlers; foreign snapshot ids, app/window
  mismatches, index-without-snapshot and expired 60 s leases return the byte-exact 120-byte
  `STALE_BINDING_ERROR` with no delivery call; valid and unbound calls behave as before. Tests
  cover the refusal paths in `observation/binding/tests.rs` and `handlers/support/tests.rs`.
- **`ax_filter` lease trim mismatch (Medium).** Fixed in Phase 2: padded `ax_filter` is trimmed
  across publish and continuation (`page.rs`, `get_app_state.rs`; tests
  `test_page_read_page_filter_trim_matches_and_mismatch_fails`,
  `test_get_app_state_publish_trims_padded_ax_filter_in_page_lease`).
- **`launch_app` wall clock for wait bound (Medium).** Fixed in Phase 2: the wait bound uses the
  injected `Clock`; tests use `MockClock`.
- **Spike 17 fixture count 31 (Low).** Fixed in Phase 7: `docs/spikes/17-observation-plane.md`
  now reads 44 fixtures.
- **Snapshot memory-only assertion missing (Low).** Fixed in Phase 2:
  `test_store_module_is_memory_only_without_filesystem_apis` asserts the snapshot store uses no
  filesystem APIs.
- **Carried deltas (RE2).** U-12/13/14 → RE10; U-16 → RE10; U-25 → RE10; U-50A–C → RE10;
  `describe_node` format OPEN → RE10; Electron/CEF heuristic OPEN → RE10; real-AX golden-host
  conformance ENTRY → RE7/RE9 `tcc-integration` lane.

### RE3 audit (10 missed, 5 carried deltas)

- **App-identity admin gate never enabled in production (High).** Fixed in Phase 3: the admin gate
  is wired through `cu-macos::codesign` (RT51 peer policy).
- **`preview.get` session fallback and validation (High).** Fixed in Phase 3: `preview.get` reads
  `args.session_id` only and validates the requested session.
- **Unknown admin op missing `error_code` (Medium).** Fixed in Phase 3: unknown ops return
  `error_code:"invalid_request"`.
- **Preview frame memory-only test vacuous (Low-Med).** Fixed in Phase 3: the memory-only check
  is a real assertion and the log regex gap is closed.
- **Masked-auth-dialog live proof absent (High).** Documented limitation: live auth-dialog and
  TCC proof is owned by RE7 `tcc-integration` (`RT71`); the TCC-free seam test
  `shot06_auth_dialog_masking` remains the gate proof. (Superseded 2026-12-27 by `RT158`
  golden-host PASS: `scripts/auth-mask-conformance.sh` exited 0 with
  `{"auth_dialog_masked": true}`; `shot06_auth_dialog_masking` remains the TCC-free seam proof;
  see the 2026-12-27 RE12 live-proof round below.)
- **`get_window_state` screenshot attachment wiring untested (Med).** Fixed in Phase 5:
  `test_handlers_get_window_state_attaches_screenshot_through_capture_seam` proves the handler
  attaches the screenshot through the capture seam.
- **`screenshots_for` swallows `CaptureError` (Med-Low).** Documented RE3-follow-up limitation: a
  behaviour change needs a source decision and is not invented here.
- **RT29/RT30/RT31 fixture-gated tests and Shot/query claim (Med/Low).** Hardened in the
  remediation; the Shot/query `ShareableContentCache` claim is a documented RE10 parity-audit
  limitation.
- **Carried deltas (RE3).** Preview frame producer → RE8; `maintain_window_capture`/leased
  `SCStream` → RE8; admin-tier seam → RE5 `RT53`; `preview.get` frame shape → RE6 `RT67`;
  `tcc-integration` job O-13 → RE7/RE9 (closed 2026-12-28: lane landed in PR #39, squash
  `edfed53`, green on `main` in CI run `52227710399`; `O-13`/`OPEN-7` RESOLVED/CLOSED).

### RE4 audit (15 missed, 2 carried deltas)

- **8 macOS delivery seams were typed-refusal stubs (High).** Fixed in Phase 4: all eight seams
  implement the decompiled helper bodies (decompiled 2026-12-18 with r2ghidra from the pinned
  0.7.10 binary; notes `docs/re/notes/p4-*-helpers.md`).
- **Click/press_key seam stages stubbed (High).** Fixed in Phase 4: the `menu_command` and
  `indexed_ax_press` stages and the `key_batch` seam are wired.
- **Runtime-fixture gate tests self-consistent (High).** Fixed in Phase 5: `in04`, `in07`, `in10`,
  `in14`, `in16` and `in19` drive the production seam functions with `mockall`/injected seams.
- **RT36 binding refusal not wired (High).** Fixed in Phase 2 (see RE2 above).
- **Click cancellation/deadline polling absent (Medium).** Fixed in Phase 4: the click route polls
  `Cancellation` and the deadline through the multi-click loop.
- **RT47 burst env not wired on click (Medium).** Fixed in Phase 4: the click burst path reads
  `ANTON_CU_BURST_CONTEXT_MS` through `config::env_value`.
- **RT41/RT43/RT37 fixture-evidence caveats (Medium/Low).** Recorded in the `docs/PARITY.md`
  rationales: U-31 has no Electron event trace (single reply), U-32 pre/post clipboard
  fingerprints are identical and equal the pasted payload hash (retention vs restore
  indistinguishable), and U-29 has no hover-delay-before-first-down timestamp.
- **RT35/RT46/RT47 `.expect()` in library code (Medium).** Fixed in Phase 6: library lock sites
  recover with `PoisonError::into_inner`; no library `.expect(` remains.
- **RT47A `verified` field unauthorized and stale acceptance (Medium).** Fixed in Phase 7
  (DEC-4): `activate_window::Result` authorizes both `effect: Option<String>` and
  `verified: Option<bool>` (the wire fixture carries `"verified": true`), and the stale
  `BLOCKING:` wording is removed.
- **Doc drift (drag/res06/env/exit enumeration) (Low).** Fixed in Phase 7: `res06` path, `in15`
  `used_backend`, `in16` three dragged moves, `in17` source and target env names, and the Phase 4
  Exit enumeration (`in01–in17, in19, in20–in24`).
- **Golden-host OS drift 27.4 vs 27.3 (Medium).** Recorded in Phase 7: the 2026-12-18 RE4 ENTRY
  record observed macOS 27.4 (26D5036g) while RD-20/PARITY/CI name the adopted macOS 27.3
  (26C60) host; re-capture/record is required.
- **RT35 cursor-never-moves not measured (Low).** Recorded as a rationale caveat: the claim rests
  on static scan and design evidence, not a live cursor-measurement probe.
- **Carried deltas (RE4).** Paste-refusals static fixture closed in Phase 5
  (`input/paste-refusals.json`, sha256 `bb187dc8…f0757`, manifest row `in13`); `EventBoundary`
  deviation and macOS closure-seam `mockall` exclusions recorded.

## Round — 2026-12-18 RE1–RE4 remediation Phase 8 review (PR #23)

Three specialist reviewers (correctness, standards, tests) reviewed the remediation diff on
`topic/re1-re4-audit-remediation`. Fixed P0/P1 items: codesign full-match policy +
`SecStaticCodeCheckValidity` + `kSecCSRequirementInformation` + tap null/disabled guards; click
handle/`click_state`/cancellation; indexed `type_text`; `set_value` predicate; scroll
stamping/park; binding `window_id`; admin dispatch gate/error codes/session validation; clipboard
non-text refusal; dead code; test leaks; rustdoc links; cgimage zero-dimension guard crash
(CI-found). Residuals: `in10`/U-31 and `in16`/U-33 remain `unverified` (production macOS seams
return typed `PlatformError::Unavailable`; fixtures and core-seam gate tests exist; owner: RE4
follow-up / RE10 parity audit); signed-peer positive proof remains golden-host ENTRY
(`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the
socket) (superseded 2026-12-27 by `RT159` golden-host PASS: `scripts/signed-peer-conformance.sh`
exited 0 with `{"signedPeer":"accepted","unsignedPeer":"rejected"}`; see the 2026-12-27 RE12
live-proof round below); lock poison recovery is an owner-approved deviation from `CODINGSTANDARDS-RUST.md:278`
(`PoisonError::into_inner` with tests at every site); non-text clipboard refusal and pending
clipboard restore are documented limitations. Final verification: 2685 tests, 44 fixtures,
coverage 91.52% lines / 92.13% branches, CI run `50438886783` green including `Gate success`,
local canonical gate all exit 0; RE1–RE4 remain DONE and RE5 remains Not started until PR #23
merges.

## Round — 2026-12-20 RE7 lifecycle & install (topic/re7-lifecycle-install)

**Pre-execution audit (delivery-auditor swarm over RE1–RE6).** Folded into RE7: `permissions.ensure`/`guide`, `desktop_access.set` and `settings.*` were registered but `not_implemented` (admin.rs:499-509) — RT71/RT72 wired them (`settings.get/set` stay RE9); `status.get` reported `desktop_access: unknown` — RT72 now reports `{"state":"available","enabled":<bool>}` (absent → default true) or `{"state":"unknown"}` only for an unreadable file; the `cu-macos/README.md` module/RT51 `codesign`/uds21-24 gap was closed; missing `ui12`/`ui13`/`ui14` Rust selectors, `up08`/`up09` and the `up::*` suite were landed; the RE6 shell defects (dead `open-*` controls, no FDA/screen-recording pane URLs, no `absent` `PermissionValue` mapping) were fixed under the sheet/prompt §1/§8/OPEN-5 scope amendment (change control, recorded in the RE7 sheet/prompt). Carried out of RE7 with owners recorded in the plan: RE1 stale sheet counts (RE10/RE11), RE3 live masked-auth-dialog proof (RE8/RE10), RE4 stubbed input seams + `click_state` regression (RE4 follow-up/RE10).

**Decisions recorded during execution.** `status.get.permissions` is the four-field object (UI-DATA-MAP:145 / `ControlSpec.swift:91-97`); FDA wire tokens are `granted`/`denied`/`absent` (DESIGN §6.4) with Swift mapping `denied`→`.missing`, `absent`→`.needsAction`; `needs_fda` is never a waiter condition and never prompted (UI-DATA-MAP keeps `needs_fda:true`) [historical — superseded 2026-12-31: FDA is removed from the product, the permissions payload has no `full_disk_access` field and `permissions.ensure` has no `needs_fda`]; the launch-agent plist adds `KeepAlive = {SuccessfulExit: false}` so the service restarts after an abnormal exit (R-101/RT74 proved a `RunAtLoad`-only job is not relaunched after `SIGKILL`); Q15 was verified on the golden host (macOS 27.4, 26D5036g) with the `privacy_and_security_root` fallback and no invented URL (no override-pane deep link exists in the system preference extension) — superseded 2026-12-31: Q15 is re-resolved with the modern `Privacy_Accessibility` extension deep link (`docs/spikes/28-settings-deep-links-macos-27-4.md`; `override_pane_verified: true`, pane `system_app_protection_override` on 27.3+, root fallback only); the `anton-tcc-arm64` `tcc-integration` lane stays `OPEN-7` (no runner/job, no workflow change) and `up09_tcc_reidentity` runs in the default integration profile with an ad-hoc-signed probe bundle (superseded 2026-12-28: the self-hosted runner `markmacmini-2` is online since 2026-12-27, the `tcc-integration` lane landed in PR #39, squash `edfed53`, and is green on `main` in CI run `52227710399`; `RT155`/`RT163` DONE, `O-13`/`OPEN-7` RESOLVED/CLOSED).

**Phase 5 review (rust-review + swift-review flocks) — fixed, none deferred.** Rust: pipelined frame drain before socket poll and reusable scratch buffer (`cu-core/src/uds/conn.rs`); dead-pid stale-lock reclaim, temp nonce retry, best-effort parent fsync and `Versioned` single-parse reads (`cu-core/src/access.rs`); typed `SignalError` with handler-disposition restore on drop (`cu-macos/src/signals.rs`, `ffi.rs`, `ServerError::Signals`); permission waiter stop seam + cached OS version (`cu-macos/src/permissions.rs`); redundant `SystemBackend` seam removed (`launchd.rs`); seam-only `status.get.permissions` reports `full_disk_access:"unknown"`; doctest=false on `cu-service`; per-run launchd test label (`up.rs`). Swift: shared `GuideReply.parse`; `hasMissingRequiredPermission` treats any non-`granted` required state as missing; `ComputerAppsModel.openError` separated from `statusError`; `GuidePane.systemSettingsURL` non-optional; `Presenter` falls back to the Privacy & Security root when the guide fails; new `ComputerAppsGuideTests` + expanded permission-probe tests. Known accepted refusals: `full_disk_access_probe` keeps `EACCES`→`Platform(EACCES)` (frozen sheet contract), `desktop_access_set` write failures keep `invalid_request` (frozen error catalogue has no storage code), and `up09_tcc_reidentity` stays in the default integration profile per `OPEN-7` (documented in `CI-AND-RELEASE.md` §2.1).

## Round — 2026-12-26 RE11 UI contract conformance (topic/re11-ui-contract-conformance)

**Pre-execution audit (delivery-auditor swarm over RE1–RE10, 2026-12-26).** Five read-only auditors covered: the four required reference tables (`docs/PROJECTPLAN.md` §2.3, `docs/ui/README.md`, `docs/ARCHITECTURE.md` §4.3, `docs/DESIGN.md` §6.8); every epic sheet/prompt UI-reference block; the UI-contract facts (control counts, route titles, RD-21/RD-22 content, `UI-GAP-REGISTER` §4); the RE11 entry conditions and §7 gates; and the landed RE6–RE10 task registers. Tallies: missed=5, 4, 2, 1, 10; regressions=0. Headline findings folded into RE11: the `docs/ui/README.md` document map had no `README.md` self-row, listed `UI-DESIGN-SYSTEM` before `UI-BEHAVIOUR`, and carried the runbook row inside the ten-doc table; `ARCHITECTURE` §4.3 and `DESIGN` §6.8 put the `docs/ui/README.md` row last; `REQUIREMENTS` R-92 enumerated the frozen set out of order; the RE11 sheet §2.1 table carried an eleventh (runbook) row; the RE11 walk text named a prompt heading no prompt carries; the UI non-goal id `D-13` collided with the PARITY divergence `D-13` (RD-2, `uds21`); stale RE6/RE7/RE9/RE10 facts (dashboard binding, ShellKit test path, dead §13, unticked updater box after RT105 PASS, pre-RE10 parity totals, RT128 caveat, RE10 topic-branch/ownership text); mockups/source-inventory citation line drift across the doc set. Gate baseline on the branch: `node scripts/gen-ui-registry.mjs --check` exit 0 (`9 screens, 120 controls`; `UI copy keys OK`); mockups typecheck/build exit 0; `node scripts/measure-mockups.mjs --check` exit 0 (`22 route/theme measurements match`); `bash scripts/fixtures-verify.sh` exit 0 (`57 fixtures`).

**Decisions recorded (owner, 2026-12-26).** `UI-D-13` qualifies the UI gap-register non-goal id (three files) so bare `D-13` stays the PARITY divergence; the RE11 walk wording names the standardised prompt heading `### UI contract (read first)` rather than renaming eleven prompts; the RT121 1.0 UI-contract lock rides the same RE11 PR (the OPEN-4 one-PR disposition); the RE11 scope guard is amended to permit citation-only and stale-fact corrections (recorded in the `docs/PROJECTPLAN.md` §4 change-control addendum 2026-12-26 and the RE11 sheet §2).

**RT117 walk (Red → Green).** Red: the four tables and all 22 blocks were walked against the canonical ten-doc list and §2.3 — the failures listed above were recorded before editing. Green: the `docs/ui/README.md` document map now has the `README.md` self-row and the ten rows in frozen order with the runbook in a note below the table (`docs/ui/README.md:40-51`); `ARCHITECTURE` §4.3 and `DESIGN` §6.8 lead with the index row; R-92's enumeration is in frozen order; the RE11 sheet §2.1 table holds exactly ten rows; the walk wording names `### UI contract (read first)`; the per-epic subset counts still equal the §2.3 union (RE1 3, RE2 3, RE3 3, RE4 2, RE5 3, RE6 10, RE7 5, RE8 5, RE9 4, RE10 6, RE11 10).

**RT119 audit loop (adversarial-reviewer ×5 surfaces).** Round 1, five read-only surfaces (ARCHITECTURE+DESIGN; PROJECTPLAN+REQUIREMENTS; the `docs/ui/` set + UI-CONTRACT; the epic sheets; the prompts + PARITY + REVIEW-FINDINGS + CI-AND-RELEASE + top-level README/STATUS/TODO): survivors 11, 14, 9, 11, 14. Every survivor was reproduced against its `file:line` and fixed in the PR: the two P1 Q15/pane contradictions in `UI-DATA-MAP`/`UI-BEHAVIOUR` and the `UI-GAP-REGISTER`/`UI-GEOMETRY` pane sentences; the Q15 "until the deep link is verified" wording in the ARCHITECTURE/UI docs and the two `PARITY.md` `ui13`/`up09` cells (the PARITY cells fixed in the final pass); the coverage-floor "no exclusions" sentence; the `debug_tap` past tense; the RE6 dashboard binding, ShellKit test paths, `RE6-O2`/`RE6-O5` dispositions, owner paths, prompt OPEN handling, and the §7 gate-block reconciliation with the prompt; the RE7 RT116-inside-RT71 structure (RT116 now carries its own `RFR-trace. RFR-11; R-77`), the dead §13 references (→ §12 Addendum 2026-12-20), the non-existent `apps/AntonCU/src/permissions.rs` seam (→ ShellKit), the §8 owner split and scope-guard amendment; the RE9 updater box ticked with the RT105 PASS reference, parity totals updated to 144/33/0/0, RT128 caveat; the RE10 topic-branch cell and ownership prose; the RE3 ownership wording; the `docs/spikes/20-…` reconciliation note; the PARITY route citations, F-1 row and RE10 closure dates; the PROJECTPLAN §4 source-boundary ranges, §5.7 duplicate rows/order, UDS row count (36), active-row `R-108A` wording, RT138/RT142 citations, §7.3 Q5/Q14/Q15 resolved, §7.4 RE10 supersession; the REQUIREMENTS RD range, `R-108A` mapping, retired `R-47` cite and the source-inventory citations of 73 rows; the ARCHITECTURE/DESIGN source-inventory line re-anchoring (134 occurrences); the index `Depends on` columns and task ranges; the ten-document enumerations in README/STATUS/TODO; the `UI-BEHAVIOUR`/`UI-GEOMETRY`/`UI-GAP-REGISTER`/`UI-COPY-DECK` citation re-anchoring and `§4.6` → `§5.3`. Round 2 re-audited the same five surfaces: survivors 2, 3, 5, 8, 3 (sequencing items completed in the same PR — the §2.3 freeze line, this round, the OPEN-4 one-PR reconciliation, and the live-status updates in README/STATUS/TODO/PROJECTPLAN — plus the remaining pane sentences in `UI-GEOMETRY`/`UI-GAP-REGISTER`, RD-21 "investigated", `DESIGN` line cites, RE6-O2 Swift-row scope, RE7 §8 owner split and scope guard, RE7 prompt numbering, the dated RE11 §11 status and the `00-README` supersession line). All were fixed in the PR before commit. A round-3 re-verification pass over the changed surfaces found the remaining pane wordings in `ARCHITECTURE.md` and the two `PARITY.md` cells; all were fixed before the PR head was finalised and re-checked clean.

**Verification.** All three §7 gates exit 0 on the branch head: `node scripts/gen-ui-registry.mjs --check` → `UI registry OK: 9 screens, 120 controls — docs/ui-control-registry.json and docs/ui/UI-INVENTORY.md match mockups/src/screens/control-spec.json` and `UI copy keys OK`; `(cd mockups && npm run typecheck && npm run build)` exit 0; `node scripts/measure-mockups.mjs --check` → `OK (22 route/theme measurements match)`. `bash scripts/fixtures-verify.sh` → `OK (57 fixtures)`. Registry unchanged (`git log -1 docs/ui-control-registry.json` = `2365467`, 2026-12-14); 120 control ids intact. The manual review walk (four tables + 22 blocks; files inspected, command/diff and result) is recorded in the RE11 PR body. No workflow, job, required context or docs check was added; `scripts/check-docs.sh` remains absent. The 1.0 version bump and the `v1.0.0` tag remain a separate post-RE11 step (`docs/CI-AND-RELEASE.md` §4.4, §5.1); root `Cargo.toml` is still `0.1.0`.

**Closing note (2026-12-26):** PR #35 squash-merged to `main` (squash `240b4ab`, 2026-12-26;
PR-head run `52054322360` `Gate success` green; branch `topic/re11-ui-contract-conformance` deleted);
**RE11 — UI contract conformance is DONE** (marked DONE inside PR #35). The epic register is exhausted
(all RE1..RE11 DONE); the separate 1.0 version-bump PR and the `v1.0.0` tag are the next step.
The post-merge `main` run `52055812800` on `240b4ab` was red on the ShellKit `FakeRuntimeServer`
fd-reuse race, fixed by RE12 `RT149` (PR #36, squash `86cb91e`, 2026-12-27; green `main` run
`52124309141`).

## Round — 2026-12-27 RE12 live conformance proofs (topic/re12-tcc-lane)

**RT158 — live masked-auth-dialog proof (PASS, golden host 2026-12-27).** Landed
`scripts/auth-mask-conformance.sh`, `crates/cu-macos/examples/auth_mask_conformance.rs`,
`crates/cu-macos/src/capture/conformance.rs` (pure `auth_dialog_masked`,
`max_channel_variance`, `auth_dialog_windows`; tests
`-P unit: capture::conformance::tests::test_conformance_*`) and the ImageIO decode helper
`ffi::decode_jpeg_rgba` (tests `-P unit: ffi::tests::test_ffi_decode_jpeg_rgba_*`). The signed
harness bundle `ca.buckaway.anton-cu.harness` triggered a real `com.apple.SecurityAgent`
authorization dialog with `osascript`, located the SecurityAgent window via the Quartz window
list, captured the dialog-only window and the control display through `cu_macos::capture`,
decoded the dialog JPEG and verified the masked region is a constant blank block
(`masked_region_variance: 0.0`), the dialog-only capture reports `is_blank: true`, and the
control display is `is_blank: false`. The host run exited 0 with
`{"auth_dialog_masked": true}` (dialog `260x400`, `byte_length` 2553, `fnv1a64`
`96fda60f1ac45afa`; control `2048x857`, `byte_length` 31386, `fnv1a64` `2b6dd746dbb1f8cd`);
no image bytes were printed or stored, no TCC prompt / `TCC.db` edit / `sudo` was used; the
trigger `osascript` child was killed and the dialog dismissed. Recorded in
`docs/spikes/05-screencapturekit.md` and `docs/PARITY.md` (`Shot/mask`, `Shot/**Total**`). The
`tcc-integration` lane job remains pending (`RT155`/`RT163`) — superseded 2026-12-28: the lane
landed in PR #39 (squash `edfed53`) on the self-hosted `anton-tcc-arm64` runner `markmacmini-2`
(online since 2026-12-27) and is green on `main` in CI run `52227710399` (push, head `edfed53`);
`RT155`/`RT163` DONE and `O-13`/`OPEN-7` RESOLVED/CLOSED; see the 2026-12-28 round below.

**RT159 — real signed-peer positive proof (PASS, golden host 2026-12-27).** Landed
`scripts/signed-peer-conformance.sh` and the companion client
`crates/cu-macos/examples/signed_peer_client.rs`. The script builds the release `anton-cu`
service binary (no `ANTON_CU_ALLOW_UNSIGNED_PEERS` string in the release binary), signs a temp
copy and a temp client bundle `io.github.mbuckaway.anton-cu` with Developer ID Application:
MARK BUCKAWAY (XYXZZT45G4) + hardened runtime, runs the service with a temp
`ANTON_CU_DATA_DIR`, launches the signed client via LaunchServices to `hello` (and a
`preview.get` admin tier check) against the temp socket, and runs an ad-hoc no-team unsigned
client copy directly. The service copy is signed standalone (outside any `.app`) so the temp run
never triggers the bundled-app `BootstrapHook` launch-agent registration; its signature carries
team `XYXZZT45G4` and the peer policy validates the client bundle identity
`io.github.mbuckaway.anton-cu`. The unsigned client is ad-hoc signed with no Developer ID team
because arm64 refuses to execute a fully unsigned Mach-O; the peer gate treats it as an unsigned
same-user peer. The host run exited 0 with
`{"signedPeer":"accepted","unsignedPeer":"rejected"}` (`signedPeerTier: "admin"`, signed
client hello + admin reply ok; unsigned client got no hello reply and the server logged
`rejected peer identity`, count 1; `signedPeerBundleId: "io.github.mbuckaway.anton-cu"`,
`signedPeerCdhash: 28e8866bd4e9c6661ea37f65ad01036f1db4d53c`). The script never printed the
runtime token or key material and cleaned up the temp service process, bundles and data
directory. Recorded in `docs/PROJECTPLAN.md` (§3 Phase 5 Entry/Exit, RT51 state, §7.3
peer-policy entry, 2026-12-27 live-proofs bullet), `docs/PARITY.md` (`UDS/peer` rows,
`UDS/**Total**`) and `docs/runbooks/permissions-and-tcc.md` §1c. The `tcc-integration` lane job
remains pending (`RT155`/`RT163`) — superseded 2026-12-28: the lane landed in PR #39 (squash
`edfed53`) on the self-hosted `anton-tcc-arm64` runner `markmacmini-2` (online since 2026-12-27)
and is green on `main` in CI run `52227710399` (push, head `edfed53`); `RT155`/`RT163` DONE and
`O-13`/`OPEN-7` RESOLVED/CLOSED; see the 2026-12-28 round below.

## Round — 2026-12-28 RE12 TCC lane green on main and RT163 closeout (topic/re12-rt163-closeout)

**Runner and lane.** The self-hosted runner `markmacmini-2` is registered and online since
2026-12-27 with labels `self-hosted, macOS, ARM64, anton-tcc-arm64` (v2.339.1 at
`~/actions-runner`; user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`). PR #39
(`RE12 RT155: tcc-integration CI lane on anton-tcc-arm64`) squash-merged to `main` as `edfed53`.
Pre-merge validation: `workflow_dispatch` run `52222684623` on branch head `c9bb2b9` was green
including the lane. First green lane run on `main`: CI run `52227710399` (push, head `edfed53`) —
`lint`, `test`, `swift`, `ui-registry`, `Gate success` and TCC integration all success (steps
T0–T7). `O-13` and `OPEN-7` are RESOLVED/CLOSED.

**Prior PRs in the chain (2026-12-27/28).** PR #37 (squash `90be0fc`) landed `RT148` plan
registration, the RD-41 CI trim and `RT150`–`RT154` gap closures; PR #38 (squash `9c2bc79`) landed
`RT156`–`RT159` golden-host live conformance proofs. **PR #40 (squash `142493e`)** deflaked
`DashboardRestartTests.hideDuringAwaitStopsSecondRequest` — a `DashboardRestartTests` timing race
fixed in the `FakeRuntimeServer` `adminReplyGate`.

**One-off ShellKit SIGPIPE on main run `52226139521` (head `142493e`).** The `Swift shell` job of
the earlier main-push run `52226139521` exited with `error: Exited with unexpected signal code 13`
(SIGPIPE) in the ShellKit test process; the same commit passed on PR #40 (`52224254218`) and the
next main run (`52227710399`, head `edfed53`) is green. Not reproduced in 60 consecutive local
ShellKit full-suite runs after the merge; recorded as an observation, no fix claimed.

**Closeout.** `RT163` (runner registration + first green lane run) is DONE in `PR #41` (squash
`6ae4d01`, 2026-12-28; branch `topic/re12-rt163-closeout`; green `main` run `52232432635` on
`6ae4d01`). Remaining RE12 tasks `RT160`–`RT171` are PENDING; RE13 —
0.9.0 → 1.0.0 releases (`RT172`–`RT176`) is PENDING.

## Round — 2026-12-28 RE12 closeout (RT160, RT164–RT171; topic/re12-rt160-rt171-closeout)

**PR chain and run record.** On branch `topic/re12-rt160-rt171-closeout` (`PR #42`),
`RT160` and `RT164`–`RT171` land. Merged chain: PR #36 (squash `86cb91e`; `RT149`), PR #37
(squash `90be0fc`; `RT148` plan registration, RD-41 CI trim, `RT150`–`RT154`), PR #38 (squash
`9c2bc79`; `RT156`–`RT159`), PR #39 (squash `edfed53`; `RT155` `tcc-integration` lane), PR #40
(squash `142493e`; `DashboardRestartTests` deflake), PR #41 (squash `6ae4d01`; `RT163`). Green
`main` runs: `52124309141` (`86cb91e`), `52168596690` (`90be0fc`), lane runs `52227710399`
(`edfed53`) and `52232432635` (`6ae4d01`); the failed post-RE11 `main` run `52055812800` on
`240b4ab` is superseded by the green runs.

- **RT160 — golden-host RT06 closed by disposition (2026-12-28).** Read-only recon on the adopted
  golden host records macOS 27.4 (build 26D5036l) arm64 and the main display at native 3440x1440
  (`UI Looks like: 3440 x 1440 @ 60.00Hz`, 1:1, not scale-locked); synthetic-app provisioning is
  dispositioned to per-run targets (`scripts/ax-target.m` built into `AXTarget.app` per
  `scripts/ax-conformance.sh` run, plus per-run temporary signed `ca.buckaway.anton-cu.harness`
  bundles); the TCC grant matrix is observed indirectly via public trust probes, not read; the
  live proofs are exercised by the green `tcc-integration` lane. Evidence:
  `docs/spikes/15-golden-host.md` §RT160 resolution / closeout; `docs/spikes/00-README.md` row 15
  updated; no user data captured.
- **RT164 — Quit control (RC-05).** 121 controls at that revision (01 dashboard 27; `CopyKeys` 313
  then; superseded 2026-12-31: 130 controls, route 03 = 18, `CopyKeys` 318 on `topic/permission-guide`); control `quit`,
  a11y `anton-cu.panel-dashboard.quit`, role button, action `host:quit`, copyKey `panel.quit`,
  VoiceOver label `Quit Anton-CU`.
- **RT165 — HUD origin persisted (RC-06).** Origin persisted in `UserDefaults` keys
  `recordingHud.origin.x` / `recordingHud.origin.y`, restored clamped to the visible frame.
- **RT166 — RE6-O4 closed under fallback (a).** Browser route always renders `not-installed`, reads
  no file and never polls; the `preview frame shape` mislabels are corrected (including
  `RE11-ui-contract-conformance.md`).
- **RT167 — MIT licence.** Added `LICENSE` (MIT, © 2026 Mark Buckaway); `Cargo.toml`
  `license = "MIT"`; source SPDX headers converted to `MIT` (400 files).
- **RT168 — Homebrew docs fixed.** Documented the explicit-URL tap form only; the three-part
  shorthand needs a `homebrew-anton-cu` repository that does not exist.
- **RT169 — docs truth sweep.** Dated supersession corrections across `PARITY.md`, the
  runbooks, `PROJECTPLAN.md`, `STATUS.md`, `TODO.md`, the epic-sheet index, this file and the spike
  index; the stale "Tests and coverage still running" text is resolved (run `51648846780` completed
  `success`); the failed `52055812800` and green `52124309141`, `52168596690`, `52227710399`,
  `52232432635` runs, the RE11 squash `240b4ab` and PR #35 run `52054322360` are recorded; the code
  comments in `lifecycle.rs` and `dispatch.rs` are corrected comment-only (the `dispatch.rs`
  `Anton-CU RE1` refusal text is a wire string literal, not a comment, and is left unchanged;
  `admin.rs:1651` was already corrected by `RT150`).
- **RT170 — conformance vectors.** Added `fixtures/conformance/` (eight JSON vectors plus
  `README.md`) and the functional test `conformance::conformance_vectors_round_trip`
  (`crates/cu-core/tests/functional/conformance.rs`; `cu-core` functional count 24), cited from
  `docs/runbooks/protocol-compatibility.md`; `TODO.md` items 241/242 closed.
- **RT171 — repo hygiene.** Added the `.gitignore` defense-in-depth patterns (`*.p12`, `*.p8`,
  `*.pem`, `.env`, `.env.*`); stale remote-tracking refs pruned.
- **Still pending owner-run.** `RT161` (`PR-16` Full Disk Access spike) and `RT162` (`OPEN-1` Safari
  Developer-features spike) remain PENDING: the agent session lacks Full Disk Access (`ls
  ~/Library/WebDriver` and the Safari container prefs return Operation not permitted); the
  procedures are in `docs/runbooks/safari-automation.md` and the rows stay open in
  `docs/ui/UI-GAP-REGISTER.md` §4. Superseded 2026-12-31: `PR-16`/`RT161` are closed as superseded by
  the zero-FDA Safari setup design; `RT162` remains the one open owner-run Safari Settings checkbox
  verification (no FDA involved).

**Verification on the closeout branch.** Rust: 4,914 tests default / 4,961 feature-on
(`--features cu-service/debug-tap`); coverage 92.12% lines / 90.70% branches; Swift: 34 app tests /
256 ShellKit tests; 58 manifest fixtures verify (`scripts/fixtures-verify.sh`) plus 8
`fixtures/conformance/` vectors; `cu-core` functional count 24; 121 UI controls at that revision (`CopyKeys` 313 then; superseded 2026-12-31: 130 controls, route 03 = 18, `CopyKeys` 318 on `topic/permission-guide`);
`cargo fmt --check` and `cargo check -p cu-core -p cu-service --locked` pass after the
comment-only edits. `RE13 — 0.9.0 → 1.0.0 releases` (`RT172`–`RT176`) remains PENDING.

## Round — 2026-12-29 RE13 release rehearsal incident chain and v0.9.2 release (topic/re13-rt173-records)

**Outcome.** RE13 `RT172` (version bumps) and `RT173` (tag, release run, cask PR, verification) are
DONE via a fix-forward to `v0.9.2` (never a re-tag). `v0.9.2` is released; the owner
install/Homebrew smoke is pending.

**Incident chain and pipeline fixes.** PR #43 (squash `5eec573`) bumped the workspace to `0.9.0`.
Tag `v0.9.0` on `5eec573` triggered `Release` run `52403917163`: `guard` and `build-sign` were green
and the four assets uploaded, then `publish` failed on the asset-set assertion's
`gh release view ... --jq -r` invocation (`round-trip` skipped); `v0.9.0` was marked pre-release
per `CI-AND-RELEASE.md` §10. Fix PR #44 (squash `76b0823`) corrected the `--jq -r` invocation.
PR #45 (squash `ed7fcd0`) bumped the workspace to `0.9.1`; tag `v0.9.1` triggered `Release` run
`52412061483`: `guard`/`build-sign` green, `publish` failed at cask PR creation with
`GitHub Actions is not permitted to create or approve pull requests`; the repository setting
`can_approve_pull_request_reviews: true` was enabled (default workflow permissions stay read),
attempt 2 `publish` went green (cask PR #46) but `round-trip` failed on `gh release download`
without `--repo` after `cd`; `v0.9.1` was marked pre-release, PR #46 was closed and its branch
deleted. Fix PR #47 (squash `3d5a6ba`) added `--repo` to `gh release download`.

**Green release run `v0.9.2`.** PR #48 (squash `151e749`) bumped the workspace to `0.9.2`; `main`
CI run `52418503537` was green (`Gate` + `tcc-integration`). Tag `v0.9.2` on `151e749` triggered
`Release` run `52420555404`, fully green through `guard` → `build-sign` → `publish` →
`round-trip` → `Release success`. Release `v0.9.2` is non-prerelease with exactly four assets:
`anton-cu-0.9.2-arm64.dmg` (2,773,305 B, sha256
`f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`),
`anton-cu-0.9.2-arm64.pkg` (2,235,629 B, sha256
`2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`), `SHA256SUMS`, and
`SHA256SUMS.minisig`. Local verification passed: `minisign -Vm` verified; `shasum` OK for both
assets; `spctl` accepted the DMG as Notarized Developer ID / Developer ID Application; `pkgutil`
reported notarization trusted / Developer ID Installer; `spctl` accepted the PKG; the mounted DMG
app reported `CFBundleShortVersionString` `0.9.2` and binary `--version` `0.9.2` with hardened
runtime. Pre-tag checks passed (6 secrets, 2 vars; signing keychain certs G2 not affected; `asc`
account check still lists 2 legacy affected certs not used by signing).

**Cask and bot-PR CI approval.** Cask PR #49 (`chore/cask-0.9.2`, head `12ce5426`) opened by the
release workflow; its CI run `52421926405` was `action_required` (bot-opened PR) and was approved,
with `Gate success` green; the PR squash-merged as `e683af1`. Post-merge `main` CI run
`52424170106` on `e683af1` is green — all jobs success (`UI registry`, `Lint and static checks`,
`Swift shell`, `Tests and coverage`, `TCC integration`, `Gate success`). `main` `Casks/anton-cu.rb`
reads version `0.9.2` with sha256 `2d34f007...` matching `SHA256SUMS`.

**Pending.** The owner install/Homebrew smoke for `0.9.2` is not yet run (the owner installs and
tests next; cask/PKG install needs admin). `RT161`/`RT162` are on hold until the app is installed
and verified by the owner; `RT174`–`RT176` (`1.0.0`) remain PENDING owner tag go-ahead. Records in
the records PR (branch `topic/re13-rt173-records`).

## Round — 2026-12-31 permission guide implementation and review reconciliation (topic/permission-guide)

**Scope and status.** The oracle-style permission guide is implemented on branch
`topic/permission-guide` (Phases 0–4 committed; Phase 5 docs reconciliation); it is **not merged
and not released**. It is guidance only: the user performs every permission change; there is no
programmatic grant, no TCC prompt API, no `TCC.db` access, no `sudo`, no private API, and no
instructing or relying on Bypass System Protections. On macOS 27.3+ the copy guides
`+` → **Choose App** for the signed app.

**Deep-link evidence (Phase 0).** `docs/spikes/28-settings-deep-links-macos-27-4.md` supersedes the
RE7 `RT71` root fallback as the preferred route: the installed extension
(`/System/Library/ExtensionKit/Extensions/SecurityPrivacyExtension.appex`, bundle id
`com.apple.settings.PrivacySecurity.extension`) exports the query anchors `Privacy_Accessibility`
and `Privacy_ScreenCapture`; the local host probe on macOS 27.4 build `26D5036l` shows System
Settings launching (owner `System Settings`, bounds 740×738) while `kCGWindowName` is `nil` without
Screen Recording and owner/bounds are returned; external measured reports for 27.3+ (WinPin
2026-12-18, AssemblyAI/blurt PR #770, Michael Tsai 2026-11-30, Apple Developer Forums thread
860570, TidBITS 2026-12-16) confirm the modern `…PrivacySecurity.extension?Privacy_Accessibility`
URL opens the pane titled System & App Protection Override (no separate override URL exists;
`Privacy_AllFiles` lost sub-pane targeting). Mapping: Accessibility below 27.3 and the 27.3+
override pane use `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`;
Screen Recording uses `…PrivacySecurity.extension?Privacy_ScreenCapture`; the legacy
`com.apple.preference.security?…` form is only a fallback when the modern URL fails to open, and
`privacy_and_security_root` only a fallback. `PermissionRuntime::override_pane_verified` is `true`
and `permissions.guide` returns pane `system_app_protection_override` on 27.3+; no wire-shape or
`admin_version` change.

**Implementation (Phases 1–4).** Rust pane mapping and regression tests; shell immediate probe
`permissions.ensure{needs_ax:false, needs_screen:false, needs_fda:true}` (returns immediately,
never the 240 s default) and live `status.get` dashboard permissions state; `PermissionGuideModel`
(phases `accessibility` → `screen_recording` → `done`, 0.5 s refresh while the panel is visible,
1 s Done hold, injected sleep/clock seam), `PermissionGuidePanel` (non-activating floating rounded
panel docked to Settings), `PermissionGuideView`, `SettingsWindowTracker` (matches System Settings
by window-owner PID whose bundle id is `com.apple.systempreferences` and reads `kCGWindowBounds`
only — never `kCGWindowName`; 16 pt gap, edge clamp, centered fallback, 30 Hz tracker),
`AppDragSourceView` (`NSDraggingSource` app-bundle file-URL drag, 48×48 icon, no copy-path
control), and `PanelPresenter` wiring (`grant-permissions` and the card action explicitly start the
guide, hide the main panel, open the first unmet pane, show the guide panel and restore the route
on close; Screen Recording Finish & apply terminates/relaunches). First-run launch shows the
onboarding card only and never opens System Settings.

**Decision 7 runbook amendment.** `docs/runbooks/permissions-and-tcc.md` rules 3 and 4 and G-4 now
state explicitly that once the user has explicitly started the guide, the visible guide panel may
open the **next required** System Settings pane when the current permission flips to granted
(Accessibility → Screen Recording), while opening Settings is still never done at launch, from the
card-only first run, or while the guide is hidden; no TCC prompt API is ever called. §2 records the
guide panel, explicit start, card-only first run, the immediate-probe wording
(`needs_ax:false, needs_screen:false, needs_fda:true`) and the modern URLs (legacy only fallback);
the stale "no verified deep link" / `privacy_and_security_root` default claims contradicting record
28 are removed. `docs/PROJECTPLAN.md` Q15 and the source inventory are reconciled to match.

**Counts.** The UI registry is **130 controls** (route 03 = **18 controls**; the permission guide
adds the nine guide controls) and `CopyKeys` / `Localizable.xcstrings` is **318 keys**. The
generated registry/inventory/measurements, mockups, snapshots, README and UI docs moved in Phase 4;
PROJECTPLAN/STATUS/TODO are updated in Phase 5. *(Superseded later on 2026-12-31 by the zero-FDA
Safari setup revision: **137 controls**, route counts 01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8,
08=11, 09=12; `CopyKeys` **319**.)*

**Verification.** Rust: 4,916 tests passed. Swift: 355 ShellKit tests, 35 app tests.
`node scripts/gen-ui-registry.mjs --check` → 9 screens, 130 controls and copy keys OK.
`bash scripts/fixtures-verify.sh` → 58 fixtures OK. Mockup captures: 9 screens × 2 themes
(`scripts/capture-mockups.sh`, no console errors). Known pre-existing coverage baselines: the
Swift 90% per-file line floor remains unmet for the AppKit/SwiftUI view-and-glue files
(`Presenter`, `App`, `PanelHostController` views/glue, and the guide/panel view files); these are
recorded as pre-existing baselines, with no new coverage exclusion added.

Also superseded by the zero-FDA revision below: this round's `permissions.ensure{needs_fda:true}`
probe shape (the permissions payload and `permissions.ensure` now carry no `full_disk_access` and no
`needs_fda`).

## Round — 2026-12-31 zero-Full-Disk-Access Safari automation and Safari setup (topic/permission-guide working tree)

**Outcome.** The owner approved the mockup changes and the zero-FDA Safari automation change landed
on branch `topic/permission-guide` (uncommitted working tree on top of `8d486e8`; **not merged and
not released**). Full Disk Access is removed from the product:
- the FDA probe, `needs_fda`, and the `full_disk_access` field are removed from
  `status.get.permissions`, `permissions.guide.permissions` and `permissions.ensure` (payload
  `{state, accessibility, screen_recording, input_monitoring:"not_required"}`; ensure reply
  `{ok, accessibility, screen_recording, input_monitoring}`);
- `crates/cu-macos/src/webdriver.rs` (plist read/backup/atomic write/read-back/rollback) is deleted;
- `mcp.safari.enable` is removed — the frozen admin op set is now **16 ops (11 + 5)**: `status.get`,
  `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`,
  `preview.get`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `recording.start`,
  `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare`;
- the error codes `webdriver_plist_denied` and `safari_restart_required` are removed;
- `mcp.safari.check` is Full-Disk-Access-free: it spawns `/usr/bin/safaridriver` on an explicit free
  loopback port, polls `GET /status`, sends `POST /session` with the Safari capability, classifies
  startup stderr not-configured/`--enable`/authentication or the `Allow remote automation` gate as
  `disabled`, a session id as `enabled`, and timeout/other as `unknown`; it never reads
  `~/Library/WebDriver/com.apple.Safari.plist` or Safari's container preferences.

**Safari activation is user-performed.** Primary path: Safari ▸ Settings ▸ Advanced ▸ Show features
for web developers, then Safari ▸ Settings ▸ Developer ▸ Allow remote automation and external agents;
quit Safari fully (⌘Q) and reopen. Optional fallback: the user copies `/usr/bin/safaridriver --enable`
and pastes it into Terminal (entering their administrator password there); Anton-CU offers
**copy-only** (`copy-safaridriver-enable`), never opens Terminal, never runs `--enable`, never uses
`sudo`, and never asks for or stores credentials.

**UI.** The Dashboard gains `safari-setup-dialog` (opened by `open-safari-setup` or the
`toggle-safari-mcp` toggle when automation is not enabled): `safari-automation-steps`,
`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`, `close-safari-setup`,
and `safari-setup-done` → the local Restart Safari dialog. The Browser bridge Safari card adds
`open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable` and 5 steps. Screens
02/03/09 carry no FDA row, control or note: `computer-apps.note.safari-automation` replaces the FDA
note, `onboarding.note.permissions` drops FDA, and `panel.restart-safari-dialog.body` is updated.
`toggle-safari-mcp` sends `mcp.safari.set` only (it never enables Safari automation).
`scripts/enable-safari-mcp.sh` is rewritten no-FDA: explicit-port probe, interactive `enable` can
run `/usr/bin/safaridriver --enable` in the user's own terminal, no plist read/write. Decisions and
requirements amended in place: `RD-16` (zero-FDA Safari automation, manual enable, FDA-free probe,
no plist write, no `mcp.safari.enable`) and `R-77`/`R-84`/`R-118`/`R-119`/`R-120`/`R-121`.

**Review evidence (build/review: oracle, fda, settings, docs, ux).**
- **Oracle:** the KimiCU 0.7.10 oracle ships no Safari MCP and no Full Disk Access handling — no
  `WebDriver`/`~/Library/WebDriver`/`AllowRemoteAutomation`/`Privacy_AllFiles` strings or anchors;
  Safari appears only as bundle IDs in the recording classifier (`docs/KIMICU-HOW-IT-WORKS.md:428-429`),
  and the oracle's browser path is the WebBridge extension/daemon with no browser TCC permission.
  This confirms there is no oracle Safari automation contract to port.
- **FDA platform facts:** on macOS 14–27.2 Full Disk Access (`kTCCServiceSystemPolicyAllFiles`) is
  all-or-nothing per app (consent cannot be scoped to `~/Library/WebDriver`; "Files & Folders"
  categories do not include it); on macOS 27.3+ Apple added **Choose Folders** fronted by
  `kTCCServiceSystemPolicyPrivateFolders`, and `~/Library/WebDriver` falls in that private-folder
  class — but there is no public API to request or inspect the grant scope, and the product chose
  **zero-FDA** anyway (no probe, no write, no UI concept). `docs/re` has no notes on WebDriver /
  `AllowRemoteAutomation` / `safaridriver` / FDA (`permissions-ensure.md` covers only AX + Screen
  Recording).
- **`safaridriver` is FDA-free and Apple-signed/entitled:** a non-FDA process can spawn it, poll
  `GET /status` on an explicit port, and `POST /session`. On 27.4 the `safaridriver -p 0` stderr
  port-line assumption proved unreliable, so the probe uses an explicit free loopback port — the
  same design as the rewritten helper.
- **Safari Settings path (owner-verified flow; contract evidence):** Safari ▸ Settings ▸ Advanced ▸
  Show features for web developers, then Developer ▸ Allow remote automation and external agents;
  quit Safari fully and reopen. Whether the checkbox changes `~/Library/WebDriver` on 27.4 and
  whether Show features is a strict prerequisite is the remaining owner-run check (`RT162`).
- **27.4 Settings pane naming:** `Privacy_Accessibility` opens **System & App Protection Override**,
  `Privacy_ScreenCapture` opens **Screen & System Audio Recording**; `Privacy_AllFiles` loses
  sub-pane targeting and lands on the Privacy & Security root (reproduced twice) — moot for the
  zero-FDA product since the FDA pane link is removed.
- **Optional command is copy-only:** `/usr/bin/safaridriver --enable` remains the user's own
  Terminal action; the product copies the literal only.

**Supersessions and open items.** `PR-16` is **closed as superseded** and `RT161` is superseded by
this design (no FDA grant to prove, no plist write to perform — there is nothing on the launch-agent
child path any more). `RT162` (owner-run Safari Settings checkbox verification on 27.4) **remains
open** as the remaining manual check; the Developer-features prerequisite stays copy-only in
`safari-automation-steps` / `safari-setup-steps` (`OPEN-1`). Earlier UI review findings — guide
panel docking side (below vs beside/inside System Settings), duplicate onboarding dialog/inline
guide, Accessibility copy, and 27.4 Settings pane naming — were **not** part of this change and
remain open.

**Counts and measurements.** Registry **9 screens, 137 controls** (01=35, 02=9, 03=17, 04=22, 05=16,
06=7, 07=8, 08=11, 09=12), **319 copy keys**. Measurements: screen 02 560×683 fits; screen 03 card
430×293 / guide 430×366; screen 04 22 controls 560×736 with scrollHeight 701; screen 09 12 controls
560×695 fits (`fits: true`).

**Verification.** Workspace tests pass; Swift: ShellKit **359 tests / 57 suites**, app **35 tests**,
SwiftLint and SwiftFormat clean; `node scripts/gen-ui-registry.mjs --check` → 9 screens, 137 controls
and copy keys OK; `node scripts/measure-mockups.mjs --check` → 22 route/theme measurements match.
Pre-existing Swift view/glue coverage baselines remain (no new exclusion added).

## Round — 2027-01-01 permission-guide review closures, Anton identity, own-code capture and CLI/MCP parity (topic/permission-guide working tree)

**Scope and status.** The branch `topic/permission-guide` (Phases 0–5 complete, plus the Anton
identity revision and uncommitted working-tree changes; **not merged and not released**) closes the
four UI review findings left open by the 2026-12-31 zero-FDA round and lands the Anton identity,
own-code UI capture, and CLI/MCP parity. This round supersedes the 2026-12-31 counts (137 controls /
319 copy keys) with **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8,
08=10, 09=12) and **312 copy keys** (English only).

**Closed findings.**
- **Guide docking side — closed.** `SettingsWindowTracker.computeDock` docks the single floating
  guide panel 16 pt to the left or right of the System Settings window (whichever side has more room
  inside that screen's `visibleFrame`), top-aligned with the Settings window and clamped inside
  `visibleFrame`; it never docks below the Settings window, and it centers in the main screen's
  visible frame when no Settings window is found. Matching tests are in
  `SettingsWindowTrackerTests` / `PermissionGuidePanelTests`.
- **Duplicate dialogs — closed.** The guide and onboarding card are mutually exclusive:
  `PanelPresenter.presentPermissionGuide` hides the onboarding card and collapses the main panel
  before showing the guide; `raiseOnboarding` closes the guide session before raising the card. The
  first-run launch shows the onboarding card only and never opens System Settings or the guide
  panel.
- **Accessibility copy — closed.** The macOS 27.3+ copy variants use **System & App Protection
  Override** and `+` → **Choose App** for the signed app, replacing the below-27.3 drag/switch
  instructions; the guide title, hint, drag/choose row, status lines and onboarding note in
  `Localizable.xcstrings` and `docs/ui/UI-COPY-DECK.md` carry both variants. English remains the
  only language shipped.
- **27.4 Settings pane naming — closed.** On macOS 27.4 `Privacy_Accessibility` opens **System &
  App Protection Override** and `Privacy_ScreenCapture` opens **Screen & System Audio Recording**;
  the Screen Recording guide title uses the new `onboarding.guide.screen-recording` key
  (`System Settings · Privacy & Security · Screen Recording` below 27.3 / `… Screen & System Audio
  Recording` on 27.3+), and `onboarding.guide` carries the Accessibility / System & App Protection
  Override variants.
- **Full Disk Access removal — closed (zero-FDA, recorded 2026-12-31 and re-verified here).** No
  FDA probe, no `needs_fda`, no `full_disk_access` field; `mcp.safari.enable` and the
  `webdriver_plist_denied` / `safari_restart_required` codes are removed; `mcp.safari.check` is
  FDA-free; Safari automation is user-enabled in Safari Settings (Advanced → Show features for web
  developers; Developer → Allow remote automation and external agents; quit and reopen); the
  `/usr/bin/safaridriver --enable` guidance is copy-only and the app never opens Terminal, never
  runs `--enable`, and never uses `sudo`.
- **Own-code capture — closed.** `apps/AntonCU/Sources/AntonCU/WindowCapture.swift` captures
  windows in-process (`CALayer.render(in:)` for layer-backed views with a `cacheDisplay` fallback;
  no `/usr/sbin/screencapture` and no subprocess). Verification hooks in `AppVerification.swift`:
  `ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`,
  `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark`,
  `ANTON_CU_CAPTURE_WINDOW=<png path>`. `ANTON_CU_UI_GUIDE=1` uses the verification-only
  `PanelPresenter.showPermissionGuideForVerification` (no probe, no Settings pane); the user-facing
  `beginPermissionGuide` probes first and short-circuits when both permissions are granted.
  `scripts/capture-app.sh` captures every route/theme into `build/ui-captures/`
  (`<slug>-<theme>.png`, `03-card-<theme>.png`, `03-guide-<theme>.png`);
  `scripts/visual-conformance.sh` runs capture-app then `scripts/compare-ui-captures.swift` →
  `build/ui-captures/report.md`. The comparator supports png/jpg/jpeg, normalizes Retina captures,
  splits route 03 into card/guide files (host permission-state dimension mismatch is REVIEW),
  compares route 07's top-left primary preview crop review-only, and has `--self-test` (PASS, 0
  failures). Latest live comparison: **14 PASS (deltas 11.1–19.9), 6 REVIEW, overall PASS**.
  Service-backed guide data needs a Developer ID-signed app (the service enforces the app-identity
  peer gate); unsigned local builds still capture the non-service panels.
- **CLI/MCP parity — closed.** `anton-cu` now has per-tool kebab-case subcommands mirroring the MCP
  tool names: 24 in the release build (20 invoke + 4 recording) and 25 with
  `--features cu-service/debug-tap`, plus `session` (stdin loop over one persistent UDS connection),
  `service`, `mcp`, and `update`; global `--deadline-ms` (default 180000), `--attachment-dir`, and
  `--json`; recording consent via an interactive TTY prompt or `--consent` (non-TTY without
  `--consent` denies and forwards nothing); `get_app_state` reports `screenshot: W×H px`; MCP tool
  results carry the additive `attachments` array (including `data_base64`) when the UDS reply
  returns attachments. `scripts/uds-probe.sh` defaults are fixed to
  `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`. Naming cleanup: no
  `KIMI_CU_*` environment variables remain (only `ANTON_CU_*`); update staging prefix
  `anton-cu-upgrade-`; `debug_tap` log prefix `/tmp/anton-cu-pidtap-`.
- **Anton identity — recorded.** The Anton mark replaces the earlier iconography on the app icon,
  the panel logo, the status item, the guide row and the drag source; screens 08 and 09 render no
  visible Proposal tag or policy line while their `origin: proposal` registry metadata stays; the
  menu-bar icon chooser (`choose-menu-bar-icon` and five copy keys) is removed and the
  `menu_bar_icon` wire field is retained and ignored by the shell.

**Route geometry and fixture.** `Route.swift` heights: 01 420×736 (overflows, 84 hidden px), 02
560×683, 03 430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42
hud, 07 320×278 preview, 08 560×639, 09 560×676; only routes 01, 04 and 05 overflow.
`fixtures/kimicu-0.7.10/ui/panel-navigation.json` is updated to the same geometry and
`fixtures/kimicu-0.7.10/manifest.json` records sha256
`e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh`
reports OK (58 fixtures).

**Verification and open items.** Recorded on the branch: Rust workspace tests pass (default and
feature-on), Swift 60 app / 397 ShellKit tests pass, mockup Vitest passes (32 tests), `node
scripts/gen-ui-registry.mjs --check` OK (9 screens, 136 controls and copy keys),
`node scripts/measure-mockups.mjs --check` OK (22 measurements), `scripts/fixtures-verify.sh` OK
(58 fixtures), `compare-ui-captures.swift --self-test` PASS, visual conformance PASS (14 PASS /
6 REVIEW). Still open: `RT162` (owner-run Safari Settings checkbox verification on 27.4); the
pre-existing Swift view/glue coverage baselines (no new exclusion added); the branch is not merged
or released, and `RT174`–`RT176` (`1.0.0`) wait on owner tag go-ahead. Phase 5 documentation
reconciliation (same 2027-01-01 round) closed the earlier follow-up: the retired
`settings.menu-bar-icon` row is removed from `docs/ui/UI-COPY-DECK.md` (Gate L1 deck-vs-catalog
diff empty, 312 keys each), and `docs/ui/UI-BEHAVIOUR.md`, `UI-DATA-MAP.md`, `UI-GAP-REGISTER.md`,
`UI-DESIGN-SYSTEM.md`, `docs/PARITY.md`, and `docs/UI-CONTRACT.md` now describe the Anton identity
without a menu-bar icon chooser; remaining `choose-menu-bar-icon` mentions there are explicit
removal/provenance notes.
