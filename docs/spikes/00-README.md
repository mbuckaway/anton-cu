# 00-README

Phase-0 environment and capability probes for the Anton-cu port. Each record answers one question
that a later phase would otherwise discover the hard way: does the pinned toolchain exist, does the
SwiftUI shell API exist, can the peer-validation and input symbols be linked, is the machine already
trusted for Accessibility and Screen Recording, and can a signed artifact be produced at all.

**Run date:** 2026-12-11.
**Probe host:** macOS 27.2.1 (build 26B131), arm64, Xcode 27.2 toolchain (Swift 6.4.2, SDK
MacOSX27.2). This is the development host, **not** the macOS 14 golden host named in
`docs/PROJECTPLAN.md`; runtime results are host facts, not golden-host facts.
**Rule:** a failed or partial probe is recorded as observed and is never deleted or edited into a
pass.

## Status table

`PASS` = the probe ran here and produced the stated evidence. `ENTRY` = the mechanism is proven but
the live/runtime behaviour needs a grant, credential or target that cannot be created
non-interactively on this host; it is a required first task of the named phase. `BLOCKING` = the
named deliverable cannot be produced on this host and needs an external input.

| Probe | Evidence | Status |
|---|---|---|
| 01 toolchain — pinned stable compiler and local gate tools | `01-toolchain.md` §What was run | PASS |
| 01 toolchain — dated coverage nightly ≥ `2026-12-01` with `llvm-tools-preview` | `01-toolchain.md` §Observed result | ENTRY (RE1) |
| 02 UI shell boundary — SwiftUI `@main` + `MenuBarExtra` + `Settings` | `02-ui-shell-boundary.md` §What was run | PASS |
| 03 UDS peer validation — `Security` framework linkability | `03-uds-peer-validation.md` §What was run | PASS |
| 03 UDS peer validation — live same-user gate | `03-uds-peer-validation.md` §ENTRY | ENTRY (RE5) |
| 04 AX observation — preflight trust check | `04-ax-observation.md` §What was run | PASS |
| 04 AX observation — AX tree capture and Electron priming | `04-ax-observation.md` §ENTRY | ENTRY (RE2) |
| 05 ScreenCaptureKit — screen-capture preflight check | `05-screencapturekit.md` §What was run | PASS |
| 05 ScreenCaptureKit — real window/display capture | `05-screencapturekit.md` §ENTRY | ENTRY (RE3) |
| 06 input injection — `CGEventPostToPid` linkability | `06-input-injection.md` §What was run | PASS |
| 06 input injection — live pid-scoped posting | `06-input-injection.md` §ENTRY | ENTRY (RE4) |
| 07 signing — keychain → self-signed identity → `codesign` → `--verify` | `07-signing-notarization.md` §What was run | PASS |
| 07 signing — first Developer ID-signed, notarized release | `07-signing-notarization.md` §BLOCKING | BLOCKING (RE9) |

## Host facts established once

| Fact | Value | Source |
|---|---|---|
| Architecture | `arm64` | `01-toolchain.md` |
| macOS | 27.2.1 (26B131) | `01-toolchain.md` |
| Rust stable | `1.100.0 (0ef1bc386 2026-11-09)`, Cargo `1.100.0 (3acc79c0c 2026-11-05)` | `01-toolchain.md` |
| Rust edition | 2024 accepted by the pinned stable | `01-toolchain.md` |
| Swift | 6.4.2 (swiftlang-6.4.2.1.9, clang-2100.4.1.1.1), target `arm64-apple-macosx27.2.0` | `01-toolchain.md` |
| Accessibility trust | `AXIsProcessTrusted() == false` | `04-ax-observation.md` |
| Screen Recording preflight | `CGPreflightScreenCaptureAccess() == false` | `05-screencapturekit.md` |
| Developer ID identities | `0 valid identities found` | `07-signing-notarization.md` |
| Notarization credentials | no `~/.appstoreconnect/private_keys`, no `~/Library/Developer/notarytool` profile dir | `07-signing-notarization.md` |

## Scope and reconciliation notes

- These seven records are the **host/toolchain de-risk set**. They are not the `RT01`–`RT08`
  evidence probes (AX depth, snapshot layout, recording privacy, state schema, UDS transcript,
  control-surface bounds) required by `docs/PROJECTPLAN.md` §Phase 0; those still need their own
  records and fixtures.
- **Reconciled (2026-12-11):** `docs/PROJECTPLAN.md` now cites `docs/spikes/NN-<slug>.md` everywhere;
  no bare `spikes/` reference remains in the plan. These records are at the plan's canonical path, so
  no move is needed and the Phase 0 exit check cites them as-is.
- Runtime probes 04–06 ran as an ad-hoc `swiftc` binary, not as `AntonCU.app`. TCC keys a grant to a
  code identity, so the observed `false` values say nothing about the eventual app's grants; they
  say that **this host has no current grant** for this unsigned probe binary.
- The probe host is macOS 27.2.1 and the SDK is 27.2, while the deployment floor is macOS 14.0.
  Probe 02 type-checks against `arm64-apple-macos14.0`; every Swift file in the port must be built
  with an explicit deployment target so SDK 27 API surface cannot leak in accidentally.
