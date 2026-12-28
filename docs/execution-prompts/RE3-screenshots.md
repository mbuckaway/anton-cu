> Paste everything below the rule into the executing agent.

---

# RE3 — Screenshots and attachments (Phase 3): execution prompt

**Status note (2026-12-17): DONE — merged to `main` via PR #18 (squash, `1be4b58`), branch
`topic/re3-screenshots` deleted; gate green on the merged branch.** RT29–RT34
landed: 1082 tests passed, 0 skipped; coverage 92.73% lines (7184/7747) / 92.12% branches
(958/1040); PARITY §6 13/13 rows (12 match + 1 fixed, `shot11`/D-19); 34 fixtures verified; all 13
`shot::shot*` selectors plus `rt33_observation_attachments` and `rt34_preview_frame_store` in the
default run. Golden-host real-SCK conformance executed 2026-12-17 and GREEN with the signed temp
bundle `ca.buckaway.anton-cu.harness` (Developer ID Application: MARK BUCKAWAY (XYXZZT45G4),
hardened runtime `flags=0x10000(runtime)`, Team XYXZZT45G4, LaunchServices): preflight ok; display
2048x857, `byte_length` 30942, `is_blank=false`, `fnv1a64=5c1557113738f319`; subregion 320x200,
`byte_length` 1884, `is_blank=true`, `fnv1a64=bb14c02b99e4c50c`; window 2023 989x646,
`byte_length` 82242, `is_blank=false`, `fnv1a64=111a1ee2ac7f60a2`; full evidence in
`docs/spikes/05-screencapturekit.md`. Honest scope: auth-dialog masking remains proven by the
TCC-free seam/fixture test `shot06_auth_dialog_masking` (no live auth dialog used); the
`tcc-integration` GitHub job is planned/not present (O-13); the leased-window path tracks the pool
lease around the single-shot `SCScreenshotManager` (not a full leased `SCStream`); `PreviewStore`
is shared across connections but the RT34 fake-session seam remains until RE8; the admin gate
seam remains RE5 `RT53`. CI on PR #18 was green (all 8 checks passed including `Gate success`);
PR #18 merged to `main` via squash `1be4b58` and branch `topic/re3-screenshots` was deleted. No
RE3 work remains. See `docs/epic-task-sheets/RE3-screenshots.md` §11.

**Supersession note (2026-12-28):** `O-13` is RESOLVED and `OPEN-7` is CLOSED: the `tcc-integration`
job landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`); the first green lane run on
`main` is CI run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), with
pre-merge `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) green including the lane.
The planned/not-present `tcc-integration` statements below are the historical RE3 record.

You are the executing agent for **`RE3` — Screenshots and attachments**, Phase 3 of the Anton-CU
port. You own six tasks: **RT29, RT30, RT31, RT32, RT33, RT34**, and nothing else. This prompt is the
1:1 pair of `docs/epic-task-sheets/RE3-screenshots.md`; if the two disagree, the sheet and
`docs/PROJECTPLAN.md` §4 govern and you report the drift before writing code.

**Why it matters.** Observation is text only until an agent can see the screen. This epic turns a
bounded AX observation into a JPEG the agent can reason about: five capture modes, an immediate typed
permission failure, auth-dialog masking, the five-key attachment dict plus the RD-12 `sha256`, the
shared 8 MiB response cap, and an in-memory preview frame for the menu-bar route that arrives in
`RE6`. `RE4` (input) cannot verify an effect without a frame, so Phase 3 is on the critical path
`M3` → `M4` (`PROJECTPLAN.md` §7.2).

**Mandates that bind every task.**

- **Writer:** every task is written by **`tdd-rust-writer`**, one writer at a time. PR fixes go to
  `pr-fix-rust-writer`. A fix never edits a test to match a bug.
- **Coverage:** the floor is **90% line and 90% branch** on the workspace, with non-zero line and
  branch counts; the only permitted exclusion is `src/main.rs`. Never lowered, never averaged, never
  satisfied by a filtered suite, never an excluded module.
- **Oracle:** the pinned source, never `main`. The oracle is the binary
  `/Applications/KimiCU.app/Contents/MacOS/kimi-cu` (SHA-256
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, not redistributed), the
  repo pin `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`, the committed `artifacts/*.json`, and the
  in-repo RE notes. Port behaviour, not vibes.
- **Fixtures:** captured from the pin, hashed in `fixtures/kimicu-0.7.10/manifest.json`, compared
  with exact asserts or structural snapshots. A self-asserting round-trip is not evidence.
- **Runtime:** no async runtime. Platform callbacks resolve a channel; cancellation is an
  `AtomicBool` plus the platform stop call.
- **No deferral:** an unresolved decision is an `OPEN:` (choose, record, proceed) or a `BLOCKING:`
  (stop, stay green, report). "Later" is not a status.

## Read first (in order)

1. `docs/PROJECTPLAN.md` — §2.1 (`RE3` row), §2.2 (`RE3` deliverables and depends-on), §3 Phase 3
   (Owner / Entry / Prove / Exit), §4 "RE3 — Screenshots and attachments" (RT29–RT34), §5.1
   (testing tiers and TDD), §5.2 (merge gate), §5.3 (security and containment), §5.6 (engineering
   standards), §5.7 (WBS-100%), §6 (`PR-2`, `PR-14`, `PR-15`), §7.1 (`M3`), §7.2 (critical path),
   §7.3 (RESOLVED B-3 / RD-12).
2. `docs/ARCHITECTURE.md` — §1.1 (RD-1, RD-3, RD-4A, RD-5, RD-11, RD-12, RD-20, RD-21, RD-22), §3 (planes and
   containers), §4.1 (crates and dependency rules), §4.2 (`admin` tier, incl. `preview.get`), §4.4
   (the Capture row), §5.1 (Attachment), §5.2 (Screenshot and capture bounds), §6 Flow 3, §7.6
   (screenshots never persisted), §9.3 (preview frames memory-only), §9.4 (10 s cap, ≤3 extra
   windows).
3. `docs/DESIGN.md` — §2.2 (port-order step 5), §2.3 (attachment `sha256`), §3.1–§3.2 (crate graph
   and target layout), §3.4 (async boundary), §4.2 (boundary rules), §5.2 (invariants), §6.1
   (oversize reply), §6.3 (result + attachment fields), §6.4 (`admin` ops), §6.5 (preview frames),
   §6.7 (serialization pitfalls), §8.1–§8.3 (tiers, coverage, fixtures and the golden host).
4. `docs/PARITY.md` — §Oracle pin (the pin, the artifact hashes, the pin-integrity check), §Fidelity
   classes (screenshot image payload is `unverified`; metadata and keys are `bytes`/`semantic`),
   §RFR register (`RFR-8`; `RFR-6` on the `shot11` row), §6 "Screenshots and attachments" (all 13
   rows, ascending), §Divergences (`D-19`), §Unverified register (`U-26`, `U-27`, `U-28`),
   §Capture and promotion (steps 1–6), §ID integrity.
5. `docs/REQUIREMENTS.md` — `R-09`, `R-40`, `R-41`, `R-42`, `R-43`, `R-44`, `R-45`, `R-46`, `R-110`,
   `R-112`.
6. `docs/CI-AND-RELEASE.md` — §1 (invariants), §2.1 (the TCC lane), §2.2 (toolchain and tool pins),
   §4.1 (the canonical gate command list), §4.2 (what each step proves), §4.3 (a trustworthy green),
   §4.4 (what a PR carries), §8 (release checklist).
7. `docs/source-inventory.md` — §ScreenCaptureKit (lines 332–348), §Screenshot attachments (lines
   350–359), Gaps 33, 34, 35, 39 (lines 683–689).
8. **Source-oracle file (primary, local-only and optional):** `docs/re/notes/screenshot-capture.md` —
   read all 351 lines when present. It is the recovered body of
   `Screenshot.Screenshot.capture@0x100204524`: preflight, mode table, geometry, stream configuration,
   the leased path, post-processing order (masks → crop → encode), the exact error strings, and the
   "what a Rust reimplementation must replicate" list.
9. **Source-oracle file (attachments, local-only and optional):**
   `docs/re/notes/uds-send-result.md` lines 119–207 — the top-level `image_b64` → one attachment
   (5 keys), the `screenshots` hydration (6 keys, dedupe by id), the response envelope, and the 8 MiB
   `prepare` close.
10. **Source-oracle file (the cap and extras, local-only and optional):**
    `docs/re/notes/get-app-state.md` lines 125–161 — `uptime + 10.0 s`, at most 3 extra windows, and
    `WindowReadbackCapture` / `BoundedScreenshot { bounded, anchor, refreshedAccessibility, isBlank }`.
11. `docs/KIMICU-HOW-IT-WORKS.md` lines 270–272 (the 10 s cap and 3 extra window screenshots),
    lines 401–403 (the ScreenCaptureKit backend) and `docs/REA-FINDINGS.md:154` (the
    never-populated `RuntimeAttachment.sha256`).
12. `artifacts/tool-schemas.json` — the `get_app_state` and `get_window_state` input schemas:
    `mode` ∈ {`full`, `image`, `ax`}, `additional_window_ids` (max 3, same-app transient windows
    included automatically), `rect` (window-local points, native resolution), and
    `screenshot_detail` ∈ {`standard`, `high`} with the shared dual caps (long edge ≤ 2048, short
    edge ≤ 1536, native pixels never upscaled). Description bytes are mojibake (F-5); the enums and
    numbers are usable.
13. `docs/spikes/05-screencapturekit.md` — §"ENTRY (RE3)": the three things RT29 must do on the
    RD-20 golden host (macOS 27.3 (26C60) arm64), and the recorded
    `CGPreflightScreenCaptureAccess() = false` for the probe binary. `docs/spikes/15-golden-host.md`
    and `docs/spikes/17-observation-plane.md` — the RD-20 adopted golden host (accepted deviations
    macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app
    provisioning were not accepted and remain host-preparation/RT06 items; macOS 14 deployment floor)
    and the grant state.
14. `docs/runbooks/permissions-and-tcc.md` — §1 (the Screen Recording row), §3 (grant and reset on a
    development machine), §4 G-1/G-2/G-3/G-10, §7 (banned).
15. `docs/ANTON-CU-DESIGN-AND-FLOW.md` §8 (screenshots), §4.2 (attachment delivery and the design
    budgets), §5 (the result contract).
16. `docs/runbooks/local-development.md` — the dev build and the state directory.
17. Standards: `~/.agents/standards/CODINGSTANDARDS-RUST.md` (toolchain, unsafe RS-7, error
    handling, testing RS-1…RS-24, Miri, coverage) and
    `~/.agents/standards/CODINGSTANDARDS-COPYRIGHT.md` (SPDX).
18. Rules: `~/.agents/rules/global-hard-rules.md` (no hallucination, never defer work),
    `~/.agents/rules/coding-guidelines.md` (lean TDD, the single 90% gate), and
    `~/.agents/rules/no-silent-failure.md` (a failure is typed and visible).

**`docs/re/**` is gitignored and absent from a clean checkout.** If any of items 8–10 is missing,
read the committed `artifacts/*.json`, `fixtures/kimicu-0.7.10/`, `docs/source-inventory.md` and
`docs/PARITY.md` §6 instead. A missing `docs/re/` file is never a stop condition and never a
`BLOCKING:`.

**There is no source test suite.** The shipped binary is the oracle and it ships no tests (Gap 2;
`PARITY.md` §Oracle pin "Evidence limit"). Do not look for a source test path, and do not cite one.
Every capture asserts the source side before the fixture is written.

### UI contract (read first)

RE3 produces the frames and preview state the shell renders. Read the subset that binds this epic;
`docs/PROJECTPLAN.md` §2.3 owns the full ten-document matrix, and this block cites it — it does not
fork it.

| Document | Purpose in RE3 |
|---|---|
| `docs/ui/UI-DATA-MAP.md` | service op to shell state: the `preview.get` states (`live` / `waiting` / `unavailable`), the 1 Hz freshness rule, and the rule that a missing frame is never rendered as the previous image (§3.7, §5, §8) |
| `docs/ui/UI-BEHAVIOUR.md` | the preview surface's focus, key and VoiceOver contract: non-activating, no focus steal, `preview-close` / `preview-retry`, the announced `preview-state-*` values (§3.7, §3.10, §6.2) |
| `docs/ui/UI-GEOMETRY.md` | the preview's measured geometry: 320 × 278 primary, 280 × 210 paused, 16 : 10 canvas, content-sized and clamped to the visible frame (§3.2, §6.2, §8) |

The ten `docs/ui/` documents are owned by the epics that authored them; RE11 owns the **references**
only and verifies these references by review; there is no automated docs gate (removed 2026-12-21).
No UI document changes in this epic.

## Mission

**Outcome.** `PARITY.md` §6 reads 13 of 13 rows `match` or `fixed`, every row backed by its named
gate test and its fixture; `get_app_state`/`get_window_state` return JPEG attachments with masking,
the five source keys plus `sha256`, and the shared 8 MiB cap; the preview frame store serves the
latest bounded frame per live session through `preview.get` and clears at session end.

**Deliverables, in strict order.** Each entry is one task: its trace id, its acceptance, and the
files it owns.

1. **RT29 — Capture preflight, modes and geometry** (`RFR-8`; `R-40`, `R-41`, `R-42`, `R-110`,
   `R-112`). Owns `crates/cu-macos/src/capture/{mod,mode,query,geometry}.rs`; core seam in
   `crates/cu-core/src/platform.rs` (`Capture` trait), `crates/cu-core/src/screenshot.rs`
   (`CaptureMode`, `ScreenshotRequest`, `CaptureError`, `CaptureResult`, moved `ScreenshotDetail`),
   `crates/cu-core/src/lib.rs`, `crates/cu-core/src/test_platform.rs`,
   `crates/cu-core/src/platform/tests.rs`; macOS registration/FFI in
   `crates/cu-macos/src/{lib.rs,apps.rs,ffi.rs}`. **Acceptance:**
   `shot::shot01_permission_preflight`, `shot::shot02_capture_modes`,
   `shot::shot03_shareable_content`, `shot::shot04_geometry_and_crop_errors` are red first and green;
   no prompt/retry/timer exists; the two query booleans are exact (exclude-desktop `false`,
   on-screen-only `true`); the case-1 string and the five case-0 messages are byte-exact; no macOS
   type crosses the capture API.
2. **RT30 — Stream configuration and single-shot capture** (`RFR-8`; `R-42`, `R-110`). Owns
   `crates/cu-macos/src/capture/{stream,pool}.rs`. **Acceptance:**
   `shot::shot05_stream_configuration` and `shot::shot13_lease_pool` are red first and green
   (`shot13` fixture-gated from `screenshots/lease-pool.json`, `U-28`); no upscale exists; a sub-1×1
   region fails typed and never reaches SCK; `showsCursor` is off; the leased pool is used only under
   `maintainWindowCapture && window != nil`.
3. **RT31 — Masking, crop and JPEG** (`RFR-8`; `R-42`, `R-43`). Owns
   `crates/cu-macos/src/capture/{mask,encode}.rs` and `crates/cu-core/src/screenshot.rs`
   (`CaptureResult` wiring); consumes the ScreenCaptureKit/ImageIO wrappers in
   `crates/cu-macos/src/ffi.rs`. **Acceptance:** `shot::shot06_auth_dialog_masking` and
   `shot::shot07_jpeg_detail` are red first and green (`shot07` fixture-gated from
   `screenshots/jpeg-encode.json`, `U-26`); masking happens before crop and encode and both bundle
   ids are byte-exact; `CaptureResult` carries the blank flag, pixel dimensions,
   `sampledRectInWindow` and `frameReadinessFailure`; `shot08_pixel_payload` (`U-27`) is
   fixture-gated from `screenshots/pixel-payload.json` and the image path fails typed rather than
   guessing; `detail` ∈ {`standard`, `high`} with the 2048/1536 caps and no upscale; a window that is
   not an auth agent is not blanked (negative mask case).
4. **RT32 — Attachment assembly and response cap** (`RFR-8`; `R-09`, `R-44`, `R-45`). Owns
   `crates/cu-core/src/attachment.rs` (`top_level`, `per_window`, `Attachment`) plus
   `attachment/tests.rs` / `attachment/tests/shot.rs`; re-exports from
   `crates/cu-core/src/uds/response.rs` without changing `prepare`. **Acceptance:**
   `shot::shot09_top_level_attachment`, `shot::shot10_per_window_attachment`,
   `shot::shot11_attachment_sha256`, `shot::shot12_response_cap` are red first and green; `sha256` is
   over the decoded image bytes (`D-19`) and `byte_length` is the decoded length; the top-level dict
   is the five source keys plus `sha256`; per-window ids are `screenshot:<window_id>` (fallback
   index) and dedupe against the top-level id; over 8 MiB goes through the single shared cap
   (`response_too_large`, then close if still oversize; the 300-byte 0.7.10 `response_too_large` text
   is U-02's, not re-implemented here); an empty `attachments` array (never null) is returned when no
   image is present; no image is persisted or logged.
5. **RT33 — Wire screenshots into observation** (`RFR-8`). Owns
   `crates/cu-core/src/tools/{get_app_state,get_window_state}.rs` (attachment wiring only), the
   capture seam in `crates/cu-core/src/tools`/`RunContext`, and
   `crates/cu-service/src/handlers/{mod.rs,get_app_state.rs,get_window_state.rs}` wiring.
   **Acceptance:** an end-to-end `get_app_state` (`mode: "full"`) returns `tree_text` and
   `attachments` in one typed result, red first then green, in the default run as
   `cu_core::tools::get_app_state::rt33_observation_attachments` (this prompt's proof name; RT33 owns
   no parity row and adds none); the extra-window cap is exactly one primary plus three; dedupe
   matches `shot10`; `mode: "ax"` attaches nothing; a masked auth dialog is absent from the returned
   image; `ax19_capture_cap_and_extras`
   and the 10 s cap are unchanged and green.
6. **RT34 — Preview frame store and `preview.get`** (`RFR-8`; `R-09`, `R-46`). Owns
   `crates/cu-service/src/admin.rs`, new `crates/cu-service/src/lib.rs` (`pub mod admin`),
   `crates/cu-service/Cargo.toml` lib/bin targets, and minimal `type:"admin"`/`preview.get` dispatch
   in `crates/cu-service/src/dispatch.rs`. **Acceptance:** the fake-session functional test
   `cu_service::admin::rt34_preview_frame_store` proves latest-frame-only, memory-only and
   clear-on-end, red first then green; the `admin` app-identity gate is applied (re-proven in
   RT53/`uds33_admin_messages`); an absent or ended session returns `unavailable`, never a stale
   frame; no file appears under the state root; the store holds one frame per live session, so a
   second live session does not overwrite the first. The capture path writes the latest bounded frame
   only while a live session exists; `preview.get` never captures. States map: frame → `live`; no
   live session → `waiting`; explicitly requested absent/ended session or undecodable frame →
   `unavailable`.
   **UI contract:** the states RT34 serves are `docs/ui/UI-DATA-MAP.md` §3.7 and §5 — a frame reads
   `live`, no live session reads `waiting`, an absent or undecodable frame reads `unavailable`, and
   the refresh is 1 Hz while visible; the surface's non-activating focus, `preview-close` /
   `preview-retry` and announced values are `docs/ui/UI-BEHAVIOUR.md` §3.7, §3.10 and §6.2; the
   frame's size and clamping are `docs/ui/UI-GEOMETRY.md` §3.2, §6.2 and §8. The acceptance wording
   above is unchanged.

**Epic exit.** Phase 3 Exit (`PROJECTPLAN.md` §3): `shot01`–`shot13` green — including
`shot08_pixel_payload` from `screenshots/pixel-payload.json` — with `U-26`–`U-28` closed by the
RT30–RT32 fixtures or the phase blocked; §6 reads 13/13 `match`/`fixed`, 0 `mismatch`, 0
`unverified`; the attachment dict has the five source keys plus `sha256` over decoded bytes; both
auth bundle ids are blanked; an 8 MiB+ response produces `response_too_large` then a close if still
oversize; `get_app_state` attaches at most three extra windows with the partial warning at the 10 s
cap. **Entry condition.** Phase 2 Exit passes (ax01–ax19 green, including
`ax19_capture_cap_and_extras`; RT26/RT27 merged); the Phase-0 evidence set and the fixture verifier
exist and the three RE3 fixtures (`screenshots/jpeg-encode.json`, `pixel-payload.json`,
`lease-pool.json`) are captured statically from 0.7.10, hashed in the manifest, and committed before
RT29; the RD-20 golden host (macOS 27.3 (build 26C60) arm64; accepted deviations from the macOS 14
recipe are macOS 27.3/26C60 vs macOS 14, network on, and daily-use user; fixed display scaling and
synthetic-app provisioning were not accepted and remain host-preparation/RT06 items; macOS 14
remains the deployment floor; `docs/spikes/15-golden-host.md`,
`docs/spikes/17-observation-plane.md`) holds a Screen Recording grant for the signed build under
test — the RD-20 signed harness `ca.buckaway.anton-cu.harness` (G2 Developer ID, LaunchServices; the
signed `AntonCU.app` release bundle does not exist until RE9) — verified by
`CGPreflightScreenCaptureAccess() == true` and recorded in
`docs/spikes/05-screencapturekit.md` (2026-12-16 transition; dev-host System & App Protection
Override grant is a test-host fact only, RD-22; the product path stays per-app Choose App), with no
`TCC.db` access, no `tccutil` grant path and no `sudo`; the RT09 workspace and toolchain pins are
committed. If the preflight reads `false` on the signed harness, stop before RT29 with the grant
blocking condition in §Blocking.

## Rules of engagement

1. **Plan mode first.** Before any code, produce a written plan and keep it in the PR description. It
   contains, in this order: (1) the six tasks with the exact failing tests you will commit first; (2)
   the three fixtures (`screenshots/jpeg-encode.json`, `pixel-payload.json`, `lease-pool.json`), each
   with its static capture command and the assertion made on the source side; (3) the files each task
   touches; (4) your resolution of every resolved decision below with its evidence; (5) confirmation
   that the six tasks run strictly serially; (6) the gate commands you will run. Do not write
   implementation before the plan exists. A task whose plan names a file outside its ownership is a
   scope error — fix the plan, not the boundary.
2. **Branch and PR.** Work only on `topic/re3-screenshots`, cut from `main`. One branch: each task
   lands a red-first commit — its named test committed and failing for the intended reason before any
   implementation — then its green commit and a behaviour-preserving refactor; the PR body carries
   each task's red commit SHA and the captured failure. One PR per epic, squash-merge, delete the
   branch.
   Never commit to `main`. The only required check is `Gate success`; the branch must be up to date
   with `main` (strict). The PR body carries the task-to-row map, the flipped `PARITY.md` §6 rows with
   their fixtures, the SHA-256 and manifest entry of each fixture, every OPEN resolution, the
   golden-host conformance evidence from the signed harness `ca.buckaway.anton-cu.harness`
   (LaunchServices), and the statement that the `tcc-integration` GitHub job is planned/not present
   (O-13).
3. **Per-task agent tag and serial writes.** Every commit message and PR hunk carries the task id and
   the writer tag `Agent: tdd-rust-writer`. One writer at a time: RT29–RT31 share
   `crates/cu-macos/src/capture/**` and `crates/cu-macos/src/ffi.rs`, RT31–RT33 share
   `crates/cu-core/src/{screenshot,attachment}.rs` and `crates/cu-core/src/tools/**`, and RT34
   touches `crates/cu-service`. The compile units overlap, so this epic is strictly serial — no
   parallel writers, no interleaved commits, no rebasing another task's work into yours.
4. **`OPEN:` handling.** An `OPEN:` is a decision the source tree does not settle. Pick the option the
   source behaviour and repo constraints imply, record the choice and its evidence in the PR body, and
   update any changed contract in the same PR. Never close one by silence.
   - **Settled, not open: the offline fixture verifier is `scripts/fixtures-verify.sh`.** `RT07` commits
     that single path; `PROJECTPLAN.md` §3 Phase 0 Exit and §4 `RT07`, and `PARITY.md` §Oracle pin and
     §Capture and promotion step 3, all write it, and every `scripts/*` file carries the `.sh` suffix.
     Run it; never create a second name.
   - **Resolved — binding surface: (a) + the existing single FFI module.** Extend
     `crates/cu-macos/src/ffi.rs` (the crate's only unsafe module, `#![expect(unsafe_code, ...)]`)
     with ScreenCaptureKit Objective-C runtime wrappers and ImageIO `unsafe extern "C"` declarations
     (`CGImageDestinationCreateWithData`, `CGImageDestinationAddImage`,
     `CGImageDestinationFinalize`, `kCGImageDestinationLossyCompressionQuality`, `UTType.jpeg` via
     `public.jpeg`). `objc2 = "=0.6.5"` and `block2 = "=0.6.2"` are already transitive in
     `Cargo.lock` (Cargo.lock:258,27); promote them to direct exact pins where needed (verify MSRV
     1.85; `config-writer`). No second unsafe module; `cu-core` and `cu-service` stay
     `#![forbid(unsafe_code)]`.
   - **Resolved — SHA-256 provider: reuse the existing crate.** Use `sha2 = "=0.10.9"` (Cargo.toml:29,
     cu-core/Cargo.toml:26) and `cu_core::uds::handshake::sha256_hex` over decoded bytes; no new
     crate and no macOS type in core.
   - **Resolved — preview frame producer: (a).** The capture path writes the latest bounded frame to
     the in-memory store only while a live session exists; `preview.get` never captures. State
     mapping: frame → `live`; no live session → `waiting`; explicitly requested absent/ended session
     or undecodable frame → `unavailable`.
   - **Resolved — preview store location: `crates/cu-service/src/admin.rs` via a new library
     target.** Add `crates/cu-service/src/lib.rs` exposing `pub mod admin` (keeping the `anton-cu`
     binary) so the frozen proof name `cu_service::admin::rt34_preview_frame_store` resolves; add
     minimal `type:"admin"`/`preview.get` dispatch in `crates/cu-service/src/dispatch.rs` with an
     injected app-identity gate predicate (full admin tier/peer policy stays RE5 `RT53`). Record the
     module path in `crates/cu-service/README.md`.
   - **Resolved — capture trait ownership.** RT29 extends `cu-core/src/platform.rs` `Capture` with
     core-only request/result/error types in new `cu-core/src/screenshot.rs` (`CaptureMode`,
     `ScreenshotRequest`, `CaptureError`, `CaptureResult`, moves/re-exports `ScreenshotDetail` from
     `get_app_state.rs`) and updates `test_platform.rs`/`platform/tests.rs` and all implementors; no
     macOS type crosses the API.
   - **Resolved — RT32 / RT11A reconciliation.** Create `cu-core/src/attachment.rs` holding
     `Attachment`, `top_level`, `per_window` as the single source of truth, re-export them from
     `cu-core/src/uds/response.rs`, keep `prepare` + its 300-byte `response_too_large` text in
     `response.rs` (gate 7.6 single non-test mention), keep `uds06`/`uds07` green, and add the frozen
     `shot::shot09`–`shot12` tests (test hosts:
     `crates/cu-macos/tests/{functional,integration}/{main.rs,shot.rs}`,
     `crates/cu-core/tests/integration/{main.rs,shot.rs}`).
5. **`BLOCKING:` handling.** A blocking item stops the epic. Leave the branch green at the last
   completed task, report the exact decision needed, and do not guess, stub or park it.
   - **Resolved 2026-12-16 — golden-host Screen Recording grant.** The signed harness
     `ca.buckaway.anton-cu.harness` (G2 Developer ID `MARK BUCKAWAY (XYXZZT45G4)`, LaunchServices)
     reports `CGPreflightScreenCaptureAccess() == true`; the `false` → `true` transition is in
     `docs/spikes/05-screencapturekit.md`. If the preflight later reads `false` on this signed
     harness, stop before the dependent task at the last green commit and re-verify the harness
     grant.
   - **Resolved 2026-12-16 — U-27 pixel payload source.**
     `fixtures/kimicu-0.7.10/screenshots/pixel-payload.json` proves
     `Data.base64EncodedString(options: [])` at `0x1003f6410` stored into
     `BoundedScreenshot.image_base64` and `isBlank` = lumaStats present with stddev < 1.5. If a later
     capture cannot prove one of these facts, stop at RT31 with the image path refusing typed (no
     RT33 image path, no Phase 3 Exit); fail typed rather than guess.
6. **Do not invent APIs.** Mirror the source names and semantics exactly:
   - attachment keys `id`, `screenshot_id`, `mime_type`, `byte_length`, `data_base64`, plus `sha256`;
   - `id: "screenshot"`; `screenshot_id` fallback the literal `"screenshot"`; per-window
     `id = "screenshot:" + window_id` with the array index as fallback; `window_id` fallback `0`;
     `mime_type: "image/jpeg"`; `data_base64` is the original base64 string, `byte_length` the decoded
     length;
   - the two bundle ids `com.apple.SecurityAgent` and `com.apple.LocalAuthentication.UIAgent`;
   - the error strings `window <id> not found`, `panel proxy window <id> not found`,
     `region <CGRect> intersects no display`, `no app for pid <pid>`, `no display`, and
     `requested window crop is outside the captured display`;
   - `standard` / `high`, `response_too_large`, `unavailable`, `preview.get`, `session_id`;
   - the ScreenCaptureKit selectors as the source spells them
     (`getShareableContentExcludingDesktopWindows:onScreenWindowsOnly:`,
     `captureImageWithFilter:configuration:completionHandler:`,
     `setShowsCursor:`, `setIgnoreShadowsSingleWindow:`, `setIgnoreShadowsDisplay:`, `setSourceRect:`).

   Do not rename a wire-visible key, a tool name, an error code or an id format. Do not add a 19th
   tool, a capability key, a protocol field or a second response cap.
7. **No scope drift.** `RT29`–`RT34` only. Input delivery, SkyLight, AX capture/render/lease,
   recording consent and storage, the UDS dispatcher and peer gate, the admin tier's other ten ops,
   the Swift shell, `RE9` packaging and `RE10` audits belong to other epics. RT33 does not change the
   10 s cap or the extra-window rule; RT34 does not start a recording session.
8. **No id changes.** Never renumber, re-scope, merge or letter-suffix a task in this epic. A
   discovered gap is an `OPEN`/`BLOCKING` plus, if the plan must change, an amendment to
   `PROJECTPLAN.md` and this epic's sheet in the same PR.
9. **Fixtures before green.** A parity row flips to `match`/`fixed` only in the PR that lands its
   fixture (hashed in `fixtures/kimicu-0.7.10/manifest.json`) and its green gate test. A `match`
   written ahead of a green test is a false green and is reverted.
10. **Report honestly.** A count you did not measure is not reported. A skipped or filtered test is a
    failure. A row you did not pin is `unverified` and it is named.

## Development standards

**Toolchain.** Rust stable `1.100.0`, edition 2024, `resolver = "3"`, `editor.workspace = true` in
each member (`CI-AND-RELEASE.md` §2.2). MSRV is `[workspace.package] rust-version` as RT09 set it —
do not raise it in this epic. Branch coverage runs on the pinned dated nightly
(`nightly-2026-12-01` or later) with `llvm-tools-preview`; stable-only coverage reports line coverage
only and is the false green this gate exists to catch.

**Unsafe.** `cu-core` and `cu-service` carry `#![forbid(unsafe_code)]`. `cu-macos` confines `unsafe`
to the single existing FFI module `crates/cu-macos/src/ffi.rs`, declared
`#[expect(unsafe_code, reason = "...")]`, in the edition
2024 form (`unsafe extern "C"`, `#[unsafe(no_mangle)]`), one operation per block with a `// SAFETY:`
comment naming the precondition and the consequence, `unsafe_op_in_unsafe_fn = "deny"`,
`undocumented_unsafe_blocks` and `multiple_unsafe_ops_per_block` denied, a `# Safety` section on
every `unsafe fn`, and Miri run on `cu-macos` (RS-7). A signature that seems to need `unsafe`
elsewhere is restructured first; no `Rc<RefCell<_>>` and no `unsafe` to silence the borrow checker.

**Panics and errors.** No `unwrap`, `expect`, `panic`, `todo!`, `unimplemented!` or unproven
indexing in library code. Use `get`, `checked_*`, `try_*`. A proven invariant uses
`#[expect(clippy::expect_used, reason = "...")]` plus a `# Panics` section. One `thiserror` enum per
module for public errors; no `anyhow::Error` in a public API. Every platform failure maps into the
core taxonomy (`R-112`); the source's `Double → Int` traps (`brk 1` on overflow/NaN,
`docs/re/notes/screenshot-capture.md:258-259`) become typed geometry errors, never a panic and never
a silent clamp.

**Async boundary.** There is no async runtime. A ScreenCaptureKit completion handler resolves a
channel; the engine thread waits on it with a timeout; cancellation is an `AtomicBool` plus the
platform stop call. No platform callback runs engine code on its own thread.

**Dependencies.** Library-first, exact pins (`=`), promoted on first use, `cargo machete` clean,
`cargo deny check` clean. Banned: HTTP-server and telemetry crates (`deny.toml [bans]`, RD-7);
`TcpListener`, `UdpSocket` and `NWListener` anywhere, and `TcpStream`/`NWConnection` outside
`cu-macos::safari_automation` (`clippy.toml` disallowed-types; RD-7, R-115) — no TCP listener and no
loopback listener. The only TCP client is one user-initiated `TcpStream` from
`cu-macos::safari_automation` to the service's own `safaridriver` child, under that module's sole
`#[allow(clippy::disallowed_types)]` citing RD-15; RE3 adds none. Also banned: an async runtime in the
service (`DESIGN.md` §10), third-party updater frameworks (RD-9). Banned by this epic: an image crate
that replaces ImageIO as the encoder, a shell-out to `screencapture(1)` or any silent fallback when
SCK fails (`PROJECTPLAN.md` §5.3), and a second response cap.

**Clocks and crypto.** Monotonic time only, through `cu-core::clock`; no wall clock in capture,
lease or preview expiry. SHA-256 is over the decoded image bytes, not the base64 text
(`DESIGN.md` §6.7). No token, base64 payload or frame content is logged.

**TDD placement and naming.** Unit tests live beside the module; functional tests use the
`test-platform` fake; integration tests use the real macOS platform on the default unfiltered
`macos-15` gate through the seam/fake/fixtures (all 13 `shot::shot*` selectors run there — the
`tcc-integration` GitHub job does not exist and its filter is fixed at RE4, O-13). Real
ScreenCaptureKit/TCC conformance runs on the golden host with the signed harness
`ca.buckaway.anton-cu.harness` and is recorded in `docs/spikes/`. The thirteen parity names are
frozen: `shot::shot01_permission_preflight`
… `shot::shot13_lease_pool` exactly as `PARITY.md` §6 spells them. The two epic proof names are
`cu_core::tools::get_app_state::rt33_observation_attachments` and
`cu_service::admin::rt34_preview_frame_store`; they are not parity selectors and add no row. No test
is `#[ignore]`d, feature-gated off or filtered out of the default run.

**Security.** Screenshots are never persisted and never logged (`R-09`); preview frames are
memory-only and cleared at session end. The capture path never prompts: `CGRequestScreenCaptureAccess`
belongs to the shell's onboarding, not to `cu-macos::capture`
(`docs/runbooks/permissions-and-tcc.md` rule 2, G-3). Re-probe at every operation boundary; never
cache "granted" (G-10). No `TCC.db` edit, no SIP change, no `sudo`, no user content in a fixture.

**Copyright.** Every new `.rs` file carries the workspace's SPDX header
(`CODINGSTANDARDS-COPYRIGHT.md`). No AI attribution in commits or PRs.

## Validation gate

Run from the repository root. The first block is the canonical gate, copied command-for-command from
`CI-AND-RELEASE.md` §4.1; the second is this epic's specific assertions. **All must exit 0.**

```sh
# 1. Format
cargo fmt --check

# 2. Lints (warnings are errors)
cargo clippy --all-targets --locked -- -D warnings

# 3. Docs (warnings are errors; deps are not ours to fix)
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

# 4. Tests, and a non-zero test count
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# 5. Coverage: >=90% line AND >=90% branch, non-zero counts, one documented exclusion
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU          # route snapshot suite (DESIGN.md §8.2)
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
# RD-7 static scan (O-12): the shell is a UDS client. A Network.framework listener or connection means
# the shell has grown its own transport, which the design forbids.
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]   # the scan saw a non-empty source set
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

# 10. Generated UI registry drift
node scripts/gen-ui-registry.mjs --check
```

RE3-specific assertions (run after the canonical block; all must exit 0):

```sh
# 7.1 The thirteen shot rows are present in the unfiltered default run.
test "$(cargo nextest list --locked | grep -cE 'shot::shot[0-9]{2}_')" -eq 13

# 7.2 RT33 and RT34's proof tests are present in the default run.
cargo nextest list --locked | grep -q 'rt33_observation_attachments'
cargo nextest list --locked | grep -q 'rt34_preview_frame_store'

# 7.3 The capture path never prompts (R-41; the shell requests, the service probes).
if grep -RIn --include='*.rs' 'CGRequestScreenCaptureAccess' crates/cu-macos/src/capture; then
  echo "FAIL: capture requests Screen Recording (R-41: preflight only, no prompt)"; exit 1
fi

# 7.4 Screenshots are never persisted and never logged (R-09).
if grep -RInE --include='*.rs' '(image_b64|data_base64|jpeg|imageData)' \
     crates/cu-core/src crates/cu-macos/src crates/cu-service/src | grep -E 'write|File::create|eprintln|println|log::'; then
  echo "FAIL: image bytes reach a file or a log line (R-09: screenshots never persisted)"; exit 1
fi

# 7.5 The three RE3 fixtures verify offline and are all listed in the manifest.
scripts/fixtures-verify.sh
jq -e '[.fixtures[].path] | (index("screenshots/jpeg-encode.json") != null)
       and (index("screenshots/pixel-payload.json") != null)
       and (index("screenshots/lease-pool.json") != null)' \
  fixtures/kimicu-0.7.10/manifest.json

# 7.6 One response cap only; the 300-byte 0.7.10 response_too_large text is U-02's, not this epic's.
# Non-test sources only: tests/ dirs and *_test.rs/test_*.rs are excluded.
test "$(grep -RIl --include='*.rs' --exclude-dir=tests --exclude='*_test.rs' --exclude='test_*.rs' 'response_too_large' crates/ | wc -l | tr -d ' ')" -eq 1
```

Gate 7.6 expects exactly one non-test Rust source file to mention `response_too_large`, the shared
`crates/cu-core/src/uds/response.rs`. A hit in `attachment.rs` or any other production source means a
second cap grew; test-source mentions are out of scope.

All 13 `shot::shot*` selectors — including `shot06`, `shot13` and RT33's masked-auth-dialog case —
run in the default unfiltered `macos-15` gate through the platform seam, `test-platform` fake and
committed fixtures. Real ScreenCaptureKit/TCC conformance runs on the golden host with the signed
harness `ca.buckaway.anton-cu.harness` launched via LaunchServices; record the exact command and
output in `docs/spikes/05-screencapturekit.md` and `17-observation-plane.md` and link it in the PR
body. The `tcc-integration` GitHub job does not exist in `.github/workflows/ci.yml` (filter fixed at
RE4, `CI-AND-RELEASE.md` §2.1, O-13); the PR body records that it is planned/not present and
supplies the golden-host evidence instead. A red golden-host conformance record blocks Phase 3 Exit
even when `Gate success` is green.

## Definition of done

- All six tasks are done: RT29, RT30, RT31, RT32, RT33, RT34, each with its named tests red first and
  green, and each acceptance list satisfied as written.
- Every `PARITY.md` §6 row the epic owns reads `match` or `fixed` — 13 of 13, 0 `mismatch`, 0
  `unverified` — and each row cites its `PARITY.md` fixture where one is recorded, else the named
  source line or test; `shot11` cites `D-19`/RD-12.
- Coverage is at or above the gate with **non-zero line and branch counts**, measured by gate step 5,
  with the only exclusion `src/main.rs`; no module is excluded, no floor is lowered, no suite is
  filtered.
- The canonical gate and the RE3-specific assertions (§Validation gate) are green on the merge
  commit, and the golden-host conformance record from the signed harness
  `ca.buckaway.anton-cu.harness` is green in `docs/spikes/` and the PR body; the `tcc-integration`
  GitHub job is recorded as planned/not present (O-13).
- The crate READMEs list the new modules and the parity rows they serve; each new public item has
  rustdoc that builds under `-D warnings`.
- No `BLOCKING:` line is open; no `todo!()`, `unimplemented!()` or `#[ignore]` remains; no test is
  filtered out of the default run.
- The five source attachment keys, the `screenshot:<window_id>` format, the two bundle ids, the error
  strings and the `standard`/`high` enums are unchanged.
- No image or frame is on disk, in a log line or in a fixture with user content.

## Finish

Hand back, in this order:

1. **Branch, PR and gate:** `topic/re3-screenshots` and the PR link; each task's red-first commit SHA
   with the captured failure that proves it failed before the implementation, then its green commit;
   the `Gate success` run URL for the PR head; the four coverage numbers (line %, line count, branch
   %, branch count); the confirmations that the PR is squash-merged (or ready to be) and the branch
   deleted.
2. **Pinned toolchain:** stable `1.100.0`, edition 2024, the workspace MSRV in force at the merge
   commit, and the nightly date used for branch coverage.
3. **Stable seams:** the `Capture` trait signature, the attachment assembly entry points, the
   session-source seam the preview store takes, and the FFI module path — one line each, so `RE4`,
   `RE5` and `RE6` can build on them without re-reading the diff.
4. **Parity evidence:** the 13 §6 rows with their status and fixture, the three fixture SHA-256s and
   manifest entries, and the golden-host conformance evidence from the signed harness
   `ca.buckaway.anton-cu.harness` (plus the O-13 note that the `tcc-integration` GitHub job is
   planned/not present).
5. **OPEN decisions:** each resolved decision (binding/FFI, SHA-256, preview producer/store/state,
   capture trait ownership, RT32/RT11A reconciliation) with the option chosen and the evidence
   recorded in the PR body.
6. **Or the blocker:** if a `BLOCKING:` line fired, report it verbatim with the exact decision needed,
   the last green commit on the branch, and the gate output that shows the branch is green to that
   point. Do not continue past it.
