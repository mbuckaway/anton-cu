# RE5 — Control surfaces — task sheet

<!-- Copyright (c) 2026. All rights reserved. -->

| Epic | Phase(s) | Milestone | Size | Owner role(s) | Status | Topic branch | Plan refs |
|---|---|---|---|---|---|---|---|
| `RE5` — Control surfaces | 5 | `M5` | L (11 tasks, ~one writer-day each) | `tech-lead-core` (UDS) with `tech-lead-security` (peer/approval) | Not started — RT51 + admin gate landed in PR #23; other tasks remain | `topic/re5-control-surfaces` | `PROJECTPLAN.md` §2.1 (`RE5` row), §2.2, §3 (Phase 5), §4 (`RE5`, RT48–RT58), §5.1–§5.7, §7.3, §7.4; `ARCHITECTURE.md` §1.1, §3, §4.1–§4.2, §4.4, §5.1, §6 (Flows 1–2), §7.1–§7.3, §9.2; `DESIGN.md` §3.1–§3.5, §5.1–§5.4, §6.1–§6.4, §6.6–§6.7, §7.1–§7.3, §8.2; `PARITY.md` Oracle pin, RFR register, §1–§2, §Divergences (`D-01`–`D-08`, `D-13`, `D-14`; `D-07` no MCP telemetry, `D-08` MCP over UDS), §Unverified register, §Blocking, §Gate summary; `docs/source-inventory.md` §Control plane and §Menu-owner tokens (lines 499–512); `docs/ui/UI-BEHAVIOUR.md` §2.2; `CI-AND-RELEASE.md` §1, §2.2–§2.3, §3.1, §4.1–§4.3, §5.2, §9; `docs/runbooks/protocol-compatibility.md` |

---

## 1 Objective & outcome

**Outcome.** A full client can use the complete control plane. After this epic: an unsigned same-user client is rejected at accept; a signed app-identity client completes `hello`; a signed agent client can `invoke` a tool but is refused every admin op; `cancel` and deadline expiry each complete a request exactly once; the MCP stdio front-end performs the same tool call over UDS and exits on EOF (`PROJECTPLAN.md` §3 Phase 5 *Prove*).

**What the epic owns (exact units).**

| Unit | Files / modules | Source of the boundary |
|---|---|---|
| `crates/cu-core` | `uds::{dispatch, invoke, pending, cancel, deadline, menu, approval, json, diagnostics}` plus the admission gate (`admission`) and the `RpcId`/`WireKeys` goldens | `PROJECTPLAN.md` §2.1 `RE5` owns `cu-core::uds`; `PARITY.md` §1 `target_impl` cells |
| `crates/cu-macos` | `codesign` — `getpeereid`, 32-byte `LOCAL_PEERTOKEN`, SecCode team/bundle/designated-requirement evaluation, policy environment | `ARCHITECTURE.md` §4.1, §4.4; `PARITY.md` §1 rows `uds21`–`uds24` |
| `crates/cu-service` | `admin` (RT53) and `mcp` (RT54, RT55, RT58); the admin message type is routed by the dispatcher, not added to the 21-tool method set | `ARCHITECTURE.md` §4.1–§4.2; `DESIGN.md` §3.2; `PROJECTPLAN.md` §2.1 |
| Tests | unit tests in-module; functional tests in each crate's `tests/`; integration tests on the golden host; every test name is the `udsNN_*` / `mcpNN_*` selector in `PARITY.md` | `PARITY.md` §1–§2 `target_tests` |

`cu-core::uds` owns the gate, lifecycle, menu and approval policy and the admin *message shape*; the peer *implementation* (audit token + SecCode) is `cu-macos::codesign`; the admin *handlers* are `cu-service::admin` (`ARCHITECTURE.md` §4.1). One owner-document naming drift remains for the framing/connection and MCP module paths; it is recorded as an `OPEN:` in §12 and is resolved in this epic's PR, not by guesswork.

**Owner split.** Rust only: every `.rs` under `crates/cu-core`, `crates/cu-macos` and `crates/cu-service` → `tdd-rust-writer`; `docs/` (the PR body, PARITY status cells, and the reviewed corrections named in §12) → the epic owner. This epic has no `.sh`, `.toml`, `.yaml` or Swift deliverable.

**Parity rows owned.** 40 rows: `PARITY.md` §1 `uds01`–`uds33` (33 rows) and §2 `mcp01`–`mcp07` (7 rows). At the epic exit every owned row reads `match` or `fixed`; no owned row is `mismatch` or `unverified`. The unverified rows this epic must close are `U-04`, `U-05`, `U-06`, `U-09` and `U-11`; `U-01` and `U-03` are retired by their 2026-12-13 capture tests (`uds05`/`uds10` `match`), `U-02` is retired by RT11A (`uds06` `match`), `U-08` is retired by the RE1–RE4 remediation PR #23 (`uds23` `fixed`, `uds23_peer_seccode_mapping` green), and `U-07`/`U-10` by `D-13`/RD-2 and RD-5A.

**Non-goals.** No tool, observation, screenshot or input handler (RE2–RE4); no SwiftUI route, panel or client beyond the RE1 transport (RE6); no recording pipeline, HUD or recording semantics (RE8); no update check, stage or apply (RE9); no browser bridge, telemetry, analytics or crash reporting (RD-7, RD-10); no second transport, Mach service or NSXPC surface (RD-2); no new protocol version, no new tool name, no change to the 21-tool method set, no rename of a wire key, error code, capability key or admin op; no state migration; no packaging, signing or notarization (RE9).

**Addendum.** None. RT48–RT58 are the plan's frozen ids (`PROJECTPLAN.md` §4, `RE5`); no letter-suffixed task was added and no existing id was renumbered.

---

## 2 Prerequisites & entry criteria

### 2.1 UI contract references

RE5 consumes three of the ten canonical UI documents — the `Referenced from` subset for this epic in `docs/PROJECTPLAN.md` §2.3. `RE11` keeps the cross-document references current, and the `scripts/check-docs.sh` check 4 it adds enforces them.

| Document | Governs | Used for |
|---|---|---|
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores and never writes, and how a typed service error becomes copy | RT53's 17 admin ops and `status.get` fields are the bindings the shell renders; RT48/RT49/RT51 error codes and RT56's reply envelope are the shapes it consumes |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour (§2.2: the panel is the menu — no `NSMenu`, no dropdown and no context menu), VoiceOver labels/values/hints and announcements | RT50's menu-owner handoff and RT53's update/recording state changes are presented and announced as that document specifies |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed UI gaps, their decisions, and the §4 residuals and residual control gaps | RT53's 17-op admin split, RT57's `RC-01` transport-state residual and RT58's no-`start-recording` boundary are the decisions this epic must not reopen |

Every condition below must be true before RT48 starts. The "State at 2026-12-11" column is the verified plan-stage state, not a claim that the condition holds.

| Prerequisite | Evidence / exact path | State at 2026-12-11 |
|---|---|---|
| Phase 1 Exit: walking skeleton green on the real socket; `Gate success` is the only required check | `PROJECTPLAN.md` §3 Phase 1; `docs/CI-AND-RELEASE.md` §3.1 | Not started: no `Cargo.toml`, no `.github/` |
| Phases 2–4 Exit: the 21-tool catalog, observation, screenshot and input planes are green, so `invoke` carries real handlers | `PROJECTPLAN.md` §3 Phases 2–4 | Not started |
| RT05 UDS dynamic probe record pins the token, deadline and approval facts and names `U-01`…`U-11` statuses | `docs/spikes/14-uds-probe.md` (RT05 acceptance) | Absent: `docs/spikes/` holds `00-README.md` and `01`–`07` only |
| Every fixture this epic consumes is committed under `fixtures/kimicu-0.7.10/`, hashed in `manifest.json`, and `scripts/fixtures-verify.sh` passes offline | `PARITY.md` §Unverified register; `PROJECTPLAN.md` RT07, Phase 0 Exit | `fixtures/` absent; `scripts/fixtures-verify.sh` absent |
| A signed test peer with a team-bearing identity exists on the golden host; the unsigned path is testable | `PROJECTPLAN.md` §3 Phase 5 Entry; `CI-AND-RELEASE.md` §2.3 (`SIGN-1`); RD-20 (G2 identity) | Plan stage (2026-12-11): no code-signing identity on the plan host (`SIGN-1`). Updated per RD-20: the G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` exists at `~/traillens-signing` (public path only; no key material or secrets recorded). Resolved by PR #23 (Q4 fallback (a), hardened): all configured SecCode criteria must match, default app identity team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`, unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` or debug) and is absent from release; a real signed-peer positive proof remains the documented golden-host ENTRY limitation |
| The committed contract artifacts match their pins | `artifacts/kimicu-uds-protocol.json`, `artifacts/tool-dispatch-table.json`, `artifacts/tool-schemas.json`, `artifacts/key-functions.txt` (hashes in `PARITY.md` §Oracle pin) | Present |
| Protocol compatibility rules are frozen | `docs/runbooks/protocol-compatibility.md` | Present |
| The merge gate exists and `Gate success` is the only required context | `docs/CI-AND-RELEASE.md` §1, §3.1 | `.github/` absent |

**Stop conditions (never worked around).**

- If `docs/spikes/14-uds-probe.md` is missing or names a failed probe for token, deadline or approval: `BLOCKING: RT05 UDS probe — the record must pin the token, deadline and approval facts (U-01…U-11 statuses) before RT48 starts; supply the probe record, do not infer the facts from the design`.
- Peer policy resolved by PR #23 (Q4 fallback (a), hardened): all configured SecCode criteria must match, default app identity team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`, unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` or debug) and is absent from release; a real signed-peer positive proof on the golden host with the G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` remains a documented ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket). No signed-test-peer blocking item remains open.
- If a named fixture is absent at the task that consumes it: stop that task with `BLOCKING: <U-id> fixture missing — <exact path> must be captured from the pin and hashed in manifest.json; do not guess the bytes`.
- `PARITY.md` B-1 is resolved by RD-18 (128 entries keyed by Surface, oldest-revision eviction, session-scoped; fixture `mcp/observation-state-bound.json` captured 2026-12-14); RT55 implements the recovered tracker rather than inventing a bound.

**Scope guards.**

- Do not add or change a tool schema, alias, tag order or the 21-name method list (owned by RT17/RT14).
- Do not implement observation, capture, input, recording, update, shell routes or packaging.
- Do not add a protocol version, a capability key that is not one of the 14, an error code that is not in the frozen vocabulary, or an admin op that is not in the frozen set.
- Do not edit `deny.toml`, the coverage floor, the gate order or the required-context list.
- Do not write outside `crates/`, `fixtures/`, `docs/PARITY.md` status cells, and the owner documents named in §12's `OPEN:` corrections (`PROJECTPLAN.md`, `ARCHITECTURE.md`, `CI-AND-RELEASE.md`, `docs/runbooks/protocol-compatibility.md`).

---

## 3 Task breakdown

Every task is one writer, at most five acceptance criteria, exactly one trace pointer class (`RFR-n`), and exactly one parent epic. Test selectors are the `target_tests` in `PARITY.md`; the oracle is the pin named in §4.

### RT48 — Invoke gate [PORT]

**Build:** Implement the complete `invoke` gate in `cu-core::uds::invoke::admit` — non-empty `request_id` → session match → method in the frozen 21 (unknown sentinel tag `0x15`) → duplicate guard (`duplicate_request` / `request_id is already in flight`, 31 B) → approval when policy requires → `deadline_ms > 0` → `arguments` re-encode (`{}` fallback) → pending registration → deadline timer → dispatch — plus the envelope rules in `cu-core::uds::dispatch::parse_envelope` (JSON object with a string `type`, optional `id` defaulting to JSON null; parse failure, non-object or `{}` closes with no reply; pre-auth non-hello → `unauthorized` / `hello required`; unknown type → `invalid_request` / `hello, matching session_id, and supported method required`), the `hello` optional-field rule (`recording_task_id` not a UUID → `invalid_request` / `recording_task_id must be a UUID` + close), the eight-code error vocabulary (`unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`, `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`) plus `response_too_large`, and the admission gate (`cu-core::admission`): one tool at a time, bounded ~25 ms lock slices, a 256-entry job queue, 32 pending requests per connection, maintenance drained only at depth zero. Logical close in the RE1 connection module (the `PARITY.md` §1 row `uds19` target cell is `cu-core::uds::conn::close`; the §12 module-placement `OPEN:` decides whether that file stays in `cu-core` or moves to `cu-service::conn`): idempotent, marks non-completed pending requests cancelled `"disconnected"`, leaves entries in place, and never calls `close(2)`.
**Dev-steps:**
1. Red — commit the three failing tests first: `uds::uds08_envelope_and_message_types`, `uds::uds15_invoke_gate_order`, `uds::uds19_pending_and_logical_close`; `cargo nextest run --locked uds::` shows those three red for missing behaviour and no previously green test newly red.
2. Green — implement the gate, envelope, error and admission paths; `cargo nextest run --locked uds::uds08_envelope_and_message_types` and the other two selectors exit 0.
3. Refactor — remove duplication between the error constructors; `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` exit 0.
4. Validate — run this task's selectors, then the full gate in §7; record the `cargo nextest list` count and coverage numbers.
**Acceptance:**
1. `uds08_envelope_and_message_types`, `uds15_invoke_gate_order` and `uds19_pending_and_logical_close` are red first and green.
2. An invalid optional `recording_task_id` closes with the exact message.
3. The gate order is asserted through which error wins (a request violating two gates returns the earlier gate's error).
4. A test drives 257 queued jobs and 33 pending requests; the excess is refused with a typed error.
5. Lock acquisition is observed at ~25 ms slices (injected clock), and maintenance drains only at depth zero.
**RFR-trace:** `RFR-2` — `PARITY.md` §1 rows `uds08_envelope_and_message_types`, `uds15_invoke_gate_order`, `uds19_pending_and_logical_close`; oracle `kimi-cu:RuntimeSocketConnection.handle@0x1002cee80`, `ToolName.init?(rawValue:)@0x100477458/0x100486d68`, `ToolExecutionGate` ops `0x1002ef360`/`0x100408588`, `closeConnection@0x1002ceaa0`; `artifacts/kimicu-uds-protocol.json:105-121`, `artifacts/tool-dispatch-table.json`; `docs/source-inventory.md:60-67,88-116`.
**Agent:** `tdd-rust-writer`

### RT49 — Request lifecycle [PORT]

**Build:** Implement positive `deadline_ms` handling and the deadline timer (`cu-core::uds::deadline`), the first-wins completion latch written before I/O, the six-key expiry reply with `error_code:"deadline_exceeded"` and the 79-byte `runtime request deadline exceeded; if input started, re-observe before retrying`, `cancel` (`cu-core::uds::cancel`) with matching `request_id` + `session_id` (`request_not_found` / `request is not in flight` on a miss; a hit marks cancelled and replies `error_code:"cancelled"`), disconnect fan-out that marks every non-completed pending request cancelled `"disconnected"` and closes the input session, and one compact interruption JSON line per request (`cu-core::uds::diagnostics`) carrying `request_id`, `method`, `error_code` merged over `stage`, `queue_ms`, `permission_ms`, `ax_ms`, `capture_ms`, with reasons `disconnected`, `cancelled`, `deadline_exceeded`. Do not add a default deadline in the service: `invoke` rejects a non-positive or absent `deadline_ms`; the 180 s default belongs to the MCP front-end (RT54) per R-16, `DESIGN.md` Q5 and `docs/runbooks/protocol-compatibility.md` rule 4.
**Dev-steps:**
1. Red — `uds::uds14_cancel`, `uds::uds17_deadline_expiry_once`, `uds::uds18_interruption_json_line` fail first.
2. Green — implement the latch, expiry, cancel and diagnostics; the three selectors exit 0.
3. Refactor — keep the completion state in one type; no double reply path; fmt + clippy clean.
4. Validate — selectors, then §7; the injected clock is used for the deadline and disconnect paths.
**Acceptance:**
1. `uds14_cancel`, `uds17_deadline_expiry_once` and `uds18_interruption_json_line` are red first and green.
2. Reply and deadline cannot both fire (the latch is written before I/O; a late handler result is dropped).
3. A disconnect cancels pending requests with `disconnected` and closes the input session.
4. Exactly one interruption line is emitted per interrupted request, with the frozen key set and the three reason literals.
5. The expiry reply is six keys with the 79-byte error text; `deadline_ms <= 0` is refused with `invalid_request`.
**RFR-trace:** `RFR-2` — `PARITY.md` §1 rows `uds14_cancel`, `uds17_deadline_expiry_once`, `uds18_interruption_json_line`, `uds16_deadline_gate_and_default` (U-05); oracle `completeDeadline@0x1002d39ac`, `recordInterruption@0x1002d77fc`, `ToolRouter.cancelInputRequest@0x1003414c4`; `docs/source-inventory.md:98-116`; `DESIGN.md` §5.3, §7.3.
**Agent:** `tdd-rust-writer`

### RT50 — Menu-owner handoff [PORT]

**Build:** Implement `cu-core::uds::menu::MenuOwners`: `context_menu_owner:"create"` mints a 72-character token (two uppercase UUIDs, no separator); an existing token is adopted only when the session `recordingTaskID` matches; a missing/expired/invalid owner is `invalid_menu_owner` and closes; the registry has no TTL and no capacity limit; logical close removes the owned token. Implement `finish_cell` in the same module: it requires a live open menu owner and no in-flight request, takes optional `preserve_context_menu`, and replies `{id, ok: Bool}`; otherwise `invalid_request` / `finish_cell requires a live menu owner and no in-flight requests` (64 B).
**Dev-steps:**
1. Red — `uds::uds13_finish_cell` and `uds::uds28_menu_owner_token` fail first.
2. Green — implement create/adopt, the two preconditions and cleanup; both selectors exit 0.
3. Refactor — one token type, no stringly-typed 72-char checks scattered; fmt + clippy clean.
4. Validate — selectors, then §7.
**Acceptance:**
1. `uds13_finish_cell` and `uds28_menu_owner_token` are red first and green.
2. An invalid owner is `invalid_menu_owner` and closes the connection.
3. The token is exactly 72 characters from two uppercase UUIDs, with the adoption rule keyed by `recording_task_id`.
4. `finish_cell` refuses without a live owner or with an in-flight request, using the exact 64-byte message; `preserve_context_menu` is honoured.
5. The registry has no TTL and no capacity limit, and close removes only the owned token.
**RFR-trace:** `RFR-2` — `PARITY.md` §1 rows `uds13_finish_cell`, `uds28_menu_owner_token`; oracle `RuntimeMenuOwners.register@0x1002b569c`, `resolve@0x1002b5840`; `docs/source-inventory.md:63-64,499-507`.
**Agent:** `tdd-rust-writer`

### RT51 — Peer gate and SecCode policy [PORT] — landed in PR #23

**Status:** landed in the remediation PR #23: `cu-macos::codesign` is a safe wrapper over the `ffi.rs` bindings (RS-7); `uds21`–`uds24` gate tests are green, `uds23` is `fixed`, and `U-08` is retired. The unsigned override (`ANTON_CU_ALLOW_UNSIGNED_PEERS=1` **and** (`dev-allow-unsigned` feature or debug build)) is absent from the release binary (`strings`/`nm` count 0).

**Build:** `cu-macos::codesign`: `getpeereid`; the peer euid must equal `getuid()` (not `geteuid`); read the 32-byte `LOCAL_PEERTOKEN` via `getsockopt(fd, SOL_LOCAL=0, LOCAL_PEERTOKEN=6)` and reject iff `rc != 0 || optlen < 32`, zeroing the buffer; the SecCode policy requires every configured criterion (team uppercased, bundle id, designated requirement) to match and requests `kSecCSRequirementInformation` with validation by `SecStaticCodeCheckValidity` before signing information; parse the policy environment under the `ANTON_CU_RUNTIME_*` prefix (`ALLOWED_TEAM_IDS`, `ALLOWED_BUNDLE_IDS`, `DESIGNATED_REQUIREMENT`, `REQUIRE_PEER_TOKEN`), truthy `1/true/yes/on`, with `require_peer_token` consumed on the absent-token path; log `rejected peer uid=<n>` or `rejected peer identity` and `close(fd)` with no error frame. The default app identity is team `XYXZZT45G4` and bundle `io.github.mbuckaway.anton-cu`. `unsafe` is confined to the single `ffi.rs` module with a `SAFETY:` comment and a named justification.
**Dev-steps (landed):**
1. Red — `uds::uds21_peer_signature_gate`, `uds::uds22_peer_audit_token` and `uds::uds23_peer_seccode_mapping` fail first; `uds::uds24_peer_policy_env` (unit) drives the env derivation.
2. Green — implement the audit-token read, full-match policy evaluation and env parsing; selectors exit 0.
3. Refactor — one typed rejection enum; no `unwrap`/`expect`; fmt + clippy clean.
4. Validate — selectors, then the source-level check that the override is compiled out of the release build; the release-binary `strings`/`nm` scan is guarded in `scripts/release-macos.sh` (`CI-AND-RELEASE.md` §5.2) and count 0 on the remediation release build.
**Acceptance:**
1. `uds21_peer_signature_gate`, `uds22_peer_audit_token` and `uds23_peer_seccode_mapping` are green; `uds23` is `fixed` and `U-08` is retired.
2. The unsigned override is compiled out at source level and the release binary carries neither `ANTON_CU_ALLOW_UNSIGNED_PEERS` nor `dev-allow-unsigned` (`strings`/`nm` count 0); it requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` feature or debug build).
3. An unsigned peer is closed with no reply and no error frame; rejection logs `rejected peer uid=<n>` or `rejected peer identity`.
4. A signed peer with the allowed team/bundle/designated requirement is accepted (`Admin`); a signed peer outside the policy is rejected. The golden-host signed-peer positive proof remains a documented ENTRY limitation: `uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket.
5. `uds24_peer_policy_env` proves the `ANTON_CU_RUNTIME_*` env parsing and truthy values.
**RFR-trace:** `RFR-3` — `PARITY.md` §1 rows `uds21_peer_signature_gate`, `uds22_peer_audit_token`, `uds23_peer_seccode_mapping`, `uds24_peer_policy_env`; `§Divergences` `D-13` (RD-2), `D-02` (RD-11); `§Unverified` `U-08` (retired); oracle `RuntimePeerPolicy.accepts@0x1002b63ec`, `peerAuditToken@0x1002b6b94`, `fromEnvironment@0x1002b63ac`; `docs/source-inventory.md:77-86`; `ARCHITECTURE.md` §7.3.
**Agent:** `tdd-rust-writer`

### RT52 — Approval policy and dynamic capabilities [PORT]

**Build:** Implement `cu-core::uds::approval::check`: when `requires_approval_token` is true and the method is not `list_apps` or `get_app_state`, `approval_token` must match the runtime approval token in constant time (`secure_eq`, XOR + length, no data-dependent early exit); failure is `approval_required` / `approval_token is invalid or missing` (36 B). Wire the policy flag into the `hello` reply's 14-key capability map (the reply is RE1's code; extend it, do not fork it): `state_diff`, `attachments`, `moves_real_pointer` (false), `observation_contexts`, `snapshot_binding`, `foreground_fallback_supported`, `supports_cancellation`, `requires_approval_token` (policy-driven), `supports_audio_recording` (false), `supports_window_objects`, `supports_app_policy` (false), `supports_plain_text_paste`, `supports_rich_paste`, `context_menu_handoff`. `get_window_state` requires the token until Q14 is answered.
**Dev-steps:**
1. Red — `uds::uds25_approval_policy` and the capability assertions in `uds::uds12_hello_reply_and_capabilities` fail first.
2. Green — implement the approval gate and the dynamic flag; both selectors exit 0.
3. Refactor — one capability constant table; no duplicated key strings; fmt + clippy clean.
4. Validate — selectors, then §7; the fixture for U-09 is read when present, never replaced by a guessed exempt set.
**Acceptance:**
1. `uds25_approval_policy` is red first and green (the exempt set is fixture-gated by `U-09`).
2. `uds12` capability keys are exact: 14 keys, the three always-false keys fixed, `requires_approval_token` policy-driven.
3. `get_window_state` requires the token while Q14 is unresolved.
4. `list_apps` and `get_app_state` are exempt; every other tool requires the token.
5. A wrong-length token fails without a data-dependent early exit and never appears in a log or reply.
**RFR-trace:** `RFR-3` — `PARITY.md` §1 rows `uds25_approval_policy`, `uds12_hello_reply_and_capabilities`; `§Unverified` `U-09`; `DESIGN.md` §6.2–§6.3, Q14; `artifacts/kimicu-uds-protocol.json:135-154`.
**Agent:** `tdd-rust-writer`

### RT53 — Admin tier [PORT] — partial; dispatcher gate landed in PR #23

**Status:** partial — the admin tier gate (`peer_tier == Admin` at the `type:"admin"` boundary before op routing, refusal `error_code:"unauthorized"`), unknown-op `invalid_request`, `preview.get` routing (`args.session_id` only; non-string `args.session_id` → `invalid_request`), and top-level `session_id` equality validation landed in PR #23; the 11-op handler table remains RE5 `RT53` work and `preview.get` semantics stay RT34.

**Build:** Implement `cu-service::admin`: `type:"admin"`, `admin_version:1`, `op`, `id`, `session_id`, `args`, reusing the result envelope; the app-identity gate (only peers whose code signature matches the Anton-CU app identity; tool-tier peers are refused every op); the frozen 17-op admin table — `status.get`, `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `mcp.safari.enable`, `recording.start`, `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare` — with an unknown op → `invalid_request`; this task lands the 11 XPC-replacement ops of that table and `status.get` reports runtime version/status, permission values, desktop access, detected agents, recording state and update state. The op table, identity gate and routing are owned here; the semantic handlers for `preview.get`, `recording.*` and `update.*` are owned by the tasks that own their components (RT34/RE3, RT75–RT82/RE8, RT93/RE9), and the `mcp.safari.*` handlers by RE6 (RT111, RT113, RT115), registering through this frozen table — RT53 does not duplicate those semantics or return false success. `settings.get`/`settings.set` are additive ops named by `ARCHITECTURE.md` §4.2 and `DESIGN.md` §6.4; they land with RE6 route 08 (RT66) through the additive path in `docs/runbooks/protocol-compatibility.md` §2, not in this task, so the count is 11 here and 17 total.
**Dev-steps:**
1. Red — `uds::uds33_admin_messages` fails first, including the tool-tier refusal matrix and unknown-op case.
2. Green — implement the envelope, identity gate, op table, `status.get`, `desktop_access.set`, `permissions.*`, and the `preview.get` routing; selector exits 0.
3. Refactor — one op enum with one dispatch table; no string comparison scattered; fmt + clippy clean.
4. Validate — selector, then §7; re-run the admin refusal matrix after RT51's peer verdict is wired.
**Acceptance:**
1. `uds33_admin_messages` is red first and green.
2. A tool-tier agent peer is refused every op, including the unknown-op and missing-args paths.
3. An unknown op is `invalid_request`; `admin_version:1` is stable and adding an op does not change it.
4. `status.get` reports runtime status, permissions, desktop access, agents, recording and update state.
5. `settings.get`/`settings.set` are not introduced here; their additive registration is proven by `ui08_settings_updates` (RT66).
**RFR-trace:** `RFR-2` — `PARITY.md` §1 row `uds33_admin_messages`; `§Divergences` `D-14` (RD-4A), `D-04` (RD-2); `ARCHITECTURE.md` §4.2, §7.1; `docs/source-inventory.md:143-149`; oracle `ServiceListenerDelegate@0x10064dd00`.
**Agent:** `tdd-rust-writer`

### RT54 — MCP stdio front-end [PORT]

**Build:** Implement `cu-service::mcp`: a line-delimited JSON-RPC 2.0 loop (one request per line, one response line out; malformed input → a JSON-RPC error; EOF → exit 0), the same 21 tool names as UDS, one UDS session per process (handshake with `ANTON-CU-UDS-1`, version 1, the runtime token), tool failures returned as the tool's `ok:false`/`error`/`error_code` object rather than a transport error (malformed args are a tool error), a 180 s default `deadline_ms` when the agent omits one, stdout carrying protocol output only, and no engine linked in-process. The front-end is a UDS client: a crashed or exited front-end loses only its own session.
**Dev-steps:**
1. Red — `mcp::mcp01_line_delimited_jsonrpc`, `mcp::mcp02_twenty_one_tool_surface`, `mcp::mcp03_tool_vs_transport_error`, `mcp::mcp07_mcp_over_uds` fail first.
2. Green — implement the loop, tool surface, UDS client session and error mapping; selectors exit 0.
3. Refactor — one request/response type pair; no stdout writes outside the protocol writer; fmt + clippy clean.
4. Validate — selectors, then §7; a fake UDS server covers the functional cases before the integration case runs on the golden host.
**Acceptance:**
1. `mcp01_line_delimited_jsonrpc`, `mcp02_twenty_one_tool_surface`, `mcp03_tool_vs_transport_error` and `mcp07_mcp_over_uds` are red first and green.
2. No engine is linked in-process; `mcp07` proves the call crosses the real UDS socket.
3. Tool errors and transport errors are separated exactly as `PARITY.md` §2 row `mcp03` states.
4. The 180 s default is supplied only by the front-end; the service still rejects a non-positive deadline.
5. EOF exits 0 and a crashed front-end leaves the service and other clients running.
**RFR-trace:** `RFR-4` — `PARITY.md` §2 rows `mcp01`–`mcp03`, `mcp07`; `§Divergences` `D-08` (RD-2/RD-4); `ARCHITECTURE.md` §4.2, §6 Flow 2; `DESIGN.md` §3.4, §5.3; `docs/source-inventory.md:268-269`; oracle `RecordReplayMCPServer.run@0x100169948`.
**Agent:** `tdd-rust-writer`

### RT55 — MCP observation-state tracker [PORT]

**Build:** Implement the front-end's recovered observation-state tracker in `cu-service::mcp` (the PARITY §2 `cu-core::mcp` cell is the module-placement drift recorded in §12): `ServiceIPC.ObservationStateTracker` holds 128 entries keyed by Surface by default (caller `0x1000d58dc` `mov w0,#0x80`), with `nextRevision: UInt64`, an `NSLock` and a `sessionID`, plus `decorate`/`reset`; after insert, when the entry count exceeds `maxEntries`, the minimum-revision entry is removed (`min(by:)`/`removeValue`). The contract is RD-18, the `docs/DESIGN.md` §3.5 RD-18 tracker link and the committed fixture, never a target guess.
**Dev-steps:**
1. Red — `mcp::mcp04_observation_state_bound` fails first, including a repeated-observation memory probe.
2. Green — implement the bound/eviction exactly as the fixture states; selector exits 0.
3. Refactor — one bounded container with the eviction policy in one place; fmt + clippy clean.
4. Validate — selector, then §7; the memory bound is observed with a repeated-observation loop, not asserted by comment.
**Acceptance:**
1. `mcp04_observation_state_bound` is red first and green.
2. Memory is bounded under repeated observations; the bound and eviction match `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` (128 entries keyed by Surface, oldest-revision eviction, session-scoped; RD-18).
3. Eviction removes the minimum-revision entry after insert when the count exceeds `maxEntries`; no different cap is invented.
4. The tracker is front-end-only; no engine state is added and the service's snapshot store is untouched.
5. The bounded container has a test at the bound, one under and one over, each asserting the eviction outcome.
**RFR-trace:** `RFR-4` — `PARITY.md` §2 row `mcp04_observation_state_bound`; `§Unverified` `U-11`; RD-18; `docs/DESIGN.md` §3.5 RD-18 tracker link; fixture `mcp/observation-state-bound.json` (captured 2026-12-14).
**Agent:** `tdd-rust-writer`

**B-1 resolved (RD-18)** — the recovered tracker is 128 entries keyed by Surface with oldest-revision eviction and session scope (`docs/DESIGN.md` §3.5 RD-18 tracker link); RT55 implements it and pins `mcp04_observation_state_bound`, and U-11 stays active until that test is green.

### RT56 — Wire-key and `id` golden [PORT]

**Build:** Implement the explicit snake_case wire mapping (`cu-core::uds::json::WireKeys`) and the `RpcId` type (`cu-core::uds::json::RpcId`) that preserves number/string/null exactly across the envelope, the deadline reply and the error paths; generate the wire-key golden from `artifacts/kimicu-uds-protocol.json`, never hand-copy it; absent optionals are omitted and a JSON null `id` is echoed, not stringified. No `serde(deny_unknown_fields)` on any wire type; unknown fields are ignored on read and never invented on write.
**Dev-steps:**
1. Red — `uds::uds29_wire_key_naming` and `uds::uds20_rpc_id_type_preservation` fail first.
2. Green — implement the mapping and `RpcId`; generate the golden from the artifact; both selectors exit 0.
3. Refactor — one mapping table; no key string outside it; fmt + clippy clean.
4. Validate — selectors, then §7; a conformance check re-generates the golden and diffs it against the committed file.
**Acceptance:**
1. `uds29_wire_key_naming` and `uds20_rpc_id_type_preservation` are red first and green.
2. A numeric `id` stays numeric, a string stays a string, and JSON null is echoed, not stringified.
3. The golden is generated from the committed protocol artifact and a diff fails the test if the artifact and golden disagree.
4. Unknown fields still decode; no wire type denies unknown fields.
5. `sessionId` vs `sessionID`-class drift is impossible: the mapping table is the single source and the test reads it.
**RFR-trace:** `RFR-2` — `PARITY.md` §1 rows `uds29_wire_key_naming`, `uds20_rpc_id_type_preservation`; `§Unverified` `U-06`; `§Unverified` `U-10` (retired by RD-5A); `DESIGN.md` §6.1, §6.7; `artifacts/kimicu-uds-protocol.json:6-57`; `docs/REA-FINDINGS.md:145-158`.
**Agent:** `tdd-rust-writer`

### RT57 — UDS conformance suite [TEST]

**Status:** partially landed in PR #23 — `uds21`–`uds24` are green (`uds23` `fixed`, `U-08` retired; peer policy resolved, unsigned override absent from release); the remaining owned `uds` rows and the 11-op admin table remain to land.

**Build:** Author and execute the complete `uds01`–`uds33` gate suite in the default nextest profile: framing and body cap, chunked receive, send stall and EAGAIN budget, response-too-large, result envelope, envelope/message types, hello and token compare, token provenance, hello reply/capabilities, `finish_cell`, `cancel`, invoke gate order, deadline gate/default, deadline expiry, interruption line, pending/logical close, `RpcId`, signed/unsigned peers, audit token, SecCode mapping, peer env, approval policy, server start line, watchdog/rebind/status, menu-owner token, wire-key naming, no Mach service, no service telemetry, paths, admin messages. Author any row not already landed by RT11–RT14; `uds27_watchdog_rebind_status` is RT70's row (RE7) — do not duplicate it here, and resolve the sequencing OPEN in §12 before claiming all 33 green. Close `U-04`, `U-05`, `U-06`, `U-09` with their named fixtures (`U-01`/`U-03` retired by their capture tests, `U-02` retired by RT11A, `U-07`/`U-10` retired, `U-08` retired by the PR #23 remediation; `uds05`/`uds06`/`uds10` are `match` and `uds23` is `fixed`); assert the admin refusal matrix and the absence of any Mach service/NSXPC symbol.
**Dev-steps:**
1. Red — every row is committed before its behaviour and observed failing; `cargo nextest run --locked uds::` lists the failures.
2. Green — after RT48–RT56 and the RE1/RE7 dependencies land, `cargo nextest run --locked uds::` is green with no filter; `uds27` is green only when its owning task (RT70) has landed or the sequencing OPEN has moved it.
3. Refactor — share fixture loaders and the fake clock; no test-only production branch; fmt + clippy clean.
4. Validate — the full suite, then §7; the coverage summary is read from `target/coverage-summary.json`.
**Acceptance:**
1. All 33 rows are green in the default run (landed in PR #23: `uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired; the remaining owned rows await the rest of the suite).
2. Every `fixed` row cites its D-entry and RD: `D-01`–`D-06`, `D-13`, `D-14`.
3. A row that cannot be pinned blocks the phase rather than staying `unverified`.
4. No test is `#[ignore]`d, feature-gated off, or filtered out of the default run.
5. `uds30_no_mach_service` proves no Mach service or NSXPC surface; `uds31_no_service_telemetry_egress` proves no service telemetry.
**RFR-trace:** `RFR-1` — `PARITY.md` §1 all 33 rows and the `§Gate summary` row `1`; `§Unverified` `U-04`, `U-05`, `U-06`, `U-09` (`U-01`/`U-03` retired by their capture tests; `U-02` retired by RT11A; `U-07`/`U-10` retired; `U-08` retired by the PR #23 remediation); oracle: the 33 rows' `source_oracle` cells and the pin in §4.
**Agent:** `tdd-rust-writer`

### RT58 — MCP conformance suite [TEST]

**Build:** Author and execute `mcp01`–`mcp07` in the default profile: line-delimited JSON-RPC, the 21-tool surface, tool-vs-transport error separation, the observation-state bound, the recording-tool surface (`event_stream_start`, `event_stream_status`, `event_stream_stop`, `event_stream_start_task` plus `elicitation/create`), the no-telemetry assertion, and the over-UDS transport. The recording-tool surface's front-end half (four frozen names, consent asked before any start is forwarded, denial forwards nothing) is proven here against a fake UDS service; RT86 extends the same test end-to-end when the recording controller lands (see §12's OPEN). Stdout carries protocol output only.
**Dev-steps:**
1. Red — each of the seven rows fails first against the unimplemented front-end.
2. Green — after RT54/RT55 land, `cargo nextest run --locked mcp::` is green with no filter.
3. Refactor — one harness with a fake service and a real-socket case; no test-only production branch; fmt + clippy clean.
4. Validate — the suite, then §7; `mcp06` proves no event is emitted and stdout contains only protocol lines.
**Acceptance:**
1. All seven rows are green in the default run.
2. `mcp06_no_tool_call_telemetry` proves no event is emitted (no telemetry dependency, no event, no identifying header).
3. Stdout carries protocol output only; diagnostics never share stdout.
4. EOF exit and malformed input behave exactly as `PARITY.md` §2 rows `mcp01`/`mcp03` state.
5. `mcp05` proves the four frozen recording tool names and the consent-before-start rule at the front-end tier; RT86 owns the service-side green.
**RFR-trace:** `RFR-4` — `PARITY.md` §2 all seven rows and `§Gate summary` row `2`; `§Divergences` `D-07` (RD-7), `D-08` (RD-2/RD-4); `§Unverified` `U-11`; `docs/source-inventory.md:268-269`; oracle `RecordReplayMCPServer.run@0x100169948`, `init@0x1001697dc`.
**Agent:** `tdd-rust-writer`

### Epic RFR-trace

| RFR | Scope cited (owner: `PARITY.md` §RFR register; not redefined here) | Tasks |
|---|---|---|
| `RFR-1` | UDS transport: framing, receive/send limits, lifecycle, watchdog, status vocabulary. | RT57 |
| `RFR-2` | UDS handshake and message set (including the frozen `admin` tier), dispatch order, deadlines, cancellation, menu handoff, diagnostics. | RT48, RT49, RT50, RT53, RT56 |
| `RFR-3` | UDS peer policy, runtime/approval tokens, approval exemption rules. | RT51, RT52 |
| `RFR-4` | MCP stdio front-end: line-delimited JSON-RPC 2.0, the same 21 tools, faithful result/error mapping. | RT54, RT55, RT58 |

Every task cites exactly one RFR; every RE5 task appears in exactly this epic and in no other. The 40 owned rows break down as 23 `match`, 12 `fixed` and 5 `unverified` (the 5 active unverified rows to close are `U-04`, `U-05`, `U-06`, `U-09`, `U-11`; `U-01`/`U-03` are retired by their capture tests, `U-02` by RT11A, and `U-08` by the RE1–RE4 remediation PR #23).

---

## 4 TDD protocol

**Shared defaults (restated verbatim; they are not a reference to another document).**

- **Method** — strict TDD, tests first: Red → Green → Refactor → validate, for every task including `[PORT]` tasks; “port” describes the obligation, not the method.
- **Writer** — `tdd-rust-writer` for every task; PR fixes by `pr-fix-rust-writer`. No other writer.
- **Coverage** — 90% line **and** 90% branch for Rust, with non-zero raw counts, on the pinned nightly; never excluded, never lowered, never vacuous; the only exclusion is `src/main.rs`.
- **Oracle** — the pinned source: KimiCU 0.7.10, Mach-O arm64, SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, at repo commit `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`; port behaviour, not vibes; every row cites the pin, never `main`.
- **Fixtures** — captured from the pin, committed under `fixtures/kimicu-0.7.10/<area>/`, hashed in `manifest.json`, compared with snapshots or exact asserts; no fixture is self-asserting.
- **Toolchain** — Rust 1.100.0, edition 2024, MSRV from `[workspace.package] rust-version`; branch coverage on `nightly-2026-12-01`; macOS 14+ arm64.
- **Runtime** — no async runtime (no tokio, async-std or smol); the thread model is `DESIGN.md` §3.4/§5.1.
- **Panics** — `#![forbid(unsafe_code)]` in `cu-core` and `cu-service`; no `unwrap`/`expect`/`panic` in library code; `cu-macos` FFI only with a named justification and a `SAFETY:` comment.
- **Dependencies** — library first, exact pins (the resolved version in `Cargo.lock`, `--locked` everywhere), promote on first use; `cargo deny check` and `cargo machete` clean.
- **Branch / PR / merge gate** — `topic/re5-control-surfaces`, one PR for the epic, squash-merge, delete the branch; the only required context is `Gate success`.
- **Deferral** — not allowed; anything unresolved is `BLOCKING:`.
- **Change control** — a scope change updates `PROJECTPLAN.md` and the design decision list (`ARCHITECTURE.md` §1.1) in the same PR.

**Test-first order.** Each task's named test is committed before the behaviour, in the task order RT48 → RT49 → RT50 → RT51 → RT52 → RT53 → RT54 → RT55 → RT56 → RT57 → RT58. A test is only “done” when it is in the default nextest profile and green. A handler lands with its success case and at least one refusal case (`DESIGN.md` §8.2).

**Test categories.** Only unit, functional, integration and smoke are categories (`coding-guidelines.md`). `PARITY.md`'s `scaling` tier is a load proof inside functional/integration, never a fifth category. Unit tests use `mockall` `#[automock]` doubles for trait seams; the cross-crate `test-platform` fake from RT09 is the functional-tier fake, not a unit-test double. Functional tests use a real UDS server, the `test-platform` fake and a UDS client in a temp state dir via `ANTON_CU_DATA_DIR`; they never touch `~/Library/Application Support/AntonCU/` (`docs/runbooks/local-development.md` rule 9). Integration tests use the golden host, the real platform and a signed/unsigned peer.

**Fixture sourcing.** All bytes come from the pin: `fixtures/kimicu-0.7.10/uds/*.json` and `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`, plus `artifacts/kimicu-uds-protocol.json`, `artifacts/tool-dispatch-table.json`, `artifacts/tool-schemas.json` and `artifacts/key-functions.txt` at their pinned hashes. No fixture is synthesized from Rust code, and no test asserts its own output. The naming and ownership of each fixture is fixed in `PARITY.md` §Unverified register: `U-01` `uds/send-eagain-budget.json`, `U-02` `uds/response-too-large.json`, `U-03` `uds/hello-token-compare.json`, `U-04` `uds/runtime-token-provenance.json`, `U-05` `uds/invoke-deadline-default.json`, `U-06` `uds/id-type-preservation.json`, `U-08` `uds/peer-policy-seccode-errors.json`, `U-09` `uds/approval-policy.json`, `U-11` `mcp/observation-state-bound.json`.

**Required negative/error matrix.** Every row below is a test, not a comment.

| Area | Required failure | Exact assertion |
|---|---|---|
| Envelope | Parse failure, non-object, `{}` | Connection closes with no reply |
| Envelope | Pre-auth non-hello | `unauthorized` / `hello required` |
| Envelope | Unknown post-auth type | `invalid_request` / `hello, matching session_id, and supported method required` |
| `hello` | Non-UUID `recording_task_id` | `invalid_request` / `recording_task_id must be a UUID` + close |
| `invoke` | Each gate in order | The earlier gate's error wins |
| `invoke` | Duplicate in-flight id | `duplicate_request` / `request_id is already in flight` (31 B) |
| `invoke` | Missing/non-positive deadline | `invalid_request`; no default in the service |
| `invoke` | Approval required, missing/wrong token | `approval_required` / `approval_token is invalid or missing` (36 B) |
| `cancel` | Unknown request | `request_not_found` / `request is not in flight` |
| Deadline | Expiry after a reply (or vice versa) | Only the first terminal outcome is sent |
| Disconnect | Pending requests at close | `"disconnected"`, input session closed, entries left in place |
| Menu | Invalid owner, no live owner, in-flight | `invalid_menu_owner` + close, or the 64-byte `finish_cell` refusal |
| Peer | uid mismatch, short audit token, policy deny, unsigned | Closed with no reply; logged rejection; no dispatcher entry |
| Admin | Tool-tier peer, unknown op | Refused; `invalid_request` for the unknown op |
| MCP | Malformed line, tool error, EOF | JSON-RPC error; tool error not transport error; exit 0 |
| MCP | Repeated observations | Memory stays bounded at the fixture's bound |

**Coverage measurement and reporting.** The gate runs `cargo llvm-cov --branch` on `nightly-2026-12-01` with `--fail-under-lines 90` and the `src/main.rs`-only exclusion regex; the JSON summary at `target/coverage-summary.json` is asserted non-zero for both line and branch counts. The PR body records the two percentages and the two raw counts. A local run with a relaxed flag is not evidence (`docs/runbooks/local-development.md` rule 5).

---

## 5 CI updates

This epic adds **no workflow and no job**. Every test lands in the existing gate so the required context does not change.

| Workflow / job | Change | Required context produced |
|---|---|---|
| `.github/workflows/ci.yml` — job `test` (`Tests and coverage`) | Gains every `udsNN_*` and `mcpNN_*` test in the default `cargo nextest run --locked` (step 4) and its coverage (step 5) | `Gate success` (via the `gate` aggregator) |
| `.github/workflows/ci.yml` — job `lint` (`Lint and static checks`) | Gains clippy/rustdoc over the new `cu-macos::codesign` FFI and the new `cu-service::mcp`/`admin` code (steps 2–3) | `Gate success` |
| `.github/workflows/ci.yml` — job `swift` (`Swift shell`) | Unchanged; step 9 is the Swift build/test/format/lint and the 3,000-line budget only. App assembly and signing, including the unsigned-override assert RT51 cross-checks, run only in release.yml build-sign (RE9) | `Gate success` |
| `.github/workflows/ci.yml` — job `gate` (`Gate success`) | Unchanged `if: always()` aggregator; no `needs:` change | `Gate success` (the only required context) |
| `.github/workflows/release.yml` | Unchanged; this epic cuts no tag and publishes no asset | none (`Release success` is terminal, not required) |

No trigger-level `paths:`/`paths-ignore:`, no `continue-on-error`, no step-level `if:` on a gate step, no `#[ignore]`, no nextest profile filter in the default run. The peer integration tests are TCC-independent and run in `test` on `macos-15`; they are not routed to `tcc-integration` (`docs/CI-AND-RELEASE.md` §2.1). A skipped heavy job turns `Gate success` red by construction.

---

## 6 Coding standards

**Read:** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md`; `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`;
`${HOME}/.agents/rules/global-hard-rules.md`; `${HOME}/.agents/rules/coding-guidelines.md`;
`docs/runbooks/protocol-compatibility.md`; `docs/runbooks/local-development.md`; `docs/CI-AND-RELEASE.md` §4.1–§4.2.

**Lint and unsafe.** `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`; `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`. `cu-core` and `cu-service` carry `#![forbid(unsafe_code)]`. `cu-macos` is the only crate that may use `unsafe`, and only inside the FFI modules named by `ARCHITECTURE.md` §4.4; every `unsafe` block carries a `SAFETY:` comment naming the OS contract (getpeereid, getsockopt, SecCode) and the lint is `#![deny(unsafe_op_in_unsafe_fn)]`. No `unwrap`/`expect`/`panic` in library code; test code may use `expect` only with a message that names the assertion.

**Error types.** Transport, policy, protocol, deadline/cancel, menu, tool and platform classes are typed in `cu-core::error` per `DESIGN.md` §7.1; the eight frozen error codes plus `response_too_large` are the transport surface; `error`/`error_code` are promoted only when `String`; an unknown code maps to `invalid_request` for client control flow while the raw code is surfaced (`docs/runbooks/protocol-compatibility.md` rule 6). No error frame is sent to an unauthenticated peer. Error strings are bytes from the named fixture or the PARITY row; never paraphrased.

**Async boundary.** No async runtime. Threads: accept + 15 s watchdog, one reader per connection, one engine worker with the bounded queue, one timer thread with the small wheel, one blocking MCP stdio loop (`DESIGN.md` §3.4, §5.1). A platform callback never runs engine code on its own thread; it resolves a channel. No thread holds the admission gate while waiting on a socket write or a platform callback.

**Dependencies and pins.** Library first; a dependency's first use adds the resolved version to the owning crate's `Cargo.toml`, the `Cargo.lock` entry, and the same PR; `--locked` everywhere; promote to `[workspace.dependencies]` only when a second crate uses it. `cargo deny check` and `cargo machete` must be clean. Rejected crates, repeated in full: tokio, async-std, smol (no async runtime); hyper, axum, actix-web, tower, warp (HTTP server/client); any telemetry, analytics or crash-reporting crate; any Sparkle-style or background updater; any XPC/NSXPC binding; any crate that opens a TCP/UDP listener or a second protocol stack. `deny.toml` `[bans]` enforces the list.

**Clocks and crypto.** Deadlines and pending lifetimes use the injected monotonic clock (`cu-core::clock`); no wall clock in the deadline, watchdog or pending paths; tests inject the clock. Token comparison is `secure_eq`, constant time, length-safe, with no data-dependent early exit; the runtime token is never logged, echoed, placed in a reply or committed into a fixture; the 32-byte audit-token buffer is zeroed after use. No new cryptography is introduced; the token is a 36-byte UUID compared byte-wise.

**Test placement and naming.** Unit tests live in-module under `#[cfg(test)]`; functional tests live in `crates/cu-service/tests/` where the real UDS server and client live (they exercise `cu-core::uds` through its public contract; the real `cu-macos::codesign` path is the integration test); integration tests run on the golden host with the real platform and peers. Test names are exactly the `PARITY.md` selectors (`uds01_frame_header_roundtrip` … `uds33_admin_messages`, `mcp01_line_delimited_jsonrpc` … `mcp07_mcp_over_uds`); the module is `uds::` or `mcp::` as the row states. A renamed selector is a parity defect.

**Security and copyright.** Same-uid peer, 32-byte audit token, SecCode policy, unsigned override compiled out; no telemetry; no TCP; no Mach service; no token in logs, fixtures or error strings; every new file carries the SPDX/copyright header from `CODINGSTANDARDS-COPYRIGHT.md`.

---

## 7 Validation required

The shared gate, copied command-for-command from `docs/CI-AND-RELEASE.md` §9 (the canonical order is §4.1):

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
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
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
test "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -exec cat {} + | wc -l | tr -d ' ')" -le 3000

# 10-11: docs + generated registry
bash scripts/check-docs.sh
node scripts/gen-ui-registry.mjs --check
```

**Count-assert line.** The `jq` expression on the `cargo nextest list` line above is the canonical `jq -e '[."rust-suites"[].testcases | length] | add > 0'` (verified, exits 0 on a non-empty list). An earlier RE5 draft carried a doubly-indexed form that `jq 1.7.1` rejects (`syntax error, unexpected INVALID_CHARACTER`, verified 2026-12-11), and wrongly blamed `docs/CI-AND-RELEASE.md` §4.1/§9; those sections already carry the canonical form and are not edited. Do not delete the assert and do not merge with a red gate.

**RE5 epic assertions (in addition to the shared gate; each must exit 0):**

```sh
# Every owned UDS and MCP row is in the default run
cargo nextest run --locked uds::
cargo nextest run --locked mcp::

# The fixture set is offline-verifiable and the artifacts match the pin
bash scripts/fixtures-verify.sh
test "$(shasum -a 256 artifacts/kimicu-uds-protocol.json | cut -d' ' -f1)" = "36245e3e83ed14057b7a4cbf00974dbcf906bf50a7b8a9678ff7dab442a0def9"
test "$(shasum -a 256 artifacts/tool-dispatch-table.json | cut -d' ' -f1)" = "e193c8433de9595cef9d40a8e559096d9113b5bee8106b4a4fcc8567d3e02ea9"
test "$(shasum -a 256 artifacts/tool-schemas.json | cut -d' ' -f1)" = "790f00a61ef1429a1976a10a84931a1ed98c4203e284741b804fd1de45310685"
test "$(shasum -a 256 artifacts/key-functions.txt | cut -d' ' -f1)" = "b21bafdc599d367664b4de9cded2ab60d869efe0f89870b866eb81c7f4d63183"

# The release binary carries no unsigned-peer override (CI-AND-RELEASE.md §5.2). The assert runs at
# assembly time in release.yml build-sign (RT87, RE9); it is not part of this epic's merge gate.
```

The `uds::`/`mcp::` filters are substring selectors over the default test set; they must show every row in `PARITY.md` §1–§2 and no `#[ignore]`. The artifact hashes are the durable pin check; the `git merge-base --is-ancestor f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` check in `PARITY.md` §Oracle pin runs before capture, not as a merge gate. A re-pin changes the four constants in the same PR that re-hashes the fixtures (`docs/runbooks/protocol-compatibility.md` §3).

**All of the above must exit 0.** The PR records the local transcript, the `Gate success` run id, the nextest count assert and the two coverage numbers with their raw counts. The local gate is not a substitute for the PR gate.

---

## 8 Agents used

| Agent | Tasks |
|---|---|
| `tdd-rust-writer` | RT48, RT49, RT50, RT51, RT52, RT53, RT54, RT55, RT56, RT57, RT58 |
| `pr-fix-rust-writer` | PR review fixes on any of the above |
| `rust-review` | Review gate for every Rust diff in the PR |
| `rust-validate` | Validation gate for the workspace (fmt, clippy, doc, nextest, coverage, deny, machete, MSRV) |
| epic owner (tech-lead-core with tech-lead-security) | PR body, PARITY status cells, fixture manifest entries, the reviewed corrections named in §12 |

**Sequential-writer rule.** One writer at a time within one compile unit — `cu-core`, `cu-macos`, `cu-service` are three compile units, and inside either, one writer at a time on a shared file (for example the `hello` reply in RT52 extends RE1's handshake file). Parallel writers are allowed only across disjoint compile units and only when no shared test-selector file is edited by both. Fixture and doc edits are made by the epic owner, not while a writer holds the same crate.

---

## 9 PR & merge

- **Branch:** `topic/re5-control-surfaces`, cut from `main` after `Gate success` is green.
- **One PR for the epic.** Squash-merge; delete the branch; never commit to `main`; never force-push.
- **PR body must contain:** the task list with `RTnn` and `RFR-n`; each owned parity row's old → new status with the fixture and gate test that justifies it; the fixture SHA-256s and their `manifest.json` entries; every `OPEN:` decision, the option chosen, the evidence and the document corrected; the `BLOCKING:` line if any, with the last green commit; the gate evidence (local transcript, `Gate success` run id, nextest count, coverage percentages and raw counts); the source-level proof that the unsigned override is compiled out of release, with the release-binary `strings`/`nm` scan deferred to RE9's release gate (`CI-AND-RELEASE.md` §5.2, RT87); confirmation that no `#[ignore]`, no profile filter, no TCP/Mach/telemetry dependency and no token in logs, fixtures or error strings exists; the plan/PARITY/runbook corrections made under change control.
- **Merge policy:** the only required context is `Gate success`; a green check with nothing run is a failure; a skipped heavy job is red. Merge only green; no direct push to `main`.
- **Change control:** any correction to `PROJECTPLAN.md`, `PARITY.md`, `ARCHITECTURE.md` or `docs/runbooks/protocol-compatibility.md` prompted by an `OPEN:` is made in this PR and named in the PR body.

---

## 10 Deployment steps

Nothing deploys in this epic. No tag, no release, no notarization, no install and no update is produced; `docs/CI-AND-RELEASE.md` §5 and RD-9 own distribution, and a release is not a deploy (`PROJECTPLAN.md` §5.5). The repo-artifact order inside the PR is:

1. Capture or confirm the fixtures and their `manifest.json` hashes (RT05/RT57 sources), then `scripts/fixtures-verify.sh`.
2. Commit each failing test before its behaviour (RT48 → RT58).
3. Land the implementation per task; each commit leaves the branch green at the last completed task.
4. Update `PARITY.md` status cells with the fixture and test that justify each flip; update the crate README named by the changed modules.
5. Record every `OPEN:` disposition and the same-PR document correction in the PR body.
6. Merge to `main` only with `Gate success`; the next deployable is built by RE9's tag-driven pipeline, never by this epic.

---

## 11 Exit criteria

Phase 5 Exit (`PROJECTPLAN.md` §3), restated as checkable conditions:

1. `uds01`–`uds33` are green at the Phase 5 exit (`match` or `fixed`); every `fixed` row cites its D-entry and RD (`D-01`–`D-06`, `D-13`, `D-14`); `uds30_no_mach_service` proves no Mach service or NSXPC symbol. Ownership: RE5 does not re-claim all 33 §1 rows — a row flips once, in the epic that lands its test, and `uds26`, `uds32` and `ui12` flip in RE7 (RT70/RT72), not here — so RE5 flips only the §1 rows its own selectors land plus all seven §2 rows. If the epic stopped on a named `BLOCKING:`, the branch is green at the last completed task and the unflipped rows are named.
2. Peer tests prove signed acceptance (injected `PeerProbe`), unsigned rejection and the 32-byte audit-token read (`uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired — landed in PR #23), and the unsigned override is absent from the release build (`ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` feature or debug build); `strings`/`nm` count 0, guarded by `scripts/release-macos.sh`, `CI-AND-RELEASE.md` §5.2, RT87); a real signed-peer positive proof remains a documented golden-host ENTRY limitation.
3. The 11 admin ops this epic lands (of the 17 frozen ops) are reachable only from the app identity; the admin tier gate, `preview.get` routing, session validation and error codes landed at the dispatcher boundary in PR #23; the 11-op handler table remains to land; an unknown op is `invalid_request`; `admin_version:1` is stable; a tool-tier peer is refused every op.
4. `mcp01`–`mcp07` are green, including line-delimited JSON-RPC, the 21-tool surface, tool-vs-transport error separation and the over-UDS transport.
5. `cancel`, deadline expiry and disconnect complete a request exactly once and emit one interruption JSON line.
6. Coverage is ≥90% line and ≥90% branch with non-zero raw counts on the workspace; the only exclusion is `src/main.rs`; `Gate success` is green on the PR.
7. Every owned parity row reads `match` or `fixed`; no owned row is `mismatch` or `unverified`; `U-04`, `U-05`, `U-06`, `U-09` and `U-11` are closed (`U-01`/`U-03` retired by their capture tests, `U-02` retired by RT11A, `U-08` retired by the PR #23 remediation, `U-07`/`U-10` by `D-13`/RD-2 and RD-5A; `uds05`/`uds06`/`uds10` are `match` and `uds23` is `fixed`), or the phase is blocked by the named `BLOCKING:` and the branch is green at the last completed task.
8. No `todo!()`, no `TODO`, no `#[ignore]`, no skipped gate step, and no telemetry/TCP/Mach surface exists in the diff.

**Status 2026-12-18:** Not started — RT51 peer gate (`uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired) and the RT53 admin-gate/preview/admin error contract landed in the remediation PR #23 (`topic/re1-re4-audit-remediation`, CI run `50438886783` green including `Gate success`); the remaining RE5 tasks wait for PR #23 to merge. The 2026-12-11 plan-stage state above is historical.

---

## 12 Open questions & risks

### Blocking

- **B-1 resolved (RD-18)** — the recovered tracker is 128 entries keyed by Surface with oldest-revision eviction and session scope (`docs/DESIGN.md` §3.5 RD-18 tracker link; `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`, captured 2026-12-14). RT55 implements it; U-11 stays active until `mcp04_observation_state_bound` is green.
- **Signed-peer policy — resolved (Q4 fallback (a), hardened; PR #23).** `cu-macos::codesign` is a safe wrapper over `ffi.rs` (RS-7); the SecCode policy requires every configured criterion (team, bundle, designated requirement) to match; the default app identity is team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`; `require_peer_token` is consumed on the absent-token path; the unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` or debug build) and the release binary carries neither string (`strings`/`nm` count 0); reject logs `rejected peer uid=<n>`/`rejected peer identity` and closes with no reply. Evidence: `uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired; a real signed-peer positive proof remains a documented golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).
- **Gate step 9 — resolved, not blocking.** App assembly/signing runs only in release.yml build-sign
  (RE9); the merge gate does not call release-macos.sh. `RT87` creates the script in RE9 and the
  unsigned-override assert runs there at assembly time (`CI-AND-RELEASE.md` §5.2). No RE5 gate step
  depends on `RT87`, so nothing is edited, skipped or `if:`-guarded.

### Open questions

- **OPEN: UDS and MCP module placement.** The question: which paths own the framing/connection code and the MCP front-end? — options: (a) keep the RE5-owned gate/lifecycle in `cu-core::uds` and the front-end in `cu-service::mcp` (the `PROJECTPLAN.md` `RE5` register and `ARCHITECTURE.md` §4.1), treat `PARITY.md` §1's `cu-core/src/uds/{frame,conn,response}.rs` cells and §2's `cu-core/src/mcp/*.rs` cells as stale selectors, and correct those cells to the RE1 layout (`cu-service::{server,conn}` for framing/accept) and `cu-service::mcp`; or (b) move framing/connection and the MCP front-end into `cu-core`, contradicting `DESIGN.md` §3.1–§3.2 and RD-4 — evidence: `DESIGN.md` precedence (“for implementation detail, `DESIGN.md` wins”), `ARCHITECTURE.md` §4.1, `PROJECTPLAN.md` §2.1, `PARITY.md` §1 row `uds19` and §2 rows — owner: `tech-lead-core` — fallback: (a), recorded in the PR with the PARITY cells and the crate module map corrected in the same PR.
- **Admin op count and handler ownership — resolved: 17 ops total, 11 in this epic.** The frozen set is 17 (`ARCHITECTURE.md` §4.2): the 11 XPC-replacement ops (`uds33`, `D-14`, `docs/runbooks/protocol-compatibility.md` §1.4) — `status.get`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `recording.start`, `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare` — are frozen and routed by RT53, with `preview.get` wired to RT34, `recording.*` to RT75–RT82 and `update.*` to RT93 through the same table. `settings.get`/`settings.set` are additive ops that land with RE6 route 08 (RT66) per `docs/runbooks/protocol-compatibility.md` §2, and the four `mcp.safari.*` ops with RE6 `RT107`–`RT115` (RD-15, RD-16); RT53 does not implement or duplicate those handlers. 11 + 2 + 4 = 17. Owner: `tech-lead-core`; `ui08_settings_updates` (RT66) proves the two settings ops, and no wording calls the 11 the whole set.
- **OPEN: U-05 / Q5, absent `deadline_ms`.** The question: does the source's absent branch match the target's rejection, or is it a `fixed` divergence? — options: the target is fixed by R-16 and `DESIGN.md` Q5 (`invoke` requires a positive deadline; the MCP front-end supplies 180 s; `docs/runbooks/protocol-compatibility.md` rule 4 and gotcha G-4), so the fixture only decides `match` vs `fixed` for `uds16`; the alternative is to inherit 180 s in the service, which R-16, `DESIGN.md` Q5 and runbook rule 4 do not provide for — evidence: `PARITY.md` `U-05`, `docs/source-inventory.md:102-103`, `DESIGN.md` §5.3 — owner: `tech-lead-core` — fallback: keep the service strict, read `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json` when captured, and record `match` or `fixed` (with an RD if fixed).
- **OPEN: U-09 / Q14, `get_window_state` approval exemption.** The question: is `get_window_state` exempt from the approval token? — options: require the token by default (`DESIGN.md` §6.3, current plan) until the fixture proves the source exempts it, then record `match`/`fixed`; the alternative is to copy an observed exemption without a fixture, which `PARITY.md` forbids for an unverified row — evidence: `PARITY.md` `U-09`, `docs/source-inventory.md:677`, `DESIGN.md` Q14 — owner: `tech-lead-security` — fallback: require the token, read `fixtures/kimicu-0.7.10/uds/approval-policy.json` when captured, and update the row with an RD if the source differs.
- **OPEN: mcp05 scheduling.** The question: how is `mcp05_recording_tools_and_consent` green at the Phase 5 Exit when RT86 (RE8) implements the recording tools? — options: (a) RT58 proves the front-end half against a fake UDS service (the four frozen names, `elicitation/create` before any start is forwarded, denial forwards nothing) and RT86 extends the same selector end-to-end; (b) RT58 proves `mcp01`–`mcp04` and `mcp06`–`mcp07`, carries `mcp05` to RT86, and the Phase 5 Exit and `PARITY.md` row are amended in the same PR — evidence: `PROJECTPLAN.md` RT58 (“later wired in RE8”), RT86, Phase 5 Exit, `PARITY.md` §2 row `mcp05` — owner: `tech-lead-core` with `tech-lead-recording` — fallback: (a), because it keeps all seven rows green without weakening the phase exit and keeps RT86's red-first service-side case.
- **OPEN: `uds27` ownership vs the Phase 5 Exit.** The question: how is `uds27_watchdog_rebind_status` green at Phase 5 when RT70 (RE7) implements the watchdog and names that test? — options: (a) land the 15 s watchdog, rebind backoff and status vocabulary with RT13 (server lifecycle, RE1), since the service cannot be trusted without them, and let RT70 own only the launch-agent/lifecycle integration that re-proves the row, correcting RT70's acceptance and the plan in this PR; (b) keep RT70 as the implementation and amend the Phase 5 Exit and RT57 to carry `uds27` to RE7, leaving the parity row named but not gate-green until then — evidence: `PARITY.md` §1 row `uds27`, `PROJECTPLAN.md` RT13, RT70 and Phase 5 Exit — owner: `tech-lead-core` with `tech-lead-platform` — fallback: (a) if the server lifecycle already needs the watchdog to satisfy Phase 1, otherwise (b) recorded in the same PR; either way the row keeps its `match` disposition and is never deleted or left unresolved.
- **RESOLVED: peer policy (Q4 fallback (a)).** Hardened; landed in PR #23: `cu-macos::codesign` is a safe wrapper over `ffi.rs` (RS-7); the SecCode policy requires every configured criterion (team, bundle, designated requirement) to match; the default app identity is team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`; `require_peer_token` is consumed on the absent-token path; the unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` or debug build) and the release binary carries neither string (`strings`/`nm` count 0); reject logs `rejected peer uid=<n>`/`rejected peer identity` and closes with no reply — evidence: `PROJECTPLAN.md` §3 Phase 5 Entry, `CI-AND-RELEASE.md` §2.3 `SIGN-1`, Q4, `PARITY.md` `U-08`, RD-20, `uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired — owner: `tech-lead-security`. A real signed-peer positive proof remains a documented golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).
- **Fixture-verifier filename — settled: the canonical name is `scripts/fixtures-verify.sh`.** `RT07`
  commits that single path, as `PROJECTPLAN.md` §3 Phase 0 Exit and §4 `RT07`, and `PARITY.md` §Oracle
  pin and §Capture step 3, all write. Do not add a second wrapper that duplicates the verify logic.
- **Gate count-assert expression — settled: the canonical form.** The gate uses `jq -e '[."rust-suites"[].testcases | length] | add > 0'` (verified with `jq 1.7.1`); `docs/CI-AND-RELEASE.md` §4.1 and §9 already carry it and are not edited. An earlier RE5 draft's malformed doubly-indexed form was local to this sheet and its prompt, both now corrected — owner: epic owner with the CI owner — never delete the assert, never merge with a red gate.

### Risks

| Risk | Mitigation |
|---|---|
| PR-1 — an owned parity row stays `unverified` at the Phase 5 Exit and blocks cutover. | Land every fixture before its test; RT57/RT58 execute the full matrices; no row is `unverified` without a named fixture and gate test; the phase blocks instead of flipping a row. |
| PR-2 — a fixture is fabricated or the test asserts its own output. | Capture from the pin, hash in `manifest.json`, `scripts/fixtures-verify.sh`, byte-exact comparison, and the source-side assertion recorded in `docs/spikes/14-uds-probe.md`; a self-asserting round-trip is rejected at review. |
| PR-12 — peer policy is too permissive (unsigned accepted) or too strict (all clients rejected). | `uds21`–`uds24` integration/unit tests (landed in PR #23: `uds23` `fixed`, `U-08` retired), the full-match SecCode policy with `SecStaticCodeCheckValidity` + requirement info, the release-binary `strings`/`nm` guard in `scripts/release-macos.sh` (`CI-AND-RELEASE.md` §5.2), and the explicit policy env test `uds24`; a release that accepts unsigned peers fails the gate. |
| PR-13 — `Gate success` goes green with nothing run. | The `if: always()` aggregator, the nextest count assert, the coverage raw-count assert, no `#[ignore]`/profile filter, and RT57's 33-row assertion; a skipped heavy job is red. |
| PR-15 — RT57/RT58 are sized as one day but carry 33 and 7 rows. | The rows are mechanical from `PARITY.md`; if the work exceeds one writer-day, split with a letter suffix (`RT57A`) and the next free trace id, record the addendum, and never renumber. |
| The shared gate's step 9 was thought to call `scripts/release-macos.sh` (RT87/RE9) before RE9 exists. | Resolved, not open: app assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh, so no gate step depends on RT87 and nothing is edited, skipped or `if:`-guarded. |
| SIGN-1 — the signed-peer integration path cannot run without an identity and a policy. | Resolved in PR #23 (Q4 fallback (a), hardened): the G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` exists at `~/traillens-signing` (public path only; no key material or secrets recorded), the policy requires every configured criterion to match and is documented above; a real signed-peer positive proof remains a golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket). |
| B-1 — the MCP tracker has no source bound (resolved by RD-18). | The recovered 128-entry Surface-keyed tracker with oldest-revision eviction and session scope is implemented from the committed fixture (`mcp/observation-state-bound.json`); no cap is invented and `mcp04` flips only on its green test. |
| Wire drift — a Rust type or a Swift-facing name leaks into the JSON. | `WireKeys` is the single mapping table, the golden is generated from `artifacts/kimicu-uds-protocol.json`, `uds29`/`uds20` fail on any drift, and no wire type denies unknown fields. |
