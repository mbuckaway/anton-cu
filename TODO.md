# TODO — Anton-CU

## Delivery
- Branch: `topic/epic-prompt-gaps` (epic-prompt gap closure; stacked on the UI-doc wiring). PR: https://github.com/mbuckaway/anton-cu/pull/12
- Prior: PR https://github.com/mbuckaway/anton-cu/pull/11 (UI contract, diagrams, docs gate).

## Non-goals — do not implement

- Telemetry / analytics / event upload. The original protocol is documented in
  `telemetry/DATA-SENT.md` (summary) and `telemetry/PROTOCOL.md` (full protocol) for a
  separate program only. Do not add it to the rewrite.

## P0 — finish decompilation
- [x] Ghidra working (40-min deadline + checkpoint); decompiled `run` / `_run` / `runRecorded` / `runAdmitted` / `ToolName.init`.
- [x] Recover the `dispatch` (0x10040927c) jump table: `u16` table at `0x10056bc10`, ×4 from `0x10040bb9c`;
      `ToolName.rawValue` table at `0x10056bec0`, ×4 from `0x10040e03c`. Map saved to `artifacts/tool-dispatch-table.json`.
- [x] Decompile `ServiceHandler.performWithContext` (`0x1002e3b20`): JSON parse, caller identity,
      `ObservationContextWire`, `recording_task_id`, 180 s default deadline, cancellation, `toolRunner`,
      and the `control_panel.open` / `control_panel.open_bu` pseudo-tools. Notes:
      `docs/re/notes/service-handler.md`.
- [x] Decompile all 18 `ToolRouter` handlers (r2ghidra). Notes in `docs/re/notes/<tool>.md`, pseudocode in `docs/re/pdg/<tool>.c`.
- [x] Decompile `AxSnapshot.renderAppState` (`0x10005cf44`) → `docs/re/ghidra/ax-renderAppState.c` (72k chars).
- [x] Extract `renderAppState` behaviour (`docs/re/notes/render-app-state-behavior.md`) and decompile
      `renderNodePage` (`0x10005fb98`).
- [x] Decompile `Screenshot.capture` (`0x100204524`): `CGPreflightScreenCaptureAccess` gate, no retry,
      `CaptureProgress` stages, ~73-byte `CaptureResult`.
- [x] Decompile `RuntimeSocketServer.start` (`0x1002ca0b8`) + initializer (`0x1002ca31c`):
      15 s watchdog, `listenFD` at `+0x20`, accept source `+0x48`, watchdog `+0x50`, stderr bind line.
- [x] Recover constants: 180 s request deadline; 10 s capture cap; 0.2 s AX messaging timeout;
      2.0 s AXValue readback / 0.1 s poll; 1.2 s type-text redelivery pause; 0.8 s scroll settle;
      0.05 s drag settle; 2.0 pt drag tolerance; 10 default drag steps; 0.999 on-screen warning;
      0.002 occlusion threshold; 60 s snapshot TTL; `AxNode` 192 B; window record 56 B; `OkResult` 321 B.

## P0b — remaining decompilation
- [x] `RuntimeSocketServer` accept/watchdog sources (`0x1002cbae8`, `0x1002cb104`, `0x1002cb2ec`)
      and `RuntimeSocketConnection` handle/read/init/send/deadline/interruption/close.
- [x] `RuntimePeerPolicy.fromEnvironment` / `peerAuditToken`; `PermissionFlow.ensure`;
      `BurstContextPolicy.decide` / `ttlMilliseconds`; `ScreenshotAnchorStore.anchor`.
- [x] `LiveAXProvider.attrs`, `AXTree.buildNodes`, `SystemAXReader.read`, `ToolName.allCases`.
- [x] `ToolExecutionGate` admission (`0x1002ef360`) and its shared `$defer` epilogue (`0x1002ef4f8`).
- [x] `ObservedSnapshotStore.entry/snapshot/readPage` (60 s page TTL, pinned action target).
- [x] `PendingEditorWrites.assess` / `isReplay` (Decision ladder, Operation layout).
- [x] `ContextMenuRecovery` init/start/stop/maintain (2.5 s, annotated-session tap, AXRaise restore).
- [x] `RuntimeMenuOwners` register/resolve/remove (72-char token, no TTL, removed on close).
- [x] Confirm the two pseudo-tool strings: both are exact 21/18-byte literals in `__cstring`
      and are handled identically; `open_bu` appears to be a source-level alias.
- [x] Static-vs-dynamic check: live `hello` + `list_apps` over the UDS socket succeeded;
      18 methods in enum order, 14 capabilities, `requires_approval_token=false`,
      `service_identity` = binary SHA-256. Result recorded in `artifacts/kimicu-uds-protocol.json`.

## P1 — protocol + tool schemas
- [x] Extract the full 18-tool JSON schema from `__cstring` `0x10058ca60` → `artifacts/tool-schemas.json`
      (28,852 bytes; keys `schemas`, `native`, `aliases`).
- [ ] Cross-check against `codeact/domains/computer-use` + `uds.mjs` handshake gates.
- [ ] Write conformance vectors (hello/invoke/cancel/responses) for a compatible client.

## P2 — build the stack (decided)
- [x] Stack decided: Rust service (`cu-core` / `cu-platform` / `cu-macos`) + SwiftUI macOS shell.
- [ ] Scaffold `cu-core` (protocol/MCP/state), `cu-platform` (traits),
      `cu-macos` (AX, ScreenCaptureKit, CGEvent, SkyLight, NSXPC, SMAppService).
- [ ] Record the hard constraints: TCC identity, private APIs, SMAppService,
      `ProcessType=Interactive` timing sensitivity.
- [ ] Hard constraint: no telemetry, analytics, or event upload of any kind.

## UI contract (mockups → Mac app)
- [x] Control spec at **119 controls** over nine screens: 01=26, 02=11, 03=9, 04=19, 05=16, 06=7,
      07=8, 08=10, 09=13 (`mockups/src/screens/control-spec.json`).
- [x] Generated `docs/ui-control-registry.json` and `docs/ui/UI-INVENTORY.md` from the spec.
- [x] `docs/ui/` build contract written: data map, design system, behaviour, copy deck, geometry,
      localisation, and gap register.
- [x] Mockup geometry measured (`docs/ui/ui-measurements.json`, `scripts/measure-mockups.mjs`).
- [x] Runbook written: `docs/runbooks/mockups-to-mac-app.md` (frozen mockups → signed Mac app).
- [x] UI docs referenced from architecture, design, project plan and every epic sheet/prompt; RE11
      conformance epic added (`RT117`–`RT121`); `scripts/check-docs.sh` check 4 enforces the wiring.
- [x] Epic-prompt gap closure: gate commands, entry conditions, writer ownership, counts and the
      Safari containment rule aligned; PR #12.
- [ ] Residual open UI items: see `docs/ui/UI-GAP-REGISTER.md` §4.
