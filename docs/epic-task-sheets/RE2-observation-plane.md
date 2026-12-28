# RE2 — Observation plane (Phase 2) — epic task sheet

**Pairing.** This sheet pairs 1:1 with `docs/execution-prompts/RE2-observation-plane.md`. Same epic,
same tasks `RT17`, `RT17A` and `RT18`–`RT28`, same trace ids. A change to one side is a change to both
in the same PR.

| Field | Value |
|---|---|
| Epic | `RE2` — Observation plane (epic register: `PROJECTPLAN.md` §2.1) |
| Phase(s) | 2 (`PROJECTPLAN.md` §3, Phase 2) |
| Milestone | `M2` (`PROJECTPLAN.md` §7.1) |
| Size | L — 13 tasks, one writer-day each (T-shirt estimate, not a date) |
| Owner role(s) | `tech-lead-platform` (AX) with `tech-lead-core` (store/render) |
| Status | DONE — PR #15 — all 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed; `Gate success` green on the PR #15 head; squash-merged; branch deleted (`PROJECTPLAN.md` §7.4) |
| Post-merge remediation (2026-12-18) | RT23 binding refusal is satisfied: `BindingContext`/`deliver_indexed_action` wired into the input handlers with the byte-exact 120-byte `STALE_BINDING_ERROR`; padded `ax_filter` is trimmed across publish/continuation; `launch_app` wait bound uses the injected clock. |
| Topic branch | `topic/re2-observation-plane` (branch deleted after merge) |
| Plan refs | `PROJECTPLAN.md` §2.1, §2.2, §3 (Phase 2), §4 (RE2), §5.1, §5.6, §5.7, §6, §7.1; `ARCHITECTURE.md` §1.1 (`RD-5`, `RD-5A`), §4.1, §4.4, §5.2, §6 (Flow 3), §9.4; `DESIGN.md` §2.2 (step 4), §3.2, §3.4, §5.3, §6.5, §6.7, §7, §8, §11 (`Q1`, `Q2`); `PARITY.md` §Oracle pin, §Fidelity classes, §RFR register, §3, §4, §5, §Unverified register (`U-12`–`U-25`, `U-35`, `U-50A`–`U-50F`), §Blocking (`B-7`), §Capture and promotion; `CI-AND-RELEASE.md` §2.1, §2.2, §4.1, §4.4, §9, §11 (`O-13`); `source-inventory.md` 118–141, 153–271, 274–330; `ANTON-CU-DESIGN-AND-FLOW.md` §5.1, §6 |

## 1 Objective & outcome

**Outcome.** An agent can observe any app or window through the one local control plane: a bounded
accessibility tree (4,000 nodes, depth 63, 2,097,152 attribute bytes, 5 s monotonic deadline), a
rendered text page, a UUID snapshot id, a 60 s page lease, a pinned target, the six observation and
activation tools (`list_windows`, `get_window`, `get_app_state`, `get_window_state`, `launch_app`,
`activate_window`), and the three system-state subscription tools (`RT17A`) — with the frozen 21-name
catalog, schemas, aliases and tag-order dispatch landed first so no handler depends on a name that
moves afterwards.

**Owned units** (epic register `PROJECTPLAN.md` §2.1; module map `ARCHITECTURE.md` §4.1):

| Unit | Owns | Row-level paths (`PARITY.md` `target_impl`) |
|---|---|---|
| `cu-core::tools` (`registry`, `alias`, `control_panel`) | 21-tool catalog, per-tool schemas/defaults/bounds, alias map, generic key set, tag order, unknown-tool sentinel (`0x15`), pseudo-tool literals | `cu-core/src/tools/*.rs`, `cu-core/src/tools/registry.rs`, `cu-core/src/tools/alias.rs`, `cu-core/src/tools/control_panel.rs` |
| `cu-core::tools::system_state` | one system-state subscription per observation context + connection, idempotent reuse, newest-reason/revision notifications, shared-observer teardown | `cu-core/src/tools/system_state.rs` |
| `cu-macos::ax` | traversal budget, multi-attribute reads, 0.2 s messaging timeout, Chromium classification | `cu-macos/src/ax/{mod,attrs,read,chromium}.rs` |
| `cu-core::observation` (`observation/`) | snapshot store, pinning, page lease, paging, binding, renderer, capture bounds | `cu-core/src/observation/{bounds,truncation,render,page,binding,snapshot/{mod,store}}.rs`, `cu-core/src/tools/get_app_state.rs` |
| `cu-service::handlers` | the six observation/activation handlers at the engine edge (plus `list_apps` and the three system-state tools) | `cu-service/src/handlers/` (one module per tool) |

`DESIGN.md` §3.2 is amended in this PR to the implemented layout (`crates/cu-core/src/tools/`,
`crates/cu-core/src/observation/`, `crates/cu-macos/src/ax/`); where an earlier sketch and a
`PARITY.md` `target_impl` cell differed in file granularity, the row cell wins and both are
reconciled in the same PR (§12 OPEN (a)).

**Delivered at exit** (`PROJECTPLAN.md` §2.2): AX traversal/read/render; snapshot store and 60 s page
lease; the catalog with 21 schemas and aliases; six observation/activation tools and the three
system-state subscription tools (`RT17A`); `ax01`–`ax19`, `uds34`–`uds36` and `sch26`–`sch28` gate
tests.

**Non-goals — this epic must not deliver them.**

- Screenshots, masking, JPEG and attachments (`RE3`, `RT29`–`RT34`). `get_app_state` ships `tree_text`,
  paging state and the snapshot id only; `image_base64`/attachment keys arrive in `RE3` (`RT33`).
- Input delivery, binding enforcement *at the input edge*, and the ten input tools (`RE4`). `RT23`
  exposes the binding check and proves refusal-before-delivery with a spy; the input handlers call it
  in `RT36`–`RT47`.
- Approval policy, admission gate, `invoke` gate order, admin tier, MCP front-end (`RE5`). `Q14`
  (`get_window_state` approval exemption) is not decided here.
- Shell routes, onboarding, panel rendering (`RE6`). This epic owns no Swift change: the UI contract
  makes the shell an `admin`-only client with no observation binding, so a display check exists only if
  the §12 `OPEN` assigns one to `RT28` (§8).
- Recording (`RE8`), `debug_tap` beyond its schema row (`RT97`), release packaging (`RE9`).

**Addendum.** One letter-suffixed task was added: `RT17A` — system-state subscription tools
(`PROJECTPLAN.md` §4 `RT17A`; §5.7 counts `RE2` at 13). It extends the `RT17` catalog to 21 tools
(tags 0–20, unknown-tool sentinel `0x15`), reuses `RFR-5`, and adds no trace id, so the frozen range
stays contiguous and no existing id was renumbered. Its own rows are `uds34`–`uds36` and
`sch26`–`sch28`.

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

This epic consumes three of the ten frozen UI documents (`R-92`; subset fixed by `PROJECTPLAN.md`
§2.3). Each path below is canonical; these three and no others. `UI-DATA-MAP.md` §1
settles the binding: the shell is an `admin`-only UDS client, so it never sends `invoke`, never parses
an observation and never sees a snapshot. That excludes the two bindings this epic would otherwise
imply — a `tree_text` display and a stale-page error surface — and this epic adds neither.

| Document | What it governs | Used for here |
|---|---|---|
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores, what it must never write, and how a typed service error becomes copy | §1 is the governing text: no route calls an observation op, and neither `tree_text` nor the stale-page failure is shell state or copy |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints and announcements | nothing in this epic binds here; there is no shell surface for `tree_text` or the stale-page error, and the display-check question is the §12 `OPEN` |
| `docs/ui/UI-GEOMETRY.md` | measured panel/HUD/preview/card geometry, per-route height, scroll policy and clamping; backed by `docs/ui/ui-measurements.json` | nothing in this epic binds here for the same reason; the display-check question is the §12 `OPEN` |

These references are maintained by `RE11` and verified by review; there is no automated docs gate
(removed 2026-12-21). The subset is fixed by `PROJECTPLAN.md` §2.3 and is not re-derived here.

**Entry — all must be true before `RT17` starts.** Each item is checkable; a missing item is reported
as `BLOCKING:` (§12), never worked around.

1. **Phase 1 Exit passed** (`PROJECTPLAN.md` §3, Phase 1): `-P integration: ws01::ws01_hello_invoke_list_apps`
   is green on the golden host and `Gate success` is the only required check.
   Check: `git log --oneline origin/main --grep='RE1'` shows the merged epic PR; the gate run is green.
2. **The depth and payload fixtures are committed** (`PROJECTPLAN.md` §3, Phase 2 Entry; `RT01`, `RT02`):
   `fixtures/kimicu-0.7.10/ax/depth-bound.json`, `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json`,
   each listed in `fixtures/kimicu-0.7.10/manifest.json` with its SHA-256.
   Check: `fixtures/kimicu-0.7.10/manifest.json` names both paths; `scripts/fixtures-verify.sh` exits 0.
3. **The probes' records exist** (`PROJECTPLAN.md` §3, Phase 0 Exit): `docs/spikes/10-ax-depth.md`
   names the command, the observed boundary, the evidence path and the `RD-5` decision; the `RT02`
   record names every disputed offset and the resolved layout.
4. **Accessibility is granted on the golden host** (`docs/spikes/04-ax-observation.md` §ENTRY (RE2)):
   the adopted golden host (macOS 27.3 arm64; accepted deviations per `docs/spikes/15-golden-host.md`
   are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling and
   synthetic-app provisioning were not accepted and remain host-preparation/RT06 items), a signed test
   harness with a stable bundle id (for example `ca.buckaway.anton-cu.harness`), and the user grant
   made under Privacy & Security → System & App Protection Override — on macOS 27.3 the supported
   product grant path is per-app **Choose App** scoping for the signed Anton-CU app, while **Bypass
   System Protections** is a recorded dev/test-host fact only and never a product path (`RD-22`);
   `AXIsProcessTrusted()` returns `true` for the signed identity. There is
   no `tccutil` grant path, editing `TCC.db` is banned, and `sudo` is never used
   (`docs/runbooks/permissions-and-tcc.md` §1, §1a). Achieved for RE2: the signed harness was granted
   under the dev-host override, `AXIsProcessTrusted() == true`; the golden-host ENTRY/bootstrap
   record (signing identity,
   signed harness, `AXIsProcessTrusted() == true`) is recorded in
   `docs/spikes/17-observation-plane.md`, and real-AX conformance remains ENTRY for the
   `tcc-integration` lane and is not a GitHub CI job (no secrets). **Superseded (RT163, 2026-12-28):**
   the `tcc-integration` lane is now a GitHub CI job in `.github/workflows/ci.yml` (PR #39, squash
   `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27;
   labels `self-hosted, macOS, ARM64, anton-tcc-arm64`); first green `main` run CI `52227710399`
   (head `edfed53`); `O-13` and `OPEN-7` are closed.
5. **The toolchain pins are available** (`CI-AND-RELEASE.md` §2.2): Rust `1.100.0`, edition 2024,
   MSRV from `[workspace.package] rust-version`, and a dated coverage nightly ≥ `nightly-2026-12-01`
   with `llvm-tools-preview`.
6. **The platform seam exists** (`RT09`): the six core traits plus clock and path traits are in
   `cu-core` with no macOS type in any signature, and the `test-platform` fake implements them.
7. **The gate exists** (`RT10`): `.github/workflows/ci.yml` with the `Gate success` aggregator, the
   ordered gate of `CI-AND-RELEASE.md` §4.1, and the local gate of §9.

**Scope guards — this epic must not touch:**

- `.github/workflows/`, `deny.toml`, `clippy.toml`, the coverage floor or the exclusion regex
  (`CI-AND-RELEASE.md` §4.4: an RD is required).
- The wire protocol: `ANTON-CU-UDS-1`, framing, `hello`/`invoke`/`cancel`/`finish_cell` envelopes and
  the capability map (`ARCHITECTURE.md` §5.1). `RT17` adds catalog metadata and handler registration
  behind the frozen 21-name list; it does not add a 22nd method. `RT17A` adds the three subscription
  handlers inside that same list, never a new envelope.
- `cu-core::pending`, `cu-core::admission`, `cu-core::menuowners` (`RE5`) and the approval policy.
- `cu-macos::capture` (`RE3`), `cu-macos::input` / `skylight` (`RE4`), `cu-service::recording` (`RE8`),
  `cu-service::mcp` (`RE5`), the `update` verb (`RE9`).
- `apps/AntonCU` route stack, onboarding and HUD (`RE6`) — except a display check the §12 `OPEN`
  assigns to `RT28`.
- Any state on disk: snapshots, anchors, leases and burst contexts are memory only
  (`ARCHITECTURE.md` §5.2).

## 3 Task breakdown

Task contract (`PROJECTPLAN.md` §4): atomic, one writer, at most five acceptance criteria, one trace
pointer to an `RFR-n` owned by `PARITY.md`. `[KIND]` is from the plan's legend. Every acceptance list
below is a means of proof; every named test is the exact `target_tests` selector of its parity row.

### RT17 — Tool catalog, schemas, aliases and pseudo-tools [PORT]

- **Build.** `cu-core::tools::registry`: the frozen 21-name catalog, per-tool schemas with defaults,
  enums and numeric bounds, `TAG_ORDER` (tags 0–20, `PROJECTPLAN.md` §4 anchor 158–217), the
  unknown-tool sentinel `0x15`, tag-order dispatch; `cu-core::tools::alias`: the 13 canonical rows and
  the generic key set; `cu-core::tools::control_panel` and `cu-service` handlers for
  `control_panel.open` (exact 18-byte literal) and `control_panel.open_bu` (exact 21-byte literal),
  compared before JSON parsing, one reply each, outside the 21-tool method list.
- **Dev-steps.** Red: `cargo nextest run -P unit schema::sch01_list_apps`,
  `-P unit schema::sch24_tag_vs_catalog_order`, `-P unit schema::sch25_unknown_tool_sentinel`,
  `-P functional schema::sch19_control_panel_open`, `-P functional schema::sch20_control_panel_open_bu`
  fail for the right reason; author the three subscription schema rows
  (`-P unit schema::sch26_subscribe_system_state_schema`,
  `-P unit schema::sch27_get_system_state_schema`,
  `-P unit schema::sch28_unsubscribe_system_state_schema`) red — `RT17A` flips them. Green: implement
  until those and `-P unit schema::sch21_alias_map` pass. Refactor: one schema type per tool, no
  duplicated bounds; catalog order kept as display metadata only. Validate: the task's gate from §7.1.
- **Acceptance.**
  1. `sch01`–`sch28` pass except the fixture-open rows `sch02` (`U-12`), `sch22` (`U-13`), `sch23`
     (`U-14`) and `sch26`–`sch28` (`U-50D`–`U-50F`, flipped by `RT17A`), which stay `unverified` with
     their named fixtures and are not flipped here.
  2. `schema::sch21_alias_map` and `schema::sch24_tag_vs_catalog_order` are green; aliases are accepted
     on input and never emitted on output.
  3. `control_panel.open` and `control_panel.open_bu` preserve their exact literals and the one-reply
     contract (`PARITY.md` matrix 3 rows `sch19`/`sch20`; `F-6`).
  4. Catalog order is metadata only; dispatch uses tag order; an unknown name returns the exact
     `unknown tool: <name>` failure.
  5. Schema defaults, enums and bounds match `artifacts/tool-schemas.json` at the row's fidelity class
     (`PARITY.md` §Fidelity classes: `semantic+trivia`); description bytes are never copied from the
     artifact (`F-5`).
- **RFR-trace.** `RFR-5` (`PARITY.md` §RFR register). Requirements covered: `R-20`, `R-21`, `R-22`,
  `R-29`, `R-113` (`PROJECTPLAN.md` §5.7).
- **Agent.** `tdd-rust-writer`.

### RT18 — Traversal budget and capture bounds [PORT]

- **Build.** `cu-core::observation::bounds` + `cu-macos::ax::TraversalBudget`: 4,000 nodes (3999/4000 guard), depth
  63 (`RD-5`), 2,097,152 UTF-8 bytes of accepted attribute text latched once, a 5 s monotonic deadline
  read once before the first node, per-node cancellation polled in the order cancel → mode → deadline,
  and the exact truncation reasons `time_cap`, `request_cancelled`, `menu_layout_probe_budget`,
  `byte_cap` plus the walker tags.
- **Dev-steps.** Red: `cargo nextest run -P integration ax::ax01_capture_budgets` and
  `-P unit ax::ax03_truncation_reasons` fail. Green: implement against the `test-platform` fake with an
  injected clock. Refactor: bounds live in one constant set, not in a handler (`DESIGN.md` §4.1).
  Validate: `-P unit ax::ax03_truncation_reasons`, then the §7.1 gate.
- **Acceptance.**
  1. `ax01_capture_budgets` and `ax03_truncation_reasons` are red first and green.
  2. A 4,000-node synthetic tree truncates exactly once and renders `truncated: true [reasons]` with the
     reasons in the recovered order.
  3. Cancellation wins over the deadline on the same node.
  4. The clock is the injected monotonic trait (`cu-core::clock`), not wall time and not a sleep.
- **RFR-trace.** `RFR-7`. Requirements covered: `R-30`, `R-110`, `R-112`.
- **Agent.** `tdd-rust-writer`.

### RT19 — AX reader and attribute semantics [PORT]

- **Build.** `cu-macos::ax::attrs` + `read`: one `AXUIElementCopyMultipleAttributeValues(options:0)` per
  node, never single-attribute reads; the eight string attributes; `AXEnabled`/`AXFocused` as
  CFBoolean only; position/size/frame only for `AXValue` types 1/2/3, with frame filling position/size
  only if still nil; tri-state `focused`; action names always fetched (`[]` on error); `AXFullScreen`
  only for `AXWindow`; `AXUIElementSetMessagingTimeout(element, 0.2f)` before every read in the system
  reader, and the single-name failure asymmetry (`AXValue` type 5 vs a dropped multi-value).
- **Dev-steps.** Red: `-P functional ax::ax04_attribute_semantics` and
  `-P functional ax::ax05_system_reader_timeout` fail. Green: implement behind the Observation trait so
  the functional tests run on the fake provider. Refactor: attribute names in one table. Validate:
  §7.1 gate.
- **Acceptance.**
  1. `ax04_attribute_semantics` and `ax05_system_reader_timeout` are red first and green.
  2. A single-name read failure yields the type-5 asymmetry; a multi-name failure drops the value.
  3. `ax06_live_provider_timeout` stays `unverified` until `fixtures/kimicu-0.7.10/ax/liveax-timeout.json`
     (`U-21`) exists; it is not asserted from assumption.
- **RFR-trace.** `RFR-7`. Requirement covered: `R-31`.
- **Agent.** `tdd-rust-writer`.

### RT20 — Observation renderer [PORT]

- **Build.** `cu-core::observation::render`: header `"# " + (trim(bundleID) or "App") + " App State"` plus
  the identity lines emitted only when non-empty; `active_surface`/`active_surface_title`/
  `parent_window_id`/`is_modal`/`element_count`; `is_electron` always and `has_cef` only when true;
  `- truncated: false` or `- truncated: true [a, b, c]`; `captured_bounds`/`window_bounds` as truncated
  ints plus `" (screen points)"`; the 40/161/112-byte screenshot legends; the `windows.count >= 2`
  block with `[primary|main|other] window_id=<u32> "<title>" @x,y w×h` and `(untitled)`; the node page
  `("  " × depth) + "- " + escaped description` fenced with ` ```text `, newline-class bytes escaped as
  the two bytes `\` `n`, empty on `offset >= count` or `limit == 0`.
- **Dev-steps.** Red: `-P unit ax::ax07_render_header`, `-P unit ax::ax08_render_flags_bounds_windows`,
  `-P unit ax::ax09_render_node_page` fail. Green: implement as a pure formatter over a captured
  snapshot (no AX, no timers). Refactor: one line emitter. Validate: §7.1 gate.
- **Acceptance.**
  1. `ax07_render_header`, `ax08_render_flags_bounds_windows` and `ax09_render_node_page` are red first
     and green.
  2. Output byte-compares to the fixture at `bytes` fidelity (`PARITY.md` §Fidelity classes).
  3. Negative `offset` and `limit` return typed `RenderError::NegativeOffset` and
     `RenderError::NegativeLimit` instead of the source Swift trap (D-23/RD-23), covered by a test.
- **RFR-trace.** `RFR-7`. Requirement covered: `R-32`.
- **Agent.** `tdd-rust-writer`.

### RT21 — Snapshot store and pinning [PORT]

- **Build.** `cu-core::observation::snapshot`: one entry per pid with **no entry TTL**;
  `publish` mints a UUID snapshot id, sets `capturedAt`, clears the page lease and the
  needs-observation flag; `invalidate` removes the entry and clears a matching action target;
  resolution prefers the pinned `ActionTarget.snapshot` iff `target.pid == pid && target.observedID ==
  entry.id`, else the latest entry snapshot, else nil.
- **Dev-steps.** Red: `-P functional ax::ax11_snapshot_store_pinning` and
  `-P functional ax::ax13_publish_invalidate` fail. Green: implement. Refactor: the snapshot id is a
  UUID string, minted once. Validate: §7.1 gate.
- **Acceptance.**
  1. `ax11_snapshot_store_pinning` and `ax13_publish_invalidate` are red first and green.
  2. No entry TTL and no eviction path exists other than `invalidate`; the 60 s TTL belongs to the page
     lease only (`ax14`).
  3. Invalidate clears a matching action target; snapshots never touch disk.
  4. `ax12_snapshot_payload_layout` stays `unverified` until
     `fixtures/kimicu-0.7.10/ax/snapshot-payload-layout.json` (`U-22`) is committed by `RT28`; the
     `nodes` offset and the `AxSnapshot`/`Entry` layout are never guessed from a note.
- **RFR-trace.** `RFR-7`. Requirement covered: `R-33`.
- **Agent.** `tdd-rust-writer`.

### RT22 — Page lease and paging [PORT]

- **Build.** `cu-core::observation::page`: the 60 s lease (`0.0 <= now - startedAt < 60.0`), the eight-step
  `readPage` validation order (lease id non-empty → pid → `args.snapshot_id` → entry exists and
  `entry.id == lease.id` → app selector → TTL → window binding → `ax_filter` → offset bound), the six
  byte-exact failures, and `offset` 0..4000 / `limit` 1..1000 default 120 with `offset > 0` requiring a
  snapshot id and paging requiring `mode=ax` plus an explicit app or pid.
- **Dev-steps.** Red: `-P functional ax::ax14_page_lease_order` and `-P unit ax::ax17_binding_and_page_args`
  fail; author `-P functional ax::ax15_page_failure_strings` and `-P functional ax::ax16_page_limit_validation`
  red. Green: implement the order so the first failing step determines the error. Refactor: one
  validation function, no duplicated bounds. Validate: §7.1 gate.
- **Acceptance.**
  1. `ax14_page_lease_order` and `ax17_binding_and_page_args` are red first and green.
  2. `ax15_page_failure_strings` returns all six failures in the pinned order, including
     `AX pages expired after 60 seconds; start a new AX page`; the row flips only when
     `fixtures/kimicu-0.7.10/ax/page-failure-strings.json` (`U-23`) is committed — the four unquoted
     strings are never typed from memory.
  3. `ax16_page_limit_validation` stays `unverified` until `fixtures/kimicu-0.7.10/ax/readpage-limit.json`
     (`U-24`) pins clamp vs reject, the `limit=0` behaviour and the typed
     `RenderError::NegativeOffset`/`NegativeLimit` divergence (D-23/RD-23) instead of the source trap.
  4. Expiry zeroes the lease and requires a new page; `offset > 0` without a snapshot id is refused.
- **RFR-trace.** `RFR-7`. Requirements covered: `R-34`, `R-36`.
- **Agent.** `tdd-rust-writer`.

### RT23 — Binding refusal before input [PORT]

- **Build.** `cu-core::observation::binding`: validate `snapshot_id` + `index` + `screenshot_id`
  (+ optional `window_id`), the 120-byte stale/foreign error, the pid/window/app selector checks and
  the 60 s age gate, exposed to input handlers through a `cu-core` API that returns a typed refusal
  before any delivery call.
- **Dev-steps.** Red: the refusal test fails — it drives the `test-platform` spy and asserts the
  delivery trait method is never called. Green: implement the check behind the same API the input
  handlers will call in `RE4`. Refactor: one error constructor for the 120-byte string. Validate:
  `-P unit ax::ax17_binding_and_page_args` (binding half) plus §7.1.
- **Acceptance.**
  1. A foreign snapshot id and an expired lease are both refused before any delivery call (spy proves
     zero calls); a valid binding resolves the pinned element.
  2. The error text is the byte-exact 120-byte
     `snapshot_id is stale or belongs to another observation context — call get_app_state with AX text
     before using an index`.
  3. The check is reached with the same arguments in the test and in `RE4`'s handlers — no second
     binding implementation.
- **RFR-trace.** `RFR-7`. Requirement covered: `R-35`.
- **Agent.** `tdd-rust-writer`.

### RT24 — Window inspection tools [PORT]

- **Build.** `cu-service::handlers` for `list_windows` (`pid` → `app` → all scope precedence, drop
  sub-1×1, keep layer 0, stable sort by area desc then trimmed name, an explicit pid supplements
  `AXStandardWindow` windows with a 0.2 s timeout) and `get_window` (`window_id` required; match
  requires equal id and both extents > 1.0; miss → `error_code:"stale_window"` with
  `window_id <id> is no longer available for this app — call list_windows again`; `window_id == 0` and
  decode failure share the one 40-byte error; no implicit launch).
- **Dev-steps.** Red: `-P unit schema::sch03_get_window` and `-P functional res::res04_get_window_stale`
  fail. Green: implement; `-P unit schema::sch02_list_windows` is authored but not flipped. Refactor:
  window identity is pid plus window id in one type. Validate: §7.1 gate.
- **Acceptance.**
  1. `sch03_get_window` and `res04_get_window_stale` are red first and green; `sch02_list_windows`
     stays `unverified` until `fixtures/kimicu-0.7.10/tools/list-windows-extra-args.json` (`U-12`)
     says whether extra observation args are ignored or rejected.
  2. The `ax19_capture_cap_and_extras` window sub-case is green.
  3. `window_id == 0` and a decode failure share the pinned error; `get_window` never launches an app.
  4. Filters and sort are exact: sub-1×1 dropped, non-layer-0 dropped, area descending then name.
- **RFR-trace.** `RFR-5`. Requirements covered: `R-23`, `R-27`.
- **Agent.** `tdd-rust-writer`.

### RT25 — App lifecycle tools [PORT]

- **Build.** `cu-service::handlers` for `launch_app` (`resolvePid(allowLaunch:true)` →
  `NSWorkspace.openApplicationAtURL` with `activates=false`, ≤2 s wait, success
  `{"ok":true,"message":"launched <app>","used_backend":"launch_services","foreground_changed":false}`)
  and `activate_window` (window-id mode requires a pid match, else pid mode with launch; AX gate;
  capture front pid, activate without raising, re-read front pid → `foreground_changed`; bind the
  window in the pid-keyed dictionaries for the next action).
- **Dev-steps.** Red: `-P unit schema::sch04_launch_app`, `-P unit schema::sch07_activate_window` fail;
  author `-P integration in::in19_activate_effect_literal` red. Green: implement. Refactor: one
  launch/wait helper. Validate: §7.1 gate.
- **Acceptance.**
  1. `sch04_launch_app` and `sch07_activate_window` are red first and green; `launch_app` never raises
     and never activates.
  2. `in19_activate_effect_literal` is fixture-gated: the effect bytes flip only when
     `fixtures/kimicu-0.7.10/input/activate-window-effect.json` (`U-35`) pins them, so a decompiler
     artefact is never encoded; the plan assigns that fixture to the Phase-4 tasks `RT37`–`RT47`.
  3. Window binding survives for the next action; `foreground_changed` reflects the re-read front pid.
- **RFR-trace.** `RFR-9` (`PROJECTPLAN.md` §4, `RT25`). Requirement covered: `R-24`.
- **Agent.** `tdd-rust-writer`.

### RT26 — `get_app_state` [PORT]

- **Build.** `cu-core`/`cu-service` `get_app_state`: the gate order decode → AX page validation → target
  error → `resolvePid` → permission probe (skipped only for `mode=image`) → window list/lookup →
  detect+prime → monitor → snapshot → 10 s capture cap → ≤3 extra windows → readback → diagnostics;
  `mode` ∈ {full, image, ax} default ax; `view` ∈ {compact, interactive} default compact; snapshot
  publish; rendered text; pagination state; the ~40-field `GetAppStateResult`; failure = defaults + one
  `error` string and no invented `error_code`; a permission failure returns the
  `{permission, entrypoint, retry_after}` recovery record.
- **Dev-steps.** Red: `-P unit schema::sch05_get_app_state`, `-P functional res::res05_get_app_state_shape`,
  `-P integration ax::ax19_capture_cap_and_extras` fail. Green: implement the gate in the recovered
  order. Refactor: no field beyond those a fixture proves; the order is one function. Validate: §7.1.
- **Acceptance.**
  1. `sch05_get_app_state`, `ax19_capture_cap_and_extras` and `res05_get_app_state_shape` are red first
     and green, except the sub-shape rows `U-16`, which stay `unverified` until
     `fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json` exists (re-authored in `RT99`).
  2. `mode=image` skips AX; publish is fixture-gated by
     `fixtures/kimicu-0.7.10/ax/image-mode-publish.json` (`U-25`) and is not asserted from assumption.
  3. The 10 s cap and the ≤3 extra-window rule are exact and observable through the first failure.
  4. A permission failure returns the recovery record, never a bare `ok:false`.
- **RFR-trace.** `RFR-7`. Requirements covered: `R-25`, `R-26`, `R-27`, `R-38`.
- **Agent.** `tdd-rust-writer`.

### RT27 — `get_window_state` and Chromium classification [PORT]

- **Build.** `get_window_state` as a pure adapter encoding `WindowStateArgs` → `GetAppStateArgs` →
  `get_app_state`, returning the same `GetAppStateResult`; the bug-compatible guard rejects iff
  `include_screenshot == Some(false) && include_text != Some(true)`; the three local error strings
  (80 B invalid arguments, 71 B must request text/screenshot, 29 B could not encode); app
  classification before snapshotting (`is_electron`, `has_cef`, `has_chromium_input_surface`) and
  conditional `primeChromiumAX` on the same capture path, before the snapshot.
- **Dev-steps.** Red: `-P unit schema::sch06_get_window_state` and `-P functional ax::ax10_chromium_flags`
  fail. Green: implement. Refactor: the guard is a named predicate with a test per truth-table row.
  Validate: §7.1 gate.
- **Acceptance.**
  1. `sch06_get_window_state` and `ax10_chromium_flags` are red first and green.
  2. The guard rejects exactly `include_screenshot == Some(false) && include_text != Some(true)` and
     nothing else; all three local error strings are byte-exact.
  3. Priming runs only on the snapshot path and never for `mode=image`; flags are emitted from one
     classification call.
- **RFR-trace.** `RFR-7`. Requirements covered: `R-25`, `R-37`.
- **Agent.** `tdd-rust-writer`.

### RT17A — System-state subscription tools [PORT]

- **Build.** `cu-core::tools::system_state`: `subscribe_system_state` (`{app?: string, pid?: integer}`;
  omitting both observes frontmost changes, supplying one adds focus, window, menu/panel and
  process-liveness evidence) with one subscription per observation context + connection, idempotent
  reuse of the existing `subscription_id` on a repeat call, and a reply carrying the `subscription_id`
  plus the latest state; notifications retain only the newest reason and revision — never screen
  contents and never text values. `get_system_state` (`subscription_id` required) returns only the
  latest snapshot for a subscription owned by this observation context and connection — no event
  history and no text. `unsubscribe_system_state` (`subscription_id` required) stops the subscription;
  the shared observer stops after its last subscriber leaves.
- **Dev-steps.** Red: `cargo nextest run -P functional uds::uds34_subscribe_system_state`,
  `-P functional uds::uds35_get_system_state`, `-P functional uds::uds36_unsubscribe_system_state` and
  the three schema rows `sch26`–`sch28` fail for the right reason. Green: implement the registry and the
  shared observer behind the observation context. Refactor: one subscription registry keyed by
  observation context + connection, and one notification serializer. Validate: §7.1 gate.
- **Acceptance.**
  1. `uds34`–`uds36` and `sch26`–`sch28` are red first and green; each row flips only when its fixture
     lands — `fixtures/kimicu-0.7.10/tools/subscribe-system-state.json`,
     `…/get-system-state.json`, `…/unsubscribe-system-state.json` and the three `…-schema.json`
     siblings (`U-50A`–`U-50F`).
  2. A second `subscribe_system_state` on the same observation context + connection returns the same
     `subscription_id` and starts no second observer; a foreign `subscription_id` on
     `get_system_state` or `unsubscribe_system_state` is refused typed.
  3. Notifications carry the newest reason and revision only; no screen contents and no text values are
     emitted on any path.
  4. `get_system_state` returns the latest snapshot only (no history, no text);
     `unsubscribe_system_state` stops the subscription, and the shared observer stops after its last
     subscriber.
- **RFR-trace.** `RFR-5`. Requirements covered: `R-20`, `R-21` (inherited from `RT17`: the three tools
  extend the same frozen surface, alias map and tag-order dispatch).
- **Agent.** `tdd-rust-writer`.

### RT28 — Observation conformance suite [TEST]

- **Build.** Every `ax01`–`ax19` test and fixture: the six `U-20`–`U-25` fixtures from the `RT01`/`RT02`
  evidence (depth-bound, snapshot payload layout) plus read-only capture for the rest; the 4,000-node
  scaling case; lease expiry; stale binding; the six page-failure strings; the `RFR-7` gap rows closed
  or the phase blocked.
- **Dev-steps.** Red: list every row test and prove each fails before its implementation lands. Green:
  land the fixtures, then the tests, then flip each row in the same PR as its test
  (`PARITY.md` §Capture and promotion, step 5). Refactor: one fixture loader, no per-test paths.
  Validate: §7.1 and §7.2.
- **Acceptance.**
  1. All `ax01`–`ax19` rows are green in the default gate with no filter and no `#[ignore]`.
  2. `U-20`–`U-25` are closed by committed fixtures (`ax/depth-bound.json`,
     `ax/snapshot-payload-layout.json`, `ax/liveax-timeout.json`, `ax/page-failure-strings.json`,
     `ax/readpage-limit.json`, `ax/image-mode-publish.json`) or the phase is blocked; no row is left
     open.
  3. The 4,000-node case is a scaling fixture inside the integration tier and truncates at the
     documented boundary.
  4. `docs/spikes/` carries the Phase-2 conformance record: every `ax01`–`ax19` row with its fixture
     path and gate selector, and the six `U-20`–`U-25` closures. No shell binding for `tree_text` or
     the stale-page error is added — the UI contract has none (`docs/ui/UI-DATA-MAP.md` §1) and any
     Swift display check is the §12 `OPEN`.
- **RFR-trace.** `RFR-7`.
- **Agent.** `tdd-rust-writer`; any `.sh` capture or verify script → `shell-code-writer`; a `.swift`
  display check → `tdd-swift-writer`, only if the §12 `OPEN` assigns it (§8).

### Epic RFR-trace

| RFR | Statement (owner: `PARITY.md` §RFR register) | Tasks |
|---|---|---|
| `RFR-5` | All 21 public tools and the 2 pseudo-tools accept the pinned schemas, aliases, defaults and validation failures; dispatch uses tag order. | `RT17`, `RT17A`, `RT24` |
| `RFR-7` | Accessibility capture bounds, rendering, snapshot store, pinning, page lease and AX page errors reproduce the pinned behaviour. | `RT18`, `RT19`, `RT20`, `RT21`, `RT22`, `RT23`, `RT26`, `RT27`, `RT28` |
| `RFR-9` | Input substrate, routing, verification, editor safety, context-menu recovery and every input tool's semantics reproduce the pinned behaviour. | `RT25` |

Every task maps to exactly one `RFR-n` and exactly one parent epic (`RE2`); every `RFR-n` above is
defined once in `PARITY.md`. No task in this epic invents a trace id. The rows the epic's tests own —
`PARITY.md` matrices 3, 4 and 5 and row `in19` of matrix 7 — are cited by their exact selector in each
task's acceptance.

## 4 TDD protocol

### 4.1 Order per task

1. **Red** — write the named failing test first, run it, and keep the failure message: e.g.
   `cargo nextest run -P functional ax::ax04_attribute_semantics` must fail for the tested behaviour,
   not for a compile error. `RS-14` (`CODINGSTANDARDS-RUST.md`): tests for a file exist before its code.
2. **Green** — implement the complete behaviour (not a stub) until the named test and its sibling rows
   pass.
3. **Refactor** — remove duplication, keep constants in one place (`cu-core::observation::bounds` for capture
   bounds), re-run the same tests.
4. **Validate** — run the shared gate in §7.1. Coverage and the full suite run at test-complete, not
   per edit (`docs/runbooks/local-development.md` §3).
5. **Flip** — change a parity row to `match` only in the PR that lands its fixture and its green gate
   test (`PARITY.md` §Capture and promotion, step 5). A row flipped ahead of a green test is a false
   green.

### 4.2 Fixtures and the pinned oracle

- The oracle is the pinned source: KimiCU 0.7.10 binary SHA-256
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398` (probe date 2026-12-13), the repo
  pin `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` verified with
  `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` (must exit 0), and the
  four committed artifacts with the hashes in `PARITY.md` §Oracle pin. Never `main`, never "latest",
  never a re-signed build.
- `docs/re/**` is **local-only and optional**: gitignored and absent from a clean clone, so it is never
  a prerequisite and its absence is never `BLOCKING:`. When present, read its notes and pseudo-C as
  supplementary evidence; when absent, use `artifacts/**`, `fixtures/kimicu-0.7.10/**` and
  `docs/source-inventory.md`.
- Fixtures live under `fixtures/kimicu-0.7.10/ax/` (this epic's area) and are listed in
  `fixtures/kimicu-0.7.10/manifest.json` with path, SHA-256, `kind` (`runtime`/`static`/`mockup`), the
  exact capture command, the source-side assertion and the pin.
- Capture kinds used here: **static** for depth, payload layout and the recovered strings (read-only
  re-disassembly of the pinned binary); **runtime** for anything the running service can answer.
  In-process seams the shipped binary does not expose stay `unverified` with their named fixture
  (`PARITY.md` §Oracle pin, "Evidence limit").
- `scripts/fixtures-verify.sh` re-hashes every fixture and checks the pin offline. A missing or extra file
  fails.
- No hand-copied fixture, no self-asserting round-trip test, no patched source, no bumped dependency to
  make a capture work (`PARITY.md` §Capture and promotion, "Traps").

### 4.3 Required negative and error matrix

Every task lands its success case **and** at least one refusal case (`PROJECTPLAN.md` §5.1). The rows
this epic must prove:

| Case | Expected | Row |
|---|---|---|
| 4,000 nodes reached | truncation once, `truncated: true [depth_cap]` or the fixture's reason set | `ax01`, `ax02` |
| 5 s deadline exceeded | `time_cap`; cancellation on the same node wins | `ax01`, `ax03` |
| 2 MiB attribute text exceeded | `byte_cap` latched once | `ax01`, `ax03` |
| Depth 63 boundary | 64th level absent; `node_count` matches the fixture | `ax02` (`U-20`, `B-7`) |
| Single-name AX read failure | `AXValue` type 5; multi-name failure drops the value | `ax04`, `ax05` |
| Lease at exactly 60.0 s | expired: lease zeroed, stale-page string returned | `ax14`, `ax15` |
| Foreign snapshot id | 120-byte binding error, refused before delivery | `ax17`; `RT23` spy |
| `offset > 0` with no `snapshot_id` | refused by the page argument check | `ax17` |
| `limit` outside 1..1000 / `limit = 0` | the behaviour the `U-24` fixture pins — never guessed | `ax16` |
| `get_window` miss | `stale_window` + the pinned sentence | `res04` |
| `window_id == 0` and decode failure | the same 40-byte error | `res04` |
| `include_screenshot == false` and `include_text != true` | rejected; every other combination accepted | `sch06` |
| Unknown tool name | `unknown tool: <name>` | `sch25` |
| Alias-only input | accepted on input, never emitted on output | `sch21` |
| Duplicate `subscribe_system_state` on one context + connection | same `subscription_id`, no second observer | `uds34` |
| Subscription notification payload | newest reason and revision only; never screen contents or text | `uds34` |
| Foreign `subscription_id` on get/unsubscribe | refused typed; another context's observer is not torn down | `uds35`, `uds36` |
| Missing permission in `get_app_state` | recovery record `{permission, entrypoint, retry_after}` | `sch05`, `ax19` |
| Extra windows beyond 3 / 10 s cap | partial result with the warning; never more than 3 attachments | `ax19` |
| `mode=image` | no AX capture; publish behaviour per `U-25` | `ax18` |
| Launcher never raises | typed failure instead of a thrown error | `sch04` |

### 4.4 Coverage

- The single floor is **90% line and 90% branch**, each measured alone, with **non-zero raw counts**,
  on the dated nightly lane (`RS-13`; `CI-AND-RELEASE.md` §4.1 step 5). It is never lowered, never
  skipped, and never satisfied by a filtered suite.
- The only permitted exclusion is `src/main.rs` (the binary shim). This epic adds no exclusion.
- Coverage is measured over the workspace with
  `cargo llvm-cov --branch --locked --workspace --all-targets --ignore-filename-regex '(^|/)src/main\.rs$'
  --fail-under-lines 90` plus the jq count assert in §7.1.
- The Swift shell is exempt from the Rust floor but its change in `RT28` still passes
  `swift test --package-path apps/AntonCU`; the ~3,000-line budget is a design goal tracked in review, not a gate.

## 5 CI updates

**This epic adds no workflow and no job.** It adds tests and fixtures to the existing pipeline
(`CI-AND-RELEASE.md` §3.1); the required context stays exactly `Gate success`.

| Change | Where | What it proves |
|---|---|---|
| Unit and functional observation tests (`ax01`–`ax19`, `schema` rows incl. `sch26`–`sch28`, `uds34`–`uds36`, `res04`, `res05`) | `test` job, `macos-15`, default `cargo nextest run` | bounds, depth boundary, renderer bytes, store, lease, alias/catalog, envelopes, subscriptions — TCC-independent, run against the `cu-core` seam, `test-platform` fake, injected clock and committed fixtures |
| Real-AX golden-host conformance (`ax01`, `ax12`, `ax19` real-AX checks) and the 4,000-node scaling case on real AX | ENTRY: run on the granted golden host (adopted macOS 27.3 arm64; signed harness under System & App Protection Override; `AXIsProcessTrusted() == true`); the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the `tcc-integration` lane and is **not** a GitHub CI job. `tcc-integration` remains a planned lane, not in `ci.yml` (`CI-AND-RELEASE.md` §2.1, `O-13`; filter fixed at RE4). **Superseded (RT163, 2026-12-28):** the lane now exists in `ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since 2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13` closed | real AX traversal, real capture cap, real payload layout |
| Fixture integrity | `scripts/fixtures-verify.sh`, run locally and in the epic-exit assertions (§7.2); not called by CI | every fixture hashes to the manifest and the pin |
| No-skip invariant | the existing gate; asserted again in §7.2 | no `#[ignore]`, no default-profile filter (`CI-AND-RELEASE.md` §1 invariant 6) |

Rules that bind:

- No trigger-level `paths:`/`paths-ignore:` may be added (`CI-AND-RELEASE.md` §1 invariant 3).
- No step-level `if:` on a gate step; a skipped heavy job is red (§4.3).
- A TCC-dependent test is never `#[ignore]`d and never silently excluded; the exact `tcc-integration`
  filter is fixed at `RE4` with the suite (`O-13`), and that lane is not in `ci.yml` today.
  **Superseded (RT163, 2026-12-28):** the lane now exists in `.github/workflows/ci.yml` (PR #39,
  squash `edfed53`) on the self-hosted runner `markmacmini-2` (registered and online since
  2026-12-27); first green `main` run CI `52227710399` (head `edfed53`); `O-13` closed. The RE2
  default-gate tests are TCC-independent (seam/fake/fixtures); the golden-host ENTRY/bootstrap record
  (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in
  `docs/spikes/17-observation-plane.md`, and real-AX conformance remains ENTRY for the
  `tcc-integration` lane and is not a GitHub CI job.
- `tcc-integration` is not a required context and is not a `needs:` of `gate`; it is release-blocking
  and needs no workflow edit from this epic.

## 6 Coding standards

**Read before writing** (read-patterns): `CODINGSTANDARDS-COPYRIGHT.md`, `CODINGSTANDARDS-SIMPLELANG.md`,
`CODINGSTANDARDS-SIMPLECODE.md`, and `CODINGSTANDARDS-RUST.md` (rules `RS-1`–`RS-24`; `RS-13` is the
line + branch gate, `RS-14` tests-first, `RS-15` test placement, `RS-16` no skips, `RS-9` test naming).

| Rule | This epic's obligation |
|---|---|
| Formatting / lints | `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked` |
| Unsafe | `cu-core` and `cu-service`: `#![forbid(unsafe_code)]`. `cu-macos`: `unsafe` only in the AX FFI boundary, each block with a `// SAFETY:` note and the named FFI justification (`PROJECTPLAN.md` §5.6); never in `cu-core::observation`, never in a signature. |
| Panics | No `unwrap`, `expect`, `panic!`, `todo!` or `unreachable!` in library code; recoverable failures return typed errors. A malformed input, an unknown tool and an expired lease are all typed, never a panic. |
| Error types | `cu-core::error` per the taxonomy in `DESIGN.md` §7.1; tool failures carry `error_code` + `error`; permission failures carry the recovery record; `ok`/`verified`/`effect` keep the nil-vs-false rule (`DESIGN.md` §7.2). |
| Async boundary | There is **no async runtime** (`DESIGN.md` §3.4, §10): threads, channels and a plain cancellation flag. `RS-17` does not apply. A platform callback resolves a channel; it never runs engine code on its own thread. |
| Clocks | `cu-core::clock` (the monotonic trait) only; no wall clock for a bound, lease or deadline (`ARCHITECTURE.md` §4.4). Tests inject the clock. |
| Dependencies | Library-first, exact pins, promoted to `[workspace.dependencies]` on first use; `cargo deny check` and `cargo machete` are in the gate. No new dependency for formatting, HTTP, telemetry or async. |
| Rejected crates / code | An async runtime (tokio and peers — `DESIGN.md` §10); any HTTP-server or telemetry crate (`deny.toml` `[bans]`, RD-7); `TcpListener`, `UdpSocket` and `NWListener` everywhere (clippy `disallowed-types`, the Swift scan); `TcpStream` and `NWConnection` everywhere except `crates/cu-macos/src/safari_automation/`, where the one user-initiated probe client sits under a single module-level `#[allow(clippy::disallowed_types)]` citing RD-15 — the allow ships nowhere else and a listener planted there still fails the scan (`CI-AND-RELEASE.md` O-12). This epic adds no such allow and no network path; a third-party updater. |
| Test placement and naming | Unit tests in `src/**/tests.rs`; functional/integration/scaling tests under `tests/<category>/main.rs` with the matching nextest profile (`RS-15`). The frozen row names (`ax01_capture_budgets` …) are the gate's identifiers and are used verbatim; every other test follows `test_<unit>_<scenario>_<expected>` (`RS-9`). |
| Security | No TCP listener and no loopback listener; the only permitted TCP client is the user-initiated `TcpStream` in `cu-macos::safari_automation`, which this epic does not touch. No telemetry, no upload (`ARCHITECTURE.md` §7.2); snapshots and leases memory-only; no permission decided in Swift. |
| Copyright | Every new file carries the project's copyright header per `CODINGSTANDARDS-COPYRIGHT.md`; no unresolved placeholder marker survives into a merged file. |

## 7 Validation required

### 7.1 The shared gate — every task

Copied from `CI-AND-RELEASE.md` §9 (identical to CI; the CI document wins if they differ):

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

### 7.2 Epic-exit assertions — RT28, RT17A and the PR head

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

All must exit 0.

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | `RT17`, `RT17A`, `RT18`, `RT19`, `RT20`, `RT21`, `RT22`, `RT23`, `RT24`, `RT25`, `RT26`, `RT27`, `RT28` |
| `shell-code-writer` | `RT28` — any `.sh` fixture capture or verification script |
| `tdd-swift-writer` | `RT28` — only if the §12 `OPEN` assigns the Swift display check here; the UI contract adds no observation binding, so no `.swift` change is owned by default |

**Sequential-writer rule.** One writer at a time per compile unit — `cu-core`, `cu-macos`,
`cu-service`, `apps/AntonCU`. Tasks run in id order (`RT17` → `RT28`) because `RT17` freezes the names
and schemas every subsequent handler depends on and `RT18`+`RT19` feed the renderer, the store and the paging
tests; `RT17A` is the one deliberate exception — it lands after `RT27`, once the observation store and
lease it subscribes to exist. Parallel writing is allowed only across disjoint units, and never on
`cu-core` while two tasks both edit `cu-core::observation`.

**Owner split.** `.rs` → `tdd-rust-writer`; `.swift` → `tdd-swift-writer`, only if the §12 `OPEN`
assigns the display check to `RT28`; `.sh` and `fixtures/` capture scripts (if `RT28` needs one) →
`shell-code-writer`; `docs/` (the spike record, the parity flips) → the epic owner under
`tech-lead-platform` with `tech-lead-core`. No task's implementation is written by the epic owner.

**PR fixes.** `pr-fix-rust-writer` (and `pr-fix-swift-writer` only for a display check the §12 `OPEN`
assigns); a review fix does not change a task's scope.

## 9 PR & merge

- **Branch.** `topic/re2-observation-plane`, cut from `main`; one PR for the whole epic.
- **PR body must carry:**
  1. Every parity row flipped, with its fixture path (`fixtures/kimicu-0.7.10/...`) and its exact gate
     test selector, quoting the row's `target_tests` cell verbatim.
  2. Every row deliberately left `unverified`, with the closure task the plan assigns (`U-12`, `U-13`,
     `U-14` → `RT99`; `U-16` → `RT99`; `U-35` → `RT37`–`RT47`) and the fixture that will decide it.
  3. Every `OPEN:` decision taken, with the evidence and the contract updated in the same PR (§12).
  4. The `Gate success` run URL for the PR head.
  5. No AI attribution of any kind (`global-hard-rules.md`).
- **Green-check and merge policy.** The required check is exactly `Gate success`; the branch is up to
  date with `main` before merge (`CI-AND-RELEASE.md` §4.4, §4.5). A skipped, cancelled or failed heavy
  job is red. Squash-merge, then delete the branch. Never commit to `main`; never merge with a required
  context missing or "waiting".
- **Not in this PR.** Any workflow, `deny.toml`, `clippy.toml`, coverage-floor or exclusion change; any
  version bump (its own PR, never at tag time); any scope beyond `RT17`, `RT17A` and `RT18`–`RT28`.

## 10 Deployment steps

**Nothing deploys.** The service is a per-user local process; this epic produces no release artifact and
touches no release path (`RE9`). "Deployment" here is the order in which the repo artifacts must land so
the epic's evidence is reproducible:

1. **Fixtures + manifest** — `fixtures/kimicu-0.7.10/ax/*.json` and the `manifest.json` entries, so a
   green test can never precede its oracle.
2. **Parity rows** — the row status and rationale update for each fixture, in the same PR as its test.
3. **Code + tests** — `cu-core`, `cu-macos`, `cu-service` in id order; every test in the default run.
4. **The `RT28` conformance record** — `docs/spikes/` gains the Phase-2 record (every `ax01`–`ax19`
   row with its fixture and selector) after the suite is green. A Swift display check lands only if
   the §12 `OPEN` assigns one.
5. **Docs** — any runbook line whose command this epic changed
   (`docs/runbooks/local-development.md` §2 build/run commands are unchanged by this epic).

Local verification of the delivered behaviour, from a throwaway state dir
(`docs/runbooks/local-development.md` §2):

```sh
cargo build --workspace --locked --target aarch64-apple-darwin
ANTON_CU_DATA_DIR="$(mktemp -d)" ./target/aarch64-apple-darwin/debug/anton-cu service
```

The service must start with `Accessibility` granted for its signed identity, and `get_app_state` on a
synthetic app must return a rendered page, a UUID snapshot id and a page lease. This is a manual check;
the gate proof is `ax01`–`ax19`.

## 11 Exit criteria

Status 2026-12-14: **DONE — PR #15** — all 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed at
merge with 746 tests green and 30 fixtures verified (31 fixtures verified on the 2026-12-16
remediation branch); coverage 96.58% lines / 95.31% branches (4560/618), above the
≥90% line and ≥90% branch floor); `Gate success` was green on the PR #15 head; the PR was
squash-merged and the `topic/re2-observation-plane` branch was deleted. The exit criteria below are
the obligations; their evidence is collected in the PR body and
`docs/spikes/17-observation-plane.md`.

The phase exits only when all of these are checkable and true (`PROJECTPLAN.md` §3, Phase 2 Exit):

1. `ax01`–`ax19` are green in the default gate with no filter and no `#[ignore]`; the six
   fixture-gated rows `U-20`–`U-25` are closed by committed fixtures or the phase is blocked and no
   input task starts.
2. The 4,000-node / depth-63 / 2 MiB / 5 s fixture truncates at the documented boundary with
   `truncated: true [reasons]`.
3. `readPage` returns all six byte-exact failures in the pinned validation order; an expired lease
   zeroes and requires a new page.
4. `list_windows`, `get_window`, `launch_app` and `activate_window` pass their success and refusal
   fixtures; `launch_app` never raises.
5. The Phase 2 Exit shell-display sentence is not an `RE2` deliverable: the UI contract makes the
   shell an `admin`-only client that never parses an observation (`docs/ui/UI-DATA-MAP.md` §1), so no
   `tree_text` display and no stale-page binding is added here; any Swift display check follows the
   §12 `OPEN`.
6. Coverage is ≥90% line **and** ≥90% branch with non-zero counts on the workspace; the only exclusion
   is `src/main.rs`; `Gate success` is green on the PR head.
7. Every parity row named in §3 reads `match` or `fixed`, each citing its committed fixture and its
   gate test — except the rows the plan assigns to a downstream closure task (`U-12`, `U-13`, `U-14`,
   `U-16` → `RT99`; `U-35` → `RT37`–`RT47`), which stay `unverified` with their named fixture and are
   listed in the PR body. Any other unverified row blocks the phase.
8. `docs/spikes/` holds the Phase 2 conformance record (every `ax01`–`ax19` row with its fixture and
   selector, and the six `U-20`–`U-25` closures); `scripts/fixtures-verify.sh` passes offline from a
   clean checkout; no `BLOCKING:` is open in the PR body.
9. `uds34`–`uds36` and `sch26`–`sch28` are green: one subscription per observation context + connection
   with idempotent reuse, notifications carrying the newest reason and revision only, a
   latest-snapshot-only `get_system_state`, and last-subscriber teardown of the shared observer.

## 12 Open questions & risks

### Open questions

- `OPEN: Which file paths win where DESIGN.md §3.2 and a PARITY.md target_impl cell differ (for
  example cu-macos/src/ax.rs vs cu-macos/src/ax/mod.rs, attrs.rs, read.rs, chromium.rs;
  cu-core/src/tools/<tool>.rs vs a cu-service/src/handlers/<tool>.rs split)? — options: follow the
  PARITY.md target_impl cell and amend DESIGN.md §3.2 in the same PR, or follow DESIGN.md and update
  the PARITY.md cells — evidence: DESIGN.md §3.2; PARITY.md §3, §4, §5 target_impl columns.`
  Owner `tech-lead-core`; fallback: follow the `PARITY.md` cell (the gate reads it), record the chosen
  layout in the PR body, and update `DESIGN.md` §3.2 in the same PR. Never leave both paths present.
- `OPEN: Which task owns the Swift tree-display change required by Phase 2 Exit bullet 5? — options:
  fold it into RT28 (owner split .swift → tdd-swift-writer), or schedule it with the RE6 route work —
  evidence: PROJECTPLAN.md §3 Phase 2 Exit; every RT17–RT28 bullet names tdd-rust-writer. The frozen
  UI contract adds no observation binding (`docs/ui/UI-DATA-MAP.md` §1: the shell is an admin-only
  client and never parses an observation), so this `OPEN` is the only place that decides any Swift
  display work; the prompt asserts no such binding.`
  Owner `tech-lead-ui`; fallback: `RT28`, as stated in §8, because the phase cannot exit without it and
  deferral is not a status — but record the UI-contract conflict in the PR body rather than inventing a
  shell observation state.
- `OPEN: Does the RT01 fixture confirm depth 63, or must U-20 become a fixed row against RD-5? —
  options: 63 per RD-5, or the fixture's value with a new fixed row and a D-entry — evidence:
  PROJECTPLAN.md §4 RT01 and RT28; PARITY.md U-20, Gap 3, B-7; DESIGN.md Q1.`
  Owner `tech-lead-platform`; fallback: implement 63 per `RD-5`, and if the fixture disagrees stop with
  `BLOCKING: RD-5 vs fixtures/kimicu-0.7.10/ax/depth-bound.json — which depth the target ships, because
  a one-level shift changes node_count and truncation`.
- **Fixture-verifier filename — settled: the canonical name is `scripts/fixtures-verify.sh`.** `RT07`
  commits that one path, as `PROJECTPLAN.md` §3 Phase 0 Exit and §4 `RT07`, and `PARITY.md` §Oracle pin
  and §Capture step 3, all write; every `scripts/*` file carries the `.sh` suffix. Owner
  `tech-lead-core`; never create both names.
- `OPEN: Is get_window_state exempt from the approval token (Q14)? — options: require the token by
  default (current plan), or reproduce the source's observed exemption — evidence: DESIGN.md §6.3 and
  Q14; PARITY.md U-09; PROJECTPLAN.md §7.3.` Owner `tech-lead-core` / `tech-lead-security`; fallback:
  require the token until Q14 resolves. `RT27` implements the guard and the adapter only; no approval
  code is written in this epic.
- `OPEN: Who captures the U-12, U-13 and U-14 fixtures that RT17 excepts? — options: capture them
  inside RT17's PR, or leave them unverified for RT99 — evidence: PROJECTPLAN.md §4 RT17 (the three rows
  are excepted); §4 RT99 re-runs U-01…U-19; PARITY.md §Unverified register.` Owner `tech-lead-core`;
  fallback: leave each row `unverified` with its named fixture (`tools/list-windows-extra-args.json`,
  `tools/alias-acceptance.json`, `tools/schema-descriptions.json`) and list it in the PR body; `RT99`
  re-authors residuals. Never flip one on a guess, and never delete the row.

### Recorded dispositions

- **(a) Layout — resolved.** `PARITY.md` `target_impl` cells win; `DESIGN.md` §3.2 is amended to the
  implemented layout (`cu-core/src/tools/`, `cu-core/src/observation/`,
  `cu-macos/src/ax/{mod,attrs,read,chromium}.rs`, `cu-service/src/handlers/`); the owned-units table
  above uses `cu-core::observation`; both sides reconciled in the same PR.
- **(b) Swift tree-display — resolved: not an RE2 deliverable.** No Swift display binding is added,
  consistent with sheet §11 item 5 and `docs/ui/UI-DATA-MAP.md` §1 (the shell is an `admin`-only
  client that never parses an observation); the Phase 2 Exit shell sentence is deferred to the UI
  contract / RE11; `tdd-swift-writer` is not engaged.
- **(c) Depth — resolved: 63.** `RD-5`, `docs/spikes/10-ax-depth.md` and `ax/depth-bound.json` agree
  (`B-7` resolved); no depth change.
- **(d) Approval token — resolved: no approval code in RE2.** `RT27` implements the guard and adapter
  only; `Q14` stays open with the token required by default.
- **(e) U-12/U-13/U-14 — resolved: stay `unverified` → `RT99`.** Named fixtures
  (`tools/list-windows-extra-args.json`, `tools/alias-acceptance.json`,
  `tools/schema-descriptions.json`) stay with their closure task RE10 `RT99`; never flipped on a guess
  and never deleted.
- **(`R-1`) Renderer golden fixtures — captured.**
  `fixtures/kimicu-0.7.10/ax/render-app-state.json` and
  `fixtures/kimicu-0.7.10/ax/render-node-page.json` provide the byte-goldens for `ax07`–`ax09`.
- **(`U-25`) Image-mode publish — unresolved behind `feature_disabled`.** The runtime
  prior-snapshot usability probe (`ax/image-mode-publish.json`) could not be executed; the contract
  is proven statically at the verified value and never guessed; `U-25` remains a recorded open item
  for closure on the granted golden host.
- **(`CI-1`) Swift line-budget fix — resolved 2026-12-16.** The
  `find apps/AntonCU -name '*.swift' -not -path '*/.build/*'` scans now exclude the gitignored
  `.build/` tree in
  `.github/workflows/ci.yml` step 9, `docs/CI-AND-RELEASE.md` §4.1/§9, `docs/runbooks/local-development.md`
  §3 and every epic sheet/prompt copy; `ARCHITECTURE.md` §1.1 carried the gate note. The local scan
  returned 2,415 lines. Superseded 2026-12-20: the line-budget scans and assertion were removed and
  the ~3,000-line budget is a design goal (RD-26).
- **CI / golden host — recorded.** Default `Gate success` runs the TCC-independent observation tests
  over the `cu-core` seam, `test-platform` fake, injected clock and committed fixtures; the
  golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() ==
  true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for
  the `tcc-integration` lane and is not a GitHub CI job; `tcc-integration` remains a planned lane, not
  in `ci.yml` (`O-13`). **Superseded (RT163, 2026-12-28):** the lane now exists in
  `.github/workflows/ci.yml` (PR #39, squash `edfed53`) on the self-hosted runner `markmacmini-2`
  (registered and online since 2026-12-27); first green `main` run CI `52227710399` (head `edfed53`);
  `O-13` and `OPEN-7` are closed.

### Risks

| Risk | Mitigation |
|---|---|
| `PR-3` — depth 63/64 and the snapshot payload offsets disagree, so `node_count` and truncation drift (`Gap 3`, `Gap 4`, `B-7`). | `RT01`/`RT02` run before any observation code; `ax02` and `ax12` flip only against their fixtures; a one-level shift is visible in the fixture, never in a comment. |
| `PR-1` — a row is still `unverified` at the phase Exit and blocks cutover. | `RT28` owns all six `U-20`–`U-25` fixtures; a row that cannot be pinned blocks the phase and no input task starts; the PR body lists every remaining unverified row with its closure task. |
| `PR-13` — the gate goes green with nothing run. | No `#[ignore]`, no default-profile filter, no step-level `if:`; the non-zero count asserts and the 19-name presence check in §7.2. |
| `PR-14` — golden-host drift makes AX fixtures unstable. | One RD-20 golden host (macOS 27.3 (26C60) arm64; accepted deviations are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling (unrecorded) and synthetic-app provisioning (not provisioned) were not accepted and remain host-preparation/RT06 items), structural goldens rather than pixels, hashed manifest, re-capture on OS change. |
| The Accessibility grant is missing for the signed capturing identity (spike 04 `ENTRY (RE2)`), so `ax01`/`ax12`/`ax19` cannot run. | Entry check 4 in §2; the grant is obtained once on the golden host before `RT18`; without it the epic stops with the `BLOCKING:` in §11 item 1 rather than shipping a fake. |
| Gate-order regressions are invisible because only the final error is observed. | `ax14` asserts *which* error wins at each step; `RT26` asserts the first failing stage; one validation function per order, so a reorder changes exactly one test. |
| The ~40-field `GetAppStateResult` tempts a struct beyond the evidence (`U-16`). | Implement only fields a fixture proves; sub-shapes stay raw/unverified until `fixtures/kimicu-0.7.10/result/get-app-state-subshapes.json` lands (`RT99`); no invented `error_code`. |
| Two binding implementations drift (one in `RT23`, one in input). | `RT23` exposes one `cu-core` API; `RE4`'s handlers call it; the byte-exact 120-byte string has one constructor and one test. |
