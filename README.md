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

The PKG installed by the cask (and the direct-download PKG) stops any running Anton-CU or legacy
KimiCU processes before replacing the app, links the bundled CLI into `/usr/local/bin/anton-cu` (so
`anton-cu --version` works from any shell after install), and restarts the registered service on the
new binary. The drag-to-Applications DMG install has no installer script and therefore no symlink;
use `/Applications/AntonCU.app/Contents/MacOS/anton-cu`. `brew uninstall --cask anton-cu` removes
the app and receipt but leaves the symlink; remove it with `sudo rm /usr/local/bin/anton-cu`.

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
hashes, 57 fixtures at RE10; 58 fixtures now, verified by `scripts/fixtures-verify.sh`).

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

**2026-12-30 — `v0.9.3` is the current release** (supersedes the `v0.9.2` release state above):
PR #51 merged the mockup UI rebuild (squash `21f9e75`), PR #52 bumped `0.9.2` → `0.9.3` (squash
`ff79291`), tag `v0.9.3` ran `Release` run `52894564334` fully green with the four assets
(`anton-cu-0.9.3-arm64.dmg`, `anton-cu-0.9.3-arm64.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), and
cask PR #53 squash-merged as `eb365a6` ([`Casks/anton-cu.rb`](Casks/anton-cu.rb) at `0.9.3`).

**2027-01-02 — `v1.0.4` is the current release** (supersedes `v1.0.3` below): PR #70 (`fix(mcp):
return the MCP CallToolResult envelope from tools/call`, squash `c329e4e`) makes `anton-cu mcp`
return the MCP `CallToolResult` for every `tools/call` — `content` is one `text` block holding the
compact payload JSON and `isError` is true for an `ok:false` payload — so MCP hosts such as Kimi Code
render the tool result instead of `Tool output is empty.` (the oracle KimiCU 0.7.10 envelopes
`content` + `isError` the same way). The same PR restored the v1.0.1–v1.0.3 release records. Bump PR
#71 (`da9f693`); tag `v1.0.4` → Release run `53240960169` fully green; four assets —
`anton-cu-1.0.4-arm64.dmg` (3,371,668 B, sha256
`fca436cb05d73102297e7d5cfc1818682c69341eaed2ed2befe13c7338691d36`),
`anton-cu-1.0.4-arm64.pkg` (2,978,234 B, sha256
`f27091074905cd64063c56146e63f025995bf280e69cb9c7e7a96fe4e7adcdc7`), `SHA256SUMS` (182 B) and
`SHA256SUMS.minisig` (305 B); cask PR #72 (`2487d4f`) sets [`Casks/anton-cu.rb`](Casks/anton-cu.rb)
to `1.0.4` with that `.pkg` sha256. Local install of the published PKG stopped the 1.0.3 service, the
Kimi-spawned `anton-cu mcp` processes and a legacy `KimiCU` process, installed 1.0.4, linked
`/usr/local/bin/anton-cu` and restarted the service; Kimi Code reconnected and
`mcp__anton-cu__list_apps` / `mcp__anton-cu__list_windows` returned real output. Residuals: the
clean-host Homebrew install smoke (owner-run) and `RT162`. Records: `docs/CI-AND-RELEASE.md` §8 and
§5.11.

**2027-01-02 — `v1.0.3` is the current release** (supersedes the `v1.0.0` current-release state
below): `v1.0.1` (PR #55 + PR #60, bump PR #61 `696acbc`, Release run `53199333640`, cask PR #62
`4b0b76f`) shipped with its PKG postinstall at the product-level `Scripts/` directory, which
`installer -pkg` does not execute, so `/usr/local/bin/anton-cu` was not created. `v1.0.2` (PR #63
`4a5a3fc` moved the script into the component package with `pkgbuild --scripts` +
`packaging/pkg-distribution.xml` + `productbuild --distribution`; bump PR #64 `6dbf314`; Release run
`53213664705`; cask PR #65 `d4a1709`) fixed that, but the local install still left a very old
`KimiCU` 0.7.10 install running (`kimi-cu mcp` processes survived the upgrade). `v1.0.3` (PR #66
`e4edd14`: component `preinstall` stops any running Anton-CU or legacy KimiCU process, `postinstall`
repeats the stop and kickstarts the service, plus a ShellKit socket-timeout de-flake; bump PR #67
`500cc76`; tag `v1.0.3` → Release run `53225394621` fully green; cask PR #68 `dbde88e`) is the
current release: four assets — `anton-cu-1.0.3-arm64.dmg` (3,371,882 B, sha256
`f7ad4a1bcf58e68a69294d1d860581a4e0d5a05726dfcda69a088d7ac31821c9`),
`anton-cu-1.0.3-arm64.pkg` (2,978,438 B, sha256
`7c042af077eac83ba44036674699c364d99a88e61077d2e062331a60394c9dee`), `SHA256SUMS` (182 B) and
`SHA256SUMS.minisig` (305 B); [`Casks/anton-cu.rb`](Casks/anton-cu.rb) reads `version "1.0.3"` with
that `.pkg` sha256. Local install of the published PKG (2027-01-01 EST) proved the fix: with a 1.0.1
service and a legacy `KimiCU` `kimi-cu mcp` process running, `installer -pkg` stopped both, installed
1.0.3 to `/Applications`, linked `/usr/local/bin/anton-cu` and restarted the service on the new
binary; `anton-cu --version` prints 1.0.3 and the `anton-cu mcp` stdio handshake reports `anton-cu`
1.0.3. The Kimi Code MCP config on this host now declares `anton-cu` (`/usr/local/bin/anton-cu mcp`)
in place of the removed `kimi-cu` plugin. Residual owner-run items: the clean-host Homebrew install
smoke and `RT162` (Safari Settings checkbox verification on 27.4). Records: the v1.0.3 record in
`docs/CI-AND-RELEASE.md` §8 and §5.11.

**2027-01-01 — `v1.0.0` is the current release** (supersedes the `v0.9.3` current-release state
above and the "not merged and not released" branch notes below): PR #56 merged the permission guide,
the Anton identity, own-code UI capture, the CLI/MCP parity and the zero-FDA Safari automation
(squash `d04a299`; PR-head CI run `53161907436` green including `Gate success`), PR #57 bumped
`0.9.3` → `1.0.0` (squash `e107aa3`; PR CI run `53164319860` green; `RT174` DONE), and post-merge
`main` CI run `53166668150` on `e107aa3` is fully green (`Lint and static checks`, `Tests and
coverage`, `Swift shell`, `UI registry`, `TCC integration`, `Gate success`). Tag `v1.0.0`
(annotated, on `e107aa3`, pushed 2027-01-01) ran `Release` run `53168611630` fully green (`Release
guard` → `Build and sign` → `Publish release` → `Round-trip verify` → `Release success`); release
`v1.0.0` is non-prerelease with exactly four assets — `anton-cu-1.0.0-arm64.dmg` (3,371,738 B,
sha256 `2bf696652f9bfc59b47332b7faff87937d4ba2a411d60b61500b1df1c83f7d0b`),
`anton-cu-1.0.0-arm64.pkg` (2,978,393 B, sha256
`7d1d46e0c101ca49a17ba57bee1582d3c9b03bfd0953b589a66287ee5c22e8c5`), `SHA256SUMS` (182 B) and
`SHA256SUMS.minisig` (305 B). Cask PR #58 (`chore/cask-1.0.0`; CI run `53170216242`
`action_required` → approved → green) squash-merged as `d15837d`;
[`Casks/anton-cu.rb`](Casks/anton-cu.rb) reads `version "1.0.0"` with sha256 `7d1d46e0…` matching
the `.pkg`. The cask is updated by the release pipeline's `chore(release): update the Homebrew
cask` PR on every release, so the `## Install` commands above need no edit. Post-release smoke
(local, 2027-01-01): all four assets downloaded; `shasum -a 256 -c SHA256SUMS` OK; `minisign -Vm
SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` verified; DMG `spctl --assess --type
open` accepted (Notarized Developer ID, Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)); PKG
`pkgutil --check-signature` notarization trusted, Developer ID Installer: MARK BUCKAWAY
(XYXZZT45G4), expires 2027-12-22, and `spctl --assess --type install` accepted; mounted DMG app
`CFBundleShortVersionString` `1.0.0`, `anton-cu --version` `1.0.0`, `codesign` flags
`0x10000(runtime)`. Owner-run residuals remain open: the clean-host Homebrew install smoke of
`1.0.0` (needs admin/owner) and `RT162` (owner-run Safari Settings checkbox verification on macOS
27.4); the epic register is otherwise exhausted. This also supersedes the `RE12`/`RE13` "IN
PROGRESS" and `RT174`–`RT176` PENDING wording above: RE12/RE13 are DONE, `RT174`–`RT176` are DONE,
and the epic register is exhausted.

**2027-01-01 — permission guide and identity/CLI/capture branch (`topic/permission-guide`,
Phases 0–5 complete; branch tip `f9f400d` plus uncommitted working tree; not merged and not
released; superseded 2027-01-01: the branch merged to `main` via PR #56, squash `d04a299`, and
shipped in `v1.0.0`).** The branch adds the guidance-only permission guide (a single floating guide
docked left or right of System Settings inside the screen `visibleFrame`, never below; modern System
Settings deep links; on macOS 27.4 the titles **System & App Protection Override** and **Screen &
System Audio Recording**; probe-first short-circuit when both permissions are granted;
user-started Accessibility → Screen Recording transition; first-run card only), the zero-FDA
Safari automation design (Full Disk Access removed from the product: no FDA probe or field;
`mcp.safari.check` is FDA-free; Safari automation is user-enabled in Safari Settings; the
`/usr/bin/safaridriver --enable` guidance is copy-only and the app never opens Terminal, never runs
`--enable`, and never uses `sudo`), the Anton identity (mark on the app icon, panel logo, status
item, guide row and drag source; visible Proposal content removed from screens 08/09 with the
`origin: proposal` metadata kept; the menu-bar icon chooser `choose-menu-bar-icon` removed and the
`menu_bar_icon` wire field retained/ignored), the per-tool CLI subcommands, and own-code UI
capture. The UI registry is **9 screens / 136 controls / 312 copy keys** (English only; superseding
137/319). Route geometry (`Route.swift`): 01 420×736 (overflows, 84 hidden px), 02 560×683, 03
430×367 floating, 04 560×736 (overflows, 25), 05 560×736 (overflows, 243), 06 319×42 hud, 07
320×278 preview, 08 560×639, 09 560×676 — only routes 01, 04 and 05 overflow.
`fixtures/kimicu-0.7.10/ui/panel-navigation.json` and the manifest entry are updated (manifest
sha256 `e6ccef24de888ba11c00db53efc7c6699d956cbfdd450fbb4185bf4dd2b7d745`;
`scripts/fixtures-verify.sh` OK, 58 fixtures). Latest live visual comparison: 14 PASS (deltas
11.1–19.9), 6 REVIEW, overall PASS. The branch is not merged and not released; `RT162` (owner-run
Safari Settings checkbox verification on 27.4) and the `v1.0.0` release steps remain open.
Superseded 2027-01-01: the branch merged via PR #56 (squash `d04a299`) and shipped in `v1.0.0`;
the `v1.0.0` release steps are done and `RT162` remains the one owner-run residual.

## Command-line tool

`anton-cu` is the service, the MCP stdio front-end, and a tool client in one binary. It ships inside
the app at `/Applications/AntonCU.app/Contents/MacOS/anton-cu`; the PKG/Homebrew installer's
postinstall script links it as `/usr/local/bin/anton-cu` (and the installer stops any running
Anton-CU or legacy KimiCU process and restarts the service on the new binary).

```sh
anton-cu service                 # per-user daemon (UDS control plane + MCP server)
anton-cu mcp                     # MCP stdio front-end (JSON-RPC, one JSON object per line)
anton-cu update                  # prepared-update helper (one-line JSON result)
anton-cu session                 # tool subcommands from stdin over one persistent UDS connection
anton-cu list-apps --json        # one subcommand per MCP tool, kebab-case
anton-cu get-app-state --app Safari
```

- Per-tool subcommands mirror the MCP tool names in kebab-case: **24** in the release build (20
  invoke tools plus the four recording subcommands `event-stream-start`, `event-stream-status`,
  `event-stream-stop`, `event-stream-start-task`), **25** with
  `--features cu-service/debug-tap` (adds `debug-tap`).
- Global flags: `--deadline-ms <MS>` (default `180000`), `--attachment-dir <DIR>` (writes returned
  image attachments and adds `attachment_files` to the JSON reply), and `--json` (one-line JSON).
- Recording starts require consent: an interactive TTY prompt or `--consent`. A non-TTY without
  `--consent` denies consent and forwards nothing (`consent_denied`).
- `get_app_state` reports the primary screenshot as `screenshot: W×H px`. After the `anton-cu mcp`
  `tools/call` result envelope (`content` one `text` block holding the payload JSON, plus `isError`
  for an `ok:false` payload), when a UDS reply carries attachments they are folded into that payload
  JSON under `attachments` (including `data_base64`).

## UI capture and visual conformance

The app captures its own surfaces in-process:
`apps/AntonCU/Sources/AntonCU/WindowCapture.swift` renders the window view through
`CALayer.render(in:)` for layer-backed views with a `cacheDisplay` fallback, so no
`/usr/sbin/screencapture` and no subprocess is involved. Verification hooks are read from the
environment: `ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`,
`ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`,
`ANTON_CU_UI_APPEARANCE=light|dark`, and `ANTON_CU_CAPTURE_WINDOW=<png path>`. The guide hook
(`ANTON_CU_UI_GUIDE=1`) uses the verification-only
`PanelPresenter.showPermissionGuideForVerification` path (no probe, no System Settings pane).

```sh
scripts/capture-app.sh         # every route/theme from dist/AntonCU.app into build/ui-captures/
scripts/visual-conformance.sh  # capture-app.sh, then compare-ui-captures.swift → report.md
swift scripts/compare-ui-captures.swift --self-test
```

`capture-app.sh` writes `<slug>-<theme>.png` for routes 01, 02, 04–09 and `03-card-<theme>.png` /
`03-guide-<theme>.png` for route 03. `compare-ui-captures.swift` accepts png/jpg/jpeg, normalizes
Retina captures, splits route 03 into card and guide files with a host permission-state dimension
mismatch reported as REVIEW, and compares the route 07 top-left primary-preview crop review-only.
Service-backed guide data needs a Developer ID-signed app (the service enforces the app-identity
peer gate); an unsigned local build still captures the non-service panels. Latest live comparison:
14 PASS (deltas 11.1–19.9), 6 REVIEW, overall PASS (`build/ui-captures/report.md`).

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
  UI-LOCALISATION, UI-GAP-REGISTER, UI-PLATFORM-SEAM) covering the 136-control inventory over nine
  screens with 312 copy keys (English only; screen 01 carries the Safari setup dialog controls and
  the Dashboard Quit button `panel-dashboard.quit`; screen 04 carries the optional driver-command
  controls; the permission guide adds controls on screen 03; screen 08 and 09 render no visible
  Proposal tag or policy line while keeping `origin: proposal` metadata), all derived from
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
fixtures/    pinned KimiCU 0.7.10 captures (`manifest.json`; 58 fixtures; subdirs `ax/`, `input/`, `mcp/`, `recording/`, `result/`, `screenshots/`, `tools/`, `uds/`, `ui/`, `update/`)
scripts/     env, decompile, mockup/app capture (`capture-app.sh`, `compare-ui-captures.swift`, `visual-conformance.sh`) and Safari-automation helpers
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
