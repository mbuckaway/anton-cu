# Anton-CU Mac app UI

This directory is the build contract for the **macOS SwiftUI shell**. It turns the nine React
mockups in [`../mockups`](../../mockups) into a specification an engineer or an agent can implement
without guessing: every control, role, state, string, geometry value, focus rule, VoiceOver label,
token, icon, motion behaviour and copy key.

The product is **Anton-CU**, a local-only desktop-control app for macOS. A Rust service owns the
desktop capability and state; the SwiftUI shell is a thin client that renders the service over a
Unix-domain socket. There is **no telemetry, no cloud service, no remote listener and no background
network call**. The only network egress is a user-initiated download of a published GitHub Release,
verified before use.

Windows and Linux shells are future work. Every document keeps the portable seam explicit so those
shells can reuse the ids, copy keys, state machines and protocol; only the menu/window/TCC adapter
changes. [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md) is that seam row by row: what ports verbatim
and what a new shell rebuilds against its own platform API.

## Authority order

When two documents disagree, the higher item wins:

1. [`../ARCHITECTURE.md`](../ARCHITECTURE.md) — the RD register (RD-1, RD-3, RD-7, RD-10, RD-15, RD-16 in particular).
2. [`../DESIGN.md`](../DESIGN.md) — the frozen wire/admin contract and the design decisions (Q7, Q11, Q12).
3. [`../REQUIREMENTS.md`](../REQUIREMENTS.md) — R-80…R-94 and R-116…R-121.
4. [`../UI-CONTRACT.md`](../UI-CONTRACT.md) and the generated
   [`../ui-control-registry.json`](../ui-control-registry.json).
5. This directory's narrative documents.
6. [`../../mockups`](../../mockups) — the visual source; copy and interactions there are illustrative.

Do not fork the control list. The single source of truth is
[`../../mockups/src/screens/control-spec.json`](../../mockups/src/screens/control-spec.json); the
generated [`UI-INVENTORY.md`](UI-INVENTORY.md) and the JSON both come from it. Edit the spec, then run
`node scripts/gen-ui-registry.mjs --write`.

## Document map

| Document | Answers |
|---|---|
| [`README.md`](README.md) | This index: authority order, document map, naming rules, security posture, evidence labels, change process. |
| [`UI-INVENTORY.md`](UI-INVENTORY.md) | What every screen and control is: id, role, kind, owner, origin, default, states, visibility, enablement, action, copy key. **Generated.** |
| [`UI-DATA-MAP.md`](UI-DATA-MAP.md) | Which service op feeds each control, what the shell stores, what it must never write, and how typed errors become copy. |
| [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) | Focus order, key equivalents, panel behaviour, VoiceOver labels/values/hints, and announcements. |
| [`UI-DESIGN-SYSTEM.md`](UI-DESIGN-SYSTEM.md) | Colour, typography, spacing, radii, materials, the 34-icon SF Symbols map, and motion. |
| [`UI-COPY-DECK.md`](UI-COPY-DECK.md) | Every user-visible string with a stable key, context and plural rules. |
| [`UI-GEOMETRY.md`](UI-GEOMETRY.md) | Measured panel/HUD/preview/card geometry, per-route height and scroll policy, display clamping. |
| [`UI-LOCALISATION.md`](UI-LOCALISATION.md) | String catalog layout, key rules, English plurals/formatting, and how additional languages are added (picker appears when >1 localization). |
| [`UI-GAP-REGISTER.md`](UI-GAP-REGISTER.md) | The 13 previously unfrozen points, their decisions, and the residual open items. |
| [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md) | The portable seam row by row: what a Windows/Linux shell copies verbatim (ids, copy keys, state tokens, action verbs, admin ops, error codes, tokens) and what only the macOS shell implements. |

[`../runbooks/mockups-to-mac-app.md`](../runbooks/mockups-to-mac-app.md) is the process companion for taking a frozen mockup set to a signed Mac app; it sits outside the frozen ten and is not counted in the review walk.

**Freeze (2026-12-26; count superseded).** The ten documents above and the control registry were
frozen at **9 screens, 120 controls** at the RE11 freeze (`node scripts/gen-ui-registry.mjs
--check`); RE12 `RT164` added `panel-dashboard.quit` (121), the permission-guide controls on screen
03 brought the registry to 130, and the 2026-12-31 zero-FDA Safari setup revision brought it to 137.
The 2027-01-01 Anton identity revision removes the `choose-menu-bar-icon` control (with its copy
keys) and the visible Proposal blocks; the registry is **9 screens, 136 controls** (`01` 35, `02` 9,
`03` 17, `04` 22, `05` 16, `06` 7, `07` 8, `08` 10, `09` 12) and `CopyKeys` holds **312** keys
(English only). Screen `08` and `09` keep `origin: proposal` registry metadata. The dated
trace-matrix freeze line lives in [`../PROJECTPLAN.md`](../PROJECTPLAN.md) §2.3 (the authoritative
count), and the freeze commit is the RE11 squash-merge commit of PR #35 on `main` (branch deleted).

## Referenced by

`RE11` keeps each document in this set referenced from the plan and the UI epics; conformance is
verified during review (RE11), with no automated check. The authoritative mapping is:

| Where | References |
|---|---|
| [`../ARCHITECTURE.md`](../ARCHITECTURE.md) | Companion list + §4.3 concern table (all ten) |
| [`../DESIGN.md`](../DESIGN.md) | Companion list + §6.8 UI presentation contract (all ten) |
| [`../PROJECTPLAN.md`](../PROJECTPLAN.md) | §2.3 UI contract references (all ten) |
| [`../epic-task-sheets/RE6-menu-bar-app.md`](../epic-task-sheets/RE6-menu-bar-app.md) | Full set — the shell is the UI implementation |
| [`../epic-task-sheets/RE11-ui-contract-conformance.md`](../epic-task-sheets/RE11-ui-contract-conformance.md) | Full set — cross-doc conformance |
| Other epic sheets/prompts | A relevance-scoped subset (see PROJECTPLAN §2.3) |

If a document is added, renamed or removed, update this list and `PROJECTPLAN` §2.3 in the same PR;
review (RE11) treats an unknown or orphan UI doc as a finding.

## Naming rules

| Form | Use | Never change |
|---|---|---|
| **Anton-CU** | Product display name in prose, panel heading, About, docs. | — |
| `anton-cu` | Repo, binary, protocol (`ANTON-CU-UDS-1`), environment prefix (`ANTON_CU_*`). | yes |
| `AntonCU` | Bundle name, state directory, launch-agent component (`apps/AntonCU`, `AntonCU.app`). | yes |
| `anton-cu.<screen>.<testid>` | Swift accessibility identifier and snapshot id. | yes |
| `Kimi Code` | A detected third-party agent label only. | — |
| `KimiCU`, `kimi-cu`, `ai.kimi.cu` | Historical provenance in the reverse-engineering docs only. | yes |

Identifiers are ASCII, lowercase, hyphen-separated and locale-independent. Never localise or rename
an identifier, and never derive a copy key from one.

## Security posture (non-negotiable)

These are requirements, not slogans. A UI change that violates one is rejected.

1. **Local only.** No analytics, crash reporting, event upload or "usage improvement" channel. Nothing
   about the user, machine, apps, screen or agent actions leaves the Mac.
2. **Loopback only.** The service binds a Unix-domain socket. There is no TCP listener, no LAN mode,
   no wildcard bind, no relay and no remote client. The shell never opens a listener.
3. **No cloud dependency.** No account, vendor service, hosted state or remote configuration. The app
   works with the network disconnected.
4. **One egress.** A user-initiated download of published GitHub Release assets for install or
   update. It carries no user data and is verified before use.
5. **Recording is opt-in, visible and local.** Capture never starts silently; the HUD is visible; the
   user can stop it; files stay on the machine.
6. **The shell is presentation only.** No tool logic, no observation parsing, no permission decision,
   no direct write to the service state directory, no second protocol.
7. **Access beyond the local system is forbidden.** A feature that cannot be built inside the local
   trust boundary is not built.

The security route (09) is a read-only posture view. It must never grow a control that mutates
permissions or opens a network path.

## How the contract is gated

```sh
node scripts/gen-ui-registry.mjs --check     # spec ↔ JSON ↔ inventory, plus copy-key coverage
cd mockups && npm run typecheck && npm run build
bash scripts/capture-mockups.sh              # 18 screenshots, zero console errors
node scripts/measure-mockups.mjs --check     # geometry matches the recorded measurement
bash scripts/visual-conformance.sh           # local/epic: own-code capture + comparator → report.md
```

The visual conformance gate captures the built app's own surfaces in-process
(`WindowCapture.swift`; no `screencapture`, no subprocess) through `scripts/capture-app.sh` and
compares them with the approved mockups through `scripts/compare-ui-captures.swift`, writing
`build/ui-captures/report.md`. It is a local/epic gate, not a CI job; the workflow is recorded in
[`../runbooks/mockups-to-mac-app.md`](../runbooks/mockups-to-mac-app.md) Phase 9 and
[`../runbooks/local-development.md`](../runbooks/local-development.md) §2.1.

A control may be disabled or hidden at runtime, but it keeps its identifier. Adding a control is
additive; renaming or removing one is a contract break and needs a version note.

## Evidence labels

The mockups were not captured from a running original app. Each screen and control carries an
`origin` value in the spec:

- `evidence` — structure or behaviour recovered from the original binary, assets or Swift metadata.
- `structure` — the structure is recovered; labels and exact copy are design.
- `proposal` — the screen or control is an Anton-CU addition with no original equivalent (screens
  08 and 09 keep this metadata as provenance; they render no visible Proposal tag or note).
- `port` — an Anton-CU extension of a recovered pattern (for example the fourth detected agent).

Do not present a design decision as recovered evidence.
