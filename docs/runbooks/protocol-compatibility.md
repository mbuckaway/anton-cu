# Protocol compatibility — `ANTON-CU-UDS-1`

**Status:** Current. The protocol is design-frozen in `DESIGN.md` §4.2 and §6 and implemented in
`crates/cu-core::uds` and `crates/cu-service`: framing, `hello`, `invoke`, `cancel`, `finish_cell`,
the additive `admin` tier (16 frozen ops), the 21-tool catalog (20 active tools in the release build;
`debug_tap` only under the `debug-tap` feature), the 14 capabilities, the five message types, the
update error codes, `settings.get`/`settings.set`, the four recording MCP tools, and the eight `fixtures/conformance/` client vectors (RE12 RT170). RE1–RE11 are merged to `main` (RE5 control surfaces, RE6
app/onboarding, RE7 lifecycle, RE8 record/replay, RE9 distribution/update via PR #31, squash `68391f9`; RE10 parity closure via PR #33, squash `e6e56aa`; RE11 UI contract conformance via PR #35, squash
`240b4ab`), and RE12 is in progress (`RT148`–`RT163` DONE; `RT160` and `RT164`–`RT171` DONE in the closeout PR; `RT161` is closed as superseded by the 2026-12-31 zero-FDA Safari setup design and `RT162` remains owner-run copy-only verification, no longer on the product path). The admin set drops `mcp.safari.enable` (2026-12-31) and the Safari error codes `webdriver_plist_denied` and `safari_restart_required` are removed. Field-by-field shapes and the
`match`/`fixed` disposition of every wire element are owned by `PARITY.md`; this runbook owns
the **compatibility rules** and the pin. **Updated 2027-01-01 (`topic/permission-guide`, uncommitted
working tree; not merged and not released):** the `anton-cu` tool client gained per-tool kebab-case
subcommands mirroring the MCP tool names (24 in the release build: 20 invoke + 4 recording; 25 with
`--features cu-service/debug-tap`), a `session` loop over one persistent UDS connection, global
`--deadline-ms`/`--attachment-dir`/`--json` flags, and recording consent via a TTY prompt or
`--consent`; MCP `tools/call` results are the MCP `CallToolResult` envelope — one `content` `text`
block holding the tool payload JSON (attachments included in that payload, including `data_base64`
when the UDS reply returns attachments) and `isError` true for a failed tool payload — so an MCP
host renders the result; `get_app_state` reports `screenshot: W×H px` (§1.6, §1.7, §1.9).
`scripts/uds-probe.sh` defaults to `~/Library/Application Support/AntonCU/runtime.sock` and
`ANTON-CU-UDS-1`.

**Decides:** RD-2 (one authenticated UDS control plane, no NSXPC — a deliberate `fixed` divergence),
RD-4 (capability in the service, front-ends orchestrate), RD-5 (observation contract), RD-7 (loopback
only), RD-11 (identifiers). Where `DESIGN.md` §2 (the port disposition) and §3.2 (the target
layout) still describe the original's XPC/Mach services, RD-2 wins; `ARCHITECTURE.md` carries the
correction.

**Applies to:** `crates/cu-service` (the server), the MCP stdio front-end (`anton-cu mcp`, whose
`tools/list` advertises the observation tools and the four recording tools; the recording tools are
implemented in `cu-service::mcp::recording` and appended by `mcp::server::tools_list`), the
`anton-cu` tool client and `anton-cu session` loop (§1.9), the SwiftUI shell's UDS client, and any
third-party same-user agent that speaks the protocol directly.

**Companions:** `DESIGN.md` §4.2 and §6 (the frozen data contract), `PARITY.md` (the wire matrix
and the oracle pin), `docs/CI-AND-RELEASE.md` §4 step 10 (registry drift) and §4 step 4 (the suite that
pins the fixtures), `docs/runbooks/local-development.md`, `docs/runbooks/permissions-and-tcc.md`,
`fixtures/kimicu-0.7.10/manifest.json`.

**Machine-backed pins:** protocol name `ANTON-CU-UDS-1`, `version` `1`
(`crates/cu-service/src/dispatch.rs` `PROTOCOL`/`VERSION`, `uds.rs`); 21 tool names
(`artifacts/tool-schemas.json` sha256
`790f00a61ef1429a1976a10a84931a1ed98c4203e284741b804fd1de45310685`; `crates/cu-core/src/tools/registry.rs`
`TAG_ORDER` / `RELEASE_TAG_ORDER`); dispatch table (`artifacts/tool-dispatch-table.json` sha256
`e193c8433de9595cef9d40a8e559096d9113b5bee8106b4a4fcc8567d3e02ea9`, tag 21 sentinel `0x15`);
protocol artifact (`artifacts/kimicu-uds-protocol.json` sha256
`36245e3e83ed14057b7a4cbf00974dbcf906bf50a7b8a9678ff7dab442a0def9`, 6,013 bytes); oracle pin KimiCU
0.7.10 binary sha256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, repo pin
`f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca` (`fixtures/kimicu-0.7.10/manifest.json`); 14 capability
keys (`crates/cu-core/src/uds/json/wire_keys_golden.rs` `CAPABILITY_KEYS`); eight frozen protocol
error codes (`crates/cu-core/src/uds/dispatch.rs` `ERROR_CODES`); 16 admin ops
(`crates/cu-service/src/admin.rs` `FROZEN_ADMIN_OPS`, 11 + 5); recording tools
(`crates/cu-service/src/mcp/recording.rs` `TOOL_NAMES`); update error codes
(`crates/cu-core/src/update/mod.rs` `UpdateError::error_code`). Verify the pin with
`shasum -a 256 artifacts/kimicu-uds-protocol.json artifacts/tool-schemas.json
artifacts/tool-dispatch-table.json artifacts/key-functions.txt` and `bash scripts/fixtures-verify.sh`;
the commit check is `git merge-base --is-ancestor
f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD`.

---

## The rules, up front

1. **The protocol name is a constant and `version` is `1`.** `ANTON-CU-UDS-1`, version `1`. A client
   sends the name and the versions it understands; the server replies with the one it selected. There
   is no silent downgrade: a client that does not know the selected version closes the connection.
   `version` stays `1` while fields are additive; a breaking change takes a **new protocol name**
   (`DESIGN.md` §6.6; `ARCHITECTURE.md` §9.5).
2. **The frame is `u32` little-endian body length + UTF-8 JSON body. No tag byte, no other header, no
   newline framing on the UDS.** The body is one JSON object.
3. **The body cap is 8 MiB (`8388608`).** An oversized declared length closes the connection. An
   oversized *reply* is re-encoded as `{ok:false, error_code:"response_too_large"}`; if it is still
   oversized, the connection closes. The receive buffer is 64 KiB per readiness event; the cap is not
   a buffer size.
4. **`invoke` requires a positive `deadline_ms`.** Absent, zero, or negative is `invalid_request`. A
   default deadline belongs to the higher-level context entry point, never to `invoke`.
5. **The request id is unique per connection while in flight.** A duplicate in-flight id is
   `duplicate_request`; an unknown id on cancellation or reply is `request_not_found`. The `id` is
   echoed exactly as received (including JSON null), never re-typed.
6. **The version-1 error-code vocabulary is the one in `DESIGN.md` §7.1 plus the typed domain
   codes.** Transport: `response_too_large` (and a silent close for an over-cap request). Protocol and
   authentication: the eight frozen codes (`unauthorized`, `invalid_request`, `invalid_menu_owner`,
   `duplicate_request`, `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`)
   plus `desktop_access_denied`. Tool-level: `stale_window`, `native_sheet_guard`, `ax_window_move`,
   `unverifiable`. There are no Safari error codes: Safari automation has no service write path
   (`mcp.safari.enable` and `webdriver_plist_denied`/`safari_restart_required` are removed) and
   setup is manual UI guidance; `mcp.safari.check` returns a probe state
   (`not_verified`/`disabled`/`enabled`/`unknown`), not a typed error (`ARCHITECTURE.md` RD-16).
   Recording: `session_busy`,
   `invalid_session`, `consent_required`, `write_failure`, `limit_expired`, `journal_cap`,
   `traversal`; the MCP recording front-end returns the tool error `consent_denied` when consent is
   declined or unanswered. Update: `update_signature_mismatch`, `update_checksum_mismatch`,
   `update_download_failed`, `update_staging_failed`, `update_apply_failed`,
   `update_schema_unreadable`, `update_blocked_recording`, `update_blocked_operation`,
   `update_not_prepared` (result-envelope `error_code` values on `update.check` / `update.prepare`,
   and the one-line `{"ok":false,"error_code":"..."}` result of the `anton-cu update` helper). The
   observed oracle catalogue is incomplete (`PARITY.md` U-19); the target may add a code only by rule
   7, and a client maps an unknown code to `invalid_request` for control flow while surfacing the raw
   code.
7. **Compatible change:** add an optional field; add a capability key; add an admin op; add an error
   code; add a tool only by a protocol decision (`DESIGN.md` §6.6). Clients must map an unknown error
   code to `invalid_request` for control flow and surface the raw code in diagnostics.
   **Incompatible change:** rename or remove a key, add a required field, change the framing, change
   the meaning of an existing code, capability, tool name, or result key. That takes a **new protocol
   name**, negotiated, never a silent edit under version 1.
8. **Unknown fields are ignored on read, and never invented on write.** The wire types do not use
   `deny_unknown_fields`; strict decoding is a compatibility break.
9. **The token is required and compared in constant time.** The socket and the token file are `0600`.
   The token is never logged, never echoed, never placed in an error message.
10. **The target is stricter than the oracle on peer identity.** Signed peers must match the allowed
    team/bundle identity; unsigned same-user peers are rejected unless the explicit developer override
    is on. The 2026-12-13 probe of KimiCU 0.7.10 admitted an unsigned same-user client on the token
    gate (`requires_approval_token:false`) — that is a `fixed` parity row, not a behaviour to copy.
    The admin tier is stricter still: only app-identity peers.
11. **Loopback is the only transport.** No TCP listener, no wildcard bind, no LAN discovery. The
    socket is the per-user UDS at `…/AntonCU/runtime.sock`.
12. **The stable surfaces are pinned by the committed artifacts, not by prose.** A change that touches
    the wire reaches a `PARITY.md` row and a gate test in the same PR.

## How to use this file

| You need to… | Read |
|---|---|
| Add a tool | §1, §2 (rule 7), and the checklist |
| Add or change a field | §1 (rules 7–8), §2 |
| Change an error code | §1 (rule 6), §2 |
| Change a budget (nodes, depth, bytes, TTL) | §1 (rule 12), §2, §3 |
| Re-pin the oracle or a contract artifact | §3, §4 |
| Diagnose a handshake failure | §5 gotchas |
| Decide whether a change is compatible | §1 rule 7; if it is not on the compatible list, it needs a new protocol name |

## 1. The wire contract (version 1)

Field-by-field shapes live in `DESIGN.md` §6 and `PARITY.md`. The invariants below are the parts a
compatibility review must check on every change.

### 1.1 Transport and framing

| Property | Value | Source |
|---|---|---|
| Transport | same-user Unix-domain socket, `0600` | `DESIGN.md` §6.1; `ARCHITECTURE.md` §5 |
| Socket path | `~/Library/Application Support/AntonCU/runtime.sock` | `DESIGN.md` §6.1 |
| Token | `~/Library/Application Support/AntonCU/runtime.token`, `0600`, constant-time compare | `ARCHITECTURE.md` §5, §7 |
| Approval secret | `~/Library/Application Support/AntonCU/runtime.approval`, `0600`, distinct from the token, constant-time compare; required on non-exempt tools when `requires_approval_token` is true (default) | `DESIGN.md` §6.3; `crates/cu-core/src/uds/approval.rs` |
| Header | 4-byte little-endian body length | `DESIGN.md` §6.1 |
| Body | one JSON object, UTF-8, snake_case keys | `DESIGN.md` §6.1 |
| Receive chunk | 65,536 bytes per readiness event | oracle `framing.recvChunkBytes` |
| Body cap | 8,388,608 bytes; an oversize request closes with no error frame | `DESIGN.md` §6.1 |
| Oversize reply | re-encode as `{ok:false, error_code:"response_too_large"}`; still oversize closes | `DESIGN.md` §6.1 |
| Send behaviour | non-blocking; `EAGAIN` retried at 10 ms for about 2 s, then drop | `DESIGN.md` §6.1 |
| Tag byte | **none** | `DESIGN.md` §6.1 |

### 1.2 Handshake (`hello`)

- Request fields: `type:"hello"`, optional `id`, `protocol:"ANTON-CU-UDS-1"`, `versions:[1]`, `token`,
  optional `observation_context` (UUID; a fresh UUID is minted when absent), `recording_task_id`
  (UUID), `context_menu_owner` (`"create"` mints a 72-character owner token; an existing token is
  adopted only when `observation_context` and `recording_task_id` match), and `client_name` (trimmed;
  blank/absent becomes `"unknown"`, stored on the session and not echoed).
- Reply fields: `id`, `ok:true`, `protocol`, `version:1`, `runtime_version`, `session_id`,
  `observation_context`, `methods` (20 names by default / 21 with the `debug-tap` feature; release
  list omits `debug_tap`), `capabilities` (14 keys), an optional `context_menu_owner`, an optional
  `service_identity` (lowercase hex SHA-256 of the running executable).
- Server gates, in order: `protocol` equals `ANTON-CU-UDS-1` → `versions` contains `1` → `token`
  constant-time match. All three failures share the single `unauthorized` refusal
  (`invalid runtime protocol, version, or token`). Then the optional `observation_context` and
  `recording_task_id` must be UUIDs and a bad `context_menu_owner` is `invalid_menu_owner`; a second
  `hello` on an authenticated connection is `invalid_request` and closes. A non-`hello` message before
  a successful handshake is refused and closes.
- Client gates on the reply, in order: `ok == true` → protocol equals `ANTON-CU-UDS-1` → version `1` →
  non-empty `session_id` → non-empty `runtime_version` → `observation_context` is a UUID when present
  → the negotiated capabilities include `observation_contexts`, `snapshot_binding` and
  `supports_cancellation`. A failed gate closes the connection; a partial handshake never becomes an
  authenticated session.

The eight derived client conformance vectors under `fixtures/conformance/` (`hello`, `invoke`, `cancel`
request and reply shapes; each file names its `derived_from` sources, see `fixtures/conformance/README.md`)
are round-tripped through the production frame codec, JSON parser, message classifier and result
envelope by the functional test `conformance_vectors_round_trip`
(`crates/cu-core/tests/functional/conformance.rs`, RE12 `RT170`), which asserts the request
classification, `id`-type preservation and reply-envelope rules above.

### 1.3 Capabilities

Negotiated per connection, advertised by the server, gated by clients. The 14 frozen keys
(`DESIGN.md` §6.2): `state_diff`, `attachments`, `moves_real_pointer` (always false),
`observation_contexts`, `snapshot_binding`, `foreground_fallback_supported`, `supports_cancellation`,
`requires_approval_token`, `supports_audio_recording` (always false), `supports_window_objects`,
`supports_app_policy` (always false), `supports_plain_text_paste`, `supports_rich_paste`,
`context_menu_handoff`. A client that sees a capability absent must behave as if the feature is
unavailable — it never assumes it and never retries until the server "catches up". Unknown capability
keys are ignored.

Adding a capability key is compatible. Changing the meaning of an existing key, or making a previously
optional capability mandatory, requires a new protocol name.

### 1.4 Methods

Five version-1 message types: the four source types `hello`, `finish_cell`, `cancel`, `invoke`
(`crates/cu-core/src/uds/dispatch.rs` `SOURCE_MESSAGE_TYPES`) plus the additive `admin` message
(`D-14`, `RD-4A`; the target adds it without changing the source types).

- The 21 tool names are frozen by `artifacts/tool-schemas.json` and dispatched per
  `artifacts/tool-dispatch-table.json`. The active release list has 20 names; `debug_tap` is present
  only when the `debug-tap` Cargo feature is on (RD-19/D-22; `crates/cu-core/src/tools/registry.rs`
  `TAG_ORDER` / `RELEASE_TAG_ORDER`). `invoke` requires a non-empty `request_id`, a matching
  `session_id`, a positive `deadline_ms`, and a `method` in the active set; arguments are re-encoded
  through the tool schema. An unknown method is `invalid_request`; the server never guesses a
  near-match. The gate order is an invoked `request_id` → session match → method membership →
  duplicate guard → approval → positive `deadline_ms` → `arguments` object → pending registration.
- Approval: `requires_approval_token` defaults to true (D-25/RD-25). When true, `list_apps` and
  `get_app_state` are exempt; every other tool, including `get_window_state`, requires the distinct
  approval secret from `runtime.approval` (0600, not the runtime token), compared in constant time.
  Failure is `approval_required`.
- `cancel` requires a matching `request_id` and `session_id`; a hit replies `cancelled`, an unknown id
  is `request_not_found`.
- `finish_cell` requires a live, open menu-owner input session and no in-flight request; the other
  combinations are `invalid_menu_owner` or `invalid_request`.
- `admin` carries `type:"admin"`, `admin_version: 1`, `op`, `id`, `session_id`, `args`, and reuses the
  result envelope. The op set is frozen (`ARCHITECTURE.md` §4.2, 16 ops: 11 + 5): `status.get`,
  `settings.get`, `settings.set`, `permissions.ensure`, `permissions.guide`, `desktop_access.set`,
  `preview.get`, `mcp.safari.get`, `mcp.safari.set`, `mcp.safari.check`, `recording.start`,
  `recording.stop`, `recording.discard`, `recording.status`, `update.check`, `update.prepare`.
  `mcp.safari.enable` is removed (2026-12-31 zero-FDA Safari setup; there is no Safari write path).
  `permissions.ensure` takes `{needs_ax, needs_screen, timeout_ms?}` and replies
  `{ok, accessibility, screen_recording, input_monitoring:"not_required"}`; `status.get.permissions`
  is `{state, accessibility, screen_recording, input_monitoring}` and `permissions.guide.permissions`
  is `{accessibility, screen_recording, input_monitoring}` — neither carries `full_disk_access`
  (`ARCHITECTURE.md` RD-16; `docs/runbooks/permissions-and-tcc.md`). Admin ops are refused for
  tool-tier peers with `error_code:"unauthorized"`; only peers matching the Anton-CU app identity
  may call them. The `session_id` must match the authenticated session. An unknown op is
  `invalid_request`; adding an op is additive and does not change `admin_version` unless the envelope
  changes.

### 1.5 Observation and action binding

- An action binds `snapshot_id` + element `index` + `screenshot_id` (+ optional `window_id`).
- Snapshot entries are cached per pid **without a TTL**. The **60 s** expiry is the saved accessibility
  **page lease**; an expired lease refuses the action.
- Budgets (design constants, parity-pinned): ~4,000 AX nodes, depth 63, 2 MiB of attribute text, ~5 s
  traversal deadline; accessibility messaging timeout ~0.2 s; `get_app_state` caps capture at ~10 s.
  RD-5 fixes the target at **63**; the oracle artifact records `axMaxDepth: 64` while the disassembly
  note reads 63, and the fixture `ax/depth-bound.json` (captured 2026-12-14) confirms depth 63 in
  0.7.10 — `U-20` is closed and `ax02` is `match` (`PARITY.md` §5; no divergence remains).
- A binding that no longer resolves is refused before any input is posted. There is no "best effort"
  click.

### 1.6 Attachments

A result may carry attachments with `id`, `screenshot_id`, optional `window_id`, `mime_type`,
`byte_length`, `data_base64`, and `sha256` (`DESIGN.md` §6.3). `sha256` is computed over the decoded
bytes, not the base64 text. Attachment bytes are data; the framing body cap still applies. A client
that does not expect an attachment ignores it; it never treats a missing payload as an empty file.
When a UDS reply carries attachments, the `anton-cu mcp` tool result folds the additive
`attachments` array (including `data_base64`) into an object value, or wraps a non-object value as
`{"value": ..., "attachments": [...]}` (`crates/cu-service/src/mcp/result.rs`); without attachments
the payload is unchanged. That folded payload is the `content[0].text` JSON of the `CallToolResult`
envelope (§1.7). The `anton-cu` CLI with `--attachment-dir <DIR>` writes
returned image attachments into `<DIR>` and adds `attachment_files` (the written paths) to the JSON
reply instead of inlining the base64 payload (`crates/cu-service/src/cli/dispatch.rs`).
`get_app_state` reports its primary screenshot as `screenshot: W×H px` in the rendered observation
text (`crates/cu-core/src/observation/render.rs`).

### 1.7 MCP stdio front-end

JSON-RPC 2.0, **line-delimited**: one JSON object per line in, one per line out; EOF exits. The
front-end is a **UDS client** of the service (RD-2 removes XPC). A pretty-printed body is a protocol
error — the framing is the line. The MCP front-end (`anton-cu mcp`,
`crates/cu-service/src/mcp/server.rs`) exposes `initialize` (`protocolVersion` `2024-11-05`),
`notifications/initialized`, `ping`, `tools/list` and `tools/call`; an unknown tool is a JSON-RPC
`-32602` error and `deadline_ms` is optional at this layer (the front-end supplies the default when
the agent omits it). Every `tools/call` result is the MCP `CallToolResult` object built by
`call_tool_result` (`crates/cu-service/src/mcp/result.rs`): `content` is one `text` block whose text
is the compact JSON of the tool payload (attachments folded in per §1.6), and `isError` is `true`
when the payload carries `"ok": false`, otherwise `false`. Malformed `arguments` and a declined
recording consent are `isError:true` results carrying their `{"ok":false,...}` payload, not JSON-RPC
errors; an unknown tool (`-32602`) and a transport refusal (`-32000`) remain JSON-RPC errors. MCP
hosts read `result.content`, so a bare payload without this envelope renders as no output. `tools/list` advertises the active observation tools (20 in release / 21 with
the `debug-tap` feature) followed by the four recording tools (`crates/cu-service/src/mcp/server.rs:197-199`;
`docs/PARITY.md` MCP/recording).

The four frozen **recording tools** are implemented by the record/replay module
(`crates/cu-service/src/mcp/recording.rs`, `TOOL_NAMES`) and advertised by the same `anton-cu mcp`
`tools/list`, in wire order: `event_stream_start`,
`event_stream_status`, `event_stream_stop`, `event_stream_start_task`. `tools/call` routes those
four names to the recording module (`server.rs:241-242`). They forward to the
`recording.*` admin ops (`event_stream_start` → `recording.start{consent:true}`,
`event_stream_start_task` → `recording.start{consent:true,task_only:true}`, `event_stream_status` →
`recording.status`, `event_stream_stop` → `recording.stop{session_id}`). Before forwarding a start,
the front-end sends an `elicitation/create` request and requires an `accept` answer; a decline,
cancellation, unmatched id or unanswered request returns the tool error
`{"ok":false,"error":"recording consent denied","error_code":"consent_denied"}` and forwards
nothing.

### 1.8 Settings, recording, and update admin contracts

- **`settings.get`** takes no args and reads `settings.json` (versioned envelope, version 1). It
  returns `{ok:true, launch_at_login, menu_bar_icon, recording_limit_s}` with effective defaults:
  `launch_at_login` true, `menu_bar_icon` `"shield"` (allow-list `a-mark`, `shield`, `grid`),
  `recording_limit_s` 1800. An absent file yields the defaults without writing; a malformed or
  wrong-version file is `invalid_request`; without a state root the op returns the typed
  `unavailable`/`not_implemented` value.
- **`settings.set`** takes a partial `args` object with `launch_at_login` (bool) and/or
  `menu_bar_icon` (allow-list value). An unknown key (including `recording_limit_s` or `version`), a
  wrong type, an empty object or missing `args` is `invalid_request`. It preserves the existing
  `recording_limit_s` and `version`, writes `settings.json` atomically under an exclusive lock
  (`0600` temp file + rename), and returns the same effective settings shape as `settings.get`.
- **`recording.start`** requires `args.consent: true` (`consent_required` otherwise) and optional
  `args.task_only` bool; returns `{ok:true, session_id, started_at_ms}`. Refusals use the recording
  codes: `session_busy`, `invalid_session`, `consent_required`, `write_failure`, `limit_expired`,
  `journal_cap`, `traversal`.
- **`recording.stop`** requires `args.session_id` and returns `{ok:true, session_id, started_at_ms,
  ended_at_ms}`; **`recording.discard`** requires `args.session_id` and `args.confirm: true` and
  returns `{ok:true, session_id}`; **`recording.status`** returns `{ok:true, state:"recording"|"idle",
  session_id?, started_at_ms?, end_reason?}`. The recording limit comes from `settings.json`
  `recording_limit_s` (default 1800 s, monotonic clock).
- **`update.check`** is user-initiated and sends only the `User-Agent: anton-cu/<version>` header to
  the GitHub Releases API. It returns `{ok:true, state:"available", version, asset_url, sha256,
  signature_url}` (the `sha256` comes from the signature-verified `SHA256SUMS`), or
  `{ok:true, state:"up-to-date"}`, or `{ok:false, state:"failed", error_code, error}`.
  `ANTON_CU_NO_UPDATE_CHECK` is truthy (`1`/`true`/`yes`/`on`) to return up-to-date without network.
- **`update.prepare`** requires non-empty string args `version`, `asset_url`, `sha256`,
  `signature_url`. It fetches `SHA256SUMS.minisig` and `SHA256SUMS`, verifies the minisign signature
  against the embedded `packaging/minisign.pub` **before** reading the per-asset digest, checks the
  argued `sha256` matches the signed checksum line, fetches the asset (only from
  `https://github.com/mbuckaway/anton-cu/releases/download/...`), verifies its SHA-256, stages the
  DMG and writes the recovery journal. It returns `{ok:true, state:"available", staged:true}` or
  `{ok:false, state:"failed", error_code, error}`. Any mismatch aborts typed before staging/state
  writes and removes the staging directory.
- **Update error codes** (`crates/cu-core/src/update/mod.rs` `UpdateError::error_code`):
  `update_signature_mismatch`, `update_checksum_mismatch`, `update_download_failed`,
  `update_staging_failed`, `update_apply_failed`, `update_schema_unreadable`,
  `update_blocked_recording`, `update_blocked_operation`, `update_not_prepared`. The short-lived
  `anton-cu update` helper prints one line: `{"ok":true}` or
  `{"ok":false,"error_code":"update_..."}`; the activity lease codes map to
  `update_blocked_recording` / `update_blocked_operation` (or `update_apply_failed` for other lease
  failures).
- Both update ops return the same failure envelope on a typed error; clients treat the code as
  additive and apply rule 6's unknown-code mapping.

### 1.9 CLI tool client and session

`anton-cu` (the same binary as `anton-cu service` / `anton-cu mcp`) is also a UDS client of the
version-1 protocol; every subcommand uses the same frame, handshake and result-envelope rules as
the other clients.

- Per-tool subcommands mirror the MCP tool names in kebab-case: 24 in the release build (20 invoke
  tools + the four recording subcommands `event-stream-start`, `event-stream-status`,
  `event-stream-stop`, `event-stream-start-task`) and 25 with `--features cu-service/debug-tap`
  (adds `debug-tap`). The verb subcommands are `service`, `mcp`, `update`, and `session`.
- `anton-cu session` reads one tool (or recording) subcommand per line from stdin until EOF over a
  single persistent UDS connection; `service`, `mcp`, `update` and `session` are rejected as
  session lines. Recording state (the last started session id) is remembered across session lines.
- Global flags: `--deadline-ms <MS>` (default `180000`), `--attachment-dir <DIR>` (writes returned
  image attachments into `<DIR>` and adds `attachment_files` to the JSON reply), and `--json`
  (one-line JSON output).
- Recording starts (`event-stream-start`, `event-stream-start-task`) require consent: an
  interactive TTY prompt, or `--consent` to grant consent without a prompt. A non-TTY without
  `--consent` returns the `consent_denied` error and forwards nothing to the service; the service
  still enforces `consent:true` on `recording.start`.
- `get_app_state` reports the primary screenshot as `screenshot: W×H px` in its rendered text. A
  tool result with attachments carries the additive `attachments` array (including `data_base64`) in
  the payload JSON of the `anton-cu mcp` `CallToolResult` `content[0].text` block when the UDS reply
  returns attachments (§1.6, §1.7).
- The `anton-cu update` helper keeps its one-line result contract (`{"ok":true}` or
  `{"ok":false,"error_code":"update_..."}`, §1.8).

## 2. Changing the protocol

| Change | Compatible? | What it must carry |
|---|---|---|
| Add an optional request/response field | yes | a `PARITY.md` row; both decoders ignore unknown fields; a gate test that old-shaped and new-shaped messages both decode |
| Add a capability key | yes | a row; the default when absent is `false`; a test that an old reply (without the key) still parses |
| Add an admin op | yes (additive) | an `ARCHITECTURE.md` §4.2 entry, the app-identity refusal test, a gate test, and a parity row; `admin_version` stays 1 unless the envelope changes |
| Add a tool | only by a protocol decision | a `DESIGN.md` §6.6 decision, a schema, a dispatch entry, a gate test, and a parity row |
| Add an error code (protocol, recording, or `update_*`) | yes, with the client rule | a row; every client maps unknown → `invalid_request` for control flow while surfacing the raw code; a test for the new code |
| Add a setting key or change a `settings.get`/`settings.set` field | yes only as an additive optional field | a row; the stored `settings.json` envelope stays version 1 with a version refusal at the reader if the shape changes; a decode/merge test and the preserve-`recording_limit_s` test |
| Change the recording tool names or consent requirement | **no** | new protocol decision and name; `consent:true` on `recording.start` and `elicitation/create` before a front-end start are frozen (RD-8, Q8) |
| Change the update trust-chain order or allowed download origin | **no** | security review and protocol decision; signature over `SHA256SUMS` is verified before any per-asset digest, and the fetcher accepts only `https://github.com/mbuckaway/anton-cu/releases/download/...` (RD-7/RD-9) |
| Rename/remove a key, add a required field, change framing, change a code's meaning | **no** | a **new protocol name**, a negotiated handshake, a migration note, and a parity row for the old name |
| Change a budget (nodes/depth/bytes/TTL/deadlines) | only with a recorded divergence | a parity row (`match` or `fixed` + RD); the constant lives in one place and the test reads it |
| Change the token or peer policy | only with a security review | a row; the `docs/ANTON-CU-DESIGN-AND-FLOW.md` §13 rule it enforces; a test for the unsigned-peer rejection |

The default is **no**: if a change is not on the compatible list, it needs a new protocol name.

## 3. Machine-backed pins (the pin)

| Artifact | Bytes | SHA-256 | What it freezes |
|---|---|---|---|
| `artifacts/kimicu-uds-protocol.json` | 6,013 | `36245e3e83ed14057b7a4cbf00974dbcf906bf50a7b8a9678ff7dab442a0def9` | framing, handshake, capabilities, error codes, method order, observation budgets |
| `artifacts/tool-schemas.json` | 45,755 | `790f00a61ef1429a1976a10a84931a1ed98c4203e284741b804fd1de45310685` | 21 tool input schemas (20 active in the release build; `debug_tap` only with the `debug-tap` feature) |
| `artifacts/tool-dispatch-table.json` | 8,214 | `e193c8433de9595cef9d40a8e559096d9113b5bee8106b4a4fcc8567d3e02ea9` | tool tag → name → handler, plus tag 21 = unknown (sentinel `0x15`) |
| `artifacts/key-functions.txt` | 150,002 | `b21bafdc599d367664b4de9cded2ab60d869efe0f89870b866eb81c7f4d63183` | recovered symbols/addresses (provenance; unchanged by the re-pin) |

Oracle pin: KimiCU 0.7.10, Mach-O arm64, sha256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, probe date 2026-12-13
(`fixtures/kimicu-0.7.10/manifest.json`). `PARITY.md` owns the full pin; this table repeats only the
protocol-facing artifacts. Before any capture, `git merge-base --is-ancestor
f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca HEAD` must exit 0 and the four hashes above must match
`shasum -a 256`. Re-pin (and re-hash) in the same PR that re-captures a fixture; never cite a branch
or `main`.

The gate proves the pin two ways: the fixture tests decode the committed artifacts, and
`node scripts/gen-ui-registry.mjs --check` is the precedent for "generated file matches its source"
(`PARITY.md`'s matrix is reviewed, not generated).

## 4. Banned here, and why

| Never | Why |
|---|---|
| Rename a JSON key, even to "clean it up" | every existing client silently misreads or fails; a rename needs a new protocol name |
| Add a type byte or change the length prefix | the frame is `u32` LE + JSON; a second header breaks every peer |
| Newline-delimit the UDS | that is the MCP stdio framing; the UDS is length-prefixed |
| `#[serde(deny_unknown_fields)]` on a wire type | turns a compatible addition into a break |
| Bump `version` under the same protocol name for a breaking change | the name is the compatibility boundary; a second version under one name is untestable |
| Make the token optional, or skip the constant-time compare | the local trust boundary is the token + same-user + peer check |
| Accept an unsigned same-user peer by default | RD-2 and `docs/ANTON-CU-DESIGN-AND-FLOW.md` §13; the developer override is explicit and off |
| Let a tool-tier peer call an admin op | RD-4A; admin toggles desktop access, recording, and updates |
| Add a TCP listener, a LAN bind, or a remote client | loopback only (RD-7) |
| Claim or rebuild NSXPC/Mach services | RD-2 removed them; the control plane is UDS-only |
| Hand-copy a schema from prose instead of the artifact | the artifact is the frozen contract; hand copies drift |
| Exceed the 8 MiB body cap or buffer a whole body in the header read | the cap is the bound; the header is 4 bytes |
| Log the token or an unredacted request body | durable logs; the token is a credential |
| Special-case the Swift client with a different wire rule | one protocol, one set of rules; the shell is just another client |
| Let `settings.set` write `recording_limit_s` or `version`, or accept an unknown settings key | they are read-only/versioned; an unknown key is `invalid_request`, and the merge preserves the existing limit and envelope version |
| Start a recording without `consent:true` (service) or `elicitation/create` consent (MCP front-end) | `consent_required` / `consent_denied`; RD-8/Q8, no bypass |
| Read or accept an update asset before verifying `SHA256SUMS.minisig` over `SHA256SUMS` | the trust chain verifies the signature first, then the per-asset digest, then the asset bytes; a reversed or skipped order is a security break (RD-9) |
| Fetch an update asset from any origin other than the GitHub release download base | the only egress is the user-initiated GitHub release download (RD-7); the fetcher rejects other URLs as `update_download_failed` |
| Poll for updates in the background or without a user action | updates are user-initiated only (RD-7); `ANTON_CU_NO_UPDATE_CHECK` suppresses the manual check without network |

## 5. Gotchas

- **G-1 — the first read returns 2 bytes.** A `recv` can split the 4-byte header. Fix: buffer until 4
  bytes, then read exactly the declared body; never assume one `recv` equals one frame.
- **G-2 — a "16 MiB" body arrives and the process grows.** You treated the 8 MiB cap as a buffer
  size. Fix: validate the declared length before allocating; close on > `8388608`.
- **G-3 — one slow client stalls the server.** A blocking send on a client that stopped reading. Fix:
  non-blocking send with bounded retries (oracle: 200 retries, 10 ms sleep), then drop the client.
- **G-4 — `deadline_ms` absent is treated as "no deadline".** Fix: `invoke` rejects it; only the
  higher-level context entry point supplies a default.
- **G-5 — a capability is assumed because the build has the feature.** Fix: read the negotiated map;
  absence means off; the client never retries to force it.
- **G-6 — an expired page lease is confused with a snapshot TTL.** Fix: snapshot entries have no TTL;
  the 60 s is the page lease. Re-observe after a lease expiry; do not reuse the snapshot id.
- **G-7 — `finish_cell` is called with a request in flight.** Fix: reject with `invalid_menu_owner` or
  `invalid_request`; the handoff requires an idle connection and a live menu-owner session.
- **G-8 — the reply decodes in Swift but not in Rust (or vice versa).** One side was generated from
  the Swift type's camelCase names, the other from the frozen wire's snake_case keys (RD-5A). Fix: the
  wire keys are the contract; generate decoders from `DESIGN.md` §6 / the `PARITY.md` row, never from a
  language type.
- **G-9 — a local test client that worked against KimiCU is rejected.** Expected: Anton-CU rejects
  unsigned same-user peers by default (a `fixed` row). Fix: sign the client, or enable the explicit
  developer override for a test.
- **G-10 — the MCP front-end works with `jq -c` input and fails with pretty JSON.** The framing is one
  object per line. Fix: emit compact single-line JSON; never pretty-print on the wire.
- **G-11 — an `update.check` / `update.prepare` failure is shaped `{ok:false, state:"failed",
  error_code:"update_…", error:"…"}`.** These are result-envelope values, not a transport-level
  protocol refusal; the code is one of the nine `UpdateError` codes. Fix: surface the raw
  `error_code`, map unknown codes to `invalid_request` for control flow, and remember the
  `anton-cu update` helper prints the same code in one JSON line (`{"ok":false,"error_code":"..."}`).
- **G-12 — `settings.set` rejects `recording_limit_s` or `version` with `invalid_request`.** They are
  not writable through the admin op; only `launch_at_login` (bool) and `menu_bar_icon` (one of
  `a-mark`, `shield`, `grid`) are. Fix: write only those fields; the merge preserves the existing
  limit and envelope version.
- **G-13 — the recording front-end forwards `recording.start` without asking consent.** It must send
  `elicitation/create` and require an `accept` answer before forwarding; a denial, cancellation,
  unmatched id or unanswered request returns `{"ok":false,"error":"recording consent denied",
  "error_code":"consent_denied"}` and forwards nothing. The service independently refuses a start
  without `args.consent:true` as `consent_required`.
- **G-14 — the four recording tools are absent from the 21-tool observation catalog, but they are
  advertised by `anton-cu mcp` `tools/list`.** The same server lists the 20/21 observation tools
  followed by the four frozen recording tools (`event_stream_start`, `event_stream_status`,
  `event_stream_stop`, `event_stream_start_task` in wire order) and routes their `tools/call` names to
  the recording module (`crates/cu-service/src/mcp/server.rs:197-199,241-242`; `docs/PARITY.md`
  MCP/recording is `match`). Do not add them to the 21-tool observation catalog/UDS `invoke` set;
  call them through `anton-cu mcp` or the `recording.*` admin ops.
  *(RE10 RT138 corrected the former stale claim that they were absent from `tools/list`.)*

## 6. Per-change checklist

- [ ] The change is on §2's compatible list, or it needs a new protocol name (name it).
- [ ] A `PARITY.md` row exists for the change (`match`, or `fixed` with the RD and rationale).
- [ ] The artifact or schema is updated where the contract is generated from it; the hash in §3 is
      re-recorded if an artifact changed.
- [ ] A gate test decodes both the old and the new shape (or asserts the new version handshake).
- [ ] Unknown-field behaviour is tested (a message with an extra field still decodes).
- [ ] Error paths are tested: oversized frame, duplicate request id, unknown method, missing deadline,
      expired lease, `approval_required`, `desktop_access_denied`.
- [ ] A settings change: `settings.get` defaults and `settings.set` partial merge preserve
      `recording_limit_s`/`version`, reject unknown keys, and write atomically at `0600`; a
      wrong-version/malformed `settings.json` is `invalid_request` and is never rewritten.
- [ ] A recording change: consent is required on `recording.start` (`consent_required`) and in the MCP
      front-end (`consent_denied`, forwarding nothing), a second live session is `session_busy`, and
      the four recording tool names stay in wire order.
- [ ] An update change: `update.check`/`update.prepare` return the typed `update_*` codes; the minisign
      signature over `SHA256SUMS` is verified before any per-asset digest; the asset fetcher rejects
      non-GitHub origins; a mismatch aborts before staging/state writes.
- [ ] The token and approval secret are never in a log, an error string, or a test fixture.
- [ ] The Swift client and the MCP front-ends both still pass against the same server.

## 7. Keeping this file true

| When this changes | Update |
|---|---|
| The protocol name, version, or framing | Rules 1–3, §1.1, `DESIGN.md` §6.1/§6.6, and a new protocol name's migration note |
| A capability, error code, method, or admin op | Rules 6–7, §1.3–§1.4, §1.8, `ARCHITECTURE.md` §4.2, `PARITY.md` |
| A settings field, default, or the `settings.json` envelope | §1.8, `crates/cu-core/src/access.rs`, `crates/cu-service/src/admin.rs`, `DESIGN.md` §6.4 |
| A recording admin op or one of the four recording tools | §1.7–§1.8, `crates/cu-service/src/mcp/recording.rs`, `DESIGN.md` §6.4 / §7.1 |
| An update admin op, error code, or trust-chain rule | §1.8, `crates/cu-core/src/update/mod.rs`, `crates/cu-service/src/update.rs`, `DESIGN.md` §6.4 / §7.1 |
| A budget or a TTL | §1.5 and its parity row |
| The peer-identity policy | Rule 10, §2, and the `fixed` parity row that records the divergence |
| An artifact's contents | §3 (bytes and SHA-256) in the same PR |
| The MCP framing or the recording front-end | §1.7 and `DESIGN.md` §4.2 |
| The CLI tool client, `session` loop, consent, or attachment mapping | §1.6, §1.9, `crates/cu-service/src/cli/`, `crates/cu-service/src/mcp/result.rs` |
| The oracle pin | `PARITY.md` §Oracle pin; never only here |
