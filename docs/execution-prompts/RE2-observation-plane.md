> Paste everything below the rule into the executing agent.

---

# RE2 — Observation plane (Phase 2): execution prompt

You are the executing agent for **`RE2` — Observation plane**, one epic of the Anton-CU port
(KimiCU 0.7.10 → a local-only Rust service plus a SwiftUI shell). You own `RT17`, `RT17A` and
`RT18`–`RT28`: the frozen tool catalog (21 schemas), the platform AX layer, the observation
store/lease/binding, the renderer, the six observation and activation tools, and the three
system-state subscription tools.

**Why it matters.** Input cannot be correct without a snapshot and a lease. Every downstream plane —
screenshots (`RE3`), input (`RE4`), control surfaces (`RE5`), the shell (`RE6`), recording (`RE8`) —
observes through what this epic builds. A wrong byte here (a page error string, a depth constant, a
truncation reason) silently changes what every agent sees and what every action targets.

**Pairing.** This prompt pairs 1:1 with `docs/epic-task-sheets/RE2-observation-plane.md`: same epic,
same tasks `RT17`, `RT17A` and `RT18`–`RT28`, same trace ids `RFR-5`, `RFR-7`, `RFR-9`. Read the
sheet; if the two ever disagree, stop and report it — do not pick one silently.

**Mandates that bind every task.**

- **Method:** strict TDD. The named failing test is committed and run first (Red), the complete
  behaviour makes it pass (Green), then refactor, then validate. No code-first.
- **Writer:** `tdd-rust-writer` for `RT17`, `RT17A` and `RT18`–`RT28`. `shell-code-writer` owns any `.sh`
  script this epic lands (a fixture capture or verification script in `RT28`). `tdd-swift-writer` is
  not engaged: sheet §12 disposition (b) records no Swift display binding in RE2 because the UI
  contract adds no observation binding, so this epic owns no `.swift` change. PR fixes go to
  `pr-fix-rust-writer` (and `pr-fix-swift-writer`). You do not write Rust, Swift or shell yourself.
- **Coverage:** 90% line **and** 90% branch for Rust, each measured alone, non-zero counts, never
  excluded, lowered or satisfied by a filtered suite. The only exclusion is `src/main.rs`.
- **Runtime:** there is no async runtime. Threads, channels and a plain cancellation flag. A platform
  callback resolves a channel and never runs engine code on its own thread.

## Read first (in order)

The repository has **no `AGENTS.md` and no `CODE_STRUCTURE.md`**. Do not invent them: the rules live at
`${HOME}/.agents/`, and `docs/DESIGN.md` §3.2 is the layout authority for this workspace.

1. `${HOME}/.agents/rules/global-hard-rules.md` — no hallucination; never defer work.
2. `${HOME}/.agents/rules/coding-guidelines.md` — lean TDD, the single 90% gate, the four test
   categories, the mock discipline, the Rust language rules.
3. `docs/PROJECTPLAN.md` — §1.1 (MVP vs post-port), §1.2 (scope and change control), **§2.1 and §2.2**
   (the `RE2` row and its deliverables), **§3 Phase 2** (Entry, Prove, Exit), **§4 `RE2`** (the
   thirteen task bullets), §5.1 (testing/coverage), §5.6 (engineering standards), §5.7 (the `R-` map),
   §6 (risk register), §7.1 (`M2`).
4. `docs/ARCHITECTURE.md` — §1.1 (`RD-5`, `RD-5A`; `RD-13`/`RD-14` for context), §4.1 (crates and the
   one-way graph), §4.4 (the Observation trait's facts), **§5.2 (observation data model)**, §6 Flow 3
   (observe, act, verify), §9.4 (budgets).
5. `docs/DESIGN.md` — §2.2 step 4 (observation is the fourth seam), §3.1–§3.2 (crate graph, layout),
   §3.4 (no async runtime), §5.3 (cancellation and deadlines), **§6.5 (observation shapes)**, §6.7
   (serialization pitfalls), §7 (error taxonomy and precedence), §8 (test tiers, fixtures, golden
   host), §11 (`Q1`, `Q2`, `Q14`).
6. `docs/PARITY.md` — **§Oracle pin**, §Fidelity classes, **§RFR register** (`RFR-5`, `RFR-7`,
   `RFR-9`), **§3** (tool schemas and alias map), §4 (result envelopes), **§5** (observation and
   accessibility), §7's `in19` row, **§Unverified register** (`U-12`–`U-25`, `U-35`), §Blocking
   (`B-7`), §Capture and promotion, §ID integrity.
7. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.1 (runner labels and the TCC lane), §2.2 (toolchain
   pins), **§4.1 (the ordered gate)**, §4.2, §4.3, §4.4, **§9 (the local gate)**, §11 (`O-13`).
8. `docs/runbooks/local-development.md` §2 (build and run, `ANTON_CU_DATA_DIR`) and §3 (the local gate);
   `docs/runbooks/permissions-and-tcc.md` §1–§2 (probes without prompting; grants are per code
   identity); `docs/runbooks/protocol-compatibility.md` §1.5 (observation and action binding).
9. `docs/source-inventory.md` — **§"Snapshot store, paging, pinning" (118–141)**, §"Tool engine"
   (153–271), **§"Observation & screenshots" (274–330)**. These are the recovered facts; the
   `file:line` anchors in the task bullets point here.
10. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — §5 (tool execution design), **§6 (observation design,
    398–423)**.
11. **Source-oracle files** (committed, hashed in `PARITY.md` §Oracle pin — verify before capture):
    `artifacts/tool-schemas.json`, `artifacts/tool-dispatch-table.json`,
    `artifacts/kimicu-uds-protocol.json`, `artifacts/key-functions.txt`.
    The source binary `/Applications/KimiCU.app/Contents/MacOS/kimi-cu` (Mach-O arm64, SHA-256
    `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, probe date 2026-12-13) is
    **read-only evidence and is not redistributed**; the repo pin is verified with
    `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` (must exit 0).
    `docs/re/**` is **local-only and optional**: it is gitignored and absent from a clean clone, so it
    is never a prerequisite and its absence is never a `BLOCKING:`. When it is present, read the
    relevant note and pseudo-C as supplementary evidence; when it is absent, use `artifacts/**`,
    `fixtures/kimicu-0.7.10/**` and `docs/source-inventory.md` instead.
12. **Source-oracle tests:** there are none. The source repo has no test, spec or fixture (`Gap 2`,
    `F-7`), so `source_oracle` cites a recovered symbol/address plus a committed artifact line, and the
    oracle for this epic is the pinned binary plus these fixtures:
    `fixtures/kimicu-0.7.10/ax/depth-bound.json` and
    `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (entry, from `RT01`/`RT02`);
    `fixtures/kimicu-0.7.10/ax/liveax-timeout.json`, `…/ax/page-failure-strings.json`,
    `…/ax/readpage-limit.json`, `…/ax/image-mode-publish.json` (`RT28`, closing `U-21`–`U-25`);
    `fixtures/kimicu-0.7.10/tools/list-windows-extra-args.json`, `…/tools/alias-acceptance.json`,
    `…/tools/schema-descriptions.json` (`U-12`–`U-14`, not closed here);
    `fixtures/kimicu-0.7.10/tools/subscribe-system-state.json`, `…/get-system-state.json`,
    `…/unsubscribe-system-state.json` and their three `…-schema.json` siblings (`U-50A`–`U-50F`,
    landed with `RT17A`);
    `fixtures/kimicu-0.7.10/input/activate-window-effect.json` (`U-35`, not closed here).
    `fixtures/kimicu-0.7.10/manifest.json` records each file's SHA-256, `kind`, capture command,
    source-side assertion and the pin; `scripts/fixtures-verify.sh` re-checks it offline.
13. Standards: `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md` (`RS-1`–`RS-24`; `RS-9`, `RS-13`,
    `RS-14`, `RS-15`, `RS-16` matter most here), `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLELANG.md`,
    `${HOME}/.agents/standards/CODINGSTANDARDS-SIMPLECODE.md`,
    `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`. `CODINGSTANDARDS-SWIFT.md` (`SW-1`–`SW-14`)
    is not needed: sheet §12 disposition (b) records no Swift display binding in RE2.
14. `docs/epic-task-sheets/RE2-observation-plane.md` — this epic's sheet: metadata, the thirteen tasks
    with their five fields, the negative matrix, the gate, the exit criteria, the open questions.

### UI contract (read first)

This epic consumes three of the ten frozen UI documents (`R-92`; subset fixed by `docs/PROJECTPLAN.md`
§2.3). `RE11` maintains these references and verifies them by review; there is no automated docs
gate (removed 2026-12-21). Read them before plan mode: `docs/ui/UI-DATA-MAP.md` §1 settles the
binding for every value this epic returns —
the shell is an `admin`-only UDS client, so it never sends `invoke`, never parses an observation and
never sees a snapshot. That excludes the two bindings this epic would otherwise imply: a `tree_text`
display and a stale-page error surface. This epic adds neither.

| Document | What it governs | Used for here |
|---|---|---|
| `docs/ui/UI-DATA-MAP.md` | service op ↔ shell-state bindings; what the shell stores, what it must never write, and typed error → copy | §1 is the governing text: no route calls an observation op, and neither `tree_text` nor the stale-page failure is shell state or copy |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints, announcements | nothing in this epic binds here; sheet §12 disposition (b) records no Swift display binding in RE2, so no display is asserted by this prompt |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy, clamping | nothing in this epic binds here for the same reason; the display is deferred to the UI contract / RE11 |

### Recorded RE2 dispositions (sheet §12)

- **Layout (sheet §12 OPEN a):** `PARITY.md` `target_impl` cells win; `DESIGN.md` §3.2 is amended to the
  implemented layout (`tools/`, `observation/`, `ax/{mod,attrs,read,chromium}.rs`, `handlers/`), and
  the sheet owned units now name `cu-core::observation`.
- **Shell display (sheet §12 OPEN b):** no `.swift` change in RE2 — the UI contract makes the shell an
  `admin`-only client that never parses an observation (`docs/ui/UI-DATA-MAP.md` §1); the display is
  deferred to the UI contract / RE11 (sheet §11 item 5). `tdd-swift-writer` is not engaged.
- **Depth (sheet §12 OPEN c):** 63 (`RD-5`; `docs/spikes/10-ax-depth.md`; `B-7` resolved).
- **Approval token (sheet §12 OPEN d):** `get_window_state` guard + adapter only; no approval code in
  RE2 (`Q14` remains open).
- **Unverified fixtures (sheet §12 OPEN e):** `U-12`/`U-13`/`U-14` stay `unverified` with their named
  fixtures and closure task RE10 `RT99`.
- **Renderer golden fixtures (`R-1`):** captured byte-goldens
  `fixtures/kimicu-0.7.10/ax/render-app-state.json` and
  `fixtures/kimicu-0.7.10/ax/render-node-page.json` gate `ax07`–`ax09` at `bytes` fidelity.
- **Image-mode publish (`U-25`):** the runtime prior-snapshot usability probe could not be executed;
  `U-25` stays unresolved behind `feature_disabled` and the contract is proven statically
  (`ax/image-mode-publish.json`), never guessed.
- **Swift line budget (`CI-1`, resolved 2026-12-16):** the
  `find apps/AntonCU -name '*.swift' -not -path '*/.build/*'` scans exclude the gitignored `.build/`
  in `.github/workflows/ci.yml` step 9,
  `docs/CI-AND-RELEASE.md` §4.1/§9, `docs/runbooks/local-development.md` §3 and every epic
  sheet/prompt copy; `ARCHITECTURE.md` §1.1 carried the gate note. The local scan returned 2,415 lines.
  Superseded 2026-12-20: the line-budget scans and assertion were removed and the ~3,000-line budget is
  a design goal (RD-26).
- **Tests and CI:** default `Gate success` runs the TCC-independent `ax01`–`ax19`, `uds34`–`uds36`,
  `sch26`–`sch28` and result tests against the `cu-core` seam, `test-platform` fake, injected clock
  and committed fixtures; the golden-host ENTRY/bootstrap record (signing identity, signed harness,
  `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX
  conformance remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job; the
  `tcc-integration` lane remains planned and not in `ci.yml` (`O-13`).

**Supersession note (2026-12-28):** `O-13` is RESOLVED and `OPEN-7` is CLOSED: the `tcc-integration`
job landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`); the first green lane run on
`main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), with
pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) green including the lane.
The planned/not-in-`ci.yml` statement above is the historical pre-closeout record.

## Mission

Deliver the observation plane: the frozen 21-name catalog first, then bounded AX capture, a byte-exact
renderer, the snapshot store with pinning, the 60 s page lease with byte-exact failures, binding
refusal before any input, the six observation/activation tools and the three system-state subscription
tools — every one proven by its named gate test.

Deliver in this order (the order is load-bearing):

1. **`RT17` — Tool catalog, schemas, aliases and pseudo-tools** (`RFR-5`). `sch01`–`sch28` green except
   the fixture-open `sch02`/`sch22`/`sch23` and `RT17A`'s `sch26`–`sch28`; `sch21` and `sch24` green;
   `control_panel.open` (18-byte literal) and `control_panel.open_bu` (21-byte) preserve their literals
   and one reply; the catalog freezes 21 names, tags 0–20 and the unknown-tool sentinel `0x15`; catalog
   order is metadata, tag order dispatches; unknown name → `unknown tool: <name>`.
2. **`RT18` — Traversal budget and capture bounds** (`RFR-7`). `ax01`, `ax03` green; 4,000 nodes,
   depth 63, 2,097,152 bytes, 5 s monotonic deadline; cancellation wins; truncation reasons exact.
3. **`RT19` — AX reader and attribute semantics** (`RFR-7`). `ax04`, `ax05` green; one multi-attribute
   copy per node; 0.2 s messaging timeout; the single-name type-5 asymmetry; `ax06` stays unverified
   until its fixture.
4. **`RT20` — Observation renderer** (`RFR-7`). `ax07`, `ax08`, `ax09` green; output byte-compares;
   `windows.count >= 2` block; negative `offset`/`limit` return typed `RenderError::NegativeOffset`/
   `RenderError::NegativeLimit` instead of the source trap (D-23/RD-23).
   *UI:* `docs/ui/UI-DATA-MAP.md` §1 — the rendered page is a `tree_text` value the service returns;
   the shell is an `admin`-only client and never parses an observation, so this epic adds no shell
   display for it.
5. **`RT21` — Snapshot store and pinning** (`RFR-7`). `ax11`, `ax13` green; no entry TTL; `publish`
   mints a UUID and clears the lease; `invalidate` clears a matching target; nothing on disk.
   *UI:* `docs/ui/UI-DATA-MAP.md` — the snapshot id is shell-held state passed back into later ops; the
   shell never mints, persists or rewrites it.
6. **`RT22` — Page lease and paging** (`RFR-7`). `ax14`, `ax17` green; `ax15` is authored red and
   flips only when `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` (`U-23`) is committed, so the
   four unquoted strings are never typed from memory; `ax16` stays unverified until `U-24` pins clamp
   vs reject, the `limit = 0` behaviour and the typed `RenderError::NegativeOffset`/`NegativeLimit`
   divergence (D-23/RD-23) instead of the source trap; expiry zeroes the lease; `offset > 0` needs a snapshot id.
   *UI:* `docs/ui/UI-DATA-MAP.md` §1 — the lease and its expiry are service state; the contract has no
   stale-page state for the shell, so the service returns the exact failure and this epic adds no UI
   state for it.
7. **`RT23` — Binding refusal before input** (`RFR-7`). A foreign id and an expired lease are refused
   before any delivery call (spy proves zero calls); the 120-byte error is byte-exact; one API for
   `RE4`.
   *UI:* `docs/ui/UI-DATA-MAP.md` — a foreign id or an expired lease reaches the shell as a typed
   failure; the shell shows the recovery and never bypasses the refusal.
8. **`RT24` — Window inspection tools** (`RFR-5`). `sch03`, `res04` green, `sch02` unverified; scope
   precedence, sub-1×1 and non-layer-0 filtering, area-desc/name sort; `stale_window` string; no
   implicit launch.
   *UI:* `docs/ui/UI-DATA-MAP.md` — the window list feeds the window picker; order and filtering are the
   service's, never the shell's.
9. **`RT25` — App lifecycle tools** (`RFR-9`). `sch04`, `sch07` green; launch never raises,
   `activates=false`, ≤2 s; `activate_window` re-reads the front pid; `in19` is fixture-gated — its
   effect bytes flip only when `fixtures/kimicu-0.7.10/input/activate-window-effect.json` (`U-35`) pins
   them, and the plan assigns that fixture to `RT37`–`RT47`, so no decompiler artefact is encoded.
   *UI:* `docs/ui/UI-DATA-MAP.md` — `launch_app` and `activate_window` bind to the lifecycle controls;
   the shell reports the result and never re-targets.
10. **`RT26` — `get_app_state`** (`RFR-7`). `sch05`, `ax19`, `res05` green except `U-16`; the pinned
    gate order; 10 s cap; ≤3 extra windows; `mode=image` per `U-25`; permission recovery record.
    *UI:* `docs/ui/UI-DATA-MAP.md` — the result fields are shell-read state; a field no fixture proves
    stays unverified and is not surfaced as copy.
11. **`RT27` — `get_window_state` and Chromium classification** (`RFR-7`). `sch06`, `ax10` green; the
    guard rejects exactly `include_screenshot == Some(false) && include_text != Some(true)`; three
    local error strings; priming only on the snapshot path.
    *UI:* `docs/ui/UI-DATA-MAP.md` — the three local errors reach the shell as typed failures; the shell
    does not branch on the Chromium flags.
12. **`RT17A` — System-state subscription tools** (`RFR-5`). `uds34`–`uds36` and `sch26`–`sch28` green
    once their `U-50A`–`U-50F` fixtures land; `subscribe_system_state` takes `{app?, pid?}` (both
    omitted = frontmost changes), one subscription per observation context + connection, idempotent
    reuse returning the same `subscription_id` plus the latest state; notifications keep the newest
    reason and revision only — never screen contents or text; `get_system_state` (`subscription_id`
    required) returns the latest snapshot only, no history and no text; `unsubscribe_system_state`
    (`subscription_id` required) stops the shared observer after its last subscriber.
    *UI:* `docs/ui/UI-DATA-MAP.md` §1 — the subscription id and the latest state are shell-read service
    values; the shell never receives screen contents or text through a notification.
13. **`RT28` — Observation conformance suite** (`RFR-7`). Every `ax01`–`ax19` fixture and test, the
    six `U-20`–`U-25` fixtures, the 4,000-node scaling case, lease expiry, stale binding, page
    failures; the six page-failure strings prove the service boundary, not a shell surface.
    *UI:* no shell binding — `docs/ui/UI-DATA-MAP.md` §1 makes the shell an `admin`-only client that
    never parses an observation, so `tree_text` and the stale-page failure are service values. Any
    Swift display check is resolved as not an RE2 deliverable (sheet §12 disposition (b)), not
    asserted here.

**Epic exit** (`PROJECTPLAN.md` §3 Phase 2 Exit, restated in the sheet §11): `ax01`–`ax19` green in the
default run; `U-20`–`U-25` closed by fixtures or the phase blocked; the 4,000-node case truncates at the
documented boundary; `readPage` returns all six byte-exact failures in order; the four window/lifecycle
tools pass success and refusal fixtures; `uds34`–`uds36` and `sch26`–`sch28` are green with idempotent
subscription reuse, newest-reason/revision-only notifications and last-subscriber teardown; coverage
≥90/90 with non-zero counts and `Gate success` green; no other row left unverified without a named
closure task. The Phase 2 Exit shell-display sentence is not an `RE2` deliverable: the UI contract adds
no observation binding (`docs/ui/UI-DATA-MAP.md` §1), and sheet §12 disposition (b) records no Swift
display binding in RE2.

**Entry condition.** Do not start until the sheet's §2 is true: Phase 1 Exit passed, the `RT01`/`RT02`
fixtures committed and hashed (`ax/depth-bound.json`, `ax/snapshot-payload-layout.json`), their probe
records present, the Accessibility grant available for the signed capturing identity on the golden
host, the toolchain pins present, the platform seam (`RT09`) and the gate (`RT10`) in place. A missing
item is a `BLOCKING:` report — never a fabricated pass.

## Rules of engagement

1. **Plan mode first.** Before any edit, produce a written plan and get it reviewed: the task order,
   the exact files per crate, the failing test name per task, the fixture each row needs and whether it
   already exists, the rows you expect to flip, and the rows you expect to leave unverified. The plan
   must name `RT17`, `RT17A` and `RT18`–`RT28` and no other task.
2. **Branch.** Work only on `topic/re2-observation-plane`, cut from `main`. One PR for the epic.
   Never commit to `main`; never push a tag.
3. **Per-task agent tag and serial writes.** Each task is dispatched with its `Agent:` tag from the
   sheet (§8). One writer at a time per compile unit (`cu-core`, `cu-macos`, `cu-service`,
   `apps/AntonCU`); parallel only across disjoint units, and never two writers inside `cu-core::observation`.
4. **`OPEN:` handling.** When the plan does not settle a decision, the `OPEN:` lines in the sheet §12
   apply. Pick the option the source behaviour and the repo constraints imply, record the choice and
   its evidence in the PR body, and update any changed contract in the same PR. An `OPEN` is never
   closed by silence.
5. **`BLOCKING:` handling.** When a decision or dependency cannot be resolved from the repo, stop the
   epic, leave the branch green at the last completed task, and report
   `BLOCKING: <decision/dependency> — <exact decision needed>`. Never guess, stub or park it. The
   known candidates here: a missing `RT01`/`RT02` fixture, a missing Accessibility grant,
   an `RT28` row that cannot be pinned, and an `RD-5` vs fixture depth disagreement.
6. **Do not invent APIs.** Mirror the source names and semantics verbatim: tool names, JSON keys
   (snake_case), `error_code` values, error strings (byte-exact, including the 120-byte binding error and
   `AX pages expired after 60 seconds; start a new AX page`), truncation reasons, and the frozen
   `control_panel.open` / `control_panel.open_bu` literals. If a string or a bound is not in a fixture or
   a committed artifact, it is not known — capture it or raise `OPEN`/`BLOCKING`.
7. **No scope drift.** `RT17`, `RT17A` and `RT18`–`RT28` only. Screenshots, input delivery, approval
   policy, admin ops, MCP, shell routes, recording and `debug_tap` belong to other epics. `RT17` does
   not add a 22nd method to `hello.methods`.
8. **No id changes.** Never renumber, re-scope or merge a task. A discovered gap is an `OPEN`/`BLOCKING`
   plus, if the plan must change, an amendment to `PROJECTPLAN.md` and this sheet in the same PR.
9. **Fixtures before green.** A parity row flips to `match`/`fixed` only in the PR that lands its
   fixture and its green gate test. A `match` written ahead of a green test is a false green.
10. **Report honestly.** A count you did not measure is not reported. A skipped test is a failure. A
    row you did not pin is `unverified` and it is named.

## Development standards

- **Toolchain.** Rust stable `1.100.0`, edition 2024, MSRV from `[workspace.package] rust-version`
  (edition-2024 floor 1.85); branch coverage on the pinned dated nightly `nightly-2026-12-01` with
  `llvm-tools-preview`. Never a floating `nightly`, never `macos-latest`/`ubuntu-latest`.
- **Format, lint, docs.** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`.
- **Unsafe.** `cu-core` and `cu-service` carry `#![forbid(unsafe_code)]`. `cu-macos` uses `unsafe` only
  at the AX FFI boundary, each block with a `// SAFETY:` justification; no `unsafe` in `cu-core::observation`
  and none in a public signature.
- **Panics.** No `unwrap`, `expect`, `panic!`, `todo!` or `unreachable!` in library code. Malformed
  input, an unknown tool, an expired lease and a stale binding are typed results, never panics.
- **Error types.** `cu-core::error` per `DESIGN.md` §7.1; tool failures carry `error_code` + `error`;
  permission failures carry `{permission, entrypoint, retry_after}`; `ok`/`verified`/`effect`/
  `verification_required` keep the nil-vs-false rule (`DESIGN.md` §7.2). Precedence: auth/protocol →
  admission → binding/stale → cancellation over deadline over a late result (`DESIGN.md` §7.3).
- **Banned.** An async runtime (tokio and peers); any HTTP-server or telemetry crate (`deny.toml`
  `[bans]`, RD-7); `TcpListener`, `UdpSocket` and `NWListener` everywhere (`clippy.toml`
  `disallowed-types`, the Swift scan); `TcpStream` and `NWConnection` everywhere except
  `crates/cu-macos/src/safari_automation/`, where the one user-initiated probe client sits under a
  single module-level `#[allow(clippy::disallowed_types)]` citing RD-15 — that allow ships nowhere
  else and a listener planted there still fails the scan (`CI-AND-RELEASE.md` O-12). This epic adds no
  such allow and no network path. A third-party updater; a new tool name.
- **Dependencies.** Library-first, exact pins, promoted to `[workspace.dependencies]` on first use;
  `cargo deny check` and `cargo machete` must stay clean. No dependency for formatting, clocks or
  concurrency beyond the standard library and the core clock trait.
- **Clocks and crypto.** Bounds, leases and deadlines read the injected monotonic clock trait
  (`cu-core::clock`), never wall time and never a real sleep in a test. This epic adds no cryptography
  and no secret handling.
- **TDD placement and naming.** Unit tests in `src/**/tests.rs`; functional/integration/scaling tests in
  `tests/<category>/main.rs` with the matching nextest profile (`RS-15`). The frozen row names
  (`ax01_capture_budgets` … `ax19_capture_cap_and_extras`, `sch01`–`sch28`, `uds34`–`uds36`, `res04`,
  `res05`, `in19`) are the gate's identifiers and are used verbatim; every other test is
  `test_<unit>_<scenario>_<expected>` (`RS-9`). Mocks at boundaries via `mockall`; the platform fake is
  the `test-platform` feature.
- **Security.** No TCP listener and no loopback listener; the only permitted TCP client is the
  user-initiated `TcpStream` in `cu-macos::safari_automation`, which this epic does not touch. No
  telemetry, no upload (RD-7); snapshots, anchors and leases are memory-only; no permission is decided
  in Swift; a missing permission fails typed with the recovery record, never a silent fallback.
- **Copyright.** The project header on every new file per `CODINGSTANDARDS-COPYRIGHT.md`; no unresolved
  placeholder marker survives into a merged file. No AI attribution in commits or the PR
  (`global-hard-rules.md`).

## Validation gate

Run from the repo root. This is `CI-AND-RELEASE.md` §9 verbatim; if the two ever differ, the CI document
wins and both are corrected in the same PR.

```sh
#!/bin/sh
set -eu

# 1-3: lint surface
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6-8: supply chain + MSRV
cargo deny check
cargo machete
cargo hack check --rust-version --workspace

# 9: Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

Then this epic's own assertions, at `RT28` and on the PR head:

```sh
# Every fixture this epic needs is present, hashed and pinned (offline).
scripts/fixtures-verify.sh

# The two Phase-2 entry fixtures are in the manifest under their row paths.
jq -e '[.fixtures[] | select(.path == "ax/depth-bound.json" or .path == "ax/snapshot-payload-layout.json")] | length == 2' \
  fixtures/kimicu-0.7.10/manifest.json

# Both crates this epic changes carry tests in the default run.
cargo nextest list -p cu-macos --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest list -p cu-core --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'

# Every ax row test exists in the default run (no filter, no profile selection).
cargo nextest list --locked > target/nextest-list.txt
for t in ax01_capture_budgets ax02_depth_bound ax03_truncation_reasons \
         ax04_attribute_semantics ax05_system_reader_timeout ax06_live_provider_timeout \
         ax07_render_header ax08_render_flags_bounds_windows ax09_render_node_page \
         ax10_chromium_flags ax11_snapshot_store_pinning ax12_snapshot_payload_layout \
         ax13_publish_invalidate ax14_page_lease_order ax15_page_failure_strings \
         ax16_page_limit_validation ax17_binding_and_page_args ax18_image_mode_publish \
         ax19_capture_cap_and_extras; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: row test $t is not in the default run"; exit 1; }
done

# Every RT17A subscription row test exists in the default run.
for t in uds34_subscribe_system_state uds35_get_system_state \
         uds36_unsubscribe_system_state sch26_subscribe_system_state_schema \
         sch27_get_system_state_schema sch28_unsubscribe_system_state_schema; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: row test $t is not in the default run"; exit 1; }
done

# No skipped test anywhere in the crates (CI invariant 6, RS-16). Match every form:
# #[ignore], #[ignore = "…"] and #[ignore("…")].
if grep -RInE '#\[ignore[[:space:]]*(\]|\(|=)' crates/; then
  echo "FAIL: an #[ignore]d test exists"; exit 1
fi
```

All must exit 0. While iterating, use the fast subset `cargo nextest run -p cu-core` (or
`cargo nextest run -P <tier> <module>::<test>` for one row); coverage is a test-complete gate, not a
per-edit loop.

## Definition of done

- `RT17`, `RT17A` and `RT18`–`RT28` are all done: each named test is in the merge gate and green, each
  acceptance list in the sheet is satisfied, and each task's `RFR-n` trace pointer is present.
- Every parity row this epic owns reads `match` or `fixed`, each citing its committed fixture under
  `fixtures/kimicu-0.7.10/` and its exact gate test — **except** the rows the plan assigns to a
  downstream closure task (`U-12`, `U-13`, `U-14`, `U-16` → `RT99`; `U-35` → `RT37`–`RT47`), which stay
  `unverified` with their named fixture and appear in the PR body. Any other unverified row blocks the
  phase.
- Coverage is ≥90% line **and** ≥90% branch with non-zero counts on the workspace; the only exclusion
  is `src/main.rs`; no test is `#[ignore]`d, filtered out of the default run, or feature-gated off.
- The full gate is green on the PR head, and the branch is up to date with `main`.
- The documentation for every crate this epic touches is updated: the crate README (created in `RT09`
  if it does not exist yet), and the module docs for the catalog, the AX bound set, the observation
  store and the binding API. No README claims a not-yet-built fact.
- No `BLOCKING:` and no `todo!()` remains; every `OPEN:` taken is recorded in the PR body with its
  evidence and the contract it changed.
- `docs/spikes/` holds the Phase 2 conformance record and `scripts/fixtures-verify.sh` passes offline
  from a clean checkout.
- No shell binding is added for `tree_text` or the stale-page failure: the UI contract makes the shell
  an `admin`-only client that never parses an observation (`docs/ui/UI-DATA-MAP.md` §1). Any Swift
  display work is not an RE2 deliverable (sheet §12 disposition (b)).

## Finish

Hand back, in one report:

1. **Branch and PR** — `topic/re2-observation-plane` and the PR link; the `Gate success` run URL for the
   PR head.
2. **Pinned toolchain date** — the stable and nightly versions used, and the exact `RUSTUP_TOOLCHAIN`
   value the gate ran with.
3. **Stable seams** — the public `cu-core` APIs the next epics call (binding refusal, snapshot store,
   page lease, renderer, catalog, the system-state subscription registry), so `RE3` and `RE4` build on a
   named surface rather than a moving one.
4. **Parity evidence** — a table of the rows flipped: row id, fixture path, gate test selector; and the
   rows left unverified with their assigned closure task.
5. **OPEN decisions** — each `OPEN:` taken, the option chosen, the evidence, and the contract updated in
   the same PR.
6. **The gate result** — the commands run and their exit codes, including the count and coverage
   numbers as measured.

If the epic cannot finish, end with the exact `BLOCKING: <decision/dependency> — <exact decision needed>`
line and the last green commit SHA; leave the branch green at the last completed task.
