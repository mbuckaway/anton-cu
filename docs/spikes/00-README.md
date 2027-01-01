# 00-README

Phase-0 environment and capability probes for the Anton-CU port. Each record answers one question
that a later phase would otherwise discover the hard way: does the pinned toolchain exist, does the
SwiftUI shell API exist, can the peer-validation and input symbols be linked, is the machine already
trusted for Accessibility and Screen Recording, and can a signed artifact be produced at all.

**Run date:** 2026-12-11 (records 01–07); 2026-12-13/14 for records 10–18; 2026-12-23 for the RE10 records 19–23 and 25–26; 2026-12-24 for the record 24 rollback rehearsal (RE10 `RT105`, PASS after the three fixes — see its row) and the record 27 TDD red-evidence record; 2026-12-31 for record 28 (Settings deep links on macOS 27.4, Q15 re-resolution).
**Probe host:** macOS 27.2.1 (build 26B131), arm64, Xcode 27.2 toolchain (Swift 6.4.2, SDK
MacOSX27.2) for records 01–07. This is the development host; records 01–07 runtime results are host
facts on this earlier OS, while the plan's golden host is the adopted macOS 27.3 (build 26C60)
arm64 host (`RD-20`, `15-golden-host.md`). Records 10–18 ran on the same capture host, then macOS
27.3 (26C60) per `15-golden-host.md`; the RE2 entry record (`17-observation-plane.md`) records the
golden-host deviations accepted under `RD-20`.
**Rule:** a failed or partial probe is recorded as observed and is never deleted or edited into a
pass; later resolutions are noted with their date and evidence.

## Status table

`PASS` = the probe ran here and produced the stated evidence. `ENTRY` = the mechanism is proven but
the live/runtime behaviour needs a grant, credential or target that cannot be created
non-interactively on this host; it is a required first task of the named phase. `BLOCKING` = the
named deliverable cannot be produced on this host and needs an external input.

| Probe | Evidence | Status |
|---|---|---|
| 01 toolchain — pinned stable compiler and local gate tools | `01-toolchain.md` §What was run | PASS |
| 01 toolchain — dated coverage nightly ≥ `2026-12-01` with `llvm-tools-preview` | `01-toolchain.md` §Observed result | ENTRY (RE1) → resolved 2026-12-14: `nightly-2026-12-01` + `llvm-tools-preview` pinned in `.github/workflows/ci.yml` and `docs/CI-AND-RELEASE.md` §2.2; `rust-toolchain.toml` pins `1.100.0` |
| 02 UI shell boundary — SwiftUI `@main` + `MenuBarExtra` + `Settings` | `02-ui-shell-boundary.md` §What was run | PASS |
| 03 UDS peer validation — `Security` framework linkability | `03-uds-peer-validation.md` §What was run | PASS |
| 03 UDS peer validation — live same-user gate | `03-uds-peer-validation.md` §ENTRY | ENTRY (RE5) → resolved 2026-12-28: the peer gate is proven in the default integration profile (`uds21`–`uds24`; unsigned same-user rejection and developer override) and on the golden host by `RT159` real signed-peer conformance (`scripts/signed-peer-conformance.sh` exited 0 with `{"signedPeer":"accepted","unsignedPeer":"rejected"}`, 2026-12-27), exercised as T7 signed-peer in the green `tcc-integration` lane on `main` (run `52227710399`, head `edfed53`, 2026-12-28; `O-13`/`OPEN-7` closed) |
| 04 AX observation — preflight trust check | `04-ax-observation.md` §What was run | PASS |
| 04 AX observation — AX tree capture and Electron priming | `04-ax-observation.md` §ENTRY | ENTRY (RE2) → entry grant obtained 2026-12-14 on the signed harness `ca.buckaway.anton-cu.harness`; see `17-observation-plane.md` (real-AX conformance is not a default-gate step) |
| 05 ScreenCaptureKit — screen-capture preflight check | `05-screencapturekit.md` §What was run | PASS |
| 05 ScreenCaptureKit — real window/display capture | `05-screencapturekit.md` §ENTRY | ENTRY (RE3) → grant transition observed 2026-12-16 on the signed harness `ca.buckaway.anton-cu.harness` (`CGPreflightScreenCaptureAccess() == true`); real capture conformance recorded in Phase 7; `tcc-integration` lane green on `main` (run `52227710399`, head `edfed53`, 2026-12-28; T2 capture-conformance, T6 auth-mask) |
| 06 input injection — `CGEventPostToPid` linkability | `06-input-injection.md` §What was run | PASS |
| 06 input injection — live pid-scoped posting | `06-input-injection.md` §ENTRY | ENTRY (RE4) → live pid-scoped injection PASS 2026-12-18 (`06-input-injection.md` §ENTRY observed); `tcc-integration` lane green on `main` (run `52227710399`, head `edfed53`, 2026-12-28; T1 frozen 17-row selector, T3 input-conformance) |
| 07 signing — keychain → self-signed identity → `codesign` → `--verify` | `07-signing-notarization.md` §What was run | PASS |
| 07 signing — first Developer ID-signed, notarized release | `07-signing-notarization.md` §BLOCKING | BLOCKING (RE9) → resolved for the local build/signing path: RE9 merged (PR #31, squash `68391f9`) with the Developer ID Application/Installer identities, six signing secrets and notarization credentials; the `RT105` rollback rehearsal built N/N+1 signed and notarized bundles on the golden host (2026-12-24); the tag-driven release publish/round-trip/four-asset path remains unexercised until the `v0.9.0` rehearsal release (RE13 `RT172`–`RT176`; `O-18`) |
| 10 AX depth — 0.7.10 depth cap 63 and node cap 4,000 | `10-ax-depth.md` §Observed values | PASS (recorded 2026-12-14) |
| 11 snapshot payload layout — `AxSnapshot.nodes` at +0x50 | `11-snapshot-payload-layout.md` §Observed values | PASS (recorded 2026-12-14) |
| 12 recording privacy — disposition encoding, redactor table, secure-input rule | `12-recording-privacy.md` §Observed values | PASS (recorded 2026-12-14); target tests RE8 `RT79`/`RT80` (secure-input fixture pins `RT80`) |
| 13 state schema — update state and recovery-journal schemas, target envelopes | `13-state-schema.md` §Observed values | PASS 4/4 state-file checks (recorded 2026-12-13); `U-48` closed by RE9 `RT131` (fixture `update/state-schemas.json`; `up04` `match`) |
| 14 UDS probe — read-only 0.7.10 hello/invoke/framing transcript | `14-uds-probe.md` §Observed | PASS for the probe set; `U-01`/`U-02`/`U-03` verified at 0.7.10 (`uds05`/`uds06`/`uds10` `match`, U-01/U-02/U-03 retired; `U-02` resolved by RT11A); `U-08` retired by the RE1–RE4 remediation PR #23 (`uds23` `fixed`, `uds23_peer_seccode_mapping` green); `U-04`/`U-05`/`U-06`/`U-09` closed by RE5 (`uds16` fixed D-24/RD-24, `uds25` fixed D-25/RD-25; `PARITY.md:617-624`); `U-11` closed by RE5 `RT55` |
| 15 golden host — host recipe and TCC grant matrix | `15-golden-host.md` §Match against the recipe / §RT160 resolution / closeout | ENTRY for RE7 — not PASS (host matches 1/7 recipe checks; TCC grant matrix unreadable; recorded 2026-12-13); host adopted as the plan's golden host by `RD-20` (2026-12-15) with the recorded accepted deviations (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items), macOS 14 remaining the deployment floor; grant-dependent work stays ENTRY (RE7) → closed by disposition 2026-12-28 (`RT160`): read-only recon records macOS 27.4 (26D5036l) arm64 and the `Odyssey G75F` main display at native 3440x1440 with `UI Looks like: 3440 x 1440 @ 60.00Hz` (1:1, verified not scale-locked), synthetic-app provisioning dispositioned to per-run targets (`scripts/ax-target.m` built into `AXTarget.app` per `scripts/ax-conformance.sh` run) and per-run temporary signed `ca.buckaway.anton-cu.harness` bundles on the `RD-20` daily-use host, TCC grant state observed indirectly via public trust probes (`RT156`/`RT157`/`RT158`) without reading `TCC.db`, live proofs exercised by the green `tcc-integration` lane on `main` (run `52227710399`, head `edfed53`, 2026-12-28; `RT163`); earlier ENTRY history kept; no user data captured |
| 16 fixture verifier — offline manifest/hash verifier and negative cases | `16-fixture-verifier.md` §Three runs | PASS (recorded 2026-12-13) |
| 17 observation plane — RE2 Phase-2 conformance record (`ax01`–`ax19`, `U-20`–`U-25`, `U-50A`–`U-50F`) | `17-observation-plane.md` §Default-gate conformance | PASS for the default gate (seam/fake + committed fixtures; recorded 2026-12-14); real-AX conformance is PASS on the golden host (`RT157`, 2026-12-27; image-mode/system-state runtime probes remain ENTRY-limited, see record); permission review resolved by `RD-21`/`RD-22` (2026-12-15); `tcc-integration` lane green on `main` (run `52227710399`, head `edfed53`, 2026-12-28; T5 ax-conformance, T6 auth-mask) — `O-13`/`OPEN-7` closed by `RT163`; golden-host RT06 (host preparation) closed by disposition 2026-12-28 (`RT160`: host macOS 27.4 build 26D5036l arm64, native 3440x1440 display, synthetic targets provisioned per run; `15-golden-host.md` §RT160 resolution / closeout) |
| 18 control surfaces — observation-state bound (`B-1`) and `debug_tap` availability (`B-5`) | `18-control-surfaces.md` §Observation-state tracker / §`debug_tap` availability | PASS (recorded 2026-12-14); `DESIGN.md` cross-reference for `RD-18` and `RD-19`/`D-22` recorded 2026-12-15 |
| 19 parity audit — UDS/result (`U-01`–`U-19`, matrices 1–4; RT99) | `19-parity-audit-uds-result.md` §Commands and results / §Restated matrices 1–4 | PASS (2026-12-23) — 20/20 audit tests; `U-12`/`U-13`/`U-14`/`U-16`/`U-18`/`U-19` closed to `match`; matrices 1–4 total 79 rows · 64 match · 15 fixed · 0 mismatch · 0 unverified |
| 20 parity audit — observation/screenshot (`U-20`–`U-28`, matrices 5–6, RT146 closures; RT100) | `20-parity-audit-observation-screenshot.md` §Commands and results / §RT146 | PASS (2026-12-23) — 32 matrix-5/6 gate tests plus 2 scaling tests; four `match`-row limitation closures (list_apps filter/sort, `ERROR_ENCODE`, cache wiring, `BoundedScreenshot` layout); matrices 5–6 total 32 rows · 29 match · 3 fixed · 0 mismatch · 0 unverified |
| 21 parity audit — input and five seam wirings (`U-31`/`U-33`/`U-51`/`U-52`/`U-53`, matrix 7; RT101) | `21-parity-audit-input.md` §Commands and results / §Five seam implementations | PASS (2026-12-23) — 13/13 audit tests; five seams wired; matrix 7 reads 24 rows · 18 match · 6 fixed · 0 mismatch · 0 unverified (`fixed` RD-29…RD-33 / D-32…D-36) |
| 22 parity audit — recording (`U-37`–`U-42`, matrix 8, privacy negatives; RT102) | `22-parity-audit-recording.md` §Commands and results / §Privacy end-to-end evidence | PASS (2026-12-23) — 22 tests (17 matrix rows + 5 production privacy-pipeline tests); disposition map read as raw bytes; synthetic-data scan 0 matches; matrix 8 reads 18 rows · 14 match · 4 fixed · 0 mismatch · 0 unverified |
| 23 parity audit — UI/update (`U-46`, `U-48`, matrices 9–10; RT103, RT134 validation) | `23-parity-audit-ui-update.md` §Commands and results / §Matrix totals | PASS (2026-12-23) — Swift 24 app tests at run time (28 on the current branch) + 236 ShellKit tests, `up04`/`up10`/`ui12` green; `status.get` placeholder update binding fixed to design; matrices 9–10 total 24 rows · 19 match · 5 fixed · 0 mismatch · 0 unverified |
| 24 rollback rehearsal — golden-host updater end-to-end/rollback (RT105) | `24-rollback-rehearsal.md` §Observed steps / §Defects found and fixed (run 2026-12-24, fixed tree) | PASS (2026-12-24) — signed N 0.1.0/N+1 0.1.1 built from the fixed tree; fresh LaunchServices install registers/starts the agent (job running, socket live); `N → N+1` apply via real admin UDS + `anton-cu update` returns `{"ok":true}`, bundle 0.1.1 live, agent restarted from new bundle (parent bundle 41), runtime_version 0.1.1; forced-failure rollback of broken 0.1.2 from 0.1.1 and broken 0.1.1 from 0.1.0 restores the previous bundle, re-submits/runs the restored agent, reports typed `update_apply_failed`, keeps state intact and finalises the interrupted session `interrupted` (never complete); uninstall removes the agent and reinstall re-bootstraps it; KimiCU side-by-side shares no bundle/label/socket/token/state dir/recordings root and is untouched. Three defects found and fixed in the history (fresh-install notFound registration, BundleProgram/launchctl and modern bootout code, post-bootout kickstart fallback to SMAppService register). Tag-driven publish/round-trip/four-asset path remains unexercised until the 1.0 tag (`docs/CI-AND-RELEASE.md` §11 O-18) |
| 25 golden-host drift — macOS 27.4 / 26D5036g vs RD-20's 27.3 / 26C60 (RT143) | `25-golden-host-drift.md` §Drift / §Decision and closing | PASS (2026-12-23) — same arm64 host/binary pin; structural goldens green; no fixture re-capture; macOS 14 floor and TCC path unchanged; registered as `RD-27`; `OPEN-7` closed by `RT163` (`tcc-integration` lane green on `main`, run `52227710399`, head `edfed53`, 2026-12-28) |
| 26 input-seam recovery — five outlined production input seams (RT101) | `26-input-seam-recovery.md` §Disposition summary / §Unrecovered register | PASS (2026-12-23) — no seam qualifies for `match`; `U-31`/`U-33`/`U-51`/`U-52`/`U-53` `fixed` under RD-29…RD-33 / D-32…D-36; unrecovered bodies registered, not guessed |
| 27 TDD red evidence — observed red-first failures for RE10 `RT97`/`RT99`/`RT101`/`RT103`+`RT134`/`RT105` fixes/`RT135`/`RT136`/`RT139`/`RT141`/`RT146`/`RT147` | `27-tdd-red-evidence.md` §Observed red-first evidence by task | RECORDED (2026-12-24) — per-task observed red failures and compile errors before the green changes; branch squashed/combined, so red tests and green code share commits; this record is the observed red evidence |
| 28 Settings deep links — `x-apple.systempreferences` override/Accessibility/Screen Recording URLs on macOS 27.3+ (Q15 re-resolution) | `28-settings-deep-links-macos-27-4.md` §1 Local extension binary / §2 Host probe / §3 External measured reports / §4 Decision | PASS (2026-12-31) — extension binary exports `Privacy_Accessibility`/`Privacy_ScreenCapture` under `com.apple.settings.PrivacySecurity.extension`; independent measured reports confirm `…PrivacySecurity.extension?Privacy_Accessibility` opens the System & App Protection Override pane on 27.3+; host probe returns System Settings owner/bounds via `CGWindowListCopyWindowInfo` without Screen Recording or Accessibility (title `nil`); `override_pane_verified: true`, pane `system_app_protection_override`; live pane visual confirmation is the signed-app check |

## Host facts established once

| Fact | Value | Source |
|---|---|---|
| Architecture | `arm64` | `01-toolchain.md` |
| macOS | 27.2.1 (26B131) | `01-toolchain.md` |
| Rust stable | `1.100.0 (0ef1bc386 2026-11-09)`, Cargo `1.100.0 (3acc79c0c 2026-11-05)` | `01-toolchain.md` |
| Rust edition | 2024 accepted by the pinned stable | `01-toolchain.md` |
| Swift | 6.4.2 (swiftlang-6.4.2.1.9, clang-2100.4.1.1.1), target `arm64-apple-macosx27.2.0` | `01-toolchain.md` |
| Accessibility trust | `AXIsProcessTrusted() == false` | `04-ax-observation.md` |
| Screen Recording preflight | `CGPreflightScreenCaptureAccess() == false` (unsigned 2026-12-11 probe); `true` on the signed harness `ca.buckaway.anton-cu.harness` (2026-12-16 transition, test-host override grant only — `RD-22`) | `05-screencapturekit.md` |
| Developer ID identities | `0 valid identities found` (2026-12-11 default-keychain probe state; the G2 Developer ID identity now exists at `~/traillens-signing` on the golden host per `RD-20` / `17-observation-plane.md`) | `07-signing-notarization.md` |
| Notarization credentials | no `~/.appstoreconnect/private_keys`, no `~/Library/Developer/notarytool` profile dir | `07-signing-notarization.md` |

## Scope and reconciliation notes

- Records 01–07 are the **host/toolchain de-risk set**; records 10–18 are the Phase-0/RE2 evidence
  and conformance set (AX depth, snapshot layout, recording privacy, state schema, UDS probe, golden
  host, fixture verifier, control surfaces, and the RE2 observation-plane conformance record); records
  19–23 and 25–26 are the RE10 parity-audit and seam-recovery records (2026-12-23, branch
  `topic/re10-parity-hardening`); record 24 (rollback rehearsal, RE10 `RT105`) is present and
  records the 2026-12-24 host run, which passes after the three defects found and fixed in the
  history (see its row); record 27 records the observed TDD red-first evidence for RE10. The
  original host-probe host was macOS 27.2.1 and later records ran on macOS 27.3 (26C60,
  `15-golden-host.md`) then macOS 27.4 / 26D5036g (`25-golden-host-drift.md`, `RD-27`). Real-AX
  conformance stays an additional golden-host check, not a default-gate step
  (`17-observation-plane.md`).
- **Reconciled (2026-12-11):** `docs/PROJECTPLAN.md` now cites `docs/spikes/NN-<slug>.md` everywhere;
  no bare `spikes/` reference remains in the plan. These records are at the plan's canonical path, so
  no move is needed and the Phase 0 exit check cites them as-is.
- Runtime probes 04–06 ran as an ad-hoc `swiftc` binary, not as `AntonCU.app`. TCC keys a grant to a
  code identity, so the observed `false` values say nothing about the eventual app's grants; they
  say that **this host has no current grant** for this unsigned probe binary.
- The probe host is macOS 27.2.1 and the SDK is 27.2, while the deployment floor is macOS 14.0.
  Probe 02 type-checks against `arm64-apple-macos14.0`; every Swift file in the port must be built
  with an explicit deployment target so SDK 27 API surface cannot leak in accidentally.

## Supersession notes (2026-12-19)

- **RE1 evidence-record numbering and `hello.methods` count.** The RE1 sheet/prompt cite evidence
  records 10–17, but the records actually present are 10–16 and 18; `hello.methods` is 21 names at
  this revision (20 default methods plus `debug_tap`, RD-19/D-22).
- **RE3 "What remains for RE3: nothing" and gate 7.6.** The RE3 sheet's "nothing remains" statement
  contradicts its documented limitations, and the historical gate-7.6 grep expecting 1 file to mention
  `response_too_large` now counts 3 after the RE5 dispatch (`crates/cu-core/src/uds/dispatch.rs`).

## Supersession notes (2026-12-28)

- **`tcc-integration` lane landed and green on `main` (`RT163`).** The self-hosted runner
  `markmacmini-2` is registered and online since 2026-12-27 (labels `self-hosted, macOS, ARM64,
  anton-tcc-arm64`, v2.339.1 at `~/actions-runner`, LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2`). `.github/workflows/ci.yml` has the
  `tcc-integration` job since PR #39 (squash `edfed53`): T0 wake display (`caffeinate`) and unlock
  the signing keychain in the runner session from the 0600 file `~/traillens-signing/.work/kc.pw`,
  T1 frozen 17-row input selector with count assert == 17, T2 capture-conformance, T3
  input-conformance, T4 tcc-reidentity, T5 ax-conformance, T6 auth-mask, T7 signed-peer. The first
  green lane run on `main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28; TCC
  integration T0–T7 and all required jobs success); pre-merge validation was `workflow_dispatch`
  run `52222684623` (branch head `c9bb2b9`, green including the lane). `O-13` and `OPEN-7` are
  resolved/closed. Earlier spike statements that the lane is pending, planned, not in
  `.github/workflows/ci.yml`, not a CI run id, or that `main` has no green lane run are superseded
  by this note; all recorded golden-host run evidence is preserved.


## Supersession note (2026-12-31)

- **Q15 re-resolution — System & App Protection Override deep link.** Record 28
  (`28-settings-deep-links-macos-27-4.md`) supersedes the RE7 `RT71` "no verified override deep
  link" finding: the installed `com.apple.settings.PrivacySecurity.extension` exports
  `Privacy_Accessibility` / `Privacy_ScreenCapture`, and independent measured reports on macOS
  27.3+ confirm `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
  opens the pane titled **System & App Protection Override**. The service sets
  `override_pane_verified: true` and returns `pane: "system_app_protection_override"` on 27.3+;
  the Privacy & Security root URL remains only as a fallback. The tracker docks by System Settings
  window owner PID/bundle id and bounds only (window title is not observable without Screen
  Recording, and is not needed). Earlier statements that no override deep link exists, that
  `override_pane_verified` is false, or that the guide returns `privacy_and_security_root` on 27.3+
  are superseded by record 28; all recorded RT71 host evidence is preserved.
