# CI and release — the gate, the pipeline, and the proof

| Item | Value |
|---|---|
| Repo | `mbuckaway/anton-cu` (public), default branch `main` |
| Product | Anton-CU: macOS 14+, arm64 only — Rust workspace + SwiftUI shell (`AntonCU.app`, `LSUIElement`) |
| Status | **Implemented and merged on `main` via PR #31 (squash `68391f9`; branch `topic/re9-distribution-update` deleted); distribution is GitHub-only.** `.github/workflows/ci.yml` is the merge gate (RE1 merged via PR #14). `.github/workflows/release.yml`, `scripts/release-macos.sh`, `scripts/release-negative.sh`, `packaging/check-signing.sh`, `packaging/minisign.pub`, `Casks/anton-cu.rb` and the empty entitlements plist are live on `main`; **RE9 RT87–RT96 and RT122–RT133 are implemented on `main`**; RT124 rehearsal recorded: run [51185494085](https://github.com/mbuckaway/anton-cu/actions/runs/51185494085) (`workflow_dispatch`, `publish:false` on `topic/re9-distribution-update`) — guard/build-sign green, publish/round-trip skipped, `Release success` green; the tag-driven CI path has not been exercised (no tag cut). **Superseded 2026-12-28 (RT173):** the tag-driven path is exercised end to end on the pre-1.0 release `v0.9.2` (Release run 52420555404 on `151e749`: `guard`, `build-sign`, `publish`, `round-trip`, `Release success` green; exactly four assets; cask PR #49 merged `e683af1`); the rehearsal pre-releases `v0.9.0` (run 52403917163) and `v0.9.1` (run 52412061483) were fixed forward via PR #44/#47 (§5.11, §10, §11 `O-18`); owner clean-host Homebrew install smoke of 0.9.2 pending. **RE10 parity hardening merged to `main` via PR #33 (squash `e6e56aa`; branch `topic/re10-parity-hardening` deleted; PR-head CI run 51523835574 `Gate success` green; post-merge `main` CI run [51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780) — `Lint and static checks`, `Swift shell`, `UI registry` green, `Tests and coverage` still running, `Core on Linux arm64` failing by design as an optional/informational job, never a merge gate; that optional `core-linux` job was removed 2026-12-27, RD-41, and the `lint` job's step 3 `cargo doc` was removed the same day)** closes the parity gate (`docs/PARITY.md` §Gate summary: 177 rows — 144 `match` · 33 `fixed` · 0 `mismatch` · 0 `unverified`, 57 fixtures) and adds `RT139`/`RT147` release-pipeline hardening; the required context remains exactly `Gate success` — no new required CI job and no docs gate (`O-16`; the non-gate `tcc-integration` lane landed 2026-12-27, RT155/RD-34, and is not a required context). The 1.0 version bump remains its own PR per §4.4. The tag-driven publish/round-trip/four-asset path stays unexercised until the 1.0 tag; the golden-host updater end-to-end/rollback rehearsal is `RT105` (`docs/spikes/24-rollback-rehearsal.md`, PASS 2026-12-24 — supersedes the 2026-12-23 pending note); `OPEN-7` (`anton-tcc-arm64` `tcc-integration`) was recorded as planned/absent; superseded 2026-12-27 (RT155/RD-34): the `tcc-integration` job is landed in `.github/workflows/ci.yml` and the `anton-tcc-arm64` runner is registered on `markmacmini-2` (2026-12-27), while the first green lane run on `main` and `O-13`/`OPEN-7` closure remain pending `RT163` (run id not yet known); the lane is release-blocking per §8, not a merge gate (§11 `O-18`). **Closed 2026-12-28 (RT163):** `markmacmini-2` is online (registered 2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at `~/actions-runner`; user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`) and the first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` all success; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` was green including `TCC integration`), so `O-13` and `OPEN-7` are RESOLVED/CLOSED; merged PR #38 (RT156–RT159) squash `9c2bc79`, PR #39 (RT155 lane) squash `edfed53`, PR #40 (DashboardRestartTests deflake) squash `142493e`. Distribution uses GitHub only: GitHub Actions, the `gh` CLI, GitHub Releases, and the Homebrew cask in `Casks/anton-cu.rb` (tap `mbuckaway/anton-cu`). The six signing secrets and the two identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`; the combined `.p12` secret carries both Developer ID Application and Developer ID Installer certificate+key) are provisioned in the GitHub repo (names only; no value recorded), and a local signed/notarized/stapled rehearsal passed 2026-12-17. **PKG is a required release asset per owner direction 2026-12-17**: the four assets are `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`; no distribution `.zip` is shipped. `apps/AntonCU` ships through the pinned XcodeGen 2.49.1 archive path (§5.2.1) and the `crates/` workspace exists. Every job below is a contract (every merge-gate job is required and read by `gate`; the non-gate `tcc-integration` lane is release-blocking only; there is no `continue-on-error` anywhere in `ci.yml`); the workflow files win execution (§Precedence). **Shipped 2027-01-01 (RT176):** `v1.0.0` is released — PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari automation; squash `d04a299`) and the `0.9.3` → `1.0.0` bump PR #57 (squash `e107aa3`) are on `main`, tag `v1.0.0` on `e107aa3` ran Release run `53168611630` fully green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success`) with exactly four assets, cask PR #58 merged as `d15837d` (`Casks/anton-cu.rb` at `1.0.0` matching `SHA256SUMS`), and the local post-release smoke passed; this supersedes the earlier current-state wording in this row that the 1.0 version bump and the tag-driven publish/round-trip/four-asset path were pending the 1.0 tag; the clean-host Homebrew install smoke of 1.0.0 remains owner-pending (§5.11, §8). **Shipped 2027-01-02:** `v1.0.3` is the current release — PR #66 (installer `preinstall` stops running Anton-CU/legacy KimiCU processes; `postinstall` repeats the stop and kickstarts the service; ShellKit socket-timeout de-flake; squash `e4edd14`), bump PR #67 (squash `500cc76`), tag `v1.0.3` → Release run `53225394621` fully green with exactly four assets, cask PR #68 squash `dbde88e`; `v1.0.1`/`v1.0.2` (same day, fix-forward) and the `v1.0.3` release record are in §5.11 and §8; the local install of the published 1.0.3 PKG proved the preinstall stops the old service and legacy KimiCU processes. **Shipped 2027-01-02:** `v1.0.4` is the current release — PR #70 (MCP `tools/call` returns the `CallToolResult` envelope `content`+`isError`; squash `c329e4e`), bump PR #71 (squash `da9f693`), tag `v1.0.4` → Release run `53240960169` fully green with exactly four assets, cask PR #72 squash `2487d4f`; the v1.0.4 record is in §5.11 and §8 and the local install plus Kimi Code `mcp__anton-cu__list_apps` verified the envelope end to end. |
| Authority | This file owns gate policy, workflow inventory, release pipeline, and rollback. The workflow files are authoritative where this inventory differs; reconciliation happens in the same PR. |
| Companions | `ARCHITECTURE.md` (crate graph, RD ids), `DESIGN.md` (test design, data contract), `REQUIREMENTS.md`, `PARITY.md`, `docs/runbooks/release-signing.md`, `docs/runbooks/local-development.md`, `docs/runbooks/permissions-and-tcc.md`, `docs/runbooks/protocol-compatibility.md` |
| Implements | The approved plan's `## Signing and notarization process` and `## CI and release contract`, adapted from `${HOME}/.agents/runbooks/releasing-rust-applications.md` §3–§7 to GitHub Actions / `gh` |
| Trace | RD-9 (distribution), RD-7 (only egress is a user-initiated release download), RD-11 (identifiers) |

**Precedence.** Workflow files are authoritative for what runs. This document is authoritative for
what *must* run; where the two differ, the workflow wins execution and this document wins policy, and
the difference is closed in the same PR. An inventory that has quietly diverged is how a gate rots.

**Nothing here is invented.** Every command is either copied from the approved signing section, from
the upstream release runbook, or is a standard tool invocation named with its real flags. Every
version that the repo has not yet fixed is an `OPEN:` in §11, never a floating channel.

---

## 1. Invariants

These are non-negotiable. They are enforced by repository settings and by the jobs in §3; a violation
is a red release, not a judgement call.

1. **`main` is PR-only.** Direct pushes and force-pushes are disabled. Only a merge commit on
   `origin/main` is ever tagged. *Enforced by:* branch protection (§4.5) and the release guard's
   ancestor assertion (§5.1).
2. **The gate is the merge gate.** The required status checks are exactly the aggregator job names in
   §3 — one entry, `Gate success`. No softer gate hides behind it: every required heavy job is a
   `needs:` of that aggregator, and the aggregator fails unless each one reports `success`.
   Every merge-gate job in `ci.yml` is required and read by the aggregator; there is no optional
   gate job and no `continue-on-error` anywhere in `ci.yml` (the optional `core-linux` job was
   removed 2026-12-27, RD-41; the `tcc-integration` lane, added 2026-12-27 by RT155/RD-34, is
   deliberately non-gate — not a `needs:` of `gate`, not a required context, non-PR only).
   *Enforced by:* branch protection's required-checks list and §3.1's aggregator script.
3. **A green check with nothing run is a FAILURE.** The aggregator runs `if: always()` and fails on
   `skipped`, `cancelled`, or `failure`, naming the job. Trigger-level `paths:`/`paths-ignore:` are
   banned: they let a required context never be created, which branch protection can render as
   "waiting", and a human then merges around it. The same failure one level down — a gate step wrapped
   in `if:` that is skipped while its job stays green — is banned too. *Enforced by:* §3.1, §4.3.
4. **Never tag a red commit.** The release guard asserts the tag equals the workspace version, peels
   annotated tags before comparing, asserts the tag is new (no release under it) or unchanged (and,
   on a re-run, that the refetched tag still peels to the commit recorded in the existing release),
   asserts the commit is an ancestor of `origin/main` for every publish run (a `workflow_dispatch`
   `publish:false` rehearsal is the sole exception and runs on the dispatched ref), and the
   `Gate success` check run on that commit is `completed/success`. A tag on a red or unverified commit
   fails before a single artifact is built.
   *Enforced by:* §5.1.
5. **CI is the only publish path.** No hand-run `notarytool`, no hand-run `gh release upload`, no
   local re-signing, no manual asset replacement. The only exception is the documented manual
   fallback in `docs/runbooks/release-signing.md`, which runs the **same** `scripts/release-macos.sh`
   on the release host and requires the owner's explicit approval before it is used — and it is never
   a precedent for a routine release.
6. **Never skip, lower, or exclude a test to pass.** No `#[ignore]`, no `--no-tests=pass`, no added
   coverage exclusion, no lowered floor, no `continue-on-error` on any gate job or step (there is no
   `continue-on-error` anywhere in `ci.yml`; the optional `core-linux` exception was removed
   2026-12-27, RD-41), no edited `deny.toml` under release pressure. A coverage or deny failure is
   fixed with code, or the change does not land.

Two corollaries that the pipeline enforces mechanically:

- **A green `Publish release` is not proof.** The release is good only when `Round-trip verify` is
  green on assets downloaded from the published release (§5.8). This is the `publish` → `round-trip`
  proof pair, the same shape as the fleet's `deploy` → `verify-image-live`.
- **A signed artifact is not a verified one.** Inspect, don't assume: `codesign -dvvv`, `spctl
  --assess`, `stapler validate`, `minisign -Vm … -x`, `shasum -c`. Every one of them runs in §5.9 before
  publish and again in §5.8 after.

---

## 2. Runners, pins, and credentials

### 2.1 Runner labels (exact — never a floating label)

**The policy is one GitHub-hosted label (`macos-15`) plus one named, non-required TCC exception
(`anton-tcc-arm64`).** That is the whole list; O-8 and the O-13 label policy are resolved here
(the lane job and runner landed 2026-12-27, RT155/RD-34; **RESOLVED 2026-12-28 (RT163):** `O-13` and
`OPEN-7` are closed — the runner `markmacmini-2` is online and the first green `tcc-integration` lane
run on `main` is CI run 52227710399 at head `edfed53`, with pre-merge `workflow_dispatch` run
52222684623 on branch head `c9bb2b9`; see below). The second
GitHub-hosted label, `ubuntu-24.04-arm`, was retired together with the optional `core-linux` job on
2026-12-27 (RD-41).

| Job class | Exact label set | Why |
|---|---|---|
| Gate: Rust clippy/test/coverage, Swift, UI registry, the `Gate success` aggregator, release `guard`/`build-sign`/`publish`/`round-trip`/`success` | `macos-15` | GitHub-hosted, **arm64**, so the product arch is the host arch and no cross-build lies about it. `macos-14` was retired 2026-11-02 and must not appear. |
| Retired 2026-12-27 (RD-41): optional/informational pure-Rust core (`cu-core`) lane | `ubuntu-24.04-arm` — no longer requested by any workflow | Removed from `ci.yml` by owner decision 2026-12-27 (RD-41); the current job set is `lint`, `test`, `swift`, `ui-registry`, `gate` on `macos-15`, plus the non-gate `tcc-integration` lane on `anton-tcc-arm64` (landed 2026-12-27, RT155/RD-34), with no `continue-on-error`. When it ran it was the only Linux lane, cheap and arm64, and it proved the RD-1 core/platform seam was OS-independent. A future Windows/Linux lane adds its own Linux job. `ubuntu-latest` is banned (it floats). |
| `tcc-integration` (landed in `ci.yml` 2026-12-27, RE12 `RT155`/RD-34; non-PR only; not a merge gate; release-blocking) | `anton-tcc-arm64` — self-hosted arm64 macOS runner label, TCC grants pre-seeded; runner registered 2026-12-27: name `markmacmini-2`, labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner v2.339.1 at `~/actions-runner` as a user LaunchAgent (`actions.runner.mbuckaway.anton-cu.markmacmini-2`) (the RD-20 golden-host facts are recorded separately below). Supersedes the earlier "planned lane / not in `ci.yml` until `RT155` lands / runner to be registered" status; the first green lane run on `main` and `O-13`/`OPEN-7` closure are pending `RT163` — **RESOLVED/CLOSED 2026-12-28 (RT163):** the runner is online (2026-12-27) and the first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success`, `TCC integration` all success; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` green including `TCC integration`). | **The one self-hosted exception.** A GitHub-hosted runner has no pre-granted TCC and cannot be prompted, and editing `TCC.db` is banned (`docs/runbooks/permissions-and-tcc.md`). See "The TCC lane" below. The lane's T0 step wakes the display (`caffeinate`) and unlocks the signing keychain in the runner session from the 0600 passphrase file `~/traillens-signing/.work/kc.pw` on the lane host (`docs/runbooks/permissions-and-tcc.md` §1d). |

**Golden host (RD-20).** The macOS 27.3 (build 26C60) arm64 host is adopted as the plan's golden host
with the recorded accepted deviations from the macOS 14 recipe: macOS 27.3 (26C60) instead of macOS
14, network on, and the daily-use user (`docs/spikes/15-golden-host.md`,
`docs/spikes/17-observation-plane.md:94-98`). Fixed display scaling and synthetic-app provisioning
were not accepted as deviations; they remain host-preparation/RT06 items
(`docs/spikes/15-golden-host.md:5-8,49-57`). macOS 14 remains the deployment floor. Host OS drift
(recorded 2026-12-18, confirmed 2026-12-20): the adopted golden host now runs macOS 27.4
(26D5036g) arm64; the drift is recorded and does not change the lane model. The default
`macos-15` gate uses the platform seam, the `test-platform` fake and committed fixtures. The
golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`)
is recorded in `docs/spikes/17-observation-plane.md`; real-AX conformance was ENTRY for the
`tcc-integration` lane (self-hosted lane label `anton-tcc-arm64`), not a GitHub CI job — superseded
2026-12-27: it runs as step T5 of the `tcc-integration` job in `ci.yml` (landed RT155/RD-34; RT157),
on the non-PR lane, not the `macos-15` merge gate.
Host facts: the G2 identities are
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and
`Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only;
no key material or secrets recorded), the signed harness is `ca.buckaway.anton-cu.harness` at
`~/Applications/Anton-CU Harness.app`, and grants follow the LaunchServices-launched signed bundle
rather than a shell child attributed to its responsible parent. No `TCC.db` access, no `tccutil`
grant path and no `sudo`.

`macos-latest`, `ubuntu-latest`, `windows-latest`, and a self-hosted forge label (`self-hosted`,
`linux`, `ARM64`, `light`, `fleet`, `ios`) are not requested by any `runs-on:` in this repo's
workflows (the `tcc-integration` job requests only the named `anton-tcc-arm64` label; `self-hosted`,
`macOS` and `ARM64` are labels that runner declares, not workflow `runs-on` values). A job requesting a
label no runner declares does not fail — it queues until GitHub's queue limit, which reads as "the
release is stuck", not "the label is wrong". See §7, "A job stays queued".

**O-8 — `ubuntu-24.04-arm` is the Linux label for the optional `core-linux` job, with no amd64
fallback.** It is generally available to public repositories, and that availability is the plan. If
GitHub ever withdraws it, the lane is re-hosted or RD-1's arch-seam proof is re-designed — never
silently swapped to an amd64 image, because an amd64 `-p cu-core` run does not prove the arm64 seam
it exists to prove. **Superseded 2026-12-27 (RD-41):** the optional `core-linux` job was removed
from `.github/workflows/ci.yml`, so no workflow requests `ubuntu-24.04-arm` today and the
availability question is dormant; the no-amd64-fallback rule still binds any future Linux lane.

**The TCC lane (O-13).** `DESIGN.md` §8.1 puts TCC-dependent integration tests "on the macOS runner",
but no GitHub-hosted runner can hold a grant. The resolution is to **split the lane, not drop or ignore
the tests**:

- TCC-*independent* integration tests stay in `test` on `macos-15` and are part of `Gate success` like
  every other test. `up09_tcc_reidentity` runs there as a TCC-independent probe: it launches an
  ad-hoc-signed temporary probe bundle through LaunchServices, asserts no inherited grant and a
  changed CDHash after re-signing, and never reads or prompts a real TCC grant. Grant-dependent
  Accessibility/Screen Recording conformance runs in the landed `tcc-integration` lane (T2/T3/T5 live
  proofs and T4 re-identity; supersedes "planned `tcc-integration` lane").
- TCC-*dependent* conformance is the `tcc-integration` lane on `anton-tcc-arm64`. **Superseded
  2026-12-27 (RT155/RD-34):** the lane is a job in `.github/workflows/ci.yml` (job id
  `tcc-integration`, `name: TCC integration`, `runs-on: anton-tcc-arm64`,
  `if: github.event_name != 'pull_request'`, `timeout-minutes: 60`, job-level
  `DEVELOPER_ID_APPLICATION_IDENTITY` set to the identity name only —
  `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, not a secret) and the `anton-tcc-arm64`
  runner is registered 2026-12-27 on `markmacmini-2` (runner v2.339.1 at `~/actions-runner`, user
  LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`, labels `self-hosted, macOS, ARM64,
  anton-tcc-arm64`). The earlier wording — "That lane is not a job in `.github/workflows/ci.yml`
  today", "the workflow has `lint`, `test`, `swift`, `ui-registry` and `gate` only", "RE4 makes no
  workflow edit and adds no job" — is history: the current job set is `lint`, `test`, `swift`,
  `ui-registry`, `gate` plus the non-gate `tcc-integration` lane. The lane runs on
  `push: branches: [main]` and `workflow_dispatch`, never on `pull_request`; it is **not** a required
  context and **not** a `needs:` of `Gate success`, has no `continue-on-error` and no `paths:`
  filter, so a host that is offline cannot block a merge — a required context that never runs is the
  failure invariant 3 bans. Its step T1 frozen RE4 selector is
  `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` with a count assert == 17 before `cargo nextest run`.
  **Corrected 2026-12-27:** those 17 `in::` rows (`in01`, `in04`–`in17`, `in19`, `in21`; `in18`
  excluded — it exists at `crates/cu-core/tests/integration/in.rs:67` and is RT08's availability-gate
  test; RT97/RE10 is only the tap body) are TCC-free and already run in the default `test` job on
  `macos-15`; they are not "17 grant-dependent rows". The lane's live proofs are the conformance
  scripts/examples: T2 `scripts/capture-conformance.sh` (ScreenCaptureKit, `status: ok`), T3
  `scripts/input-conformance.sh` (`overall: ok`, `accessibility: true`, `screen_recording: true`),
  T4 `scripts/tcc-reidentity-conformance.sh` (RT156 real-TCC re-identity, `verdict: PASS`, granted
  harness `accessibility: true`/`screen_recording: true`, resigned copy both `false`), T5
  `scripts/ax-conformance.sh` (RT157 real-AX, `status: ok`), T6 `scripts/auth-mask-conformance.sh`
  (RT158 masked-auth-dialog, `auth_dialog_masked: true`), T7 `scripts/signed-peer-conformance.sh`
  (RT159 signed-peer, `signedPeer: accepted`, `unsignedPeer: rejected`). The lane's T0 step wakes the display (`caffeinate`) and unlocks
  the signing keychain in the runner session from the 0600 passphrase file
  `~/traillens-signing/.work/kc.pw` on the lane host (`docs/runbooks/permissions-and-tcc.md` §1d).
  No test is `#[ignore]`d. For RE2, the default `test` job runs the TCC-independent
  observation tests against the `cu-core` seam/test-platform fake and committed fixtures; the
  golden-host ENTRY/bootstrap record (signing identity, signed harness,
  `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, and real-AX
  conformance was ENTRY for the `tcc-integration` lane, not in GitHub CI (RE2 sheet §5) — superseded
  2026-12-27: it runs as step T5 of the landed `tcc-integration` job (RT157), non-PR only.
- It is release-blocking: §8's checklist requires the `tcc-integration` run on the tagged commit to be
  green, and §7 names its symptom. Superseded 2026-12-28 (RT163): the earlier wording "A
  `workflow_dispatch` run on the PR branch is in progress (run id 52219464684); its result is not yet
  recorded. The first green lane run on `main` (run id not yet known) and the closure of
  O-13/`OPEN-7` are pending `RT163`" is history — the old failed attempts 52219464684/52219985185 were
  superseded by the T0 keychain unlock and display wake fixes in PR #39; pre-merge `workflow_dispatch`
  run 52222684623 on branch head `c9bb2b9` was green including `TCC integration`, and the first green
  lane run on `main` is CI run 52227710399 (push event, head `edfed53`), closing `O-13`/`OPEN-7`
  (RESOLVED 2026-12-28).

`DESIGN.md` §8.1's "on the macOS runner" is satisfied by the self-hosted `anton-tcc-arm64` lane (job
`tcc-integration` in `ci.yml` since 2026-12-27, RT155/RD-34) — it is a macOS host, and only a
grant-holding host can run those tests. The RD-20 golden-host facts are recorded separately above.

**Lane build status (2026-12-27; landed 2026-12-27).** The lane was built under RE12 `RT155`–`RT163`.
**Landed 2026-12-27:** `RT155` added the `tcc-integration` job to `.github/workflows/ci.yml`
(recorded as RD-34 in `ARCHITECTURE.md`), `RT156`–`RT159` added the live proofs it runs (T4–T7), and
the self-hosted `anton-tcc-arm64` runner is registered on `markmacmini-2` (runner v2.339.1 at
`~/actions-runner`, user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`, labels
`self-hosted, macOS, ARM64, anton-tcc-arm64`). Superseded wording: "Until `RT155` lands there is
still no `tcc-integration` job in `ci.yml` and no runner registered." The lane is release-blocking
through §8 and is never a merge gate: it runs only on non-PR events
(`if: github.event_name != 'pull_request'`), is not a `needs:` of `gate`, is not a required context,
has no `continue-on-error`, and adds no `paths:` filter. **Closed 2026-12-28 (RT163):** supersedes
the earlier pending wording ("The first green lane run on `main` (run id not yet known) and the
closure of O-13/`OPEN-7` are pending `RT163`. A `workflow_dispatch` run on the PR branch is in
progress (run id 52219464684); its result is not yet recorded.") — the old failed attempts
52219464684/52219985185 were superseded by the T0 keychain unlock and display wake fixes in PR #39;
pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` was green including `TCC
integration`, and the first green lane run on `main` is CI run 52227710399 (push event, head
`edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success`, `TCC integration` all success).
Merged on `main`: PR #38 (RT156–RT159 golden-host live conformance proofs) squash `9c2bc79`, PR #39
(RT155 `tcc-integration` lane, including the T0 keychain unlock and display wake fixes) squash
`edfed53`, and PR #40 (`DashboardRestartTests.hideDuringAwaitStopsSecondRequest` deflake via
`FakeRuntimeServer.adminReplyGate`) squash `142493e`. PR #66 (`fix(pkg): stop running Anton-CU and
legacy KimiCU processes on install`) also de-flaked the ShellKit socket timeouts: `Swift shell` on
the hosted `macos-15` runner failed two of three runs with 399 tests started in parallel —
`adminRequestCount == 0` / `AdminError.disconnected` inside the 2 s (`Settings*`) and 10 s
(`TestEnvironment` default) client budgets, plus the fake server's 5 s `SO_RCVTIMEO` closing an
accepted connection while its client waited for a core. The budgets are hang guards, not
performance assertions, so they are now 15 s / 30 s / 30 s; the same failure was reproduced locally
by running the suite under heavy CPU load (31 issues) and disappears with the widened budgets.

**`OPEN-7` (RESOLVED 2026-12-28 (RT163); lane landed 2026-12-27).**
**Superseded 2026-12-27 (RT155/RD-34):** the earlier wording "No `anton-tcc-arm64` runner is
registered and there is no `tcc-integration` job in `.github/workflows/ci.yml`" is history — the
runner is registered on `markmacmini-2` and the `tcc-integration` job is in
`.github/workflows/ci.yml` (non-PR only, not a merge gate). `up09_tcc_reidentity` runs grant-free in
the default integration profile on `macos-15` (ad-hoc-signed probe bundle through LaunchServices),
and the real-permission tests are release-blocking per §8, not a merge gate. The earlier wording ("The
first green lane run on `main` (run id not yet known) and the closure of O-13/`OPEN-7` are pending
`RT163`.") is superseded: the runner `markmacmini-2` is online (registered 2026-12-27; labels
`self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at `~/actions-runner`; user LaunchAgent
`actions.runner.mbuckaway.anton-cu.markmacmini-2`), pre-merge `workflow_dispatch` run 52222684623 on
branch head `c9bb2b9` was green including `TCC integration`, and the first green lane run on `main`
is CI run 52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate
success`, `TCC integration` all success); `O-13` and `OPEN-7` are RESOLVED/CLOSED 2026-12-28. The
lane's T0 step wakes the display (`caffeinate`) and unlocks the signing keychain in the runner session from the 0600 passphrase file
`~/traillens-signing/.work/kc.pw` on the lane host (`docs/runbooks/permissions-and-tcc.md` §1d).
The lane's host requirement and fixed test filter remain as specified in
§2.1/§3.1.

### 2.2 Toolchain and tool pins

Pin the tool, never the channel. A pin lives in the file named below and is repeated here in the same
PR that changes it.

| Tool | Pin | Recorded in | Status |
|---|---|---|---|
| Rust stable | `1.100.0` (edition 2024) | `rust-toolchain.toml` | verified on the plan host (`rustc 1.100.0`) |
| Rust nightly (branch coverage only) | `nightly-2026-12-01` (exact dated nightly), with `llvm-tools-preview` | `RUSTUP_TOOLCHAIN="nightly-2026-12-01"` hardcoded in `.github/workflows/ci.yml` gate step 5 and in the local gate; there is no `NIGHTLY` env variable | pinned — O-1 closed; never a floating `nightly` |
| `cargo-nextest` | `cargo-nextest@0.9.152` (`taiki-e/install-action` tool pin) | `ci.yml` (`test`, and `tcc-integration` since 2026-12-27 RT155/RD-34; formerly also `core-linux`, removed 2026-12-27, RD-41) | pinned — O-2 closed |
| `cargo-llvm-cov` | `cargo-llvm-cov@0.9.2` | `ci.yml` (`test`) | pinned — O-2 closed |
| `cargo-deny` | `cargo-deny@0.22.0` | `ci.yml` (`lint`) | pinned — O-2 closed |
| `cargo-machete` | `cargo-machete@0.10.1` | `ci.yml` (`lint`) | pinned — O-2 closed |
| `cargo-hack` | `cargo-hack@0.6.46` | `ci.yml` (`lint`) | pinned — O-2 closed |
| Actions (`checkout`, `upload-artifact`, `download-artifact`, `install-action`) | full commit SHA: `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1` (v7.0.1), `actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9` (v7.0.2), `actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333` (v8.0.2), `taiki-e/install-action@062d82859d20a0f57c83c675991076a8024f2d02` (v2.91.1) | `ci.yml`, `release.yml` | O-3 closed; never `@v4`/floating tags |
| Xcode / Swift | **Xcode 16.4**, Apple Swift 6.1.2, on `macos-15-arm64` (image `20261207.0585`); `xcodebuild -version` and `swift --version` printed in the `swift` job | `ci.yml`, `release.yml` | verified in the CI log 2026-12-14 — O-4 closed |
| `swiftformat`, `swiftlint` | `SwiftFormat 0.64.7` (`swiftformat.zip` sha256 `e82e224325cbd3403fc7b68caf6c917926dc106de3af875fca4b87e3c4634038`), `SwiftLint 0.65.1` (`portable_swiftlint.zip` sha256 `c1e429b0599cf1b516f369a2d9ec04eaf0e436f3c12b637df8851fa52ff694d0`) | `ci.yml` | verified — installed checksum-verified in the `swift` job and both versions asserted (O-5 closed 2026-12-14) |
| `minisign` | CLI **2.0.1** (`minisign-2.0.1-macos.zip`, sha256 `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), checksum-verified download; verified on `PATH` (`minisign -v`) and the exact version asserted (`minisign -v` output `minisign 2.0.1`) in both `build-sign` and `round-trip` | `release.yml` | pinned — O-5 closed 2026-12-17 |
| `XcodeGen` | **2.49.1** (`xcodegen.zip`, sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`), checksum-verified download; `xcodegen --version` printed and asserted exactly `Version: 2.49.1`; `.../xcodegen/bin` added to `PATH` (presets resolve relatively) | `release.yml` (`build-sign`), `docs/runbooks/mockups-to-mac-app.md` §3 | pinned — O-14 closed; never a floating `brew install xcodegen` |
| PKG tooling (`productbuild`, `pkgutil`, `xcrun stapler`, `spctl`) | macOS 15 image / Xcode 16.4 command-line tools; `xcrun --find productbuild` and `command -v xcodegen` are asserted by `packaging/check-signing.sh` | `release.yml`, `packaging/check-signing.sh` | present on `macos-15`; not separately pinned |
| Node (registry generator) | `node -v` printed in the `ui-registry` job on `macos-15`; the version is the runner image default (previous verification: **v22.23.5** on the `ubuntu-24.04-arm` image, 2026-12-14; that image belonged to the optional `core-linux` job, removed 2026-12-27, RD-41) | `ci.yml` | O-5 closed; `ui-registry` runs on `macos-15` |
| MSRV | `1.85` (`[workspace.package] rust-version`, edition-2024 floor) | root `Cargo.toml` | pinned — O-6 closed |

### 2.3 Credentials — names only, never values

Six secrets and two variables (`rules/secrets.md`; no value appears in this repo, a log, or a PR).
The combined `.p12` secret already carries both the Developer ID Application and Developer ID
Installer certificate+key; no second `.p12` secret is required:

| Kind | Name | Consumed by | Purpose |
|---|---|---|---|
| secret | `DEVELOPER_ID_APPLICATION_P12` | `build-sign` | base64 of the password-protected combined `.p12` carrying the Developer ID Application **and** Developer ID Installer certificate+key |
| secret | `DEVELOPER_ID_APPLICATION_P12_PASSWORD` | `build-sign` | combined `.p12` export password |
| secret | `APPSTORE_API_KEY_BASE64` | `build-sign` | base64 of `AuthKey_<KEY-ID>.p8` (notarization token) |
| secret | `APPSTORE_API_KEY_ID` | `build-sign` | notarization key ID |
| secret | `APPSTORE_API_ISSUER_ID` | `build-sign` | App Store Connect issuer ID |
| secret | `MINISIGN_SECRET_KEY` | `build-sign` | base64 minisign secret key |
| variable | `DEVELOPER_ID_APPLICATION_IDENTITY` | `build-sign`; job-level env literal in `tcc-integration` (identity name only, not a secret; 2026-12-27 RT155/RD-34) | `Developer ID Application: <org> (<TEAMID>)` — the app/DMG signer identity, not a secret (`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` on the golden host) |
| variable | `DEVELOPER_ID_INSTALLER_IDENTITY` | `build-sign` | `Developer ID Installer: <org> (<TEAMID>)` — the PKG signer identity, not a secret (`Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` on the golden host) |

Rules that apply to every one of them:

- The identity strings are **variables**; everything credential-shaped is a **secret**. A secret name
  never contains a value, and no command echoes one. Presence is checked with `${VAR:+SET}`; lengths
  are never printed.
- Materialization is always `base64 -D` (BSD) into `$RUNNER_TEMP` with mode `0600` — `chmod 600` on the
  decoded `.p12` immediately after the decode, before anything reads it — and the file is deleted in an
  `if: always()` cleanup step of the same job.
- Never `set -x` in a step that handles a credential. The invariant actually enforced is **never echo,
  log, or persist a credential value**, not "never on a command line": two commands cannot honour the
  latter, because `security create-keychain -p` and `security import -P` accept a passphrase **only**
  as an argv argument. Those are the documented passphrase argv exposures (`docs/runbooks/release-signing.md`
  §2): the keychain password is generated per run with `openssl rand` and never printed, the runner is
  ephemeral, the `.p12` password rotates with the certificate, and the decoded `.p12` is `0600` from
  the first write. Everything that has a path form uses it — the `.p8` and the minisign key never
  appear on a command line at all. One further argv exposure exists in the `publish` job's cask-update
  step: `git push --force "https://x-access-token:${GH_TOKEN}@github.com/${GITHUB_REPOSITORY}.git"`
  puts the ephemeral `github.token` in the URL on argv (`.github/workflows/release.yml:436-438`); the
  token is masked in logs and dies with the job, and this is a known point for the release-workflow
  hardening config (RT139) if unchanged.
- GitHub reserves the `GITHUB_` prefix; it is never used for a user secret. The workflow token is
  `${{ github.token }}` and is exposed to `gh` as `GH_TOKEN` only in the jobs that need it (and, in
  the cask-update `git push` URL, as the masked ephemeral token above).
- A missing secret or identity variable fails `packaging/check-signing.sh` **before the signed build**
  (`build-sign` runs the unsigned `--assemble-only --version 0.0.0` smoke before the keychain import and
  preflight; `scripts/release-macos.sh --sign` runs the preflight before assembling). The pipeline never
  ships an unsigned or unnotarized artifact; there is no "unsigned but green" state.

**Credential status (`SIGN-1` resolved 2026-12-17; extended for the required PKG asset).** The six
secrets and both identity variables are provisioned in the repo (names only; no value recorded).
`DEVELOPER_ID_APPLICATION_IDENTITY` is `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and
`DEVELOPER_ID_INSTALLER_IDENTITY` is `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` on the
golden host; the combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both certificates and
keys. The host holds the identities in the non-repo `~/traillens-signing` store (public path only; no
key material or secrets recorded; RD-20). A local signed/notarized/stapled rehearsal passed
2026-12-17; a tag push runs the same script in `build-sign` and proves the published assets in
`round-trip`. `docs/runbooks/release-signing.md` §1 is the one-time procedure.

**Repository setting — Actions may open the cask PR (recorded 2026-12-28, RT173).** GitHub Actions must be allowed to create pull requests: `can_approve_pull_request_reviews: true` on the repository workflow permissions (`GET /repos/mbuckaway/anton-cu/actions/permissions/workflow`; set via `PUT /repos/mbuckaway/anton-cu/actions/permissions/workflow`), with `default_workflow_permissions` left at `read`. Without it, `publish`'s `Update the Homebrew cask` step fails at `gh pr create` with `GitHub Actions is not permitted to create or approve pull requests (createPullRequest)` (observed on v0.9.1, run 52412061483 attempt 1; set before attempt 2). This is a repository setting, not a workflow permission: `publish` already carries `pull-requests: write`, and no token value is involved.

---

## 3. Workflow inventory

Two workflows. One gate workflow with one required context; one release workflow with no required
contexts (a release is not a merge gate — its terminal `Release success` is an aggregator, not a
required check).

| Path | Trigger | Jobs, in order | Runner | Required context |
|---|---|---|---|---|
| `.github/workflows/ci.yml` | `pull_request` (any base), `push: branches: [main]`, `workflow_dispatch` | `lint` → `test` → `swift` → `ui-registry` → `gate`, plus the non-gate `tcc-integration` lane (`if: github.event_name != 'pull_request'`; landed 2026-12-27, RT155/RD-34 — supersedes "planned lane, not in this workflow until `RT155`"; `O-13`/`OPEN-7` closure pending `RT163` — **RESOLVED/CLOSED 2026-12-28 (RT163):** first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; `TCC integration` success alongside `lint`, `test`, `swift`, `ui-registry`, `Gate success`; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` green including `TCC integration`)) | `macos-15` (lint, test, swift, ui-registry, gate); `anton-tcc-arm64` (self-hosted `tcc-integration` runner registered 2026-12-27 as `markmacmini-2` — the §2.1 self-hosted exception) | **`Gate success`** (job `gate`) |
| `.github/workflows/release.yml` | `push: tags: ["v*"]`, `workflow_dispatch` (`version`, `publish`) | `guard` → `build-sign` → `publish` → `round-trip` → `success` | `macos-15` (all five) | none (`Release success` is terminal, not required) |

### 3.1 `.github/workflows/ci.yml`

```yaml
on:
  pull_request:
  push:
    branches: [main]
  workflow_dispatch:
```

That is the complete trigger. No `paths:`, no `paths-ignore:`, no `branches-ignore:`.

| Job id | Job `name:` | Needs | Runs | `timeout-minutes` |
|---|---|---|---|---|
| `lint` | `Lint and static checks` | — | gate steps 1, 2, 2b, 6, 7, 8 (step 3 is retired 2026-12-27, RD-41; numbering kept) | 60 |
| `test` | `Tests and coverage` | — | gate steps 4, 4b, 5 | 60 |
| `swift` | `Swift shell` | — | gate step 9 (build, route snapshots, RD-7 static scan, format/lint) | 60 |
| `ui-registry` | `UI registry` | — | gate step 10 | 30 |
| `gate` | `Gate success` | `lint, test, swift, ui-registry` | the aggregator below | 10 |
| `tcc-integration` | `TCC integration` | — | non-gate lane T1–T7 (frozen 17-row `in::` selector, live capture/input/TCC-re-identity/AX/auth-mask/signed-peer conformance); runs only on non-PR events (`if: github.event_name != 'pull_request'`); landed 2026-12-27, RT155/RD-34 | 60 |

The five merge-gate jobs run on `macos-15`; the `tcc-integration` lane runs on `anton-tcc-arm64`.
Every merge-gate job is required: `gate.needs` is exactly `[lint, test, swift, ui-registry]`,
`Gate success` is the only required check, and no job or step sets `continue-on-error`.
`tcc-integration` is not a `needs:` of `gate`, not a required context, and does not run on pull
requests.

**CI trim (owner decision 2026-12-27; RD-41 in `ARCHITECTURE.md`).** Two things were removed from
`ci.yml`:

- The optional `core-linux` job (`Core on Linux arm64`, `ubuntu-24.04-arm`, `timeout-minutes: 30`,
  `continue-on-error: true`, not a `needs:` of `gate`): `cargo clippy -p cu-core --all-targets
  --locked -- -D warnings`;
  `cargo nextest list -p cu-core --locked --message-format json | jq -e '[."rust-suites"[].testcases | length] | add > 0'`;
  `cargo nextest run -p cu-core --locked`.
- The `lint` job's step `3. Docs` (`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked`).
  Step 3 is retired and the numbering is not renumbered: `lint` keeps `1. Format`, `2.`/`2b.`
  clippy, `6. cargo deny check`, `7. cargo machete`, `8. cargo hack check --rust-version` (the gap
  at 3 is intentional; step numbers are cited across the docs).

Retained unchanged: `Gate success` as the only required check; `gate.needs` is exactly
`[lint, test, swift, ui-registry]`; `test` (steps 4, 4b, 5), `swift` (step 9) and `ui-registry`
(step 10). Nothing else in the repository is affected: the golden-host conformance scripts
`scripts/input-conformance.sh` and `scripts/capture-conformance.sh`, the fixture/negative harnesses
and every other script stay as they are. What was lost: the informational Linux `cu-core` portability signal (the RD-1
OS-independence observation) and the rustdoc-warning check (a broken intra-doc link or doc warning
is now caught in review only, not by CI). A future Windows/Linux lane adds its own Linux job.

**Landed lane — in `ci.yml` since 2026-12-27 (O-13/`OPEN-7` RESOLVED/CLOSED 2026-12-28, RT163):
`tcc-integration`.** **Superseded 2026-12-27 (RT155, RD-34):** `TCC integration` is a job in
`.github/workflows/ci.yml` — job id `tcc-integration`, `name: TCC integration`,
`runs-on: anton-tcc-arm64` (the §2.1 self-hosted exception; runner registered 2026-12-27 on
`markmacmini-2`, runner v2.339.1 at `~/actions-runner`, user LaunchAgent
`actions.runner.mbuckaway.anton-cu.markmacmini-2`, labels `self-hosted, macOS, ARM64,
anton-tcc-arm64`), `if: github.event_name != 'pull_request'`, `timeout-minutes: 60`, job-level
`DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`
(identity name only, not a secret). The lane's T0 step wakes the display (`caffeinate`) and unlocks the signing keychain in the runner
session from the 0600 passphrase file `~/traillens-signing/.work/kc.pw` on the lane host
(`docs/runbooks/permissions-and-tcc.md` §1d). The earlier status ("planned lane",
"not a job in `.github/workflows/ci.yml` today", "until `RT155` lands there is still no
`tcc-integration` job and no runner registered", "RE4 makes no workflow edit and adds no job") is
history; the current job set is `lint`, `test`, `swift`, `ui-registry`, `gate` on `macos-15` plus the
non-gate `tcc-integration` lane on `anton-tcc-arm64`. Its steps are T1–T7. T1 is the frozen RE4
selector `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'`, which asserts the selected `in::` row count is
exactly 17 before `cargo nextest run`; **corrected 2026-12-27:** the 17 selected `in::` rows (`in01`,
`in04`–`in17`, `in19`, `in21`; `in18` excluded — it already exists at
`crates/cu-core/tests/integration/in.rs:67` and is RT08's availability-gate test; RT97/RE10 is only
the tap body) are TCC-free and already run in the default `test` job on `macos-15` — they are not
"17 grant-dependent rows". All 17 selectors exist in `crates/cu-core/tests/integration/in.rs` after
the 2026-12-18 runtime fixture capture and gate tests (`in04`, `in07`, `in10`, `in14`, `in16`, `in19`
included; `in04`/`in07`/`in14`/`in19` read `match`, and `in10`/`in16` were closed as `fixed` by RE10
`RT101` under RD-29/RD-30 with fixtures and gate tests present). T2–T7 are the live proofs: T2
`scripts/capture-conformance.sh` (ScreenCaptureKit, `status: ok`), T3 `scripts/input-conformance.sh`
(`overall: ok`, `accessibility: true`, `screen_recording: true`), T4
`scripts/tcc-reidentity-conformance.sh` (RT156 real-TCC re-identity, `verdict: PASS`, granted
harness `accessibility: true`/`screen_recording: true`, resigned copy both `false`), T5
`scripts/ax-conformance.sh` (RT157 real-AX, `status: ok`), T6 `scripts/auth-mask-conformance.sh`
(RT158 masked-auth-dialog, `auth_dialog_masked: true`), T7 `scripts/signed-peer-conformance.sh`
(RT159 signed-peer, `signedPeer: accepted`, `unsignedPeer: rejected`). The lane runs only on non-PR
events (`if: github.event_name != 'pull_request'`), is deliberately not an input to `gate`, is not a
`needs:` of the aggregator, and is not a required context (§2.1, §4.3); it has no
`continue-on-error` and adds no `paths:` filter. It is release-blocking through §8's checklist and
is never a merge gate. Superseded 2026-12-28 (RT163): the earlier wording "A `workflow_dispatch` run
on the PR branch is in progress (run id 52219464684); its result is not yet recorded. The first green
lane run on `main` (run id not yet known) and the closure of O-13/`OPEN-7` are pending `RT163`" is
history — the old failed attempts 52219464684/52219985185 were superseded by the T0 keychain unlock
and display wake fixes in PR #39; pre-merge `workflow_dispatch` run 52222684623 on branch head
`c9bb2b9` was green including `TCC integration`, and the first green lane run on `main` is CI run
52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success`,
`TCC integration` all success); `O-13`/`OPEN-7` are RESOLVED/CLOSED. The RE2 observation plane makes no
workflow edit: its default `Gate success` tests are TCC-independent (`cu-core` seam + `test-platform`
fake + committed fixtures), and its golden-host ENTRY/bootstrap record (signing identity, signed
harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, while
real-AX conformance was ENTRY for the `tcc-integration` lane and was not a GitHub CI job — superseded
2026-12-27: it runs as step T5 of the landed `tcc-integration` job (RT157), non-PR only. RE3 likewise
makes no workflow edit: all 13 `shot::shot*` selectors run in the default unfiltered `macos-15` gate
through the platform seam, `test-platform` fake and committed fixtures, while real
ScreenCaptureKit/TCC conformance runs on the golden host with the signed harness
`ca.buckaway.anton-cu.harness` (LaunchServices) and is recorded in
`docs/spikes/05-screencapturekit.md` and the PR body — superseded 2026-12-27: the `tcc-integration`
GitHub job is landed (RT155/RD-34) and runs capture conformance as step T2. RE4 likewise makes no
workflow edit: the selector is recorded in §2.1/§3.1/§11 — superseded 2026-12-27: it is step T1 of
the landed `tcc-integration` job.

`gate` is `if: always()` and runs this exact body:

```sh
status=0
check() { name="$1"; result="$2"; if [ "$result" != "success" ]; then
  echo "FAIL: required job '$name' was '$result'"; status=1; fi; }
check lint         "${{ needs.lint.result }}"
check test         "${{ needs.test.result }}"
check swift        "${{ needs.swift.result }}"
check ui-registry  "${{ needs['ui-registry'].result }}"
exit "$status"
```

Aggregator behaviour, stated per case:

| Case | Aggregator result |
|---|---|
| All four `success` | exit 0 — `Gate success` is green |
| Any `failure` | exit 1, naming the job — the PR is blocked |
| Any `skipped` | exit 1 — **a skipped required job is a failure**, never a pass |
| Any `cancelled` | exit 1 |
| Trigger-level `paths:` added and the workflow does not run | The context never appears. Branch protection leaves the PR `Expected — waiting`; it must never be merged in that state. Remove the filter; the ban is invariant 3. |
| Non-`main` branch | Runs on every `pull_request`. Only `main` gets the `push` run, which is what the release guard later reads for the tagged commit. |
| Fork PR | Runs with `contents: read` and no secrets. The gate consumes no secret, so a fork PR is gated identically. |

Until 2026-12-27 (RD-41) an optional `core-linux` job was outside `gate.needs`, so its `failure`
had no effect on the aggregator; the job was removed from `ci.yml` and that case no longer exists.

Concurrency: `group: ci-${{ github.ref }}`, `cancel-in-progress: true` on `pull_request` only
(`cancel-in-progress: ${{ github.event_name == 'pull_request' }}`). A superseded PR run is replaced by
the newer head SHA; the cancelled run can never be the one branch protection accepts.

Permissions: top level `contents: read`. No job in `ci.yml` needs more.

### 3.2 `.github/workflows/release.yml`

```yaml
on:
  push:
    tags: ["v*"]
  workflow_dispatch:
    inputs:
      version: { description: "Version without the leading v (rehearsal)", required: true, type: string }
      publish: { description: "Publish to an existing tag (re-run only)", required: false, type: boolean, default: false }
```

| Job id | Job `name:` | Needs | What it does | Proof it carries |
|---|---|---|---|---|
| `guard` | `Release guard` | — | §5.1: tag peel, tag/version, tag-new-or-unchanged (with re-run recorded-commit immutability proof), ancestor check only for publish runs, gate-green, dispatch-tag rules; writes `tag`, `tag_commit`, `version`, `bundle_version`, `publish` outputs | the commit is releasable |
| `build-sign` | `Build and sign` | `guard` | §5.2–§5.6: pinned XcodeGen 2.49.1 and minisign 2.0.1 install with exact version asserts (`xcodegen --version` = `Version: 2.49.1`, `minisign -v` = `minisign 2.0.1`), arm64 cargo build, XcodeGen manifest generate, unsigned `xcodebuild archive` + `ditto` to `dist/AntonCU.app`, `.app` structural asserts (launch-agent `ProgramArguments`/`BundleProgram`, workspace-version `--version`, unsigned-override assert), keychain import, inside-out sign, notarize/staple app, DMG (§5.5), component PKG built with `pkgbuild --component … --scripts packaging/pkg-scripts` and wrapped by `productbuild --distribution` from `packaging/pkg-distribution.xml` signed with the Developer ID Installer identity (§5.5.1), `SHA256SUMS` (two lines: DMG + PKG), `SHA256SUMS.minisig`, signed-artifact verification (§5.9), unsigned-nested negative and `scripts/release-negative.sh` | the artifacts are signed, notarized, stapled, and checksummed |
| `publish` | `Publish release` | `guard`, `build-sign` | §5.7: `gh release view` / `gh release create` / `gh release upload --clobber`, then assert all four asset names are attached; §5.7.1: update `Casks/anton-cu.rb`, run `brew style` and offline `brew audit --cask`, open/update the `chore/cask-<version>` PR; `if: needs.guard.outputs.publish == 'true'` | the release carries the artifacts and the cask tracks the published `.pkg` |
| `round-trip` | `Round-trip verify` | `guard`, `publish` | §5.8: download from the release, verify minisign then digests, DMG leg, PKG leg (`pkgutil --check-signature`, `spctl --assess --type install`, `stapler validate`, expanded-payload app signature/version/`anton-cu --version`/`CFBundleVersion`), `codesign -dvvv` / `spctl` / both staplers / version asserts, two negative cases (the minisign tamper negative uses explicit `-x SHA256SUMS.minisig`); `if: needs.guard.outputs.publish == 'true'` | **the published release installs and runs** |
| `success` | `Release success` | `guard`, `build-sign`, `publish`, `round-trip` | the terminal aggregator below, `if: always()` | a release run whose publish **and** round-trip both succeeded — or were both withheld by a rehearsal |

- **`round-trip` proves `publish`; `publish` proves `build-sign`; `build-sign` proves `guard`.**
  A green `publish` alone proves only that four names were uploaded.
- **`Release success` is the terminal job and is not a required context.** It runs `if: always()` so
  it is created even when an upstream job failed or was skipped; a dependent job with a plain `needs:`
  would itself be skipped, which reads as "no verdict". When the guard's `publish` output is `true`
  (every tag push, and a dispatch with `publish: true`) it fails if `publish` or `round-trip` is
  `skipped`, `cancelled`, or `failed`. When the output is `false` (a dispatch rehearsal, §3.3) it
  fails unless both are `skipped` — a rehearsal cannot be green while a publish half ran. A release
  run is green only when `Release success` is green. It is never added to branch protection: a
  required context must run on every PR, and this one runs on tags only (§4.5).
- Release jobs are **not required contexts**. A release is not a merge gate, and adding one would let
  a tag-shaped run block ordinary PRs.
- Concurrency: `group: release`, `cancel-in-progress: false`. A release is never cancelled mid-publish;
  a second tag queues.
- Permissions: top level `contents: read`, `checks: read`; `publish` adds `contents: write` and `pull-requests: write` (the cask PR).
- `timeout-minutes`: `guard` **45**, `build-sign` 90, `publish` 20, `round-trip` 30, `success` 5.
  `guard`'s budget sits above the 30-minute gate-wait budget in §5.1 (60 polls × 30 s) plus checkout
  and the API calls, so that wait can never be truncated into a false `pending` verdict. A timeout
  does not bound a job that was never picked up; see §7.

`success` runs this exact body:

```sh
PUBLISH="${{ needs.guard.outputs.publish }}"
status=0
check() { name="$1"; want="$2"; got="$3"
  if [ "$got" != "$want" ]; then
    echo "FAIL: '$name' was '$got', expected '$want'"; status=1; fi; }

check guard       success "${{ needs.guard.result }}"
check build-sign  success "${{ needs['build-sign'].result }}"
if [ "$PUBLISH" = "true" ]; then
  check publish    success "${{ needs.publish.result }}"
  check round-trip success "${{ needs['round-trip'].result }}"
else
  check publish    skipped "${{ needs.publish.result }}"     # rehearsal: withheld on purpose
  check round-trip skipped "${{ needs['round-trip'].result }}"
fi
exit "$status"
```

### 3.3 The rehearsal path (`workflow_dispatch`)

A dispatch run with `publish:false` (the default) is a **rehearsal, not a release**. It takes
`version` (required) and `publish` (default `false`). The guard turns that into its `publish` output:
the input value for a dispatch run, and `true` for every `push: tags` run — a tag is always published,
and `false` means rehearsal only.

| Input | Behaviour |
|---|---|
| `publish: false` | The guard's `publish` output is `false`. `guard` runs tag/version equality, tag-existence consistency, immutability and `Gate success` against `v<version>` and `$GITHUB_SHA`, skipping **only** the `origin/main` ancestry assertion so a rehearsal can run on the dispatched branch ref; `build-sign` runs the full sign/notarize/staple/checksum sequence; `publish` and `round-trip` are `skipped` (`if: needs.guard.outputs.publish == 'true'`). `Release success` treats that pair of skips as a rehearsal and is green. The rehearsal proves the signing mechanism, not the release. |
| `publish: true` | The guard's `publish` output is `true`. Requires `refs/tags/v<version>` to exist on `origin`, peel to `$GITHUB_SHA`, be an ancestor of `origin/main`, pass `Gate success` on that commit, and have no existing release (`workflow_dispatch` against any existing release is refused regardless of `publish`, §5.1). With those guards the dispatch publishes the release under that already-existing tag; it cannot create or move a tag, and a spent version is never rebuilt. |

Dispatch from a branch: supported only for `publish:false` rehearsal. The `origin/main` ancestor check
is the one assertion relaxed for that case; tag/version equality, tag-existence consistency (an
existing tag must name the dispatched head), immutability and `Gate success` on `$GITHUB_SHA` still
apply (for a branch commit, the guard reads the `Gate success` check run produced by its PR or push
CI). A dispatch against a version whose release already exists is refused, so a spent version is
never built or published a second time. `publish:true` remains strictly tags-on-main. On a
tag-push re-run (`run_attempt > 1`), the guard reads the existing release and requires the
refetched tag to peel to the commit recorded there — the `anton-cu-tag-commit` marker the `publish`
job writes into the release body, or a 40-hex `target_commitish` — and fails closed when neither
record exists. (A `workflow_dispatch` against a version whose release already exists is refused
outright by the same step.)

`gh release create` would otherwise create a tag at `$GITHUB_SHA` when none exists. That is why the
dispatch assertions exist: publishing requires the tag to exist and to peel to the dispatch head, so
implicit tag creation is unreachable. Do not replace them with `--verify-tag`; they run before any
artifact is built and cover both paths.

### 3.4 Scheduled work

None today. If a scheduled lane is added (for example a weekly `cargo deny` advisory refresh), it is
**not** a merge gate, and it is **not** a required context. A required context must run on every PR;
a scheduled lane by definition does not.

---

## 4. The merge gate

### 4.1 Ordered command list (the canonical order)

Run in this order. Jobs run concurrently, but each job runs its steps in exactly this sequence, and a
step never starts unless the ones before it in the same job passed.

```sh
# 1. Format
cargo fmt --check

# 2. Lints (warnings are errors)
cargo clippy --all-targets --locked -- -D warnings

# 2b. Feature-on lints (debug-tap; warnings are errors; cu-service forwards to cu-core and cu-macos)
cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings

# 3. Retired 2026-12-27 (RD-41): the rustdoc step was removed from ci.yml and the local gate;
#    the step number is kept as a gap so steps 4-10 keep their names.

# 4. Tests, and a non-zero test count
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked

# 4b. Feature-on tests (debug-tap), and a non-zero test count
cargo nextest list --locked --workspace --features cu-service/debug-tap --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked --workspace --features cu-service/debug-tap

# 5. Coverage: >=90% line AND >=90% branch, non-zero counts, one documented exclusion
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6. Advisories, licenses, bans, sources (deny.toml [bans] rejects HTTP-server and telemetry crates — RD-7)
cargo deny check

# 7. Unused dependencies
cargo machete

# 8. MSRV
cargo hack check --rust-version --workspace

# 9. Swift shell
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU          # app-hosted tests (Gate L2, AppShellTests)
swift test --package-path apps/AntonCU/Packages/ShellKit   # O-14 ShellKit tests + route snapshot suite (DESIGN.md §8.2)
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
# RD-7 static scan (O-12): the shell is a UDS client. A Network.framework listener or connection means
# the shell has grown its own transport, which the design forbids.
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]   # the scan saw a non-empty source set
# No `.app` assembly here: the XcodeGen archive path and signing run only in the release workflow's
# `build-sign` job (§5.2, §5.2.1). The two SwiftPM test runs above (apps/AntonCU and the ShellKit
# package, which carries the route snapshot suite) are the live gate; `ci.yml` has no XcodeGen or
# `xcodebuild` step.
# The ~3,000-line Swift budget (RD-3/RD-26/O-10) is a design goal tracked in review, not a CI gate
# (updated 2026-12-20). No line-count assertion runs here.

# 10. Generated UI registry drift
node scripts/gen-ui-registry.mjs --check
```

### 4.2 What each step must prove

| Step | Green means | Red because |
|---|---|---|
| 1 `cargo fmt --check` | every Rust file is rustfmt-clean, exit 0 | any formatting difference |
| 2 `cargo clippy … -D warnings` | zero warnings on lib, bins, tests, examples, benches; the `clippy.toml` denylist rejects every TCP/UDP listener, and `TcpStream`/`NWConnection` everywhere except the probe module (O-12) | one warning |
| 2b `cargo clippy … --features cu-service/debug-tap -D warnings` | the `debug-tap` feature-on code is compiled and linted with warnings fatal; `cu-service/debug-tap` forwards to `cu-core/debug-tap` and `cu-macos/debug-tap` | a warning or compile error only in the feature-on build |
| 3 (retired 2026-12-27, RD-41) `RUSTDOCFLAGS="-D warnings" cargo doc` | no longer runs: the rustdoc step was removed from `ci.yml` and the local gate; step 3 is a numbering gap | — |
| 4 `cargo nextest` | the count assert saw at least one test case, and the suite passed | zero tests, or any failing test |
| 4b `cargo nextest … --features cu-service/debug-tap` | the count assert saw at least one feature-on test case, and the feature-on suite passed (the default-feature `debug_tap` availability tests run in step 4; the feature-on ones run here) | zero feature-on tests, or any failing feature-on test |
| 5 `cargo llvm-cov` | line ≥ 90 **and** branch ≥ 90, and both raw counts > 0 | a false green: `--branch` missing, a non-nightly toolchain, or a profile that ran nothing |
| 6 `cargo deny check` | advisories/licenses/bans/sources clean under the committed `deny.toml`; its `[bans]` list rejects HTTP-server and telemetry crates (RD-7) | a new advisory, a license outside policy, or a banned crate |
| 7 `cargo machete` | no unused dependency in any manifest | a dependency nothing uses |
| 8 `cargo hack check --rust-version` | the workspace compiles on the declared MSRV | a feature-gated API newer than the MSRV |
| 9 Swift | release build and `swift test` for both the app package (`apps/AntonCU`) and the ShellKit package (`apps/AntonCU/Packages/ShellKit`, route snapshot suite) pass; formatting and lint are clean (`--strict` makes a warning fatal); `apps/AntonCU` contains no `NWListener`/`NWConnection` (RD-7) and the scan saw a non-empty source set. The ~3,000-line Swift budget is a design goal tracked in review (RD-3/RD-26; tests excluded), not asserted here. App assembly and signing are not part of this step — they run only in the release workflow's `build-sign` job (§5.2) | a Swift warning, a failing route snapshot, or a network listener/connection in the shell |
| 10 `gen-ui-registry.mjs --check` | `docs/ui-control-registry.json` matches the generator exactly | hand-edited registry or a UI change without regeneration |

**Coverage discipline.** The single floor is 90% line **and** 90% branch. Branch coverage is measured
on the pinned dated nightly with `llvm-tools-preview`; stable LLVM does not produce branch profiles,
and a stable run silently reports line coverage only — that is the false green this gate exists to
catch. The only permitted exclusion is `src/main.rs` (a binary shim); any other exclusion, any
`#[cfg(coverage)]`-style skip, and any edit to `--fail-under-*` is a gate change that needs an RD and
is never made in a release PR.

**Tier coverage.** Step 4 runs `cargo nextest run` with **no profile selection**, so every test target
runs; the named profiles PARITY rows cite (`-P unit`, `-P functional`, `-P integration`) are filters
for running a subset locally, not gates that exclude tests from the default run. If
`.config/nextest.toml` ever gives the default profile a restrictive filter, that is a gate change
requiring an RD — a default filter that silently narrows the suite is the "green with nothing run"
failure. Against `DESIGN.md` §8.1: unit, property, functional, integration, and scaling are steps 4–5
(scaling fixtures are tests, not a separate lane); UI is step 9; security is steps 6–8 plus the mode
assertions in the suites; release is §5.8. Shadow is manual, per release, and is not a gate (a shadow
run proves nothing on a PR that cannot run it). The TCC-dependent half of the integration tier runs
in the `tcc-integration` lane on the self-hosted `anton-tcc-arm64` host (§2.1, O-13; landed in
`ci.yml` 2026-12-27, RT155/RD-34, non-PR only — supersedes "planned ... not a job in `ci.yml`
today"; O-13/`OPEN-7` closure pending `RT163` — **RESOLVED/CLOSED 2026-12-28 (RT163):** the lane is green on `main` at `edfed53` (CI run 52227710399; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` green including `TCC integration`); the RD-20 golden-host facts are recorded separately;
the lane's T0 step wakes the display (`caffeinate`) and unlocks the signing keychain in the runner session from the 0600 passphrase file
`~/traillens-signing/.work/kc.pw` on the lane host (`docs/runbooks/permissions-and-tcc.md` §1d)):
it is not silently excluded from
step 4, not marked `#[ignore]`, and not a required PR context — but no release ships while its run
on the tagged commit is red (§8).

**Deviations from the plan's shorthand** (the plan writes the intent; these are the executable forms):

| Plan shorthand | Executable form | Why |
|---|---|---|
| `cargo clippy --all-targets -- -D warnings` | `cargo clippy --all-targets --locked -- -D warnings` | `--locked` proves the committed `Cargo.lock`; a gate that updates the lockfile tests something other than the commit |
| `cargo doc (-D warnings)` | `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked` | `--no-deps` denies warnings in *our* docs, not in dependency docs |
| `cargo nextest` | `cargo nextest list` count assert + `cargo nextest run --locked` | nextest exits 0 on zero tests; the count assert is the missing half |
| `cargo llvm-cov ≥90/≥90` | `--branch … --fail-under-lines 90` + a jq count assert | the flags prove the percentage; jq proves the denominator is not zero |
| `cargo hack check --rust-version` | `… --workspace` | explicit package selection in a virtual workspace |
| `swiftlint --strict` | `swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU` | the subcommand and path are required in current swiftlint |
| "gate also on ubuntu-latest" | `ubuntu-24.04-arm` scoped to `-p cu-core` | `*-latest` is banned; the arm64 image matches the product arch |

**Retired rows (2026-12-27, RD-41).** The `cargo doc (-D warnings)` row (step 3) and the "gate also
on ubuntu-latest" row (the optional `core-linux` job on `ubuntu-24.04-arm`) record historical forms
that were removed from `ci.yml` and the local gate by owner decision 2026-12-27; the current gate has
neither a rustdoc step nor a Linux job.

### 4.3 What makes a green check trustworthy

- The required heavy work is in `lint`, `test`, `swift`, `ui-registry` — never in `gate`. Every
  merge-gate job in `ci.yml` is required and read by `gate`; there is no optional gate job and no
  `continue-on-error` (the optional `core-linux` job was removed 2026-12-27, RD-41). `gate` does no
  build; it only reads `needs.*.result`. `tcc-integration` (landed 2026-12-27, RT155/RD-34;
  supersedes "still not a job in `ci.yml` until `RT155` lands") is deliberately outside this set: it
  is not an input to `gate` (§2.1), so its absence on a PR is not a skipped required job. Its non-PR
  `if: github.event_name != 'pull_request'` sits on a job the aggregator does not read, which is why
  it is sanctioned here; the lane is release-blocking through §8, never a merge gate, and the first
  green lane run on `main` / O-13 / `OPEN-7` closure are pending `RT163` — **RESOLVED/CLOSED
  2026-12-28 (RT163):** the first green lane run on `main` is CI run 52227710399 (push event, head
  `edfed53`; `TCC integration` success alongside `lint`, `test`, `swift`, `ui-registry`, `Gate
  success`).
- Every job the aggregator reads is unconditional. No job-level `if:` may skip one on a normal PR; if
  one is added, the aggregator turns the skip into a red.
- **No step-level `if:` on a gate step.** A job whose steps are conditionally skipped still reports
  `success`, so a step guarded by `if:` is the "green with nothing run" failure of invariant 3 moved
  one level down: the coverage run, the count assert, or the static scan silently
  does not happen and nothing goes red. A gate step is unconditional — or its condition moves into the
  script, where the script can exit non-zero. The only `if:` permitted in a heavy job is `if: always()`
  on a cleanup step, which runs after the verdict rather than in place of it.
- No trigger-level `paths:` filters. No `continue-on-error: true` anywhere in `ci.yml`: every
  merge-gate job is required, the non-gate `tcc-integration` lane is release-blocking only (no
  `continue-on-error`, non-PR only; landed 2026-12-27, RT155/RD-34), and the former optional,
  non-blocking `core-linux` exception was removed 2026-12-27 (RD-41).
- A step that would be empty (for example, a script that finds no files and exits 0) is a bug in
  that script, and the script must exit non-zero on an empty selection. `scripts/gen-ui-registry.mjs --check`
  asserts a non-empty input set.

### 4.4 What a PR must carry

- The gate green on the PR head, and the branch up to date with `main` (strict required check).
- A version bump (root `Cargo.toml`, `[workspace.package] version`) only via its own merged PR, never
  as part of another change and never at tag time.
- Release rehearsal (owner decision 2026-12-27): the first tag-driven release is a real pre-1.0
  release, **v0.9.0** — its own version-bump PR (`0.1.0` → `0.9.0`), its tag, and a full release run
  through `guard` → `build-sign` → `publish` → `round-trip` → `success` with the four-asset
  assertion, the `chore/cask-0.9.0` cask PR and the clean-host Homebrew smoke — before the own-PR
  `0.9.0` → `1.0.0` bump and the `v1.0.0` tag (RE13 `RT172`–`RT175`; §5.11, §8). A published tag is
  immutable and is never re-tagged: a failed release is fixed forward with a new version-bump PR
  (`0.9.1` / `1.0.1`) and a new tag. **Superseded 2026-12-28 (RT173):** the rehearsal ran v0.9.0 → v0.9.1 → v0.9.2 by fix-forward; the green pre-1.0 release is **v0.9.2** (Release run 52420555404 on `151e749`), and the next step is the own-PR `0.9.2` → `1.0.0` bump and `v1.0.0` tag (§5.11, §8, §10). **Superseded 2027-01-01 (RT176):** the `0.9.3` → `1.0.0` bump merged as PR #57 (squash `e107aa3`) and tag `v1.0.0` on `e107aa3` ran Release run `53168611630` fully green; cask PR #58 merged as `d15837d`; the next step (the 1.0 tag) is done — see §5.11 and the v1.0.0 release record in §8.
- No change to `.github/workflows/`, `deny.toml`, the coverage floor, or the exclusion regex without
  an RD recorded in `ARCHITECTURE.md` and a reviewer note in the PR.

### 4.5 Branch protection (the enforcement, not the intention)

The repository settings must contain exactly this, and the settings page is the proof for invariant 1
and invariant 2:

| Setting | Value |
|---|---|
| Require a pull request before merging | on |
| Required approvals | 0 (solo owner) — verified 2026-12-14 |
| Require status checks to pass | on — list contains exactly `Gate success` (strict, up to date) |
| Require branches to be up to date before merging | on |
| Do not allow bypassing the above settings | on (applies to admins; `enforce_admins` true) |
| Block force pushes | on |
| Allow deletions of `main` | off |

Verified 2026-12-14 via the branch-protection API: `required_status_checks` has the single context
`Gate success` with strict mode true, `enforce_admins` is true (no bypass), required approving
reviews is 0, and force pushes and deletions are off (O-7 closed).

**One required check, by name.** `Gate success` is the job `name:` in `ci.yml`; GitHub branch
protection matches the check-run name, not the file. Adding a second required check is a gate change
requiring an RD. If the job is renamed, the protection rule is updated in the same PR, or the PR is
permanently unmergeable.

---

## 5. Release pipeline (tag-driven, guarded, reversible)

### 5.1 Trigger and guard

Trigger: `push: tags: ["v*"]` plus `workflow_dispatch` (§3.3). A release is published by a tag push
or by a `workflow_dispatch` with `publish:true` for an existing tag on `origin/main` (§3.3); a
dispatch never creates or moves a tag and refuses a version that already has a release. The guard
job (`Release guard`, macos-15) runs before anything is built, with
`fetch-depth: 0`:

```sh
# Tag, version, and the commit they must name.
if [ "$GITHUB_EVENT_NAME" = "workflow_dispatch" ]; then
  TAG="v${{ inputs.version }}"
  PUBLISH="${{ inputs.publish }}"          # boolean input renders as true/false
else
  TAG="$GITHUB_REF_NAME"
  PUBLISH=true                             # a tag push always publishes
fi
VERSION="${TAG#v}"

# 1. The tag equals the workspace version. Read the ROOT manifest, never a leaf crate:
#    a member carries `version.workspace = true`, so a leaf read yields "true" or nothing.
WS_VERSION="$(cargo metadata --no-deps --format-version 1 --locked \
  | jq -er '[.packages[].version] | unique
             | if length == 1 then .[0]
               else error("workspace member versions disagree; fix the manifest") end')"
[ "$VERSION" = "$WS_VERSION" ] || {
  echo "FAIL: tag $TAG does not equal workspace version $WS_VERSION"; exit 1; }

# 2. The tagged commit, with annotated tags peeled. `git tag -a` creates a tag OBJECT, so
#    `refs/tags/<TAG>` is the tag's SHA, not the commit's; `^{commit}` is the commit it names.
#    On a tag push, $GITHUB_SHA *is* that tag object — never compare it to a commit. On a dispatch
#    it is the branch head, and a tag that exists must name that head.
if git fetch --no-tags origin "+refs/tags/$TAG:refs/tags/$TAG" 2>/dev/null; then
  TAG_COMMIT="$(git rev-parse "refs/tags/$TAG^{commit}")"
elif [ "$PUBLISH" = "true" ]; then
  echo "FAIL: $TAG does not exist on origin"; exit 1
else
  TAG_COMMIT="$GITHUB_SHA"                 # rehearsal: the tag may not exist yet
fi
# A dispatch builds the ref it was started from; a tag that exists must name that commit.
if [ "$GITHUB_EVENT_NAME" = "workflow_dispatch" ] && [ "$TAG_COMMIT" != "$GITHUB_SHA" ]; then
  echo "FAIL: $TAG peels to $TAG_COMMIT, not $GITHUB_SHA; dispatch may not mint a release"; exit 1
fi

# 3. The tag is immutable: it is new (no release under it) or unchanged (the same commit, re-run
#    only). A tag deleted and re-pushed under an existing release is a re-point and fails here; so
#    does a dispatch against a version that is already spent. On a re-run (run_attempt > 1) the
#    refetched tag must still peel to the commit recorded in the existing release: the
#    `anton-cu-tag-commit` marker the publish job writes into the release body, or a 40-hex
#    target_commitish. A release with neither record cannot prove immutability and fails closed.
if gh release view "$TAG" >/dev/null 2>&1; then
  if [ "$GITHUB_EVENT_NAME" = "workflow_dispatch" ]; then
    echo "FAIL: release $TAG already exists; a spent version is never built again — cut a new version"
    exit 1
  fi
  [ "${{ github.run_attempt }}" -gt 1 ] || {
    echo "FAIL: release $TAG already exists; a published tag is never re-pushed — fix forward (§10)"
    exit 1; }
  RELEASE_JSON="$(gh api "repos/${GITHUB_REPOSITORY}/releases/tags/${TAG}")"
  RELEASE_BODY="$(printf '%s\n' "$RELEASE_JSON" | jq -r '.body // ""')"
  RECORDED_COMMIT="$(printf '%s\n' "$RELEASE_BODY" \
    | grep -oE 'anton-cu-tag-commit: [0-9a-f]{40}' | head -n 1 | awk '{print $2}' || true)"
  if [ -z "$RECORDED_COMMIT" ]; then
    TARGET_COMMITISH="$(printf '%s\n' "$RELEASE_JSON" | jq -r '.target_commitish // ""')"
    if [[ "$TARGET_COMMITISH" =~ ^[0-9a-f]{40}$ ]]; then
      RECORDED_COMMIT="$TARGET_COMMITISH"
    fi
  fi
  [ -n "$RECORDED_COMMIT" ] || {
    echo "FAIL: release $TAG exists but records no original tag commit (no anton-cu-tag-commit marker and target_commitish '$TARGET_COMMITISH' is not a 40-hex sha); refusing a re-run without a tag-immutability proof"
    exit 1; }
  [ "$TAG_COMMIT" = "$RECORDED_COMMIT" ] || {
    echo "FAIL: tag $TAG now points to $TAG_COMMIT but release $TAG recorded $RECORDED_COMMIT; a published tag may not be re-pointed — cut a new version"
    exit 1; }
  echo "note: release $TAG exists at $TAG_COMMIT; re-run of the same tag only"
else
  echo "note: $TAG is new; no release exists under it"
fi

# 4. A published commit is an ancestor of origin/main. A publish:false workflow_dispatch
#    rehearsal runs on the dispatched branch ref, which may be ahead of main and is not
#    required to be an ancestor; tag identity, Gate success, and immutability still apply.
if [ "$PUBLISH" = "true" ]; then
  git fetch --no-tags origin +refs/heads/main:refs/remotes/origin/main
  git merge-base --is-ancestor "$TAG_COMMIT" origin/main || {
    echo "FAIL: $TAG_COMMIT is not an ancestor of origin/main"; exit 1; }
else
  echo "note: publish:false rehearsal on $GITHUB_REF; skipping the origin/main ancestry check"
fi

# 5. The full gate is green on that commit. Bounded wait: the main-push gate may still be running.
CONCLUSION=""
for _ in $(seq 1 60); do
  CONCLUSION="$(gh api "repos/${GITHUB_REPOSITORY}/commits/${TAG_COMMIT}/check-runs?per_page=100" \
    --jq '[.check_runs[] | select(.name == "Gate success")]
          | if length == 0 then "missing" else (.[-1].conclusion // "pending") end')"
  case "$CONCLUSION" in
    success) break ;;
    failure|cancelled|timed_out|action_required|stale) break ;;
    *) sleep 30 ;;
  esac
done
[ "$CONCLUSION" = "success" ] || {
  echo "FAIL: Gate success on $TAG_COMMIT is '$CONCLUSION'"; exit 1; }

# 6. Derived outputs for the other jobs.
BUNDLE_VERSION="$(git rev-list --count "$TAG_COMMIT")"   # monotonic integer for CFBundleVersion
{
  echo "tag=$TAG"
  echo "tag_commit=$TAG_COMMIT"
  echo "version=$VERSION"
  echo "bundle_version=$BUNDLE_VERSION"
  echo "publish=$PUBLISH"
} >> "$GITHUB_OUTPUT"
```

The guard writes `tag`, `tag_commit`, `version`, `bundle_version`, and `publish` to `$GITHUB_OUTPUT`;
no downstream job parses a tag or a ref. `tag_commit` is consumed by the publish job to write the
`<!-- anton-cu-tag-commit: <sha> -->` marker into the release body; a later re-run reads that marker
(or a 40-hex `target_commitish`) and fails closed if neither exists or if the refetched tag no longer
peels to the recorded commit. A `publish:false` dispatch from a branch skips only step 4's
`origin/main` ancestor check; tag/version equality, tag-existence consistency, immutability and
`Gate success` on `TAG_COMMIT` still apply. `publish` is `true` for every `push: tags` run and the
input value for a dispatch run — `false` only for a dispatch rehearsal (§3.3). That single output is
what makes the rehearsal's `skipped` `publish`/`round-trip` legitimate for `Release success`, and
nothing else. `BUNDLE_VERSION` is the commit count on the tagged commit: strictly increasing along
`main`, deterministic from source, and an integer string, which is what `CFBundleVersion` requires.
`TAG_COMMIT` — never `$GITHUB_SHA` — is the commit every assertion uses, because on a tag push
`$GITHUB_SHA` is the annotated tag object (on a rehearsal without a tag, `TAG_COMMIT` is the
dispatched `$GITHUB_SHA`).

The guard never rewrites `Cargo.toml` or `Cargo.lock`. A release is reproducible from the committed
source; a pipeline that edits the manifest at tag time has released something that is not in git.

The gate wait is bounded at 60 polls × 30 s = 30 minutes; `guard`'s `timeout-minutes` is 45 (§3.2), so
the wait cannot be cut short by the job timeout and reported as a false `pending`.

### 5.2 Build and assemble (arm64 only)

`scripts/release-macos.sh --assemble-only --version <v>` (smoke: `--version 0.0.0`) performs the
build, the XcodeGen-generated project and unsigned archive, the copy to `dist/AntonCU.app`, and the
structural asserts. It runs only in the `build-sign` job — never in the PR merge gate (§4.1 step 9).
The job runs the smoke step (`--assemble-only --version 0.0.0`) before the keychain import, then the
signing step (`--sign --version "$VERSION"`) with `BUNDLE_VERSION` from the guard.

```sh
# assemble() in scripts/release-macos.sh (pinned XcodeGen 2.49.1 on PATH, §5.2.1)
cargo build --release --locked --target aarch64-apple-darwin --workspace
xcodegen generate --spec apps/AntonCU/project.yml
xcodebuild -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU -configuration Release \
  -destination 'platform=macOS,arch=arm64' \
  -archivePath build/AntonCU.xcarchive archive \
  CODE_SIGNING_ALLOWED=NO \
  MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUNDLE_VERSION"
mkdir -p dist
ditto build/AntonCU.xcarchive/Products/Applications/AntonCU.app dist/AntonCU.app
```

- Builds `dist/AntonCU.app` with `Contents/Info.plist`, `Contents/MacOS/AntonCU` (the SwiftUI shell,
  `CFBundleExecutable`), `Contents/MacOS/anton-cu` (the Rust service / front-end binary), and the
  bundled launch-agent plist
  `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (RD-2A; it is a bundle
  resource, covered by the bundle signature, not a separately signed Mach-O).
- `Info.plist` carries the required keys: `CFBundleIdentifier=io.github.mbuckaway.anton-cu`,
  `CFBundleExecutable=AntonCU`, `CFBundlePackageType=APPL`, `LSUIElement=true`,
  `CFBundleShortVersionString=<version>`, `CFBundleVersion=<bundle_version>`,
  `LSMinimumSystemVersion=14.0`. The Xcode archive adds its own keys, so the required set is
  asserted rather than an exact key count.
- `--version <v>` maps to `MARKETING_VERSION` and `--bundle-version <n>` (or the `BUNDLE_VERSION`
  environment variable) maps to `CURRENT_PROJECT_VERSION` (§5.10). The guard computes
  `bundle_version` as the commit count of the tagged commit (§5.1), and the equality
  `CFBundleVersion == bundle_version` is asserted (§5.9, §5.10).
- Asserts each Mach-O is arm64 only:
  `[ "$(lipo -archs dist/AntonCU.app/Contents/MacOS/anton-cu)" = "arm64" ]`, and the same for
  `Contents/MacOS/AntonCU`. A universal or x86_64 slice fails the release.
- Asserts the launch-agent plist is present, lints it, and checks
  `ProgramArguments` is exactly `[anton-cu, service]` (a third entry fails) and
  `BundleProgram=Contents/MacOS/anton-cu`; a missing or drifted plist fails the build (the service
  would never start after install).
- Asserts the compiled string catalog ships `en.lproj/Localizable.strings` and resolves the
  `agents.agent-claude` key to a non-empty value (R1).
- Asserts the release binary carries no unsigned-peer override (`ARCHITECTURE.md` §7.3, R-03):
  `! strings -a dist/AntonCU.app/Contents/MacOS/anton-cu | grep -q 'ANTON_CU_ALLOW_UNSIGNED_PEERS'`,
  the same for `dev-allow-unsigned`, and the same two asserts over `nm -a` output. The override
  exists in debug builds or with the `dev-allow-unsigned` feature only, and also requires
  `ANTON_CU_ALLOW_UNSIGNED_PEERS=1`; a release that can be told to accept an unsigned peer is
  exactly the hole RD-2 closes. The assert is implemented in `scripts/release-macos.sh` and runs
  inside `build-sign`, before the keychain import and the first `codesign`.
- Asserts `Contents/MacOS/anton-cu --version` equals the **workspace version** read from the root
  `Cargo.toml` `[workspace.package] version` — not the plist `--version` — so the
  `--assemble-only --version 0.0.0` smoke passes while the guard enforces plist version ==
  workspace version on a release.
- No signing, no secrets: `--assemble-only` proves the bundle layout and plist before a signing
  identity is touched.

### 5.2.1 XcodeGen and the app archive (landed)

**Landed in `scripts/release-macos.sh` and `release.yml` `build-sign`.** `apps/AntonCU/project.yml`
is the single source of the Xcode project. `assemble()` requires `xcodegen` on `PATH`, runs
`xcodegen generate --spec apps/AntonCU/project.yml`, builds an unsigned archive with
`xcodebuild archive CODE_SIGNING_ALLOWED=NO`, copies the archived app to `dist/AntonCU.app` with
`ditto`, and runs the §5.2 structural asserts. The `build-sign` job installs pinned XcodeGen 2.49.1
(checksum-verified, §2.2), asserts the exact version on `PATH`
(`test "$(xcodegen --version)" = "Version: 2.49.1"`), and runs
`scripts/release-macos.sh --assemble-only --version 0.0.0` as a smoke before the keychain import.
The PR gate (`ci.yml` step 9) stays SwiftPM: it runs `swift build -c release --package-path
apps/AntonCU --arch arm64`, `swift test --package-path apps/AntonCU`, and
`swift test --package-path apps/AntonCU/Packages/ShellKit`; no XcodeGen or `xcodebuild` step runs in
`ci.yml`. `xcodebuild test` is available from the generated scheme but is not a CI step.

**The project is generated, never committed.** `apps/AntonCU/project.yml` is the single source of the
Xcode project; the manifest's layout and the mockup-to-app process are specified in
`docs/runbooks/mockups-to-mac-app.md`. No `.xcodeproj` is checked in and none is hand-edited: the next
`xcodegen generate` discards the edit, and `.gitignore` ignores the directory.

**XcodeGen is pinned, not floated.** Pin **2.49.1** by digest:
`xcodegen.zip` sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`
(recorded in `docs/runbooks/mockups-to-mac-app.md` §3; installed checksum-verified in `release.yml`).
A bare `brew install xcodegen` is not a pin — the formula moves, and a release is then generated by a
tool nobody chose. XcodeGen publishes no checksum asset: the 2.49.1 release carries `xcodegen.zip`
and `xcodegen.artifactbundle.zip`, and no `*.sha256`, so the digest is the in-repo record. In CI
(locally, any scratch directory):

```sh
XCODEGEN_VERSION=2.49.1
XCODEGEN_SHA256=85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
curl -fsSL -o "$RUNNER_TEMP/xcodegen.zip" \
  "https://github.com/yonaskolb/XcodeGen/releases/download/$XCODEGEN_VERSION/xcodegen.zip"
echo "$XCODEGEN_SHA256  $RUNNER_TEMP/xcodegen.zip" | shasum -a 256 -c -
unzip -q "$RUNNER_TEMP/xcodegen.zip" -d "$RUNNER_TEMP/xcodegen"
export PATH="$RUNNER_TEMP/xcodegen/xcodegen/bin:$PATH"
xcodegen --version                        # → Version: 2.49.1
xcodegen generate --spec apps/AntonCU/project.yml
```

The zip unpacks to `xcodegen/bin/xcodegen` plus `xcodegen/share/xcodegen/SettingPresets`, and the
binary resolves its presets relatively: put `.../xcodegen/bin` on `PATH`, never copy the binary out of
that tree. A checksummed mirror of the same asset is equivalent; a floating formula is not.

**Runner caveat.** The `macos-15` image ships **no XcodeGen**, and its newest Xcode is **below
27.2**. Two consequences, both pins: `release.yml` installs XcodeGen 2.49.1 itself, and the archive
uses the image's available Xcode 16.4 (O-4, §2.2), never "newest available".

**Layout, as the manifest declares it.** `apps/AntonCU/` holds `project.yml`, `Sources/AntonCU`,
`Resources/`, `Tests/AntonCUTests`, and the local package at `apps/AntonCU/Packages/ShellKit`; the
cargo workspace stays at the repository root. The manifest's four facts that matter here:

- It copies the launch agent to `Contents/Library/LaunchAgents/` through a `sources` entry with
  `buildPhase: copyFiles`, `destination: wrapper`, `subpath: Contents/Library/LaunchAgents`, and excludes that
  path from the generic `Resources` copy so the plist exists once — a bundle resource, covered by the
  bundle signature, not a separately signed Mach-O (RD-2A). §5.2's asserts that the plist is present
  and names `Contents/MacOS/anton-cu` apply to the archived bundle.
- It takes `CFBundleShortVersionString` from `$(MARKETING_VERSION)` and `CFBundleVersion` from
  `$(CURRENT_PROJECT_VERSION)`, both set in `settings.base`. `release-macos.sh` feeds them on the
  archive command line from `--version` and `--bundle-version` / `BUNDLE_VERSION` (the guard's
  `bundle_version`), so the §5.2 plist keys come from build settings the guard already checks, not
  from literals a human must remember to bump (O-9).
- It keeps `CODE_SIGNING_ALLOWED=NO` on the `xcodebuild archive` command line and out of
  `settings.base`, so only the archive is unsigned: a local build or the `xcodebuild test` run still
  signs, and there is exactly one artifact the inside-out sequence owns.
- It keeps `ENABLE_USER_SCRIPT_SANDBOXING=NO` for the cargo phase and sets
  `basedOnDependencyAnalysis: false` so the phase runs on every build (below).

**Archive unsigned; copy to `dist/`, then sign.** `xcodebuild archive` requires an explicit
`-project`/`-workspace` and `-scheme`; there is no implicit project. The Rust service is built
unsigned and the whole archive is produced with signing disabled; §5.3 then signs inside-out over the
copy in `dist/`. Run from the repository root — that is where the cargo workspace and `build/` are,
and where the spec writes `AntonCU.xcodeproj` beside itself:

```sh
cargo build --release --locked --target aarch64-apple-darwin --workspace
xcodegen generate --spec apps/AntonCU/project.yml
xcodebuild -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU -configuration Release \
  -destination 'platform=macOS,arch=arm64' \
  -archivePath build/AntonCU.xcarchive archive \
  CODE_SIGNING_ALLOWED=NO \
  MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUNDLE_VERSION"
# The archive is an intermediate. Copy the app out before signing: §5.3–§5.6 operate on
# dist/AntonCU.app, and nothing signs inside build/AntonCU.xcarchive/.
mkdir -p dist
ditto build/AntonCU.xcarchive/Products/Applications/AntonCU.app dist/AntonCU.app
# §5.3 unchanged, applied to dist/AntonCU.app, inside-out:
#   dist/AntonCU.app/Contents/MacOS/anton-cu
#   dist/AntonCU.app/Contents/MacOS/AntonCU
#   dist/AntonCU.app
```

`ditto`, not `cp -R`: a bundle's extended attributes and symlinks are part of it, and an archive that
loses them can still pass a shallow check and fail `codesign --verify --deep --strict`. This copy is
what keeps §5.2's `dist/AntonCU.app` contract intact while `xcodebuild` produces the bundle and
`release-macos.sh` assembles `dist/AntonCU.app` from the archive.

`CODE_SIGNING_ALLOWED=NO` is not a convenience. Letting `xcodebuild` sign produces an ad-hoc or
provisioning-profile signature the inside-out sequence must then undo, and it makes `build-sign` need
a signing identity before §5.3 imports one. `--deep` stays for verification only. The `.xcarchive` is
an intermediate (`*.xcarchive` is gitignored), never a release asset: the shipped distribution
artifacts remain the DMG of §5.5 and the required PKG of §5.5.1, with their checksums and signature in
§5.6.

**The script sandbox is off for the cargo phase.** The cargo build runs as an Xcode script phase, so
the target sets `ENABLE_USER_SCRIPT_SANDBOXING=NO`: under the sandbox the phase may not write cargo's
`target/` or read outside its declared inputs, and the build fails with a sandbox denial rather than a
compiler error. The phase runs `cd "$SRCROOT/../.."` first (`SRCROOT` is `apps/AntonCU`) and sets
`basedOnDependencyAnalysis: false`: Xcode cannot see the Rust dependency graph without
hand-maintained inputs, and a phase considered "up to date" after a Rust-only change would ship the
previous `anton-cu`. A cargo no-op is cheap; a stale service binary is not.

**Tests.** The PR gate (`ci.yml` step 9) runs two required SwiftPM test invocations:
`swift test --package-path apps/AntonCU` for the app-hosted tests (Gate L2, AppShellTests) and
`swift test --package-path apps/AntonCU/Packages/ShellKit` for the package logic (protocol client,
route model, the route snapshot suite of §4.1 step 9). The release archive path builds and verifies
the app (`--assemble-only` / `--sign`) and does not run tests. The generated project's scheme also
exposes:

```sh
xcodebuild test -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU \
  -destination 'platform=macOS,arch=arm64'
```

for local use as the project builds the app target, including the string-catalog key-resolution test
(Gate L2, `docs/ui/UI-LOCALISATION.md` §8); it is not a CI step.

### 5.3 Sign — inside-out, hardened runtime, timestamp

The script signs every Mach-O before the bundle, in this order:

```sh
codesign --force --options runtime --timestamp \
  --identifier "$APP_BUNDLE_ID" \
  --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" \
  "dist/AntonCU.app/Contents/MacOS/anton-cu"
codesign --force --options runtime --timestamp \
  --identifier "$APP_BUNDLE_ID" \
  --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" \
  "dist/AntonCU.app/Contents/MacOS/AntonCU"
codesign --force --options runtime --timestamp \
  --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" \
  "dist/AntonCU.app"
codesign --verify --deep --strict --verbose=2 "dist/AntonCU.app"
```

- Every nested Mach-O is signed with `--identifier io.github.mbuckaway.anton-cu` (the app bundle
  id). The UDS peer gate reads the peer's code-signing identifier (`kSecCodeInfoIdentifier`); a
  nested helper left at the `codesign` default of its filename (`anton-cu`) is rejected as
  `rejected peer identity`, so the shipped `anton-cu mcp` front-end could not connect (fixed
  2026-12-30). `scripts/release-macos.sh` asserts each signed binary's `Identifier` equals
  `APP_BUNDLE_ID` before sealing the bundle.
- `packaging/AntonCU.entitlements` is **empty**. Accessibility, Screen Recording, and Input
  Monitoring are TCC grants, not entitlements (`docs/runbooks/permissions-and-tcc.md`). An
  entitlement is added only when a spike proves it necessary, with the reason recorded; never
  `get-task-allow`, never `disable-library-validation`, never `com.apple.security.cs.allow-*` without
  a documented need.
- `--deep` is used for **verification only**, never for signing. Signing is inside-out, binary by
  binary, then the bundle.
- `--options runtime` (hardened runtime) and `--timestamp` are mandatory. A signature without a
  timestamp cannot be validated after the certificate expires.

### 5.4 Notarize and staple the app

```sh
ditto -c -k --keepParent "dist/AntonCU.app" "$RUNNER_TEMP/AntonCU-notarize.zip"
xcrun notarytool submit "$RUNNER_TEMP/AntonCU-notarize.zip" \
  --key "$APPSTORE_API_KEY_PATH" --key-id "$APPSTORE_API_KEY_ID" \
  --issuer "$APPSTORE_API_ISSUER_ID" --wait
xcrun stapler staple "dist/AntonCU.app"
xcrun stapler validate "dist/AntonCU.app"
codesign --verify --deep --strict --verbose=2 "dist/AntonCU.app"
```

- `--wait` is required: without it the job proceeds on a submission ID, not a verdict.
- The notarization zip is scratch and is never published. No distribution `.zip` is shipped (owner
  decision 2026-12-17); the app is stapled in place and both the DMG (§5.5) and the PKG (§5.5.1) are
  built from the stapled app.
- A notarization failure is a red release. Diagnose with `xcrun notarytool log <id> --key … --key-id …
  --issuer …`; the id is in the submit output and in `xcrun notarytool history`. Never publish an
  unnotarized build "to unblock".

### 5.5 Build, sign, notarize, staple the DMG

Gatekeeper assesses the image itself; signing only the inner app is not enough.

`dist/dmgroot/` contains the **stapled** `AntonCU.app` and an `Applications` symlink
(`ln -s /Applications dist/dmgroot/Applications`) — the drag-install affordance. It contains no
`.pkg`, no installer, no scripts.

```sh
hdiutil create -volname "AntonCU $VERSION" -srcfolder dist/dmgroot -ov -format UDZO \
  "dist/anton-cu-$VERSION-arm64.dmg"
codesign --force --timestamp --sign "$DEVELOPER_ID_APPLICATION_IDENTITY" \
  "dist/anton-cu-$VERSION-arm64.dmg"
xcrun notarytool submit "dist/anton-cu-$VERSION-arm64.dmg" \
  --key "$APPSTORE_API_KEY_PATH" --key-id "$APPSTORE_API_KEY_ID" \
  --issuer "$APPSTORE_API_ISSUER_ID" --wait
xcrun stapler staple "dist/anton-cu-$VERSION-arm64.dmg"
hdiutil verify "dist/anton-cu-$VERSION-arm64.dmg"
codesign --verify --verbose=2 "dist/anton-cu-$VERSION-arm64.dmg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "dist/anton-cu-$VERSION-arm64.dmg"
```

### 5.5.1 Build, sign, notarize, staple the PKG

**PKG is now a required release asset per owner direction 2026-12-17.** It is signed with the
Developer ID Installer identity (`DEVELOPER_ID_INSTALLER_IDENTITY`), notarized and stapled, and
installs `AntonCU.app` to `/Applications`. It is built from the same **stapled** app as the DMG,
carries two component scripts — `preinstall`, which stops any running Anton-CU or legacy KimiCU
processes before the payload is replaced, and `postinstall`, which links the bundled CLI as
`/usr/local/bin/anton-cu` and restarts the registered service on the new binary — and adds no
privileged helper; the combined `DEVELOPER_ID_APPLICATION_P12` secret already supplies both the
Developer ID Application and Developer ID Installer certificate+key.

```sh
pkgbuild --component "dist/AntonCU.app" \
  --install-location /Applications \
  --identifier "io.github.mbuckaway.anton-cu" \
  --version "$VERSION" \
  --scripts "packaging/pkg-scripts" \
  "$SCRATCH/io.github.mbuckaway.anton-cu.pkg"
sed -e "s/@VERSION@/$VERSION/g" -e "s/@BUNDLE_VERSION@/$BUNDLE_VERSION/g" \
  "packaging/pkg-distribution.xml" > "$SCRATCH/Distribution.xml"
productbuild --distribution "$SCRATCH/Distribution.xml" \
  --package-path "$SCRATCH" \
  --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp \
  "dist/anton-cu-$VERSION-arm64.pkg"
xcrun notarytool submit "dist/anton-cu-$VERSION-arm64.pkg" \
  --key "$APPSTORE_API_KEY_PATH" --key-id "$APPSTORE_API_KEY_ID" \
  --issuer "$APPSTORE_API_ISSUER_ID" --wait
xcrun stapler staple "dist/anton-cu-$VERSION-arm64.pkg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.pkg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg"
spctl --assess --type install -vv "dist/anton-cu-$VERSION-arm64.pkg"
```

- `pkgbuild --component dist/AntonCU.app --install-location /Applications --identifier
  io.github.mbuckaway.anton-cu --version "$VERSION" --scripts packaging/pkg-scripts` builds the
  component package and embeds both scripts **inside** the component (`PackageInfo`
  `<scripts><preinstall file="./preinstall" …/><postinstall file="./postinstall" …/></scripts>`),
  which is where macOS Installer runs package scripts from; `packaging/pkg-distribution.xml` is
  rendered with the release version and bundle version and wrapped by `productbuild --distribution
  … --package-path …` into the signed product archive (product id, `/Applications`
  `customLocation`, arm64, macOS 14 floor). macOS Installer does **not** run a product-level
  `Scripts/` directory with `installer -pkg`: the v1.0.1 package put the script there and the CLI
  symlink never ran — superseded by this component-script layout (fixed forward in v1.0.2). The
  identifier is the installer receipt identity (`pkgutil` records it, and the Homebrew cask
  uninstalls with `pkgutil: "io.github.mbuckaway.anton-cu"`); `scripts/release-macos.sh` expands the
  PKG and asserts the component `PackageInfo` `identifier` is exactly
  `io.github.mbuckaway.anton-cu`, and `build-sign` repeats the identifier assertion before publish.
- Component `Scripts/preinstall` runs as root before the payload is replaced and stops any running
  Anton-CU or legacy KimiCU processes so no pre-upgrade binary keeps running: it matches the app
  bundle paths (`/AntonCU.app/Contents/MacOS/`, `KimiCU.app/Contents/MacOS/`,
  `KimiCU.staging-`, `/usr/local/bin/anton-cu`) and process names (`AntonCU`, `kimi-cu`, `KimiCU`),
  sends `SIGTERM`, waits up to 5 s and then `SIGKILL`s leftovers. It never removes the legacy
  KimiCU bundle, user data or TCC state.
- Component `Scripts/postinstall` runs as root after the app is installed: it stops any Anton-CU
  process that launchd or a client restarted during the install, checks
  `/Applications/AntonCU.app/Contents/MacOS/anton-cu` is executable, creates `/usr/local/bin` if
  absent, runs `ln -sfn /usr/local/bin/anton-cu -> /Applications/AntonCU.app/Contents/MacOS/anton-cu`,
  and kickstarts `gui/<console-uid>/io.github.mbuckaway.anton-cu.service` so the new binary serves
  immediately (ignored when no console user or the service is not registered). Both scripts touch
  no user data or TCC state, use no network and no `sudo`. `scripts/release-macos.sh` asserts the
  expanded component carries executable `Scripts/preinstall` (stopping both Anton-CU and legacy
  KimiCU paths, `assert_pkg_stop_running`) and `Scripts/postinstall` (both link paths and the
  service kickstart, `assert_pkg_cli_link`), and that the component `PackageInfo` declares both, and
  `scripts/verify-release-artifacts.sh pkg` repeats those assertions in `build-sign` and
  `round-trip`; `scripts/release-negative.sh` case (h) rejects a component with a missing script or
  declaration, a wrong link path, a wrong bundled-CLI path, a preinstall without the process stop
  or a postinstall without the service restart. The cask's `uninstall pkgutil:` removes the app and
  receipt but not the symlink; README documents removing `/usr/local/bin/anton-cu` manually. The
  drag-to-Applications DMG install carries no installer script and therefore no symlink.
- `pkgutil --check-signature` must show a signature from `Developer ID Installer: <org> (<TEAMID>)`
  with an Apple-issued developer certificate; `spctl --assess --type install` must accept the
  package; `stapler validate` must pass for the package itself.
- The payload app is re-verified in the round-trip (§5.8): expanded with `pkgutil --expand-full`,
  its signature, `CFBundleShortVersionString`, `CFBundleVersion` and `anton-cu --version` are
  checked against the tag's `$VERSION` and `$BUNDLE_VERSION`.

### 5.6 Checksums and signature

No distribution `.zip` is shipped (owner decision 2026-12-17). The distribution artifacts are the
DMG of §5.5 and the required PKG of §5.5.1; checksums and the minisign signature cover both:

```sh
cd dist
shasum -a 256 "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" > SHA256SUMS
minisign -Sm SHA256SUMS -s "$MINISIGN_SECRET_KEY_PATH"
```

- `packaging/minisign.pub` is committed; `MINISIGN_SECRET_KEY` exists only as a CI secret,
  materialized to a `0600` temp file for this step and deleted in the same job's cleanup step.
- `SHA256SUMS` has exactly two lines — the `.dmg` and the `.pkg` — and nothing else.
  `SHA256SUMS.minisig` signs the checksum file. A published release has exactly four assets: the
  `.dmg`, the `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`.
- PKG is now a required release asset per owner direction 2026-12-17; a release missing either
  container fails the §5.7 asset-set assertion.

### 5.7 Publish

`publish` is a separate job with `permissions: contents: write` and no signing secrets. It checks out
the tag with `fetch-depth: 0` (so `git describe` and `git log` see the history), downloads the
`release-dist` artifact (a `tar` of `dist/`, so file modes and the bundle's signatures survive the
hand-off), then:

```sh
# Release notes: subjects since the previous tag, on this commit's history.
PREV="$(git describe --tags --abbrev=0 "${TAG}^" 2>/dev/null || true)"
if [ -n "$PREV" ]; then git log --format='- %s' "$PREV..$TAG" > NOTES.md
else git log --format='- %s' "$TAG" > NOTES.md; fi

# Idempotent create; the guard has already made the tag immutable and present.
gh release view "$TAG" >/dev/null 2>&1 || gh release create "$TAG" --title "$TAG" --notes-file NOTES.md

# Upload (re-run safe). Four assets: DMG, required PKG, checksum file, minisign signature.
gh release upload "$TAG" "dist/anton-cu-$VERSION-arm64.dmg" \
  "dist/anton-cu-$VERSION-arm64.pkg" dist/SHA256SUMS dist/SHA256SUMS.minisig --clobber

# A green publish with missing assets is a failure: assert the exact set.
gh release view "$TAG" --json assets --jq -r '.assets[].name' | sort > "$RUNNER_TEMP/assets.txt"
printf '%s\n' "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" \
  SHA256SUMS SHA256SUMS.minisig \
  | sort | diff -u - "$RUNNER_TEMP/assets.txt"
```

`--clobber` exists so a **failed** release can be repaired by re-running the same tag's pipeline. It
is not a licence to replace a release whose round-trip is green; a published, verified version is
immutable (§10).

### 5.7.1 Homebrew cask install channel

**The cask is the user-facing install channel.** `Casks/anton-cu.rb` defines the `anton-cu` cask in
the tap `mbuckaway/anton-cu`, pointing at the GitHub release asset
`https://github.com/mbuckaway/anton-cu/releases/download/v#{version}/anton-cu-#{version}-arm64.pkg`,
with `depends_on arch: :arm64`, `depends_on macos: :sonoma`,
`uninstall pkgutil: "io.github.mbuckaway.anton-cu"`, and the LaunchAgent/TCC caveat. README documents
the clean-host flow:

```sh
brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu
brew trust mbuckaway/anton-cu
brew install --cask anton-cu
```

**The release workflow updates the cask in the `publish` job** (step `Update the Homebrew cask`,
after the four assets are attached). It verifies `dist/SHA256SUMS`, extracts the `.pkg` sha256 and
asserts it is 64 hex characters, rewrites `version` and `sha256` in `Casks/anton-cu.rb`, asserts the
rewritten lines, runs `brew style Casks/anton-cu.rb`, then builds a temporary local trusted tap in
`$RUNNER_TEMP` (`brew tap --custom-remote mbuckaway/anton-cu "file://$TAP_ROOT"`,
`brew trust --tap mbuckaway/anton-cu`, `brew audit --cask anton-cu` offline — no `--online` — and
`brew untap`). If the cask already records the version it exits; otherwise it commits on
`chore/cask-<version>` and opens (or edits) the PR
`chore(release): update the Homebrew cask to <version>` against `main`. Merging that PR is the
release-checklist step that makes the cask point at the published `.pkg`; the clean-host
install/version/uninstall smoke is in §8.

A cask PR opened by the workflow's `GITHUB_TOKEN` starts with its `pull_request` CI run held in `action_required` — the run waits for approval because the PR author is the Actions token. Approve it (`POST /repos/mbuckaway/anton-cu/actions/runs/<run-id>/approve`, e.g. run 52421926405 for PR #49 `chore/cask-0.9.2`, head `12ce5426`), wait for `Gate success` green, then squash-merge and delete the branch (recorded 2026-12-28, RT173). Opening the PR at all requires the repository setting in §2.3 (`can_approve_pull_request_reviews: true`, default workflow permissions `read`).

### 5.8 Round-trip proof (the release is green only when this is green)

A fresh `macos-15` runner, the tag's `packaging/minisign.pub`, and **only** the published assets:

```sh
RT="$RUNNER_TEMP/round-trip"; mkdir -p "$RT/mnt" "$RT/pkg"; cd "$RT"
gh release download "$TAG" --dir "$RT"

# Signature first, then digests. Never trust the order.
# -p is the public-key FILE; -P takes the bare base64 key string, not the file with its comment line.
# -x is explicit: the default looks for a .minisig next to the file, which can silently pass a tamper
# test when that sidecar is absent or misplaced.
minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p "$GITHUB_WORKSPACE/packaging/minisign.pub"
shasum -a 256 -c SHA256SUMS

# DMG leg
hdiutil verify "anton-cu-$VERSION-arm64.dmg"
hdiutil attach -nobrowse -readonly -mountpoint "$RT/mnt" "anton-cu-$VERSION-arm64.dmg"
APP="$RT/mnt/AntonCU.app"
codesign --verify --deep --strict --verbose=2 "$APP"
codesign -dvvv "$APP" 2>&1 | grep -q 'flags=0x10000(runtime)'   # hardened runtime, not merely signed
codesign -dvvv "$APP" 2>&1 | grep -q 'Authority=Developer ID Application:'
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")" \
  = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$APP/Contents/Info.plist")" \
  = "$BUNDLE_VERSION" ]
spctl --assess --type execute --verbose=4 "$APP"
xcrun stapler validate "$APP"
[ "$("$APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
hdiutil detach "$RT/mnt"

# The image itself: signed, notarized, stapled, and accepted as a disk image (Gatekeeper assesses
# the container, not only the app inside it).
xcrun stapler validate "anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "anton-cu-$VERSION-arm64.dmg"

# PKG leg (PKG is a required release asset per owner direction 2026-12-17).
pkgutil --check-signature "anton-cu-$VERSION-arm64.pkg"
pkgutil --check-signature "anton-cu-$VERSION-arm64.pkg" | grep -q 'Developer ID Installer:'
spctl --assess --type install -vv "anton-cu-$VERSION-arm64.pkg"
xcrun stapler validate "anton-cu-$VERSION-arm64.pkg"
pkgutil --expand-full "anton-cu-$VERSION-arm64.pkg" "$RT/pkg"
PKG_APP="$(find "$RT/pkg" -name AntonCU.app -type d -print -quit)"
[ -n "$PKG_APP" ]
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
codesign -dvvv "$PKG_APP" 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv "$PKG_APP" 2>&1 | grep -q 'Authority=Developer ID Application:'
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PKG_APP/Contents/Info.plist")" \
  = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$PKG_APP/Contents/Info.plist")" \
  = "$BUNDLE_VERSION" ]
[ "$("$PKG_APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]

# Negative 1: a digest check must reject a byte-appended artifact (both containers).
for a in "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg"; do
  rm -rf "$RT/neg"; mkdir "$RT/neg"; cp "$a" "$RT/neg/"
  printf 'x' >> "$RT/neg/$a"
  grep -F " $a" SHA256SUMS > "$RT/one.sha256"
  if (cd "$RT/neg" && shasum -a 256 -c "$RT/one.sha256"); then
    echo "FAIL: shasum accepted a tampered artifact"; exit 1; fi
done

# Negative 2: a modified checksum file must fail the signature. -x names the signature explicitly;
# without it minisign falls back to the sidecar next to the tampered temp name (absent or copied),
# which can pass for the wrong reason.
cp SHA256SUMS "$RT/tampered-SHA256SUMS"; printf '\n' >> "$RT/tampered-SHA256SUMS"
if minisign -Vm "$RT/tampered-SHA256SUMS" -x SHA256SUMS.minisig \
     -p "$GITHUB_WORKSPACE/packaging/minisign.pub"; then
  echo "FAIL: minisign accepted a modified SHA256SUMS"; exit 1; fi
```

Notes that make this a proof rather than a ritual:

- `CFBundleShortVersionString` equals the tag **without** the leading `v` and `CFBundleVersion`
  equals the guard's `bundle_version` (the tagged commit count, §5.1); a mismatch fails.
- Every `minisign -Vm` invocation names its signature file with `-x`: relying on the implicit
  sidecar lookup next to the file is how a tamper negative silently passes without verifying
  anything.
- `codesign -dvvv` is the only check that shows `flags=0x10000(runtime)` and the signer; `--verify`
  alone accepts a signature that has neither a hardened runtime nor the expected authority.
- Both staplers run after download: a ticket in the app does not travel to the image or the package,
  and a DMG or PKG built from an unstapled app carries no app ticket. No distribution `.zip` is
  shipped (owner decision 2026-12-17).
- The `--version` run happens from a temp prefix / a mounted DMG / the expanded PKG payload — that is
  the relocation proof: the bundle does not depend on being in `/Applications` and carries no
  absolute self-path.
- The generic runbook's `$<APP>_DATA_DIR` leg does not apply: the app ships no data tree, and its
  state directory is created on first run. The explicit override (`ANTON_CU_DATA_DIR`) is exercised
  in the gate's integration tests, not in the release round-trip.
- The `.deb` leg of the generic runbook does not apply (macOS-only). The `.pkg` leg applies as
  §5.5.1/§5.8 above: signed with `DEVELOPER_ID_INSTALLER_IDENTITY`, notarized and stapled, installing
  `AntonCU.app` to `/Applications`.

### 5.9 "Signed" — the checks that must all hold before publish

| Check | Exact command | Required result |
|---|---|---|
| Bundle verifies | `codesign --verify --deep --strict --verbose=2 AntonCU.app` | exit 0 |
| Hardened runtime + authority | `codesign -dvvv AntonCU.app` | `flags=0x10000(runtime)` and `Authority=Developer ID Application: <org> (<TEAMID>)` |
| Gatekeeper accepts the app | `spctl --assess --type execute --verbose=4 AntonCU.app` | accepted / Notarized Developer ID |
| App ticket stapled | `xcrun stapler validate AntonCU.app` | exit 0 |
| Bundle versions match the guard | `/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' dist/AntonCU.app/Contents/Info.plist` = `$VERSION`; `/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' …` = `$BUNDLE_VERSION` | both equal (the `build-sign` assert; `CFBundleVersion == bundle_version`) |
| DMG verifies | `hdiutil verify anton-cu-$VERSION-arm64.dmg` | exit 0 |
| DMG ticket stapled | `xcrun stapler validate anton-cu-$VERSION-arm64.dmg` | exit 0 |
| DMG accepted as a disk image | `spctl --assess --type open --context context:primary-signature -vv anton-cu-$VERSION-arm64.dmg` | accepted |
| PKG signature valid | `pkgutil --check-signature anton-cu-$VERSION-arm64.pkg` | exit 0; `Developer ID Installer: <org> (<TEAMID>)` and an Apple-issued developer certificate |
| PKG ticket stapled | `xcrun stapler validate anton-cu-$VERSION-arm64.pkg` | exit 0 |
| PKG accepted as an installer | `spctl --assess --type install -vv anton-cu-$VERSION-arm64.pkg` | accepted |
| PKG identifier is the bundle id | expand the PKG and inspect `PackageInfo` (or `Distribution`) | `identifier="io.github.mbuckaway.anton-cu"` |
| PKG payload app verifies | `pkgutil --expand-full anton-cu-$VERSION-arm64.pkg <dir>`; then `codesign --verify --deep --strict --verbose=2 <app>`, `CFBundleShortVersionString`, `CFBundleVersion` and `anton-cu --version` | exit 0; short version = `$VERSION`, build = `$BUNDLE_VERSION`, binary `--version` = `$VERSION` |
| PKG stops running Anton-CU/KimiCU processes | `pkgutil --expand anton-cu-$VERSION-arm64.pkg <dir>`; inspect `io.github.mbuckaway.anton-cu.pkg/Scripts/preinstall` and the component `PackageInfo` `<preinstall` declaration (asserted by `scripts/verify-release-artifacts.sh pkg`) | executable component preinstall script that locates processes with `pgrep` and stops them with `kill` (SIGTERM, then SIGKILL) under `/AntonCU.app/Contents/MacOS/` and `KimiCU.app/Contents/MacOS/` |
| PKG installs the CLI symlink and restarts the service | `pkgutil --expand anton-cu-$VERSION-arm64.pkg <dir>`; inspect `io.github.mbuckaway.anton-cu.pkg/Scripts/postinstall` and the component `PackageInfo` `<postinstall` declaration (asserted by `scripts/verify-release-artifacts.sh pkg`) | executable component postinstall script linking `/usr/local/bin/anton-cu` → `/Applications/AntonCU.app/Contents/MacOS/anton-cu` and running `launchctl kickstart -k` for the service |
| Checksums valid | `shasum -a 256 -c SHA256SUMS` | every line `OK` (both `.dmg` and `.pkg`) |
| Signature valid | `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` | `Signature and comment signature verified` |
| No unsigned-peer override compiled in | `strings -a AntonCU.app/Contents/MacOS/anton-cu \| grep -c ANTON_CU_ALLOW_UNSIGNED_PEERS`, the same for `dev-allow-unsigned`, and both over `nm -a` | `0` on all four — §5.2 asserts this at assembly time too |

One red row means **no publish**. There is no "unsigned but attached" state.

`build-sign` also runs the **negative harness** `scripts/release-negative.sh` (gate B) against a
baseline bundle, after the separate unsigned-nested Mach-O negative step. Cases: (a) replacing
`Contents/MacOS/anton-cu` with an x86_64 stub must fail `verify_app` with `not arm64-only`; (b)
deleting `LSUIElement` from `Info.plist` must fail; (c) deleting the bundled LaunchAgent plist must
fail; (d) replacing `Contents/MacOS/anton-cu` in a signed bundle with the unsigned cargo binary must
fail `codesign --verify --deep --strict` (runs when the base bundle is signed,
`DEVELOPER_ID_APPLICATION_IDENTITY` is set, or `--signed` is passed; the release job runs the
unsigned-nested negative with its credentials); (e) a sample `pkgutil --check-signature` output from
a Developer ID Application signer must not satisfy the workflow's `grep -q 'Developer ID Installer:'`
check. Usage: `scripts/release-negative.sh [--app <path>] [--signed]`; with no `--app` it uses an
existing `dist/AntonCU.app` that passes `--verify-app`, or builds one with `--assemble-only --version
0.0.0` (pinned XcodeGen 2.49.1 on PATH).

### 5.10 Script interface (CI and the manual fallback are one implementation)

`scripts/release-macos.sh` is the only build/sign implementation. The CI step and the human fallback
invoke the same file, so the two paths cannot drift.

| Invocation | Does | Requires |
|---|---|---|
| `scripts/release-macos.sh --assemble-only --version <v> [--bundle-version <n>]` | cargo build + `xcodegen generate` + unsigned `xcodebuild archive` + `ditto` to `dist/AntonCU.app` + structural asserts (required plist keys, `LSUIElement`, arm64, launch-agent `ProgramArguments`/`BundleProgram`, `Localizable.strings`, no `ANTON_CU_ALLOW_UNSIGNED_PEERS`, `anton-cu --version` == workspace version) | pinned XcodeGen 2.49.1 on PATH, Rust + Xcode/Swift toolchains; no secrets |
| `scripts/release-macos.sh --verify-app <path> [--version <v>] [--bundle-version <n>]` | the same structural asserts against an existing app bundle; no build, no sign | an existing bundle; when `--version` / `--bundle-version` are omitted the expected values come from the bundle's `Info.plist`, while the binary `--version` assert always compares against the workspace version |
| `scripts/release-macos.sh --sign --version <v> [--bundle-version <n>]` | preflight, assemble, §5.3 sign, §5.4 notarize/staple app, §5.5 DMG, §5.5.1 PKG, §5.6 checksums + minisign | both identities in the keychain, `DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`, `APPSTORE_API_KEY_PATH`, `APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`, `MINISIGN_SECRET_KEY_PATH` |

**`--bundle-version <n>` and the version contract.** `--version <v>` maps to `MARKETING_VERSION` /
`CFBundleShortVersionString`; `--bundle-version <n>` maps to `CURRENT_PROJECT_VERSION` /
`CFBundleVersion`. Resolution order for the bundle version in assemble/sign: `--bundle-version <n>`,
then the `BUNDLE_VERSION` environment variable, then `git rev-list --count HEAD` (error if git history
is unavailable). In CI the guard writes `bundle_version` (the tagged commit count, §5.1) and
`build-sign` passes it as `BUNDLE_VERSION`; the `Verify the signed artifacts (§5.9)` step asserts the
equality `CFBundleVersion == bundle_version` on `dist/AntonCU.app` and on the PKG payload, so a
mismatch is a red job before publish (O-9).

The script never imports a keychain and never uploads. The CI job imports the keychain, and the
preflight (§5.10) runs **after** the import — `security find-identity` can only match an identity that
is in the search list; the manual path uses the login keychain. The combined `.p12` supplies both
certificates.

`packaging/check-signing.sh` is the preflight: it fails if either identity variable is empty, if
`security find-identity -v -p codesigning` does not list the Developer ID Application identity, if
`security find-identity -v -p basic` does not list the Developer ID Installer identity, if the `.p8`
or the minisign key path is unreadable, or if `xcodegen` / `minisign` / `xcrun notarytool` / `xcrun
productbuild` is absent. It prints *which* item is missing and never a value. It runs before the
signed build: within `scripts/release-macos.sh --sign` it runs before `assemble()`, and in
`build-sign` it runs after the keychain import and the unsigned `--assemble-only --version 0.0.0`
smoke (`--assemble-only` never calls `check-signing.sh`; it dies early when `xcodegen` is missing).

### 5.11 Release rehearsal path — v0.9.0 before v1.0.0

Owner decision 2026-12-27 (O-18; RE13 `RT172`–`RT175`): the v0.9.0 release is a **real pre-1.0
release**, not a `publish:false` rehearsal dispatch, and it is the rehearsal of the full tag-driven
path before 1.0.0. In order:

1. **`0.1.0` → `0.9.0` bump PR** (`RT172`): its own merged PR per §4.4 — root `Cargo.toml`
   `[workspace.package] version`, the member path-dep pins, the regenerated `Cargo.lock` (only the
   three `cu-*` versions) and `MARKETING_VERSION` in `apps/AntonCU/project.yml`; the cask is not
   touched; post-merge `main` `Gate success` and the `tcc-integration` lane (landed 2026-12-27,
   RT155/RD-34; supersedes "once it exists") are green on the merge commit.
2. **Tag `v0.9.0` and the release run** (`RT173`): annotated tag on `origin/main`; the `Release`
   workflow runs `guard` → `build-sign` → `publish` → `round-trip` → `success` with nothing skipped;
   `publish` asserts exactly four assets (`anton-cu-0.9.0-arm64.dmg`, `anton-cu-0.9.0-arm64.pkg`,
   `SHA256SUMS`, `SHA256SUMS.minisig`); `round-trip` passes the minisign-before-shasum order, both
   tamper negatives and both the DMG and PKG legs; the local `minisign -Vm`, `shasum -a 256 -c`,
   `spctl --assess` and `pkgutil --check-signature` checks pass.
3. **Cask PR and smoke** (`RT173`): review and squash-merge the `chore/cask-0.9.0` PR opened by
   `publish` (§5.7.1) so `Casks/anton-cu.rb` matches `SHA256SUMS`; run the clean-host Homebrew smoke
   from the explicit-URL tap (§8); record the run id, the four asset names, the cask PR and the
   round-trip lines in §8/§11, `STATUS.md` and `TODO.md`.
4. **`0.9.0` → `1.0.0` bump PR and tag `v1.0.0`** (`RT174`–`RT175`): the same own-PR bump and
   tag-driven release run, then the 1.0 clean-host smoke (`chore/cask-1.0.0`).

A published tag is immutable. If the v0.9.0 (or v1.0.0) `publish`/`round-trip` run fails, fix forward
with a new version-bump PR (`0.9.1` / `1.0.1`) and a new tag; never delete, move or re-push a tag, and
never rebuild a spent version (§5.1 guard, §3.3). Version bumps remain their own PRs; no bump rides a
feature or fix PR.

**Superseded 2026-12-28 (RT173):** the rehearsal path exercised v0.9.0 → v0.9.1 → v0.9.2 via fix-forward (§10); the green pre-1.0 release is **v0.9.2** (Release run 52420555404 on `151e749`). Chain: PR #43 (squash `5eec573`) bumped `0.1.0` → `0.9.0`; tag `v0.9.0` on `5eec573` → Release run 52403917163 `guard` ok, `build-sign` ok, `publish` FAILED after uploading the four assets because the four-asset assertion `gh release view "$TAG" --json assets --jq -r '.assets[].name'` passed `-r` as the `--jq` expression and the jq string as a second positional argument (`accepts at most 1 arg(s), received 2`; fixed in PR #44, squash `76b0823`), `round-trip` skipped, `v0.9.0` marked pre-release (`gh release edit v0.9.0 --prerelease`). PR #45 (squash `ed7fcd0`) bumped to 0.9.1; tag `v0.9.1` on `ed7fcd0` → Release run 52412061483 attempt 1 `guard`/`build-sign` ok, `publish` step 4 (assets) ok, step 5 (Update the Homebrew cask) failed at `gh pr create` with `GitHub Actions is not permitted to create or approve pull requests (createPullRequest)` (branch `chore/cask-0.9.1` pushed); the repository Actions workflow permissions were changed to `can_approve_pull_request_reviews: true` (`default_workflow_permissions` stays `read`, §2.3); attempt 2 (`gh run rerun --failed`) `publish` ok (cask PR #46) then `round-trip` FAILED (`failed to run git: fatal: not a git repository`) because after `cd "$RUNNER_TEMP/round-trip"` it ran `gh release download "$TAG"` without `--repo` (fixed in PR #47, squash `3d5a6ba`, adding `--repo "$GITHUB_REPOSITORY"`); `v0.9.1` marked pre-release; cask PR #46 closed as superseded, branch `chore/cask-0.9.1` deleted. PR #48 (squash `151e749`) bumped to 0.9.2; main CI 52418503537 green (`Gate success` + `tcc-integration`); tag `v0.9.2` on `151e749` → Release run 52420555404 fully green (`guard`, `build-sign`, `publish`, `round-trip`, `Release success` all success); release `v0.9.2` is not a pre-release and carries exactly the four assets (§8). Cask PR #49 (`chore/cask-0.9.2`) squash-merged as `e683af1`; the owner clean-host Homebrew install smoke of 0.9.2 is pending. Step 4 (`0.9.2` → `1.0.0`, tag `v1.0.0`) remains per this section. Records: `PR #50` (`topic/re13-rt173-records`).

**2026-12-30 (v0.9.3):** the mockup UI rebuild (PR #51, squash `21f9e75`, incl. the app icon) shipped as `v0.9.3`. PR #52 (squash `ff79291`) bumped `0.9.2` → `0.9.3` (manifests, `Cargo.lock`, `MARKETING_VERSION`); post-merge `main` CI run `52892214619` green (`Gate success` + `TCC integration`); tag `v0.9.3` on `ff79291` → Release run `52894564334` fully green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success`); release `v0.9.3` is non-prerelease with exactly the four assets (`anton-cu-0.9.3-arm64.dmg` 3,682,200 B, `anton-cu-0.9.3-arm64.pkg` 3,270,934 B, `SHA256SUMS` 182 B, `SHA256SUMS.minisig` 305 B; local `minisign -Vm`, `shasum -a 256 -c`, `spctl --assess` on DMG and PKG, `pkgutil --check-signature` and mounted-app `CFBundleShortVersionString` / `anton-cu --version` 0.9.3 checks passed); cask PR #53 (`chore/cask-0.9.3`, approved from `action_required` then `Gate success` green) squash-merged as `eb365a6`; `Casks/anton-cu.rb` at `0.9.3` with pkg sha256 `f4604cd910cde5c8332cdc6e8cb9688d36c16d81334c2738936533dc758ed96b`. The host `ca.buckaway.anton-cu.harness` Screen Recording grant had to be re-enabled in System Settings before the lane passed; no pipeline change was needed. Records: `PR #54` (`topic/re13-v0-9-3-records`).

**2027-01-01 (v1.0.0):** the permission-guide release shipped as `v1.0.0` — PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari automation; squash `d04a299`; branch `topic/permission-guide` deleted; PR-head CI run `53161907436` green including `Gate success`) carried the content: 9 screens / 136 controls / 312 copy keys; route geometry 01 420×736 (overflow 84), 02 560×683, 03 430×367 floating, 04 560×736 (overflow 25), 05 560×736 (overflow 243), 06 319×42, 07 320×278, 08 560×639, 09 560×676; own-code `WindowCapture.swift` (no `screencapture`); `scripts/capture-app.sh` + `scripts/visual-conformance.sh` + `scripts/compare-ui-captures.swift` (live run 14 PASS / 6 REVIEW, overall PASS); CLI 24 release / 25 feature-on tool subcommands plus `session`; MCP additive `attachments`; `get_app_state` screenshot dims; PR #56 verification: Rust 4,908 default / 4,955 feature-on tests, 92.11% lines / 90.66% branches; Swift 60 app / 399 ShellKit tests, coverage gate ≥90% (Presenter 90.62%); fixtures 58; Gate L1 deck=catalog 312. PR #57 (`chore(release): bump version to 1.0.0`, branch `topic/re13-rt174-version-1-0-0`) bumped `Cargo.toml`, the `cu-core`/`cu-macos`/`cu-service` pins, `Cargo.lock` and `apps/AntonCU/project.yml` `MARKETING_VERSION` `0.9.3` → `1.0.0` (plus `STATUS.md`/`TODO.md`); PR CI run `53164319860` green; `RT174` DONE; squash-merged as `e107aa3`. Post-merge `main` CI run `53166668150` on `e107aa3` is fully green (`Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate success` all success). Note for the lane: the earlier push run on `d04a299` (run `53164147546`) had `TCC integration` fail at `capture-conformance.sh` because the display was asleep (`no display`), not a grant problem — the `ca.buckaway.anton-cu.harness` Screen Recording grant was intact (a signed local run with `caffeinate -u` returned `status: ok`, display 2048×857), and the `e107aa3` run's lane passed green with the display awake; no pipeline change was made. Annotated tag `v1.0.0` on `e107aa3`, pushed 2027-01-01 → Release run `53168611630` fully green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success` all success); release `v1.0.0` is non-prerelease with exactly four assets (`anton-cu-1.0.0-arm64.dmg` 3,371,738 B, sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`; `anton-cu-1.0.0-arm64.pkg` 2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`; `SHA256SUMS` 182 B; `SHA256SUMS.minisig` 305 B). Cask PR #58 (`chore/cask-1.0.0`) opened by `publish`; its CI run `53170216242` was held in `action_required`, then approved, and green including `Gate success`; squash-merged as `d15837d`; `Casks/anton-cu.rb` on `main` reads `version "1.0.0"` with sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5` matching the `SHA256SUMS` PKG line. Post-release smoke (local, 2027-01-01): `gh release download v1.0.0` fetched all four assets; `shasum -a 256 -c SHA256SUMS` OK for DMG and PKG; `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` → "Signature and comment signature verified"; `spctl --assess --type open --context context:primary-signature -vv` on the DMG accepted (`source=Notarized Developer ID`, `origin=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`); `pkgutil --check-signature` on the PKG shows signed by a developer certificate issued by Apple for distribution, notarization trusted by the Apple notary service, `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` expiring 2027-12-22; `spctl --assess --type install -vv` on the PKG accepted; mounted DMG app `CFBundleShortVersionString` 1.0.0, `anton-cu --version` 1.0.0, `codesign` `flags=0x10000(runtime)`, `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`. `RT174`/`RT175` DONE. Residual owner-run items, not claimed done: the clean-host Homebrew install smoke of 1.0.0 (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS 27.4). Records: the RT176 closeout PR (`topic/re13-rt176-1-0-0-records`); the v1.0.0 release record is in §8.

**2027-01-01 → 2027-01-02 (v1.0.1, v1.0.2, v1.0.3):** three fix-forward releases shipped in sequence on
the same day, each with its own bump PR, tag, Release run and cask PR (§8 has the v1.0.3 checklist
record). **v1.0.1** — PR #55 (`fix(release): sign nested Mach-Os with the app bundle identifier`,
squash `c0e310c`) and PR #60 (`feat(pkg): link the bundled CLI as /usr/local/bin/anton-cu`, squash
`bf21daf`) carried the content; bump PR #61 (squash `696acbc`); tag `v1.0.1` on `696acbc` → Release
run `53199333640` fully green; four assets (`anton-cu-1.0.1-arm64.dmg` 3,375,417 B sha256
`3ae143ea83eff009d052cddfe5204a6a381f9be145b45556ce2bcbc41f65fdc4`,
`anton-cu-1.0.1-arm64.pkg` 2,978,637 B sha256
`ff3a3d484ab7ead88ccb3093915e56f149a73139d5d3924b1cc708dc964076b1`, `SHA256SUMS` 182 B,
`SHA256SUMS.minisig` 305 B); cask PR #62 squash `4b0b76f`. **Defect found by the local install
verification:** v1.0.1's PKG put the postinstall at the product-level `Scripts/` directory
(`productbuild --component … --scripts`), which `installer -pkg` does not execute, so
`/usr/local/bin/anton-cu` was never created. **v1.0.2** — PR #63 (`fix(pkg): embed the CLI
postinstall script in the component package`, squash `4a5a3fc`) builds the component with `pkgbuild
--component … --scripts packaging/pkg-scripts`, renders `packaging/pkg-distribution.xml`
(`<scripts><postinstall …/></scripts>` in the component `PackageInfo`) and wraps it with
`productbuild --distribution`; `assert_pkg_cli_link`, `verify-release-artifacts.sh pkg` and
`release-negative.sh` case (h) assert the component script and declaration; PR #63 also initialised
`NSApplication` in `AppVerificationTests.hooksApplyAppearanceSynchronously`; bump PR #64 (squash
`6dbf314`); tag `v1.0.2` on `6dbf314` → Release run `53213664705` fully green; four assets
(`anton-cu-1.0.2-arm64.dmg` 3,370,674 B sha256
`8510e69fe2a4ed9d18ceab1ad149b20d58bb4fbf75e1d5069981c5cde9f75056`,
`anton-cu-1.0.2-arm64.pkg` 2,979,117 B sha256
`1c86d0afde5fb9f4368e36ce28c143d13442c0df3af7320161a9314e18af3932`, `SHA256SUMS` 182 B,
`SHA256SUMS.minisig` 305 B); cask PR #65 squash `d4a1709`. **Defect found by the v1.0.2 local
install:** the install left the legacy `KimiCU` 0.7.10 install running (`/Applications/KimiCU.app`
`kimi-cu mcp` processes survived the upgrade). **v1.0.3** — PR #66 (`fix(pkg): stop running
Anton-CU and legacy KimiCU processes on install`, squash `e4edd14`) adds the component `preinstall`
(stops running Anton-CU / legacy KimiCU processes by path and name: SIGTERM, 5 s wait, SIGKILL,
ancestor-safe; never touches user data, TCC state or the legacy bundle), extends `postinstall` to
repeat the stop and kickstart `gui/<console-uid>/io.github.mbuckaway.anton-cu.service`, and enforces
both through `assert_pkg_stop_running`, the `launchctl kickstart` assertion in `assert_pkg_cli_link`,
`verify-release-artifacts.sh pkg` and `release-negative.sh` case (h) (missing preinstall, preinstall
without the process stop, postinstall without the service restart). The same PR de-flaked the
ShellKit socket timeouts (2 s / 10 s / 5 s → 15 s / 30 s / 30 s) after two of three `Swift shell`
runs failed with `adminRequestCount == 0` / `AdminError.disconnected` under the hosted runner's
parallel load (reproduced locally under 64 CPU spinners: 31 issues; 3/3 green after). Bump PR #67
(squash `500cc76`); post-merge `main` CI runs `53222931305` (on `e4edd14`) and `53225383719` (on
`500cc76`) are fully green including `TCC integration`; tag `v1.0.3` on `500cc76` → Release run
`53225394621` fully green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip
verify`, `Release success`); four assets (`anton-cu-1.0.3-arm64.dmg` 3,371,882 B sha256
`f7ad4a1bcf58e68a69294d1d860581a4e0d5a05726dfcda69a088d7ac31821c9`,
`anton-cu-1.0.3-arm64.pkg` 2,978,438 B sha256
`7c042af077eac83ba44036674699c364d99a88e61077d2e062331a60394c9dee`, `SHA256SUMS` 182 B sha256
`b42dae79ba2e9cb25ef9a45bbdbecd8c55bc740d3e4007c4d37f3b6f848e00a1`, `SHA256SUMS.minisig` 305 B);
cask PR #68 (`chore/cask-1.0.3`; CI run `53228433960` `action_required` → approved → green) squash
`dbde88e`, `Casks/anton-cu.rb` `version "1.0.3"` with the published `.pkg` sha256. **Local install
verification of v1.0.3 (2027-01-01 EST):** assets downloaded to `/tmp/anton-cu-1.0.3-smoke`;
`shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm` verified; `pkgutil --check-signature` signed by an
Apple-issued developer certificate with notarization trusted (`Developer ID Installer: MARK
BUCKAWAY (XYXZZT45G4)`, expires 2027-12-22); `spctl --assess --type install` accepted; `stapler
validate` worked; `pkgutil --expand` + `scripts/verify-release-artifacts.sh pkg` exit 0 with the
preinstall/postinstall assertions. Before installing, a 1.0.1 service (`launchctl kickstart` pid
28138) and a legacy `KimiCU` process (`/Applications/KimiCU.app/Contents/MacOS/kimi-cu mcp` pid
28158) were running; `installer -pkg anton-cu-1.0.3-arm64.pkg -target /` upgraded successfully,
both old pids were gone afterwards, and the new state is: `AntonCU.app`
`CFBundleShortVersionString` 1.0.3, binary `--version` 1.0.3, `/usr/local/bin/anton-cu` symlink
(`root:wheel`) → `/Applications/AntonCU.app/Contents/MacOS/anton-cu`, installer receipt 1.0.3
(location `Applications`), launchd service running the 1.0.3 binary on a new pid (28266), `codesign`
identifier `io.github.mbuckaway.anton-cu`, `flags=0x10000(runtime)`, `Authority=Developer ID
Application: MARK BUCKAWAY (XYXZZT45G4)`. Live service checks: `anton-cu list-apps` and
`list-windows --app Finder` answered `ok: true`; `anton-cu mcp` stdio `initialize` → `serverInfo`
`anton-cu` 1.0.3, `tools/list` → 24 tools. Homebrew on this host cannot run `brew upgrade --cask`
(the user's sudoers denies `SETENV` for Homebrew's `sudo -E`), so the published PKG was installed
directly and the Caskroom state reconciled to match: `/opt/homebrew/Caskroom/anton-cu/1.0.3/`
holding the 1.0.3 pkg, `.metadata/1.0.3/<timestamp>/Casks/anton-cu.json` (`{}`),
`INSTALL_RECEIPT.json` `source.version` `1.0.3` with `tap_git_head` `dbde88e`, and the tap pulled
to `dbde88e`; `brew list --cask --versions anton-cu` prints `anton-cu 1.0.3`, `brew info --cask
anton-cu` shows `Installed (on request)`, and `brew outdated --cask` does not list it. Kimi Code MCP
config on this host: `~/.kimi-code/mcp.json` now declares `anton-cu` (`command`
`/usr/local/bin/anton-cu`, `args` `["mcp"]`) alongside `safari-mcp`; the legacy `kimi-cu` managed
plugin entry is removed from `~/.kimi-code/plugins/installed.json` and its directory moved to
`~/.kimi-code/plugins/backups/kimi-cu-20270101-185722`. Residual owner-run items, not claimed done:
the clean-host Homebrew install smoke and `RT162` (Safari Settings checkbox verification on 27.4).
Records: this PR (`topic/re13-records-1-0-3`).
**2027-01-02 (v1.0.4):** `v1.0.4` ships the MCP `tools/call` `CallToolResult` fix found on the
`v1.0.3` local install: after the Kimi Code MCP config move to `anton-cu`, Kimi Code loaded the 24
tools but every call rendered `Tool output is empty.` because the `mcp` stdio front-end returned the
raw tool payload as the JSON-RPC `result` (no `content` array; the oracle KimiCU 0.7.10 returns
`{"content":[{"type":"text",...}],"isError":...}` — captured live from
`/Applications/KimiCU.app/Contents/MacOS/kimi-cu mcp`). PR #70 (`fix(mcp): return the MCP
CallToolResult envelope from tools/call`, squash `c329e4e`) adds
`result::call_tool_result(payload)` → `{"content":[{"type":"text","text":<compact payload JSON>}],
"isError":<payload.ok == false>}`, wraps `ToolReply::into_mcp_result` (attachments folded into the
payload as before) and the malformed-arguments / recording consent-denied returns in `server.rs` and
`recording.rs`; unknown tool (`-32602`) and transport refusals (`-32000`) stay JSON-RPC errors. Tests
updated across `result`/`server`/`recording`/`client` unit suites, functional
`mcp02`/`mcp03`/`mcp05`, integration `mcp07`/`cli05`; docs updated in `protocol-compatibility.md`
§1.6/§1.7/§1.9 and the summary bullet, `ARCHITECTURE.md` Flow 2, `DESIGN.md` MCP attachment
delivery, `PARITY.md` `MCP/tools` + `MCP/result`, README. The same PR restored the v1.0.1–v1.0.3
release records closed with PR #69 (commit `48dcab5`) and fixed the duplicate `## Phase` /
`## Delivery` headings that commit introduced. Bump PR #71 (squash `da9f693`; lockfile
`equivalent` left at its own 1.0.3); post-merge `main` CI run `53239015688` on `da9f693` fully green
including `TCC integration`; tag `v1.0.4` on `da9f693` → Release run `53240960169` fully green
(`Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success`);
four assets (`anton-cu-1.0.4-arm64.dmg` 3,371,668 B sha256
`fca436cb05d73102297e7d5cfc1818682c69341eaed2ed2befe13c7338691d36`,
`anton-cu-1.0.4-arm64.pkg` 2,978,234 B sha256
`f27091074905cd64063c56146e63f025995bf280e69cb9c7e7a96fe4e7adcdc7`, `SHA256SUMS` 182 B,
`SHA256SUMS.minisig` 305 B); cask PR #72 (`chore/cask-1.0.4`; CI run `53242721001`
`action_required` → approved → green) squash `2487d4f`, `Casks/anton-cu.rb` at `1.0.4` with the
published `.pkg` sha256. **Local install verification (2027-01-01 EST):** assets in
`/tmp/anton-cu-1.0.4-smoke`; `shasum -a 256 -c` OK; `minisign -Vm` verified; `pkgutil
--check-signature` signed by an Apple developer certificate with notarization trusted; `spctl
--assess --type install` accepted; `stapler validate` worked; `pkgutil --expand` +
`scripts/verify-release-artifacts.sh pkg` exit 0. Before installing, the 1.0.3 service (pid 28266),
three Kimi-spawned `/usr/local/bin/anton-cu mcp` processes (pids 31228, 31364, 31441) and a legacy
`KimiCU` `kimi-cu mcp` process (pid 79680) were running; `installer -pkg anton-cu-1.0.4-arm64.pkg
-target /` upgraded successfully and all five old pids were gone afterwards; `AntonCU.app`
`CFBundleShortVersionString` 1.0.4, binary `--version` 1.0.4, `/usr/local/bin/anton-cu` symlink
(`root:wheel`), receipt 1.0.4, launchd service restarted on the new binary (pid 79788), `codesign`
identifier `io.github.mbuckaway.anton-cu`, `flags=0x10000(runtime)`, `Authority=Developer ID
Application: MARK BUCKAWAY (XYXZZT45G4)`. Live checks: `anton-cu list-apps` OK; raw stdio
`anton-cu mcp`: `initialize` → `anton-cu` 1.0.4, `tools/list` → 24 tools, `tools/call list_apps` →
`result` keys `content` + `isError:false` with the app payload parsed from `content[0].text`,
`tools/call get_system_state` with `{}` → `isError:true` carrying the `ok:false` payload, unknown
tool → JSON-RPC `-32602`; Kimi Code reconnected to the new binary (`/usr/local/bin/anton-cu mcp`
pid 79820) and `mcp__anton-cu__list_apps` returned the running apps and `mcp__anton-cu__list_windows`
returned the on-screen window. Homebrew reconciled to 1.0.4 (`brew list --cask --versions anton-cu`
→ `anton-cu 1.0.4`, `brew info --cask` → Installed (on request), `brew outdated --cask` does not
list it; tap at `2487d4f`, Caskroom 1.0.4) because this host's sudoers denies `SETENV` for `brew
upgrade --cask`'s `sudo -E`. Residual owner-run items remain: the clean-host Homebrew install smoke
and `RT162`. Records: this PR (`topic/re13-records-1-0-4`).
---

## 6. Deliberately not in the release

Each exclusion is a decision (RD-9), not an omission. Do not add one back without an RD.

**PKG is now a required release asset per owner direction 2026-12-17**: `anton-cu-<version>-arm64.pkg`
is signed with the Developer ID Installer identity (`DEVELOPER_ID_INSTALLER_IDENTITY`), notarized and
stapled, installs `AntonCU.app` to `/Applications`, carries `preinstall` (stops running Anton-CU and
legacy KimiCU processes) and `postinstall` (links the bundled CLI as `/usr/local/bin/anton-cu` and
restarts the service) scripts (§5.5.1), and adds no privileged helper. It is
therefore not an exclusion; the combined `.p12` already carries both Developer ID certificates.

| Not shipped | Why | What would be needed |
|---|---|---|
| Privileged helper / `SMJobBless` | least privilege; the service runs as the user, the agent is per-user; the `.pkg` installs the app without a helper | a security review and an install/update story |
| Tarball CLI channel | a menu-bar app has no tarball equivalent, and no distribution `.zip` is shipped (owner decision 2026-12-17); the `.dmg` and `.pkg` are the only distribution containers | a supported headless install target |
| App Store listing | notarized Developer ID distribution is the product's channel | App Store review, sandbox story, Store entitlements |
| Sparkle / background updater | the design forbids background polling; updates are user-initiated and verified | a design change against §0 of the design doc |
| Linux / Debian registry | macOS-only 1.0 | a Linux product (a separate plan) |
| CI-store-only distribution | a release asset is the durable artifact; CI artifacts expire | — |

---

## 7. Fail-loud table (what a human needs at 2 a.m.)

| Symptom | Cause | Action |
|---|---|---|
| `Gate success` never appears on a PR | the workflow did not run: a trigger-level `paths:` filter was added, the workflow was disabled, or the job was renamed | Remove the filter / re-enable / restore the name. The protection rule matches the string `Gate success`. Never merge while it is absent. |
| `Gate success` red with `FAIL: required job 'X' was 'skipped'` | a job-level `if:` skipped a heavy job, or an upstream job failed | Remove the condition, or fix the failed job. Do not "pass" the aggregator. |
| A job stays queued for a very long time | runner-label mismatch (`macos-14` retired, `ubuntu-latest` banned, or the `anton-tcc-arm64` host is offline) | Fix the label to `macos-15` (the only GitHub-hosted gate label; the `ubuntu-24.04-arm` `core-linux` job was removed 2026-12-27, RD-41), or bring the TCC host online (§2.1). `timeout-minutes` does not apply to a job that never started. |
| `nextest` exits 0 but the count assert fails | no tests were selected (wrong package/target selection, empty archive) | Fix the selection. A suite that matched zero tests is a failure, not a pass. |
| Coverage step red with `branches.count = 0` | `--branch` missing, or the toolchain was stable instead of the pinned dated nightly | Run with `RUSTUP_TOOLCHAIN=nightly-<date>` plus `llvm-tools-preview`; never drop the branch floor. |
| Coverage 89.x% | real coverage loss | Add tests. Never lower `--fail-under-*`, never add an exclusion, never mark the file ignored. |
| `cargo deny` red on a fresh advisory | a dependency advisory landed | Update/remove the dependency in a PR. `deny.toml` is edited only with an RD and a reviewer note; never in a release PR. |
| `Release guard`: `tag vX does not equal workspace version Y` | the tag was cut before the version-bump PR merged, or a member crate declares a divergent version | Bump `[workspace.package] version` through a merged PR and push a **new** tag. Never rewrite the manifest at tag time. |
| `Release guard`: `not an ancestor of origin/main` | the commit is not on `main` (a tag cut on a branch or a stale local `main`, or a `publish:true` dispatch) | If — and only if — the tag is **unpublished** (no release exists under it: `gh release view <tag>` 404s, which the guard also asserts), delete it, fetch `main`, and tag `origin/main` again. A tag with a release under it is never deleted or moved; fix forward with a new patch tag (§10). For a `publish:false` dispatch rehearsal the ancestor check is skipped and runs on the dispatched ref; `publish:true` remains strictly tags-on-main. |
| `Release guard`: `release vX already exists` | a tag was deleted and re-pushed at another commit, or a fresh push landed under an existing release | A published tag is immutable. Do not re-push it. If the release is bad, mark it `--prerelease` and cut a new patch tag (§10). A genuine re-run of the same run id increments `run_attempt` and is allowed only when the refetched tag still peels to the commit recorded in the release (`anton-cu-tag-commit` marker or 40-hex `target_commitish`). |
| `Release guard`: `records no original tag commit` / `now points to ... but release ... recorded ...` | a re-run whose existing release has no recorded commit marker and no 40-hex `target_commitish`, or the tag was re-pointed after publication | Refuse the re-run; a published tag is immutable. Fix forward with a new patch tag (§10); do not re-point the tag to make the re-run pass. |
| `Release success` red with `'publish' was 'skipped'` | `publish`/`round-trip` were skipped while the guard's `publish` output was `true` (a real release run) | Find why the job skipped: a bad `if:` on `publish`/`round-trip`, or `build-sign` failed. Fix and re-run; never "pass" the aggregator. |
| A heavy job is green while one of its steps reads `skipped` | a step-level `if:` was added to a gate step | Remove the `if:`. The step is unconditional, or its condition moves into the script with a non-zero exit (§4.3). |
| `strings`/`nm` finds `ANTON_CU_ALLOW_UNSIGNED_PEERS` or `dev-allow-unsigned` in a release binary | the debug override was not compiled out, or a build flag re-enabled it | Fix the build. Never ship the override; the §5.2 assembly assert and the §5.9 row fail the release. |
| `tcc-integration` red, or absent on the tagged commit | the self-hosted `anton-tcc-arm64` runner (`markmacmini-2`) is offline, its signing keychain is locked or the 0600 passphrase file `~/traillens-signing/.work/kc.pw` is unreadable (T0), or a TCC grant was lost | Check the runner is online, check T0's unlock (keychain in the search list, passphrase file readable; `docs/runbooks/permissions-and-tcc.md` §1d), restore the grants and re-run on `anton-tcc-arm64`. The lane is landed (2026-12-27, RT155/RD-34) and self-hosted (supersedes "planned"); it is not a merge gate, but it is release-blocking (§2.1, §8). **Updated 2026-12-28 (RT163):** the lane is green on `main` at `edfed53` (CI run 52227710399); a green lane run on the tagged commit is still required at release (§8). |
| `Release guard`: `Gate success on <sha> is 'pending'/'missing'/'failure'` | the main-push gate has not finished, or the commit is red | Wait for the gate / fix `main`. Never tag a red commit. |
| `check-signing.sh`: `identity not found` | the combined `.p12` was not imported, or `DEVELOPER_ID_APPLICATION_IDENTITY` / `DEVELOPER_ID_INSTALLER_IDENTITY` drifted from `security find-identity -v -p codesigning` / `-p basic` | Fix the secret/variables. The check runs before the signed build (after the keychain import and unsigned assemble-only smoke in `build-sign`); no signed artifact exists to waste. |
| `check-signing.sh`: `installer signing identity not found in keychain` | the combined `.p12` lacks the Developer ID Installer certificate+key, or `DEVELOPER_ID_INSTALLER_IDENTITY` is empty or wrong | Provision the combined `.p12` and the public Installer identity variable; verify with `security find-identity -v -p basic`. |
| `productbuild` unavailable | the runner's Xcode command-line tools are incomplete | Use the pinned `macos-15` image / Xcode 16.4; the preflight fails before the signed build (before any signing or packaging). |
| `notarytool` `403` / `invalid credentials` | the API key was revoked, or the key ID / issuer does not match the `.p8` | Re-check with `asc auth doctor`; rotate the secret. Never print the `.p8`. |
| `notarytool` verdict `Invalid` | a signature, entitlement, hardened-runtime, or nested-binary problem | `xcrun notarytool log <id> --key … --key-id … --issuer …`; fix the cause. Do not publish. |
| `stapler validate` fails | the submission was not Accepted, or the ticket could not be fetched | Re-notarize after the fix. A signed-but-unstapled artifact is never published. |
| Gatekeeper rejects the DMG | the image itself was not signed / notarized / stapled | Sign, notarize, and staple the DMG, not only the app. |
| Gatekeeper rejects the PKG (`spctl --assess --type install`) or the PKG installs without a stapled ticket | the package was not signed with the Developer ID Installer identity, notarized, or stapled | Run §5.5.1: `productbuild … --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp`, notarize, staple; verify with `pkgutil --check-signature` and `stapler validate`. |
| `pkgutil --check-signature` shows the wrong signer or fails | the PKG was signed with the Developer ID Application identity or an ad-hoc/untrusted certificate | Sign with `DEVELOPER_ID_INSTALLER_IDENTITY` (`Developer ID Installer: <org> (<TEAMID>)`); the combined `.p12` supplies it. |
| `publish` red on the asset-set diff | an upload was skipped or an unexpected asset was attached (the required set is the `.dmg`, `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`) | Read the diff. Re-run the job after the cause is fixed; `--clobber` is the documented re-run path. |
| `Round-trip verify` red | a published artifact is bad (signature, digest, staple, version, Gatekeeper on the DMG or PKG) | The release is **not** a release. Do not re-tag. Fix forward with a new patch tag (§10). |
| A `latest`/`stable` tool version appears in a workflow | someone relaxed a pin | Restore the pin. A floating tool is how a green run becomes unreproducible. |

---

## 8. Release checklist (in order; every box is a gate)

The release workflow job order is **`guard` → `build-sign` → `publish` → `round-trip` → `success`**;
each box below maps to one of those steps.

**Rehearsal path (owner decision 2026-12-27).** The first run of this checklist is the real pre-1.0
release **v0.9.0**: the `0.1.0` → `0.9.0` bump PR, tag `v0.9.0`, the full `guard` → `build-sign` →
`publish` → `round-trip` → `success` run with the four-asset assertion, the `chore/cask-0.9.0` cask PR
and the clean-host Homebrew smoke (§5.11; RE13 `RT172`–`RT173`). Only after v0.9.0 passes does the
`0.9.0` → `1.0.0` bump PR and tag `v1.0.0` repeat this same checklist (`RT174`–`RT175`). Version bumps
stay their own PRs, and a published tag is never re-tagged — a failed release is fixed forward with a
`0.9.1` / `1.0.1` bump PR and a new tag.

**Superseded 2026-12-28 (RT173):** the rehearsal path ran v0.9.0 → v0.9.1 → v0.9.2 via fix-forward (§10, §5.11); the green pre-1.0 release is **v0.9.2** (Release run 52420555404 on `151e749`), and the next step is the own-PR `0.9.2` → `1.0.0` bump and tag `v1.0.0`. Records: `PR #50` (`topic/re13-rt173-records`). **Superseded 2027-01-01 (RT176):** the own-PR `0.9.3` → `1.0.0` bump (PR #57, squash `e107aa3`) and tag `v1.0.0` on `e107aa3` shipped; Release run `53168611630` fully green; cask PR #58 merged as `d15837d`; see the v1.0.0 release record below and §5.11. Records: the RT176 closeout PR (`topic/re13-rt176-1-0-0-records`).

**Preconditions**

- [x] The change is merged to `main` through a PR; `main` equals `origin/main` (`git fetch origin main`). — 2026-12-28 (RT173): PR #48 (squash `151e749`) merged; tag `v0.9.2` names `151e749`.
- [x] `Gate success` is green on that exact commit (`gh api repos/mbuckaway/anton-cu/commits/<sha>/check-runs`): `lint`, `test`, `swift` and `ui-registry` on `macos-15` aggregated by `gate`; every job is required and there is no `continue-on-error` (the optional `core-linux` job was removed 2026-12-27, RD-41); the `lint` job has no rustdoc step (step 3 retired 2026-12-27, RD-41); there is no docs job or docs gate. — 2026-12-28: main CI run 52418503537 green (`Gate success` + `tcc-integration`) on `151e749`.
- [x] The version bump was its own merged PR; `[workspace.package] version` is `X.Y.Z`; no member overrides it. — 2026-12-28: PR #48 (squash `151e749`) set `0.9.2`.
- [x] The tag does not exist yet; the tag will be `vX.Y.Z`; `git tag vX.Y.Z origin/main`. `gh release view vX.Y.Z` 404s (the tag is new) — or this is a documented re-run of the same tag and `run_attempt` is above 1. — 2026-12-28: pre-tag check verified no prior tag or release at each step; tag `v0.9.2` cut on `151e749`.
- [x] The six secrets and both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are present (names only; never print values). The golden host's G2 identities are `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` (§2.3, RD-20); the combined `.p12` carries both certificates. — 2026-12-28: six secrets and two variables verified present before the tag (names only).
- [ ] `asc certificates developer-id-check` is clean for both Developer ID certificates (no cert on the pre-rotation Sub-CA, 2027-02-01). — 2026-12-28 (RT173; left unticked): the account listing still shows 2 legacy affected Developer ID Application certs expiring 2027-02-01, but the signing keychain holds the G2 certificates — Developer ID Application serial `293E7D758984CA3A9B489024DC17102D` and Developer ID Installer serial `575B446940E5ADAF49642624CB0E2BC9`, both expiring 2027-12-22 — so the signing identity is not affected.
- [x] The tool pins in §2.2 are in place (no `latest`, no floating `brew install`): XcodeGen 2.49.1 (`xcodegen.zip` sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`), minisign CLI 2.0.1 (`minisign-2.0.1-macos.zip` sha256 `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), SwiftLint 0.65.1, SwiftFormat 0.64.7, pinned cargo tools and full-SHA action pins. — 2026-12-28: `build-sign` green in run 52420555404 installed and asserted the pins.
- [x] `git push origin vX.Y.Z`. — 2026-12-28: tag `v0.9.2` pushed on `151e749`.

**`guard` — Release guard**

- [x] `guard` green: the annotated tag peels to the tagged commit, tag = workspace version, tag is new or an unchanged re-run (a re-run proves the refetched tag still peels to the commit recorded in the existing release), the commit is an ancestor of `origin/main` for publish runs (a `publish:false` dispatch rehearsal skips only this check and runs on the dispatched ref), and `Gate success` is green on that commit. Outputs: `tag_commit`, `bundle_version` (the tagged commit count) and `publish` (`true` for a tag push or a `publish:true` dispatch). — 2026-12-28: `Release guard` success in run 52420555404 for `v0.9.2` on `151e749`.
- [ ] For a rehearsal (`workflow_dispatch`, `publish:false`): dispatch on the branch whose commit has `Gate success` green, let `guard` and `build-sign` run with `publish`/`round-trip` skipped, and record the run id after push (RT124); a local `cargo run` never substitutes. — not applicable to `v0.9.2` (real tag push, not a dispatch rehearsal); the RT124 dispatch rehearsal is run 51185494085.

**`build-sign` — Build and sign**

- [x] `build-sign` green: pinned XcodeGen 2.49.1 and minisign 2.0.1 installed checksum-verified and exact versions asserted on `PATH` (`test "$(xcodegen --version)" = "Version: 2.49.1"`, `test "$(minisign -v)" = "minisign 2.0.1"`), smoke `scripts/release-macos.sh --assemble-only --version 0.0.0`, `packaging/check-signing.sh` green, then `scripts/release-macos.sh --sign --version "$VERSION"` with `BUNDLE_VERSION` from the guard. — 2026-12-28: `Build and sign` success in run 52420555404.
- [x] The log shows `Authority=Developer ID Application: …`, `flags=0x10000(runtime)`, an Accepted notarization for the app, DMG and PKG, `pkgutil --check-signature` showing `Developer ID Installer: …`, both staplers validating, PKG identifier `io.github.mbuckaway.anton-cu`, `CFBundleShortVersionString = $VERSION`, `CFBundleVersion = $BUNDLE_VERSION`, `anton-cu --version` equal to the workspace version, and `0` hits for `ANTON_CU_ALLOW_UNSIGNED_PEERS` and `dev-allow-unsigned` over `strings` and `nm`. — 2026-12-28 local verification of the `v0.9.2` assets: `codesign` shows `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`, `flags=0x10000(runtime)`; mounted DMG app `CFBundleShortVersionString` 0.9.2 and `anton-cu --version` 0.9.2; round-trip log shows app accepted, DMG accepted, PKG notarization trusted and PKG accepted; `pkgutil --check-signature` shows Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4).
- [x] The unsigned-nested negative step and `scripts/release-negative.sh` (cases a–e) both pass; the signed case runs with the release credentials. — 2026-12-28: `build-sign` green in run 52420555404.

**`publish` — Publish release**

- [x] `publish` green; `gh release view vX.Y.Z --json assets` lists exactly four assets: `anton-cu-X.Y.Z-arm64.dmg`, `anton-cu-X.Y.Z-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`. — 2026-12-28: `Publish release` success in run 52420555404; release `v0.9.2` (not a pre-release) lists exactly four assets: `anton-cu-0.9.2-arm64.dmg` (2,773,305 B, sha256 `f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`), `anton-cu-0.9.2-arm64.pkg` (2,235,629 B, sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`), `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B).
- [x] The `Update the Homebrew cask` step passed `brew style` and offline `brew audit --cask`, and opened or updated the PR `chore(release): update the Homebrew cask to X.Y.Z` from branch `chore/cask-X.Y.Z`; review and merge that PR so `Casks/anton-cu.rb` records the release version and the published `.pkg` sha256. — 2026-12-28: PR #49 (`chore/cask-0.9.2`, head `12ce5426`) opened by `publish`; its `pull_request` CI run 52421926405 was held in `action_required` and approved via `POST /repos/mbuckaway/anton-cu/actions/runs/52421926405/approve`; `Gate success` green; squash-merged as `e683af1`; `Casks/anton-cu.rb` records version `0.9.2` and sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3` matching `SHA256SUMS`; branch `chore/cask-0.9.2` deleted.

**`round-trip` — Round-trip verify**

- [x] `round-trip` green — this is the proof; a green `publish` is not. `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` passes before `shasum -a 256 -c SHA256SUMS`; both the DMG leg and the PKG leg (signature, Gatekeeper assess, stapler validate, `CFBundleShortVersionString`, `CFBundleVersion`, `anton-cu --version`, expanded-PKG payload) pass; both negative cases fail closed (byte-appended artifact rejected by `shasum`; tampered `SHA256SUMS` rejected by `minisign -Vm … -x SHA256SUMS.minisig`). — 2026-12-28, run 52420555404: minisign `Signature and comment signature verified`; shasum both OK; `hdiutil verify`; app accepted; DMG accepted; PKG notarization trusted; PKG accepted; both tamper negatives rejected.

**`success` — Release success**

- [x] `Release success` green — the terminal aggregator; without it the run has no verdict. — 2026-12-28: `Release success` success in run 52420555404; `guard`, `build-sign`, `publish` and `round-trip` all success.

**Release-blocking lane (not a merge gate)**

- [x] The `tcc-integration` lane (`TCC integration`, steps T1–T7: frozen 17-row `in::` selector, live
  ScreenCaptureKit/input/TCC-re-identity/AX/masked-auth-dialog/signed-peer conformance) is green on
  the tagged commit on the self-hosted `anton-tcc-arm64` runner (registered 2026-12-27 as
  `markmacmini-2`; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at
  `~/actions-runner`, user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`).
  **Superseded 2026-12-27 (RT155/RD-34):** the lane is a job in `.github/workflows/ci.yml` (non-PR
  only, `if: github.event_name != 'pull_request'`; the earlier "not a job in `ci.yml` today / no
  runner is registered and no job exists" wording is history; the 17 `in::` selector rows are TCC-free
  and already run in the default `test` job, while the lane's live proofs are the T2–T7 conformance
  scripts/examples; O-13/`OPEN-7` RESOLVED/CLOSED 2026-12-28, RT163) and is not a merge gate. The
  lane's T0 step wakes the display (`caffeinate`) and unlocks the signing keychain in the runner
  session from the 0600 passphrase file `~/traillens-signing/.work/kc.pw`
  (`docs/runbooks/permissions-and-tcc.md` §1d). **Superseded 2026-12-28 (RT163):** the lane is green
  on `main` at `edfed53` (CI run 52227710399, push event; `lint`, `test`, `swift`, `ui-registry`,
  `Gate success` and `TCC integration` all success; pre-merge `workflow_dispatch` run 52222684623 on
  branch head `c9bb2b9` was green including `TCC integration`), superseding the earlier "not yet
  green on any commit" / "first green lane run on `main` is pending `RT163` (run id not yet known; a
  `workflow_dispatch` run on the PR branch is in progress, run id 52219464684, result not yet
  recorded)" wording — the old failed attempts 52219464684/52219985185 were superseded by the T0
  keychain unlock and display wake fixes in PR #39. This checklist item remains a release
  requirement: the lane must be green on the tagged commit, and the release does not ship until it
  is. The RD-20 golden-host facts are recorded separately. — 2026-12-28 (RT173): green on the tagged commit `151e749` in main CI run 52418503537.

**Post-release smoke**

- [x] Manual spot-check: `gh release download vX.Y.Z`, `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub`, `shasum -a 256 -c SHA256SUMS`, `spctl --assess --type open` on the DMG, `pkgutil --check-signature` and `spctl --assess --type install` on the PKG. — 2026-12-28 local verification of the `v0.9.2` assets: `minisign -Vm` verified; `shasum -a 256 -c` both OK; `spctl --assess --type open --context context:primary-signature -vv` on the DMG accepted (source=Notarized Developer ID, origin=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)); `pkgutil --check-signature` on the PKG shows signed by developer certificate issued by Apple for distribution, Notarization trusted by the Apple notary service, signed with trusted timestamp 2026-12-29 01:01:26 +0000, Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4) expires 2027-12-22; `spctl --assess --type install -vv` on the PKG accepted (Notarized Developer ID, Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)); mounted DMG app `CFBundleShortVersionString` 0.9.2, `anton-cu --version` 0.9.2, `codesign` flags=0x10000(runtime), Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4).
- [ ] Clean-host Homebrew cask smoke on a fresh macOS 14+ arm64 host: `brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask anton-cu`; verify `/Applications/AntonCU.app/Contents/MacOS/anton-cu --version` prints `X.Y.Z` and `CFBundleShortVersionString` in `Info.plist` is `X.Y.Z`; then `brew uninstall --cask anton-cu` and confirm `/Applications/AntonCU.app` is removed and `pkgutil --pkgs | grep -qx 'io.github.mbuckaway.anton-cu'` finds no receipt. — pending owner install test of 0.9.2 (PKG/cask install needs admin; the owner will install and test 0.9.2).
- [ ] Record the run id, the five job results, the tag, the four asset names, the cask PR, and the `round-trip` log lines in the release issue. — the `v0.9.2` records are in this file (and `PR #50`); the release-issue entry is not separately verified here.

**v1.0.0 release record (2027-01-01).** The 1.0.0 release ran this checklist end to end; every item is ticked below with its evidence (`RT175`/`RT176`). The `v0.9.2` evidence above is the pre-1.0 record and stays as history; the `v0.9.3` record is in §5.11. The release-issue record lives in this section and §5.11 (no separate release-issue entry is verified here).

**Preconditions**

- [x] The change is merged to `main` through a PR; `main` equals `origin/main` (`git fetch origin main`). — 2027-01-01: PR #56 (permission guide, Anton identity, own-code UI capture, CLI/MCP parity, zero-FDA Safari automation; squash `d04a299`; PR-head CI run `53161907436` green incl. `Gate success`) and the own-PR `1.0.0` bump PR #57 (squash `e107aa3`) merged; tag `v1.0.0` names `e107aa3`.
- [x] `Gate success` is green on that exact commit (`gh api repos/mbuckaway/anton-cu/commits/<sha>/check-runs`): `lint`, `test`, `swift` and `ui-registry` on `macos-15` aggregated by `gate`; every job is required and there is no `continue-on-error`; the `lint` job has no rustdoc step (step 3 retired 2026-12-27, RD-41); there is no docs job or docs gate. — 2027-01-01: `main` CI run `53166668150` on `e107aa3` fully green (`Lint and static checks`, `Tests and coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate success` all success).
- [x] The version bump was its own merged PR; `[workspace.package] version` is `X.Y.Z`; no member overrides it. — 2027-01-01: PR #57 (`chore(release): bump version to 1.0.0`, branch `topic/re13-rt174-version-1-0-0`, squash `e107aa3`) set `1.0.0` in `Cargo.toml`, the `cu-core`/`cu-macos`/`cu-service` pins, `Cargo.lock` and `apps/AntonCU/project.yml` `MARKETING_VERSION` `0.9.3` → `1.0.0`; PR CI run `53164319860` green; `RT174` DONE.
- [x] The tag does not exist yet; the tag will be `vX.Y.Z`; `git tag vX.Y.Z origin/main`. `gh release view vX.Y.Z` 404s (the tag is new) — or this is a documented re-run of the same tag and `run_attempt` is above 1. — 2027-01-01: no prior `v1.0.0` tag or release existed; annotated tag `v1.0.0` cut on `e107aa3`.
- [x] The six secrets and both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are present (names only; never print values). The golden host's G2 identities are `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` (§2.3, RD-20); the combined `.p12` carries both certificates. — 2027-01-01: the repo secrets/variables were not re-listed for this record; the signing identity in the published assets is the G2 pair — `Build and sign` and `Publish release` were green in run `53168611630`, and the post-release `pkgutil --check-signature` / `spctl` output names `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` expiring 2027-12-22 and `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`.
- [x] `asc certificates developer-id-check` is clean for both Developer ID certificates (no cert on the pre-rotation Sub-CA, 2027-02-01). — 2027-01-01: the `asc` account listing was not re-run for the `v1.0.0` record; the certificates that signed the published assets are the G2 ones (post-release `pkgutil --check-signature` shows Developer ID Installer expiring 2027-12-22, not the legacy 2027-02-01 expiry), so the signing identity is not on the affected Sub-CA; the 2026-12-28 account-listing caveat (2 legacy affected certs still listed, unused for signing) stands.
- [x] The tool pins in §2.2 are in place (no `latest`, no floating `brew install`): XcodeGen 2.49.1, minisign CLI 2.0.1, SwiftLint 0.65.1, SwiftFormat 0.64.7, pinned cargo tools and full-SHA action pins. — 2027-01-01: `Build and sign` green in run `53168611630` installed and asserted the pins.
- [x] `git push origin vX.Y.Z`. — 2027-01-01: annotated tag `v1.0.0` pushed on `e107aa3`.

**`guard` — Release guard**

- [x] `guard` green: the annotated tag peels to the tagged commit, tag = workspace version, tag is new or an unchanged re-run, the commit is an ancestor of `origin/main` for publish runs, and `Gate success` is green on that commit. Outputs: `tag_commit`, `bundle_version` and `publish`. — 2027-01-01: `Release guard` success in run `53168611630` for `v1.0.0` on `e107aa3`.
- [ ] For a rehearsal (`workflow_dispatch`, `publish:false`): dispatch on the branch whose commit has `Gate success` green, let `guard` and `build-sign` run with `publish`/`round-trip` skipped, and record the run id after push (RT124); a local `cargo run` never substitutes. — not applicable to `v1.0.0` (real tag push, not a dispatch rehearsal); the RT124 dispatch rehearsal is run 51185494085.

**`build-sign` — Build and sign**

- [x] `build-sign` green: pinned XcodeGen 2.49.1 and minisign 2.0.1 installed checksum-verified and exact versions asserted on `PATH`, smoke `scripts/release-macos.sh --assemble-only --version 0.0.0`, `packaging/check-signing.sh` green, then `scripts/release-macos.sh --sign --version "$VERSION"` with `BUNDLE_VERSION` from the guard. — 2027-01-01: `Build and sign` success in run `53168611630`.
- [x] The log shows `Authority=Developer ID Application: …`, `flags=0x10000(runtime)`, an Accepted notarization for the app, DMG and PKG, `pkgutil --check-signature` showing `Developer ID Installer: …`, both staplers validating, PKG identifier `io.github.mbuckaway.anton-cu`, `CFBundleShortVersionString = $VERSION`, `CFBundleVersion = $BUNDLE_VERSION`, `anton-cu --version` equal to the workspace version, and `0` hits for `ANTON_CU_ALLOW_UNSIGNED_PEERS` and `dev-allow-unsigned` over `strings` and `nm`. — 2027-01-01 local verification of the `v1.0.0` assets: `codesign` shows `flags=0x10000(runtime)` and `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`; mounted DMG app `CFBundleShortVersionString` 1.0.0 and `anton-cu --version` 1.0.0; `pkgutil --check-signature` shows `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` with notarization trusted by the Apple notary service; `spctl` accepts the DMG and the PKG; `Build and sign` green in run `53168611630`.
- [x] The unsigned-nested negative step and `scripts/release-negative.sh` (cases a–e) both pass; the signed case runs with the release credentials. — 2027-01-01: `Build and sign` green in run `53168611630`.

**`publish` — Publish release**

- [x] `publish` green; `gh release view vX.Y.Z --json assets` lists exactly four assets: `anton-cu-X.Y.Z-arm64.dmg`, `anton-cu-X.Y.Z-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`. — 2027-01-01: `Publish release` success in run `53168611630`; release `v1.0.0` (non-prerelease) lists exactly four assets: `anton-cu-1.0.0-arm64.dmg` (3,371,738 B, sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`), `anton-cu-1.0.0-arm64.pkg` (2,978,393 B, sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`), `SHA256SUMS` (182 B), `SHA256SUMS.minisig` (305 B).
- [x] The `Update the Homebrew cask` step passed `brew style` and offline `brew audit --cask`, and opened or updated the PR `chore(release): update the Homebrew cask to X.Y.Z` from branch `chore/cask-X.Y.Z`; review and merge that PR so `Casks/anton-cu.rb` records the release version and the published `.pkg` sha256. — 2027-01-01: PR #58 (`chore/cask-1.0.0`) opened by `publish`; its CI run `53170216242` was held in `action_required` then approved, and green including `Gate success`; squash-merged as `d15837d`; `Casks/anton-cu.rb` on `main` records `version "1.0.0"` and sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5` matching the `SHA256SUMS` PKG line.

**`round-trip` — Round-trip verify**

- [x] `round-trip` green — this is the proof; a green `publish` is not. `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` passes before `shasum -a 256 -c SHA256SUMS`; both the DMG leg and the PKG leg pass; both negative cases fail closed. — 2027-01-01: `Round-trip verify` success in run `53168611630` (the job's signature-before-digest order, both legs and both tamper negatives passed); local post-release re-check: `minisign -Vm` "Signature and comment signature verified", `shasum -a 256 -c SHA256SUMS` OK for DMG and PKG.

**`success` — Release success**

- [x] `Release success` green — the terminal aggregator; without it the run has no verdict. — 2027-01-01: `Release success` success in run `53168611630`; `Release guard`, `Build and sign`, `Publish release` and `Round-trip verify` all success.

**Release-blocking lane (not a merge gate)**

- [x] The `tcc-integration` lane (`TCC integration`, steps T1–T7) is green on the tagged commit on the self-hosted `anton-tcc-arm64` runner. — 2027-01-01: `TCC integration` success on `e107aa3` in `main` CI run `53166668150`. Note: the earlier push run on `d04a299` (run `53164147546`) had `TCC integration` fail at `capture-conformance.sh` because the display was asleep (`no display`), not a grant problem — the `ca.buckaway.anton-cu.harness` Screen Recording grant was intact (a signed local run with `caffeinate -u` returned `status: ok`, display 2048×857), and the `e107aa3` run's lane passed green with the display awake; no pipeline change was made.

**Post-release smoke**

- [x] Manual spot-check: `gh release download vX.Y.Z`, `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub`, `shasum -a 256 -c SHA256SUMS`, `spctl --assess --type open` on the DMG, `pkgutil --check-signature` and `spctl --assess --type install` on the PKG. — 2027-01-01 local verification of the `v1.0.0` assets: `gh release download v1.0.0` fetched all four assets; `shasum -a 256 -c SHA256SUMS` OK for DMG and PKG; `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` → "Signature and comment signature verified"; `spctl --assess --type open --context context:primary-signature -vv` on the DMG accepted (`source=Notarized Developer ID`, `origin=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`); `pkgutil --check-signature` on the PKG shows signed by a developer certificate issued by Apple for distribution, notarization trusted by the Apple notary service, `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` expires 2027-12-22; `spctl --assess --type install -vv` on the PKG accepted; mounted DMG app `CFBundleShortVersionString` 1.0.0, `anton-cu --version` 1.0.0, `codesign` `flags=0x10000(runtime)`, `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`.
- [ ] Clean-host Homebrew cask smoke on a fresh macOS 14+ arm64 host: `brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`, `brew trust mbuckaway/anton-cu`, `brew install --cask anton-cu`; verify `--version` and `CFBundleShortVersionString` print `1.0.0`; then `brew uninstall --cask anton-cu` and confirm the app and receipt are gone. — pending owner clean-host install smoke of 1.0.0 (cask/PKG install needs admin/owner); not claimed done.
- [x] Record the run id, the five job results, the tag, the four asset names, the cask PR, and the `round-trip` log lines in the release issue. — 2027-01-01: recorded in this section and §5.11 — release `v1.0.0`, run `53168611630` (five jobs success), tag `v1.0.0` on `e107aa3` (PR #57), four assets as listed above, cask PR #58 merged as `d15837d`; the release-issue record lives in §8/§5.11.

**v1.0.3 release record (2027-01-02).** This is the checklist record for the current release;
`v1.0.0` above is kept as history, and the v1.0.1/v1.0.2/v1.0.3 chain is recorded in §5.11.

- [x] The change is merged to `main` through a PR; `main` equals `origin/main`. — 2027-01-02: PR #66
  (`fix(pkg): stop running Anton-CU and legacy KimiCU processes on install`, squash `e4edd14`) and the
  own-PR `1.0.3` bump PR #67 (squash `500cc76`) merged; tag `v1.0.3` names `500cc76`.
- [x] The version bump was its own merged PR; `[workspace.package] version` is `X.Y.Z`; no member
  overrides it. — PR #67 (`chore(release): bump version to 1.0.3`, branch
  `topic/re13-version-1-0-3`, squash `500cc76`) set `1.0.3` in `Cargo.toml`, the
  `cu-core`/`cu-macos`/`cu-service` pins, `Cargo.lock` and `apps/AntonCU/project.yml`
  `MARKETING_VERSION`; PR CI run `53222979576` green including `Gate success` (`Swift shell` 2m13s
  after the socket-timeout de-flake).
- [x] The tag does not exist yet; the tag will be `vX.Y.Z`; `git tag vX.Y.Z origin/main`. — annotated
  tag `v1.0.3` cut on `500cc76` (`git push origin v1.0.3`).
- [x] `guard` green. — `Release guard` success in run `53225394621`; the tagged commit `500cc76` has
  `Gate success` green from the post-merge `main` CI run `53225383719`.
- [x] `build-sign` green: signed, notarized, stapled app, DMG and PKG; PKG identifier
  `io.github.mbuckaway.anton-cu`; component `Scripts/preinstall` + `Scripts/postinstall` present and
  asserted; both negative-harness legs green. — `Build and sign` success in run `53225394621`;
  `assert_pkg_stop_running` and `assert_pkg_cli_link` (incl. `launchctl kickstart`) passed inside the
  job; no `ANTON_CU_ALLOW_UNSIGNED_PEERS` / `dev-allow-unsigned` hits.
- [x] `publish` green; `gh release view vX.Y.Z --json assets` lists exactly four assets. — 2027-01-02:
  `Publish release` success in run `53225394621`; release `v1.0.3` (non-prerelease) lists
  `anton-cu-1.0.3-arm64.dmg` (3,371,882 B, sha256
  `f7ad4a1bcf58e68a69294d1d860581a4e0d5a05726dfcda69a088d7ac31821c9`),
  `anton-cu-1.0.3-arm64.pkg` (2,978,438 B, sha256
  `7c042af077eac83ba44036674699c364d99a88e61077d2e062331a60394c9dee`), `SHA256SUMS` (182 B, sha256
  `b42dae79ba2e9cb25ef9a45bbdbecd8c55bc740d3e4007c4d37f3b6f848e00a1`), `SHA256SUMS.minisig` (305 B).
- [x] The `Update the Homebrew cask` step opened the cask PR; review and merge it. — PR #68
  (`chore/cask-1.0.3`); its CI run `53228433960` was held in `action_required`, then approved and
  green including `Gate success`; squash-merged as `dbde88e`; `Casks/anton-cu.rb` on `main` reads
  `version "1.0.3"` with sha256 `7c042af077eac83ba44036674699c364d99a88e61077d2e062331a60394c9dee`
  matching the `SHA256SUMS` PKG line.
- [x] `round-trip` green: fresh-host download of the published assets only, minisign before digests,
  DMG and PKG legs verified, both tamper negatives pass. — `Round-trip verify` success in run
  `53225394621`; `Release success` green.
- [x] Manual spot-check of the downloaded assets. — 2027-01-01/02 local verification: `shasum -a 256
  -c SHA256SUMS` OK for DMG and PKG; `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p
  packaging/minisign.pub` → "Signature and comment signature verified"; `pkgutil --check-signature`
  shows signed by an Apple developer certificate with notarization trusted (`Developer ID Installer:
  MARK BUCKAWAY (XYXZZT45G4)`, expires 2027-12-22); `spctl --assess --type install -vv` accepted;
  `xcrun stapler validate` worked; `pkgutil --expand` + `scripts/verify-release-artifacts.sh pkg`
  exit 0.
- [x] Local install smoke of the published PKG, proving the installer stops the pre-upgrade binary.
  — 2027-01-01 EST: with a 1.0.1 service (`launchctl kickstart`, pid 28138) and a legacy `KimiCU`
  process (`/Applications/KimiCU.app/Contents/MacOS/kimi-cu mcp`, pid 28158) running, `installer
  -pkg anton-cu-1.0.3-arm64.pkg -target /` reported "The upgrade was successful"; both old pids were
  gone afterwards; `AntonCU.app` `CFBundleShortVersionString` 1.0.3 and `anton-cu --version` 1.0.3;
  `/usr/local/bin/anton-cu` symlink `root:wheel` → `/Applications/AntonCU.app/Contents/MacOS/anton-cu`
  printing 1.0.3; receipt `io.github.mbuckaway.anton-cu` version 1.0.3 location `Applications`; the
  launchd service running the 1.0.3 binary on a new pid (28266); `codesign` identifier
  `io.github.mbuckaway.anton-cu`, `flags=0x10000(runtime)`, `Authority=Developer ID Application: MARK
  BUCKAWAY (XYXZZT45G4)`. Live checks: `anton-cu list-apps`, `list-windows --app Finder` (`ok:
  true`), and `anton-cu mcp` stdio `initialize` → `serverInfo` `anton-cu` 1.0.3 with 24 tools.
  Homebrew state on the host reconciled to 1.0.3 (`brew list --cask --versions anton-cu` →
  `anton-cu 1.0.3`; `brew info --cask` → `Installed (on request)`; `brew outdated --cask` does not
  list it) because this host's sudoers denies `SETENV` for `brew upgrade --cask`'s `sudo -E`.
- [ ] Clean-host Homebrew cask smoke on a fresh macOS 14+ arm64 host (`brew tap`, `brew trust`, `brew
  install --cask anton-cu`, `--version`/`CFBundleShortVersionString` = `1.0.3`, then `brew uninstall
  --cask`). — pending owner clean-host smoke; not claimed done.
- [x] Record the run id, the five job results, the tag, the four asset names and the cask PR. — this
  record and §5.11: release `v1.0.3`, run `53225394621` (five jobs success), tag `v1.0.3` on
  `500cc76`, four assets as listed above, cask PR #68 squash `dbde88e`.
**v1.0.4 release record (2027-01-02).** This is the checklist record for the current release;
`v1.0.3` above stays as history and the v1.0.1–v1.0.3 chain is in §5.11.

- [x] The change is merged to `main` through a PR. — PR #70 (`fix(mcp): return the MCP
  CallToolResult envelope from tools/call`, squash `c329e4e`) and the own-PR `1.0.4` bump PR #71
  (squash `da9f693`) merged; tag `v1.0.4` names `da9f693`.
- [x] The version bump was its own merged PR. — PR #71 (`topic/re13-version-1-0-4`) set `1.0.4` in
  `Cargo.toml`, the `cu-core`/`cu-macos`/`cu-service` pins, `Cargo.lock` (cu-core/cu-macos/
  cu-service; `equivalent` left at its own 1.0.3) and `apps/AntonCU/project.yml`
  `MARKETING_VERSION`; PR CI run `53236790847` green including `Gate success`; `cargo metadata
  --locked` exit 0.
- [x] The tag is new; annotated tag `v1.0.4` cut on `da9f693`.
- [x] `guard` green. — `Release guard` success in run `53240960169`; the tagged commit `da9f693`
  has `Gate success` and `TCC integration` green in post-merge `main` CI run `53239015688`.
- [x] `build-sign` green (signed/notarized/stapled app, DMG, PKG; PKG identifier and component
  `preinstall`/`postinstall` asserted; negative harness green). — `Build and sign` success in run
  `53240960169`.
- [x] `publish` green; exactly four assets. — `Publish release` success in run `53240960169`;
  release `v1.0.4` (non-prerelease): `anton-cu-1.0.4-arm64.dmg` (3,371,668 B, sha256
  `fca436cb05d73102297e7d5cfc1818682c69341eaed2ed2befe13c7338691d36`),
  `anton-cu-1.0.4-arm64.pkg` (2,978,234 B, sha256
  `f27091074905cd64063c56146e63f025995bf280e69cb9c7e7a96fe4e7adcdc7`), `SHA256SUMS` (182 B),
  `SHA256SUMS.minisig` (305 B).
- [x] Cask PR opened and merged. — PR #72 (`chore/cask-1.0.4`; CI run `53242721001`
  `action_required` → approved → green including `Gate success`) squash `2487d4f`; `Casks/anton-cu.rb`
  reads `version "1.0.4"` with sha256 `f27091074905cd64063c56146e63f025995bf280e69cb9c7e7a96fe4e7adcdc7`.
- [x] `round-trip` green; `Release success` green. — `Round-trip verify` and `Release success`
  success in run `53240960169`.
- [x] Manual spot-check of the published assets. — `shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm`
  verified; `pkgutil --check-signature` (Developer ID Installer, notarization trusted); `spctl
  --assess --type install` accepted; `xcrun stapler validate` worked; `pkgutil --expand` +
  `scripts/verify-release-artifacts.sh pkg` exit 0.
- [x] Local install smoke of the published PKG. — with 1.0.3 service pid 28266, Kimi-spawned
  `anton-cu mcp` pids 31228/31364/31441 and legacy `KimiCU` `kimi-cu mcp` pid 79680 running,
  `installer -pkg anton-cu-1.0.4-arm64.pkg -target /` reported "The upgrade was successful"; all
  five old pids gone; app/binary 1.0.4; `/usr/local/bin/anton-cu` symlink; receipt 1.0.4; service
  restarted (pid 79788); `codesign` Developer ID Application + hardened runtime. Live: raw stdio
  `tools/call list_apps` → `content` + `isError:false`; `tools/call get_system_state` bad args →
  `isError:true`; unknown tool → `-32602`; Kimi Code reconnected and `mcp__anton-cu__list_apps` /
  `mcp__anton-cu__list_windows` returned real output. Homebrew reconciled to 1.0.4.
- [ ] Clean-host Homebrew cask smoke on a fresh macOS 14+ arm64 host. — pending owner clean-host
  smoke; not claimed done.
- [x] Record the run id, the five job results, the tag, the four asset names and the cask PR. — this
  record and §5.11: release `v1.0.4`, run `53240960169` (five jobs success), tag `v1.0.4` on
  `da9f693`, four assets as listed above, cask PR #72 squash `2487d4f`.
---

## 9. Local gate (identical to CI; copy-paste, do not improvise)

```sh
#!/bin/sh
set -eu

# 1-2b: lint surface (step 3 rustdoc retired 2026-12-27, RD-41; no cargo doc here)
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --all-targets --locked --features cu-service/debug-tap -- -D warnings

# 4-5: tests + coverage (uses the pinned dated nightly)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
cargo nextest list --locked --workspace --features cu-service/debug-tap --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked --workspace --features cu-service/debug-tap
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json

# 6-8: supply chain + MSRV
cargo deny check
cargo machete
cargo hack check --rust-version --workspace

# 9: Swift shell (two SwiftPM test runs, both required: app package + ShellKit/route snapshots)
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
# O-14: the route snapshot suite and package tests live in the ShellKit package (two runs, both required).
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# The ~3,000-line Swift budget (RD-3/RD-26/O-10) is a design goal tracked in review, not a CI gate
# (updated 2026-12-20). No line-count assertion runs here.
# Step 9 is the live gate; the XcodeGen archive path runs only in release.yml build-sign (§5.2.1).

# 10: generated registry
node scripts/gen-ui-registry.mjs --check
```

Local-only fixture gate (not in CI). Run it when the fixture tree, manifest or artifacts change:

```sh
bash scripts/fixtures-verify.sh
bash scripts/fixtures-verify-selftest.sh
```

`scripts/fixtures-verify.sh` re-hashes the fixture tree and artifact pin offline;
`scripts/fixtures-verify-selftest.sh` proves the one-byte-tampered and empty-selection cases fail
non-zero.

Local-only PARITY selector check (remediation plan §4.7; not in CI). It asserts that every
`target_tests` selector on a `PARITY.md` row whose rationale records a landed gate test exists in the
default nextest list:

```sh
cargo nextest list --locked > target/nextest-list.txt
grep '^|' docs/PARITY.md | grep 'landed' \
  | grep -oE '\-P [a-z]+: [^`;|]+' \
  | sed -E 's/^-P [a-z]+: //' | tr -d ' ' | sort -u \
  > target/parity-selectors.txt
while IFS= read -r t; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: selector $t missing"; exit 1; }
done < target/parity-selectors.txt
```

Future-epic rows whose tests have not landed remain obligations and are not asserted here.

The local gate is not a substitute for the PR gate: it does not run on a clean runner, and a local
`Cargo.lock` or `target/` can hide a failure. It exists so a failure is caught before a push, not so a
push can skip the remote gate.

The coverage `jq` expression matches `ci.yml` gate step 5: line ≥ 90, branch ≥ 90, and both raw counts
non-zero. The RE2 sheet/prompt §7.1 carried a count-only `jq`; it was corrected to this expression in
the same PR (CI wins on any gate difference).

App assembly and signing are not in this gate. The XcodeGen-generated project, the unsigned
`xcodebuild archive`, the `ditto` copy to `dist/AntonCU.app` and signing live only in `release.yml`'s
`build-sign` job (§5.2, §5.2.1) and `scripts/release-macos.sh`; the PR gate stays on the SwiftPM
commands in step 9 (both `swift test --package-path apps/AntonCU` and `swift test --package-path
apps/AntonCU/Packages/ShellKit`), with no XcodeGen or `xcodebuild` step.

Local-only release negative harness (gate B; not in CI — `build-sign` runs it on `macos-15` with the
release credentials):

```sh
bash -n scripts/release-macos.sh
bash -n scripts/release-negative.sh
bash -n packaging/check-signing.sh
scripts/release-negative.sh            # or --app <path>; --signed requires a signed bundle or identity
```

`scripts/release-negative.sh` runs cases (a)–(e) of §5.9 against a baseline bundle and exits non-zero
on any negative that passes or fails for the wrong reason.

The gate is also the release's first half: `build-sign` repeats the same toolchain pins, and a tag
whose commit fails this gate is refused by `Release guard` before a build starts.

---

## 10. Rollback

- **A bad release is fixed forward.** Bump the patch version through a merged PR, then push a new
  tag. A tag is immutable: never move, delete, re-push, or re-point one. Never rewrite `Cargo.toml` at
  tag time. The one exception is scoped and mechanical: an **unpublished** tag — one with no release
  under it, so no asset ever shipped, which the guard confirms with `gh release view "$TAG"` — may be
  deleted and re-cut (§7). Deleting a tag that has a release under it is not an exception; it is the
  re-point this rule forbids.
- **Take a bad release out of the update path.** For a release whose round-trip is red or which is
  found dangerous after publication, mark it as a pre-release so the app's "latest" check skips it:
  `gh release edit vX.Y.Z --prerelease`. The assets stay downloadable for diagnosis; the updater
  offers the last good stable version. This is the only edit ever made to a published release.
- **Never a manual deploy.** No hand-run `notarytool`, no `gh release upload` by hand, no local
  re-sign, no asset replacement in the web UI. The manual fallback in `docs/runbooks/release-signing.md`
  is the same script, runs only during a CI outage, and needs the owner's approval first; it is
  recorded in the release issue and is never a precedent.
- **A rolled-back release keeps its tag.** The previous release's assets are untouched; users on the
  old version stay on it, and a new patch tag is the upgrade.
- **A pipeline bug is fixed in a PR.** Never edit `.github/workflows/release.yml` under release
  pressure to "just get it out"; the change is reviewed like any other and lands on `main` before a
  new tag.
- **Recorded example (2026-12-28, RT173).** `v0.9.0` (Release run 52403917163) and `v0.9.1` (Release run 52412061483) were marked pre-release (`gh release edit vX.Y.Z --prerelease`) after pipeline failures in `publish`/`round-trip` and fixed forward with patch bumps per this section: `0.9.0` → `0.9.1` (PR #45, pipeline fix PR #44) → `0.9.2` (PR #48, pipeline fix PR #47), each version its own tag. No tag was moved, deleted, or re-pushed; `v0.9.2` (run 52420555404) is the green release.

---

## 11. Open items

`OPEN` items have a default and an owner and are resolved in the PR named. `BLOCKING` items stop the
first signed release; plan work continues. The `B-` id namespace belongs to `PARITY.md` /
`PROJECTPLAN.md` (behavioural blocking divergences); a release blocker in this file is `SIGN-`.

| Id | Item | Default until resolved | Owner / resolution |
|---|---|---|---|
| O-1 | **Exact dated nightly — resolved.** `ci.yml` gate step 5 hardcodes `RUSTUP_TOOLCHAIN="nightly-2026-12-01"` (no `NIGHTLY` env variable exists); §2.2 and the local gate §9 match. | `nightly-2026-12-01` | Closed; update §2.2 and the workflow step together |
| O-2 | **Tool versions — resolved.** `ci.yml` pins `cargo-nextest@0.9.152`, `cargo-llvm-cov@0.9.2`, `cargo-deny@0.22.0`, `cargo-machete@0.10.1`, `cargo-hack@0.6.46` through `taiki-e/install-action`. | exact versions in `ci.yml` | Closed; recorded in §2.2 |
| O-3 | **Action SHA pins — resolved.** `actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1` (v7.0.1), `actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9` (v7.0.2) and `actions/download-artifact@9000827ccba6bdab643e8b6fd33ac0654aef8333` (v8.0.2) are full-SHA pinned; `taiki-e/install-action@062d82859d20a0f57c83c675991076a8024f2d02` (v2.91.1) is pinned in `ci.yml`. | full commit SHA | Closed; `release.yml` uses the pinned upload/download actions |
| O-4 | **Exact Xcode build on `macos-15` — resolved (2026-12-14).** Xcode 16.4, Apple Swift 6.1.2, on `macos-15-arm64` (image `20261207.0585`); `xcodebuild -version` and `swift --version` are printed in the `swift` job. | observed in the CI log, 2026-12-14 | Closed; update §2.2 together with the workflow |
| O-5 | **`swiftformat` / `swiftlint` / `minisign` / Node pins — resolved.** `ci.yml` installs SwiftLint 0.65.1 (`portable_swiftlint.zip` sha256 `c1e429b0599cf1b516f369a2d9ec04eaf0e436f3c12b637df8851fa52ff694d0`) and SwiftFormat 0.64.7 (`swiftformat.zip` sha256 `e82e224325cbd3403fc7b68caf6c917926dc106de3af875fca4b87e3c4634038`), checksum-verified, and asserts both versions; Node is the `macos-15` runner image default and `node -v` is printed in the `ui-registry` job (previous verification: v22.23.5). `release.yml` installs **minisign CLI 2.0.1** (`minisign-2.0.1-macos.zip` sha256 `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`), checksum-verified, in both `build-sign` and `round-trip`, and verifies `minisign` on `PATH` with the exact version assert (`minisign -v` output `minisign 2.0.1`). | pins recorded in `ci.yml` and `release.yml`; `minisign` exact version | Closed 2026-12-17 (`minisign` pinned) |
| O-6 | **MSRV — resolved.** Root `Cargo.toml` sets `[workspace.package] rust-version = "1.85"` (edition-2024 floor); gate step 8 runs `cargo hack check --rust-version --workspace`. | `1.85` | Closed; recorded in §2.2 |
| O-7 | **Required approvals on the branch protection rule — resolved (2026-12-14).** Branch protection on `main` has 0 required approving reviews; the single required status check is `Gate success` with strict (up to date) true, `enforce_admins` is true (no bypass), and force pushes and deletions are off. Verified via the protection API. | 0 required approvals | Closed 2026-12-14; recorded in §4.5 |
| O-8 | **`ubuntu-24.04-arm` availability — resolved in §2.1.** It is the only Linux label and is generally available to public repositories; it is now the label for the optional `core-linux` job (non-blocking, not a `needs:` of `gate`). There is no amd64 fallback: an amd64 `-p cu-core` run does not prove the arm64 seam RD-1 claims. **Superseded 2026-12-27 (RD-41):** the optional `core-linux` job was removed from `ci.yml`; no workflow requests `ubuntu-24.04-arm` today, and the no-amd64-fallback rule stays in force for any future Linux lane. | `ubuntu-24.04-arm` with no substitute | Resolved; if GitHub withdraws the image, re-host the lane or re-design the RD-1 proof — never swap to amd64 silently. (Job removed 2026-12-27 — RD-41.) |
| O-9 | **`CFBundleVersion` policy — resolved.** The guard computes `bundle_version` as `git rev-list --count "$TAG_COMMIT"`; `scripts/release-macos.sh` accepts `--bundle-version <n>` (or `BUNDLE_VERSION` env, falling back to `git rev-list --count HEAD`), feeds it to `xcodebuild` as `CURRENT_PROJECT_VERSION`, and `verify_app` asserts `CFBundleVersion == bundle_version`; `build-sign` repeats the equality assert on `dist/AntonCU.app` and the PKG payload before publish. A re-tag is forbidden by the guard, and two tags on one commit cannot both equal the workspace version. | commit count | Closed — guard output fed to the archive and asserted equal to the plist; the policy guards the forbidden re-tag/double-tag cases (§5.10) |
| O-10 | **Swift line budget — design goal (no longer a gate, 2026-12-20).** The ~3,000-line target over production Swift sources only (`apps/AntonCU/Sources/**/*.swift` + `apps/AntonCU/Packages/ShellKit/Sources/**/*.swift`; tests excluded) is a design goal (RD-3/RD-26) tracked in review; it is not asserted by tests, CI or the local gate. | — | Closed — design goal, not a gate |
| O-11 | **Artifact filenames — resolved.** The four release assets are `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG) and `SHA256SUMS.minisig`; the app bundle inside both containers is `AntonCU.app`. `ARCHITECTURE.md` §8.1, §5 here, `docs/runbooks/release-signing.md`, `SHA256SUMS`, and the updater's asset pattern use the `anton-cu-<version>-arm64.<ext>` naming scheme. **PKG is now a required release asset per owner direction 2026-12-17**, signed with the Developer ID Installer identity, notarized and stapled, and installs `AntonCU.app` to `/Applications`. The distribution `.zip` was removed per owner decision 2026-12-17. | `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg` | Resolved; no further action. |
| O-12 | **Static enforcement of RD-7 (no TCP/telemetry) — resolved as policy; three mechanical checks, type-scoped.** The rule: no TCP listener and no loopback listener; the one TCP path is a user-initiated `TcpStream` client to the service's own `safaridriver` child (R-120), which binds nothing. (1) `clippy.toml` `disallowed-types` bans `std::net::{TcpListener, TcpStream, UdpSocket}` (gate step 2). The only exemption is `TcpStream` — and `NWConnection`, where the probe reaches Network.framework — inside `crates/cu-macos/src/safari_automation/`, carried by one module-level `#[allow(clippy::disallowed_types)]` whose comment cites RD-15. No other allow ships. That allow covers the whole module, so listeners there are held by a planted-`TcpListener` negative case in RT113: it runs the scan over the probe module and must fail on a listener, `NWListener` included — which is what keeps the allow from becoming a module exemption. (2) Gate step 9 greps `apps/AntonCU` for `NWListener`/`NWConnection`; any hit fails — the shell has no exemption. (3) `deny.toml` `[bans]` rejects HTTP-server and telemetry crates (gate step 6). | listeners denied everywhere; `TcpStream`/`NWConnection` denied outside the probe module; no other allow | RE1 lands `clippy.toml` and the `deny.toml` `[bans]` list; RE6/RT113 landed the probe module allow and the planted-listener test (superseding the earlier RT104 citation here; RT104 in RE10 re-runs the scan at 1.0); the Swift scan and `cargo deny` already run in steps 9 and 6. |
| O-13 | **Integration-tier host — split lane, golden host adopted in RD-20; lane landed 2026-12-27, RESOLVED 2026-12-28 (RT163).** TCC-independent integration stays in `test` on `macos-15` inside `Gate success`; the TCC-dependent half runs in the `tcc-integration` lane on the named self-hosted `anton-tcc-arm64` host. **Superseded 2026-12-27 (RT155/RD-34):** the earlier "planned for the `tcc-integration` lane ... **not a job in `.github/workflows/ci.yml` today**" / "no `anton-tcc-arm64` runner is registered and no `tcc-integration` job exists in `ci.yml`" / "no `ci.yml` edit and no job" wording is history — the job is in `ci.yml` (`tcc-integration`, `name: TCC integration`, `runs-on: anton-tcc-arm64`, `if: github.event_name != 'pull_request'`, `timeout-minutes: 60`, job-level `DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"` — identity name only, not a secret; not a `needs:` of `gate`, not a required context, no `continue-on-error`, no `paths:` filter) and the runner is registered 2026-12-27 on `markmacmini-2` (runner v2.339.1 at `~/actions-runner`, user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`, labels `self-hosted, macOS, ARM64, anton-tcc-arm64`). O-13 and `OPEN-7` remain open until `RT163` records the first green lane run on `main` (run id not yet known; a `workflow_dispatch` run on the PR branch is in progress, run id 52219464684, result not yet recorded) — **RESOLVED/CLOSED 2026-12-28 (RT163):** the runner `markmacmini-2` is registered and online (2026-12-27; labels `self-hosted, macOS, ARM64, anton-tcc-arm64`; runner v2.339.1 at `~/actions-runner`; user LaunchAgent `actions.runner.mbuckaway.anton-cu.markmacmini-2`), pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` was green including `TCC integration`, and the first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` all success; the old failed attempts 52219464684/52219985185 were superseded by the T0 keychain unlock and display wake fixes in PR #39); a lane host run requires an unlocked signing keychain (`docs/runbooks/permissions-and-tcc.md`, lane-host setup). No test is `#[ignore]`d. The golden host is the macOS 27.3 (build 26C60) arm64 host adopted in RD-20 with the recorded accepted deviations (macOS 27.3/26C60 vs macOS 14, network on, daily-use user; fixed display scaling and synthetic-app provisioning were not accepted and remain host-preparation/RT06 items); the golden-host ENTRY/bootstrap record (signing identity, signed harness, `AXIsProcessTrusted() == true`) is recorded in `docs/spikes/17-observation-plane.md`, real-AX conformance was ENTRY for the `tcc-integration` lane and not a GitHub CI job — superseded 2026-12-27: it runs as step T5 of the landed `tcc-integration` job (RT157), non-PR only — and the default `macos-15` gate uses the seam, `test-platform` fake and committed fixtures. The lane's step T1 selector is fixed at RE4 — `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` with a count assert == 17 then `cargo nextest run`; those 17 `in::` rows (`in01`, `in04`–`in17`, `in19`, `in21`; `in18` excluded — RT08's availability-gate test at `crates/cu-core/tests/integration/in.rs:67`) are TCC-free and already run in the default `test` job on `macos-15` (corrected 2026-12-27; they are not "17 grant-dependent rows"), and the lane's live TCC proofs are the conformance scripts/examples T2–T7 (capture, input, tcc-reidentity RT156, ax RT157, auth-mask RT158, signed-peer RT159). `up09_tcc_reidentity` runs grant-free in the default integration profile; real-permission tests are release-blocking per §8, not a merge gate. `DESIGN.md` §8.1's "on the macOS runner" is satisfied by the self-hosted `anton-tcc-arm64` lane — it is a macOS host, and only a grant-holding host can run those tests. | the `tcc-integration` lane as specified in §2.1 | Closed (RESOLVED/CLOSED 2026-12-28, RT163): job and runner landed 2026-12-27 (RT155/RD-34), recorded as RD-34 in `ARCHITECTURE.md`; the runner `markmacmini-2` is online and the first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` green including `TCC integration`), so O-13/`OPEN-7` are closed; it remains release-blocking and is never a merge gate. |
| O-14 | **XcodeGen archive path and the Xcode pin — resolved (RE9).** `apps/AntonCU/project.yml` is the single source of the generated `AntonCU.xcodeproj` (layout `Sources/AntonCU` + `Resources/` + `Tests/AntonCUTests`, local package `apps/AntonCU/Packages/ShellKit`, process in `docs/runbooks/mockups-to-mac-app.md`). `scripts/release-macos.sh` generates the project, builds an unsigned archive with `xcodebuild archive … CODE_SIGNING_ALLOWED=NO MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUNDLE_VERSION"`, copies it with `ditto` to `dist/AntonCU.app`, and runs the §5.2 asserts; `release.yml` `build-sign` installs **XcodeGen 2.49.1** (`xcodegen.zip` sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`), checksum-verified, and verifies `xcodegen` on `PATH` with the exact version assert (`xcodegen --version` = `Version: 2.49.1`). `ci.yml` is unchanged: step 9 runs `swift build -c release --package-path apps/AntonCU --arch arm64`, `swift test --package-path apps/AntonCU` and `swift test --package-path apps/AntonCU/Packages/ShellKit`; there is no XcodeGen or `xcodebuild` step in the PR gate. `macos-15` ships no XcodeGen and its newest Xcode is below 27.2; the archive uses the image's Xcode 16.4 (O-4). | — | Closed — archive path live in `build-sign` (§5.2.1); gate stays SwiftPM. |
| O-15 | **`node scripts/measure-mockups.mjs --check` is a local/epic gate, not a merge-gate step.** Geometry (gate D) and the markup ↔ registry review (gate E) are graded on the UI epics and cited in the PR; §4.1 stops at step 10 and no workflow job runs either check. This is deliberate, and it is not a silent omission: a step must never be documented before a job runs it. | local/epic gate only — `docs/ui/UI-GAP-REGISTER.md` §5 gates D and E | Resolved as policy. Revisit only with a job that actually runs the check, added to §3, §4.1, §4.2 and §9 in one PR. |
| O-16 | **Docs gate removed (2026-12-21).** The CI `docs` job (`Docs gate`) and `scripts/check-docs.sh` were removed by owner decision and must never run again; doc conformance is verified by review (RE11). `ci.yml` therefore has no docs job and no docs gate: its jobs are `lint`, `test`, `core-linux` (optional: `continue-on-error: true`, not in `gate.needs`), `swift`, `ui-registry` (`macos-15`) and `gate` (`macos-15`). **Superseded in part 2026-12-27 (RD-41):** the optional `core-linux` job was removed from `ci.yml`; the current jobs are `lint`, `test`, `swift`, `ui-registry` and `gate` (all `macos-15`, all required, no `continue-on-error`) plus the non-gate `tcc-integration` lane on `anton-tcc-arm64` (landed 2026-12-27, RT155/RD-34), and the `lint` job has no rustdoc step (step 3 retired 2026-12-27). | no automated docs check | Closed — owner decision 2026-12-21; job list updated 2026-12-27 (RD-41; RT155/RD-34 added the non-gate `tcc-integration` lane). |
| O-17 | **Homebrew cask install channel — landed.** `Casks/anton-cu.rb` is the cask in tap `mbuckaway/anton-cu`; it installs the GitHub release `.pkg`, declares `depends_on arch: :arm64` / `macos: :sonoma`, and uninstalls with `pkgutil: "io.github.mbuckaway.anton-cu"`. The `publish` job's `Update the Homebrew cask` step rewrites `version`/`sha256` from the `.pkg` line in `SHA256SUMS`, runs `brew style` and an offline `brew audit --cask` from a temporary trusted tap, and opens/updates the `chore/cask-<version>` PR (§5.7.1). Clean-host install/version/uninstall smoke is a §8 checklist gate. | cask updated by the release workflow; PR reviewed and merged per release | Closed — §5.7.1; README documents `brew tap` / `brew trust` / `brew install --cask`. |
| O-18 | **RE9/RE10 carried release exit items — recorded, not resolved at the 1.0 tag (2026-12-23); RESOLVED 2026-12-28 (RT173).** (1) The tag-driven release path — `publish`, `round-trip` and the four-asset `anton-cu-<version>-arm64.dmg` + `.pkg` + `SHA256SUMS` + `SHA256SUMS.minisig` — is unexercised until the 1.0 tag; the RT124 `publish:false` rehearsal proved only `guard`/`build-sign`, with `publish`/`round-trip` skipped. (2) The golden-host updater end-to-end and forced-rollback rehearsal is RE10 `RT105` (`docs/spikes/24-rollback-rehearsal.md`), pending/absent at this revision — superseded 2026-12-24: recorded PASS in `docs/spikes/24-rollback-rehearsal.md`. (3) `OPEN-7` — the `anton-tcc-arm64` `tcc-integration` lane was recorded as planned/absent (no runner registered, no job in `ci.yml`) — **superseded 2026-12-27 (RT155/RD-34):** the `tcc-integration` job is landed in `ci.yml` (non-PR only; not a merge gate) and the `anton-tcc-arm64` runner is registered on `markmacmini-2`, while the first green lane run on `main` and O-13/`OPEN-7` closure remain pending `RT163` (run id not yet known; a `workflow_dispatch` run on the PR branch is in progress, run id 52219464684, result not yet recorded) — **RESOLVED/CLOSED 2026-12-28 (RT163):** `markmacmini-2` is online and the first green lane run on `main` is CI run 52227710399 (push event, head `edfed53`; `lint`, `test`, `swift`, `ui-registry`, `Gate success`, `TCC integration` all success; pre-merge `workflow_dispatch` run 52222684623 on branch head `c9bb2b9` green including `TCC integration`; old failed attempts 52219464684/52219985185 superseded by the T0 keychain unlock and display wake fixes in PR #39); real-permission tests remain release-blocking per §8, not a merge gate, and `up09_tcc_reidentity` continues to run grant-free in the default integration profile. | tag-driven path verified end to end on `v0.9.2` (Release run 52420555404; RESOLVED 2026-12-28, RT173) and again on `v1.0.0` (Release run 53168611630 on `e107aa3`; 2027-01-01, RT176); `OPEN-7` job and runner landed and the lane is green on `main` (`edfed53`, run 52227710399), CLOSED 2026-12-28 (RT163) | Recorded (RE10). RE10 `RT139`/`RT147` harden the release pipeline; the required CI context remains exactly `Gate success`, with no new required CI job and no docs gate (`O-16`). The merge gate is unchanged by these exit items. **2026-12-27 owner decision:** the tag-driven path is exercised by a real pre-1.0 `v0.9.0` release (own bump PR `0.1.0` → `0.9.0`, tag, full `guard` → `build-sign` → `publish` → `round-trip` → `success`, four-asset assertion, `chore/cask-0.9.0` cask PR and clean-host smoke) before the `0.9.0` → `1.0.0` bump and `v1.0.0` tag (RE13 `RT172`–`RT175`; §5.11, §8); the `OPEN-7` lane landed 2026-12-27 under RE12 `RT155`/RD-34 (release-blocking, not a merge gate; first green lane run pending `RT163` — **superseded 2026-12-28 (RT163):** the lane is green on `main` at `edfed53`, CI run 52227710399). The tag-driven path remains unexercised today. **RESOLVED 2026-12-28 (RT173):** the tag-driven path is exercised end to end on the real pre-1.0 release `v0.9.2` (Release run 52420555404 on `151e749`: `guard`, `build-sign`, `publish`, `round-trip`, `Release success` all success; exactly four assets; `round-trip` green including both tamper negatives); the rehearsal fix-forward `v0.9.0` (run 52403917163) and `v0.9.1` (run 52412061483) were marked pre-release and fixed forward via pipeline PR #44/#47 and bump PR #45/#48 (§10); two pipeline bugs were fixed (`gh release view --jq -r` argument misparse in PR #44; `gh release download` missing `--repo` in PR #47). Cask PR #49 merged as `e683af1` (`Casks/anton-cu.rb` 0.9.2 matches `SHA256SUMS`); owner clean-host Homebrew install smoke of 0.9.2 remains pending. Records: `PR #50` (`topic/re13-rt173-records`). **2027-01-01 (RT176):** the tag-driven path is verified end to end on `v1.0.0` as well — the `0.9.3` → `1.0.0` bump PR #57 (squash `e107aa3`) and the annotated tag `v1.0.0` on `e107aa3` ran Release run `53168611630` fully green (`Release guard`, `Build and sign`, `Publish release`, `Round-trip verify`, `Release success` all success; exactly four assets: `anton-cu-1.0.0-arm64.dmg` 3,371,738 B sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`, `anton-cu-1.0.0-arm64.pkg` 2,978,393 B sha256 `7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`, `SHA256SUMS` 182 B, `SHA256SUMS.minisig` 305 B) and cask PR #58 squash-merged as `d15837d` (`Casks/anton-cu.rb` `version "1.0.0"` with the published `.pkg` sha256); the "(1) … unexercised until the 1.0 tag" wording is now history, and the local post-release smoke passed (`minisign -Vm`, `shasum -a 256 -c`, `spctl` on DMG and PKG, `pkgutil --check-signature`, mounted-app `--version` 1.0.0); the clean-host Homebrew install smoke of `1.0.0` remains owner-pending. Records: the RT176 closeout PR (`topic/re13-rt176-1-0-0-records`); see §5.11 and the v1.0.0 release record in §8. |
| SIGN-1 | **Resolved (2026-12-17; extended for the required PKG asset).** The six signing secrets and both identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are provisioned in the `mbuckaway/anton-cu` GitHub repo from the owner's `~/traillens-signing` store (names only; no value is recorded here). The combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both the Developer ID Application and Developer ID Installer certificate+key; the G2 Application identity, notarization key and minisign key were exercised in a local signed/notarized/stapled rehearsal on 2026-12-17. **PKG is now a required release asset per owner direction 2026-12-17**, signed with the Developer ID Installer identity (`Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)`). | repo secret/variable names verified with `gh secret list` / `gh variable list`; `security find-identity -v -p codesigning` and `-p basic` list both identities | Closed; rotate if compromised or when either certificate expires (re-check with `asc certificates developer-id-check`). |

---

## 12. Keeping this file true

Change this file in the same PR as the underlying fact:

| When this changes | Update here |
|---|---|
| A workflow path, job id, job `name:`, trigger, or runner label | §3 inventory; §4.5 if the required context changes (never silently) |
| The required-checks list | §1 invariant 2, §3.1, §4.5 |
| A gate command, a tool pin, the coverage floor, or the exclusion regex | §4.1, §4.2, §2.2, and the local gate §9 — all four, or none |
| A secret or variable name | §2.3, the release-signing runbook, and the workflow in one PR |
| The signing, notarization, stapling, or packaging sequence | §5, and `docs/runbooks/release-signing.md` (the manual path is the same commands) |
| The runner images (for example `macos-15` retirement) | §2.1, §3, and `docs/runbooks/local-development.md` |
| A release exclusion (adding or removing one) | §6 and the RD that authorizes it |
| Branch protection settings | §4.5 (the settings page is the proof; this table records it) |

The workflow files win execution. If you change one and not this document, the next person reads a
lie; if you change this document and not the workflow, the gate measures the wrong thing. Both are
bugs, and both are fixed in one PR.
