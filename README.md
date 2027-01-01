# anton-cu

A cross-platform **Rust** replacement for the KimiCU macOS computer-use service.

> **"anton" is short for "Son of Anton"** — a nod to the HBO series *Silicon Valley*.

## What this is

`anton-cu` is a Rust reimplementation of the KimiCU computer-use service (the app at
`/Applications/KimiCU.app`, bundle `ai.kimi.cu`). KimiCU is a macOS-only tool that lets an AI
agent drive the desktop — list apps and windows, click, type, scroll, paste, and read the
screen through the accessibility APIs.

This project reimplements that service as a **Rust** core with **OS-specific** backends,
targeting **macOS, Windows, and Linux**:

- a shared Rust core (protocol, MCP tool schema, state, cancellation/admission);
- per-OS platform layers for the parts that differ by operating system: accessibility /
  UI-tree reading, screen capture, input injection, and service registration.

The rewrite ships **no telemetry**. There is nothing to opt out of because nothing is ever
sent.

## Install (macOS)

Requires **macOS 14 (Sonoma) or newer** on **Apple Silicon (arm64)**. Each release ships four
assets: `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines:
DMG + PKG) and `SHA256SUMS.minisig`; there is no distribution `.zip`.

### Homebrew (recommended)

This repository is also a Homebrew tap and carries the cask at
[`Casks/anton-cu.rb`](Casks/anton-cu.rb). Tap it with the explicit URL, trust the tap, then install:

```bash
brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu
brew trust mbuckaway/anton-cu
brew install --cask anton-cu
```

Homebrew requires a non-official tap to be trusted (tap trust, introduced in Homebrew 5 and
enforced by default since Homebrew 6.0.0); `brew tap ... https://github.com/mbuckaway/anton-cu`
followed by `brew trust mbuckaway/anton-cu` trusts the whole tap for the short-name form. The
three-part shorthand `brew install --cask mbuckaway/anton-cu/anton-cu` does **not** work: Homebrew
maps `user/repo/cask` to `github.com/user/homebrew-repo` and `mbuckaway/homebrew-anton-cu` does not
exist (corrected 2026-12-28, RT168; the earlier claim that the shorthand auto-taps was wrong).

Each release updates the cask through a `chore(release): update the Homebrew cask` PR, so the
tap always tracks the latest published `.pkg`.

```bash
brew upgrade --cask anton-cu      # upgrade to the latest release
brew uninstall --cask anton-cu    # remove the app and its pkg receipt
```

### Direct download

Download `anton-cu-<version>-arm64.dmg` (or `anton-cu-<version>-arm64.pkg`) from the
[GitHub Releases](https://github.com/mbuckaway/anton-cu/releases) page, together with
`SHA256SUMS` and `SHA256SUMS.minisig` for verification, then verify before installing:

```bash
curl -fsSL https://raw.githubusercontent.com/mbuckaway/anton-cu/main/packaging/minisign.pub -o minisign.pub
minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p minisign.pub
shasum -a 256 -c SHA256SUMS --ignore-missing
```

The DMG contains the signed and notarised `AntonCU.app` (drag it to Applications); the `.pkg`
is the signed installer package for direct `installer` installs and installs `AntonCU.app` to
`/Applications`.

On first run the app registers its LaunchAgent. Grant **Accessibility** and **Screen
Recording** in System Settings → Privacy & Security when prompted; the grants are per-user
and need no `sudo`.

## Why: the privacy finding

Reverse engineering the original KimiCU 0.7.6 binary showed that it transmits user data. On
daemon start, periodically, and after **every** tool call, the Moonshot AI app `POST`s a JSON
event to a third-party analytics endpoint operated by **Volcano Engine** (ByteDance):

```
https://gator.volces.com/v2/event/json
```

Each request carries a persistent random UUID that identifies the installation, plus the
machine's hardware model, OS version, and CPU architecture. Full details are in
[`telemetry/DATA-SENT.md`](telemetry/DATA-SENT.md) (summary) and
[`telemetry/PROTOCOL.md`](telemetry/PROTOCOL.md) (protocol + evidence map).

## What is sent (brief)

- **Endpoint** — `https://gator.volces.com/v2/event/json`, one event per `POST`.
- **Identity** — `user.user_unique_id`, a persistent random UUID from
  `~/.kimi-cu/identity.json` (pseudonymous, not a hardware serial or account id).
- **Device fingerprint** — `header` carries `aid=20014577`, `app_name=ComputerUse`,
  `app_version`, `os=macos`, `os_version`, `cpu_abi`, and `device_model` (e.g. `Mac14,2`).
- **Events** — `cu_service_start`, `cu_service_alive`, and `cu_tool_call` (after every tool
  call: `tool`, `success`, `duration_ms`, `client_name`, `client_version`, `transport`).

## Status

The porting oracle is **KimiCU 0.7.10** (Mach-O arm64, sha256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`); its `hello` reply
advertises **21 tools** and 14 capabilities. Captures are pinned under
[`fixtures/kimicu-0.7.10/`](fixtures/kimicu-0.7.10/) (`manifest.json` carries the per-fixture
hashes, 57 fixtures at RE10).

**RE1–RE11 are DONE and merged to `main`**: RE1 walking skeleton (PR #14), RE2 observation plane
(PR #15), RE3 screenshots and attachments (PR #18, `1be4b58`; golden-host real-SCK conformance
green 2026-12-17), RE4 input plane (PR #21), RE5 control surfaces (PR #24, `30b2c6d`), RE6 menu-bar
app and onboarding (PR #25, `9649e73`), RE7 lifecycle and install (PR #27, `3cb17a8`), RE8
record/replay (PR #29, `b6ffa50`), RE9 distribution and update (PR #31, `68391f9`), and RE10
parity closure and 1.0 hardening (PR #33,
[mbuckaway/anton-cu#33](https://github.com/mbuckaway/anton-cu/pull/33), squash-merged to `main` on
2026-12-24, squash commit `e6e56aa`; branch `topic/re10-parity-hardening` deleted), and RE11 UI
contract conformance (PR #35, squash; branch `topic/re11-ui-contract-conformance` deleted). The
distribution is GitHub-only: four release assets
(`anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS`,
`SHA256SUMS.minisig`; no `.zip`), the Homebrew cask [`Casks/anton-cu.rb`](Casks/anton-cu.rb), and
the `## Install` section above. **`v0.9.2` is released** (2026-12-29): `Release` run
[52420555404](https://github.com/mbuckaway/anton-cu/actions/runs/52420555404) was fully green
(`guard` → `build-sign` → `publish` → `round-trip` → `Release success`), a non-prerelease GitHub
release with exactly four assets — `anton-cu-0.9.2-arm64.dmg`, `anton-cu-0.9.2-arm64.pkg`,
`SHA256SUMS` and `SHA256SUMS.minisig`. The DMG and PKG are signed, notarized and stapled (`spctl`
accepted the DMG as Notarized Developer ID / Developer ID Application and the PKG as Developer ID
Installer; `pkgutil` reported notarization trusted). The Homebrew cask tracks `0.9.2`
([`Casks/anton-cu.rb`](Casks/anton-cu.rb); cask PR #49 squash `e683af1`; `0.9.2` pkg sha256
`2d34f007...`); install with the explicit-URL tap commands in `## Install` above or from the
release page. Post-merge `main` CI run `52424170106` on `e683af1` is green (`Gate success` and
`TCC integration` success). The earlier `v0.9.0` and `v0.9.1` releases were marked pre-release
after pipeline failures and are superseded by the `v0.9.2` fix-forward; the owner
install/Homebrew smoke for `0.9.2` is pending. The `tcc-integration` lane is live on the self-hosted
`anton-tcc-arm64` runner (`markmacmini-2`, online since 2026-12-27; labels `self-hosted, macOS,
ARM64, anton-tcc-arm64`) and green on `main` (CI run `52227710399`, push, head `edfed53`; PR #39
squash `edfed53`); it is a non-gate lane on push/`workflow_dispatch` alongside `ci.yml` jobs
`lint`, `test`, `swift`, `ui-registry` and `gate`; `OPEN-7`/`O-13` closed. **RE12 — Conformance
closure is IN PROGRESS**: `RT148`–`RT160` and `RT163`–`RT171` DONE (PR #37 squash `90be0fc`;
PR #38 squash `9c2bc79`; PR #41 squash `6ae4d01`; PR #42 squash `fe22af9`); `RT161`/`RT162` on
hold until the owner has installed and verified `0.9.2`. **RE13 — 0.9.0 → 1.0.0 releases is
IN PROGRESS**: `RT172`/`RT173` DONE via `v0.9.2`; `RT174`–`RT176` (`1.0.0`) PENDING owner tag
go-ahead.

**RE10 — Parity closure and 1.0 hardening is DONE** (merged to `main` via PR #33, squash
`e6e56aa`, 2026-12-24; PR head commit `41398ce` with PR-head CI run 51523835574 `Gate success`
green; branch `topic/re10-parity-hardening` deleted). RT97–RT106 and appended RT134–RT147 landed.
`docs/PARITY.md` §Gate summary reads 177 rows — 144 `match` · 33 `fixed` · 0 `mismatch` · 0
`unverified` (57 fixtures); 110/110 active requirements are cited by green tests; the RT105
rollback/coexistence rehearsal is recorded PASS in
[`docs/spikes/24-rollback-rehearsal.md`](docs/spikes/24-rollback-rehearsal.md). Verification:
4,769 Rust tests passed, 0 skipped (default) and 4,816 passed, 0 skipped (feature-on,
`--features cu-service/debug-tap`); coverage 92.11% lines (30357/32958) / 90.58% branches
(4248/4690), only `src/main.rs` excluded; Swift 28 app / 236 ShellKit tests; D-01…D-37;
RD-1…RD-33. The post-merge `main` CI run
[51648846780](https://github.com/mbuckaway/anton-cu/actions/runs/51648846780) has
`Lint and static checks`, `Swift shell` and `UI registry` green, `Tests and coverage` still
running at the time of writing, and `Core on Linux arm64` failing by design (optional/informational
job, never a merge gate). Superseded 2026-12-27 (RD-41): the `core-linux` job and the `cargo doc`
step were removed; `ci.yml` jobs are `lint`, `test`, `swift`, `ui-registry`, `gate` only, and
`Tests and coverage` later completed `success` on run `51648846780`. Honest residuals: the
tag-driven GitHub release round-trip is exercised by `v0.9.2` (`Release` run `52420555404`), with
`O-18` closing at the `v1.0.0` tag per `RT176`; `OPEN-7` (`anton-tcc-arm64` `tcc-integration` lane)
is planned/absent and
release-blocking per `docs/CI-AND-RELEASE.md` §8, not a merge gate (superseded 2026-12-28: the lane
landed in PR #39, squash `edfed53`, and is green on `main` run `52227710399`; `O-13`/`OPEN-7`
closed); the 1.0 version bump remains
its own PR (`docs/CI-AND-RELEASE.md` §4.4). The product-level cutover record is
[`STATUS.md`](STATUS.md) `## Cutover record (1.0)`. **RE11 — UI contract conformance is DONE**
(merged via PR #35, squash; branch `topic/re11-ui-contract-conformance` deleted); working branch
`main`; the epic register was exhausted through RE1..RE11 before RE12/RE13 were registered
(2026-12-27); RE13 `RT172`/`RT173` are DONE via the `v0.9.2` fix-forward release, next is the owner
install/Homebrew smoke for `0.9.2` and then the `v1.0.0` bump PR and tag (`RT174`–`RT176`,
PENDING owner tag go-ahead); `RT161`/`RT162` are on hold until the owner has installed and verified
`0.9.2`. See
[`STATUS.md`](STATUS.md) and [`TODO.md`](TODO.md) for the current state.

## Documents

- [`docs/ANTON-CU-DESIGN-AND-FLOW.md`](docs/ANTON-CU-DESIGN-AND-FLOW.md) — the Anton-CU design:
  local-only macOS control, control surfaces, tool pipeline, observation/input/screenshots,
  opt-in recording, the `Browser bridge` route (presentation only; bridge functionality excluded,
  RD-10), and the user-initiated update path.
- [`mockups/README.md`](mockups/README.md) — React + TypeScript UI mockups for the Anton-CU
  panel, onboarding, `Browser bridge` route, recording HUD, preview, settings, and security
  posture.
- [`telemetry/DATA-SENT.md`](telemetry/DATA-SENT.md) — what the original sent, how, and how it
  identified the user.
- [`telemetry/PROTOCOL.md`](telemetry/PROTOCOL.md) — full protocol, field tables, evidence map.
- [`telemetry/pdg/`](telemetry/pdg/) — decompiled telemetry sender pseudocode.
- [`docs/KIMI-WEBBRIDGE-EXTENSION.md`](docs/KIMI-WEBBRIDGE-EXTENSION.md) — the original
  Kimi/WebBridge browser extension: install flow, permissions, tools, daemon, and its telemetry
  (original Kimi system only; the bridge is excluded from Anton-CU, RD-10). Safari is enabled
  through Apple's Safari MCP server (`safaridriver --mcp`, Safari 27+) and is not wrapped by
  Anton-CU; the Dashboard's **Use Safari MCP** toggle pre-configures the four detected agents
  (Claude Code, Codex, Gemini, Kimi Code). Safari automation is enabled manually by the user in
  Safari Settings (Advanced → Show features for web developers; Developer → Allow remote automation
  and external agents; quit and reopen Safari) with no TCC or Full Disk Access grant: Anton-CU
  writes no Safari setting and never reads or writes the WebDriver plist, shows the steps in the
  Safari setup dialog, and offers an optional copy-only `/usr/bin/safaridriver --enable` command
  that it never executes, opens Terminal for, or runs with `sudo` (RD-15, RD-16). The Dashboard
  reports the **Safari automation** state from a user-initiated, Full-Disk-Access-free
  `safaridriver` probe, and asks the user to restart Safari after setup.
- [`docs/KIMI-WEBBRIDGE-DAEMON.md`](docs/KIMI-WEBBRIDGE-DAEMON.md) — design and flow analysis of
  the original local `kimi-webbridge` daemon: actors, trust boundaries, tool-call relay, storage,
  telemetry, update flow, and the outbound-traffic audit (original Kimi system only; excluded,
  RD-10).

## Planning documents

The plan deliverables — the specification this port is executed from:

- [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) — crate graph, RD decisions, and the frozen
  identifiers.
- [`docs/DESIGN.md`](docs/DESIGN.md) — port strategy, data contract, error taxonomy, and test
  design.
- [`docs/REQUIREMENTS.md`](docs/REQUIREMENTS.md) — the numbered requirements (`R-n`).
- [`docs/PARITY.md`](docs/PARITY.md) — the parity matrix, divergences, and the oracle pin.
- [`docs/CI-AND-RELEASE.md`](docs/CI-AND-RELEASE.md) — merge gate, CI workflow inventory, release
  pipeline, and rollback.
- [`docs/PROJECTPLAN.md`](docs/PROJECTPLAN.md) — epics, phases, tasks (`RTnn`), and milestones.
- [`docs/UI-CONTRACT.md`](docs/UI-CONTRACT.md) — routes, states, and the frozen UI test ids.
- [`docs/ui/README.md`](docs/ui/README.md) — the Mac-app UI build contract: the ten-document set
  (README, UI-INVENTORY, UI-DATA-MAP, UI-BEHAVIOUR, UI-DESIGN-SYSTEM, UI-COPY-DECK, UI-GEOMETRY,
  UI-LOCALISATION, UI-GAP-REGISTER, UI-PLATFORM-SEAM) covering the 137-control inventory over nine
  screens (screen 01 carries the Safari setup dialog controls and the Dashboard Quit button
  `panel-dashboard.quit`; screen 04 carries the optional driver-command controls; the permission
  guide adds controls on screen 03), all derived from
  [`mockups/src/screens/control-spec.json`](mockups/src/screens/control-spec.json).
- [`docs/source-inventory.md`](docs/source-inventory.md) — the reverse-engineering inventory the
  design cites.
- [`docs/REVIEW-FINDINGS.md`](docs/REVIEW-FINDINGS.md) — the review findings and their dispositions.
- [`docs/runbooks/`](docs/runbooks/) — local development, permissions/TCC, protocol compatibility,
  Safari automation, and release signing.
- [`docs/runbooks/safari-automation.md`](docs/runbooks/safari-automation.md) — the Safari
  remote-automation setup (manual enable in Safari Settings, quit and reopen Safari, FDA-free
  probe) and the `scripts/enable-safari-mcp.sh` helper, including its Kimi Code `mcp.json` option.
- [`docs/runbooks/mockups-to-mac-app.md`](docs/runbooks/mockups-to-mac-app.md) — the mockups →
  signed Mac app runbook (XcodeGen, Rust service, signing/TCC, snapshots, conformance).
- [`docs/spikes/`](docs/spikes/) — the Phase-0 capability probes and their evidence.
- [`docs/epic-task-sheets/`](docs/epic-task-sheets/) — one execution-ready sheet per epic.
- [`docs/execution-prompts/`](docs/execution-prompts/) — the paired agent prompt for each sheet.

## Repository layout

```
docs/        Anton-CU design, original-system analysis, REA findings, runbooks
mockups/     React + TypeScript UI mockups and review screenshots
telemetry/   telemetry finding — summary, protocol, sender evidence
artifacts/   protocol schema, tool schema, key-function address map
fixtures/    pinned KimiCU 0.7.10 captures (`manifest.json`; subdirs `ax/`, `tools/`, `uds/`, `input/`, `mcp/`, `recording/`, `update/`)
scripts/     env, decompile, mockup-capture and Safari-automation helpers
```

`scripts/enable-safari-mcp.sh` is a user-run helper for Safari automation setup: it explains the
Safari Settings path, probes a WebDriver session on an explicit `test`, and in an interactive
Terminal can run `/usr/bin/safaridriver --enable` while inheriting the TTY so the administrator
password prompt stays in the user's terminal (the script never reads or writes Safari's WebDriver
plist, never uses `sudo`, and no Full Disk Access is required). Anton-CU itself never runs
`--enable`, never opens Terminal, and never reads or writes the plist (RD-16). With `kimi` /
`kimi-remove` (or `--kimi` alongside `enable`/`all`/`disable`) the helper also adds or removes the
`safari-mcp` entry in Kimi Code's `~/.kimi-code/mcp.json`, preserving other `mcpServers`
(see [`docs/runbooks/safari-automation.md`](docs/runbooks/safari-automation.md)).

The raw reverse-engineering evidence (pseudocode dumps, symbol dumps, Ghidra outputs and
notes) lives under `docs/re/` and is **local-only** — it is intentionally not published.

## Local setup

```bash
source scripts/env.sh          # Ghidra/JDK env + rea() helper
scripts/decompile.sh 0x1004077b8
```

See [`docs/REA-RUNBOOK.md`](docs/REA-RUNBOOK.md) for tool setup (REA, Ghidra, r2ghidra).

Target: `kimi-cu` v0.7.10, Mach-O arm64, sha256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`.

## Licence

MIT — see [`LICENSE`](LICENSE) (Copyright (c) 2026 Mark Buckaway). The workspace `Cargo.toml` sets
`license = "MIT"` and every crate inherits it via `license.workspace = true`; the 400 first-party
source files under `crates/`, `scripts/` and `apps/` carry `SPDX-License-Identifier: MIT`
(superseding the earlier `LicenseRef-Proprietary` headers, 2026-12-28, RT167). `cargo deny check` is
green (`deny.toml` already allowed MIT).
