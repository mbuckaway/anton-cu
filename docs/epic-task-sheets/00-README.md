# Epic task sheets — index and status board

Single-writer artifact. One sheet per epic; each sheet is paired 1:1 with its execution prompt in
`docs/execution-prompts/`.

| # | Sheet | Epic | Phase | Milestone | Status | Topic branch |
|---|---|---|---|---|---|---|
| 1 | [RE1-walking-skeleton.md](RE1-walking-skeleton.md) | RE1 Walking skeleton | 0–1 | M1 | DONE — merged via PR #14 | `main` (branch deleted) |
| 2 | [RE2-observation-plane.md](RE2-observation-plane.md) | RE2 Observation plane | 2 | M2 | DONE — PR #15 | `topic/re2-observation-plane` (branch deleted) |
| 3 | [RE3-screenshots.md](RE3-screenshots.md) | RE3 Screenshots | 3 | M3 | DONE — PR #18 (squash, 1be4b58) | `main` (branch deleted) |
| 4 | [RE4-input-plane.md](RE4-input-plane.md) | RE4 Input plane | 4 | M4 | DONE — PR #21 | `main` (branch deleted) |
| 5 | [RE5-control-surfaces.md](RE5-control-surfaces.md) | RE5 Control surfaces | 5 | M5 | Not started | `topic/re5-control-surfaces` |
| 6 | [RE6-menu-bar-app.md](RE6-menu-bar-app.md) | RE6 Menu-bar app + onboarding | 6 | M6 | Not started | `topic/re6-menu-bar-app` |
| 7 | [RE7-lifecycle-install.md](RE7-lifecycle-install.md) | RE7 Lifecycle & install | 7 | M7 | Not started | `topic/re7-lifecycle-install` |
| 8 | [RE8-record-replay.md](RE8-record-replay.md) | RE8 Record/replay | 8 | M8 | Not started | `topic/re8-record-replay` |
| 9 | [RE9-distribution-update.md](RE9-distribution-update.md) | RE9 Distribution & update | 9 | M9 | Not started | `topic/re9-distribution-update` |
| 10 | [RE10-parity-hardening.md](RE10-parity-hardening.md) | RE10 Parity closure & 1.0 | 10 | M10 | Not started | `topic/re10-parity-hardening` |
| 11 | [RE11-ui-contract-conformance.md](RE11-ui-contract-conformance.md) | RE11 UI contract conformance | 6–10 (continuous) | M10 | Not started | `topic/re11-ui-contract-conformance` |

## ID namespace (frozen)

| Prefix | Owner document |
|---|---|
| `RD-1`..`RD-23` (+`2A`/`4A`/`5A`) | `docs/ARCHITECTURE.md` §1.1 |
| `R-01`..`R-121` | `docs/REQUIREMENTS.md` |
| `RFR-1`..`RFR-13` | `docs/PARITY.md` |
| `U-01`..`U-50` (+`U-50A`..`U-50F`), `D-01`..`D-23`, `B-1`..`B-11`, `F-1`..`F-10` | `docs/PARITY.md` |
| `RE1`..`RE11`, `RT01`..`RT121`, `M0`..`M10`, `PR-1`..`PR-n` | `docs/PROJECTPLAN.md` |
| `Q1`..`Q15` | `docs/DESIGN.md` |
| `O-1`..`O-15`, `SIGN-1` | `docs/CI-AND-RELEASE.md` |
| `G-n` | **Scoped per document**, not global: each runbook and task sheet numbers its own gotchas, so `G-1` differs by file. Cite doc-qualified (`docs/runbooks/local-development.md` G-1). |
| `OPEN-n` | **Scoped per document**, not global: a per-epic open item, numbered in its own sheet. Cite doc-qualified (`RE5` sheet `OPEN-3`), never as a bare global id. |

## Status board

Dependencies are defined once in `docs/PROJECTPLAN.md` §2.2.

| Epic | Status | Branch / PR |
|---|---|---|
| RE1 | DONE | `main` (PR #14, branch deleted) |
| RE2 | DONE — PR #15 | `topic/re2-observation-plane` (branch deleted) |
| RE3 | DONE — PR #18 (squash, 1be4b58) | `main` (branch deleted) |
| RE4 | DONE — PR #21 | `main` (branch deleted) |
| RE5 | Not started | — |
| RE6 | Not started | — |
| RE7 | Not started | — |
| RE8 | Not started | — |
| RE9 | Not started | — |
| RE10 | Not started | — |
| RE11 | Not started | — |

Remediation 2026-12-18: [PR #23](https://github.com/mbuckaway/anton-cu/pull/23) (open, CI green
including `Gate success` run `50438886783`) on `topic/re1-re4-audit-remediation` lands the RE1–RE4
audit remediation (RT51 peer gate landed, binding enforcement, delivery seams, fixture/doc
corrections) before RE5 starts; RE1–RE4 remain DONE, and RE5 remains Not started until PR #23
merges (RT51 and the RT53 admin-gate/preview/admin error contract have landed in that PR; the
other RE5 tasks remain).

## Supersession note

`RD-20` adopts the macOS 27.3 (build 26C60) arm64 golden host with macOS 14 as the deployment floor
and supersedes the macOS 14 golden-host recipe wording in the completed RE1 and RE2 historical sheets
(`RE1-walking-skeleton.md`, `RE2-observation-plane.md`) and their paired execution prompts. Their
history is not rewritten and both statuses remain **DONE**.
