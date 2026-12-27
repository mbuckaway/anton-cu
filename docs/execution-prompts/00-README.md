# Execution prompts — index

Single-writer artifact. One self-contained paste-and-run prompt per epic, paired 1:1 with its task
sheet in `docs/epic-task-sheets/`. Load a prompt into the matching writer agent named inside it
(`tdd-rust-writer` for Rust, `tdd-swift-writer` for the SwiftUI shell, `shell-code-writer` for
probes/scripts, `config-writer` for workflow/config).

Dependencies are defined once in `docs/PROJECTPLAN.md` §2.2.

| Prompt | Epic | Phase | Owns | Tasks | Depends on |
|---|---|---|---|---|---|
| [RE1-walking-skeleton.md](RE1-walking-skeleton.md) | RE1 | 0–1 | workspace, protocol, service, UDS hello/invoke, `list_apps` | RT01–RT16, RT16A | Phase-0 spike records (`docs/spikes/`) |
| [RE2-observation-plane.md](RE2-observation-plane.md) | RE2 | 2 | AX capture/render/snapshot store, window/app tools | RT17–RT28, RT17A | `RE1` |
| [RE3-screenshots.md](RE3-screenshots.md) | RE3 | 3 | ScreenCaptureKit, attachments, preview | RT29–RT34 | `RE2` |
| [RE4-input-plane.md](RE4-input-plane.md) | RE4 | 4 | click/type/key/scroll/drag/set/select/secondary/paste | RT35–RT47, RT35A, RT47A | `RE2`, `RE3` |
| [RE5-control-surfaces.md](RE5-control-surfaces.md) | RE5 | 5 | full UDS, MCP stdio, peer validation, approval | RT48–RT58 | `RE1`–`RE4` |
| [RE6-menu-bar-app.md](RE6-menu-bar-app.md) | RE6 | 6 | SwiftUI shell, panel routes, onboarding | RT59–RT68, RT107–RT115 | `RE5` |
| [RE7-lifecycle-install.md](RE7-lifecycle-install.md) | RE7 | 7 | launch agent, TCC, state, install/uninstall | RT69–RT74, RT116 | `RE6` |
| [RE8-record-replay.md](RE8-record-replay.md) | RE8 | 8 | consent, sources, filter/redact, HUD, storage | RT75–RT86 | `RE4`, `RE5`, `RE6` |
| [RE9-distribution-update.md](RE9-distribution-update.md) | RE9 | 9 | signed/notarized release, update path | RT87–RT96, RT122–RT133 | `RE7`, `RE8` |
| [RE10-parity-hardening.md](RE10-parity-hardening.md) | RE10 | 10 | parity closure, hardening, 1.0 | RT97–RT106, RT134–RT147 | `RE1`–`RE9` |
| [RE11-ui-contract-conformance.md](RE11-ui-contract-conformance.md) | RE11 | 6–10 (continuous) | UI doc trace matrix, conformance audit, index upkeep, 1.0 lock | RT117, RT119–RT121 | `RE6`, `RE10` |

## Sequencing

Dependencies are honored strictly; a dependency cycle is resolved in explicit passes, never by
weakening a gate. Phase 0 (the `docs/spikes/` evidence set) is an entry condition for RE1: the epic
verifies the spike record and stops with `BLOCKING:` if it is missing — it does not fabricate a pass.

## Supersession note

`RD-20` adopts the macOS 27.3 (build 26C60) arm64 golden host with macOS 14 as the deployment floor
and supersedes the macOS 14 golden-host recipe wording in the completed RE1 and RE2 historical
prompts (`RE1-walking-skeleton.md`, `RE2-observation-plane.md`). Their paired sheets keep their
**DONE** statuses and their history is not rewritten.
