> Paste everything below the rule into the executing agent.

---

# RE5 — Control surfaces (Phase 5, milestone `M5`)

**Status.** DONE — RT48–RT58 landed; RT51 and RT53 fully landed; merged via PR #24 (squash `30b2c6d`; branch deleted).

You are the executing agent for **RE5 — Control surfaces**, the epic that turns the walking skeleton and the three tool planes into a complete, authenticated control plane. You own `cu-core::uds` (the invoke gate, request lifecycle, menu owners, approval policy, wire-key/`RpcId` goldens, admission bounds), `cu-macos::codesign` (same-uid peer, 32-byte audit token, SecCode policy), and `cu-service::{admin, mcp}` (the admin message tier and the MCP stdio front-end). You do **not** own the tool handlers, observation, screenshots, input, recording, update, shell routes or packaging.

**Why it matters.** Until this epic closes, no full client can use the product: an agent can call a tool but cannot cancel, honour a deadline, hand off a context menu, be admitted by signature, ask for approval, or reach the service through MCP. After it: an unsigned same-user client is rejected at accept; a signed app-identity client completes `hello`; a signed agent can `invoke` a tool but is refused every admin op; `cancel` and deadline expiry each complete a request exactly once; the MCP front-end performs the same tool call over UDS and exits on EOF.

**Pairing.** This prompt is the 1:1 execution pair of `docs/epic-task-sheets/RE5-control-surfaces.md`. Same epic, same `RT48`–`RT58`, same trace ids (`RFR-1`–`RFR-4`), same gate. If the two ever disagree, stop and report the drift; do not pick one silently.

**Mandates.** Writer: `tdd-rust-writer` for every task; PR fixes by `pr-fix-rust-writer`. Method: strict TDD, tests first. Coverage: 90% line **and** 90% branch, non-zero raw counts, never excluded, never lowered, never vacuous; the only exclusion is `src/main.rs`. Runtime: no async runtime. Oracle: the pinned KimiCU 0.7.10 binary plus the committed artifacts, never `main`. Deferral is not a status: an unresolved item is `BLOCKING:`.

---

## Read first (in order)

1. `docs/epic-task-sheets/RE5-control-surfaces.md` — the task sheet: 11 tasks, 43 owned parity rows (36 in §1 + 7 in §2), the exit conditions and the full `OPEN:`/`BLOCKING:` text.
2. `docs/PROJECTPLAN.md` — §2.1–§2.2 (`RE5` register and deliverables), §3 **Phase 5** (Entry/Prove/Exit), §4 **RE5** (`RT48`–`RT58`), §5.1–§5.3 (testing, merge gate, security), §5.6–§5.7 (standards, WBS check), §7.3–§7.4 (blocking/open decisions; plan status).
3. `docs/ARCHITECTURE.md` — §1.1 (RD register, especially RD-2, RD-4, RD-4A, RD-5A, RD-7, RD-11), §3 (containers and lifecycle), §4.1–§4.2 (crate rules, engine pipeline, admin tier), §4.4 (platform layer: the six traits and the security/installation seam `cu-macos` implements), §5.1 (wire contract), §6 Flows 1–2 (UDS and MCP tool calls), §7.1–§7.3 (trust model, no public inbound, deny floor), §9.2 (error/result taxonomy).
4. `docs/DESIGN.md` — §3.1–§3.5 (crate graph, target layout, source mapping, async boundary, feature flags and the RD-18 tracker link), §5.1–§5.4 (threads, invariants, cancellation/deadlines, backpressure), §6.1–§6.4 (framing, handshake, tool messages, admin messages), §6.6–§6.7 (versioning, serialization pitfalls), §7.1–§7.3 (error classes, typed outcomes, precedence), §8.2 (coverage/TDD/parity).
5. `docs/PARITY.md` — **Oracle pin**; **RFR register** (`RFR-1`–`RFR-4`); **§1 UDS control plane** (all 36 rows); **§2 MCP stdio front-end** (all 7 rows); **§Divergences** (`D-01`–`D-08`, `D-13`, `D-14`, `D-24`, `D-25`, including `D-07` — no MCP tool-call telemetry, RD-7 — and `D-08` — MCP front-end is a separate UDS client, RD-2/RD-4); **§Unverified register** (`U-01`–`U-11`; `U-01`/`U-02`/`U-03` retired, `U-04`/`U-05`/`U-06`/`U-09`/`U-11` closed in RE5, `U-07`/`U-10` retired); **§Blocking** (`B-1` resolved by RD-18); **§Gate summary**.
6. `docs/runbooks/protocol-compatibility.md` — the whole file: rules 1–12, §1.1–§1.7, §2 (compatible change list), §3 (artifact hashes), §4 (banned here), §5 (gotchas G-1…G-10), §6 (per-change checklist).
7. `docs/runbooks/local-development.md` — rules 1–9, §2 (state dir and `ANTON_CU_DATA_DIR`), the local test commands.
8. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.2–§2.3 (toolchain pins, `SIGN-1`), §3.1 (`ci.yml` jobs and the `Gate success` aggregator), §4.1–§4.3 (ordered gate commands, what each proves, trust), §5.2 (assembly and signing in `release.yml` `build-sign`, and the unsigned-override asserts), §9 (local gate, copied verbatim into the validation gate below), §11 (`SIGN-1`).
9. `docs/source-inventory.md` — `## Control plane` (lines 21–151: transport/framing, lifecycle, dispatch, capabilities/errors, peer/token/approval, admission, cancellation/deadline, pending registry, menu owners, service-handler entry), the `### Menu-owner tokens` source block (lines 499–512: `RuntimeMenuOwners` registry, `register`, `resolve`, close cleanup, and the `context_menu_owner:"create"` wire contract) and `## Tool engine` (lines 153–271: dispatch table, per-tool contracts, alias map, result contract).
10. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — §4 Control surfaces (lines 217–311: XPC removed, UDS, MCP, panel, permissions) and §5 Tool execution design (lines 340–397: one engine, admission, result contract).
11. `docs/KIMICU-HOW-IT-WORKS.md` — §3 (daemon startup and peer validation), §4 (wire protocol exact schema), §5 (MCP front-ends), §6 (tool execution path), §15 (security/privacy notes).
12. **Source-oracle files (exact paths, pinned):**
    - `artifacts/kimicu-uds-protocol.json` — SHA-256 `36245e3e83ed14057b7a4cbf00974dbcf906bf50a7b8a9678ff7dab442a0def9`.
    - `artifacts/tool-dispatch-table.json` — SHA-256 `e193c8433de9595cef9d40a8e559096d9113b5bee8106b4a4fcc8567d3e02ea9`.
    - `artifacts/tool-schemas.json` — SHA-256 `790f00a61ef1429a1976a10a84931a1ed98c4203e284741b804fd1de45310685`.
    - `artifacts/key-functions.txt` — SHA-256 `b21bafdc599d367664b4de9cded2ab60d869efe0f89870b866eb81c7f4d63183`.
    - `/Applications/KimiCU.app/Contents/MacOS/kimi-cu` — Mach-O arm64, SHA-256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`; read-only, not redistributed.
    - `docs/spikes/14-uds-probe.md` — the RT05 record with the `U-01`…`U-11` statuses. **Required; absent at 2026-12-11.**
13. **Source-oracle tests:** there are none. The source has no test suite, no golden transcript and no `REQUIREMENTS.md` (`PARITY.md` Oracle pin, "Evidence limit"; Gap 2). The oracle evidence is the captured fixtures, which you read as assertions, never regenerate from Rust:
    `fixtures/kimicu-0.7.10/manifest.json`;
    `fixtures/kimicu-0.7.10/uds/send-eagain-budget.json` (`U-01`);
    `fixtures/kimicu-0.7.10/uds/response-too-large.json` (`U-02`);
    `fixtures/kimicu-0.7.10/uds/hello-token-compare.json` (`U-03`);
    `fixtures/kimicu-0.7.10/uds/runtime-token-provenance.json` (`U-04`);
    `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json` (`U-05`);
    `fixtures/kimicu-0.7.10/uds/id-type-preservation.json` (`U-06`);
    `fixtures/kimicu-0.7.10/uds/peer-policy-seccode-errors.json` (`U-08`);
    `fixtures/kimicu-0.7.10/uds/approval-policy.json` (`U-09`);
    `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json` (`U-11`).
    If a named fixture is absent at the task that consumes it, stop that task with `BLOCKING: <U-id> fixture missing — <exact path> must be captured from the pin and hashed in manifest.json; do not guess the bytes`.
14. **Standards and rules:** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md`; `${HOME}/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md`; `${HOME}/.agents/rules/global-hard-rules.md`; `${HOME}/.agents/rules/coding-guidelines.md`. (The repo has no `AGENTS.md` at this revision — verified 2026-12-11; do not look for one.)
15. `docs/REVIEW-FINDINGS.md` — why `settings.get`/`settings.set` are part of the admin op set, and the doc-set dispositions that bound the decisions below.

### UI contract (read first)

These are the three canonical UI documents RE5 consumes — the `Referenced from` subset for this epic in `docs/PROJECTPLAN.md` §2.3. Read them beside the read-stack above before planning a task that produces or consumes shell state, a copy key or geometry. `RE11` keeps the cross-document references current, and the `scripts/check-docs.sh` check 4 it adds enforces them.

| Document | What it governs |
|---|---|
| `docs/ui/UI-DATA-MAP.md` | which service op feeds each control, what the shell stores and never writes, and how a typed service error becomes copy |
| `docs/ui/UI-BEHAVIOUR.md` | focus order, key equivalents, panel behaviour (§2.2: the panel is the menu — no `NSMenu`, no dropdown and no context menu), VoiceOver labels/values/hints and announcements |
| `docs/ui/UI-GAP-REGISTER.md` | the thirteen closed UI gaps, their decisions, and the §4 residuals and residual control gaps |

The other seven canonical documents belong to RE6–RE10; do not invent a control id, copy key or geometry value outside these three.

---

## Mission

**Outcome.** Ship the complete control plane: peer admission, approval, the full request lifecycle, menu-owner handoff, the frozen admin tier, the wire-key/`RpcId` goldens, and the MCP stdio front-end over the same UDS engine — every owned parity row `match` or `fixed`, every named gate test green in the default run.

**Deliverables, in order** (one entry per task; the full acceptance is in the sheet and in `PROJECTPLAN.md` §4):

1. **`RT48` — Invoke gate** (`RFR-2`). Acceptance: `uds08_envelope_and_message_types`, `uds15_invoke_gate_order` and `uds19_pending_and_logical_close` red first and green; the exact `recording_task_id must be a UUID` close; gate order asserted through which error wins; 257 queued jobs and 33 pending requests refused typed; ~25 ms lock slices observed.

   **UI contract:** the errors this task defines are the ones `docs/ui/UI-DATA-MAP.md` §6 maps to shell controls (`unauthorized`, `invalid_request`, `disconnected`) and §6.2 leaves without a dedicated transport control; do not invent one.

2. **`RT49` — Request lifecycle** (`RFR-2`). Acceptance: `uds14_cancel`, `uds17_deadline_expiry_once`, `uds18_interruption_json_line` red first and green; reply and deadline cannot both fire; a disconnect cancels pending with `disconnected`; the 79-byte expiry text and one interruption JSON line per request.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` §6 maps `deadline_exceeded` and `disconnected` to the acting control and the panel surface; the shell neither auto-retries nor shows a new control (§6.2).

3. **`RT50` — Menu-owner handoff** (`RFR-2`). Acceptance: `uds13_finish_cell`, `uds28_menu_owner_token` red first and green; the 72-character token and the `recording_task_id` adoption rule; `invalid_menu_owner` closes; no TTL and no capacity limit.

   **UI contract:** `docs/ui/UI-BEHAVIOUR.md` §2.1 fixes the shell's menu behaviour (the panel is the menu; there is no `NSMenu`, no dropdown and no context menu), so the handoff is service-side state, not a shell control.

4. **`RT51` — Peer gate and SecCode policy** (`RFR-3`). **Landed in the remediation PR #23.** Acceptance (landed state): `uds21_peer_signature_gate`, `uds22_peer_audit_token`, `uds23_peer_seccode_mapping` and `uds24_peer_policy_env` green; `uds23` is `fixed` and `U-08` retired; `cu-macos::codesign` is a safe wrapper over `ffi.rs` (getpeereid + getuid, 32-byte `LOCAL_PEERTOKEN` zeroed, every configured SecCode criterion must match, `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`, `require_peer_token` consumed on the absent-token path); the unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` feature or debug build), and the release binary carries neither string (`strings`/`nm` count 0, guarded by `scripts/release-macos.sh`); a rejected peer logs `rejected peer uid=<n>` or `rejected peer identity` and is closed with no reply. A golden-host signed-peer positive proof remains a documented ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket).

   **UI contract:** a peer-signature refusal reaches the shell as `unauthorized`, which `docs/ui/UI-DATA-MAP.md` §6 maps to the transport state and §6.2 says is not a registered control.

5. **`RT52` — Approval policy and dynamic capabilities** (`RFR-3`). Landed in RE5 RT52/RT57. Acceptance: `uds25_approval_policy` red first and green; the exempt set is resolved by the `U-09` fixture and D-25/RD-25 (on-by-default approval against the distinct 0600 `runtime.approval` secret; `get_window_state` requires the token; `U-09` closed); `uds12` capability keys exact.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` §6 maps `approval_required` as tool-tier only, and §1 records that the shell never holds an `approval_token`; do not add an approval control.

6. **`RT53` — Admin tier** (`RFR-2`). **Landed — dispatcher gate in PR #23 and the 11-op table in RE5 RT53.** Acceptance: `uds33_admin_messages` green; the admin tier gate (`peer_tier == Admin` at the `type:"admin"` boundary before op routing; refusal `error_code:"unauthorized"`), `preview.get` routing (`args.session_id` only; non-string → `invalid_request`), unknown op `invalid_request`, and top-level `session_id == authenticated session` landed in PR #23; the 11-op handler table and `status.get` honest fields landed in RE5 RT53; a tool-tier peer refused every op; `status.get` reports runtime status and permissions from the existing seams while desktop access, agents, recording and update return honest typed `unknown`/`idle`/`unavailable` until RE6/RE7/RE8/RE9 land them; `admin_version:1` stable.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` §2 is the op-to-control table for these 17 ops, `docs/ui/UI-BEHAVIOUR.md` §6.3 owns the update and recording state announcements, and `docs/ui/UI-GAP-REGISTER.md` records the 11→17 op decision.

7. **`RT54` — MCP stdio front-end** (`RFR-4`). Acceptance: `mcp01_line_delimited_jsonrpc`, `mcp02_twenty_one_tool_surface`, `mcp03_tool_vs_transport_error`, `mcp07_mcp_over_uds` red first and green; no engine in-process; a crashed front-end loses only its own session; the 180 s default is supplied by the front-end.
8. **`RT55` — MCP observation-state tracker** (`RFR-4`). Acceptance: `mcp04_observation_state_bound` red first and green; memory bounded under repeated observations at the fixture's bound; implement the recovered 128-entry Surface-keyed tracker with oldest-revision eviction and session scope (RD-18; `docs/DESIGN.md` §3.5 RD-18 tracker link; `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`) — never guess a different cap.
9. **`RT56` — Wire-key and `id` golden** (`RFR-2`). Acceptance: `uds29_wire_key_naming`, `uds20_rpc_id_type_preservation` red first and green; numeric id stays numeric and JSON null is echoed; the golden is generated from `artifacts/kimicu-uds-protocol.json`.

   **UI contract:** `docs/ui/UI-DATA-MAP.md` §1 fixes the admin envelope the shell parses and the `id` echo; use the wire names the map cites, never a Swift-side alias.

10. **`RT57` — UDS conformance suite** (`RFR-1`). **Landed** — all 36 §1 rows green in the default run; every `fixed` row cites its D-entry and RD; a row that cannot be pinned blocks the phase; no `#[ignore]` or filter; `uds30` proves no Mach/NSXPC surface and `uds31` proves no service telemetry. `uds21`–`uds24` landed in PR #23 (`uds23` `fixed`, `U-08` retired; peer policy resolved, unsigned override absent from release); the remaining owned `uds` rows, the 11-op admin table and the `U-04`/`U-05`/`U-06`/`U-09` closures landed in RE5 RT57.

    **UI contract:** `docs/ui/UI-GAP-REGISTER.md` §4 `RC-01` decides the transport state (reconnect is reopening the panel), and `docs/ui/UI-DATA-MAP.md` §6.2 exposes no transport control; the conformance suite must not require one.

11. **`RT58` — MCP conformance suite** (`RFR-4`). **Landed** — all seven rows green; stdout carries protocol output only; `mcp06_no_tool_call_telemetry` proves no event is emitted; `mcp05` proves the four recording tool names and consent-before-start at the front-end tier (option (a); RT86 extends it end-to-end); `mcp04_observation_state_bound` closes `U-11` (RD-18).

    **UI contract:** `docs/ui/UI-DATA-MAP.md` §2 records `recording.start` as host-only with no UI control, and `docs/ui/UI-GAP-REGISTER.md` `G-12` forbids a `start-recording` id; the front-end surface must not mint one.

**Epic exit.** `uds01`–`uds36` and `mcp01`–`mcp07` green (`match`/`fixed`); every `fixed` row cites its D-entry and RD; signed acceptance (injected `PeerProbe`), unsigned rejection and the 32-byte audit-token read proven, with the unsigned override excluded from release (`ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` or debug); `strings`/`nm` count 0, guarded by `scripts/release-macos.sh`, `CI-AND-RELEASE.md` §5.2); the 11 XPC-replacement admin ops (of the 17-op frozen table) reachable only from the app identity (the tier gate, `preview.get` routing, session validation and error codes landed in PR #23; the 11-op handler table and `status.get` honest fields landed in RE5 RT53); `cancel`/deadline/disconnect complete exactly once with one interruption line; coverage ≥90/90 with non-zero counts; `Gate success` green; no owned row `unverified`; no `TODO`, `todo!()` or `#[ignore]`; a real signed-peer positive proof remains a documented golden-host ENTRY limitation.

**Entry condition.** Phase 1–4 Exit green; `docs/spikes/14-uds-probe.md` (RT05) present with the token, deadline and approval facts and `U-01`…`U-11` statuses (`U-01`/`U-03` resolved by their 2026-12-13 fixtures; `U-02` retired by RT11A; `U-08` retired by PR #23; `U-11` fixture captured 2026-12-14); the fixtures in item 13 committed and hashed; the peer policy is resolved (Q4 fallback (a), hardened; RT51 landed in PR #23: all configured SecCode criteria must match, default app identity team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`, unsigned override absent from release), and a real signed-peer positive proof on the golden host (G2 identity `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`; public path only, no key material or secrets recorded) remains a documented golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket); `Gate success` the only required context. If any is missing, stop with the matching `BLOCKING:` line from §2 of the sheet — do not start RT48 behind an unresolved governing probe.

---

## Rules of engagement

**Plan mode first.** Before any code, write a plan (no edits) that lists, per task: the files to add/change, the exact failing test names, the fixture(s) read, the gate command, and the serial order. Include the three compile units (`cu-core`, `cu-macos`, `cu-service`) and which writer holds which at each step. The plan must not add, drop, split, merge, rename or renumber a task or an id. Exit plan mode only after the plan is approved.

**Topic branch.** `topic/re5-control-surfaces`, cut from `main` after `Gate success` is green. One PR for the epic; squash-merge; delete the branch; never commit to `main`.

**Per-task writer and serial writes.** Each task carries `Agent: tdd-rust-writer`. One writer at a time within a compile unit (`cu-core`, `cu-macos`, `cu-service`); parallel only across disjoint units and only when no shared test-selector file is edited twice. The `hello` reply is RE1's file and RT52 extends it; `conn` is RE1's file and RT48 extends its logical close; coordinate, do not fork.

**Decisions you must not guess.** The sheet's §12 carries the full text; these are binding at the task that consumes them:

| Task | Form | Decision / fallback |
|---|---|---|
| RT48, RT54, RT55, RT58 | RESOLVED module placement — option (a) | The gate/lifecycle stays in `cu-core::uds` and the MCP front-end is `cu-service::mcp`; `PARITY.md` §2 cells are corrected to `cu-service/src/mcp/*.rs`, and the §1 `cu-core/src/uds/{frame,conn,response}.rs` cells already match the layout and are unchanged. |
| RT49 | RESOLVED U-05 / Q5 — D-24 / RD-24 | `invoke` requires a positive `deadline_ms`; the service never supplies a default; the MCP front-end supplies 180 s (R-16, `DESIGN.md` Q5, runbook rule 4, gotcha G-4). `fixtures/kimicu-0.7.10/uds/invoke-deadline-default.json` records the source accepting an absent deadline; `uds16` is `fixed` under D-24/RD-24 and `U-05` is closed. |
| RT51 | RESOLVED peer policy (Q4 fallback (a), hardened) | Landed in PR #23: `cu-macos::codesign` safe wrapper over `ffi.rs` (RS-7); getpeereid + getuid; 32-byte `LOCAL_PEERTOKEN` zeroed; every configured SecCode criterion must match; `SecStaticCodeCheckValidity` + `kSecCSRequirementInformation`; `require_peer_token` on the absent-token path; default app identity team `XYXZZT45G4` + bundle `io.github.mbuckaway.anton-cu`; `uds21`–`uds24` green, `uds23` `fixed`, `U-08` retired; unsigned override requires `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` AND (`dev-allow-unsigned` feature or debug build), release binary carries neither string (`strings`/`nm` count 0); reject logs `rejected peer uid=<n>` / `rejected peer identity` and closes with no reply. A real signed-peer positive proof remains a documented golden-host ENTRY limitation (`uds21`/`uds23` use injected `PeerProbe` identities plus real unsigned rejection/override on the socket). |
| RT52 | RESOLVED U-09 / Q14 — D-25 / RD-25 | The source fixture `fixtures/kimicu-0.7.10/uds/approval-policy.json` records `requires_approval_token=false` and the exempt set `list_apps`/`get_app_state`; the target tightens this deliberately: approval is on by default against the distinct 0600 `runtime.approval` secret, `get_window_state` requires the token, and `uds25` is `fixed` under D-25/RD-25 (`U-09` closed). |
| RT53 | Admin op set | Resolved: 17 ops total, 11 in this epic. Freeze and route the 11 XPC-replacement ops (`uds33`, `D-14`, runbook §1.4): `status.get`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`, `preview.get`, `recording.start`, `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare`. `settings.get`/`settings.set` are additive ops (`ARCHITECTURE.md` §4.2, `DESIGN.md` §6.4, runbook §2) that land with RT66; the four `mcp.safari.*` ops land with RT107–RT115 (RD-15, RD-16). 11 + 2 + 4 = 17. `preview.get`/`recording.*`/`update.*` semantics stay with RT34/RT75–RT82/RT93. Do not implement another epic's handler in RT53. |
| RT55 | B-1 resolved (RD-18) | Implement the recovered 128-entry Surface-keyed tracker with oldest-revision eviction and session scope (`docs/DESIGN.md` §3.5 RD-18 tracker link; `fixtures/kimicu-0.7.10/mcp/observation-state-bound.json`); do not invent a different cap. |
| RT57 | RESOLVED `uds27` sequencing — option (a) | The 15 s watchdog, rebind backoff and status vocabulary landed with RT57 in RE5 and `uds27_watchdog_rebind_status` is green; RE7 RT70 owns only the launch-agent/lifecycle integration re-proof (RE7 acceptance corrected). Never delete the row or leave it unresolved. |
| RT57 | fixture-verifier path | The canonical name is `scripts/fixtures-verify.sh` (RT07/Phase 0 Exit; `PARITY.md` §Capture). Run it; never create or reference a second name, and never skip the verifier. |
| RT58 | RESOLVED mcp05 scheduling — option (a) | RT86 (RE8) implements the recording tools. `mcp05`'s front-end half is proven here against a fake UDS service (four frozen names, `elicitation/create` before any start is forwarded, denial forwards nothing) and is green; RT86 extends the same selector end-to-end. The `PARITY.md` §2 row records the front-end half and the RT86 extension. |
| Validation | gate count-assert | The gate uses the canonical `jq -e '[."rust-suites"[].testcases | length] | add > 0'` (verified with `jq 1.7.1`). `docs/CI-AND-RELEASE.md` §4.1 and §9 already carry it and are not edited. An earlier RE5 draft's malformed doubly-indexed form is gone from this prompt and its sheet; never delete the assert. |

**`OPEN:` handling.** Pick the option the source behaviour and repo constraints imply, record the choice plus evidence in the PR body, and update any changed contract in the same PR. An `OPEN:` is never closed by silence. **`BLOCKING:` handling.** Stop the epic, leave the branch green at the last completed task, and report the blocker; never guess, stub, or park it as "later".

**Do not invent APIs.** Mirror the source names and semantics exactly: snake_case wire keys; the 21 tool names; the eight error codes (`unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`, `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`) plus `response_too_large`; the 14 capability keys; the 17 admin op names; `hello`, `invoke`, `cancel`, `finish_cell`, `admin`; `event_stream_start`/`_status`/`_stop`/`_start_task`; `elicitation/create`. No `serde(deny_unknown_fields)` on a wire type; unknown fields are ignored on read and never invented on write; the `id` is echoed exactly, including JSON null.

**Ids and change control.** Never renumber. A needed extra task takes a letter suffix (`RT57A`) with the next free trace id, an addendum in the sheet and the plan, and no existing id changed. A correction to `PROJECTPLAN.md`, `PARITY.md`, `ARCHITECTURE.md` or `docs/runbooks/protocol-compatibility.md` prompted by an `OPEN:` lands in this PR; deferral is not a status.

**Scope guards.** No tool-schema, alias, tag-order or 21-name change; no observation/capture/input handler; no recording, update, shell-route or packaging code; no protocol version, capability, error code or admin op outside the frozen set; no edit to `deny.toml`, the coverage floor, the gate order or the required-context list.

---

## Development standards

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

**Edition and unsafe.** Rust 2024; `#![forbid(unsafe_code)]` in `cu-core`/`cu-service`; `cu-macos::codesign` is the only new `unsafe` surface, with a `SAFETY:` comment on every block naming the OS contract (`getpeereid`, `getsockopt(SOL_LOCAL, LOCAL_PEERTOKEN)`, `SecCode*`) and the crate lint `#![deny(unsafe_op_in_unsafe_fn)]`.

**Errors.** Typed classes in `cu-core::error` per `DESIGN.md` §7.1; the eight frozen codes plus `response_too_large`; `error`/`error_code` promoted only when `String`; unknown codes map to `invalid_request` for client control flow while the raw code is surfaced; no error frame to an unauthenticated peer; every error string is bytes from a fixture or its `PARITY.md` row.

**Async boundary.** Threads only: accept + 15 s watchdog, one reader per connection, one engine worker with the bounded queue, one timer thread, one blocking MCP stdio loop. Platform callbacks resolve channels; no engine code on a callback thread; no thread holds the gate while waiting on a socket write or platform callback.

**Dependencies and rejected crates.** First use adds the resolved version to the crate manifest and `Cargo.lock` in the same PR; `--locked` everywhere; promote to workspace deps only on the second use. Rejected, repeated in full: tokio, async-std, smol (async runtime); hyper, axum, actix-web, tower, warp (HTTP); any telemetry, analytics or crash-reporting crate; any Sparkle-style or background updater; any XPC/NSXPC binding; any crate that opens a TCP/UDP listener or a second protocol stack.

**Clocks, crypto, security.** Deadlines and pending lifetimes use the injected monotonic clock (`cu-core::clock`); no wall clock in those paths; tests inject the clock. Token compare is `secure_eq`, constant time and length-safe; the token is never logged, echoed, placed in a reply or committed in a fixture; the 32-byte audit-token buffer is zeroed. No new cryptography; the token is a 36-byte UUID compared byte-wise. Same-uid peer, audit token, SecCode policy; the unsigned override is compiled out of release; no telemetry; no TCP; no Mach service.

**Test placement, naming and copyright.** Unit tests in-module under `#[cfg(test)]` with `mockall` `#[automock]` doubles; functional tests in `crates/cu-service/tests/` where the real UDS server and client live, in a temp state dir via `ANTON_CU_DATA_DIR` (never `~/Library/Application Support/AntonCU/`); integration tests on the golden host with real peers. Test names are exactly the `udsNN_*`/`mcpNN_*` selectors in `PARITY.md`. Every new file carries the SPDX/copyright header from `CODINGSTANDARDS-COPYRIGHT.md`.

---

## Validation gate

Run the shared gate exactly as below — copied command-for-command from `docs/CI-AND-RELEASE.md` §9 — then the RE5 assertions. **All must exit 0.**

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

**Count-assert note.** The `jq` expression on the `cargo nextest list` line above is the canonical `jq -e '[."rust-suites"[].testcases | length] | add > 0'` (`jq 1.7.1`, verified 2026-12-11). An earlier RE5 draft carried a doubly-indexed form that `jq` rejects; it is gone from this prompt and its sheet. `docs/CI-AND-RELEASE.md` §4.1 and §9 already carry the canonical form — do not edit them for this, and never delete the assert.

**RE5 assertions (each must exit 0):**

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

The `uds::`/`mcp::` filters must show every row in `PARITY.md` §1–§2 and no `#[ignore]`. App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh, so no step depends on RT87 and nothing is edited, skipped or `if:`-guarded. Report the local transcript, the `Gate success` run id, the nextest count and the two coverage percentages with raw counts in the PR body.

---

## Definition of done

- All 11 tasks are done, each with its named test in the default gate and green, its acceptance satisfied, its trace id and writer present — or the epic stopped on a named `BLOCKING:`, leaving the branch green at the last completed task, the remaining tasks named, and no gate, acceptance criterion or `BLOCKING:` line weakened.
- Every parity row this epic owns reads `match` or `fixed` — all 36 `PARITY.md` §1 rows and all 7 in §2 (43 total) — and each flipped row cites its fixture and gate test; every `fixed` row cites its D-entry and RD (`D-01`–`D-06`, `D-13`, `D-14`, `D-24`, `D-25`).
- **Row ownership.** `uds26` (`fixed`, D-03) and `uds32` (`fixed`, D-06) already landed and are green, and RE7 RT70/RT72 re-run them as regression rather than re-flipping them; `uds27` also landed in RE5 RT57 and RE7 RT70 owns only the launch-agent/lifecycle integration re-proof of it. `ui12` is a non-§1 UI row that stays with RE7. RE5 flips all 36 §1 rows plus all seven §2 rows.
- `U-04`, `U-05`, `U-06`, `U-09` and `U-11` are closed by their named fixtures (`U-01`/`U-03` are retired by their capture tests, `U-02` by RT11A, `U-08` by the PR #23 remediation, `U-07`/`U-10` by `D-13`/RD-2 and RD-5A; `uds05`/`uds06`/`uds10` are `match` and `uds23` is `fixed`), or the phase is blocked by the named `BLOCKING:` and the branch is green at the last completed task; no owned row is `mismatch` or unresolved.
- Coverage is ≥90% line and ≥90% branch with non-zero raw counts; the only exclusion is `src/main.rs`; `Gate success` is green.
- The crate README for `cu-core`/`cu-macos`/`cu-service` records the modules and tests this epic added.
- No `BLOCKING:` remains open; no `todo!()`, `TODO`, `#[ignore]`, skipped gate step, TCP/Mach/telemetry surface, or token in a log, fixture or error string exists in the diff.
- Every `OPEN:` has a chosen option, the evidence, and the same-PR contract correction recorded in the PR body.

---

## Finish

Hand back, in one message:

1. The branch `topic/re5-control-surfaces` and the PR link.
2. The pinned toolchain: `rustc 1.100.0`, edition 2024, MSRV from `[workspace.package] rust-version`, branch coverage on `nightly-2026-12-01`; macOS 14+ arm64.
3. The stable seams you landed: wire keys, error codes, capability keys, admin op names, menu-token shape, MCP line framing, and the module paths after the placement `OPEN:` was resolved.
4. The parity evidence: each owned row's status with its fixture and gate test; the peer evidence (signed acceptance, unsigned rejection, and the source-level override exclusion — the release-binary scan is RE9's release gate); the coverage percentages and raw counts; the `Gate success` run id.
5. Every `OPEN:` decision with its evidence and the document corrected.
6. If stopped: the exact `BLOCKING:` line, the last green commit, and the branch left green at the last completed task — never a guessed implementation.
