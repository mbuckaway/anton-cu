> Paste everything below the rule into the executing agent.

---

# RE9 — Distribution and update (Phase 9)


> **Status (2026-12-17):** RT87–RT92 are implemented on `topic/release-signing-ci`; the
> GitHub signing secrets/identity variables are provisioned and a local signed/notarized rehearsal
> passed. The release ships four assets: `anton-cu-<version>-arm64.dmg`,
> `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`.
> **PKG is now a required release asset per owner direction 2026-12-17**, signed with the
> Developer ID Installer identity (`DEVELOPER_ID_INSTALLER_IDENTITY`, public; the combined `.p12`
> secret already carries both Developer ID Application and Developer ID Installer certificate+key),
> notarized and stapled, installing `AntonCU.app` to `/Applications`; no distribution `.zip` is
> shipped. RT93–RT96 remain Not started.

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
same `RT87`–`RT96`, same `RFR-12`, same gate. If the two disagree, stop and report the difference —
do not pick one silently.

**Shared mandates, restated here so you need no other briefing.**

- **Method:** strict TDD, tests first. The named failing test is committed before the production code
  (Red), then the full implementation (Green), then a behaviour-preserving refactor, then the gate.
- **Writer:** `tdd-rust-writer` (`.rs`), `tdd-swift-writer` (`.swift`), `shell-code-writer` (`.sh`
  and workflow command bodies), `config-writer` (`.yml`, `.toml`, packaging config), `docs-writer`
  (`docs/`). The plan assigns `config-writer` to `RT87`–`RT91`: keep that assignment. PR fixes go to
  the matching `pr-fix-<lang>-writer`.
- **Coverage:** 90% line **and** 90% branch for Rust, measured on the pinned dated nightly with
  `--fail-under-lines 90` and a non-zero-count assert. Swift: route
  snapshot suite, `swiftlint --strict`; the ~3,000-line budget is a design goal tracked in review, not a gate. The only permitted exclusion is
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
  the same PR. No ID is renumbered; an addition appends (`RT96A`, next free trace id).

## Read first (in order)

Read these before planning. Sections are exact; a citation that does not resolve is a finding you
report, not a gap you fill.

1. `README.md` and `STATUS.md` (repo state and vocabulary).
2. `docs/PROJECTPLAN.md` — §2.1 (register), §2.2 (deliverables/depends-on), §3 Phase 9, §4 RE9
   (`RT87`–`RT96`), §5.1–§5.6, §5.9 (rehearsal and rollback), §6 (`PR-5`, `PR-11`, `PR-13`), §7.1
   (`M9`), §7.2, §7.3, §7.4.
3. `docs/REQUIREMENTS.md` — `R-06`, `R-100`, `R-102`, `R-103`, `R-104`, `R-105`, `R-106`, `R-107`,
   `R-108`.
4. `docs/ARCHITECTURE.md` — §1.1 (`RD-7`, `RD-9`, `RD-11`, `RD-12` and `RD-20` for context), §4.2
   (admin ops incl. `update.check`, `update.prepare`), §7.2, §7.3, §7.5 (operator gate), §7.6, §7.8,
   §8.1–§8.5, §9.3.
5. `docs/DESIGN.md` — §2.1–§2.3 (seam flip; updater rewritten), §3.1–§3.2 (`cu-service/src/
   update.rs`, `main.rs` verbs `service | mcp | update`), §6.4 (admin ops), §6.6 (versioning),
   §7.1 (update error class), §8.1–§8.3 (golden-host facts and fixture limits), §9.3 (rollback),
   §10 (rejected alternatives), §11 (`Q13`; `Q15` is an implementation-time `OPEN` owned by `cu-macos`
   and resolved in RE7 `RT71`).
6. `docs/PARITY.md` — §Oracle pin, §RFR register (`RFR-12`), §10 rows `up01`–`up10` and their
   `target_impl` paths, §Gate summary, §Divergences (`D-11`, `D-12`, `D-15`), §Exclusions (unsigned
   setup path, vendor manifest/background upgrade), §Unverified register (`U-48`), F-7 (no source
   test suite).
7. `docs/CI-AND-RELEASE.md` — §1 invariants, §2.1 runners (`macos-15` for the gate jobs, the
   optional non-blocking `core-linux` on `ubuntu-24.04-arm`, the adopted
   golden host and the planned self-hosted `tcc-integration` lane on `anton-tcc-arm64`), §2.2 pins
   (`O-5`), §2.3 credentials (six secrets, two identity variables; the combined `.p12` carries both
   Developer ID certificates),
   §3.2 release workflow jobs, §3.3 rehearsal path, §4.1 ordered gate, §4.3 trustworthiness,
   §4.4 PR requirements, §4.5 branch protection, §5.1–§5.10 (guard, build, sign, notarize, DMG,
   required PKG, checksums/signature over both, publish, round-trip DMG + PKG legs, "signed"
   checks, script interface), §6, §7, §8 release checklist, §10 rollback, §11 open items.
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
13. **Fixtures:** `fixtures/kimicu-0.7.10/update/state-schemas.json` and
    `fixtures/kimicu-0.7.10/manifest.json` (produced by `RT04`). If the fixture is absent, the
    `U-48` `BLOCKING:` below applies at `RT93`; do not fabricate a schema.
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
- `docs/ui/UI-GEOMETRY.md` — route 08's fixed 560 × 714 panel (634 body, exact fit, no scrollbar)
  (§3.1, §7).
- `docs/ui/UI-COPY-DECK.md` — the six `state.update.*` strings, the blocked-recording and
  blocked-operation sentences, and the three `settings.check-updates` labels (§4.2).

## Mission

Deliver ten tasks in order, on `topic/re9-distribution-update`, with the proof each names. Every
entry cites `RFR-12`; no task changes another epic's scope.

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
   peeled annotated tag, tag-new-or-unchanged, ancestor-of-`origin/main`, green `Gate success`
   (bounded wait), dispatch-as-re-run only, `CFBundleVersion` = commit count. Acceptance: a tag on a
   red or non-ancestor commit fails before build; a leaf-crate read cannot satisfy it; dispatch
   cannot mint a tag; `CFBundleVersion` is the commit count; only this workflow can mint.
6. **`RT92` — Round-trip proof [TEST].** The `round-trip` job: download only published assets,
   minisign **then** digests, the DMG leg (signature, Gatekeeper, stapled ticket,
   `CFBundleShortVersionString`, `--version`), the PKG leg (`pkgutil --check-signature`,
   `spctl --assess --type install`, `stapler validate`, expand payload and verify bundled app
   signature/version/`anton-cu --version`), both negatives. Acceptance: signature before digests;
   both the DMG and PKG legs verified; a byte-appended DMG or PKG fails shasum; a modified
   `SHA256SUMS` fails minisign.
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
   route 08 at 560 × 714 by `docs/ui/UI-GEOMETRY.md` §7.
10. **`RT96` — Release runbooks [DOC].** Refresh the four runbooks and the release checklist; each
    states Status, Decides, Applies-to, Companions and the machine-backed pins; the manual fallback
    runs the same script with owner approval; the checklist matches the workflow one-for-one.
    Acceptance: those five sections and pins present; fallback same-script + approval; checklist
    step-for-step.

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
poll; `U-48` is closed with
pinned update-state and journal schemas; `up01`–`up07` and `up10` read `match`/`fixed`, with `up08`/
`up09` left to RE7.

**Entry condition.** Phase 7 and Phase 8 Exit pass; the `RT04` fixture is committed and hashed with
`scripts/fixtures-verify.sh` green; the workspace and `Gate success` exist; the six signing secrets
and both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`)
are provisioned — the combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both Developer
ID Application and Developer ID Installer certificate+key (else the `SIGN-1` `BLOCKING:` stops RT88
while RT91's guard rehearsal and RT96's runbooks still complete against a `workflow_dispatch`
rehearsal). **PKG is now a required release asset per owner direction 2026-12-17**, signed with the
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
The `minisign` pin (`O-5`) is an entry `OPEN:` decision, not a precondition: choose the exact version
with a checksummed download, record it in `docs/CI-AND-RELEASE.md` §2.2 and
`docs/runbooks/release-signing.md` §1 in this PR, and never leave the tool floating. Verify each
condition before starting and record the result in the PR body.

## Rules of engagement

1. **Plan mode first.** Produce a plan containing: the ten tasks in dependency order with the writer
   and the files each touches; the exact test list (`up01`–`up10` with tier and selector); the
   release-path rehearsal plan (`workflow_dispatch`, `publish:false`); every `OPEN:` from the sheet
   §12 with your chosen option and evidence; every `BLOCKING:` you hit and where you stop. Do not
   write code before the plan is agreed.
2. **One branch, one PR.** `topic/re9-distribution-update` from an up-to-date `main`. One PR for the
   epic; squash-merge; delete the branch; never push to `main`.
3. **Per-task discipline and owner split.** Start each task by naming its `Agent:` (see the sheet
   §8), its trace (`RFR-12`) and its proof. `Owner split: .rs → tdd-rust-writer; .swift →
   tdd-swift-writer; .sh and workflow command bodies → shell-code-writer; .yml/.toml/packaging
   config → config-writer; docs/ → docs-writer.` One writer per compile unit at a time:
   `scripts/release-macos.sh` is serial (RT87 → RT88 → RT89 → RT90);
   `.github/workflows/release.yml` is serial (RT91 before RT92); `crates/` is serial (RT93 before
   RT94, then RT95's `fence.rs` half in the same unit before the `apps/AntonCU` route consumes it).
   `apps/AntonCU` and `docs/` are disjoint units and may proceed once the contract or job set they
   consume is frozen. Two writers never hold the same file.
4. **`OPEN:` handling.** For each `OPEN:` in the sheet §12, pick the option the source behaviour and
   repo constraints imply, record the choice and its evidence in the PR body, and update any
   changed contract (`docs/CI-AND-RELEASE.md`, `docs/runbooks/release-signing.md`, the script
   interface) in the same PR. An OPEN is never closed by silence.
5. **`BLOCKING:` handling.** If you hit `SIGN-1` or a missing `U-48` fixture, stop, leave the
   branch green at the last completed task, and report `BLOCKING: <id> — <exact decision needed>`.
   Never guess a schema, never substitute a self-signed identity, never ship unsigned.
6. **Do not invent APIs, names or paths.** Mirror the source names and semantics: state files
   `update-state.json`, `auto-upgrade-status.json`, `pending-upgrade.txt`,
   `manual-upgrade-v2.lock`; staging under the `up03` prefix (see the staging-prefix question in the
   sheet §12); `ditto`/`rm` for staging;
   `launchctl bootstrap` fallback. The only renames are the recorded ones (`RD-11`, `D-11`, `D-12`,
   `D-15`) — no wire or storage name is renamed by convenience.
7. **Secrets.** Never echo, log or persist one. `base64 -D` to a `0600` file decoded first; no
   `set -x`; delete in the same job's `if: always()` cleanup. The only documented argv exposure is
   the `security` passphrases in `release-signing.md` §2.
8. **Evidence, not assertion.** A green `Publish release` is not proof; `Round-trip verify` is. A
   local `cargo run` is not a release rehearsal. Record run ids and verification lines in the
   release issue.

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
  time. SHA-256 and minisign verification use one pinned implementation (the
  verification-dependencies question in the sheet §12) — no hand-rolled hash or signature check;
  the public key ships in the app, the secret exists only as a CI secret.
- **TDD placement and naming.** Tests are named exactly `up01_no_background_poll` …
  `up10_update_ui_states` and are reachable by the `PARITY.md` selectors
  (`-P integration: up::…`, `-P functional: up::…`, `-P unit: up::…`). The default
  `cargo nextest run --locked` runs everything; no `#[ignore]`, no default-profile filter, no
  `--no-tests=pass`.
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
jq -e '(.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

cargo deny check
cargo machete
cargo hack check --rust-version --workspace

swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# App assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call release-macos.sh.
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.

node scripts/gen-ui-registry.mjs --check
```

**B. RE9 assembler checks.** `bash -n` is a local gate step run by the executor once `RT87` lands the
script; it is not a CI §4.1 step. The assembly and output asserts run in `build-sign`. App
assembly/signing runs only in release.yml build-sign (RE9); the merge gate does not call
release-macos.sh. The assembler is invoked there as `scripts/release-macos.sh` with
`--assemble-only --version 0.0.0`; these asserts then run against its output.

```sh
set -euo pipefail

bash -n scripts/release-macos.sh
bash -n packaging/check-signing.sh
test -f dist/AntonCU.app/Contents/MacOS/anton-cu
lipo -archs dist/AntonCU.app/Contents/MacOS/anton-cu | grep -qx arm64
lipo -archs dist/AntonCU.app/Contents/MacOS/AntonCU | grep -qx arm64
test -f dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'ANTON_CU_ALLOW_UNSIGNED_PEERS'
! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'dev-allow-unsigned'
```

**C. Release-path block** — runs in `Build and sign` / `Round-trip verify`, or by hand per
`docs/runbooks/release-signing.md` §5; needs the identity and a tag or rehearsal:

```sh
packaging/check-signing.sh
scripts/release-macos.sh --sign --version "$VERSION"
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
minisign -Vm dist/SHA256SUMS -p packaging/minisign.pub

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
! minisign -Vm "$RT/tampered-SHA256SUMS" -p packaging/minisign.pub
```

A `workflow_dispatch` rehearsal (`publish:false`) must be green before a tag is cut; a tagged run is
green only when `Release success` is green. If credentials are absent, run A and B only and record
the `SIGN-1` `BLOCKING:`; `RT91` and `RT96` can still complete against a recorded
`workflow_dispatch` rehearsal and the docs, so stop after them rather than before them.

## Definition of done

- All ten tasks (`RT87`–`RT96`) are complete, each with the test or recorded assert its acceptance
  names.
- Every parity row RE9 owns reads `match` or `fixed`, each citing its green test; a fixture is
  required only where `PARITY.md` records one: `up04` (`fixtures/kimicu-0.7.10/update/state-schemas.json`).
  `up01`–`up03`, `up05`–`up07` and `up10` are proven by their named test; `up08`/`up09` remain green
  under RE7 and are not re-owned.
- Coverage is ≥90% line and ≥90% branch with non-zero `lines.count` and `branches.count`, only
  `src/main.rs` excluded; the Swift route suite and lint are green (the ~3,000-line budget is a design goal tracked in review, not a gate).
- The gate (A + B) is green on the merged commit, and the release path (C) is green on the tag or a
  recorded rehearsal run.
- Exactly four assets are published (`.dmg`, required `.pkg`, `SHA256SUMS` with two lines,
  `SHA256SUMS.minisig`) and the asset-set diff is clean; the round-trip job is green on a fresh
  runner with both the DMG and PKG legs verified and both negatives failing closed.
- The crate/service README-level docs and the four runbooks describe what shipped; the release
  checklist matches the workflow one-for-one; there is no automated docs gate (removed 2026-12-21),
  so the docs are verified by review.
- No `BLOCKING:` remains, no `todo!()` markers, no placeholder text, no deferral wording, no
  `#[ignore]`d test, no skipped gate step.

## Finish

Hand back, in this order:

1. The branch name, the PR link, and the green `Gate success` run URL on the PR head.
2. The pinned toolchain date (`nightly-2026-12-01`) and the resolved `minisign` pin.
3. The stable seams downstream epics can rely on: `scripts/release-macos.sh` (`--assemble-only`,
   `--sign`), `packaging/check-signing.sh`, the identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`,
   `DEVELOPER_ID_INSTALLER_IDENTITY`; the combined `.p12` secret carries both certificates), the four
   release asset names (`.dmg`, `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), the update admin ops
   `update.check`/`update.prepare`, and the six update state strings.
4. Coverage evidence: the raw `lines.count` and `branches.count` with their percentages from
   `target/coverage-summary.json`, and the gate result they support.
5. Parity evidence: each owned row with its green test name and, only where `PARITY.md` records a
   fixture, its fixture path + SHA-256; the round-trip run id and the verification lines.
6. Every `OPEN:` decision with the evidence, and every contract file you updated in the same PR.

If you stopped on a blocker: the exact `BLOCKING: <id> — <decision needed>`, the last green commit,
and the commands that still pass on it. Do not report success for a task whose acceptance needs a
credential that does not exist.
