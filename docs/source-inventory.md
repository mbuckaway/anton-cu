# Source inventory — KimiCU 0.7.6 → Anton-CU

Merged, deduplicated source inventory for the Anton-CU port plan. Seven subsystem passes over the
shipped binary, collapsed into one design fact base: component, recovered symbol/address, and the
seam or wire contract each component owns. Pseudocode bodies and disassembly are deliberately
omitted — only identifiers, addresses, bounds, strings, and protocol facts are retained.

| Item | Value |
|---|---|
| Source binary | `KimiCU 0.7.6`, `/Applications/KimiCU.app/Contents/MacOS/kimi-cu`, Mach-O arm64, 14,025,376 B, sha256 `47eef14ffb0214d8c0083f4aedefa92666367ff60030a2b0303cfdc36a13613c` (`docs/REA-FINDINGS.md:10-15`) |
| Method | REA symbol recovery plus r2ghidra decompilation of the shipped binary; static analysis only. Addresses are Mach-O virtual addresses. |
| Oracle pin | The binary is not redistributed. The public, reproducible fixtures are the committed contracts — `artifacts/*.json`, `docs/KIMICU-HOW-IT-WORKS.md`, `docs/REA-FINDINGS.md`, `telemetry/*`. The repository has no test suite and no golden transcript; the only dynamic evidence is a 2026-12-10 same-user probe (`artifacts/kimicu-uds-protocol.json:185-202`). Parity rows must be authored from these facts as `<binary>:<symbol>@<address>`; nothing can be discovered from an existing oracle. |

**Reading convention.** `path:line` is committed evidence. `(local: path:line)` is provenance in the
gitignored `docs/re/` analysis tree, which is not published and is absent from a clean clone. Every
row states the fact in its own text; the local citation is provenance only, never the sole support
for a claim.

---

## Control plane

The local runtime socket (UDS), the admission gate, the snapshot store, burst context reuse, and
the service-handler entry shared with XPC and MCP.

### Transport and framing

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| UDS server start | `(local: docs/re/notes/runtime-socket.md:72-86)` | `RuntimeSocketServer.start()` `0x1002ca0b8` | Arms the read source and a 15 s watchdog on an **already-open** listen fd; never binds or listens; writes `kimi-cu runtime: listening on UDS\n` (34 B) to stderr unconditionally. |
| Listener layout | `(local: docs/re/notes/runtime-socket.md:31-36,130-153)` | `RuntimeSocketServer` | `queue` +0x10, `listenFD` +0x20 (init −1), accept source +0x48, watchdog +0x50, `watchdogInterval` +0x108 = 15.0 s, `started` +0x120. |
| Accept loop | `(local: docs/re/notes/uds-accept.md:56-65)` | `acceptConnections()` `0x1002cbae8` | One `accept(fd, NULL, NULL)` per read-readiness event; the peer address is never used for identity. |
| Accept errno triage | `(local: docs/re/notes/uds-accept.md:66-85,186-205)` | `acceptConnections()` | `EINTR` / `EPROTONOSUPPORT` / `ECONNABORTED` → silent return; `ENFILE` / `EMFILE` → log `fd exhaustion` and rebind; other errno → log `accept failed (errno=<n>) ;rebinding` and rebind. |
| Frame header | `artifacts/kimicu-uds-protocol.json:96`; `(local: docs/re/notes/uds-connection-read.md:120-161)` | `readAvailable()` `0x1002ce5a8` | `u32` little-endian payload length, 4-byte header, opaque JSON body; **no type/tag byte**. |
| Receive chunk | `artifacts/kimicu-uds-protocol.json:98`; `(local: docs/re/notes/uds-connection-read.md:59-89)` | `readAvailable()` | `recv(fd, buf, 0x10000, 0)` = 65,536 B per readiness event, flags 0, one recv per event, fresh zeroed buffer. |
| Receive error handling | `artifacts/kimicu-uds-protocol.json:103`; `(local: docs/re/notes/uds-connection-read.md:91-101,270-271)` | `readAvailable()` | `recv <= 0` (EOF, `-1`, any errno) → `close()` tail call; no errno handling, no retry. |
| 8 MiB body cap | `artifacts/kimicu-uds-protocol.json:97,102`; `(local: docs/re/notes/uds-connection-read.md:145-161,250)` | `readAvailable()` | Declared `len > 0x800000` → `close()` with **no error frame**. |
| Drain before dispatch | `(local: docs/re/notes/uds-connection-read.md:164-189)` | `readAvailable()` | Persistent `Data` accumulator retains partial header/frame; a complete frame is removed **before** `handle` runs; the loop does not re-check `closed`. |
| Send framing | `(local: docs/re/notes/uds-send.md:91-111,225)` | `send([String:Any])` `0x1002d3214` | `u32` LE body length then JSON body; no byteswap on arm64. |
| Send flags and retry | `artifacts/kimicu-uds-protocol.json:99-101`; `(local: docs/re/notes/uds-send.md:120-157,225-239)` | `send()`; retry closure `0x1002d606c` | `send(fd, …, MSG_DONTWAIT=0x80)`; `EAGAIN=0x23` → sleep 10 ms × ≈200 (≈2.0 s); timeout logs `kimi-cu runtime: dropping stalled client (send blocked >2s)\n` then closes; other errno / 0 → silent close. |
| Response size fallback | `(local: docs/re/notes/uds-send.md:205-218)` | `RuntimeResponseEncoding.prepare(_:limit:)` `0x1002c2fd8` | 8 MiB cap; over-limit re-encodes `{ok:false, error_code:"response_too_large", error:<229 B>}` merged with `id`/`request_id`/`session_id`; still over or encode failure → nil → close. |
| Response envelope | `(local: docs/re/notes/uds-send-result.md:168-190)` | `sendResult(_:request:)` `0x1002d4a00` | `{id, ok (default true), request_id, session_id, value, attachments[]}`; `error`/`error_code` promoted only when `String`; `image_b64`/`screenshots` normalised into attachments. |

### Connection lifecycle

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Connection construction | `(local: docs/re/notes/uds-connection-init.md:30-88)` | `RuntimeSocketConnection.init(…)` `0x1002cdb30` | Stores `fd`, `token`, `approvalToken`, `requireApprovalToken`, `runtimeVersion`, `serviceIdentity`; no I/O, no auth, no `close(2)`; `authenticated=false`, `closed=false`, `source=nil`, `buffer=[]`, `pending=[:]`. |
| Two distinct IDs | `(local: docs/re/notes/uds-connection-init.md:106-110,212-223)` | `init` | Tracker id = `UUID().uuidString.lowercased()`; `observation_context_id` (field +0xf8) = **non-lowercased** `uuidString`. |
| Accept source | `(local: docs/re/notes/uds-arm-accept.md:57-131)` | `armAcceptSourceLocked()` `0x1002cb104` | `makeReadSource(listenFD, queue)`, weak-self handler → `acceptConnections`, `resume()`; stored at +0x48. |
| Watchdog | `(local: docs/re/notes/uds-arm-watchdog.md:80-99,132-188)` | `armWatchdogLocked()` `0x1002cb2ec` | Repeating timer, deadline = now + 15.0 s; each tick checks `fcntl(F_GETFD)` + `fstat` dev/ino; rebind reasons `listen-fd-invalid` / `path-missing-or-replaced`. |
| Rebind backoff | `(local: docs/re/notes/uds-accept.md:238-247)`; `(local: docs/re/notes/uds-arm-watchdog.md:167-184)` | `scheduleRebindLocked(reason:)` `0x1002cc71c` | `delay = min(0.5 · 2^retry, 30.0)` s; retry counter increments per attempt; rebind = cancel source, close fd, bind, re-arm. |
| Status vocabulary | `(local: docs/re/notes/uds-status.md:79-99)` | `statusDescription` getter `0x1002ca068` | `"stopped"` if `started != 1`; else `"rebinding"` if `listenFD < 0` or not healthy; else `"listening"`; handler layer adds `"disabled"` when the provider is absent. |
| Logical close | `(local: docs/re/notes/uds-close.md:74-173)` | `closeConnection()` `0x1002ceaa0` | Idempotent via `closed` +0x91; cancels non-`completed` pending requests with `"disconnected"`; removes owned menu token; closes `InputSession`; fires `onClose(self)`; cancels read source; **never** calls `close(2)`. |

### Message dispatch

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Envelope parse | `(local: docs/re/notes/uds-connection-handle.md:55-68,348-365)` | `handle(_ data: Data)` `0x1002cee80` | JSON object; requires `"type"` (String) and optional `"id"` (default `NSNull`); parse failure, non-object, or `{}` → close with no reply. |
| `hello` handshake | `(local: docs/re/notes/uds-connection-handle.md:70-99)`; `artifacts/kimicu-uds-protocol.json:111-121` | `handle`; `secureEqual` `0x1002d90fc` | `type=="hello"`, not yet authenticated, `protocol=="KimiCU-UDS-1"`, `versions` contains `NSNumber(1)`, `token == self.token`; optional `observation_context` (UUID), `recording_task_id` (UUID), `context_menu_owner`. |
| `hello` reply | `docs/KIMICU-HOW-IT-WORKS.md:123-126`; `artifacts/kimicu-uds-protocol.json:122-133` | `handle` | `id`, `ok:true`, `protocol`, `version:1`, `runtime_version`, `session_id`, `observation_context`, `methods` (21; the 20-name release list omits `debug_tap` per RD-19/D-22), `capabilities` (14), optional `context_menu_owner`, optional `service_identity`. |
| `context_menu_owner` | `docs/KIMICU-HOW-IT-WORKS.md:120-122,334-337`; `(local: docs/re/notes/uds-connection-handle.md:140-162)` | `RuntimeMenuOwners.register` `0x1002b569c`; `resolve` `0x1002b5840` | `"create"` mints a 72-char token (two uppercase UUIDs); an existing token is adopted only if the session `recordingTaskID` matches; failure → `invalid_menu_owner` and close. |
| `finish_cell` | `(local: docs/re/notes/uds-connection-handle.md:164-174)` | `handle`; `menuHandoff` slot | Requires a live open menu owner and no in-flight request; optional `preserve_context_menu` Bool; replies `{id, ok: Bool}`; else `invalid_request` / `finish_cell requires a live menu owner and no in-flight requests`. |
| `cancel` | `(local: docs/re/notes/uds-connection-handle.md:176-188)`; `(local: docs/re/notes/uds-interruption.md:137)` | `handle`; `recordInterruption` `0x1002d77fc` | `request_id` + `session_id` must match ours; unknown → `request_not_found` / `request is not in flight`; found → mark cancelled (first-wins stop stamp), `ToolRouter.cancelInputRequest` `0x1003414c4`, reply `error_code:"cancelled"`. |
| `invoke` gate order | `(local: docs/re/notes/uds-connection-handle.md:190-237,399-409)` | `handle`; `ToolName.init?(rawValue:)` `0x10041d410` | Non-empty `request_id` → session match → method (21 names; invalid sentinel `0x15`) → duplicate guard → approval → `deadline_ms > 0` → `arguments` re-encode (`"{}"` fallback) → register pending record → timer + async dispatch. |
| Unknown / unauthenticated type | `(local: docs/re/notes/uds-connection-handle.md:232-237,348-365)` | `handle` | Pre-auth non-hello → `unauthorized` / `hello required`; owner/finished-cell connection → `invalid_request`; unknown type → `invalid_request` / `hello, matching session_id, and supported method required`. |

### Capabilities and error codes

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Wire capability map | `artifacts/kimicu-uds-protocol.json:135-150`; `docs/KIMICU-HOW-IT-WORKS.md:127-140` | `handle` | 14 snake_case keys: `state_diff:true`, `attachments:true`, `moves_real_pointer:false`, `observation_contexts:true`, `snapshot_binding:true`, `foreground_fallback_supported:true`, `supports_cancellation:true`, `requires_approval_token:<policy flag +0x38>`, `supports_audio_recording:false`, `supports_window_objects:true`, `supports_app_policy:false`, `supports_plain_text_paste:true`, `supports_rich_paste:true`, `context_menu_handoff:true`. |
| Error codes | `artifacts/kimicu-uds-protocol.json:155-164`; `(local: docs/re/notes/uds-connection-handle.md:339-341)` | `handle` | `unauthorized`, `invalid_request`, `invalid_menu_owner`, `duplicate_request`, `request_not_found`, `deadline_exceeded`, `approval_required`, `cancelled`. |
| Extra over-limit code | `(local: docs/re/notes/uds-send.md:210-216)` | `RuntimeResponseEncoding.prepare` | `response_too_large`, not in the eight-code handshake list. |

### Peer policy, tokens, approval

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Accept-time peer gate | `docs/KIMICU-HOW-IT-WORKS.md:69-79`; `(local: docs/re/notes/uds-accept.md:87-115)` | `acceptConnections`; `RuntimePeerPolicy.accepts(fd:)` `0x1002b63ec` | `accept` → `getpeereid` → peer euid must equal `getuid()` (not `geteuid`) → policy; rejection logs `rejected peer uid=<n>` or `rejected peer identity`, then `close(fd)`. |
| Peer audit token | `(local: docs/re/notes/peer-policy-audit.md:56-66,88-97)` | `RuntimePeerPolicy.peerAuditToken(fd:)` `0x1002b6b94` | `getsockopt(fd, SOL_LOCAL=0, LOCAL_PEERTOKEN=6)` into a 32-byte audit token; failure iff `rc != 0 \|\| optlen < 32` (unsigned), payload zeroed. |
| Policy evaluation | `(local: docs/re/notes/peer-policy-audit.md:174-197)` | `accepts` | `requireToken` → token check; empty policy → `true`; else `SecCodeCopyGuestWithAttributes(kSecGuestAttributeAudit)` / `SecCodeCopyStaticCode` / `SecCodeCopySigningInformation`; team (uppercased) / bundle / designated requirement. |
| Policy environment | `docs/KIMICU-HOW-IT-WORKS.md:73-76`; `(local: docs/re/notes/peer-policy-env.md:46-66,125-159)` | `RuntimePeerPolicy.fromEnvironment` `0x1002b63ac` / `0x1002b7990` | `KIMICU_RUNTIME_ALLOWED_TEAM_IDS`, `…_ALLOWED_BUNDLE_IDS`, `…_DESIGNATED_REQUIREMENT`, `…_REQUIRE_PEER_TOKEN`; truthy `1/true/yes/on`; derived `require_peer_token = explicit \|\| !teams \|\| !bundles \|\| designated.is_some()`. |
| Shared handshake token | `docs/KIMICU-HOW-IT-WORKS.md:49`; `artifacts/kimicu-uds-protocol.json:188` | `handle` | `token` field compared against `self.token`; token file `~/Library/Application Support/KimiCU/runtime.token`; default live gate = token file + same-user. |
| Approval token | `artifacts/kimicu-uds-protocol.json:143,151-154`; `(local: docs/re/notes/uds-connection-handle.md:199-205)` | `secureEqual` `0x1002d90fc` | Only when `requireApprovalToken` (+0x38) is true and the method is not `list_apps` / `get_app_state`; `approval_token` must match under constant-time XOR+length compare; failure → `approval_required` / `approval_token is invalid or missing`. |

### Admission gate

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Gate layout | `(local: docs/re/notes/exec-gate-maint.md:48-66)`; `(local: docs/re/notes/exec-gate-generic.md:224-239)` | `ToolExecutionGate` (0x40 B) | +0x10 recursive lock, +0x18 job-queue lock, +0x20 `[() -> Void]`, +0x28 `draining`, +0x30 `executionDepth`, +0x38 serial maintenance queue. |
| Admission decision | `(local: docs/re/notes/exec-gate-admission.md:116-132,143-145)` | `performLocked<Data>` `0x1002ef360` | Caller holds +0x10; drain jobs when `depth==0 && !draining`; `depth += 1`; cancellation decides cancelled vs proceed body; defer `depth -= 1`, re-drain at 0, unlock. |
| Bounded lock wait | `(local: docs/re/notes/exec-gate-admission.md:182-189)` | `ToolRouter.runAdmitted` `0x100408588` | Gate acquired with `lockBeforeDate:` in ≈25 ms slices, cancellation-aware; no unbounded blocking lock. |
| Maintenance enqueue | `(local: docs/re/notes/exec-gate-maint.md:72-135,144-180)` | `enqueueMaintenance(_:)` `0x1002ef61c` | Drain scheduled only if the queue was empty before push; drain steals the whole vector, runs under the gate, repeats until the stolen batch is empty; lost-wakeup guard via `depth+1; performLocked()`. |
| Gate specialisations | `(local: docs/re/notes/exec-gate-maint.md:202-214)`; `(local: docs/re/notes/exec-gate-generic.md:262-275)` | — | Guards burst expiry, `finishInputSession`, `runAdmitted`/`dispatch`, menu-owner retention ×2, and public-click maintenance. |

### Cancellation, deadline, interruption

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| UDS invoke deadline | `(local: docs/re/notes/uds-connection-handle.md:213-231,416-419)` | `handle` | `deadline_ms` present → `now + .milliseconds(ms)` with `asyncAfter` → `completeDeadline`; absent → far-future `DispatchTime`, i.e. **no deadline timer**. |
| 180 s default deadline | `docs/KIMICU-HOW-IT-WORKS.md:252`; `(local: docs/re/notes/service-handler.md:144-152)` | `ServiceHandler.performWithContext` `0x1002e3b20` | `context["deadline_uptime_ns"]` (u64 uptime ns) if present, else `now + 180.0 s`. |
| Deadline expiry | `(local: docs/re/notes/uds-deadline.md:88-158,219-220,246-254)` | `completeDeadline(_:)` `0x1002d39ac` | Sets interruption flag, `cancelled=1`, first-wins stop stamp, `completed=1`; cancels input; logs `deadline_exceeded`; replies six keys with `error_code:"deadline_exceeded"` and `runtime request deadline exceeded; if input started, re-observe before retrying` (79 B). |
| Interruption diagnostics | `(local: docs/re/notes/uds-interruption.md:132-138,188-193)` | `recordInterruption(_:reason:)` `0x1002d77fc` | One compact stderr JSON line per request; keys `request_id`, `method`, `error_code`, merged over diagnostics (`stage`, `queue_ms`, `permission_ms`, `ax_ms`, `capture_ms`); reasons `disconnected`, `cancelled`, `deadline_exceeded`. |
| Cancellation fan-out | `(local: docs/re/notes/uds-deadline.md:115-123)`; `(local: docs/re/notes/service-handler.md:181-182)` | `ToolRouter.cancelInputRequest(session:request:)` `0x1003414c4` | Called on client `cancel`, deadline expiry, and reply-object cancel; uses connection `inputSession.id` + `ToolExecutionCancellation.inputRequestID`. |

### Pending-request registry

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Registry field | `(local: docs/re/notes/uds-connection-init.md:85,108-109,224)`; `(local: docs/re/notes/uds-close.md:62)` | `RuntimeSocketConnection` | `pending: [String: RuntimePendingRequest]` at +0x108, initialised `[:]`. |
| Pending record | `(local: docs/re/notes/uds-deadline.md:56-67)`; `(local: docs/re/notes/uds-send-result.md:27-37)` | `RuntimePendingRequest` (0x61 B) | `requestID` +0x10, `rpcID: Any` +0x20, `method` +0x40, `arguments` +0x50, `cancellation` +0x58, `completed` +0x60. |
| Duplicate guard | `(local: docs/re/notes/uds-connection-handle.md:196-198)` | `handle` | `request_id` already in flight → `duplicate_request` / `request_id is already in flight` (31 B). |
| Completion / abandonment | `(local: docs/re/notes/uds-deadline.md:259-263)`; `(local: docs/re/notes/uds-close.md:85-124)` | `completeDeadline`, `closeConnection`, `sendResult` | A deadline reply does not remove the entry and does not reset `completed`; `sendResult` never touches +0x108; `close` skips completed entries, marks the rest cancelled, and leaves entries in place. |
| Idempotency latch | `(local: docs/re/notes/uds-deadline.md:113-114,264-269)` | `completeDeadline`; timer closure `0x1002d3850` | `completed = true` is written **before** I/O; the timer skips when already completed, so reply and deadline cannot both fire. |

### Snapshot store, paging, pinning

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Store layout | `(local: docs/re/notes/snapshot-entry.md:145-159)`; `(local: docs/re/notes/snapshot-lookup.md:186-198)` | `ObservedSnapshotStore` | `actionTarget` +0x10, `pageLease` +0xa0, `entries: [Int32: Entry]` +0xf0, invalidated/needs-observation `Set<Int32>` +0xf8. |
| Entry accessor | `(local: docs/re/notes/snapshot-entry.md:8-11,71-97)` | `entry(pid:)` `0x100289bf0` | Read-only dictionary lookup; returns a retained copy or nil; **not** TTL-aware; only `invalidate` removes. |
| Pinned resolution | `(local: docs/re/notes/snapshot-lookup.md:80-132,213-221)` | `snapshot(pid:)` `0x10028983c` | Prefer `ActionTarget.snapshot` iff `target.pid == pid && target.observedID == entry.id`; else the latest `Entry.snapshot`; nil if never observed. |
| Entry shape | `(local: docs/re/notes/snapshot-entry.md:169-184)`; `(local: docs/re/notes/snapshot-lookup.md:200-211)` | `ObservedSnapshotStore.Entry` (0x98 B) | `snapshot: AxSnapshot` +0x00 (0x78), `capturedAt` +0x78, `id: String?` +0x80, `lifecycle` +0x90. |
| Page read validation order | `(local: docs/re/notes/snapshot-read-page.md:101-147,298-318)` | `readPage(pid:args:now:)` `0x100289074` | Lease id non-empty → pid match → `args.snapshot_id` match → entry exists and `entry.id == lease.id` → app selector → TTL → window binding → `ax_filter` → offset bound. |
| 60 s page TTL | `docs/KIMICU-HOW-IT-WORKS.md:159-162`; `(local: docs/re/notes/snapshot-read-page.md:101-116,181-185)` | `readPage`; `PageLease.startedAt` +0x48 | Valid iff `0.0 <= now - startedAt < 60.0`; expiry zeroes the 80-byte lease; the next call gets a stale error. |
| PageLease fields | `(local: docs/re/notes/snapshot-read-page.md:220-231)` | `PageLease` (80 B) | `pid` +0x00, `id` +0x08, `filter` +0x18, `bundle` +0x28, `appSelector` +0x38, `startedAt` +0x48. |
| Page failure strings | `(local: docs/re/notes/snapshot-read-page.md:194-205)` | `readPage` | Six byte-exact strings: stale/foreign binding, `AX pages expired after 60 seconds; start a new AX page`, other-window, `ax_filter differs…`, `offset exceeds the saved node_count`, other-app-selector. |
| Publish / invalidate | `(local: docs/re/notes/snapshot-lookup.md:209-211)`; `(local: docs/re/notes/snapshot-entry.md:153-159)` | `publish` `0x100289e8c`; `invalidate` `0x10028a0a4` | `publish` mints a UUID snapshot id, sets `capturedAt`, clears the page lease, clears the needs-observation flag; `invalidate` removes the entry and clears a matching action target. |
| Binding error | `(local: docs/re/notes/snapshot-lookup.md:176-179,257-260)` | `bindingError(pid:snapshotID:)` `0x10028a2b4` | 120-byte `"snapshot_id is stale or belongs to another observation context — call get_app_state with AX text before using an index"`. |
| Capture bounds | `artifacts/kimicu-uds-protocol.json:67-73`; `docs/KIMICU-HOW-IT-WORKS.md:159-162` | `ObservedSnapshotStore` / AX capture | `snapshotTTLSeconds:60`, `axMaxNodes:4000`, `axMaxDepth:64` (artifact; stale 0.7.6 capture — 0.7.10 binary confirms depth 63, `docs/PARITY.md` `ax02`, `docs/spikes/10-ax-depth.md`), `axMaxAttributeTextBytes:2097152`; binding `snapshot_id + index + screenshot_id (+ window_id)`. |

### Burst context

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Reuse decision | `(local: docs/re/notes/burst-context-decide.md:82-160)` | `BurstContextPolicy.decide` thunk `0x10024b8c4`, body `0x10024c0ac` | Order: `ttl<1` → disabled; `verifyAfter` → verifyAfter; empty context → noContext; pid/window/context mismatch → keyChanged; elapsed ≥ ttl/1000 → expired; anchor mismatch → anchorInvalidated; frame mismatch (±2.0) → frameChanged; no-window nonzero rect → windowGone; else reuse. |
| Decision tags | `(local: docs/re/notes/burst-context-decide.md:164-188)` | `decide`; `ToolRouter.burstValidate` `0x100300b48` | Tags: 0 disabled, 1 noContext, 2 expired, 3 verifyAfter, 4 keyChanged, 5 anchorInvalidated, 6 frameChanged, 7 windowGone, 8 reuse; invalidate set `1<<tag & 0xF4` (2,4,5,6,7); skip `0xB` (0,1,3); tag 8 refreshes `refreshedAt`. |
| TTL source | `(local: docs/re/notes/burst-context-ttl.md:28-82,104-110)` | `ttlMilliseconds(environment:)` `0x10024b8b4` / `0x10024bc14` | `KIMI_CU_BURST_CONTEXT_MS` read per call; trimmed; signed i64 radix 10; default `2000`; no clamp; bad/overflow → 2000. |
| Frame comparison | `(local: docs/re/notes/burst-context-decide.md:224-228,259-260)` | `frameMatches(_,_,epsilon:)` `0x10024bfc4` | `\|Δx\|,\|Δy\|,\|Δw\|,\|Δh\| <= 2.0`; NaN ⇒ false; compares origin+size, not max edges. |

### Service-handler entry

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Pseudo-tool fast paths | `(local: docs/re/notes/service-handler.md:50-92)` | `performWithContext(tool:args:context:reply:)` `0x1002e3b20` | Exact names `control_panel.open` / `control_panel.open_bu` → main queue, reply `OkResult` JSON or `{"ok":true}`, return; no tool pipeline. |
| Args/context extraction | `(local: docs/re/notes/service-handler.md:94-163,286-304)` | `performWithContext`; `ObservationContextWire.extracting` `0x10027a360` | Parses `args` and `context`; `client_name`/`client_version`; `recording_task_id` → UUID string; `deadline_uptime_ns`; `RecordedActionClient{transport:"xpc"}`; context error → reply `(nil, description)`. |
| Telemetry exclusion | `docs/REA-FINDINGS.md:87-91`; `(local: docs/re/notes/service-handler.md:3-4)` | `Telemetry.track` | Source `"mcp"` event with `timestamp_ms` and `duration_ms`; out of scope — not to be implemented. |

---

## Tool engine

Dispatch, the 21 tools, argument aliasing, and the result contract. Observation/input details are in
their own sections; this section owns names, schemas, result shapes, and routing.

**Historical note (0.7.6 artifact provenance; 0.7.10 re-pin 2026-12-14).** The tables below were
recovered from the 0.7.6 binary and its pinned artifacts, which describe the historical 18-tool
surface (tags `0x00…0x11`). The 0.7.10 oracle adds the three system-state subscription tools
(`subscribe_system_state`, `get_system_state`, `unsubscribe_system_state`) for 21 tools total; see
`docs/PARITY.md` and `artifacts/tool-schemas.json`. The pinned artifacts keep their historical
0.7.6 metadata (18 tools; `axMaxDepth: 64`) byte-identically; they are not edited, and this note
records the stale fields for doc readers.

### Dispatch

Recovered jump table: `ToolRouter.dispatch` `0x10040927c`, switch `0x10040bb80`, 22 × u16 offsets ×4
(21 tools + invalid sentinel) from `0x10040bb9c`, table at `0x10056bc10`
(`artifacts/tool-dispatch-table.json:2-16`; `docs/KIMICU-HOW-IT-WORKS.md:199-204`). `ToolName` is a
1-byte payload-free enum, `allCases` = 21 tags `0x00…0x14` with invalid sentinel `0x15`.

| Tag | Tool | Handler | Address |
|---:|---|---|---|
| 0 | `list_apps` | `ToolRouter.listApps` | `0x1003a1a78` |
| 1 | `list_windows` | `ToolRouter.listWindows` | `0x1003922a8` |
| 2 | `get_window` | `ToolRouter.getWindow` | `0x1003a2758` |
| 3 | `launch_app` | `ToolRouter.launchApp` | `0x1003a2b5c` |
| 4 | `get_app_state` | `ToolRouter.getAppState` | `0x100393234` |
| 5 | `get_window_state` | `ToolRouter.getWindowState` | `0x10039293c` |
| 6 | `activate_window` | `ToolRouter.activateWindow` | `0x10039c61c` |
| 7 | `click` | `ToolRouter.click` | `0x100305dcc` |
| 8 | `type_text` | `ToolRouter.typeTextAdaptiveImpl` (body `ToolRouter.typeText` `0x1003e379c`) | `0x1003f800c` |
| 9 | `press_key` | `ToolRouter.pressKey` | `0x10034fe58` |
| 10 | `scroll` | `ToolRouter.scroll` | `0x1003cc254` |
| 11 | `set_value` | `ToolRouter.setValue` | `0x1003d3d28` |
| 12 | `perform_secondary_action` | `ToolRouter.secondaryAction` | `0x1002f9490` |
| 13 | `select_text` | `ToolRouter.selectText` | `0x1002faed8` |
| 14 | `drag` | `ToolRouter.drag` | `0x100331638` |
| 15 | `paste` | `ToolRouter.paste` | `0x1003a8d2c` |
| 16 | `drag_paths` | `ToolRouter.dragPaths` | `0x100332eec` |
| 17 | `debug_tap` | `ToolRouter.debugTap` | `0x10040cf44` |
| 18 | — (sentinel) | `unknown tool: <name>` failure | `0x10040c058` |

Two orderings exist and must not be conflated: the tag/`allCases` order above and the catalog order
(`artifacts/kimicu-uds-protocol.json:74-93`, `:165-184`). Only the tag order is load-bearing for
dispatch. Entry path: `ToolRouter.run` `0x1004077b8` → `_run` → `runRecorded` →
`CUAActivity.run(domain:"computer-use")` → `runAdmitted` → `ToolName.init?(rawValue:)` → gate →
`dispatch` (`docs/KIMICU-HOW-IT-WORKS.md:194-198`). Both XPC and UDS funnel through
`ServiceHandler.performWithContext` `0x1002e3b20`.

### Per-tool contracts

| Tool | Evidence | Input schema | Result / semantics |
|---|---|---|---|
| `list_apps` | `artifacts/tool-schemas.json:4-16`; `(local: docs/re/notes/list-apps.md:27-52,158-173,235-245)` | `{running_only?: bool = false}` | `ListAppsResult {ok, apps[], error?}`; `AppEntry {name, bundle_id, pid: Int32 (0 = not running), is_running, has_cef?, has_chromium_input_surface?}`; sorted by localized case-insensitive name, ties by `bundle_id`; failure `{"ok":false,"apps":[],"error":"bad args: running_only must be a boolean"}`. Read-only: `CGWindowListCopyWindowInfo(0x11,0)`, `NSWorkspace` filter, filesystem scan of `/Applications`, `/System/Applications`, `~/Applications` when not running-only; dedupe by `bundle_id`, running wins. |
| `list_windows` | `artifacts/tool-schemas.json:18-31`; `(local: docs/re/notes/list-windows.md:17-37,88-151,247-266)` | `{app?: string, pid?: integer}` | `ListWindowsResult {ok, windows[], error?}`; `WindowEntry {app, pid: Int32, window_id: UInt32, title?}`; scope precedence pid → app (empty app errors; may launch and wait 2 s) → all; `CGWindowListCopyWindowInfo(0x11,0)`, drop sub-1×1, keep layer 0, stable sort by area desc then trimmed name; explicit pid supplements `AXStandardWindow` windows with a 0.2 s AX timeout. |
| `get_window` | `artifacts/tool-schemas.json:33-51`; `(local: docs/re/notes/get-window.md:41-46,66-84,163-181)` | `{app?, pid?, window_id (required, u32)}` | `GetWindowResult {ok, window?, error?, error_code?}`; match requires `window_id` equal and both extents > 1.0; miss → `error_code:"stale_window"` + `window_id <id> is no longer available for this app — call list_windows again`; `window_id == 0` and decode failure share one 40-byte error. |
| `launch_app` | `artifacts/tool-schemas.json:54-66`; `(local: docs/re/notes/launch-app.md:36-65,171-201)` | `{app: string}` required | `OkResult`; success `{"ok":true,"message":"launched <app>","used_backend":"launch_services","foreground_changed":false}`; only effect is `resolvePid(allowLaunch:true)` → `NSWorkspace.openApplicationAtURL` with `activates=false`, ≤2 s wait; never activates or raises. |
| `get_app_state` | `artifacts/tool-schemas.json:69-169`; `(local: docs/re/notes/get-app-state.md:42-60,103-160,239-325)` | `{app?, pid?, window_id?, mode: full\|image\|ax = ax, view: compact\|interactive = compact, offset 0…4000, limit 1…1000 = 120, snapshot_id?, ax_filter?, disable_diff?, additional_window_ids? (max 3), rect?, screenshot_detail}` | `GetAppStateResult` (0x2a0 = 672 B) with ~40 fields (`ok`, `pid`, `app_bundle`, `is_electron`, `node_count`, `truncated`, `tree_text`, `image_base64`, `nodes`, `snapshot_id`, `has_more`, `next_offset`, …); gate order: decode → AX page validation → target error → resolvePid → permission probe (skipped only for `mode=image`) → window list/lookup → detect+prime → monitor → snapshot → **10 s** capture cap → ≤3 extra windows → readback capture → diagnostics. Failure = defaults + one `error` string, no invented `error_code`. |
| `get_window_state` | `artifacts/tool-schemas.json:171-224`; `(local: docs/re/notes/get-window-state.md:38-52,84-122,162-167)` | `{pid?, app?, window_id?, include_screenshot?, include_text?, rect?, screenshot_detail?}` | Returns the **same** 0x2a0 `GetAppStateResult`; pure adapter encoding `WindowStateArgs` → `GetAppStateArgs` → `getAppState`. Bug-compatible guard: reject iff `include_screenshot == Some(false) && include_text != Some(true)`; local errors `invalid window observation arguments; screenshot_detail must be standard or high` (80 B), `get_window_state must request include_text, include_screenshot, or both` (71 B), `could not encode window state` (29 B). |
| `activate_window` | `artifacts/tool-schemas.json:227-242`; `(local: docs/re/notes/activate-window.md:44-48,68-90,128-186,229-249)` | `{app?, pid?, window_id?}` | `OkResult`; `window_id` mode requires pid match, else pid mode with launch; AX gate; captures front pid, activates no-raise, re-reads front pid → `foreground_changed`; binds window in two pid-keyed dictionaries; effect slot carries the 19-byte `content_mismatch\0\0\0` literal quirk. |
| `click` | `artifacts/tool-schemas.json:245-328`; `(local: docs/re/notes/click.md:41-54,94-257,389-454)` | `{x?, y?, index?, app?, pid?, window_id?, count? 1…3, mouse_button? left\|right\|middle, channel? auto\|skylight\|public, hold_ms? 0…500 = 40, hover_ms?, screenshot_id?, snapshot_id?, verify_after?, allow_foreground_fallback?}` | `OkResult`; channel validated against `["auto","skylight","public"]` before input (`channel must be auto, skylight, or public`, 41 B); explicit channel skips menu/AX/anchor/burst; auto order: release public click → menu command (short-circuit) → drop cached AX element → indexed AX press unless `webTextFocus` → anchor → burst validate → `clickDeliver`. Diagnostics joined with `" \| "`; title drift warning does not change `ok`. |
| `type_text` | `artifacts/tool-schemas.json:331-383`; `(local: docs/re/notes/type-text.md:27-70,116-146,199-278)` | `{app?, pid?, window_id?, index?, snapshot_id?, screenshot_id?, text (required), submit?, clear?, activate?, x?, y?}` | `OkResult` with `effect ∈ {content_mismatch, foreground_targeted, background_targeted}`, `verified`, `verification_required:"screenshot"`, `used_backend ∈ {ax_insert, screenshot}`, `editor_write_diagnosis`; pre-reads current value/selection/role, delegates the write, then verifies raw → normalised → placeholder-prefix-stripped; renderer/non-`AXTextArea` gets one AX redelivery, then 1.2 s sleep and re-read. |
| `paste` | `artifacts/tool-schemas.json:386-420`; `(local: docs/re/notes/paste.md:24-161,233-250)` | `{text (required), format? text\|md\|html = text, app?, pid?, window_id?, screenshot_id?}` | `OkResult` from the prepared paste; format lowercased and allow-listed (`paste format <x> is unsupported; use text, md, or html`); window precedence explicit → keyboard → list+preferred → resolve; requires live text focus owned by the target window; renderer preparation only when an `AXWebArea` ancestor exists within depth 64; six refusal strings. |
| `press_key` | `artifacts/tool-schemas.json:423-451`; `(local: docs/re/notes/press-key.md:29-107,149-175)` | `{keys (required), activate?, app?, pid?, screenshot_id?, window_id?}` | `OkResult`; `keys` is a Unicode-whitespace-separated batch (`"cmd+a backspace"`, space spelled `"space"`); <2 tokens → single-key path with open-panel baseline; ≥2 → batch in order with dispatch timestamps; menu-command shortcuts pressed as menu items; `ctrl+a` uses verified Select All when a text target is focused; background by default, `activate:true` is a raise fallback. |
| `scroll` | `artifacts/tool-schemas.json:454-500`; `(local: docs/re/notes/scroll.md:25-211,276-295)` | `{pid?, app?, index?, x?, y?, page?, dy? (positive up), dx? (positive right), window_id?, screenshot_id?}` | `OkResult`; occlusion test using visible fraction < **0.002**; park path focuses the `index` element or resolves the screenshot point, sleeps 0.8 s, scrolls, releases the focus lease, unparks even on throw; worker errors include `scroll needs {index} or {x,y}`, `no scroll movement / already at end`, `no window-routed native scroll target`. |
| `set_value` | `artifacts/tool-schemas.json:503-539`; `(local: docs/re/notes/set-value.md:23-198,247-318)` | `{app?, autosubmit?, index (required), pid?, screenshot_id?, snapshot_id?, value (required string), window_id?}` | `OkResult`; native-sheet fast path (`native_sheet_ax_value`); CEF roles `{AXTextArea, AXTextField}` re-dispatch as `TypeTextArgs`; Electron default staged background replacement, legacy path when `KIMI_CU_SET_VALUE_AXWRITE_FIRST=0`; readback poll up to 2.0 s at 0.1 s; mismatch `AXValue write did not verify exact value; observed "<normalized>"`. |
| `perform_secondary_action` | `artifacts/tool-schemas.json:542-573`; `(local: docs/re/notes/secondary-action.md:19-129,198-212)` | `{action? = "AXShowMenu", app?, index (required), pid?, screenshot_id?, snapshot_id?, window_id?}` | `OkResult`; action match is exact raw → display name → canonical raw; menu-bar targets go semantic; context-menu targets enforce `error_code:"native_sheet_guard"`, same-window ownership, then arm recovery; menu verification polls up to 5 × 0.08 s ≈ 400 ms, else `AXShowMenu delivered once; menu not observed — re-observe before continuing` with `unverifiable`. |
| `select_text` | `artifacts/tool-schemas.json:576-627`; `(local: docs/re/notes/select-text.md:36-55,105-307)` | `{snapshot_id?, pid?, app?, index?, window_id?, screenshot_id?, start?, length?, text?, prefix?, suffix?, selection? text\|cursor_before\|cursor_after}` | `OkResult`; success is only `{"ok":true}` and `selected_text` is always nil; `text` wins over range; range requires both `start` and `length` and sets `AXSelectedTextRange`; missing both → `select_text needs {text} or {start,length}`; `snapshot_id` is decoded but never read. |
| `drag` | `artifacts/tool-schemas.json:630-677`; `(local: docs/re/notes/drag.md:22-209,236-275)` | `{pid?, app?, from_x, from_y, to_x, to_y (required doubles), steps? = 10, window_id?, screenshot_id?, hold_ms?, step_ms?}` | `OkResult`; title-bar gate: start inside window, `dy ≤ min(height, 56.0)`, reject `x<78 && y<30` corner, reject 29 interactive roles; `AXPosition` write, 50 ms sleep, require ≥2.0 pt movement on both axes, else fall back to synthetic; synthetic result `effect:"background_targeted"`, `verification_required:"screenshot"`. |
| `drag_paths` | `artifacts/tool-schemas.json:680-748`; `(local: docs/re/notes/drag-paths.md:7-172,239-251)` | `{app?, pid?, window_id?, paths: [{points: [[x,y]] 2…1024, steps? 1…500, hold_ms? 0…1000, step_ms? 0…100}, …] 1…500, abort_if_cursor_in_window?, screenshot_id?}` | `DragPathsResult {error?, results?, delivered?, total?, ms?, cursor_in_window?}` (no `ok` in the struct); every point finite; errors prefixed `paths[i]: `; anchor freshness 2.0 s; cursor guard **on by default** (disable via `abort_if_cursor_in_window=false` or `KIMI_CU_DRAG_PATHS_CURSOR_ABORT=0`), refuses on button-down or cursor intrusion, 0.1 s re-sample, mid-batch abort is not rolled back. |
| `debug_tap` | `artifacts/tool-schemas.json:751-766`; `(local: docs/re/notes/debug-tap.md:20-171)` | `{app?, pid?, seconds? = 30.0}` | `OkResult`; `resolvePid(allowLaunch:true)`; `CGEventTapCreate(1,0,1,mask)` session listen-only tap; mask `[1,2]` under `KIMI_CU_TAP_MOUSE_ONLY=1` (target `ANTON_CU_TAP_MOUSE_ONLY=1`), else `[1,2,3,4,5,6,7,22,10,11,12]`; logs `/tmp/kimicu-pidtap-<pid>.log` (target `/tmp/anton-cu-pidtap-<pid>.log`); auto-stops after `seconds`; failure `tapCreateForPid failed for pid <pid>`. |
| `control_panel.open` *(pseudo-tool)* | `docs/ANTON-CU-DESIGN-AND-FLOW.md:367-368`; `(local: docs/re/notes/service-handler.md:50-92,184)` | No schema | Exact 18-byte literal compared before JSON parsing; main-queue hop; replies `OkResult` or `{"ok":true}` once and returns; bypasses the tool pipeline and telemetry. |
| `control_panel.open_bu` *(pseudo-tool)* | `(local: docs/re/notes/service-handler.md:50-92)` | No schema | Exact 21-byte literal; separate closure from `control_panel.open`; same reply contract; telemetry behaviour undocumented. |

### Alias map

Normalisation happens in the dispatch layer, not in `ToolName` (`artifacts/tool-schemas.json:1107-1163`).

| Canonical | Aliases |
|---|---|
| `window_id` | `windowId`, `id` |
| `screenshot_id` | `screenshotId`, `screenshotID` |
| `index` | `element_index`, `elementIndex` |
| `count` | `click_count`, `clickCount` |
| `mouse_button` | `mouseButton` |
| `allow_foreground_fallback` | `allowForegroundFallback` |
| `verify_after` | `verifyAfter` |
| `disable_diff` | `disableDiff` |
| `additional_window_ids` | `additionalScreenshotWindowIDs`, `additional_screenshot_window_ids` |
| `keys` | `key` |
| `selection` | `selection_type`, `selectionType` |
| `autosubmit` | `autosubmit_search_fields`, `autosubmitSearchFields` |
| `from_x` / `from_y` / `to_x` / `to_y` | `fromX` / `fromY` / `toX` / `toY` |

Every tool also accepts the generic key set `app, elementIndex, element_index, id, index, pid, screenshotID, screenshotId, screenshot_id, window, windowId, window_id` (`artifacts/tool-schemas.json:769-1105`); most handlers ignore the extras. Tool names and JSON result keys are stored verbatim — lowercase snake_case, not renameable.

### Result contract

`OkResult` is a 321-byte (0x141) envelope used by 12 tools and both pseudo-tools. Selected fields:
`error_code` @0x00, `recovery` @0x10, `ax_error` @0x40/tag @0x44, `ok` @0x45, `error` @0x48,
`editor_write_diagnosis` @0x58 (0x80 B), `selected_text` @0xd8, `occluded` @0xe8, `verified` @0xe9,
`verification_required` @0xf0, `effect` @0x100, `message` @0x110, `used_backend` @0x120,
`foreground_changed` @0x130, `user_intervened` @0x131, `window_id` @0x138
(`(local: docs/re/notes/launch-app.md:171-187)`). Nil optionals are omitted by synthesised `Codable`.

Contract words: `ok` = the call executed without a typed failure; `verified` = a postcondition was
positively observed (nil ≠ false); `effect` = qualitative outcome, with `"unverifiable"` the standard
"delivered but not confirmed" marker; `verification_required` = the follow-up channel the client must
use (`"screenshot"`); `error_code` = stable machine discriminator on typed failures
(`docs/KIMICU-HOW-IT-WORKS.md:338-340`).

Bespoke envelopes:

| Tool | Type | Success | Failure |
|---|---|---|---|
| `list_apps` | `ListAppsResult` | `{"ok":true,"apps":[…]}` | `{"ok":false,"apps":[],"error":…}` |
| `list_windows` | `ListWindowsResult` | `{"ok":true,"windows":[…],"error":null}` | `{"ok":false,"windows":[],"error":…}` |
| `get_window` | `GetWindowResult` | `{"ok":true,"window":{…}}` | `{"ok":false,"error":…,"error_code":"stale_window"?}` |
| `get_app_state`, `get_window_state` | `GetAppStateResult` (0x2a0) | full observation object | defaults + `error` only |
| `drag_paths` | `DragPathsResult` | `{error:null, results:[true…], delivered,total,ms,cursor_in_window?}` | `{error, results:[false…], delivered:0, total:n, ms:n, cursor_in_window:false}` |

Transport envelopes:

- **UDS:** `RuntimeInvokeRequest {requestID, sessionID, method, arguments, deadlineMS?, approvalToken?}` → `RuntimeInvokeResponse {requestID, ok, value, attachments, errorCode?, error?, meta}` (`artifacts/kimicu-uds-protocol.json:19-35`); frame = 4-byte LE length, 8 MiB cap, 64 KiB recv chunks, `MSG_DONTWAIT` with 200 EAGAIN retries at 10 ms, oversize ⇒ close with no error frame (`:95-104`).
- **MCP:** JSON-RPC 2.0 line-delimited over stdio; malformed input → `rpcError(id:code:message:)`; EOF → `exit(0)` (`docs/KIMICU-HOW-IT-WORKS.md:166-172`).
- **XPC:** `performWithTool:args:reply:` and `performWithContextWithTool:args:context:reply:`; reply contract `(Data?, String?) -> Void`; delivery success becomes the telemetry `ok` (`docs/REA-FINDINGS.md:41-46`).

---

## Observation & screenshots

Accessibility capture and rendering, screen capture, the snapshot/page model, and the screenshot
attachment shape.

### Accessibility capture

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Snapshot entry | `(local: docs/re/notes/ax-build-nodes.md:8-45)` | `AXTree.buildNodes` `0x100037780` | Generic over an AX provider; returns `(nodes, reasons: Set<String>)`; never throws; expanded-menu path nil, traversal mode raw 1 at the only call site. |
| Traversal deadline | `(local: docs/re/notes/ax-build-nodes.md:109-122,212)` | `TraversalBudget.canContinue(reasons:)` `0x100037354` | `deadline = now() + 5.0`, read once before the first node; enforced only in raw traversal mode; violation adds `"time_cap"`. |
| Clock source | `(local: docs/re/notes/ax-build-nodes.md:118-121,196-197)` | clock thunk `0x10003777c` → `0x100039808` | `NSProcessInfo.systemUptime` (monotonic), not wall clock. |
| Node cap | `(local: docs/re/notes/ax-build-nodes.md:242)` | `AXTree.dump` walker `0x1000378b8` | 3999/4000 guard (`cmp x8,#0xf9f` / `#0xfa0`), i.e. at most 4000 nodes. |
| Depth cap | `(local: docs/re/notes/ax-build-nodes.md:243)` | `AXTree.dump` | `adds depth,#1; cmp #0x3f; b.gt` ⇒ max depth 63 (artifact says 64 — see Gaps). |
| Text cap | `(local: docs/re/notes/ax-build-nodes.md:204,241)` | `TraversalBudget.accept(_:reasons:)` `0x100037414` | 2,097,152 UTF-8 bytes across accepted nodes; `"byte_cap"` latched once. |
| Truncation reasons | `(local: docs/re/notes/ax-build-nodes.md:227-232,289-294)` | `canContinue` / `canProbeMenu` / `accept` | Exact strings `time_cap`, `request_cancelled`, `menu_layout_probe_budget`, `byte_cap`, plus walker tags (`offscreen_filter`, `depth_cap`, …); rendered as `truncated: true [a, b]`. |
| Cancellation precedence | `(local: docs/re/notes/ax-build-nodes.md:289-290)` | `TraversalBudget.canContinue` | Polled per node; order cancel → mode → deadline; cancel wins over timeout. |
| Menu-probe budget | `(local: docs/re/notes/ax-build-nodes.md:213,238-239)` | `TraversalBudget.canProbeMenu` `0x100037290` | Seeded `{120, 0.0}`; 1.0 s window armed lazily on first probe; not decremented in this build. |
| Cycle guard | `(local: docs/re/notes/ax-build-nodes.md:303-305)` | `ancestors: Set<AnyHashable>` | Compares platform elements via `CFEqual`, not pointer identity. |
| AX attribute read | `(local: docs/re/notes/ax-live-attrs.md:78-95)` | `AXTree.LiveAXProvider.attrs` `0x100043b78` | One `AXUIElementCopyMultipleAttributeValues(options:0)` per node, never single-attribute reads. |
| Attribute semantics | `(local: docs/re/notes/ax-live-attrs.md:96-215)` | `stringValue` `0x10004eec8`, `urlValue` `0x10004f0e0`, `boolAttr` `0x10004f338` | Eight strings (`AXRole, AXSubrole, AXTitle, AXValue, AXDescription, AXHelp, AXURL, AXIdentifier`); `AXEnabled`/`AXFocused` only as CFBoolean; position/size/frame only when `AXValue` type 1/2/3; frame fills position/size only if still nil; `focused` tri-state; action names always fetched, `[]` on error; `AXFullScreen` only for `AXWindow`. |
| Low-level read | `(local: docs/re/notes/system-ax-read.md:79-86)` | `MacCapture.SystemAXReader.read` `0x1000ebf78` | Unconditional `AXUIElementSetMessagingTimeout(element, 0.2f)` before every read. |
| Single vs multi API | `(local: docs/re/notes/system-ax-read.md:89-143)` | `copyAttribute` `0x1000ebde0`, `copyAttributes` `0x1000ebe68` | One name → `AXUIElementCopyAttributeValue`; more → multi-copy with options 0. |
| Error asymmetry | `(local: docs/re/notes/system-ax-read.md:206-219)` | `AXValueCreate(5, …)` | Single-attribute failure yields `AXValue` type 5 (AXError); multi-attribute failure yields nil (dropped). |
| AX page arguments | `(local: docs/re/notes/get-app-state.md:250-287)` | `ServiceIPC.AXPageRequest.error` `0x1002445f8` | `offset` 0…4000, `limit` 1…1000 (default 120); `offset>0` requires `snapshot_id`; pagination requires `mode=ax` and an explicit app/pid. |

### Rendering

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| App-state renderer | `(local: docs/re/notes/render-app-state-behavior.md:11-16)` | `renderAppState(bundleID:windowTitle:mapping:screenshotAvailable:preferNativeSheet:view:onNodeLine:)` `0x10005d0c0` | Pure formatter over a pre-captured snapshot; no AX, CG, screen capture, or timers. |
| Header and identity lines | `(local: docs/re/notes/render-app-state-behavior.md:54-59)` | — | `"# " + (trim(bundleID) or "App") + " App State"`; `- app:`, `- bundle_id:`, `- pid:`, `- window_title:` emitted only when non-empty. |
| Surface / flags / truncation | `(local: docs/re/notes/render-app-state-behavior.md:61-72)` | `activeSurfaceMetadata` `0x1000533fc`; `lossyTruncationReasons` `0x100059510` | `- active_surface:`, `- active_surface_title:`, `- parent_window_id:`, `- is_modal:`, `- element_count:`; `is_electron` always, `has_cef` only when true; `- truncated: false` or `- truncated: true [a, b, c]`. |
| Bounds / screenshot lines | `(local: docs/re/notes/render-app-state-behavior.md:73-79,158-159)` | — | `captured_bounds` vs `window_bounds`, values as truncated ints + `" (screen points)"`; screenshot absent → 40-byte `- screenshot: none — no image attached` + 161-byte window-local legend; present → `- screenshot: W×H px` + 112-byte screenshot-pixel legend. |
| Windows block | `(local: docs/re/notes/render-app-state-behavior.md:80-86)` | window record stride 0x38 | Emitted only when `windows.count >= 2`; per-window `[primary\|main\|other] window_id=<u32> "<title>" @x,y w×h`; `(untitled)` when empty. |
| Node line and page | `(local: docs/re/notes/render-node-page.md:51-139,153-176)` | `renderNodePage(offset:limit:onNodeLine:)` `0x10005fb98`; `escapeLineBreaks` `0x10005c7fc` | `("  " × depth) + "- " + escaped description`; fenced with ` ```text `; newline-class chars become two bytes `\` `n`; `offset >= count` or `limit == 0` → empty string; negative values trap. |

### Electron / Chromium

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| App identity detection | `(local: docs/re/notes/get-app-state.md:107-110)` | `AXTree.detectAppInfo(pid:)`, `AppInfo.hasChromiumInputSurface`, `isChromiumBrowserBundle(_:)` | Classifies Chromium-like apps before snapshotting; output flags `is_electron`, `has_cef`, `has_chromium_input_surface`. |
| Bundle framework inspection | `docs/re/data/sym-addr-demangled-all.txt:27114-27117,26957`; `docs/re/data/sym-addr-demangled.txt:239-251` | `AXTree.inspectBundleFrameworks(_:inspectCEF:inspectElectron:directoryEntries:bundleIdentifier:)` `0x100036524`; `MacCapture.AppFrameworks.inspect(_:directoryEntries:bundleIdentifier:)` `0x10010bd90`; `AppInfoDependencies.directoryEntries` `0x1000339e4`; `AppInfoDependencies.bundleIdentifier` `0x100033be4` | Reads `<bundle>/Contents/Frameworks`; exact entries `Electron Framework.framework` and `Chromium Embedded Framework.framework` set `is_electron`/`has_cef`. The source's exact fallback order and `bundleIdentifier` closure use are unrecovered (RD-37); target policy is framework-first with label-marker fallback only when inspection is unavailable. |
| Chromium AX priming | `docs/KIMICU-HOW-IT-WORKS.md:384-386`; `(local: docs/re/notes/get-app-state.md:107-110)` | `BackgroundInput.primeChromiumAX(pid)` | Called conditionally **before** the snapshot on the same capture path; primer internals are observation-only. |
| Flag consumption | `(local: docs/re/notes/set-value.md:117,216)` | `shouldRouteSetValueThroughElectronTextPath(...)` | The Electron/CEF flags are load-bearing for action routing, not cosmetic. |

### Snapshot/page store

The store, 60 s page lease, pinning, and binding errors are specified once in
[Control plane → Snapshot store](#snapshot-store-paging-pinning). Observation adds only the payload
shape and the capture-side call chain:

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| `AxSnapshot` payload | `(local: docs/re/notes/snapshot-lookup.md:224-248)` | struct 0x78, 11 fields | `pid`, `app`, `rootIdx`, `nodeCount`, `truncated`, `truncationReasons`, `nodes`, `windows`, `primaryWindowID`, `axHostWindowID`, `elements`; `AxNode` stride 0xc0. |
| Capture call chain | `(local: docs/re/notes/get-app-state.md:114-124)` | `ToolRouter.snapshotForObservation(pid:windowID:menuCommandRoot:traversalMode:)` | Called for the primary target, the cached/page root, and each extra window. |
| Screenshot anchor | `(local: docs/re/notes/screenshot-anchor.md:11-56,95-149)` | `ScreenshotAnchorStore.anchor(pid:window:)` `0x1002da758` | Exact inner-map hit for an explicit id, else the pid's most recent anchor, else the first dictionary entry; record 0xc0 (`mapping` 0x30, `window` 0x60, `screenshotID`, `renderedWindowFrame`); no TTL inside the store. |
| Anchor freshness | `(local: docs/re/notes/screenshot-anchor.md:215-220)` | `ScreenshotAnchorPolicy.anchorIsFresh(...)` `0x1002db0ac` | Caller-side freshness (e.g. 2.0 s epsilon in `drag_paths`); store is not internally synchronised — callers hold a lock. |

### ScreenCaptureKit

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Capture coroutine | `(local: docs/re/notes/screenshot-capture.md:6-24)` | `Screenshot.Screenshot.capture` `0x100204524` (resume `0x100204560`) | `async throws -> CaptureResult`; args `mode, cropToRect, windowID, subregion, detail, maintainWindowCapture, captureSessionOwner, progress`. |
| Screen-recording preflight | `(local: docs/re/notes/screenshot-capture.md:62-78)` | `CGPreflightScreenCaptureAccess` in the resume body | `false` ⇒ throw screenshot error case 2; no retry, no system prompt, no recovery path. |
| Mode dispatch | `(local: docs/re/notes/screenshot-capture.md:80-135)` | `CaptureMode` switch `0x1002122c4`, 5-entry table | Tag 0 window-by-id, 1 app-by-pid (smart target), 2 window-by-id ignoring shadows, 3 subregion, 4 display. |
| Content query | `(local: docs/re/notes/screenshot-capture.md:89-102)` | `getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:completionHandler:` | Exclude-desktop **false**, on-screen-only **true**; awaits the shareable-content cache and a geometry-validated capture cache. |
| Geometry validation | `(local: docs/re/notes/screenshot-capture.md:121-129)` | `displayWithMaxOverlap` `0x100212dc`, `screenRegionGeometry` `0x1002124a8`, `backingScaleFactor` `0x100212794` | Intersect with display; null or sub-1×1 region ⇒ `region <CGRect> intersects no display`; offset to a display-local source rect. |
| Stream configuration | `(local: docs/re/notes/screenshot-capture.md:137-161)` | `SCContentFilter` / `SCStreamConfiguration` setters | `width/height = trunc(backingScale × rect.size)` with overflow/NaN guards; `showsCursor=0`; shadow flags; `sourceRect` for sub-regions. |
| Capture call | `(local: docs/re/notes/screenshot-capture.md:163-177)` | `SCScreenshotManager.captureImageWithFilter:configuration:completionHandler:` | Single-shot; leased session pool only when `maintainWindowCapture && window != nil`. |
| Auth-dialog masking | `(local: docs/re/notes/screenshot-capture.md:198-205)` | `AUTH_MASK_BUNDLES` `0x100699808`, `applyMasks` `0x100212a84` | Windows of `com.apple.SecurityAgent` and `com.apple.LocalAuthentication.UIAgent` intersecting the display are blanked. |
| Crop and errors | `(local: docs/re/notes/screenshot-capture.md:189-195,283-313)` | `cropWindowImage` `0x100212f10`, `cropToWindow` `0x100212ca8` | Crop miss ⇒ `requested window crop is outside the captured display` (case 1); error taxonomy case 0 message / 1 crop / 2 permission. |
| No retries or timers | `(local: docs/re/notes/screenshot-capture.md:279-281,315-318)` | — | No timeouts, sleeps, retry counts, or frame caps inside `capture`. |
| Tool capture budget | `(local: docs/re/notes/get-app-state.md:125-140)` | uptime + cancellation remaining | `uptime + 10.0 s` hard cap when no cancellation token; at most 3 extra windows. |
| Readback capture | `(local: docs/re/notes/get-app-state.md:141-161)` | `WindowReadbackCapture.withExistingCapture`; `BoundedScreenshot.bounded` | Yields `BoundedScreenshot {bounded, anchor, refreshedAccessibility, isBlank}`; diagnostics: withheld-editor 342 B, fully-occluded 201 B, Qt modal, on-screen warning when fraction < 0.999. |
| Tool permission gate | `(local: docs/re/notes/permissions-ensure.md:72,90,103)` | `ensurePermissionsSync(needsAX:needsScreen:)`, `permissionFailure(_,1)` | AX + screen probes run unconditionally; `mode=image` skips only the AX probe. |

Target note: the service's capture remains ScreenCaptureKit; the app's own visual-conformance route
captures are separate and own-code (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: in-process
layer render primary for layer-backed views, `cacheDisplay` fallback, no `/usr/sbin/screencapture` or
subprocess, no TCC grant), driven by the `ANTON_CU_UI_*` / `ANTON_CU_CAPTURE_WINDOW` verification
hooks via `scripts/capture-app.sh` and `scripts/visual-conformance.sh`.

### Screenshot attachments

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| JPEG encode | `docs/KIMICU-HOW-IT-WORKS.md:397`; `(local: docs/re/notes/screenshot-capture.md:194,223)` | `Screenshot.encodeCapture(_:sampledRectInWindow:detail:)` `0x100213d80` | Called after masking/cropping; `detail` selects quality; ImageIO JPEG encode; encoder body not decompiled. |
| Capture result | `docs/KIMICU-HOW-IT-WORKS.md:393-394` | `CaptureResult {imageData, pixelWidth, pixelHeight, sampledRectInWindow, isBlank}` | Copied to sret; `ScreenshotDetail` selects longest/shortest edge. Target note: a successful primary `get_app_state` capture populates `- screenshot: W×H px` (and `screenshot_width`/`screenshot_height`); failures keep the D-38 typed-failure path. |
| Top-level attachment | `(local: docs/re/notes/uds-send-result.md:119-142)` | `sendResult` | `image_b64` removed and base64-decoded; 5-key dict `id:"screenshot"`, `screenshot_id` (fallback `"screenshot"`), `mime_type:"image/jpeg"`, `byte_length`, `data_base64`. |
| Per-window attachments | `(local: docs/re/notes/uds-send-result.md:144-166)` | `sendResult` | `id = "screenshot:"+window_id` (fallback index), plus `screenshot_id`, `window_id`, `mime_type:"image/jpeg"`, `byte_length`, `data_base64`; deduped when the id equals the top-level screenshot id. |
| Declared schema | `docs/REA-FINDINGS.md:154`; `docs/KIMICU-HOW-IT-WORKS.md:104` | `RuntimeAttachment {id, mimeType, byteLength, sha256?, dataBase64?}` | Declared optional `sha256` is **never populated**: the constructed dict has five keys and no hash call. |
| Response cap | `(local: docs/re/notes/uds-send-result.md:200-207)` | `RuntimeResponseEncoding.prepare` | Over 8 MiB ⇒ close, no error frame. |

---

## Input plane

Input injection and the input-adjacent tool plane: the substrate, the shared entry contract, the
context-menu recovery lifecycle, and the pending-editor-write gate.

### Substrate

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Public input path | `docs/REA-FINDINGS.md:75`; `docs/KIMICU-HOW-IT-WORKS.md:348-349` | `CGEventPostToPid` import | Events are created, field-set, and posted **to a pid only**; no `CGEventPost`, no IOHID, no cursor warp; the real cursor never moves. |
| SkyLight load | `docs/REA-FINDINGS.md:83-85` | module `SkyLight`, 27 symbols, resolved at runtime | `dlopen`/`dlsym`; every user resolves lazily and degrades when a symbol is missing. |
| SkyLight wrappers | `docs/KIMICU-HOW-IT-WORKS.md:350-355` | `focusWindow`, `focusWindowWithoutRaise`, `activateProcessNoRaise`, `defocusWindow`, `bringToFrontRaising`, `restoreFrontNoWindows`, `postEventToPid`; SPI `SLPSPostEventRecordTo`, `SLPSPostEventToProcess`, `SLPSSetFrontProcessWithOptions`, `SLPSReleaseKeyFocusWithID`, `_SLPSGetFrontProcess`, `SLSEventAuthenticationMessage`, `CGEventSetWindowLocation` | Private focus/activation/post layer; one `swift_once` per symbol bundle with a cached NULL-checked pointer. |
| Signed keyboard | `docs/KIMICU-HOW-IT-WORKS.md:356-357`; `(local: docs/re/pdg/pdg-signed_keyboard.c:20-104)` | `SignedKeyboard.try.Post(pid:event:)` | `KIMI_CU_SIGNED_KEYBOARD=0` disables; requires a resolved symbol bundle; sign → setter → poster; returns 0 on any missing piece. |
| SkyLight availability gate | `(local: docs/re/notes/ctxmenu-init.md:64,70-73)` | `SkyLight.canReleaseTemporaryKeyFocus` `0x100438948` / `isAvailable` `0x100438964` | Availability = cached function pointer non-NULL; hard precondition for menu recovery. |

### Shared entry contract

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Result envelope | `(local: docs/re/notes/click.md:38-46)`; `docs/KIMICU-HOW-IT-WORKS.md:338-340` | `ServiceIPC.OkResult`, 0x141 = 321 B | Same contract as the tool-engine section; observed error codes `stale_window`, `native_sheet_guard`, `ax_window_move`, `unverifiable`. |
| Decode failure | `(local: docs/re/notes/press-key.md:54-67)`; `(local: docs/re/notes/select-text.md:90-103)` | literal `"bad args"` | Every input tool collapses decode failure to `{ok:false,error:"bad args"}` with no decoder text. |
| AX/permission gate | `(local: docs/re/notes/select-text.md:113-126)` | `ToolRouter.gateAX` `0x1003d8894` → `resolvePid` `0x1003e1684`, `ensurePermissionsSync` `0x100298cd4`, `permissionFailure` `0x100298a0c` | Returns `Result<Int32, ToolFailure>`; failure carries `PermissionRecovery{permission,entrypoint,retry_after}`; downstream uses the resolved pid. |
| Window/snapshot preflight | `(local: docs/re/notes/click.md:360-381)` | `ToolRouter.prepareExplicitActionWindow` `0x1002fbecc` | `(pid, windowID?, screenshotID?, needsSnapshot, needsGeometry, burst?) -> ToolFailure?`; every caller returns a non-nil failure verbatim. |

### Per-tool behaviour

| Tool | Evidence | Recovered symbol / address | Contract |
|---|---|---|---|
| `click` | `(local: docs/re/notes/click.md:130-354)` | `ToolRouter.click` `0x100305dcc`; `clickDeliver` `0x1003078c0` | Explicit channel skips menu/AX/anchor; auto path releases public click, tries menu command, drops the cached element, tries indexed semantic AX press unless `webTextFocus`, takes the anchor under the router lock, validates burst, resets pending state, then `clickDeliver`; non-ok plus matching recovery owner stops recovery; tail records burst. Delivery helper bodies not decompiled. |
| `type_text` | `(local: docs/re/notes/type-text.md:56-156)` | `typeTextAdaptiveImpl` `0x1003f800c`; base `typeText` `0x1003e379c` | Pre-read detects "content already present"; delegate write; verify raw, then normalised, then placeholder-prefix-stripped; renderer/non-`AXTextArea` gets one AX redelivery + 1.2 s sleep + re-read; success sets `verified`, `verification_required:"screenshot"`; responsive-surface set under a lock. |
| `press_key` | `(local: docs/re/notes/press-key.md:69-147)` | `pressKey` `0x10034fe58`; `pressKeyBatchTokens` `0x10034c9b8`; `pressSingleKeyWithPanelWitness` `0x1003503a0`; `deliverKeyBatch` `0x1003565a0` | Tokenises on Unicode whitespace; routes on token **count**; single path captures an open-panel baseline; batch loops with dispatch timestamps; `BackgroundInput.bgPressKey` `0x100082648` owns delivery. |
| `scroll` | `(local: docs/re/notes/scroll.md:119-211)` | `scroll` `0x1003cc254`; `scrollImplChecked` `0x1003cd140` | Visible fraction < 0.002 triggers park: focus the indexed element via `AXFocused`, or resolve the screenshot point to a text element, acquire focus without raise, sleep 0.8 s, scroll, release lease, unpark even on throw; the worker re-parses the original JSON bytes. |
| `set_value` | `(local: docs/re/notes/set-value.md:70-198)` | `setValue` `0x1003d3d28` | Native-sheet fast path; pending-editor guard operation 11; CEF role re-dispatch as `type_text`; Electron staged replacement, legacy when `KIMI_CU_SET_VALUE_AXWRITE_FIRST=0`; non-Electron focus-click then `AXValue`; readback 2.0 s at 0.1 s. |
| `select_text` | `(local: docs/re/notes/select-text.md:145-307)` | `selectText` `0x1002faed8` | Cached index required; `recordAction` kind 10 with overlay; text mode wins, range mode sets `AXSelectedTextRange`; returns `{ok:true}` and discards the selected string. |
| `perform_secondary_action` | `(local: docs/re/notes/secondary-action.md:47-129)` | `secondaryAction` `0x1002f9490` | Snapshot handle map (node stride 0xc0); three-pass action match; menu-bar/no-context targets go semantic; context-menu targets pass the native-sheet guard and arm recovery; menu verification 5 × 0.08 s. |
| `paste` | `(local: docs/re/notes/paste.md:64-161)` | `paste` `0x1003a8d2c`; `runPreparedPaste` `0x1003aaa9c` | Window precedence; pending-editor guard; focus acquisition and host-window ownership; snapshot value + selected range; synthetic activation with renderer preparation when an `AXWebArea` ancestor exists within 64; revalidate identity, termination, frontmost, and focus state; deliver; end activation. Delivery layer not decompiled. |
| `drag` | `(local: docs/re/notes/drag.md:55-209)` | `drag` `0x100331638` | Anchor only with a window id; permission only when no burst; title-bar gate → `AXPosition` write, 50 ms, ≥2.0 pt verify, else synthetic; `bgDrag` gates on `SkyLight.windowLocationAvailable()`, steps default 10. |
| `drag_paths` | `(local: docs/re/notes/drag-paths.md:63-172)` | `dragPaths` `0x100332eec` | Full preflight (pid, anchor, burst, permission, pending writes); freshness 2.0 s; cursor guard default on; front-gated process activation; folds `delivered/total/ms`, error joins `" paths failed"` / `"rejected: "`. |
| `debug_tap` | `(local: docs/re/notes/debug-tap.md:40-171)` | `debugTap` `0x10040cf44`; `DebugTap.start` `0x10026b3a8` | Session listen-only tap on one pid; mask skips type 0x40; registry under a lock; `asyncAfter` auto-stop; writes `/tmp/kimicu-pidtap-<pid>.log` (target path: `/tmp/anton-cu-pidtap-<pid>.log`) with type/keycode/flags or mouse location lines. |
| `activate_window` | `(local: docs/re/notes/activate-window.md:44-177)` | `activateWindow` `0x10039c61c`; `bindWindowForActivation` `0x10039c368` | Window-id or pid target; AX gate; front-pid before/after; background activation; binds window for later input; effect literal quirk. |
| `launch_app` | `(local: docs/re/notes/launch-app.md:51-106)` | `launchApp` `0x1003a2b5c` | The only launch site is `resolvePid(allowLaunch:true)`; `activates=false`, ≤2 s wait; `ax_error` remains nil despite a pid in its payload. |

### Context-menu recovery

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Construction | `(local: docs/re/notes/ctxmenu-init.md:1-59)` | `ContextMenuRecovery.init(pid:window:owner:delivery:)` `0x100266888` | Deadline = uptime + **2.5 s**; allocates a recursive lock, zeroes flags, no timers or observers armed. |
| Gates | `(local: docs/re/notes/ctxmenu-init.md:61-143)` | `SkyLight.canReleaseTemporaryKeyFocus`; `NSRunningApplication` identity; `focusedWindow(pid:)` `0x10026a488` with 0.1 s AX timeout; `CGEventSourceButtonState` | Require the SPI, target alive and matching launch date, front app a different live pid, a resolvable front window id, and no mouse button down. |
| Order snapshot | `(local: docs/re/notes/ctxmenu-init.md:145-204)` | `windowOwner` `0x10026a1dc`; `order()` `0x10026a5e0`; `physicalClicks()` `0x10026a358` | Owner must equal pid; front window must differ; both ids on-screen; stores launchedAt, front identity, front window, cursor, click counters, initial order. |
| Start | `(local: docs/re/notes/ctxmenu-start.md:36-138)` | `start()` `0x1002671d8` | Arms an activation notification, spawns a named thread, schedules the absolute deadline, waits 0.5 s on a semaphore; returns `!stopped && loop != nil`. |
| Tap filter | `(local: docs/re/notes/ctxmenu-start.md:188-247)` | `CGEventTapCreate(2,0,1,0x200000,…)`, listen-only, interest `1<<21` | Annotated-session tap; accept type 0x15, field 0x40 == 0xf102, field 0x49 == pid, field 0x47 a non-zero window id; store it as `pendingToken`; return the event unchanged. |
| Maintain | `(local: docs/re/notes/ctxmenu-maintain.md:33-112)` | `maintain` `0x100268630` | 20 ms tick; deadline ⇒ stop; release if ready; guard identity unchanged; focused window must equal the saved one; then raise and stop. |
| Guard | `(local: docs/re/notes/ctxmenu-maintain.md:133-189)` | `identityAndUserUnchanged` `0x100268afc` | False if deadline passed, app gone/relaunched, window owner changed, frontmost identity changed, cursor moved ≥1.0 pt, any button down, or HID click counters changed. |
| Stop | `(local: docs/re/notes/ctxmenu-stop.md:54-138)` | `stop()` `0x100267ebc` (0x274 B) | Under the lock: log once, set stopped/abandoned, stop the run loop, detach and remove the observer after unlock; idempotent. |

### Pending editor writes

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Assessment | `(local: docs/re/notes/pending-writes-assess.md:1-29)` | `PendingEditorWrites.assess(...)` `0x10029441c` | Called before every editor write (`type_text`, `press_key`, `paste`, `set_value`). |
| State | `(local: docs/re/notes/pending-writes-assess.md:69-172)` | `entries: [Scope: Entry]`; `Scope {pid, launchDate, window?}`; `Operation {edit(text,clear,format), returnKey, other}` | Scope equality includes launch date and window, so a relaunched app starts clean. |
| Decision ladder | `(local: docs/re/notes/pending-writes-assess.md:174-253)` | tags 0 blocked, 1 acknowledged, 2 acknowledgedTransformation, 3 acknowledgedUnverified, 4 allow | No scope → blocked if any record for the pid, else allow; unknown scope → allow; reconciliation/confirmation branches decide acknowledged vs store-correction vs blocked; continuation requires an `edit` with `format == "text"`. |
| Formatting rule | `(local: docs/re/notes/pending-writes-assess.md:291-298)` | literal `"text"` | `requiresFormattingVerification = edit && format != "text"`. |
| Replay predicate | `(local: docs/re/notes/pending-writes-is-replay.md:1-118)` | `isReplay(_:original:expected:)` `0x1002978b0` | True if the operations are identical; else equal text and format and (`clear == false` **or** `expected == text`); the `clear` asymmetry is contractual. |

---

## Lifecycle, permissions & UI

Process model, on-disk state, TCC permission flow, desktop-access toggle, panel routes, menu-owner
tokens, and install/update.

### Process model

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Single binary, dual role | `docs/KIMICU-HOW-IT-WORKS.md:15-16` | `kimi_cu_main` | One Mach-O is both the `LSUIElement` menu-bar app and the per-user daemon started as `kimi-cu service`; no separate daemon executable. |
| Menu-bar accessory | `docs/KIMICU-HOW-IT-WORKS.md:15`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:65-73` | `ControlPanelPresenter.togglePanel` `0x1004a7798`; `statusItem` +0x40 | No Dock icon; clicking the status item toggles the panel. |
| Launch agent plist | `docs/KIMICU-HOW-IT-WORKS.md:17-22` | `Contents/Library/LaunchAgents/ai.kimi.cu.service.plist` | `ProgramArguments = [kimi-cu, service]`; `MachServices = {ai.kimi.cu.service = true}`; `RunAtLoad = false`; `ProcessType = Interactive`; `AssociatedBundleIdentifiers = [ai.kimi.cu]`. |
| Agent registration | `docs/KIMICU-HOW-IT-WORKS.md:471-472` | `LaunchAgent.install()`, `uninstall()`, `statusString()`, `shouldUseSMAppService(codesignOutput:spctlExitCode:)`, `prepareRuntimeForRollback()` | `SMAppService` register/unregister; path chosen from codesign output and spctl exit code; typed `Result<InstallResult, LaunchAgentError>`. |
| Mach service / XPC | `docs/KIMICU-HOW-IT-WORKS.md:23-25,53-59`; `docs/REA-FINDINGS.md:41-46` | `startServiceListener`; `ServiceListenerDelegate` `0x10064dd00`; `listener(_:shouldAcceptNewConnection:)` `0x1002e79c4` | One Mach service `ai.kimi.cu.service`; two XPC protocols (`KimiServiceXPC`, `RRServiceXPC`). |
| XPC peer validation | `docs/KIMICU-HOW-IT-WORKS.md:53-59,484-492` | `PeerValidator.isTrusted(pid:)` | Untrusted peer → rejection line to stderr, connection not resumed; trusted → interface, exported `ServiceHandler`, invalidation/interruption handlers, `resume()`. Team `2J9472RW75`. |
| Service XPC surface | `docs/REA-FINDINGS.md:41-46` | `performWithContextWithTool:args:context:reply:` `0x1002e5604` (Swift `0x1002e3b20`); `performWithTool:args:reply:` `0x1002e4c60`; `permissionStatusWithReply:`; `recordingPermissionStatusWithReply:`; `showRecordingAccessibilityGuideWithReply:`; `ensurePermissionsWithNeedsAX:needsScreen:reply:` `0x1002e626c`; `showCursorWithX:y:`; `hideCursor`; `runtimeSocketStatusWithReply:`; `recordingCapabilitiesWithReply:`; `recordingRequest:reply:` | Eleven selectors; the recording protocol exposes `recordWithCommand:reply:`, `startWithNotificationWithTarget:reply:`, `completedRecordingWithStartedAt:reply:`, `permissionStatusWithReply:`. |
| UDS runtime server | `docs/KIMICU-HOW-IT-WORKS.md:61-91` | `RuntimeSocketServer` `0x100663ed8`; `init(path:tokenPath:runtimeVersion:peerPolicy:approvalTokenPath:approvalToken:healthCheckInterval:executableURL:)` `0x1002ca31c`; `start()` `0x1002ca0b8` | Protocol `KimiCU-UDS-1`, version 1; watchdog 15.0 s; `listenFD = -1` initially; same-user + token gate. |

### State layout

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Install identity | `docs/KIMICU-HOW-IT-WORKS.md:29-41` | `InstallationIdentity.CUInstallation.current` `0x1000c27c4`; `init(bundleIdentifier:)` `0x1000c2600` | Hashable identity carrying bundle/display/service/MCP/plist names and the state, socket, token, overlay, support, and app paths. |
| State directory | `docs/KIMICU-HOW-IT-WORKS.md:36,48` | `stateDirectory(home:)` `0x1000c2cdc` | `~/Library/Application Support/KimiCU`. |
| Socket, token, lock | `docs/KIMICU-HOW-IT-WORKS.md:37-38,48-49` | `socketPath(home:)` `0x1000c2e58`; `tokenPath(home:)` `0x1000c2e6c` | `runtime.sock` (mode `srw-------`), `runtime.sock.lock`, `runtime.token` (36-byte UUID, mode `0600`); two install identities (`KimiCU`, `KimiCU Preview`). |
| Desktop-access state | `docs/KIMICU-HOW-IT-WORKS.md:45-47` | `DesktopAccessSettings.read(from:)` `0x1000c3b5c`; `setEnabled(_:at:)` `0x1000c3b60`; `url` `0x1000c3910` | JSON decoded into `UnifiedState`; enabled iff the array contains `computer-use`; writes serialised by `SettingsFileLock.withExclusiveLock`; exact filename not recovered. |
| Recording state | `docs/KIMICU-HOW-IT-WORKS.md:419-421` | `RecordingService`, `SessionStore`, `JSONLStore` | `~/Library/Application Support/kimi-record-replay/recordings`; `events.jsonl` (schemaVersion 2), `session.json`; separate from the service state directory. |

### Permissions

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| PermissionFlow | `(local: docs/re/notes/permissions-ensure.md:21-25,232-234)` | `PermissionFlow.shared` `0x10012e70c`; fields `controller` +0x10, `timer` +0x18, `model` +0x20, `waiters` +0x28 | One singleton, one optional onboarding controller, timer, model, and an unbounded waiter array. |
| Permission kinds | `(local: docs/re/notes/permissions-ensure.md:75-88)`; `docs/KIMICU-HOW-IT-WORKS.md:442-443` | `PermissionKind`; `Permissions.unmetPermissions(needsAX:needsScreen:ax:screen:)` | Observed raw values `"accessibility"` and `"screenRecording"`; input monitoring is documented but its raw string and probe site are not recovered. |
| `ensure` | `(local: docs/re/notes/permissions-ensure.md:21-25,55-135)` | `PermissionFlow.ensure(needsAX:needsScreen:timeout:completion:)` `0x10012e74c` | Probes `AXIsProcessTrustedWithOptions` (prompt **false**) and `CGPreflightScreenCaptureAccess` unconditionally; satisfied → synchronous `completion(ax, screen)`; otherwise append a waiter and start a 0.5 s repeating poll timer; each completion fires exactly once, including at timeout with unsatisfied values. |
| Caller timeout | `(local: docs/re/notes/permissions-ensure.md:236-249)` | `ServiceHandler.ensurePermissions(needsAX:needsScreen:reply:)` `0x1002e5dcc` | Calls `ensure(..., timeout: 240.0)` after checking trust and notifying a global "permissions needed" hook. |
| `guide` | `(local: docs/re/notes/permissions-ensure.md:213-230)`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:289`; `docs/re/pdg/pdg-permission_guide.c:54-145` | `PermissionFlow.guide(_:sourceFrame:timeout:completion:)` `0x10012eff4`; `PermissionModel.startGuiding(kind:)`; `OnboardingController.showGuideOnly`; `PermissionModel.restartForScreenRecording` | Probes; if unsatisfied builds a permission model, shows the onboarding card/guide beside the Settings window, then appends a waiter and starts the timer; already satisfied → immediate completion. The target splits this into the first-run card (card only at launch, never opening Settings) and a single non-activating floating guide panel shown only on explicit user start, which probes first and short-circuits when both required permissions are already granted (nothing opens); the guide panel docks 16 pt to the left or right of the System Settings window within the visible frame (never below), and the 27.4 pane/copy names are System & App Protection Override and Screen & System Audio Recording; the visible panel refreshes via a 0.5 s immediate `permissions.ensure` probe (`{needs_ax:false, needs_screen:false}`) and may open the next required pane on the Accessibility → Screen Recording flip once user-started (runbook rules 3/4, G-4). A verification-only presenter path (`showPermissionGuideForVerification`) shows the guide without probing or opening a System Settings pane and has no user-facing entry point. Guidance only: the user makes every grant. |
| Window tracker | `(local: docs/re/data/sym-addr-demangled-all.txt:16316-16842)`; `docs/REA-FINDINGS.md:33`; `docs/spikes/28-settings-deep-links-macos-27-4.md` | `SettingsWindowTracker` `settingsWindowCG()`, `computeDock(settingsCG:panel:screens:flipHeight:gap:)`, `start(panelSize:reposition:)`, `stop()` | Matches System Settings by window-owner PID whose `NSRunningApplication.bundleIdentifier` is `com.apple.systempreferences` and reads `kCGWindowBounds` only — never `kCGWindowName` (the title is nil without Screen Recording; owner/bounds are always returned). Docks the guide panel 16 pt to the left or right of Settings (the side with more room inside the screen `visibleFrame`), top-aligned with Settings, clamped within the visible frame and never below it, falling back to centered on the main screen; 30 Hz tracker. Target: `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Permissions/SettingsWindowTracker.swift`. |
| App drag source | `(local: docs/re/data/sym-addr-demangled-all.txt:16316-16842)`; `docs/REA-FINDINGS.md:33` | `Permissions.AppDragSourceView` (`NSDraggingSource`); `Permissions.DraggableAppRow` | Drags `NSBundle.mainBundle.bundleURL` as a file-URL pasteboard item with a 48×48 app icon (the Anton mark is the single identity) for the TCC list below macOS 27.3; on macOS 27.3+ the guide shows an informational app row and `+` → **Choose App** guidance instead with no drag affordance and no copy-path control. Target: `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Permissions/AppDragSourceView.swift`. |
| TCC identity | `docs/REA-FINDINGS.md:17-19`; `docs/KIMICU-HOW-IT-WORKS.md:486-487` | — | Developer ID hardened runtime, no entitlements; TCC grants bind to code identity, so a differently signed port must re-prompt and must not assume inherited grants. |

### Desktop access

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Read/write | `docs/KIMICU-HOW-IT-WORKS.md:45-47`; `(local: docs/re/pdg/pdg-desktop_access_read.c:16-60)` | `DesktopAccessSettings.read` `0x1000c3b5c`; `setEnabled` `0x1000c3b60` | JSON `UnifiedState`; `enabled` iff the array contains `"computer-use"`; writes under an exclusive file lock. |
| Tool gate | `artifacts/key-functions.txt:62`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:317-319` | `ToolRouter.run(... requiresDesktopAccess: Bool ...)` `0x1004077b8` | Desktop-driving tools are refused when desktop access is off; the design names the typed failure `desktop_access_denied`. |
| Panel state | `(local: docs/re/data/rea-dispatch.json)` | `ControlPanelModel._desktopEnabled`, `_desktopAccessError` | Published toggle state plus a typed write error. |

### Panel routes and states

Route origins: **evidence-backed** vs **proposal**. Test ids are frozen in the control spec
`mockups/src/screens/control-spec.json` (schema 2); screen files are design reference, not recovered UI.

| Route | Evidence | Recovered model / symbol | Contract |
|---|---|---|---|
| `01-panel-dashboard` | `mockups/README.md:63`; `mockups/src/screens/control-spec.json` (screen `01`) | `ControlPanelModel` `0x1006691b8`; `ControlPanelPresenter` `0x10064e050` | Computer apps on/off, Browser bridge, `Use Safari MCP` toggle and per-agent status (RD-15; test ids `toggle-safari-mcp`, `safari-mcp-status`), Safari automation status and user-initiated check (`safari-automation-status`, `check-safari-automation`; FDA-free `POST /session` probe, R-120), the Safari setup dialog (`open-safari-setup`, `safari-setup-dialog`, `close-safari-setup`, `safari-setup-done`, `safari-automation-steps`, `open-safari-settings`, `safari-driver-optional`, `copy-safaridriver-enable`; manual Safari Settings enable with a copy-only optional `/usr/bin/safaridriver --enable` command) and Restart-Safari dialog (`restart-safari-dialog`, `check-safari-restart`, `dismiss-restart-safari`, `open-safari`; RD-16, R-121), four detected agents (`toggle-agent-kimi`), permissions required, update status; other test ids `panel-dashboard`, `security-line`, `toggle-*`, `grant-permissions`, `open-settings`, `check-updates`. |
| `02-computer-apps` | `mockups/README.md:64`; `mockups/src/screens/control-spec.json` (screen `02`) | `ControlPanelModel` desktop/permission fields; `DesktopAccessSettings` | Desktop access on; turning off blocks new requests but lets an in-progress operation finish; accessibility / screen recording / input-monitoring rows (9 controls), a note that Safari automation needs no TCC permission (`computer-apps.note.safari-automation`); capability list; no Full Disk Access row. |
| `03-permissions-onboarding` | `mockups/README.md:65`; `mockups/src/screens/control-spec.json` (screen `03`) | `OnboardingController` `0x100656a88`; `PermissionFlow.guide`; `PermissionModel`; `SettingsWindowTracker`; `AppDragSourceView`; `DraggableAppRow` | First-run onboarding card (the separate first-run surface) plus the single floating guide panel (17 controls). The card shows at launch only and never opens System Settings; an explicit user start ("Grant permissions" or the card action) probes first and short-circuits when both required permissions are already granted (nothing opens), otherwise it opens the first unmet pane and shows the guide panel docked 16 pt to the left or right of the System Settings window within the visible frame (never below), top-aligned with Settings (tracked by owner PID/bundle id `com.apple.systempreferences` and `kCGWindowBounds` only, never `kCGWindowName`). Guidance only: the user performs every grant; no TCC prompt API, programmatic grant, `TCC.db`, `sudo`, private API or Bypass System Protections. Below macOS 27.3 the draggable app row (`AppDragSourceView`, `NSDraggingSource` bundle file URL; Anton mark as the app icon) feeds the TCC list; on macOS 27.3+ an informational app row and `+` → **Choose App** guidance replace it (no drag affordance, no copy-path control), with the 27.4 pane/copy names System & App Protection Override and Screen & System Audio Recording. Live advance Accessibility → Screen Recording → Done; "Finish & apply" terminates/relaunches; no Full Disk Access row (Safari automation needs no TCC permission). |
| `04-browser-bridge` | `mockups/README.md:66`; `mockups/src/screens/control-spec.json` (screen `04`) | `BrowserUseModel` `0x100668a38`; extension state fields | The single in-scope browser seam; see [Exclusions](#exclusions). |
| `05-agent-connections` | `mockups/README.md:67`; `mockups/src/screens/control-spec.json` (screen `05`) | `ControlPanelModel` agent-discovery fields | Detected / none; four per-agent connect switches (Claude Code, Codex, Gemini, Kimi Code; `agent-kimi`, `toggle-agent-kimi`); restart hint; copyable MCP stdio block and the Kimi Code config block. |
| `06-recording-hud` | `mockups/README.md:68`; `mockups/src/screens/control-spec.json` (screen `06`) | `RecordingOverlayPanel` `0x10064cad0`; `RecordingTimeLimit` | Floating pill: timer, Stop, Discard with confirmation; 30-minute limit is design intent (see Gaps). |
| `07-operation-preview` | `mockups/README.md:69`; `mockups/src/screens/control-spec.json` (screen `07`) | `OperationPreviewModel` `0x10066add8`; window `0x10064e480`; stack `0x10066af00` | Waiting / live / unavailable; paused secondary preview; retry; local-only caption. |
| `08-settings-updates` | `mockups/README.md:70,73-75`; `mockups/src/screens/control-spec.json` (screen `08`) | no original settings route recovered | **Design addition** (`origin: proposal` provenance; no visible Proposal block): general settings with the Anton mark as the fixed identity (no menu-bar icon chooser; the wire `menu_bar_icon` field is retained server-side and ignored by the shell), launch at login, language picker when more than one localization is present, user-initiated update check, privacy status, provenance row, Security entry, About. |
| `09-security-local-only` | `mockups/README.md:71,73-75`; `mockups/src/screens/control-spec.json` (screen `09`) | no original security view recovered | **Design addition** (`origin: proposal` provenance; no visible Proposal block): read-only posture — no telemetry, no cloud, loopback-only listeners, permission state (Accessibility / Screen Recording / Input Monitoring; no Full Disk Access), bridge authentication. |

The dashboard's design-addition ids — the two Safari toggle ids, the two automation ids, the Safari
setup-dialog ids, the Kimi Code switch and the four Restart-dialog ids — are registered in the
`control-spec.json` screen-01 block, and the Safari setup controls in the `04` block. The spec is the
frozen source: 136 controls across nine screens (35/9/17/22/16/7/8/10/12) with 312 copy keys (English
only), and the Anton mark is the single identity (app icon, panel logo, status item, guide row, drag
source). The Full Disk Access rows were removed from `02`, `03` and `09` in the 2026-12-31 zero-FDA
Safari revision.

Presenter surface: `NSPanel` subclass `ControlPanelWindow` `0x10064dfa0`; `ControlPanelPresenter`
owns the status item and both windows and remembers the route to return to after a permission guide.
`PanelNavigation` holds `_route`, `_bodyHeights`, `_backDestination`; route case names and heights are
not recovered.

### Menu-owner tokens

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Registry | `(local: docs/re/notes/menuowners-register.md:13-188)` | `RuntimeMenuOwners` `0x100663a48`; `entries: [String: Entry]` +0x10 | One registry per runtime server; no lock, no TTL, no capacity limit; opaque 72-char key. |
| Register | `(local: docs/re/notes/menuowners-register.md:42-71)` | `register` `0x1002b569c` | Mints two uppercase UUID strings concatenated with no separator (72 chars); inserts an `Entry(context:session:)`; infallible. |
| Resolve | `(local: docs/re/notes/menuowners-resolve.md:58-119)` | `resolve` `0x1002b5840` | Returns an entry iff the token exists, the stored context equals the probe context, and the input session is open; otherwise nil with indistinguishable failure reasons. |
| Connection cleanup | `(local: docs/re/notes/menuowners-remove.md:181-186)`; `(local: docs/re/notes/uds-close.md:130-139)` | `RuntimeSocketConnection.close()` `0x1002ced88`; owned token +0xd8 | On close, a non-empty owned token is removed from the registry; a borrowed owner +0xe8 is not released here. |
| Wire contract | `docs/KIMICU-HOW-IT-WORKS.md:120-122,334-337` | `register` / `resolve` | `context_menu_owner:"create"` mints and echoes a token; failure → `invalid_menu_owner`; `finish_cell` requires a live owner and no in-flight request; owner and finished-cell connections cannot invoke tools. |

### Install and update

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Custom updater | `docs/KIMICU-HOW-IT-WORKS.md:461-467` | no Sparkle symbols | Manifest check, state files `update-state.json`, `auto-upgrade-status.json`, `pending-upgrade.txt`, `manual-upgrade-v2.lock`; staging `$TMPDIR/kimi-cu-upgrade-<UUID>`; `ditto`/`rm`; `launchctl bootstrap` fallback; recovery journal + backup bundle. |
| Environment overrides | `docs/KIMICU-HOW-IT-WORKS.md:466-467` | `KIMI_CU_UPDATE_MANIFEST`, `KIMI_CU_UPDATE_STATE_DIR`, `KIMI_CU_NO_UPDATE_CHECK`, `KIMICU_SETUP_ALLOW_UNSIGNED` | Four keys; the last is a security-sensitive unsigned-setup override. |
| Anton-CU update path | `docs/ANTON-CU-DESIGN-AND-FLOW.md:556-570,658-660` | no original settings route | User-initiated only: check GitHub Releases → download and verify → stage under `$TMPDIR/anton-cu-upgrade-<UUID>` (mode 0700) → stop service, apply with backup/recovery journal, restart agent → roll back on failure. No background poll. All environment keys use the `ANTON_CU_` prefix (`ANTON_CU_UPDATE_MANIFEST`, `ANTON_CU_UPDATE_STATE_DIR`, `ANTON_CU_NO_UPDATE_CHECK`, `ANTON_CU_RECORDING_MAINTENANCE_FD`); no `KIMI_CU_*` variable is read. |
| Recording privacy filter | `docs/KIMICU-HOW-IT-WORKS.md:405-431` | `RecordFilter` | Owning contract is in [Record/replay](#recordreplay); this section does not duplicate it. |

---

## Record/replay

Capture + normalise + persist + action sidecar. There is **no playback engine** in the recovered
symbols; "replay" here means capture and durable attribution, not deterministic re-execution.

### Capture sources

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Event-tap recorder | `docs/KIMICU-HOW-IT-WORKS.md:411` | `MacCapture.MacEventTapRecorder`, metadata `0x100655b90`, 64 B; ivars `sink`@16, `queue`@32, `tap`@40, `source`@48, `runLoop`@56 | `init(sink:)`, `start() throws`, `stop()`; the single global mouse/key source; `map(type:event:) -> RecordedEvent?` returns nil for unrecorded types. |
| Accessibility observer | `docs/KIMICU-HOW-IT-WORKS.md:412,380-383` | `AXCaptureObserver`, metadata `0x1006551d0`, 296 B, 21 ivars | `AXObserverCreateWithInfoCallback` / add-notification / run-loop source; `start`, `stop`, `observe(pid:)`; recorder pid embedded so self-events are dropped. |
| Window watcher | `(local: docs/re/data/rea-demangled.txt:339-355)` | `AXWindowWatcher(debounceMs:maxWaitMs:minContentFrameIntervalMs:sink:isSuppressed:)` | Debounces window changes; `notifyChanged`, `start`, `stop`, `resetBaseline`; suppression precheck `(pid, app, window) -> Bool`. |
| Tree diff | `(local: docs/re/data/rea-demangled.txt:5486-5488)` | `AXTreeDiffer.diff(old:new:)`; `fullTree(lines:)` | First capture stores a full tree; later captures store a diff. |
| Capture bounds | `docs/KIMICU-HOW-IT-WORKS.md:160-162` | `AXTreeSnapshot.captureWindow(pid:maxDepth:maxNodes:options:reader:)` | 4,000 nodes, depth 63, 2 MiB text, 5.0 s traversal — the recorder's cost bounds. |
| Selection reader | `(local: docs/re/data/rea-demangled.txt:433-440)` | `AXSelectionReader.event(...)`, `itemsEvent(...)` | Bounded selected-text and item-list payloads become `RecordedEvent.selectedItems` / `selectedRange`. |
| Target resolver | `(local: docs/re/data/rea-demangled.txt:368-369)` | `AXTargetResolver.focused(pid:windowHint:)`, `resolve(at:pidHint:windowHint:)` | Resolves pid/window/element identity at capture time; travels in `RecordedEvent.target`. |
| Browser poll source | `docs/KIMICU-HOW-IT-WORKS.md:413`; `docs/KIMI-WEBBRIDGE-DAEMON.md:86` | `WebBridgeCaptureSource` `0x100655fe0`, 208 B; `Configuration(endpoint:requestTimeout:pollIntervalMs:)`; `make(service:coordinator:)` `0x1001067bc` | Loopback HTTP poll, default `127.0.0.1:10086`; request `{action, session, args{captureId, ownerToken, afterSequence, protocolVersion, excludedURLDomains, blockedURLDomains, limit}}`; response `{ok, data{capabilities{screenshots,topFrameOnly,semanticContext,rawDOM}, events, nextSequence, producerEpoch, latestSequence, firstAvailableSequence, droppedCount, protocolVersion}}`; `pollNow`, `start`, `stop(discard:)`, `drain`. |
| Browser window mapping | `(local: docs/re/data/rea-demangled.txt:495-511)` | `BrowserWindowMapper.resolve(_:)`, `binding(for:)` | `NativeWindow(pid, windowID, app, bounds, scale, launchDate, isOnScreen)`; a resolution either binds or carries a rejection. |
| Browser/native fusion | `(local: docs/re/data/rea-demangled.txt:6680-6697)` | `BrowserEventFusion.init(maxDelayMs:maxPendingEvents:maxPendingBytes:matchWindowMs:coordinateTolerance:)` | Holds browser events up to `maxDelayMs`, matches within `matchWindowMs` / `coordinateTolerance`; caps pending count and bytes. |
| `debug_tap` (diagnostic only) | `(local: docs/re/notes/debug-tap.md:1-8)` | `ToolRouter.debugTap` `0x10040cf44` | Separate from recording: writes no `RecordedEvent`, creates no session; must not be reused as the recorder. |

### Normaliser and persistence

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Canonical event | `(local: docs/re/data/rea-demangled.txt:5864)` | `RecordedEvent.init(...)` | 25 fields: id (UUID), timestampMs (Int64), kind, source, target, app, window, value, key, url, x, y, ax, mouseButton, clickCount, keyboardModifiers, noise, surface, secureInput?, mouseModifiers, dragDestination, selectedItems, selectedRange, pointerOffset, browser?. |
| Event kinds | `(local: docs/re/pdg/pdg-recordfilter_disp.c:40-59)` | `EventKind.rawValue: String` | Only `"session.started"` and `"session.ended"` are proven; other raw strings are not recovered. |
| Normaliser | `docs/KIMICU-HOW-IT-WORKS.md:408`; `(local: docs/re/data/rea-demangled.txt:6382-6394)` | `EventNormalizer.ingest(_:) -> NormalizerDecision` | Stateful per session: suppresses repeated keys, duplicate clicks/inputs, ineffective clicks, duplicate navigation, and selection re-emissions. |
| Normaliser options | `(local: docs/re/data/rea-demangled.txt:6553-6591)` | `NormalizerOptions` | Names: `repeatedKeyWindowMs`, `duplicateClickWindowMs`, `duplicateInputWindowMs`, `multiClickChainWindowMs`, `ineffectiveClickRadiusPx`, `ineffectiveClickWindowMs`, `duplicateNavigationWindowMs`; values not recoverable. |
| Keyboard reducer | `(local: docs/re/data/rea-demangled.txt:6399-6424)` | `KeyboardReducer.keyDown(...)`, `flush()`, `keyEquivalent(...)` | Coalesces printable runs into text input; `flush()` emits the pending event; owned by the coordinator. |
| Projector | `(local: docs/re/data/rea-demangled.txt:5956-5958)` | `EventProjector.project(_:)`, `restore(_:)`, `redactURL(_:)` | Lossless projection except restored optionality; URL redaction happens on the write path. |
| Persisted row | `docs/KIMICU-HOW-IT-WORKS.md:420`; `(local: docs/re/data/rea-demangled.txt:5967-5973)` | `PersistedEvent(...)` | One JSON object per line; `schemaVersion = 2`; `timestamp` is a String; nested mouse/keyboard/selection/diagnostic records. |
| Pipeline | `docs/KIMICU-HOW-IT-WORKS.md:408` | `RecordingPipeline.init(store:options:)` `0x1001efdd4`; `ingest` `0x1001eff68` | Owns the normaliser and JSONL store; tracks written-row byte offsets. |
| Session admission | `docs/KIMICU-HOW-IT-WORKS.md:407-410` | `RecordingService.ingest(_:expectedSessionID:)` `0x1001f1c14`; `start(filter:taskOnly:)` `0x1001f11f0`; `stop(reason:)` `0x1001f22f0` | Events whose expected session id does not match are dropped; start creates the session, stop finalises it. |

### Redaction and filtering

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Filter fields | `docs/KIMICU-HOW-IT-WORKS.md:415-418` | `RecordFilter.init(...)` `0x1001e1454` | `excludedApplications: Set<String>`, `excludedURLDomains: [String]`, `blockedURLDomains: [String]`, `excludePrivateBrowsing: Bool`, `recorderPID: Int32?`. |
| Presets | `(local: docs/re/data/rea-demangled.txt:5312-5340)` | `standard` `0x1001e1588`; `load(from:)` `0x1001e2000`; `defaultConfigURL` `0x1001e1d28`; `systemExcludedApplications` `0x1001e12b8`; `recorderBundleID` `0x1001e1304` | Static presets and a config loader that returns `(filter, error?)` without throwing; exact contents not recovered. |
| Event disposition | `docs/KIMICU-HOW-IT-WORKS.md:416-428`; `(local: docs/re/pdg/pdg-recordfilter_disp.c:34-120)` | `disposition(for:)` `0x1001e1614` | `session.started` / `session.ended` are suppressed; other kinds consult browser evidence, then delegate to the pid/app/window overload. |
| Target disposition | `(local: docs/re/pdg/pdg-recordfilter_pid.c:30-161)` | `disposition(pid:app:window:)` `0x1001e196c` | Order: own pid; excluded app; excluded URL domain; blocked URL domain; missing app; private browsing off; non-external-browser; private-window marker; default. Raw returns `0x00`, `0x43`, `0x02`, `0x01`, `0x80` (see Gaps — not ordinal case numbers). |
| Private browsing | `docs/KIMICU-HOW-IT-WORKS.md:422-424`; `(local: docs/re/pdg/pdg-recordfilter_pid.c:128-153)` | `excludePrivateBrowsing`; `privateWindowMarkers`; `BrowserEvidence.incognito` | Two independent signals: the browser bridge's `incognito` flag and marker substrings in a lowercased window title. |
| Browser surface | `(local: docs/re/data/rea-demangled.txt:5635-5648)` | `EventSurface.classify(app:window:)` `0x1001b9a2c`; `externalBrowserBundleIDs`; `isHTTPPageURL(_:)` | External browser vs native app vs HTTP page; known members include Safari, Safari Technology Preview, Brave; full sets not recovered. |
| Redactor | `docs/REA-FINDINGS.md:118`; `(local: docs/re/data/rea-demangled.txt:7263-7268)` | `Redactor.redact(String)`, `redact(String?)`, `redactLines(String)` | Internal file `RecordReplayCore/Redactor.swift`; patterns, replacement token, and line semantics are not visible. |
| Secure input | `(local: docs/re/data/rea-demangled.txt:558-560,7101)` | `RecordedEvent.secureInput: Bool?`; `RecordingCoordinator.secureInputProbe` | A probe polls the system; the flag is stamped on events and action targets; whether payload text is dropped or merely flagged is not proven. |

### Session, HUD, storage

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| Coordinator | `docs/KIMICU-HOW-IT-WORKS.md:429-431` | `RecordingCoordinator` `0x100655c88`, 664 B; `init(...)` `0x10010df64` | Fan-in for tap, window, and browser events; owns keyboard reducer, fusion, flush timers, held context, pending press, secure-input owner. |
| Overlay HUD | `(local: docs/re/data/rea-demangled.txt:628-650)` | `RecordingOverlayPanel` `0x10064cad0`, 48 B; `shared`; `show(onAction:)`, `hide()` | `NSPanel` + `NSTextField` + repeating `NSTimer` from `startedAt`; actions stop / discard / menu; discard threads `discard:true` through teardown. |
| Session record | `docs/KIMICU-HOW-IT-WORKS.md:419-421`; `(local: docs/re/data/rea-demangled.txt:5434-5485)` | `SessionMeta(id:startedAtMs:endedAtMs:endReason:eventsPath:suppressedEventCount:suppressedEventCounts:taskOnly:)` | `session.json` fields; `RecordingEndReason` and `SuppressionReason` raw strings not recovered. |
| Single-session lock | `docs/KIMICU-HOW-IT-WORKS.md:410` | `SessionLock.init(url:)`, `release()` | Per-session lock; `init` returns nil when already held; the service holds it for the live session. |
| Crash recovery | `(local: docs/re/data/rea-demangled.txt:6429-6440)` | `recoverInterruptedSessions(taskOnly:)` `0x1001f34f0`; `ProcessShutdown` | Startup scans sessions without a clean end; signal handlers run cleanup exactly once. |
| Time limit | `(local: docs/re/data/rea-demangled.txt:6751-6760)` | `RecordingTimeLimit.init(after:queue:onExpire:)`, `cancel()` | Dispatch timer fires `onExpire` once; the runtime receives the cap through `scheduleLimit`, it is not hard-coded (see Gaps). |
| Consent | `docs/KIMICU-HOW-IT-WORKS.md:188-190` | `RecordReplayMCPServer.init(...)` `0x1001697dc`; `pendingConsent(...)`; `CLIConsentGate.request(prompt:)` | The MCP front-end issues `elicitation/create` and holds start until answered; the service has no consent parameter — enforcement is front-end only. |
| `recording_task_id` | `docs/KIMICU-HOW-IT-WORKS.md:120-121,251`; `(local: docs/re/notes/uds-connection-handle.md:89-90)` | `InputSession.recordingTaskID`; `RecordedActionClient.taskID` | UDS `hello` accepts an optional UUID (invalid → `invalid_request` / `recording_task_id must be a UUID` and close); per-call context also carries `recording_task_id`; absent → nil. |
| Task-scoped receipts | `(local: docs/re/data/rea-demangled.txt:2541-2545,5087-5107)` | `CURecordingClient(taskID:...)`; `CURecordingRequest.taskID/taskOnly/expectedSessionID`; `scopedReceipts` | A recording started for a task returns a scoped receipt; a repeat request gets the cached reply. |
| Storage | `docs/KIMICU-HOW-IT-WORKS.md:419-421`; `(local: docs/re/data/rea-demangled.txt:5658-5669)` | `SessionStore.directory(for:)`, `eventsURL`, `metaURL`, `lockURL`, `writeMeta`, `readMeta`, `allMetas`, `scoped(toTask:)` | One directory per session: `events.jsonl`, `session.json`, lock file (names asserted in prose; symbols only provide the URLs). |
| JSONL store | `(local: docs/re/data/rea-demangled.txt:5345-5356)` | `JSONLStore.append(_:) -> UInt64`, `readAll()`, `truncate(toOffset:)`, `replaceAll(_:)`, `truncateToZero()` | Append-only; append returns the row's byte offset; truncate cuts a partial/discarded tail. |
| Action journal | `docs/REA-FINDINGS.md:36`; `(local: docs/re/data/rea-demangled.txt:5204-5231)` | `RecordingActionJournal` `0x100657630`, 72 B; `beginSession`, `begin(actionID:client:tool:taskID:)`, `started`, `finish`, `endSession(sessionID:discard:)` | Sidecar of the agent's tool calls with phase/outcome and parameter values; caps on queued items/bytes/pending actions; `actionsPath` from `sessionInfo`. |
| Activity lease | `docs/REA-FINDINGS.md:29`; `(local: docs/re/data/rea-demangled.txt:3438-3461)` | `RecordingActivityLease.acquireRecording(directory:)`, `acquireMaintenance`, `prepareForExec`, `inheritMaintenance(to:)` | Fences updates/exec while a recording or maintenance window is active; the descriptor can be inherited by a child. |

### Control surfaces

| Component | Evidence | Recovered symbol / address | Seam / contract |
|---|---|---|---|
| XPC recording methods | `docs/REA-FINDINGS.md:42-46` | `recordingCapabilitiesWithReply:`, `recordingRequest:reply:`, `recordingPermissionStatusWithReply:`, `showRecordingAccessibilityGuide(reply:)` `0x1002e59d4` | Client wrappers on the service protocol. |
| RR XPC | `docs/REA-FINDINGS.md:37,41` | `RRServiceXPC`; `record(command:reply:)` `0x10017660c`; `startWithNotification(target:reply:)` `0x100176d14`; `completedRecording(startedAt:reply:)` `0x100177278`; `requireIdleRecordingService(client)` | Command is a String on the XPC boundary; a second client is refused while one records. |
| Reply shape | `(local: docs/re/data/rea-demangled.txt:7317-7420)` | `RRRecordReply(ok, error, sessionId, eventsPath, metadataPath, startedAtMs, endedAtMs, observedAtMs, eventCount, endReason, recording, alreadyActive, suppressedEventCount, warning, actionsPath, actionCount, taskOnly)` | The wire field is `sessionId`, not `sessionID`; also `alreadyDelivered`, `completionNotification`, `buttonNotificationEnabled`. |
| MCP front-end | `docs/KIMICU-HOW-IT-WORKS.md:188-190` | `RecordReplayMCPServer.run(...)` `0x100169948`; `RecordingStopResult.make(_:environment:timeout:)` `0x1001716d8` | stdio JSON-RPC 2.0; tools `event_stream_start`, `event_stream_status`, `event_stream_stop`, `event_stream_start_task`; consent via `elicitation/create`. |
| UDS surface | `docs/KIMICU-HOW-IT-WORKS.md:120-121` | — | No recording start/stop among the 18 UDS tools; the only coupling is `recording_task_id` at `hello`. |
| Frozen names | `docs/KIMICU-HOW-IT-WORKS.md:120-121,188-190,419-421` | — | `recording_task_id`, `session.started`, `session.ended`, `events.jsonl`, `session.json`, `event_stream_*`, `elicitation/create`, `"recording_task_id must be a UUID"`, `supports_audio_recording`. |

---

## Boundary & exclusions

Evidence-level inventory of everything the port does **not** take. Every row is excluded; the only
in-scope seam is the `Browser bridge` panel route, restated in [Exclusions](#exclusions).

### Telemetry (three independent stacks, all default-on, no opt-out)

| Surface | Evidence | Identifier | Contract | Status |
|---|---|---|---|---|
| App endpoint | `telemetry/PROTOCOL.md:32`; `telemetry/DATA-SENT.md:20` | `https://gator.volces.com/v2/event/json` | `POST`, JSON, `X-MCS-AppKey` | EXCLUDED |
| App identity | `telemetry/PROTOCOL.md:66-76`; `telemetry/DATA-SENT.md:48-50` | `~/.kimi-cu/identity.json` → `{"device_id":"<uuid>"}` | persisted random UUID sent as `user.user_unique_id` | EXCLUDED |
| App fingerprint | `telemetry/PROTOCOL.md:89-96,114-130` | `header.aid = 20014577` | `app_name=ComputerUse`, version, `os=macos`, OS version, `cpu_abi`, `device_model` | EXCLUDED |
| App events | `telemetry/PROTOCOL.md:134-173`; `telemetry/DATA-SENT.md:73-101` | `cu_service_start`, `cu_service_alive`, `cu_tool_call` | start on daemon launch; alive periodic (hourly `:32:43` recorded, **unverified**); tool call after every call with tool, success, duration, client name/version, transport | EXCLUDED |
| App transport | `telemetry/PROTOCOL.md:36-42` | — | 5 s request / 5 s / 10 s session timeouts, ephemeral session, no retry, response ignored | EXCLUDED |
| Daemon telemetry | `docs/KIMI-WEBBRIDGE-EXTENSION.md:260-272`; `docs/KIMI-WEBBRIDGE-DAEMON.md:239-249` | `https://gator.volces.com`, app id `20013735`, `~/.kimi-webbridge/identity.json` | `webbridge_daemon_start`, alive every 3600 s, `webbridge_command_call` per command (+ host on navigate); no opt-out | EXCLUDED |
| Extension telemetry | `docs/KIMI-WEBBRIDGE-EXTENSION.md:284-317` | `https://gator.volces.com/sdk/log`, `chrome.storage.local["telemetry_device_id"]` | 21 side-panel events incl. chat-id report and raw user feedback; account id when signed in; fires on open/send/turn-end/login/upgrade and a daily snapshot | EXCLUDED |
| Cloud gateway | `docs/KIMI-WEBBRIDGE-EXTENSION.md:321-340` | `https://agent-gw.kimi.com/coding` | OAuth PKCE chat completions with selected text, tabs, attachments, history | EXCLUDED |

### Browser bridge (extension, daemon, install flow)

| Group | Evidence | Contract | Status |
|---|---|---|---|
| Distribution | `docs/KIMI-WEBBRIDGE-EXTENSION.md:50-51,447-452` | Store/Edge listings plus a pinned CDN ZIP and daemon binary; the store package and CDN build differ (key, CSP, update URL); no public source | EXCLUDED |
| Components | `docs/KIMI-WEBBRIDGE-EXTENSION.md:48-55`; `docs/KIMI-WEBBRIDGE-DAEMON.md:35-48` | Swift installers, Go relay on `127.0.0.1:10086`, MV3 extension, Chrome + Edge only; agent → `/command` → WebSocket tool call → extension → CDP | EXCLUDED |
| Install flow | `docs/KIMI-WEBBRIDGE-EXTENSION.md:65-136` | CLI `install-extension` / `install`, GUI trigger, store and offline routes, AX-tree polling, derived extension id, enable/pin, daemon bootstrap; the installer reuses the control tools | EXCLUDED |
| Extension internals | `docs/KIMI-WEBBRIDGE-EXTENSION.md:142-197,353-361` | MV3 manifest with `<all_urls>`, `debugger`, `scripting`; ~38 tools incl. `evaluate`, `cdp`, `network`, `snapshot`; no-prompt modes; recording masks only password inputs | EXCLUDED |
| Daemon internals | `docs/KIMI-WEBBRIDGE-DAEMON.md:76-229` | subcommands; bind `127.0.0.1:10086` with `0.0.0.0` supported; `/ws` (single connection, close 4409), `/status`, `/command`, internal trajectory/sidepanel/upgrade/sites/skills/shutdown; origin allowlist only, no token; self-update with same-origin SHA-256 | EXCLUDED |
| Security findings | `docs/KIMI-WEBBRIDGE-EXTENSION.md:346-381` | unauthenticated local control, curl-pipe install, unredacted credential capture, broad CSP, store disclosure gaps | EXCLUDED |
| Vendored artifacts | `.gitignore:4-5` | `vendor/` extension bundle and daemon binary are gitignored, derived, and never copied | EXCLUDED |

### The only in-scope seam

| Element | Evidence | Contract |
|---|---|---|
| Route identity | `mockups/src/screens/control-spec.json` (screen `04`); `mockups/src/screens/04-browser-bridge.tsx:39-44` | slug `04-browser-bridge`, testId `browser-bridge`, title "Browser bridge" |
| States | `mockups/src/screens/04-browser-bridge.tsx:13-14,57-99` | `not-installed` / `verifying` / `connected` / `failed`, with test ids `bridge-state-*` |
| Not-installed | `mockups/src/screens/04-browser-bridge.tsx:101-186` | browser picker; install action; display-only Safari setup card (five steps, the fifth optional — pointer to Apple's Safari MCP server, not an install; Open Safari Settings and copy-only `/usr/bin/safaridriver --enable`); copy states checksum/signature verification and no store, CDN, or auto-update |
| Connected / advanced | `mockups/src/screens/04-browser-bridge.tsx:250-306,353-383` | extension / local service / authentication rows; read-only `ws://127.0.0.1:10086/ws`; loopback-only help |
| Security line | `mockups/src/screens/04-browser-bridge.tsx:386` | "Loopback only · Per-install token · No cloud side panel" |
| Scope boundary | `mockups/src/screens/04-browser-bridge.tsx:16-36` | Static component: no install, no status poll, no WebSocket, no network call — layout, state machine, copy, and test ids only |

Loopback constraint (in scope as an architectural rule, not a feature): no listener beyond loopback;
the only egress is a user-initiated, verified release download; no hidden background network
(`docs/ANTON-CU-DESIGN-AND-FLOW.md:26-38,605-607,617-618`).

---

## Gaps (unverified)

Deduplicated across the seven passes. Each bullet names the unresolved fact and the evidence that
bounds it.

1. **No code graph.** No `graphify-out/graph.json` and no graph server exist, so caller/reachability edges are not established anywhere; every table above is direct reads of notes and artifacts. `README.md:71-79`.
2. **No oracle or test suite anywhere.** `git ls-files` contains no test/spec/fixture; the only executable gate is the mockup console-error capture. All parity rows must be authored, not discovered. `scripts/capture-mockups.sh:68-91`.
3. **AX depth bound conflict.** Binary note says 63; the artifact says `axMaxDepth:64`; `docs/REA-FINDINGS.md:62` repeats 64. `(local: docs/re/notes/ax-build-nodes.md:243)`; `artifacts/kimicu-uds-protocol.json:69-71`; `docs/KIMICU-HOW-IT-WORKS.md:161`.
4. **Snapshot payload byte layout conflict.** `AxSnapshot`/`Entry` offsets differ between notes; `nodes` is +0x50 in two sources and +0xa0 in a third. Byte-exact fixtures need a re-disassembly. `(local: docs/re/notes/render-node-page.md:132)`; `(local: docs/re/notes/snapshot-lookup.md:242)`; `(local: docs/re/notes/render-app-state-behavior.md:25)`.
5. **`readPage` does not validate `limit`.** Only the offset bound is checked there; where `limit` is enforced is outside the read set. `(local: docs/re/notes/snapshot-read-page.md:142-147,311)`.
6. **Handshake token comparison is contradictory.** The function note says plain `String ==`; the HOW doc says constant-time `secureEqual`. `(local: docs/re/notes/uds-connection-handle.md:83)`; `docs/KIMICU-HOW-IT-WORKS.md:119`.
7. **UDS `deadline_ms` absent vs the 180 s default.** The absent branch materialises a far-future dispatch time, but whether `invoke` inherits the handler's 180 s cap is unsettled. `(local: docs/re/notes/uds-connection-handle.md:217-225,416-419)`; `(local: docs/re/notes/service-handler.md:149-152)`.
8. **Shipped peer policy is ambiguous.** A neutral environment yields a permissive same-user policy, while the docs describe a SecCode path with default team `2J9472RW75`; where the default allow-list is injected is not located. `(local: docs/re/notes/peer-policy-env.md:166-169)`; `(local: docs/re/notes/peer-policy-audit.md:186-188)`; `docs/REA-FINDINGS.md:54-60`; `artifacts/kimicu-uds-protocol.json:185-202`.
9. **`accepts` body and SecCode error mapping are inferred.** Only the inlined consumer summary exists. `(local: docs/re/notes/peer-policy-audit.md:183-197)`.
10. **Handshake token provenance is unproven.** The token file path is named, but whether the wire token is the file contents verbatim or a derived value is not shown. `docs/KIMICU-HOW-IT-WORKS.md:49`; `artifacts/kimicu-uds-protocol.json:188`.
11. **Codable names vs wire keys.** Interfaces are documented in camelCase while `handle` and `sendResult` read/produce snake_case, and `RRRecordReply` uses `sessionId`; no coding-key strategy was identified. `artifacts/kimicu-uds-protocol.json:6-57`; `docs/REA-FINDINGS.md:145-158`; `(local: docs/re/notes/uds-connection-handle.md:55-68)`; `(local: docs/re/notes/uds-send-result.md:129-138)`; `(local: docs/re/data/rea-demangled.txt:7415)`.
12. **`id` / `rpcID` type preservation is per-path, not cross-checked.** `id` defaults to JSON null; the deadline reply copies `rpcID` as `Any`. `(local: docs/re/notes/uds-connection-handle.md:63-64,274)`; `(local: docs/re/notes/uds-deadline.md:215)`.
13. **Burst clock semantics.** `decide` uses wall-clock `CFAbsoluteTimeGetCurrent`; whether the expiry/record paths use the same source is only partly cross-referenced. `(local: docs/re/notes/burst-context-decide.md:47,236-240)`; `(local: docs/re/notes/burst-context-ttl.md:123-139)`.
14. **Send retry arithmetic.** The budget and retry count (200 vs 201 syscalls) are described but not probed. `(local: docs/re/notes/uds-send.md:133-144)`.
15. **Burst tag-3 asymmetry.** `verifyAfter` returns a miss tag but does not invalidate the cache; intentional warmth is asserted, not oracle-tested. `(local: docs/re/notes/burst-context-decide.md:176,186-188)`.
16. **Artifact symbol coverage is curated.** `key-functions.txt` has no per-tool handler symbols; many pure-Swift and helper addresses (store, redactor, recorder start/stop, panel show/hide) are absent by omission. `artifacts/key-functions.txt:37,54,62`; `(local: docs/re/data/rea-demangled.txt:5345)`.
17. **Two tool orderings.** Tag order and catalog order differ at tags 12–15; mistaking the catalog for the switch order mis-transcribes dispatch. `artifacts/tool-dispatch-table.json:30-50`; `artifacts/kimicu-uds-protocol.json:74-93,165-184`.
18. **`drag_paths` result contradiction.** The schema advertises `ok`; the recovered struct has no `ok`. Whether the dispatch block adds it is undocumented. `artifacts/tool-schemas.json:681`; `(local: docs/re/notes/drag-paths.md:12-13)`.
19. **`OkResult` field-set disagreements.** Dominant spelling is `ax_error`, one note says `ax_errors`, another adds `value`; one authoritative coding-key dump is needed. `(local: docs/re/notes/debug-tap.md:161)`; `(local: docs/re/notes/type-text.md:253)`; `(local: docs/re/notes/launch-app.md:181)`.
20. **`window` alias unproven.** It is accepted by every tool but absent from the canonical alias block; `direction`/`pages` on `scroll` are likewise undocumented. `artifacts/tool-schemas.json:769-1105,1107-1163`.
21. **`error_code` catalogue is incomplete.** Emitted codes beyond `stale_window`, `native_sheet_guard`, `ax_window_move`, `desktopAccessDenied` are not enumerated. `docs/KIMICU-HOW-IT-WORKS.md:237`; `(local: docs/re/notes/set-value.md:268)`.
22. **`activate_window` effect literal is unverified on the wire.** A 19-byte count over a 16-byte text with three NULs may be a decompiler artefact. `(local: docs/re/notes/activate-window.md:168-177)`.
23. **`select_text` mismatches its schema.** `snapshot_id` is decoded but never read, and `selected_text` is always nil despite the schema promising an echo. `artifacts/tool-schemas.json:577`; `(local: docs/re/notes/select-text.md:53-55,302-307,402-403)`.
24. **`list_windows` over-accepts.** It decodes the whole observation argument set and silently ignores `window_id`, `mode`, `snapshot_id`, and others; intent (ignore vs reject) is unstated. `(local: docs/re/notes/list-windows.md:17-31)`.
25. **`get_app_state` image mode skips publish.** No snapshot/index is cached; whether a later index action fails or uses stale state is not traced. `(local: docs/re/notes/get-app-state.md:185-186)`.
26. **Pseudo-tool linkage is inferred.** The two main-queue closures were not disassembled; `open_bu` telemetry behaviour is undocumented, and the design calls it an alias while the handler note treats it as a distinct literal. `artifacts/key-functions.txt:29-43`; `docs/ANTON-CU-DESIGN-AND-FLOW.md:367-368`; `(local: docs/re/notes/service-handler.md:184)`.
27. **Approval-token policy unverified.** `requires_approval_token` is a runtime flag with two exempt tools; whether `get_window_state` needs a token is unresolved, and the probe saw none. `artifacts/kimicu-uds-protocol.json:143,151-154,191`.
28. **`debug_tap` availability conflicts with the shipped build.** The design says it is release-disabled unless enabled; the 0.7.6 handler has no observed guard. `docs/ANTON-CU-DESIGN-AND-FLOW.md:367`; `(local: docs/re/notes/debug-tap.md:104-137)`.
29. **Result sub-shapes are not enumerated.** `nodes` element fields, `screenshots` elements, and `observation_scope`/`active_surface*` payloads are not itemised. `(local: docs/re/notes/get-app-state.md:49-60)`.
30. **Target-resolution helper divergence.** Three helpers with different signatures and precedence are used across tools; `set_value`'s gate takes `(pid, snapshot_id)` rather than `(pid, app)`. `(local: docs/re/notes/debug-tap.md:85-102)`; `(local: docs/re/notes/set-value.md:46-52)`.
31. **`drag_paths` Chromium flag derivation** (`is_electron` else `!isQtApp`) is decompiler-level and not independently verified. `(local: docs/re/notes/drag-paths.md:114-122)`.
32. **`renderAppState` entry address conflict.** Two addresses are cited; whether one is a wrapper/thunk is unresolved. `docs/KIMICU-HOW-IT-WORKS.md:373`; `(local: docs/re/notes/render-app-state-behavior.md:1-6)`.
33. **JPEG encoder body missing.** Quality parameters, the exact ImageIO call, and the `CaptureResult` layout are unknown. `(local: docs/re/notes/screenshot-capture.md:194,223)`; `docs/KIMICU-HOW-IT-WORKS.md:397`.
34. **`sha256` is never populated.** The declared optional is unused; do not emit it unless a second producer is found. `docs/REA-FINDINGS.md:154`; `(local: docs/re/notes/uds-send-result.md:129-138)`.
35. **Pixel payload production is not traced.** Where `image_base64` / `image_b64` are encoded, and the `BoundedScreenshot` layout, are not decompiled. `(local: docs/re/notes/uds-send-result.md:119-142)`; `(local: docs/re/notes/get-app-state.md:141-148)`.
36. **Chromium priming internals.** The gate flag and primer behaviour are observation-only. `docs/KIMICU-HOW-IT-WORKS.md:384-386`; `(local: docs/re/notes/get-app-state.md:107-110)`.
37. **AX timeout vs traversal budget.** A 0.2 s per-call timeout with a 5 s deadline polled only between nodes lets one slow node overrun the nominal budget. `(local: docs/re/notes/system-ax-read.md:79-86)`; `(local: docs/re/notes/ax-build-nodes.md:289-290)`.
38. **`LiveAXProvider` timeouts unverified.** Only the system reader is proven to set 0.2 s. `(local: docs/re/notes/ax-live-attrs.md:210-212)`.
39. **Leased capture semantics.** Pool lifetime and the `maintainWindowCapture` lease across captures have no decompiled pool/expiry body. `(local: docs/re/notes/screenshot-capture.md:165-176,342-343)`.
40. **Click delivery bodies and coordinate semantics are not decompiled.** `clickDeliver` and the explicit-channel/menu/index helpers are unmapped; `count`, button aliasing, `hold_ms`, `hover_ms`, and the anchor gate are therefore unresolved. `(local: docs/re/notes/click.md:1-15,130-257)`; `docs/KIMICU-HOW-IT-WORKS.md:271-275,348-355`.
41. **`deliverKeyBatch` timing is unrecovered.** Inter-key gap, hold, and the text-typing event interval are not in any body; the newline special case is described but not quantified. `(local: docs/re/notes/press-key.md:105-113)`; `docs/KIMICU-HOW-IT-WORKS.md:344-347`.
42. **SkyLight wrapper addresses and SignedKeyboard slots are unresolved.** Only the menu-recovery availability getter has addresses; the second signed-keyboard env key and the signer/post roles are unnamed. `(local: docs/re/notes/ctxmenu-init.md:64,70-73)`; `(local: docs/re/pdg/pdg-signed_keyboard.c:20-104)`.
43. **Helper bodies not decompiled.** Each contract below its wrapper remains unverified: base `type_text`; Electron routing in `set_value`; `runPreparedPaste`; `bgDrag`/`bgDragPaths`; `scrollImplChecked`; `AXAction.selectText`; menu-open polling; context-menu release; the debug-tap callback; foreground activation; the LaunchServices bundle-match tiebreak. `(local: docs/re/notes/type-text.md:1-33)`; `(local: docs/re/notes/set-value.md:117-125)`; `(local: docs/re/notes/paste.md:154-161)`; `(local: docs/re/notes/drag.md:164-189)`; `(local: docs/re/notes/scroll.md:175-205)`; `(local: docs/re/notes/select-text.md:189-258)`; `(local: docs/re/notes/secondary-action.md:111-129)`; `(local: docs/re/notes/ctxmenu-stop.md:54-138)`; `(local: docs/re/notes/debug-tap.md:104-137)`; `(local: docs/re/notes/activate-window.md:86-110)`; `(local: docs/re/notes/debug-tap.md:85-102)`.
44. **Go daemon pseudocode sits in the same directory.** `(local: docs/re/pdg/daemon-functions.txt:1)` is the Go relay, not the Swift service; any glob over `docs/re/pdg/*` will mis-attribute symbols.
45. **Info.plist and launch-agent plist bytes are absent.** `LSUIElement` and the plist keys are documented, not read. `docs/KIMICU-HOW-IT-WORKS.md:15-22`.
46. **Input-monitoring permission is under-specified.** Only `accessibility` and `screenRecording` raw values are observed; the input-monitoring string and probe site are missing. `(local: docs/re/pdg/pdg-permission_guide.c:75-88)`; `docs/KIMICU-HOW-IT-WORKS.md:442-443`.
47. **`OnboardingPhase` cases/transitions are missing.** The oracle cases remain unrecovered `(local: docs/re/data/rea-demangled.txt:3976-3980)`. The target defines the three-state `PermissionGuidePhase` (`accessibility`, `screen_recording`, `done`) as an implementation design choice in `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Permissions/PermissionGuideModel.swift` (guidance only; the user performs every grant), with a single floating guide panel docked left/right of System Settings within the visible frame (never below), a probe-first short-circuit when both permissions are granted, and the 27.4 pane/copy names System & App Protection Override and Screen & System Audio Recording.
48. **Panel route enum cases and body heights are missing; presenter/panel addresses conflict.** `(local: docs/re/data/rea-dispatch.json)`; `(local: docs/re/data/rea-demangled.txt:4040-4053)`.
49. **`ControlPanelOpenSource` cases and the notification literal are missing.** `artifacts/key-functions.txt:29-33,1076`.
50. **Desktop-access filename and `UnifiedState` schema are unknown.** The design's `desktop-access.json` is a placeholder, not an observed path. `docs/KIMICU-HOW-IT-WORKS.md:45-47`; `artifacts/key-functions.txt:1094-1096`.
51. **Update state directory, schemas, and recovery-journal format are unknown.** `docs/KIMICU-HOW-IT-WORKS.md:462-466`.
52. **`RecordDisposition` numeric→case mapping is unresolved.** Raw bytes `0x00`, `0x01`, `0x02`, `0x43`, `0x80` must not be encoded as ordinal cases; only `0x80 = suppress` is documented. `(local: docs/re/pdg/pdg-recordfilter_pid.c:30-161)`; `docs/KIMICU-HOW-IT-WORKS.md:428`.
53. **Filter default sets and markers are unknown.** `standard`, `systemExcludedApplications`, `privateWindowMarkers`, `externalBrowserBundleIDs`, `kimiWorkBundleIDs` contents are not recovered. `(local: docs/re/data/rea-demangled.txt:5312,5334-5339)`; `docs/KIMICU-HOW-IT-WORKS.md:423`.
54. **Menu-owner reply key is not decoded for every path.** The `hello` echo is settled; the general reply-assembly site is not. `(local: docs/re/notes/menuowners-register.md:253-254)`.
55. **Operation-preview stack limit and timings are missing.** `limit`, first-frame timeout, and idle dismissal are fields without values. `(local: docs/re/data/rea-dispatch.json:1)`.
56. **UI copy origin is mixed.** Screens 08 and 09 are explicit proposals; screen 04's release distribution is Anton-CU-specific; do not treat mockup copy as recovered strings. `mockups/README.md:73-75`.
57. **Recording enum raw strings are mostly missing.** `EventSource`, `EventSurface`, `RecordedAction.Phase`, `RecordingEndReason`, `SuppressionReason`, `RecordingStatus`, `ConsentDecision`, and `RecordingOverlayPanel.Action` raw values are unrecovered. `(local: docs/re/pdg/pdg-recordfilter_disp.c:40-59)`; `(local: docs/re/data/rea-demangled.txt:5358-5368,6739-6750)`.
58. **The 30-minute recording default is not pinned.** Only one `RecordingLimits` field exists, with no numeric constant; 1800 s is a design decision, and limit timing (wall clock vs event count) is unresolved. `docs/ANTON-CU-DESIGN-AND-FLOW.md:478`; `mockups/README.md:133`; `(local: docs/re/data/rea-demangled.txt:6441-6446)`.
59. **Redactor semantics are invisible.** No patterns, replacement token, or URL-component policy are recovered. `docs/REA-FINDINGS.md:118`.
60. **Normaliser/fusion tuning values are unknown.** All windows, radii, caps, coalesce intervals, poll intervals, and their environment key names are names only. `(local: docs/re/data/rea-demangled.txt:6553-6588,6680-6697)`.
61. **Consent linkage is unproven.** The service start takes no consent argument; only the MCP front-end gates, and no evidence shows the XPC/CLI path refusing without consent. `(local: docs/re/data/rea-demangled.txt:6490)`; `docs/KIMICU-HOW-IT-WORKS.md:188-190`.
62. **No playback engine exists.** The module contains capture, normalisation, projection, persistence, session, and action-journal types; deterministic replay would be new design. `(local: docs/re/data/rea-demangled.txt:5956-5958)`.
63. **`pending-writes-*` is not recording replay.** It is editor-write dedupe for `type_text`/`paste`/`set_value`; do not map it into record/replay parity. `(local: docs/re/notes/pending-writes-assess.md:1-29)`.
64. **`debug_tap` is not the recorder.** Reusing the 30 s diagnostic tap as the recorder loses normalisation and session binding. `(local: docs/re/notes/debug-tap.md:1-8)`.
65. **Secure-input handling is only flagged.** Whether keystrokes in a secure field are dropped, redacted, or stored empty is unproven. `(local: docs/re/data/rea-demangled.txt:558-560,7101)`.
66. **Recording storage filenames are partly conventional.** `events.jsonl` / `session.json` come from prose; the action-journal filename is stated nowhere. `docs/KIMICU-HOW-IT-WORKS.md:419-421`.
67. **Requirement ids RD-7/RD-10 were historically undefined in-tree.** Both are now defined in
    `docs/ARCHITECTURE.md` §1.1: RD-7 (no telemetry, no TCP, one egress) and RD-10 (browser bridge
    excluded). `docs/ARCHITECTURE.md:56,59`.
68. **No application source exists in this workspace.** There are no `.swift`, `.rs`, `.go`, or app `.py` files; this is a seam inventory, not a source census. `README.md:71-79`.
69. **`cu_service_alive` cadence is unverified.** The hourly `:32:43` figure is carried from earlier analysis and explicitly not re-derived. `telemetry/PROTOCOL.md:226`; `telemetry/DATA-SENT.md:124-125`.
70. **Daemon telemetry envelope details are unknown.** Beyond device id and explicit params, the collector envelope, batching, and retry cadence were not observed. `docs/KIMI-WEBBRIDGE-EXTENSION.md:474-478`.
71. **`device_model` source and id divergence are unresolved.** The call site was not re-derived, and `user_unique_id` vs on-disk `device_id` divergence is unexplained. `telemetry/PROTOCOL.md:229-230`.
72. **Daemon internal routes are partially reviewed.** Trajectory, side-panel control, and upgrade routes were identified but not fully decompiled; upload of trajectories was not proven either way. `docs/KIMI-WEBBRIDGE-EXTENSION.md:483-484`.
73. **Store package vs CDN ZIP is only summarized.** The two builds differ; a full diff was not performed. `docs/KIMI-WEBBRIDGE-EXTENSION.md:479-482`.
74. **Windows/Linux daemon builds and platform skill installers were not inspected.** `docs/KIMI-WEBBRIDGE-EXTENSION.md:485`.
75. **`background.js` offsets are doc-sourced.** The bundle is a single line; string presence was confirmed, exact offsets were not. `docs/KIMI-WEBBRIDGE-EXTENSION.md:467-469`.
76. **The telemetry app key is absent from the tree.** It exists only at a binary offset; extraction was not run and the value is deliberately unreproduced. `telemetry/PROTOCOL.md:56-60`.
77. **The install flow's implementable semantics belong to the separate doc set.** The Anton-CU GitHub-Releases flow needs its own inventory before the in-scope route's actions are implemented. `docs/ANTON-CU-DESIGN-AND-FLOW.md:654-656`.

---

## Exclusions

Two subsystems are **EXCLUDED** from the port. This section is the decision record; the evidence is
in [Boundary & exclusions](#boundary--exclusions).

### Telemetry — EXCLUDED

The original service, its browser-bridge daemon, and its browser extension each ran an independent,
default-on, non-disableable analytics stack (47 enumerated surfaces). The port implements none of
them.

| Fact | Value | Evidence |
|---|---|---|
| Endpoint | `https://gator.volces.com/v2/event/json` for the app; `https://gator.volces.com` for the daemon; `https://gator.volces.com/sdk/log` for the extension | `telemetry/PROTOCOL.md:32`; `docs/KIMI-WEBBRIDGE-EXTENSION.md:260-261,284` |
| Identity | persistent random UUID in `~/.kimi-cu/identity.json`, sent as `user.user_unique_id` | `telemetry/PROTOCOL.md:66-76`; `telemetry/DATA-SENT.md:48-50` |
| Events | `cu_service_start`, `cu_service_alive`, `cu_tool_call` (tool, success, duration, client, transport) | `telemetry/PROTOCOL.md:134-173`; `telemetry/DATA-SENT.md:73-101` |
| Cadence | start on launch; periodic alive (hourly figure unverified); after **every** tool call | `telemetry/DATA-SENT.md:81-101,124-125` |
| Non-sent | no screenshots, AX tree, keystrokes, typed text, or account e-mail; IP only as an HTTPS side effect | `telemetry/DATA-SENT.md:68-69,103-107` |

Rationale is in the design rules, not this inventory: no telemetry, analytics, crash reporting, or
upload; no hidden background network. `docs/ANTON-CU-DESIGN-AND-FLOW.md:23-25,37-38,684-685`.

### Browser bridge — EXCLUDED

The original extension, the local daemon, and the install/distribution flow (56 enumerated surfaces)
are **EXCLUDED**. The port implements none of the functionality: no extension bundle, no relay
binary, no store or CDN installer, no WebSocket tool relay, no cloud side panel. One panel route is
carried over as presentation only.

| Fact | Value | Evidence |
|---|---|---|
| Distribution | store listings plus pinned CDN ZIP / daemon binary; store build differs from the audited build | `docs/KIMI-WEBBRIDGE-EXTENSION.md:50-51,447-452` |
| Daemon | Go relay, loopback `127.0.0.1:10086`, `/ws` `/status` `/command` plus internal routes; origin allowlist, no token | `docs/KIMI-WEBBRIDGE-DAEMON.md:76-229` |
| Extension | MV3, broad permissions, ~38 browser tools including arbitrary JS/CDP/network capture | `docs/KIMI-WEBBRIDGE-EXTENSION.md:142-197` |
| Install flow | CLI + GUI triggers, store and offline routes, AX-tree polling, enable/pin, daemon bootstrap | `docs/KIMI-WEBBRIDGE-EXTENSION.md:65-136` |
| Own telemetry | separate analytics stack, excluded above | `docs/KIMI-WEBBRIDGE-EXTENSION.md:260-272` |

### The only in-scope seam — `Browser bridge`

The port inherits the `04-browser-bridge` panel route (title "Browser bridge", testId
`browser-bridge`) and its dashboard row, layout, four-state machine, copy, and test ids — nothing
behind the buttons. The route is **presentation only** and loopback-only in its contract:

- route identity and states: `mockups/src/screens/control-spec.json` (screen `04`); `mockups/src/screens/04-browser-bridge.tsx:13-14,57-99`;
- dashboard rows: `mockups/src/screens/01-panel-dashboard.tsx:92-109` (Browser bridge) and `111-156` (the `Use Safari MCP` row, its status line, the independent `Safari automation` line and the Safari setup dialog, RD-15; R-120);
- advanced section shows `ws://127.0.0.1:10086/ws`, with "Loopback only. Authentication is required; there is no wildcard-bind option." (`mockups/src/screens/04-browser-bridge.tsx:377-379`);
- the mockup performs no install, poll, WebSocket, or network call (`mockups/src/screens/04-browser-bridge.tsx:16-36`);
- loopback-only, authenticated, user-initiated egress is a design constraint, not a feature of this route (`docs/ANTON-CU-DESIGN-AND-FLOW.md:26-38,617-618`).

**Counts:** 47 telemetry surfaces (T1–T22, D1–D10, E1–E11, G1–G4) and 56 browser-bridge surfaces
(B1–B56) are excluded; 103 total, zero retained.

---

## Evidence provenance

### Committed (published; reproducible from a clean clone)

| Path | What it pins |
|---|---|
| `artifacts/kimicu-uds-protocol.json` | UDS protocol name/version, message shapes, framing, handshake gates, capability map, error codes, observation limits, the 2026-12-10 probe |
| `artifacts/tool-dispatch-table.json` | Jump table, tag→tool→handler→address map, sentinel case |
| `artifacts/tool-schemas.json` | MCP input schemas, canonical keys, alias block, per-tool native key lists |
| `artifacts/key-functions.txt` | Curated address→symbol list (not a census) |
| `docs/KIMICU-HOW-IT-WORKS.md` | Function-level record: process model, IPC, tools, observation, input, screenshots, recording, bridge, updater |
| `docs/REA-FINDINGS.md` | Symbol recovery summary, module census, dependency and companion inventory |
| `docs/ANTON-CU-DESIGN-AND-FLOW.md` | Anton-CU target design; §0 rules, §13 security model, Appendix A provenance |
| `telemetry/DATA-SENT.md`, `telemetry/PROTOCOL.md`, `telemetry/README.md` | Telemetry finding: endpoint, identity, events, cadence, field tables, evidence map |
| `docs/KIMI-WEBBRIDGE-EXTENSION.md`, `docs/KIMI-WEBBRIDGE-DAEMON.md` | Original bridge provenance: extension, daemon, install flow, telemetry |
| `mockups/**` | Panel routes, states, copy, frozen test ids, screenshots |
| `README.md`, `STATUS.md`, `TODO.md` | Project status and scope statements |

The committed contracts are the public fixtures: a reader with only this repository can verify every
protocol, schema, string, bound, and error code cited in this inventory. Binary addresses and
function-level semantics that appear only in `docs/re/` are stated in the row text and cited as
provenance, so no standalone claim depends on the local tree.

### Local-only (never published)

| Path | What it holds | Citation form |
|---|---|---|
| `docs/re/notes/**` | Per-function recovery notes: UDS, gate, snapshot, burst, AX, render, screenshot, tools, context menu, pending writes, peer policy, permissions | `(local: docs/re/notes/<file>.md:<line>)` |
| `docs/re/pdg/**` | r2ghidra decompiled pseudocode (`.c`), including the Go relay tree under `daemon-re/` | `(local: docs/re/pdg/<file>:<line>)` |
| `docs/re/data/**` | Demangled exports, ObjC dispatch metadata, REA metadata JSON | `(local: docs/re/data/<file>:<line>)` |
| `docs/re/ghidra/**` | Ghidra project output | `(local: docs/re/ghidra/…)` |

`docs/re/` and `vendor/` are **gitignored** (`.gitignore:2-5`) and untracked; they are absent from a
clean clone and from git history. `vendor/` additionally holds derived copies of the original
extension bundle and daemon binary and is never a source to port. `docs/re/pdg/daemon-functions.txt`
and `docs/re/pdg/daemon-re/**` describe the Go relay, not the Swift service — they must not be mixed
into the Swift plane.

### What is not in the repository at all

The source binary, its bundled companions, and any live user state or credential are not vendored and
must not be added. The binary is identified only by name, path, size, and sha256; its behaviour is
pinned by the committed contracts above and by the address-level facts restated in this document.
