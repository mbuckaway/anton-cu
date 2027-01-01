> Paste everything below the rule into the executing agent.

---

# RE9 — Distribution and update (Phase 9)

> **2027-01-01 reconciliation note (supersedes the counts, geometry and behaviour claims in the notes and rows below).** The `topic/permission-guide` working tree also holds the Anton identity, permission-guide closure, own-code UI-capture and CLI/MCP-parity work (uncommitted; **not merged and not released**). Where this prompt says **137 controls** / **319 copy keys** (08=11), read **9 screens, 136 controls** (01=35, 02=9, 03=17, 04=22, 05=16, 06=7, 07=8, **08=10**, 09=12) and **312 copy keys** (English only) in `Localizable.xcstrings` and `CopyKeys.swift`; the `docs/ui/UI-GEOMETRY.md` reference to "route 08's fixed 560 × 714 panel" is superseded by the current geometry (`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Route.swift` and `docs/ui/ui-measurements.json`): 02 560×683, 08 **560×639**, 09 **560×676**, with only routes 01 (84 hidden px), 04 (25) and 05 (243) overflowing. Screen 08's menu-bar icon chooser (`choose-menu-bar-icon` plus five copy keys) is removed while the `menu_bar_icon` wire field stays server-side (the `settings.get`/`settings.set` contract keeps the field) and is ignored by the shell. UI capture is own-code and in-process (`apps/AntonCU/Sources/AntonCU/WindowCapture.swift`: `CALayer` primary, `cacheDisplay` fallback; no `/usr/sbin/screencapture`), driven by `scripts/capture-app.sh` and `scripts/visual-conformance.sh` → `build/ui-captures/report.md` (latest live run 14 PASS / 6 REVIEW, overall PASS). The CLI mirrors the MCP tool names as kebab-case subcommands (24 release / 25 with `--features cu-service/debug-tap`), adds `session`, global `--deadline-ms`, `--attachment-dir` and `--json`, and MCP results carry additive `attachments`; `scripts/uds-probe.sh` defaults to `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`; no `KIMI_CU_*` environment variables remain (only `ANTON_CU_*`), the update staging prefix is `anton-cu-upgrade-`, and the `debug_tap` log prefix is `/tmp/anton-cu-pidtap-` (the `KIMI_CU_*` rejection notes below stay correct). Permission guide: one floating guide panel (the onboarding card is the separate first-run surface) docked beside System Settings, probe-first, macOS 27.4 panes **System & App Protection Override** / **Screen & System Audio Recording**; Full Disk Access stays removed; the four UI review findings the 2026-12-31 round left open are closed. Fixture `fixtures/kimicu-0.7.10/ui/panel-navigation.json` carries the geometry above (manifest sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`; `scripts/fixtures-verify.sh` OK, 58 fixtures). Verification on the working tree: Swift 60 app / 397 ShellKit tests pass (Swift coverage last verified at 94.56% line before the final capture edits; Rust tests/coverage last verified before the final naming edits — final gate runs pending); mockup Vitest passes; `gen-ui-registry --check` 9 screens / 136 controls + copy keys OK; `measure-mockups --check` 22 measurements match. Still open: `RT162` (owner-run Safari Settings checkbox verification) and `RT174`–`RT176` (1.0.0, owner tag go-ahead). Full record: `docs/REVIEW-FINDINGS.md` 2027-01-01.

> **Status (2026-12-23): DONE — merged to `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted).** All 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`) landed. Verification at merge: 4,622 Rust tests passed, 0 skipped; coverage 92.20% lines (29751/32268) / 90.75% branches (4209/4638), only `src/main.rs` excluded; 49 fixtures; Swift 23 app / 227 ShellKit tests; CI run 51187486466 green on `c21283c` including `Gate success`. RT124 rehearsal evidence is recorded: `workflow_dispatch` `publish:false` run 51185494085 (green — guard/build-sign green, publish/round-trip skipped, `Release success` green); the tag-driven CI path has not been exercised (no tag cut). Parity gate summary: 177 rows — 144 match · 33 fixed · 0 mismatch · 0 unverified (superseded by the RE10 merge to `main` via PR #33, squash `e6e56aa`, 2026-12-24; at RE9 merge the summary read 177 rows — 138 match · 28 fixed · 0 mismatch · 11 unverified, the 11 residual rows then belonging to Tools/Result/Input and owned by RE10); `U-48` (RT131) and `U-54` (`up10_update_ui_states`) are closed, and the update matrix has 0 unverified rows. The release ships four assets: `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`. **PKG is a required release asset per owner direction 2026-12-17**, signed with the Developer ID Installer identity (`DEVELOPER_ID_INSTALLER_IDENTITY`, public; the combined `.p12` secret already carries both Developer ID Application and Developer ID Installer certificate+key), notarized and stapled, installing `AntonCU.app` to `/Applications`; no distribution `.zip` is shipped. The Homebrew cask install channel (`Casks/anton-cu.rb`) and README `## Install` section are live (`R-108A`, owner direction 2026-12-22); distribution is GitHub-only. RT128 (Rec/MCP audit fold, including `fixtures/kimicu-0.7.10/recording/golden-row.jsonl`) is green, so `Rec/**`/`MCP/recording` stay `match`. `OPEN-7` `tcc-integration` lane is planned/not present and release-blocking, not a merge gate. There is no docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` run on `macos-15`; `core-linux` is optional/informational).

**Supersession note (2026-12-28):** `OPEN-7` is CLOSED and `O-13` is RESOLVED: the `tcc-integration`
job landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`); the runner `markmacmini-2`
is registered and online since 2026-12-27 (`anton-tcc-arm64`); the first green lane run on `main` is
CI run `52227710399` (push, head `edfed53`, 2026-12-28, TCC integration success), with pre-merge
`workflow_dispatch` validation run `52222684623` (head `c9bb2b9`) green including the lane. The
planned/not-present `tcc-integration` wording in the status line and body below is the historical
RE9 record.

You are the executing engineer for **RE9**, the epic that makes Anton-CU installable and updatable:
one signed, notarized, stapled release published to GitHub Releases, exactly four verified assets
(the `.dmg`, the required `.pkg`, `SHA256SUMS` with two lines, `SHA256SUMS.minisig`; no distribution
`.zip`), and a user-initiated updater that stages, applies, restarts, verifies and rolls back. You
own the release scripts, the release workflow, the update engine, the update fence and its six UI
states, and the runbooks that describe them.

**Why it matters.** Everything built in RE1–RE8 is worthless if it cannot be installed safely. This
epic is the supply chain: `RD-9` (Developer ID Application and Developer ID Installer; notarized
`.app` in `.dmg` and a signed, notarized, stapled `.pkg` installing `AntonCU.app` to `/Applications`;
`SHA256SUMS` over DMG + PKG plus minisign; arm64; user-initiated update) and `RD-7` (the only egress
is that one user-initiated download). A release is green only when `Round-trip verify` is green on
the published assets; a green `Publish release` proves only that four names were uploaded.

**This prompt is paired 1:1 with `docs/epic-task-sheets/RE9-distribution-update.md`.** Same epic,
same `RT87`–`RT96` + `RT122`–`RT133`, same `RFR-12`, same gate. If the two disagree, stop and report
the difference — do not pick one silently.

**Change-control addendum (2026-12-22; append-only — no renumbering).** Twelve tasks (`RT122`–`RT133`)
were appended to RE9 to fold the RE6/RE7/RE8 audit findings and the 2026-12-22 owner direction:
`settings.*` ownership (RT126), the recording-lease seam and additive
`ANTON_CU_RECORDING_MAINTENANCE_FD` (RT128/RT129), route-08 three-press alignment with the additive
`update.prepare` `staged:true` field and first-run registration (RT130), the update state-schema
fixture and `U-48` closure (RT131), the Homebrew cask install channel and README `## Install`
section under `R-108A` (RT132/RT133; owner direction 2026-12-22), the artifacts
`scripts/release-negative.sh`, `Casks/anton-cu.rb`,
`fixtures/kimicu-0.7.10/update/state-schemas.json`,
`fixtures/kimicu-0.7.10/recording/golden-row.jsonl`, the restored ShellKit `swift test` gate step,
and the `deny.toml`/`clippy.toml` header comments (RD-7/RD-9 exemptions), plus the GitHub-only
release path (GitHub Actions, `gh`, GitHub Releases, Homebrew cask; no alternate forge or `tea`
path). `up10_update_ui_states` is present and green in `cu-service::functional` and closed `U-54`;
do not claim Rec/MCP parity green until RT128's named tests are verified green. RT124 rehearsal
evidence is recorded (run 51185494085 green); RE9 merged to `main` via PR #31 (squash `68391f9`;
branch `topic/re9-distribution-update` deleted).

**Shared mandates, restated here so you need no other briefing.**

- **Method:** strict TDD, tests first. The named failing test is committed before the production code
  (Red), then the full implementation (Green), then a behaviour-preserving refactor, then the gate.
- **Writer:** `tdd-rust-writer` (`.rs`), `tdd-swift-writer` (`.swift`), `shell-code-writer` (`.sh`
  and workflow command bodies), `config-writer` (`.yml`, `.toml`, packaging config), `docs-writer`
  (`docs/`). The plan assigns `config-writer` to `RT87`–`RT91`: keep that assignment. PR fixes go to
  the matching `pr-fix-<lang>-writer`.
- **Coverage:** 90% line **and** 90% branch for Rust, measured on the pinned dated nightly with
  `--fail-under-lines 90` and the canonical jq assert
  `(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and
  (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)`. Swift: route
  snapshot suite (both `swift test --package-path apps/AntonCU` and
  `swift test --package-path apps/AntonCU/Packages/ShellKit`), `swiftlint --strict`; the
  ~3,000-line budget is a design goal tracked in review, not a gate. The only permitted exclusion is
  `src/main.rs`. Never lowered, never skipped, never vacuous, never satisfied by a filtered suite.
- **Oracle:** the pinned source — KimiCU 0.7.10, binary SHA-256
  `30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, repo commit
  `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`. Port behaviour, not vibes. Never cite `main`, `HEAD`,
  a branch, a date, or "latest".
- **Fixtures:** captured from the pin, committed under `fixtures/kimicu-0.7.10/`, hashed in
  `manifest.json`, compared with snapshots or exact asserts. A self-asserting round-trip test is not
  evidence.
- **Toolchain:** Rust edition 2024; stable `1.100.0` pinned in `rust-toolchain.toml`; MSRV is
  `[workspace.package] rust-version`; branch coverage runs on the pinned dated nightly
  `nightly-2026-12-01` with `llvm-tools-preview`. Swift builds on `macos-15` with the pinned Xcode
  via `DEVELOPER_DIR`. Never a floating channel.
- **Panics:** `#![forbid(unsafe_code)]`; no `unwrap`/`expect`/`panic!` in library code.
- **Dependencies:** library first, exact pins, promote on first use, `Cargo.lock` committed,
  `--locked` everywhere. No third-party updater framework, no telemetry, no HTTP-server crate, no
  crate that binds a listener.
- **Branch / PR / merge:** `topic/re9-distribution-update`; one PR for the epic; squash-merge; delete
  the branch; never commit to `main`. The only required context is `Gate success`.
- **Deferral:** not allowed. An unresolved item is `OPEN: <question> — <options> — <evidence>` or
  `BLOCKING: <decision/dependency> — <exact decision needed>`, never a deferred item.
- **Change control:** a scope change updates `docs/PROJECTPLAN.md` and the design decision list in
  the same PR. No ID is renumbered; an addition appends the next free `RT` id (`RT122`–`RT133` are
  appended in this PR; the next free id is `RT134`), with no letter suffix. Distribution is
  GitHub-only (GitHub Actions, `gh`, GitHub Releases, Homebrew cask); there is no alternate forge or
  `tea` path and no docs gate (`ci.yml` has no docs job).

## Read first (in order)

Read these before planning. Sections are exact; a citation that does not resolve is a finding you
report, not a gap you fill.

1. `README.md` and `STATUS.md` (repo state and vocabulary).
2. `docs/PROJECTPLAN.md` — §2.1 (register), §2.2 (deliverables/depends-on), §3 Phase 9, §4 RE9
   (`RT87`–`RT96`, `RT122`–`RT133`), §5.1–§5.6, §5.9 (rehearsal and rollback), §6 (`PR-5`,
   `PR-11`, `PR-13`), §7.1 (`M9`), §7.2, §7.3, §7.4.
3. `docs/REQUIREMENTS.md` — `R-06`, `R-100`, `R-102`, `R-103`, `R-104`, `R-105`, `R-106`, `R-107`,
   `R-108`, `R-108A`.
4. `docs/ARCHITECTURE.md` — §1.1 (`RD-7`, `RD-9`, `RD-11`, `RD-12` and `RD-20` for context), §4.2
   (admin ops incl. `update.check`, `update.prepare`, `settings.get`, `settings.set`), §7.2, §7.3,
   §7.5 (operator gate), §7.6, §7.8, §8.1–§8.5, §9.3.
5. `docs/DESIGN.md` — §2.1–§2.3 (seam flip; updater rewritten), §3.1–§3.2 (`cu-service/src/
   update.rs`, `main.rs` verbs `service | mcp | update`), §6.4 (admin ops), §6.6 (versioning),
   §7.1 (update error class), §8.1–§8.3 (golden-host facts and fixture limits), §9.3 (rollback),
   §10 (rejected alternatives), §11 (`Q13`; `Q15` is an implementation-time `OPEN` owned by `cu-macos`
   and resolved in RE7 `RT71`).
6. `docs/PARITY.md` — §Oracle pin, §RFR register (`RFR-12`), §10 rows `up01`–`up10` and their
   `target_impl` paths, §Gate summary, §Divergences (`D-11`, `D-12`, `D-15`), §Exclusions (unsigned
   setup path, vendor manifest/background upgrade), §Unverified register (`U-48` closed by RT131;
   `U-54` closed by `up10_update_ui_states`), F-7 (no source test suite), and the Rec/MCP rows stay
   RE8-owned (RT128's named tests verified green).
7. `docs/CI-AND-RELEASE.md` — §1 invariants, §2.1 runners (`macos-15` for the gate jobs, the
   optional non-blocking `core-linux` on `ubuntu-24.04-arm`, the adopted
   golden host and the planned self-hosted `tcc-integration` lane on `anton-tcc-arm64`), §2.2 pins
   (`minisign` 2.0.1, XcodeGen 2.49.1; `O-5`/`O-14` closed), §2.3 credentials (six secrets, two
   identity variables; the combined `.p12` carries both Developer ID certificates),
   §3.2 release workflow jobs, §3.3 rehearsal path, §4.1 ordered gate, §4.3 trustworthiness,
   §4.4 PR requirements, §4.5 branch protection, §5.1–§5.10 (guard, build, sign, notarize, DMG,
   required PKG, checksums/signature over both, publish, cask update §5.7.1, round-trip DMG + PKG
   legs, "signed" checks, script interface), §6, §7, §8 release checklist, §10 rollback, §11 open
   items. There is no docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`;
   `core-linux` optional).
8. `docs/runbooks/release-signing.md` — all of it: §1 one-time credentials, §2 CI path (keychain,
   notarization key, minisign key, cleanup), §3 manual fallback, §4 publish commands, §5 round-trip
   proof, §6 verify before installing, §7 key rotation, §8 banned commands, §9 gotchas, §10
   checklists.
9. `docs/runbooks/local-development.md`, `docs/runbooks/permissions-and-tcc.md`,
   `docs/runbooks/protocol-compatibility.md`.
10. `docs/ANTON-CU-DESIGN-AND-FLOW.md` — §11 (user-initiated update), §13 (security/privacy).
    `docs/UI-CONTRACT.md` §5.5 and §3 row 08 (route 08 test ids and the six states);
    `mockups/src/screens/control-spec.json` screen 08; `mockups/src/screens/08-settings-updates.tsx`.
11. **Source-oracle files** (the pinned binary is not redistributed; these are the committed
    evidence): `docs/KIMICU-HOW-IT-WORKS.md:17-22` (launch agent identity),
    `docs/KIMICU-HOW-IT-WORKS.md:461-467` (no Sparkle; state files; staging under
    `$TMPDIR/kimi-cu-upgrade-<UUID>`; `ditto`/`rm`; `launchctl bootstrap` fallback; recovery
    journal + backup; env keys), `docs/KIMICU-HOW-IT-WORKS.md:486-487` (TCC re-identity),
    `docs/REA-FINDINGS.md:17-19` (Developer ID, hardened runtime, no entitlements),
    `docs/REA-FINDINGS.md:29` (module table incl. `RecordingActivityLease`),
    `docs/ANTON-CU-DESIGN-AND-FLOW.md:543-561` (the update sequence).
12. **Source-oracle tests:** none exist. `PARITY.md` F-7 / Gap 2 records that the source ships no
    test suite, spec, fixture or `REQUIREMENTS.md`. Do not hunt for a test path and do not invent
    one; the oracle is the pinned binary plus the committed artifacts, and every fixture must carry
    a source-side observation.
13. **Fixtures:** `fixtures/kimicu-0.7.10/update/state-schemas.json` (RT131 schema recovery,
    SHA-256 `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`) and
    `fixtures/kimicu-0.7.10/manifest.json` (produced by `RT04`/`RT131`). The fixture is present,
    hashed, and `U-48` is closed; every fixture is verified by `scripts/fixtures-verify.sh` (49
    fixtures). Never fabricate a schema.
14. **Standards and rules:** `${HOME}/.agents/standards/CODINGSTANDARDS-RUST.md`,
    `CODINGSTANDARDS-SWIFT.md`, `CODINGSTANDARDS-SHELL.md`, `CODINGSTANDARDS-SIMPLELANG.md`,
    `CODINGSTANDARDS-COPYRIGHT.md`; `${HOME}/.agents/rules/coding-guidelines.md`;
    `docs/spikes/07-signing-notarization.md` (mechanism PASS, credentials BLOCKING),
    `docs/spikes/15-golden-host.md`, `docs/spikes/17-observation-plane.md` (`RD-20` host and grant
    facts) and `docs/spikes/00-README.md`.

### UI contract (read first)

`docs/PROJECTPLAN.md` §2.3 assigns RE9 these four UI documents; they are the frozen contract for the
update surface, and `RE11` keeps the reference current by review; there is no automated docs gate
(removed 2026-12-21).

- `docs/ui/UI-DATA-MAP.md` — `update.check` / `update.prepare` bindings, the shell's update presentation
  state, and typed `error_code` → copy (§3.8, §4, §6).
- `docs/ui/UI-BEHAVIOUR.md` — route 08 focus order, the one multi-state `settings-check-updates` action,
  and the `update-state` VoiceOver label and values (§3.8, §4.1, §6.2–§6.3).
- `docs/ui/UI-GEOMETRY.md` — route 08's fixed 560 × 714 panel (634 body, exact fit, no scrollbar); superseded 2027-01-01: route 08 is 560 × 639 (`Route.swift`; `docs/ui/ui-measurements.json`), still an exact fit with no scrollbar
  (§3.1, §7).
- `docs/ui/UI-COPY-DECK.md` — the six `state.update.*` strings, the blocked-recording and
  blocked-operation sentences, and the three `settings.check-updates` labels (§4.2).

## Mission

Deliver the 22 tasks in order — `RT87`–`RT96` plus the appended `RT122`–`RT133` change-control
addendum — on `topic/re9-distribution-update`, with the proof each names. Every entry cites
`RFR-12`; no task changes another epic's scope (the addendum folds RE6/RE7/RE8 audit findings and
the 2026-12-22 owner direction into RE9 without renumbering).

1. **`RT87` — Release assembly [INFRA].** `scripts/release-macos.sh` with `--assemble-only --version
   <v>` builds arm64 Rust + Swift binaries and assembles `dist/AntonCU.app` with the exact `Info.plist`
   keys, both `Contents/MacOS` binaries and the bundled launch-agent plist, then asserts arm64-only,
   plist keys, agent plist, and the absence of `ANTON_CU_ALLOW_UNSIGNED_PEERS` /
   `dev-allow-unsigned`. Acceptance: the `build-sign` job's `--version 0.0.0` run succeeds; a
   non-arm64 binary, a missing plist key or a missing agent plist fails; the app runs `--version` from
   a temp prefix.
2. **`RT88` — Sign inside-out [INFRA].** Sign every nested Mach-O, then the bundle, with
   `--options runtime --timestamp` and the Developer ID identity; empty entitlements; add
   `packaging/check-signing.sh`. Acceptance: `codesign --verify --deep --strict` exits 0;
   `codesign -dvvv` shows `flags=0x10000(runtime)` and the Developer ID authority; no entitlements;
   an unsigned nested binary fails.
3. **`RT89` — Notarized packaging [INFRA].** Notarize + staple the app, build/sign/notarize/staple
   the DMG from the stapled app, and build/sign/notarize/staple the **required PKG** (owner
   direction 2026-12-17) from the same stapled app with `productbuild --component dist/AntonCU.app
   /Applications --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp`; it installs `AntonCU.app`
   to `/Applications` and carries no scripts or privileged helper (no distribution `.zip`; the
   notarization zip is scratch only). Acceptance: `stapler validate` passes for app, DMG and PKG;
   `spctl --assess` accepts the app (`--type execute`), DMG (`--type open`) and PKG (`--type
   install`); `pkgutil --check-signature` shows `Developer ID Installer:`; the DMG contains the
   stapled app and the PKG payload expands to it installing `AntonCU.app` to `/Applications`;
   `hdiutil verify` passes.
4. **`RT90` — Checksum publish [INFRA].** `SHA256SUMS` over the `.dmg` and `.pkg` (two lines),
   minisign signature, upload exactly four assets, assert the set, secret only as a `0600` temp
   file. Acceptance: the sums name the `.dmg` and `.pkg` and nothing else; `SHA256SUMS.minisig`
   verifies with `packaging/minisign.pub`; a missing/extra asset fails; the key is `0600`-temp only.
5. **`RT91` — Release guard [INFRA].** `.github/workflows/release.yml`: tag/version (root manifest),
   peeled annotated tag, tag-new-or-unchanged; for `publish:true` the tag exists on `origin`, its
   commit is an ancestor of `origin/main`, and a re-run (`run_attempt > 1`) verifies the tag still
   points to the existing release's commit; green `Gate success` (bounded wait); `CFBundleVersion`
   = commit count; a `publish:false` `workflow_dispatch` rehearsal runs on the dispatched
   branch/ref without the tag/ancestry/release-immutability checks and never publishes. Acceptance:
   a `publish:true` tag on a red or non-ancestor commit fails before build; a `publish:false`
   rehearsal on a green branch passes guard and skips `publish`/`round-trip`; a leaf-crate read
   cannot satisfy it; dispatch cannot mint a tag; `CFBundleVersion` is the commit count; only this
   workflow can mint. **Superseded (RE10 RT140, 2026-12-23):** a `publish:false` rehearsal skips only
   the `origin/main` ancestry check (tag-existence consistency, release immutability and `Gate
   success` still apply), and a dispatch with `publish:true` requires an existing tag on `origin`
   that peels to the dispatched commit and has no existing release.
6. **`RT92` — Round-trip proof [TEST].** The `round-trip` job: download only published assets,
   minisign **then** digests, the DMG leg (signature, Gatekeeper, stapled ticket,
   `CFBundleShortVersionString`, `--version`), the PKG leg (`pkgutil --check-signature`,
   `spctl --assess --type install`, `stapler validate`, expand payload and verify bundled app
   signature/version/`anton-cu --version`), both negatives. Acceptance: signature before digests;
   both the DMG and PKG legs verified; a byte-appended DMG or PKG fails shasum; a modified
   `SHA256SUMS` fails minisign with explicit `-x SHA256SUMS.minisig`.
7. **`RT93` — Update intake, env overrides, dependency surface [PORT].** `cu-core::update` check /
   verify / apply / state / env, composed by `cu-service`; admin `update.check` / `update.prepare`;
   keys `ANTON_CU_UPDATE_MANIFEST`, `ANTON_CU_UPDATE_STATE_DIR`, `ANTON_CU_NO_UPDATE_CHECK`; no
   `KIMI_CU_*`; verify before use; staging + backup + journal; no updater framework; no poll.
   Acceptance: `up01`, `up02`, `up03` red first and green; a signature mismatch aborts typed; no
   request carries user/machine data; `up04` fixture-gated (`U-48`); `up05` and `up06` red first and
   green.
   *UI contract:* the `update.check` / `update.prepare` bindings and the resulting `state.update.*`
   copy are fixed by `docs/ui/UI-DATA-MAP.md` §3.8, §6 and `docs/ui/UI-COPY-DECK.md` §4.2.
8. **`RT94` — Update apply [PORT].** The short-lived `anton-cu update` helper: stop the agent, swap
   the bundle, restart (with `launchctl bootstrap` fallback), verify health, retain the previous
   bundle until one healthy session, roll back on failure. Acceptance: a forced failure restores
   the backup, re-registers the agent and reports typed; no unattended retry; a downgrade that
   cannot read the schema refuses; cleanup only after the healthy session.
9. **`RT95` — Update fence and six UI states [PORT].** `cu-core::update::fence` activity lease
   (recording/maintenance block apply and exec); the six frozen states at control id
   `settings-updates.update-state` (test id `update-state`); a live recording or in-flight operation
   blocks apply and the UI says so. Acceptance: `up07` and `up10` red first and green; a live
   recording blocks; a completed operation does not; no poll while idle.
   *UI contract:* the six state strings and blocked sentences are fixed by
   `docs/ui/UI-COPY-DECK.md` §4.2, the focus order and `update-state` VoiceOver label by
   `docs/ui/UI-BEHAVIOUR.md` §3.8, §4.1, §6.2, the op bindings by `docs/ui/UI-DATA-MAP.md` §3.8, and
   route 08 at 560 × 714 by `docs/ui/UI-GEOMETRY.md` §7 (superseded 2027-01-01: route 08 is 560 × 639 in `Route.swift` and `docs/ui/ui-measurements.json`).
10. **`RT96` — Release runbooks [DOC].** Refresh the four runbooks and the release checklist; each
    states Status, Decides, Applies-to, Companions and the machine-backed pins; the manual fallback
    runs the same script with owner approval; the checklist matches the workflow one-for-one.
    Acceptance: those five sections and pins present; fallback same-script + approval; checklist
    step-for-step.

**Change-control addendum — appended tasks `RT122`–`RT133` (2026-12-22; no renumbering).** These 12
tasks are appended to RE9; they fold the RE6/RE7/RE8 audit findings, the 2026-12-22 owner direction
(Homebrew cask install channel + README `## Install` + `R-108A`) and the GitHub-only release path.
They landed on `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update`
deleted); RT124 evidence is recorded (run 51185494085 green).

11. **`RT122` — Release workflow hardening [INFRA].** Pin XcodeGen 2.49.1 and minisign 2.0.1
    (checksum-verified, PATH verified with version asserts), `--assemble-only --version 0.0.0` smoke before keychain
    import, `CFBundleVersion == bundle_version`, Developer ID Installer PKG asserts, PKG payload and
    `io.github.mbuckaway.anton-cu` PackageInfo identifier checks, DMG+PKG byte-append negatives,
    non-vacuous minisign negative with explicit `-x SHA256SUMS.minisig`, unsigned-nested negative and
    `scripts/release-negative.sh`. Acceptance: `build-sign` asserts and harness pass; only
    `release.yml` mints/publishes; `Release success` remains terminal, non-required.
12. **`RT123` — Release script hardening and negative harness [INFRA].** `scripts/release-macos.sh`
    uses the XcodeGen 2.49.1 archive path (`xcodegen generate` + unsigned `xcodebuild archive` +
    `ditto`), adds `--verify-app`, keeps `--assemble-only --version 0.0.0` as a smoke (binary
    `--version` compares to the workspace version, not the 0.0.0 plist), resolves `--bundle-version`
    / `BUNDLE_VERSION` / git count, asserts `BundleProgram = Contents/MacOS/anton-cu` and
    `ProgramArguments = [anton-cu, service]`, builds the PKG with `productbuild --identifier
    io.github.mbuckaway.anton-cu --version "$VERSION"` and asserts the PackageInfo identifier; add
    `scripts/release-negative.sh` cases (a)–(e). Acceptance: `--verify-app` rejects each mutation;
    harness exits 0 (case (d) explicit skip only without signed bundle/identity).
13. **`RT124` — Release rehearsal evidence [TEST].** After pushing `topic/re9-distribution-update`
    (with `Gate success` green on the branch head), dispatch `workflow_dispatch` (`version` = the
    workspace version, `publish:false`) on that branch/ref — the guard accepts a `publish:false`
    rehearsal on the dispatched ref and never publishes — or run a tagged run post-merge; record
    the run id (recorded 2026-12-22: run 51185494085, green), five job results and verification
    lines; a local run never substitutes. Acceptance: green `Release success` with intentional
    skips; run id recorded. **Status 2026-12-22:** recorded — run 51185494085 green (guard/build-sign green; publish/round-trip skipped; `Release success` green).
14. **`RT125` — Verification and parity audit [TEST].** Verify named tests' actual status
    (`up01`–`up10`; `up08`/`up09` RE7-owned), `up10_update_ui_states` is present and green and
    closed `U-54` in `PARITY.md`, do not re-own Rec/MCP rows; RT128's named tests are verified
    green; record target contracts as proposed D-entry notes (RE10 RT98/RT137/RT144 minted them as
    D-26–D-30); confirm 49 fixtures and `U-48`
    closed via RT131. Acceptance: truthful verification record; no absent-green claim.
15. **`RT126` — `settings.get`/`settings.set` ownership [PORT].** Effective settings reply without
    writing an absent file; partial merge of `launch_at_login`/`menu_bar_icon` preserving
    `recording_limit_s`/`version`, 0600 atomic write, typed `invalid_request`; no-state-root stays
    `not_implemented`; shell `settings.set` is the only write path. Acceptance: unit/integration tests
    green; invalid input refused typed.
16. **`RT127` — Launch-agent bundle path and second-instance refusal [PORT].** `BundleProgram =
    Contents/MacOS/anton-cu` with `ProgramArguments = [anton-cu, service]`; second service instance
    refused non-zero with "already running" while the first stays up. Acceptance: launchd/plist and
    second-instance tests green.
17. **`RT128` — Rec/MCP audit-finding fold [TEST].** Add
    `fixtures/kimicu-0.7.10/recording/golden-row.jsonl` (SHA-256
    `65f1566d9ecb223ea6969ea843e982f764f73ea9d98e6c561ed2c80222cc554a`), mouse x/y + drag origin,
    recorder bundle id, camelCase session metadata, keyboard coalescing/composite capture/limit timer,
    MCP recording front-end split and stale-identifier scan. **Do not claim Rec/MCP parity green
    until RT128's named tests are verified green.** Acceptance: named Rec/MCP tests verified green
    before any parity claim; fixture hashed and byte-compared by `rec04`.
18. **`RT129` — Activity fence and recording lease seam [PORT].** `cu-core::update::fence` leases
    (`recording.lease`/`maintenance.lease`, 0700/0600, `{pid, startedAt, uid}`, stale reclaim),
    `cu-macos::lease` fd/path identity via the FFI module, recording coordinator acquire/release,
    helper apply fencing with additive `ANTON_CU_RECORDING_MAINTENANCE_FD` validation; refusal
    `update_blocked_recording` / `update_blocked_operation`. Acceptance:
    `up07_update_fenced_by_activity` green; typed refusals; invalid descriptor fails typed.
19. **`RT130` — Route-08 three-press alignment and first-run registration [PORT].** Single
    `settings-check-updates` control: check → prepare (cached payload, additive `staged:true` enables
    Apply) → spawn `anton-cu update` helper; six frozen `update-state` states and blocked copy with
    a11y label/announcements; SMAppService first-run registration; no background poll. Acceptance:
    ShellKit flow/failure/helper-runner/registrar and route snapshot tests green.
20. **`RT131` — Update state-schema fixture and `U-48` closure [TEST].** Recover
    `fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
    `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`), hash it in `manifest.json`,
    update spike 13, implement `cu-core::update::state`, pin `up04_update_state_schemas`.
    Acceptance: 49 fixtures verify; `up04` green; `U-48` closed.
21. **`RT132` — Homebrew cask install channel [INFRA].** Add `Casks/anton-cu.rb` (tap
    `mbuckaway/anton-cu`, GitHub Releases `.pkg` URL, arm64/Sonoma, `pkgutil` uninstall
    `io.github.mbuckaway.anton-cu`) and the publish cask-update step (verified `SHA256SUMS` →
    rewrite `version`/`sha256`, `brew style`, offline `brew audit --cask` from a temporary trusted
    tap, `chore/cask-<version>` PR). Acceptance: cask matches `R-108A`; publish validates and opens
    the PR; release remains exactly four assets.
22. **`RT133` — README install channel [DOC].** Add `README.md` `## Install` section: Homebrew cask
    tap/trust/install/upgrade/uninstall (fully qualified shorthand auto-taps and trusts only that
    cask) plus direct DMG/PKG verification with the public-key fetch, explicit
    `-x SHA256SUMS.minisig`, and four-asset naming; no alternate forge or `tea` instructions.
    Acceptance: README matches cask, `CI-AND-RELEASE.md` §5.7.1 and `R-108A`.

**Epic exit** (`docs/PROJECTPLAN.md` §3 Phase 9 Exit, restated): guard proves the commit is
releasable; round-trip verifies minisign before digests, exercises both the DMG leg and the PKG leg
(`pkgutil --check-signature` showing Developer ID Installer, `spctl --assess --type install`,
`stapler validate`, expanded payload app signature/version/`anton-cu --version`), and both negatives
fail closed; exactly four assets are published (the `.dmg`, the required `.pkg` — PKG is now a
required release asset per owner direction 2026-12-17 — `SHA256SUMS` with two lines, and
`SHA256SUMS.minisig`) and a missing one fails; the updater runs check → verify → stage →
journal → apply → restart → healthy on the adopted golden host (`RD-20`: macOS 27.3 build 26C60
arm64; accepted deviations macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display
scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items;
macOS 14 deployment floor) and a forced failure restores the
bundle; a live recording or in-flight operation blocks apply and the UI says so with no background
poll; `U-48` is closed by RT131 with the pinned
`fixtures/kimicu-0.7.10/update/state-schemas.json` (SHA-256
`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `up01`–`up07` read
`match`/`fixed`, `up08`/`up09` stay with RE7, and `up10_update_ui_states` is present and green and closed `U-54`
(`up10` is `match`); RT128's named tests are verified green; the Homebrew cask install channel and README `## Install`
cover `R-108A`; RT124's rehearsal evidence is recorded (run 51185494085 green); RE9 merged to
`main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted).

**Entry condition.** Phase 7 and Phase 8 Exit pass; the `RT04` fixture is committed and hashed with
`scripts/fixtures-verify.sh` green (RT131 recovered the update schemas into
`fixtures/kimicu-0.7.10/update/state-schemas.json`, SHA-256
`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`; `U-48` is closed); the
workspace and `Gate success` exist; the six signing secrets and both identity variables
(`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are provisioned — the
combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both Developer ID Application and
Developer ID Installer certificate+key (`SIGN-1` resolved 2026-12-17). RT124's `workflow_dispatch`
rehearsal evidence is recorded (run 51185494085 green); RE9 merged to `main` via PR #31 (squash
`68391f9`; branch `topic/re9-distribution-update` deleted). **PKG is now a required release asset per owner direction 2026-12-17**, signed with the
Developer ID Installer identity, notarized and stapled, installing `AntonCU.app` to `/Applications`.
Host facts follow `RD-20`: the adopted golden host is macOS 27.3 (build 26C60) arm64 with the recorded
accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14, network on, daily-use
user; fixed display scaling and synthetic-app provisioning were not accepted and remain
host-preparation/RT06 items), and macOS 14 remains the deployment floor. The G2 identities
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and
`Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only; no
key material or secrets recorded); the Application identity signed the real-AX harness with hardened
runtime, and grants follow the LaunchServices-launched signed bundle rather than a shell child
attributed to its responsible parent. The default `macos-15` gate uses the platform seam,
`test-platform` fake and committed fixtures; the golden-host ENTRY/bootstrap record (signing
identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in
`docs/spikes/17-observation-plane.md`, real-AX conformance remains ENTRY for the `tcc-integration`
lane and is not a GitHub CI job; `tcc-integration` is a planned self-hosted lane on
`anton-tcc-arm64`, release-blocking and never a merge gate. The host identities do not themselves
provision the CI secrets or notarization credentials; `SIGN-1` is resolved 2026-12-17 for the six CI
secrets and both identity variables, with the combined `.p12` carrying both Developer ID
certificates (`docs/spikes/07-signing-notarization.md`).
The `minisign` pin (`O-5`) is resolved: CLI 2.0.1 (`minisign-2.0.1-macos.zip` sha256
`ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), checksum-verified; the XcodeGen
2.49.1 pin (`xcodegen.zip` sha256
`85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`) is closed (`O-14`). The `RT04`
update fixture is committed and hashed (RT131,
`fixtures/kimicu-0.7.10/update/state-schemas.json`, SHA-256
`0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`); `U-48` is closed. Distribution
is GitHub-only (GitHub Actions, `gh`, GitHub Releases, Homebrew cask); there is no alternate forge
or `tea` path and no docs gate (`ci.yml` has no docs job). Verify each condition before starting and
record the result in the PR body; **RE9 is DONE — merged to `main` via PR #31 (squash `68391f9`;
branch `topic/re9-distribution-update` deleted); RT124 rehearsal evidence is recorded in the sheet
as run 51185494085 (green).**

## Rules of engagement

1. **Plan mode first.** Produce a plan containing: the 22 tasks (`RT87`–`RT96` and appended
   `RT122`–`RT133`) in dependency order with the writer and the files each touches; the exact test
   list (`up01`–`up10` with tier and selector; `up10_update_ui_states` present and green, closing `U-54`);
   the release-path rehearsal plan (`workflow_dispatch`, `publish:false`, RT124); every `OPEN:` from
   the sheet §12 with your chosen option and evidence; every `BLOCKING:` you hit and where you stop.
   Do not write code before the plan is agreed.
2. **One branch, one PR.** `topic/re9-distribution-update` from an up-to-date `main`. One PR for the
   epic; squash-merge; delete the branch; never push to `main`.
3. **Per-task discipline and owner split.** Start each task by naming its `Agent:` (see the sheet
   §8), its trace (`RFR-12`) and its proof. `Owner split: .rs → tdd-rust-writer; .swift →
   tdd-swift-writer; .sh and workflow command bodies → shell-code-writer; .yml/.toml/packaging
   config → config-writer; docs/ → docs-writer.` One writer per compile unit at a time:
   `scripts/release-macos.sh` and `scripts/release-negative.sh` are serial (RT87 → RT88 → RT89 →
   RT90 → RT123); `.github/workflows/release.yml` is serial (RT91 → RT92 → RT122/RT132); `crates/` is
   serial (RT93 → RT94 → RT95's `fence.rs` half/RT129, then RT126, RT127, RT128, RT131 in the same
   unit before the `apps/AntonCU` route consumes it). `apps/AntonCU` and `docs/` are disjoint units
   and may proceed once the contract or job set they consume is frozen. Two writers never hold the
   same file.
4. **`OPEN:` handling.** For each `OPEN:` in the sheet §12, pick the option the source behaviour and
   repo constraints imply, record the choice and its evidence in the PR body, and update any
   changed contract (`docs/CI-AND-RELEASE.md`, `docs/runbooks/release-signing.md`, the script
   interface) in the same PR. An OPEN is never closed by silence.
5. **`BLOCKING:` handling.** If you hit a blocking item, stop, leave the branch green at the last
   completed task, and report `BLOCKING: <id> — <exact decision needed>`. Never guess a schema, never
   substitute a self-signed identity, never ship unsigned. (`SIGN-1` and the `U-48` fixture are
   resolved: the RT131 fixture is committed with SHA-256
   `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`; `OPEN-7` is a recorded
   release-blocking lane, not a merge blocker.)
6. **Do not invent APIs, names or paths.** Mirror the source names and semantics: state files
   `update-state.json`, `auto-upgrade-status.json`, `pending-upgrade.txt`,
   `manual-upgrade-v2.lock`; staging under the `up03` prefix (`kimi-cu-upgrade-<UUID>`, see the
   staging-prefix question in the sheet §12); `ditto`/`rm` for staging;
   `launchctl bootstrap` fallback. The only renames are the recorded ones (`RD-11`, `D-11`, `D-12`,
   `D-15`) — no wire or storage name is renamed by convenience. The additive
   `ANTON_CU_RECORDING_MAINTENANCE_FD` and `update.prepare` `staged:true` are additive contracts,
   not renames.
7. **Secrets.** Never echo, log or persist one. `base64 -D` to a `0600` file decoded first; no
   `set -x`; delete in the same job's `if: always()` cleanup. The only documented argv exposure is
   the `security` passphrases in `release-signing.md` §2.
8. **Evidence, not assertion.** A green `Publish release` is not proof; `Round-trip verify` is. A
   local `cargo run` is not a release rehearsal. Record run ids and verification lines in the
   release issue; RT124 rehearsal run 51185494085 is recorded green
   exists.

## Development standards

- **Edition / MSRV / toolchain.** Rust 2024; stable `1.100.0` pinned in `rust-toolchain.toml`; MSRV
  is the root `[workspace.package] rust-version` and must compile under `cargo hack check
  --rust-version --workspace`; branch coverage uses `nightly-2026-12-01` only. Swift builds with
  the pinned Xcode on `macos-15`.
- **Unsafe and panics.** `#![forbid(unsafe_code)]` by default; `unsafe` only behind the `cu-macos`
  platform boundary with a named FFI justification. No `unwrap`/`expect`/`panic!` in library code.
- **Errors.** Typed errors with a stable `error_code`; update failures abort, roll back and never
  retry unattended (`DESIGN.md` §7.1). The shell renders the typed failure; it never decides an
  update outcome.
- **Async boundary.** No async runtime. The check/prepare path runs on the service worker thread;
  apply is a short-lived process that exits. No timer, no scheduled task, no idle poll.
- **Dependencies.** Library first, exact pins, promote on first use. Banned: Sparkle and every
  third-party updater framework; telemetry/analytics crates; HTTP-server crates; anything that binds
  a listener (`RD-7`, `deny.toml` `[bans]`). `cargo deny check` and `cargo machete` stay green.
- **Clocks and crypto.** Use the injected monotonic clock trait (`cu-core::clock`) for any elapsed
  time. SHA-256 and minisign verification use one pinned implementation: `minisign-verify`
  (`=0.3.2`) and `sha2` in `cu-core::update::verify`; `ureq` (`=2.12.1`, `native-tls`) is the only
  HTTP client and lives only in `cu-service::update`. No hand-rolled hash or signature check; the
  public key ships in the app (`packaging/minisign.pub`), the secret exists only as a CI secret;
  the release pipeline separately pins the `minisign` CLI 2.0.1.
- **TDD placement and naming.** Tests are named `up01_no_background_poll` … `up10_update_ui_states`
  and are reachable by the `PARITY.md` selectors (`-P integration: up::…`, `-P functional: up::…`,
  `-P unit: up::…`). The named `up10_update_ui_states` test is present in `cu-service::functional` and green
  (`U-54` closed); the Swift shell carries the six states and three-press flow under its own suite
  names. The default `cargo nextest run --locked` runs everything; no
  `#[ignore]`, no default-profile filter, no `--no-tests=pass`.
- **Security.** No `KIMI_CU_*` env key accepted; no unsigned-setup path; the release binary contains
  neither `ANTON_CU_ALLOW_UNSIGNED_PEERS` nor `dev-allow-unsigned`; no TCP/UDP listener, no Mach
  service, no second protocol.
- **Copyright and attribution.** The repo has no `LICENSE` and no file headers at this revision: do
  not invent a licence text; match the existing convention and note the choice in the PR body. No
  AI or tool branding in commit messages, PR titles or PR bodies.

## Validation gate

Run all of it. **All commands must exit 0** (the `!`-prefixed negatives exit 0 when the tool fails,
which is the required result).

**A. The merge gate** — copied from `docs/CI-AND-RELEASE.md` §9, in this order:

```sh
#!/bin/sh
set -eu

cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked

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

cargo deny check
cargo machete
cargo hack check --rust-version --workspace

swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.
# There is no docs gate: ci.yml has no docs job; ui-registry and gate run on macos-15; core-linux is optional.

node scripts/gen-ui-registry.mjs --check
```

**B. RE9 assembler checks.** `bash -n` is a local gate step run by the executor; it is not a CI §4.1
step. The assembly and output asserts run in `build-sign`. App assembly/signing runs only in
release.yml build-sign (RE9); the merge gate does not call release-macos.sh. The assembler is invoked
there as `scripts/release-macos.sh --assemble-only --version 0.0.0` (the `--version 0.0.0` smoke:
`--version <v>` maps to `CFBundleShortVersionString`, `--bundle-version <n>` / `BUNDLE_VERSION` (else
`git rev-list --count HEAD`) maps to `CFBundleVersion`, and the binary `--version` assert compares
against the workspace `[workspace.package] version`, so the smoke passes while the release guard
enforces plist version == workspace version). `--assemble-only` uses the XcodeGen 2.49.1 archive path
(`xcodegen generate --spec apps/AntonCU/project.yml` + unsigned `xcodebuild archive` + `ditto` to
`dist/AntonCU.app`). `--verify-app <path>` runs the same structural asserts against an existing
bundle. The bundled launch-agent plist must carry `BundleProgram = Contents/MacOS/anton-cu` and
`ProgramArguments = [anton-cu, service]`; the PKG is built with `productbuild --component
dist/AntonCU.app /Applications --identifier io.github.mbuckaway.anton-cu --version "$VERSION" --sign
"$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp` and its `PackageInfo` identifier is asserted.
`scripts/release-negative.sh [--app <path>] [--signed]` is the negative harness (cases a–e; case (d)
skips explicitly only when the baseline is unsigned and no identity is set/passed); these asserts run
in `build-sign` and locally.

```sh
set -euo pipefail

bash -n scripts/release-macos.sh
bash -n scripts/release-negative.sh
bash -n packaging/check-signing.sh
scripts/release-macos.sh --assemble-only --version 0.0.0
scripts/release-negative.sh
test -f dist/AntonCU.app/Contents/MacOS/anton-cu
lipo -archs dist/AntonCU.app/Contents/MacOS/anton-cu | grep -qx arm64
lipo -archs dist/AntonCU.app/Contents/MacOS/AntonCU | grep -qx arm64
test -f dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist
[ "$(/usr/libexec/PlistBuddy -c 'Print :BundleProgram' \
  dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist)" = "Contents/MacOS/anton-cu" ]
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'ANTON_CU_ALLOW_UNSIGNED_PEERS'
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'dev-allow-unsigned'
```

**C. Release-path block** — runs in `Build and sign` / `Round-trip verify`, or by hand per
`docs/runbooks/release-signing.md` §5; needs the identity and a tag or rehearsal:

```sh
packaging/check-signing.sh
scripts/release-macos.sh --sign --version "$VERSION" --bundle-version "${BUNDLE_VERSION:-$(git rev-list --count HEAD)}"
codesign --verify --deep --strict --verbose=2 dist/AntonCU.app
codesign -dvvv dist/AntonCU.app 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv dist/AntonCU.app 2>&1 | grep -q 'Authority=Developer ID Application:'
xcrun stapler validate dist/AntonCU.app
spctl --assess --type execute --verbose=4 dist/AntonCU.app
hdiutil verify "dist/anton-cu-$VERSION-arm64.dmg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "dist/anton-cu-$VERSION-arm64.dmg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg" | grep -q 'Developer ID Installer:'
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.pkg"
spctl --assess --type install -vv "dist/anton-cu-$VERSION-arm64.pkg"
PKG_CHECK="$(mktemp -d)"
pkgutil --expand-full "dist/anton-cu-$VERSION-arm64.pkg" "$PKG_CHECK"
PKG_APP="$(find "$PKG_CHECK" -name AntonCU.app -type d -print -quit)"
[ -n "$PKG_APP" ]
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PKG_APP/Contents/Info.plist")" = "$VERSION" ]
[ "$("$PKG_APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
rm -rf "$PKG_CHECK"
(cd dist && shasum -a 256 -c SHA256SUMS)
minisign -Vm dist/SHA256SUMS -x dist/SHA256SUMS.minisig -p packaging/minisign.pub

gh release view "$TAG" --json assets --jq -r '.assets[].name' | sort > "$RUNNER_TEMP/assets.txt"
printf '%s\n' "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" SHA256SUMS SHA256SUMS.minisig \
  | sort | diff -u - "$RUNNER_TEMP/assets.txt"

RT="${RT:-$RUNNER_TEMP/round-trip}"; mkdir -p "$RT"
gh release download "$TAG" --dir "$RT"
for a in "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg"; do
  rm -rf "$RT/neg"; mkdir -p "$RT/neg"; cp "$RT/$a" "$RT/neg/"
  printf 'x' >> "$RT/neg/$a"
  grep -F " $a" "$RT/SHA256SUMS" > "$RT/one.sha256"
  ! (cd "$RT/neg" && shasum -a 256 -c "$RT/one.sha256")
done
cp "$RT/SHA256SUMS" "$RT/tampered-SHA256SUMS"; printf '\n' >> "$RT/tampered-SHA256SUMS"
MINISIGN_PUB="$PWD/packaging/minisign.pub"
# Explicit -x SHA256SUMS.minisig: the default sidecar lookup next to tampered-SHA256SUMS is absent
# or misplaced and would make this negative pass vacuously.
( cd "$RT" && ! minisign -Vm tampered-SHA256SUMS -x SHA256SUMS.minisig -p "$MINISIGN_PUB" )
```

A `workflow_dispatch` rehearsal (`publish:false`) dispatched on the branch/ref whose `Gate success`
is green must be green before a tag is cut (the guard accepts the dispatched ref without a tag,
ancestry, or release-immutability check and skips `publish`/`round-trip`); a tagged run is green
only when `Release success` is green. `SIGN-1` is resolved (2026-12-17) and the credentials
are provisioned; RT124's rehearsal evidence is recorded (run 51185494085 green); no local run
substitutes. Distribution is GitHub-only; there is no docs gate
(`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`; `core-linux` optional/informational).
**Superseded (RE10 RT140, 2026-12-23):** a `publish:false` rehearsal skips only the `origin/main`
ancestry check; tag-existence consistency, release immutability and `Gate success` still apply.

## Definition of done

- All 22 tasks (`RT87`–`RT96` and appended `RT122`–`RT133`) are complete, each with the test or
  recorded assert its acceptance names. **Status 2026-12-23:** DONE — merged to `main` via PR #31
  (squash `68391f9`; branch `topic/re9-distribution-update` deleted); RT124 rehearsal evidence
  recorded (run 51185494085 green).
- Every parity row RE9 owns reads `match` or `fixed`, each citing its green test; a fixture is
  required only where `PARITY.md` records one: `up04`
  (`fixtures/kimicu-0.7.10/update/state-schemas.json`, SHA-256
  `0b778055e5be56df7657976b05db8d7945a7d0be95099ab73a20b7b9af7fca7b`, `U-48` closed by RT131).
  `up01`–`up07` are proven by their named tests; `up08`/`up09` remain RE7-owned and are not
  re-owned. **`U-54`:** `up10_update_ui_states` is present and green in `cu-service::functional` and
  closed `U-54` (`up10` is `match`); RT128's named Rec/MCP tests are verified green.
- Coverage is ≥90% line and ≥90% branch with non-zero `lines.count` and `branches.count`, only
  `src/main.rs` excluded (the canonical jq asserts both percents and both counts); the Swift route
  suite (both `swift test --package-path apps/AntonCU` and
  `swift test --package-path apps/AntonCU/Packages/ShellKit`) and lint are green (the ~3,000-line
  budget is a design goal tracked in review, not a gate).
- The gate (A + B) is green on the merged commit, and the release path (C) is green on the tag or a
  recorded rehearsal run (RT124); no local run substitutes for the rehearsal.
- Exactly four assets are published (`.dmg`, required `.pkg`, `SHA256SUMS` with two lines,
  `SHA256SUMS.minisig`) and the asset-set diff is clean; the round-trip job is green on a fresh
  runner with both the DMG and PKG legs verified and both negatives failing closed (the minisign
  negative uses explicit `-x SHA256SUMS.minisig`); the Homebrew cask install channel (`Casks/anton-cu.rb`,
  README `## Install`, `R-108A`) is updated from verified `SHA256SUMS`.
- The crate/service README-level docs (including `README.md` `## Install`) and the four runbooks
  describe what shipped; the release checklist matches the workflow one-for-one; there is no
  automated docs gate (`ci.yml` has no docs job; `ui-registry`/`gate` on `macos-15`; `core-linux`
  optional/informational), so the docs are verified by review. Distribution is GitHub-only; no
  alternate forge or `tea` instructions.
- No `BLOCKING:` remains, no `todo!()` markers, no placeholder text, no deferral wording, no
  `#[ignore]`d test, no skipped gate step. `OPEN-7` (`tcc-integration` lane) is recorded as
  release-blocking, not a merge gate.

## Finish

Hand back, in this order:

1. The branch name, the PR link, and the green `Gate success` run URL on the PR head (or, if the PR
   is not yet merged at execution time, state that it is pending).
2. The pinned toolchain date (`nightly-2026-12-01`) and the resolved tool pins (`minisign` 2.0.1,
   XcodeGen 2.49.1).
3. The stable seams downstream epics can rely on: `scripts/release-macos.sh` (`--assemble-only`,
   `--verify-app`, `--sign`, `--bundle-version`), `scripts/release-negative.sh`,
   `packaging/check-signing.sh`, `Casks/anton-cu.rb` and `README.md` `## Install`, the identity
   variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`; the combined
   `.p12` secret carries both certificates), the four release asset names (`.dmg`, `.pkg`,
   `SHA256SUMS`, `SHA256SUMS.minisig`), the update admin ops
   `update.check`/`update.prepare` (additive `staged:true`), `settings.get`/`settings.set`, the
   additive `ANTON_CU_RECORDING_MAINTENANCE_FD`, and the six update state strings.
4. Coverage evidence: the raw `lines.count` and `branches.count` with their percentages from
   `target/coverage-summary.json`, and the gate result they support.
5. Parity evidence: each owned row with its green test name and, only where `PARITY.md` records a
   fixture, its fixture path + SHA-256; the RT124 rehearsal/round-trip run id and the verification
   lines (or pending status); `U-48` closed via RT131; `U-54` closed by `up10_update_ui_states`; RT128's
   named Rec/MCP tests verified green.
6. Every `OPEN:` decision with the evidence, and every contract file you updated in the same PR.

If you stopped on a blocker: the exact `BLOCKING: <id> — <decision needed>`, the last green commit,
and the commands that still pass on it. Do not report success for a task whose acceptance needs a
credential that does not exist.
