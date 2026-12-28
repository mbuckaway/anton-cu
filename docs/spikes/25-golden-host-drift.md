# 25-golden-host-drift

**Probe:** RE10 Phase 0.2 — golden-host drift check (macOS 27.4 / 26D5036g vs RD-20's adopted
macOS 27.3 / 26C60) and structural-golden re-verification.
**Status:** **PASS** — the host has drifted from macOS 27.3 (build 26C60) to macOS 27.4 (build
26D5036g) on the same arm64 host; every structural-golden check run here passes and no fixture
re-capture is needed. RD-27 registration in `docs/ARCHITECTURE.md` is deferred to RT143.
**Run:** 2026-12-23 on the golden host (`markmacmini`, arm64).
**Evidence kind:** read-only host/toolchain commands, `codesign -dv` of the signed harness, a
read-only `ls` of the TCC database paths, the fixture verifier, `swift test` for `ShellKit`, and a
representative subset of structural-golden Rust tests via `cargo nextest`. No grant was changed, no
system setting was changed, no `TCC.db` access, no `tccutil` and no `sudo` were used.

## Command and observed host facts

```console
$ sw_vers
ProductName:		macOS
ProductVersion:		27.4
BuildVersion:		26D5036g
$ uname -m                     # arm64
$ uname -a
Darwin markmacmini 27.4.0 Darwin Kernel Version 27.4.0: Fri Dec  4 23:57:25 PST 2026; root:xnu-13432.80.42~45/RELEASE_ARM64_T8132 arm64
$ id -un                        # mark
$ csrutil status               # System Integrity Protection status: enabled.
$ xcodebuild -version
Xcode 27.2
Build version 27B52
$ swift --version
swift-driver version: 1.168.6 Apple Swift version 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1)
Target: arm64-apple-macosx27.4.0
$ xcrun --show-sdk-version     # 27.2
$ rustc --version
rustc 1.100.0 (0ef1bc386 2026-11-09)
$ cargo --version
cargo 1.100.0 (3acc79c0c 2026-11-05)
$ rustup toolchain list
stable-aarch64-apple-darwin (default)
nightly-2026-12-01-aarch64-apple-darwin
nightly-2026-12-11-aarch64-apple-darwin
1.85-aarch64-apple-darwin
1.100-aarch64-apple-darwin
1.100.0-aarch64-apple-darwin (active)
1.100.1-aarch64-apple-darwin
$ cat rust-toolchain.toml       # channel = "1.100.0", components = ["rustfmt", "clippy"]
$ shasum -a 256 /Applications/KimiCU.app/Contents/MacOS/kimi-cu
30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398
```

The pinned oracle binary SHA-256 is unchanged.

## Drift versus RD-20's adopted golden host

Baseline: `docs/spikes/15-golden-host.md` (host probe 2026-12-13, macOS 27.3 / 26C60, arm64) and
`docs/spikes/17-observation-plane.md` (RE2 record, 2026-12-14, macOS 27.3 / 26C60, arm64), adopted
by `RD-20` (`docs/ARCHITECTURE.md`).

| Fact | RD-20 adopted (`15`/`17`) | Observed 2026-12-23 | Drift |
|---|---|---|---|
| macOS | 27.3 (build 26C60) | 27.4 (build 26D5036g) | **yes** (minor OS/build drift) |
| Architecture | arm64 | arm64 | no |
| User / host | daily-use user `mark` | `mark` / `markmacmini` | no |
| SIP | enabled | enabled | no |
| Pinned binary | `30185f52…7398` | `30185f52…7398` | no |
| Xcode / Swift | Xcode 27.2 toolchain (Swift 6.4.2 per `00-README.md`) | Xcode 27.2 (27B52), Swift 6.4.2, SDK 27.2 | no |
| Rust | 1.100.0 (`rust-toolchain.toml`) | 1.100.0 (`0ef1bc386 2026-11-09`), Cargo 1.100.0 | no |

The accepted RD-20 deviations (macOS version above the macOS 14 recipe, network on, daily-use user)
are unchanged in kind; the only new fact is the OS point-release drift to 27.4/26D5036g. The host
model is unchanged: this remains the capture/golden host. RT143 records RD-27 from this evidence.

## Structural-golden verification

```console
$ bash scripts/fixtures-verify.sh
fixtures-verify: OK (49 fixtures, runtime 0.7.10, pin bc3567cf1f4e6be44d87fa15e3e1638010de77b9)
exit=0

$ swift test --package-path apps/AntonCU/Packages/ShellKit
Test run with 227 tests in 39 suites passed after 1.455 seconds.
exit=0

$ cargo nextest list --locked            # discovered real ids for the subset below
$ cargo nextest run --locked -E 'test(ax::ax02_depth_bound) | test(ax::ax12_snapshot_payload_layout) | test(shot::shot08_pixel_payload) | test(rec::rec03_normalizer_windows) | test(ax::ax28_scaling_4000_boundary_truncates_once_and_renders_reason)'
        PASS [   0.011s] (1/5) cu-macos::functional ax::ax02_depth_bound
        PASS [   0.011s] (2/5) cu-macos::functional shot::shot08_pixel_payload
        PASS [   0.012s] (3/5) cu-core::integration ax::ax12_snapshot_payload_layout
        PASS [   0.014s] (4/5) cu-core::functional rec::rec03_normalizer_windows
        PASS [   0.015s] (5/5) cu-core::integration ax::ax28_scaling_4000_boundary_truncates_once_and_renders_reason
     Summary [   0.017s] 5 tests run: 5 passed, 4617 skipped
exit=0
```

- Every committed fixture hashes clean against `fixtures/kimicu-0.7.10/manifest.json` (49 fixtures;
  the RE2 record in `17-observation-plane.md` recorded 45, and the Phase-0/RE10 additions are
  already listed in the manifest).
- The `ShellKit` suite (227 tests, 39 suites) is green.
- The representative structural-golden Rust subset — AX depth bound (`ax02`), snapshot payload
  layout (`ax12`), screenshot pixel payload (`shot08`), recording normalizer windows (`rec03`) and
  the 4,000-node scaling boundary (`ax28`) — is green (5/5 passed, 0 failed).

## Host / TCC facts (read-only, RD-20 / RD-21 / RD-22)

```console
$ ls -d ~/Applications/*Harness*.app
/Users/mark/Applications/Anton-CU Harness.app
$ codesign -dv ~/Applications/Anton-CU\ Harness.app
Executable=/Users/mark/Applications/Anton-CU Harness.app/Contents/MacOS/AXProbe
Identifier=ca.buckaway.anton-cu.harness
CodeDirectory v=20500 size=360 flags=0x10000(runtime) hashes=4+3 location=embedded
TeamIdentifier=XYXZZT45G4
Signed Time=Dec 14, 2026 at 4:13:28 PM
$ ls -l "/Library/Application Support/com.apple.TCC/TCC.db"
-rw-r--r--  1 root  wheel  126976 Dec 18 10:46 /Library/Application Support/com.apple.TCC/TCC.db
$ ls -l ~/Library/Application\ Support/com.apple.TCC/TCC.db
ls: /Users/mark/Library/Application Support/com.apple.TCC/TCC.db: No such file or directory
```

- The signed test harness bundle `ca.buckaway.anton-cu.harness` is present at
  `~/Applications/Anton-CU Harness.app`, executable `Contents/MacOS/AXProbe`, hardened runtime
  (`flags=0x10000(runtime)`), Team `XYXZZT45G4` (the G2 Developer ID Application identity recorded
  in `17-observation-plane.md`), unchanged since 2026-12-14. No grant was added, changed or
  removed.
- The system `TCC.db` remains root-owned; the user-level `TCC.db` does not exist. The grant matrix
  was not read or modified this run (no `sqlite3` read, no edits), so individual grant rows remain
  **unrecovered** non-interactively. No grant-state change is claimed.
- **Gate split unchanged.** The default `macos-15` / local gate is grant-free by design: it runs
  through the `cu-core` platform seam, the `test-platform` fake and committed fixtures, so the
  structural goldens above do not need a TCC grant. Real-AX/TCC conformance remains the
  `tcc-integration` lane, which is not in `.github/workflows/ci.yml` and not a merge gate while no
  `anton-tcc-arm64` runner is registered (`OPEN-7` in `docs/CI-AND-RELEASE.md`); it is
  release-blocking, not a default-gate failure. *(Superseded 2026-12-28 by `RT163`: the
  `tcc-integration` lane is in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`), the
  `anton-tcc-arm64` runner is registered and online as `markmacmini-2` since 2026-12-27 (labels
  `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner v2.339.1 at `~/actions-runner`, LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2`), and the first green lane run on `main` is
  `52227710399` (head `edfed53`, 2026-12-28; T0–T7 and all required jobs success), with pre-merge
  `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`); the lane stays non-gate and
  release-blocking, and `OPEN-7` is closed.)*
- RD-21/RD-22 are unaffected: the host is macOS 27.4 (≥ 27.3), so the guide's System and App
  Protection Override + per-app **Choose App** path still applies; Bypass System Protections
  remains a recorded test-host fact only and is never a product path.

## Decision / closing

- **No structural golden failed** on the drifted host.
- **No fixture re-capture is needed**; `fixtures/kimicu-0.7.10/manifest.json` is unchanged and no
  new fixture was added, so there are no manifest entries to append.
- **Unrecovered:** the live TCC grant matrix (system `TCC.db` is root-owned; no read attempted)
  and any real-AX conformance run (out of scope for the grant-free default gate; `OPEN-7`).
  Nothing was guessed. *(Superseded 2026-12-28 by `RT163`: `OPEN-7` and `O-13` are closed; the
  `tcc-integration` lane landed in `.github/workflows/ci.yml` via PR #39 (squash `edfed53`), and
  real-AX conformance runs as its step T5, green in the first green lane run on `main`
  `52227710399` (head `edfed53`, 2026-12-28), with pre-merge `workflow_dispatch` validation run
  `52222684623` (head `c9bb2b9`).)*
- RD-27 is registered in `docs/ARCHITECTURE.md` §1.1 by RT143 citing this record; this spike does
  not edit `docs/ARCHITECTURE.md`.
- **Closing note (2026-12-24):** the fixture count at final RE10 is 57; the 49 fixtures verified at
  run time above was the pre-RE10 manifest (RE10 added the `tools`/`result`/`input` fixtures).
- **Closing note (2026-12-28):** `RT163` closed `O-13` and `OPEN-7`: the `tcc-integration` lane is in
  `.github/workflows/ci.yml` since PR #39 (squash `edfed53`), the `markmacmini-2` runner is
  registered and online since 2026-12-27, and the first green lane run on `main` is `52227710399`
  (head `edfed53`, 2026-12-28; T0–T7 and all required jobs success), with pre-merge
  `workflow_dispatch` validation run `52222684623` (head `c9bb2b9`). The drift record above is
  unchanged.
