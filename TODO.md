# TODO — Anton-CU

## Delivery
- Branch: `main` (RE9 — Distribution & update merged via PR #31, squash `68391f9`, branch
  `topic/re9-distribution-update` deleted; RE8 — Record/replay merged via PR #29, squash `b6ffa50`,
  branch `topic/re8-record-replay` deleted; RE7 — Lifecycle & install merged via PR #27, squash
  `3cb17a8`; RE6 merged via PR #25, squash `9649e73`; RE5 merged via PR #24, squash `30b2c6d`;
  RE4 merged via PR #21; RE3 merged via PR #18, squash `1be4b58`; RE2 merged via PR #15; RE1/RE2
  remediation merged via PR #17; RE1 merged via PR #14; branches deleted). Working branch: `main`.
- Current work: **RE9 — Distribution & update is DONE** (merged to `main` via PR #31, squash
  `68391f9`; branch `topic/re9-distribution-update` deleted). All 22 tasks (`RT87`–`RT96` and
  appended `RT122`–`RT133`) landed: release assembly/signing/notarization
  (`scripts/release-macos.sh`, `--assemble-only`, `--verify-app`, `--sign`, `--bundle-version`,
  XcodeGen 2.49.1 archive path), `scripts/release-negative.sh`, release workflow hardening and
  `release-success` gating, update engine/helper/fence (`cu-core::update`, `cu-service::update`,
  `anton-cu update`), `settings.get`/`settings.set`, `update.check`/`update.prepare` (additive
  `staged:true`), route-08 three-press alignment and first-run registration, the recording/
  maintenance activity lease with additive `ANTON_CU_RECORDING_MAINTENANCE_FD`, `Casks/anton-cu.rb`,
  and README `## Install` (`R-108A`). Verification at merge: 4,622 Rust tests passed, 0 skipped;
  coverage 92.20% lines (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded;
  49 fixtures; Swift 23 app / 227 ShellKit tests; CI run `51187486466` green on `c21283c` including
  `Gate success`. Parity §10 `Update/**Total**` reads `7 match · 3 fixed · 0 mismatch · 0
  unverified` (`U-48` closed by RT131, `U-54` closed by `up10_update_ui_states`); overall gate
  summary 177 rows — 138 match · 28 fixed · 0 mismatch · 11 unverified (the 11 residual rows belong
  to Tools/Result/Input, owned by RE10); RT128's named Rec/MCP tests are green, so
  `Rec/**`/`MCP/recording` stay `match`. RT124 release-rehearsal evidence is recorded:
  `workflow_dispatch` `publish:false` run [51185494085](https://github.com/mbuckaway/anton-cu/actions/runs/51185494085)
  (guard and build-sign green — signed/notarized/stapled DMG+PKG built and verified, negative
  harness passed; publish and round-trip skipped; `Release success` green); the tag-driven CI path
  has not been exercised (no tag cut). Distribution is GitHub-only; `OPEN-7` (`anton-tcc-arm64`
  `tcc-integration` lane) is release-blocking, not a merge gate; no docs gate (`ci.yml` has no docs
  job; `ui-registry`/`gate` on `macos-15`; `core-linux` optional/informational). Next epic:
  RE10 — Parity closure and 1.0 hardening.
- Prior: RE8 — Record/replay is DONE (merged to `main` via PR #29, squash `b6ffa50`; branch
  `topic/re8-record-replay` deleted; all 12 tasks `RT75`–`RT86` landed; 4,276 Rust tests, 92.24%
  lines / 91.12% branches, 48 fixtures; Swift 200 ShellKit / 22 app tests; CI run `50906671106`
  green including `Gate success`; `Rec/**Total**` 14 match · 4 fixed · 0 mismatch · 0 unverified;
  `MCP/recording` `match`; `rec01`–`rec14`, `rec16`–`rec18`, `mcp05_recording_tools_and_consent`,
  `rec15_hud_controls`, `ui06_recording_hud_route`). The same PR removed the CI docs gate and
  `scripts/check-docs.sh`, moved `ui-registry`/`gate` to `macos-15`, and made `core-linux` optional.
  `OPEN-7` is carried from RE7: no `anton-tcc-arm64` runner and no `tcc-integration` job in
  `ci.yml`; real-permission tests are release-blocking per `CI-AND-RELEASE.md` §8, not a merge
  gate.
- Prior: `topic/epic-prompt-gaps` / PR https://github.com/mbuckaway/anton-cu/pull/13; PR
  https://github.com/mbuckaway/anton-cu/pull/11 (UI contract, diagrams).

## Done — RE9 distribution & update (PR #31 squash `68391f9`)
- [x] **RE9 is DONE** — merged to `main` via PR #31 (squash `68391f9`; branch
      `topic/re9-distribution-update` deleted). RT87–RT96 and appended RT122–RT133 landed: release
      assembly/signing/notarization (`scripts/release-macos.sh`, `--assemble-only`, `--verify-app`,
      `--sign`, `--bundle-version`, XcodeGen 2.49.1 archive path), `scripts/release-negative.sh`,
      release workflow hardening and `release-success` gating, update engine/helper/fence
      (`cu-core::update`, `cu-service::update`, `anton-cu update`), `settings.get`/`settings.set`,
      `update.check`/`update.prepare` (additive `staged:true`), route-08 three-press alignment and
      first-run registration, the recording/maintenance activity lease with additive
      `ANTON_CU_RECORDING_MAINTENANCE_FD`, `Casks/anton-cu.rb`, and README `## Install` (`R-108A`).
- [x] Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268)
      / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227
      ShellKit tests; CI run `51187486466` green on `c21283c` including `Gate success`.
- [x] RT124 release-rehearsal evidence recorded: run 51185494085 (`workflow_dispatch`, `publish:false`, `topic/re9-distribution-update`) — guard and build-sign green, publish/round-trip skipped, `Release success` green; tag-driven CI path not yet exercised (no tag cut).
- [x] RT131 closed `U-48` via `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `up04` is `match`.
- [x] `U-54` is closed by `up10_update_ui_states` (present and green in `cu-service::functional`);
      RT128's named Rec/MCP tests are verified green; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane) is release-blocking, not a merge
      gate; there is no docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`;
      `core-linux` optional/informational); distribution is GitHub-only.

## Next
- [ ] RE10 — Parity closure and 1.0 hardening: next epic (not started; the 11 residual unverified
      rows are RE10's audit scope).

## Non-goals — do not implement

- Telemetry / analytics / event upload. The original protocol is documented in
  `telemetry/DATA-SENT.md` (summary) and `telemetry/PROTOCOL.md` (full protocol) for a
  separate program only. Do not add it to the rewrite.

## Resolved — fine-grained permissions (user-requested, 2026-12-15)
- [x] Resolved by `RD-21` and `RD-22`: on macOS 27.3 app-control grants use Privacy & Security → System
      & App Protection Override with `+` → **Choose App** per-app scoping for the signed app (below
      27.3 the guide opens Accessibility); the broad machine-wide override is forbidden as a product
      path. Implementation is tracked in RE6 `RT63` (OS-aware onboarding copy and guide variant) and
      RE7 `RT71` (service guide routing, golden-host pane verification and `Q15` fallback) — see
      `docs/runbooks/permissions-and-tcc.md` §1a and `docs/ui/UI-GAP-REGISTER.md` §4.

## Remediation — `topic/re1-re2-remediation` (2026-12-16) — merged via PR #17
- [x] 2026-12-16 supermoon audit (39 items); remediation phases 1–4 are done and merged via PR #17
      (`2ef6490`; branch deleted).
- [x] RD-23/D-23 typed render errors (`RenderError::NegativeOffset`/`NegativeLimit`), fixture
      `target_divergence` + manifest hash, RE2 RT20/RT22 wording, PARITY `ax09`/`ax16` `fixed`.
- [x] RT11A shared response cap `prepare` + envelope hydration; `uds06` `match`, U-02 retired;
      parity counts before RE3 baseline: 120 match / 25 fixed / 32 unverified; spike 14 U-02 resolved.
- [x] CI-1 Swift line-budget fix (all scans exclude `*/.build/*`); PARITY selector check documented
      in `docs/CI-AND-RELEASE.md` §9 and runbook §3; 945 tests, 34 fixtures verified (31 at PR #17
      merge plus three RE3 static screenshot fixtures on `topic/re3-screenshots`).
- [x] PR #17 opened and squash-merged; branch `topic/re1-re2-remediation` deleted.

## P0 — finish decompilation
- [x] Ghidra working (40-min deadline + checkpoint); decompiled `run` / `_run` / `runRecorded` / `runAdmitted` / `ToolName.init`.
- [x] Recover the `dispatch` (0x10040927c) jump table: `u16` table at `0x10056bc10`, ×4 from `0x10040bb9c`;
      `ToolName.rawValue` table at `0x10056bec0`, ×4 from `0x10040e03c`. Map saved to `artifacts/tool-dispatch-table.json`.
- [x] Decompile `ServiceHandler.performWithContext` (`0x1002e3b20`): JSON parse, caller identity,
      `ObservationContextWire`, `recording_task_id`, 180 s default deadline, cancellation, `toolRunner`,
      and the `control_panel.open` / `control_panel.open_bu` pseudo-tools. Notes:
      `docs/re/notes/service-handler.md`.
- [x] Decompile all 18 `ToolRouter` handlers of the historical 0.7.6 build (r2ghidra). Notes in
      `docs/re/notes/<tool>.md`, pseudocode in `docs/re/pdg/<tool>.c`; 0.7.10 adds three
      system-state tools (`RT17A`).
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
- [x] Static-vs-dynamic check: the live 0.7.10 `hello` over the UDS socket returned 21 methods in
      enum order, 14 capabilities, `requires_approval_token=false`, and `service_identity` =
      binary SHA-256 (`30185f52…7398`); `tools/list` returned the 21-tool catalog. Recorded in
      `fixtures/kimicu-0.7.10/uds/hello-0.7.10.json` and `artifacts/kimicu-uds-protocol.json`.

## P0c — 0.7.10 re-pin (RT16A/RT17A)
- [x] Oracle re-pinned to KimiCU 0.7.10
      (sha256 `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`); captures pinned in
      `fixtures/kimicu-0.7.10/` with per-fixture hashes in `manifest.json`.
- [x] `RT16A` added to `RE1` (oracle re-pin and 21-tool contract); `RT17A` added to `RE2` for the
      three system-state tools (`subscribe_system_state`, `get_system_state`,
      `unsubscribe_system_state`); their handlers land in `RT17A`.

## P0d — 0.7.10 privacy/control-surface captures (2026-12-14)
- [x] B-8 / RD-17 recording privacy recovered: disposition encoding, 14-rule redactor table, secure-input no-text rule; fixtures `recording/{disposition-map,redactor,secure-input}.json`; RE8 pins the target tests — `rec07` → `RT79`, `rec09` → `RT80`, `rec10` → `RT80`.
- [x] B-1 / RD-18 MCP observation-state tracker recovered: 128 entries keyed by Surface, oldest-revision eviction, session-scoped; fixture `mcp/observation-state-bound.json`; RE5 `RT55` test pending.
- [x] B-5 / RD-19 / D-22 `debug_tap` release-disabled behind the `debug-tap` feature with no env override; fixture `input/debug-tap-availability.json`; `in18` fixed, U-34 retired, RT97 implements.
- [x] `uds05`/`uds10` capture tests read their fixtures; both rows `match`; U-01/U-03 retired.
- [x] O-4/O-5/O-7 closed: SwiftLint 0.65.1 + SwiftFormat 0.64.7 checksum-verified in `ci.yml`; Xcode/Node image defaults printed; branch protection `Gate success` strict, 0 approvals, enforce_admins true, no force pushes/deletions.

## P1 — protocol + tool schemas
- [x] Re-pinned the full 21-tool JSON schema to the 0.7.10 build → `artifacts/tool-schemas.json`
      (keys `schemas`, `native`, `aliases`); the original 18-tool extraction from `__cstring`
      `0x10058ca60` (28,852 bytes) is historical.
- [ ] Cross-check against `codeact/domains/computer-use` + `uds.mjs` handshake gates.
- [ ] Write conformance vectors (hello/invoke/cancel/responses) for a compatible client.

## P2 — build the stack (decided)
- [x] Stack decided: Rust service (`cu-core` / `cu-macos` / `cu-service`) + SwiftUI macOS shell.
- [x] Scaffold `cu-core` (protocol/MCP/state), `cu-macos` (platform seam), `cu-service` (daemon/MCP)
      and the Swift package skeleton on `topic/re1-walking-skeleton` (RE1 complete; merged to `main`
      via PR #14).
- [ ] Record the hard constraints: TCC identity, private APIs, SMAppService,
      `ProcessType=Interactive` timing sensitivity.
- [ ] Hard constraint: no telemetry, analytics, or event upload of any kind.
- [x] Close RE1: PR #14 merged (squash); `Gate success` green; branch deleted.
- [x] RE2 observation plane: DONE — PR #15 merged (squash; branch `topic/re2-observation-plane`
      deleted). All 13 tasks (`RT17`, `RT17A`, `RT18`–`RT28`) landed (746 tests green, 30 fixtures
      verified at merge; 945 tests and 34 fixtures verified on `main` after PR #17 and the RE3
      Phase 0 fixtures; coverage at merge 96.58% lines / 95.31% branches (4560/618); the golden-host
      ENTRY/bootstrap record is in `docs/spikes/17-observation-plane.md`, and real-AX conformance
      remains ENTRY for the `tcc-integration` lane and is not a GitHub CI job); `Gate success` green
      on the PR head.
- [x] RE3 Phase 0 fixtures/evidence landed on `topic/re3-screenshots`: three static 0.7.10
      screenshot fixtures captured and hashed (`screenshots/jpeg-encode.json`, `pixel-payload.json`,
      `lease-pool.json`); grant transition recorded in `docs/spikes/05-screencapturekit.md`; PARITY §6
      baseline correction applied.
- [x] RE3 — Screenshots and attachments: DONE — merged to `main` via PR #18 (squash, `1be4b58`;
      branch `topic/re3-screenshots` deleted). Landed: `cu-core/src/screenshot.rs` + `Capture` seam;
      `cu-macos/src/capture/*` with ScreenCaptureKit ObjC wrappers and ImageIO/CoreGraphics bindings
      in the single `ffi.rs`
      unsafe module; `cu-core/src/attachment.rs` five keys + RD-12 `sha256` over decoded bytes;
      RT33 observation capture wiring (primary + max 3 extras; `mode: "ax"` attaches nothing);
      RT34 memory-only `PreviewStore` and `preview.get` in `cu-service/src/admin.rs`. Verification
      on the merged branch: 1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) /
      92.12% branches (958/1040); 34 fixtures verified; 13/13 `shot::shot*` selectors plus
      `rt33_observation_attachments` and `rt34_preview_frame_store` in the default run.
      Golden-host real-SCK conformance executed 2026-12-17 and GREEN with the signed temp bundle
      `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4),
      hardened runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok;
      display 2048x857, `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`;
      subregion 320x200, `byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window
      989x646, `byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; all `status: ok`;
      evidence in `docs/spikes/05-screencapturekit.md`. Auth-dialog masking remains proven by the
      TCC-free seam/fixture test `shot06` (no live auth dialog used); the `tcc-integration` GitHub
      job remains planned/not present (O-13); the leased-window path still tracks the pool lease
      around single-shot `SCScreenshotManager` (not full leased `SCStream`); `PreviewStore` is
      shared across connections but the RT34 fake-session seam remains until RE8; the admin gate
      seam remains RE5 `RT53`. CI on PR #18 was green (all 8 checks passed including `Gate success`);
      branch `topic/re3-screenshots` deleted locally and on the remote.

## Done — RE4 input plane (merged via PR #21)
- [x] 15 tasks (`RT35`–`RT47` + `RT35A` + `RT47A`) landed on `topic/re4-input-plane`: input
      substrate (pid-scoped `CGEventPostToPid`, SkyLight bundle, signed keyboard), `OkResult` +
      `res01`/`res02` (RT35A), preflight + `ToolFailure` + pending-writes ladder (RT36), the ten
      input tools and service handlers, context-menu recovery, burst context (RT37–RT47), and the
      `activate_window::Result.effect` slot with the `PARITY.md` path-cell correction (RT47A).
- [x] Verification on the branch: 1871 tests passed, 0 skipped in the default nextest profile;
      coverage 92.78% lines (12876/13878) / 90.88% branches (1685/1854); 17 present `in::` +
      3 `res::` (`res01`, `res02`, `res06`) gate tests; 3 epic fixtures authored
      (`result/okresult-fieldset.json`, `input/burst-tag3.json`, `input/burst-clock.json`).
      `U-15`, `U-36` and `U-50` closed.
- [x] Honest limitation: 6 runtime-fixture-gated selectors/rows (`in04`, `in07`, `in10`, `in14`,
      `in16`, `in19`; `U-29`–`U-33`, `U-35`) were absent/`unverified` with `BLOCKING:` until a live
      TCC grant / Computer-app access captured the golden-host fixtures; no fixture invented.
      `in19` effect bytes were not observed on the wire; the later captures closed the runtime rows
      except `in10`/`in16` (`U-31`/`U-33`).
- [x] RE4 DONE — merged to `main` via PR #21; branch `topic/re4-input-plane` deleted.

## Open items (updated 2026-12-21)
- [x] Blocking: B-7 resolved 2026-12-14 (0.7.10 re-disassembly: depth 63, `nodes` +0x50; fixtures
      captured); B-10 resolved (doc set and fixture tree committed).
- [ ] Parity: unverified rows remain per `docs/PARITY.md` §Unverified register (`U-37`…`U-42`
      closed by RE8; `U-11` closed by RE5 `RT55`; the RE4 runtime-fixture rows `in04`/`in07`/`in14`/
      `in19` closed by their captured fixtures, while `in10`/`in16` (`U-31`/`U-33`) remain
      `unverified` because their production macOS seams return `PlatformError::Unavailable`;
      `in12`/`in13`/`in17` remain `unverified` with `U-51`/`U-52`/`U-53`; the rest per matrix).
- [x] CI: O-1, O-2, O-3, O-6 and O-10 closed — nightly `nightly-2026-12-01`, tool pins, SHA-pinned
      actions (`checkout`, `install-action`) and MSRV `1.85` are in `ci.yml`/`Cargo.toml`/
      `rust-toolchain.toml` (`docs/CI-AND-RELEASE.md` §2.2, §11). The ~3,000-line production Swift
      budget is a design goal only (RD-3/RD-26/O-10): it is tracked in review and asserted nowhere
      in `ci.yml`, `Cargo.toml`, `rust-toolchain.toml`, tests or the local gate.
- [x] CI: O-9 and O-14 are closed by RE9 (`O-9` guard commit-count `CFBundleVersion`; `O-14` pinned
      XcodeGen 2.49.1 archive path in `release.yml`/`scripts/release-macos.sh`), and `O-16` records
      the removed docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` run on `macos-15`;
      `core-linux` is optional/informational). `SIGN-1` is resolved (2026-12-17) with the six signing
      secrets, both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`,
      `DEVELOPER_ID_INSTALLER_IDENTITY`) and the combined `.p12`, and the `minisign` pin (`O-5`) is
      closed at CLI 2.0.1 (`sha256
      ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`). **PKG is now a required
      release asset per owner direction 2026-12-17**: the four assets are `.dmg`, `.pkg`,
      `SHA256SUMS` (two lines) and `SHA256SUMS.minisig`. `OPEN-7` (`anton-tcc-arm64`
      `tcc-integration` lane) remains release-blocking per `CI-AND-RELEASE.md` §8, not a merge gate.
- [x] RE9: merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update`
      deleted). RT124 release-rehearsal evidence recorded: run 51185494085 green; RT131 closed
      `U-48` via `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
      `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `U-54` is closed by
      `up10_update_ui_states` (present and green in `cu-service::functional`); RT128's named Rec/MCP
      parity tests are green (4,622 Rust tests, 0 skipped, 92.20% lines / 90.75% branches, 49
      fixtures), so `Rec/**`/`MCP/recording` stay `match`; parity gate summary 177 rows — 138
      match · 28 fixed · 0 mismatch · 11 unverified, the 11 residual rows owned by RE10; distribution
      is GitHub-only.

## UI contract (mockups → Mac app)
- [x] Control spec at **120 controls** over nine screens: 01=26, 02=11, 03=9, 04=19, 05=16, 06=7,
      07=8, 08=11, 09=13 (`mockups/src/screens/control-spec.json`).
- [x] Generated `docs/ui-control-registry.json` and `docs/ui/UI-INVENTORY.md` from the spec.
- [x] `docs/ui/` build contract written: data map, design system, behaviour, copy deck, geometry,
      localisation, and gap register.
- [x] Mockup geometry measured (`docs/ui/ui-measurements.json`, `scripts/measure-mockups.mjs`).
- [x] Runbook written: `docs/runbooks/mockups-to-mac-app.md` (frozen mockups → signed Mac app).
- [x] UI docs referenced from architecture, design, project plan and every epic sheet/prompt; RE11
      conformance epic added (`RT117`, `RT119`–`RT121`; `RT118` removed 2026-12-21); references are
      verified by review (no automated docs check).
- [x] Epic-prompt gap closure: gate commands, entry conditions, writer ownership, counts and the
      Safari containment rule aligned; PR #13.
- [ ] Residual open UI items: see `docs/ui/UI-GAP-REGISTER.md` §4.
