# Status — Anton-CU

> Provenance: **historical** — statements labelled "historical" describe the original `KimiCU` 0.7.6
> study. The porting oracle is KimiCU **0.7.10** (sha256
> `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`); captures are pinned under
> `fixtures/kimicu-0.7.10/`. The product being built is **Anton-CU**.

Updated: 2026-12-13

## Phase
Building **Anton-CU**: a Rust service (`cu-core`, `cu-platform`, `cu-macos`) with a SwiftUI macOS
shell. Architecture recovery and function-level decompilation are complete and feed that build.

## Delivery
- Branch: `topic/re1-walking-skeleton` (RE1 — walking skeleton, in progress).
- Prior: `topic/epic-prompt-gaps` / PR https://github.com/mbuckaway/anton-cu/pull/13; PR
  https://github.com/mbuckaway/anton-cu/pull/11 (UI contract, diagrams, docs gate).

## Non-goals — do not implement

- Telemetry / analytics / event upload. The original protocol is documented in
  `telemetry/DATA-SENT.md` (summary) and `telemetry/PROTOCOL.md` (full protocol) for a
  separate program only. Do not add it to the rewrite.

## Done
- [x] Cloned `morluto/rea` and ran REA v7.0.0 under Node 24.
- [x] Installed **r2ghidra** (`r2pm -ci r2ghidra`) and **Ghidra 12.2** (+ `openjdk@25`); REA reports Ghidra `available: true`.
- [x] Binary identity, signature, hardening, segments, dependencies.
- [x] Module/class map (13 Swift modules, 240 ObjC classes; historical 0.7.6 study) and the
      **21-tool** MCP surface at 0.7.10 (18 tools at the historical study).
- [x] Exact `KimiCU-UDS-1` schema (field-level), re-pinned to 0.7.10 →
      `artifacts/kimicu-uds-protocol.json`.
- [x] Decompiled (r2ghidra, historical 0.7.6): XPC accept/peer check, MCP stdio loop,
      `RecordFilter.disposition`, `CUInstallation.socketPath`,
      `DesktopAccessSettings.read`, `SkyLight.activateProcessNoRaise/postEventToPid`,
      `PermissionFlow.guide`, `RuntimeSocketServer.start/init`, `KeycodeTextTyping.segments`.
- [x] Docs: `docs/KIMICU-HOW-IT-WORKS.md`, `docs/REA-FINDINGS.md`.
- [x] Workspace created at `~/src/anton-cu` with artifacts consolidated.

## Done (Ghidra)
- [x] Ghidra headless analysis works: 40-min deadline, checkpoint dir, 8 GB JVM heap.
- [x] Decompiled `ToolRouter.run` (0x1004077b8), `_run` (0x1004069cc),
      `runRecorded` (0x100407a28), `runAdmitted` (0x100408588), and
      `ToolName.init(rawValue:)` (0x10041d410, 18 cases — historical 0.7.6) →
      `docs/re/ghidra/toolrouter-*.c`.
- [x] Recovered the `ToolRouter` helper surface (click verification, scroll, type text,
      Finder Go-To/native panels, Chromium paths, window selection, key batches).
- [x] Decompiled `AxSnapshot.renderAppState` (0x10005cf44) →
      `docs/re/ghidra/ax-renderAppState.c` (72k chars), and extracted its output format and
      constants into `docs/re/notes/render-app-state-behavior.md`.

## Done (UI contract)
- [x] Control spec frozen at **119 controls** over nine screens: 01=26, 02=11, 03=9, 04=19,
      05=16, 06=7, 07=8, 08=10, 09=13 (`mockups/src/screens/control-spec.json`).
- [x] `docs/ui/` build contract written: inventory, data map, design system, behaviour, copy deck,
      geometry, localisation, and gap register.
- [x] Mockup geometry recorded (`docs/ui/ui-measurements.json`, `docs/ui/UI-GEOMETRY.md`) with a
      `scripts/measure-mockups.mjs --check` gate.
- [x] Runbook written: `docs/runbooks/mockups-to-mac-app.md` (frozen mockups → signed Mac app).
- [x] UI docs wired into ARCHITECTURE, DESIGN, PROJECTPLAN and every epic sheet/prompt; RE11
      (UI contract conformance) added; `scripts/check-docs.sh` check 4 enforces the references.
- [x] Epic-prompt review closed: gate commands, entry conditions, writer ownership, counts and the
      Safari containment rule aligned; round recorded in `docs/REVIEW-FINDINGS.md`; PR #13.

## Done (deep decompilation — historical 0.7.6)
- [x] Recovered the `dispatch` (0x10040927c) Swift enum jump table at `0x10056bc10`
      (u16 offsets x4 from `0x10040bb9c`) and `ToolName.rawValue` at `0x10056bec0`
      (u8 offsets x4 from `0x10040e03c`). Full tag→tool→handler map in
      `artifacts/tool-dispatch-table.json` (re-pinned to 0.7.10). Ghidra 12.2 still cannot
      decompile either switch (`ghidra-10154`), but the tables are now known exactly.
- [x] Decompiled all 18 tool handlers of the historical build plus
      `ServiceHandler.performWithContext` (0x1002e3b20), `Screenshot.capture` (0x100204524),
      `AxSnapshot.renderNodePage` (0x10005fb98), and the `renderAppState` behaviour. Pseudocode
      in `docs/re/pdg/`, per-tool analysis in `docs/re/notes/` (60 files). The 0.7.10 build adds
      three system-state tools; their handlers land in `RT17A` (`RE2`).
- [x] Re-pinned the embedded MCP contract to the 0.7.10 build: 21 tools in
      `artifacts/tool-schemas.json` (`schemas`, `native`, `aliases`), matching the live catalog.
      The original extraction from `__cstring` 0x10058ca60 (18 tools, 28,852 bytes) is historical.
- [x] New facts: default request deadline 180 s; `control_panel.open` /
      `control_panel.open_bu` pseudo-tools; runtime socket 15 s watchdog and 2 s
      stalled-client drop.
- [x] Second layer decompiled (23 more functions): the full UDS connection state machine
      (`RuntimeSocketConnection.handle/readAvailable/init/send/sendResult/completeDeadline/
      recordInterruption/close`), `RuntimeSocketServer.acceptConnections/armAcceptSource/
      armWatchdog`, `RuntimePeerPolicy.fromEnvironment/peerAuditToken`,
      `BurstContextPolicy.decide/ttlMilliseconds`, `PermissionFlow.ensure`,
      `LiveAXProvider.attrs`, `AXTree.buildNodes`, `SystemAXReader.read`,
      `ToolName.allCases`, `ToolExecutionGate.enqueueMaintenance`, `ScreenshotAnchorStore.anchor`.
      Notes in `docs/re/notes/uds-*.md`, `peer-policy-*.md`, `ax-*.md`, etc.
- [x] UDS wire details now exact: 4-byte LE length prefix, 8 MiB body cap, 64 KiB recv,
      `MSG_DONTWAIT` send with 200 × 10 ms `EAGAIN` retries; `hello`/`finish_cell`/`cancel`/
      `invoke`; 14-key capability map; approval exempt for `list_apps`/`get_app_state`;
      error codes `unauthorized|invalid_request|invalid_menu_owner|duplicate_request|
      request_not_found|deadline_exceeded|approval_required|cancelled`.
- [x] Board finished: admission gate, `ObservedSnapshotStore` (60 s page TTL),
      `PendingEditorWrites` decision ladder, `ContextMenuRecovery` (2.5 s, annotated-session
      tap, `AXRaise` restore), and `RuntimeMenuOwners` (72-char token, no TTL).

## In progress — RE1 walking skeleton
- [x] Live UDS probe succeeded with an unsigned same-user client: `hello` returned
      `runtime_version 0.7.10`, 21 methods in enum order, 14 capabilities, and
      `service_identity` = binary SHA-256; `requires_approval_token` was false. The earlier
      0.7.6 probe's `list_apps` (6 apps plus timing fields) is historical. Recorded in
      `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json` and `artifacts/kimicu-uds-protocol.json`.
- [x] Oracle re-pinned to KimiCU 0.7.10 (sha256 `30185f52…7398`); captures pinned under
      `fixtures/kimicu-0.7.10/` with `manifest.json`; `RT16A` added to `RE1` for the 21-tool
      contract.
- [x] `RT17A` added to `RE2` for `subscribe_system_state`, `get_system_state` and
      `unsubscribe_system_state`.
- [ ] **RE1 — walking skeleton** on `topic/re1-walking-skeleton`: Cargo workspace and Swift
      package; `FrameCodec`, hello/invoke/`list_apps`; UDS bind/accept/send; shell status card;
      Phase-0 spike records and `scripts/fixtures-verify.sh`; CI `Gate success` aggregator.

## Next
- [ ] Close `RE1` — walking skeleton green end to end on `topic/re1-walking-skeleton`
      (`docs/PROJECTPLAN.md` §4, `RT01`–`RT16`, `RT16A`).
- [ ] Then `RE2`, starting with `RT17A` (the three system-state subscription tools).

## Key facts (historical 0.7.6)

- **Entry point**: `ServiceHandler.performWithContext` (`0x1002e3b20`); default deadline
  180 s; accepts pseudo-tools `control_panel.open` and `control_panel.open_bu`.
- **Process**: `kimi-cu service`, launchd `ai.kimi.cu.service` (SMAppService),
  `LSUIElement`, `ProcessType=Interactive`.
- **Channels**: NSXPC (`KimiServiceXPC` / `RRServiceXPC`) + UDS `KimiCU-UDS-1`.
- **Trust**: `PeerValidator` via `SecCode*` against team `2J9472RW75`.
- **Input**: `CGEventPostToPid` + private SkyLight via `dlopen`/`dlsym`; `SignedKeyboard`.
- **Source**: proprietary; Go helpers from private `dev.msh.team`.

## Reproduction

```bash
source scripts/env.sh
rea doctor
scripts/decompile.sh 0x1004077b8
```
