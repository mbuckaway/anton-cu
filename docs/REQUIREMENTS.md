# Anton-cu — requirements register (frozen)

| Item | Value |
|---|---|
| Project | Anton-cu — local-only desktop-control service for AI agents on macOS |
| Repo | `mbuckaway/anton-cu` |
| Status | **Frozen register.** This document owns `R-01`..`R-120`. No implementation exists at this revision; every requirement is an obligation on the target, not a claim about a shipped binary. |
| Sources | `docs/source-inventory.md` (KimiCU 0.7.6 fact base, sha256 `47eef14f…13c`); `docs/PARITY.md` (the `RFR-n` register and 171-row cutover gate, pinned to `f7982596ce6133bf88f5e9ba5ecccbfd5acd4dca`) |
| Lens | macOS 14+, arm64, one local machine, no cloud; Rust workspace (`cu-core` / `cu-macos` / `cu-service`) plus a thin SwiftUI shell (`apps/AntonCU`) |

**Companion documents.** `ARCHITECTURE.md` (RD-1..RD-15, planes, flows), `DESIGN.md` (the how), `PARITY.md` (`RFR-1`..`RFR-13`, matrices, divergences, blocking), `ANTON-CU-DESIGN-AND-FLOW.md` §14–§15 (flows and design requirements), `CI-AND-RELEASE.md` (gate and release), `docs/source-inventory.md` (evidence).

**Precedence.** The source inventory wins for observed source behaviour. `ARCHITECTURE.md` wins for target design. `PARITY.md` wins for cutover status. This document wins for **what must be true** of the target and for the meaning of every `R-id`. A requirement that conflicts with a parity row is a finding, not an edit: file it against the owning document.

**ID contract.** `R-01`..`R-09` posture and security · `R-10`..`R-19` service and control plane · `R-20`..`R-29` tools, schemas and results · `R-30`..`R-39` observation · `R-40`..`R-49` screenshots · `R-50`..`R-59` input · `R-60`..`R-69` recording · `R-70`..`R-79` permissions and onboarding · `R-80`..`R-89` UI routes · `R-90`..`R-99` presentation-shell contract · `R-100`..`R-109` update, distribution and install · `R-110`..`R-115` platform seam · `R-116`..`R-120` agent MCP configuration and Safari automation detection (RD-15).

**Level vocabulary.** `L1` = system invariant binding every component; violation is a security or product defect. `L2` = service or wire contract binding the Rust service and every client. `L3` = surface behaviour binding one tool, route or platform implementation. All rows are mandatory; the level states the blast radius, not a priority.

**Trace contract.** Each row traces to a design-document section, a `PARITY.md` `RFR-n`, or a `docs/source-inventory.md` fact (or a combination). `RFR-n` and `RD-n` are defined in their owner documents and cited here by reference only. This register defines no `RFR`, `RD`, `PR` or `M` id.

**Change control.** Requirements are never renumbered. New requirements append at the next free id in their band (`R-19A`, `R-59A`); retired ids stay in place, struck through, with the merge target recorded. A requirement that cannot be satisfied from the pinned evidence is not deleted; it is raised as a `BLOCKING:` against the owning document. No requirement may be deferred as "later".

**Retired rows.** Two ids were retired during register consolidation and are retained so no id is renumbered. Retired rows carry no task and are excluded from the WBS-100% check by design.

---

## 1. Local-only posture and security (R-01..R-09)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-01 | L1 | The product emits **no telemetry, analytics, crash reporting, remote configuration, event upload or background update poll**; no vendor endpoint, device identity or tool-call event exists in any component. | `DESIGN.md` §1 non-goals; RD-7; `RFR-1` (`uds31`), `RFR-4` (`mcp06`); `source-inventory.md:604-615,736-751` |
| R-02 | L1 | There is exactly **one local control plane**: an AF_UNIX stream socket in the state directory, mode 0600. No TCP listener, Mach service, Bonjour, LAN discovery, wildcard bind, relay or remote client exists. | `ARCHITECTURE.md` §2 rule 1, §7.2; RD-2; `RFR-1`; `source-inventory.md:30-37,443-446` |
| R-03 | L1 | Peer admission is same-uid (`getpeereid` against `getuid`), a 32-byte `LOCAL_PEERTOKEN`, and SecCode policy over team, bundle and designated requirement; an unsigned same-user peer is rejected unless the developer override `ANTON_CU_ALLOW_UNSIGNED_PEERS=1` is set, and that override is compiled out of release builds. | `ARCHITECTURE.md` §7.3; RD-2; `RFR-3`; `source-inventory.md:81-86,656-658` |
| R-04 | L1 | The runtime token is a 36-byte UUID stored at `runtime.token` with mode 0600, compared in **constant time** with no data-dependent early exit, and never copied into a reply, diagnostic line or log. | `DESIGN.md` §6.7, Q3; RD-2; `RFR-3`; `source-inventory.md:85,454,656` |
| R-05 | L1 | The deny floor is explicit: an unauthenticated or rejected peer is closed with **no error frame**; rejection is logged as a peer-uid or peer-identity line and the connection never reaches the dispatcher. | `ARCHITECTURE.md` §7.3 steps 1-5; `RFR-3`; `source-inventory.md:81` |
| R-06 | L1 | The **only network egress** is a user-initiated HTTPS download of GitHub Releases assets; it carries no user or machine data, runs only on an explicit user action, and every asset is verified before use. | `ARCHITECTURE.md` §7.2, §8.3; RD-7, RD-9; `RFR-12`; `source-inventory.md:640-642` |
| R-07 | L1 | The **admin tier** (`status.get`, permission, desktop-access, recording, preview and update ops) is accepted only from peers whose code signature matches the Anton-cu app identity; an admitted agent peer cannot toggle desktop access, start a recording or drive an update. | `ARCHITECTURE.md` §4.2, §7.1; RD-4A; `RFR-2` (`uds33`); `source-inventory.md:443-446` |
| R-08 | L1 | No failure silently degrades to a less-safe path: a missing SkyLight symbol, missing permission, failed signature, stale reference or failed capture returns a typed failure; input never falls back to a global event post. | `DESIGN.md` §4.2 rule 6; RD-6; `RFR-9`; `source-inventory.md:372-376` |
| R-09 | L1 | Local storage follows one posture: state root 0700 and files 0600; screenshots are never persisted by the service; recordings live only under the recordings path; preview frames are memory-only and cleared at session end. | `ARCHITECTURE.md` §5.3, §7.6, §9.3; RD-8; `RFR-3`, `RFR-8`; `source-inventory.md:378-379,452-456` |

## 2. Service, control plane and lifecycle (R-10..R-19)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-10 | L1 | One binary provides the verbs `service`, `mcp` and `update`; the service runs as the logged-in user under a per-user launch agent, never as root, with no privileged helper, `.pkg` or Installer certificate. | `ARCHITECTURE.md` §3, §7.7; RD-1, RD-2A, RD-9; `RFR-12`; `source-inventory.md:439-446` |
| R-11 | L2 | A frame is a 4-byte little-endian `u32` body length followed by an opaque UTF-8 JSON body with **no type or tag byte**; a declared body over 8 MiB closes the connection with no error frame. | `DESIGN.md` §6.1; RD-5A; `RFR-1`; `source-inventory.md:34,37` |
| R-12 | L2 | Receive uses one `recv` of at most 65,536 bytes per readiness event into a fresh buffer with a persistent partial-frame accumulator; send is non-blocking with `EAGAIN` retried at 10 ms for about 2 s, then the stalled client is dropped; an oversize reply becomes `response_too_large`, then closes if still oversize. | `DESIGN.md` §6.1; `RFR-1`; `source-inventory.md:35,38-41` |
| R-13 | L2 | `hello` requires protocol `ANTON-CU-UDS-1`, version 1 and the runtime token; its reply carries `session_id`, the frozen 18 `methods` and the 14-key capability map, with optional `context_menu_owner` and `service_identity`. | `DESIGN.md` §6.2; RD-11; `RFR-2`; `source-inventory.md:61-63,73` |
| R-14 | L2 | `invoke` enforces the pinned gate order: non-empty `request_id` → session match → known method → duplicate guard → approval when required → positive `deadline_ms` → arguments re-encode → pending registration → deadline timer → dispatch. A duplicate replies `duplicate_request`. | `DESIGN.md` §6.3; `RFR-2`; `source-inventory.md:66,112-116` |
| R-15 | L2 | `cancel` requires matching `request_id` and `session_id`, replies `request_not_found` for a miss and `cancelled` on a hit; `finish_cell` requires a live menu owner and no in-flight request; a pre-auth non-hello type is `unauthorized`, an unknown post-auth type is `invalid_request`. | `DESIGN.md` §6.3; `RFR-2`; `source-inventory.md:64-67` |
| R-16 | L2 | Every admitted request carries a positive deadline and a cancellation token; the first terminal outcome wins (reply, deadline, cancel, disconnect) because `completed` is set before I/O; expiry replies `deadline_exceeded` with the pinned 79-byte text; the MCP front-end supplies the 180 s default when the agent omits one. | `DESIGN.md` §5.3, §7.3; `RFR-2`; `source-inventory.md:102-104` |
| R-17 | L2 | Pending requests are keyed by `request_id` with a duplicate guard; a deadline reply neither removes the entry nor resets completion; disconnect marks all non-completed entries cancelled with `disconnected` and closes the input session; logical close is idempotent and never calls `close(2)` twice. | `DESIGN.md` §5.2; `RFR-1`; `source-inventory.md:112-116` |
| R-18 | L2 | The service runs a 15 s watchdog over the listen fd and socket path, rebinds on `listen-fd-invalid` or `path-missing-or-replaced` with backoff `min(0.5·2^retry, 30) s`, and reports one of `stopped`, `rebinding`, `listening` (plus `disabled` when the provider is absent). | `ARCHITECTURE.md` §3; RD-2A; `RFR-1`; `source-inventory.md:51-53` |
| R-19 | L2 | The admission gate executes one tool at a time, drains maintenance only at depth zero, acquires its lock in bounded slices (about 25 ms) and is cancellation-aware; the job queue is bounded at 256 and pending requests per connection at 32, refusing excess with a typed error. | `DESIGN.md` §5.4; `RFR-2`; `source-inventory.md:92-96` |

## 3. Tools, schemas and results (R-20..R-29)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-20 | L2 | The public surface is exactly the **18 frozen tools** (`list_apps`, `list_windows`, `get_window`, `launch_app`, `get_app_state`, `get_window_state`, `activate_window`, `click`, `type_text`, `press_key`, `scroll`, `set_value`, `perform_secondary_action`, `select_text`, `drag`, `paste`, `drag_paths`, `debug_tap`) plus the two pseudo-tools; dispatch follows **tag order**, not catalog order, and an unknown name returns `unknown tool: <name>`. | `DESIGN.md` §2.3, §3.3; `RFR-5`; `source-inventory.md:165-192` |
| R-21 | L2 | Every tool accepts the pinned input schema: required fields, defaults, enums and numeric bounds exactly as observed, including `get_app_state` `offset` 0..4000 and `limit` 1..1000 default 120, `click` `count` 1..3 and `hold_ms` 0..500 default 40, `drag_paths` 1..500 strokes of 2..1024 points. | `PARITY.md` matrix 3; `RFR-5`; `source-inventory.md:194-217` |
| R-22 | L2 | The canonical alias map and generic key set are accepted on input; canonical names are never renamed and aliases are never emitted on output. `window` is accepted as observed; its meaning is fixture-gated, not guessed. | `DESIGN.md` §2.3; `RFR-5`; `source-inventory.md:221-239` |
| R-23 | L2 | `list_apps` returns running and installed apps sorted by localized name with running-wins dedupe and pid 0 for not-running; `list_windows` scopes pid → app → all, drops sub-1×1 and non-layer-0 windows; `get_window` requires `window_id` and returns `stale_window` with the pinned message on a miss. | `RFR-5`, `RFR-6`; `source-inventory.md:198-200,260-262` |
| R-24 | L2 | `launch_app` launches with `activates=false` and never raises; `activate_window` supports window-id or pid mode, binds the window for later input, reports `foreground_changed`, and reproduces the recovered effect-slot quirk only if the wire fixture confirms it. | `RFR-9`, `RFR-6`; `source-inventory.md:201,204,672` |
| R-25 | L2 | `get_app_state` returns the ~40-field `GetAppStateResult` with the pinned gate order (decode → page validation → target → resolve → permission → windows → detect/prime → monitor → snapshot → 10 s cap → ≤3 extra windows → readback → diagnostics); `get_window_state` is an adapter with the bug-compatible `include_screenshot == Some(false) && include_text != Some(true)` guard. | `RFR-5`, `RFR-6`, `RFR-7`; `source-inventory.md:202-203,263` |
| R-26 | L2 | The typed result contract is frozen: `ok` = executed without a typed failure; `verified` = postcondition positively observed (nil ≠ false); `effect` is the qualitative outcome with `unverifiable` as delivered-but-unconfirmed; `verification_required` names the follow-up channel; `error_code` is the stable machine discriminator. | `DESIGN.md` §7.2; `RFR-6`; `source-inventory.md:250-254` |
| R-27 | L2 | Bespoke envelopes reproduce the pinned shapes: `list_apps`, `list_windows` (`error:null` on success), `get_window`, `get_app_state` (defaults plus one error string, no invented code), and `drag_paths` (the result carries a top-level `ok` per RD-13). | `RFR-6`; RD-13; `source-inventory.md:256-264,668` |
| R-28 | L3 | `debug_tap` exists but is **release-gated** behind an explicit flag; the availability policy is recorded as an RD before the tool can ship, because the source build shows no guard and the design requires one. | `DESIGN.md` §3.5; `RFR-9` (`in18`); `source-inventory.md:215,678`; `PARITY.md` B-5 |
| R-29 | L3 | `control_panel.open` (18-byte literal) and `control_panel.open_bu` (21-byte literal) are compared before JSON parsing, hop to the main queue, reply once and bypass the tool pipeline; they are not added to the 18-tool method list. | `RFR-5`; `source-inventory.md:216-217,676` |

## 4. Observation and accessibility (R-30..R-39)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-30 | L2 | Accessibility capture is bounded to at most 4,000 nodes, depth 63, 2,097,152 UTF-8 bytes of attribute text and a 5 s monotonic traversal deadline read once before the first node; cancellation is polled per node and wins over the deadline; truncation reasons are the exact strings `time_cap`, `request_cancelled`, `menu_layout_probe_budget`, `byte_cap` plus walker tags. | `DESIGN.md` §4.1; RD-5; `RFR-7`; `source-inventory.md:283-298` |
| R-31 | L2 | Each node is read with one `AXUIElementCopyMultipleAttributeValues(options:0)`, never single-attribute reads; the eight string attributes, CFBoolean-only `AXEnabled`/`AXFocused`, tri-state `focused`, position/size/frame typing and always-fetched action names follow the recovered semantics; the messaging timeout is 0.2 s before every read. | `RFR-7`; `source-inventory.md:293-297` |
| R-32 | L2 | Renderer output is byte-exact: header and identity lines, surface/flag/truncation lines, bounds legends, the `windows.count >= 2` block, and node pages as `("  " × depth) + "- " + escaped description` fenced with ```` ```text ````, with newline-class bytes escaped as `\n`. | `RFR-7`; `source-inventory.md:300-309` |
| R-33 | L2 | The snapshot store holds one entry per pid with **no entry TTL**; `publish` mints a UUID snapshot id, sets capture time, clears the page lease and needs-observation flag; `invalidate` removes the entry and clears a matching action target; resolution prefers the pinned `ActionTarget.snapshot` when pid and observed id match. | `RFR-7`; `source-inventory.md:122-125,130` |
| R-34 | L2 | The AX page lease is valid only while `0 <= now - startedAt < 60 s`; `readPage` validates in the pinned order (lease id → pid → snapshot id → entry/lease match → app selector → TTL → window binding → `ax_filter` → offset) and returns one of the six byte-exact failures, including `AX pages expired after 60 seconds; start a new AX page`. | `RFR-7`; `source-inventory.md:126-129` |
| R-35 | L2 | An action binds `snapshot_id` + `index` + `screenshot_id` (optionally `window_id`), and a stale, foreign or expired binding is refused **before any input** with the 120-byte binding error. | `DESIGN.md` §6.5; `RFR-7`; `source-inventory.md:131` |
| R-36 | L2 | Paging accepts `offset` 0..4000 and `limit` 1..1000 default 120, requires a snapshot id when `offset > 0`, and requires `mode=ax` plus an explicit app or pid. Where `limit` is enforced is fixture-gated. | `RFR-7`; `source-inventory.md:298`; `PARITY.md` U-24 |
| R-37 | L2 | Chromium-like apps are classified before snapshotting as `is_electron`, `has_cef`, `has_chromium_input_surface`; `primeChromiumAX` runs conditionally on the same capture path before the snapshot; the flags are load-bearing for action routing. | `RFR-7`; `source-inventory.md:315-317` |
| R-38 | L2 | `get_app_state` caps capture at `uptime + 10 s` when no cancellation token is present, attaches at most three extra windows, and `mode=image` skips the AX probe and **does not publish a snapshot or cache an index**; the image-mode consequence is fixture-gated. | `RFR-7`; `source-inventory.md:346-348`; `PARITY.md` U-25 |
| R-39 | L2 | Burst context reuses the front window only when the decision ladder permits: TTL from `ANTON_CU_BURST_CONTEXT_MS` default 2000 ms, then context/key, expiry, anchor and ±2.0 pt frame checks in order; an invalidation tag clears the cached context and a reuse refreshes its timestamp. | `RFR-9` (`in22`); `source-inventory.md:138-141` |

## 5. Screenshots and attachments (R-40..R-49)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-40 | L2 | Screen capture supports the five modes in tag order (window-by-id, app-by-pid smart target, window-by-id ignoring shadows, subregion, display) and queries shareable content with exclude-desktop **false** and on-screen-only **true**. | `RFR-8`; `source-inventory.md:336-339` |
| R-41 | L2 | A failed `CGPreflightScreenCaptureAccess` throws immediately with the permission case; there is no prompt, retry, timer or recovery path inside capture. | `RFR-8`; `source-inventory.md:337` |
| R-42 | L2 | Geometry is intersected with a display and offset to a display-local source rect; a null or sub-1×1 region and a crop miss return the pinned errors; windows of `com.apple.SecurityAgent` and `com.apple.LocalAuthentication.UIAgent` are blanked; `showsCursor` is off. | `RFR-8`; `source-inventory.md:340-344` |
| R-43 | L2 | JPEG encoding happens after masking and cropping with `detail` selecting quality; `CaptureResult` carries image data, pixel dimensions, sampled rect and the blank flag; pixel payload production is fixture-gated, not invented. | `RFR-8`; `source-inventory.md:354-355`; `PARITY.md` U-26, U-27 |
| R-44 | L2 | A top-level attachment carries the five source keys (`id`, `screenshot_id` with fallback `"screenshot"`, `mime_type:"image/jpeg"`, `byte_length`, `data_base64`) plus `sha256` per RD-12 (target-only field); per-window ids are `screenshot:<window_id>` and dedupe against the top-level id. | `RFR-8`, `RFR-6`; RD-12; `source-inventory.md:356-359,684`; `PARITY.md` D-19 |
| R-45 | L2 | An encoded response over 8 MiB is re-encoded as `{ok:false, error_code:"response_too_large"}` and closes if still oversize; the cap is shared with the UDS transport. | `DESIGN.md` §6.1; `RFR-8`, `RFR-1`; `source-inventory.md:359` |
| R-46 | L3 | The service holds at most the latest bounded preview frame per live recording session, in memory only, served by the `preview.get` admin op and cleared when the session ends. | `DESIGN.md` §6.5; RD-8; `RFR-8`; `source-inventory.md:490` |
| ~~R-47~~ | L3 | ~~Preview retry is a separate requirement.~~ **Retired** — merged into R-88 (retry is a state of the preview route, not a separate obligation); no id renumbered. | `mockups/src/screens/registry.ts:138-154` |

## 6. Input plane (R-50..R-59)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-50 | L2 | All input is **pid-scoped**: events are created, field-set and posted with `CGEventPostToPid`; there is no `CGEventPost`, no IOHID and no cursor warp. SkyLight's symbol bundle is runtime-loaded and degrades typed when missing; the signed-keyboard path is optional and disabled by `KIMI_CU_SIGNED_KEYBOARD=0`. | `DESIGN.md` §4.1; RD-6; `RFR-9`; `source-inventory.md:372-376` |
| R-51 | L2 | Shared input preflight collapses decode failure to `{ok:false,error:"bad args"}`, runs the AX/permission gate with a `{permission, entrypoint, retry_after}` recovery record, validates the explicit window/snapshot, and runs the pending-editor-write ladder (blocked / acknowledged / acknowledgedTransformation / acknowledgedUnverified / allow) plus the `isReplay` predicate before every editor write. | `DESIGN.md` §6.3, §7.1; `RFR-9`; `source-inventory.md:383-385,422-426` |
| R-52 | L2 | `click` validates `channel` against `auto`, `skylight` or `public` before input; auto routing is public release → menu command → cached AX press → anchor → burst → delivery; explicit channel skips those stages; the effect is verified and an unconfirmed delivery is `unverifiable`, never automatically repeated. | `RFR-9`; `source-inventory.md:205,391` |
| R-53 | L2 | `type_text` pre-reads value/selection/role, writes, verifies raw → normalised → placeholder-stripped, performs one AX redelivery plus a 1.2 s re-read for renderer/non-`AXTextArea` targets, and never clears the field or raises the app on failure. | `RFR-9`; `source-inventory.md:206,392` |
| R-54 | L2 | `press_key` tokenises on Unicode whitespace, routes single vs batch by token count, spells space as `space`, presses menu-command shortcuts as menu items, and uses verified Select All for `ctrl+a` on a focused text target; background delivery is the default and `activate:true` is a raise fallback. | `RFR-9`; `source-inventory.md:208,393` |
| R-55 | L2 | `scroll` treats a visible fraction below 0.002 as occluded, parks by focusing/resolving the target, sleeps 0.8 s, scrolls, releases the focus lease and unparks even on error; the pinned worker errors are returned verbatim. | `RFR-9`; `source-inventory.md:209,394` |
| R-56 | L2 | `set_value` keeps the native-sheet fast path, re-dispatches CEF roles `{AXTextArea, AXTextField}` as `type_text`, uses staged Electron replacement, and polls readback up to 2.0 s at 0.1 s with the exact mismatch text on failure. | `RFR-9`; `source-inventory.md:210,395` |
| R-57 | L2 | `select_text` lets `text` win over range, requires both `start` and `length` for range, and returns `{ok:true}` only; `perform_secondary_action` matches raw → display name → canonical raw, enforces the native-sheet guard and same-window ownership for context menus, and verifies the menu for up to ~400 ms before returning `unverifiable`. | `RFR-9`; `source-inventory.md:211-212,396-397` |
| R-58 | L2 | `paste` lowercases and allow-lists `text`, `md` or `html`, resolves the window by explicit → keyboard → list/preferred → pid, requires live text focus owned by the target window, and prepares the renderer only when an `AXWebArea` ancestor exists within depth 64. | `RFR-9`; `source-inventory.md:207,398` |
| R-59 | L2 | `drag` enforces the title-bar gate (inside the window, `dy ≤ min(height, 56.0)`, corner and 29 interactive-role rejections), writes `AXPosition`, requires ≥2.0 pt movement on both axes, and falls back to synthetic delivery reporting `background_targeted`; `drag_paths` runs full preflight, 2.0 s anchor freshness, a cursor guard on by default, 0.1 s re-sampling, and does not roll back a mid-batch abort. | `RFR-9`; `source-inventory.md:213-214,399-400` |

## 7. Recording (R-60..R-69)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-60 | L1 | Recording is opt-in and visible: the **service** requires an explicit `consent:true` assertion on the admin `recording.start`, refuses tool-tier peers, holds one live session, keeps a visible HUD for the whole session, and always offers Stop and Discard (with destructive confirmation). | `DESIGN.md` §6.4; RD-8; `RFR-10`; `source-inventory.md:578,711` |
| R-61 | L2 | Capture sources are the global event tap, the AX observer, the window watcher with debounce, the tree differ (full first, diff after), the bounded selection reader and the target resolver; the browser capture source is **excluded** with the browser bridge. | `RFR-10`; `source-inventory.md:529-537` |
| R-62 | L2 | Per-session normalisation suppresses repeated keys, duplicate clicks/inputs, ineffective clicks, duplicate navigation and selection re-emissions, and coalesces printable runs into text input; every window/radius/cap is fixture-gated, never guessed. | `RFR-10`; `source-inventory.md:547-549` |
| R-63 | L2 | The canonical `RecordedEvent` has the recovered 25-field shape; the persisted row is one JSON object per line with `schemaVersion: 2`, a string `timestamp`, and nested mouse/keyboard/selection/diagnostic records; projection is lossless except restored optionality. | `RFR-10`; `source-inventory.md:545,551` |
| R-64 | L2 | `RecordFilter` carries excluded applications, excluded and blocked URL domains, `excludePrivateBrowsing` and the recorder pid; disposition order is own pid → excluded app → excluded URL domain → blocked URL domain → missing app → private browsing off → non-external-browser → private-window marker → default; private browsing uses the available evidence — the bridge `incognito` flag where a bridge exists and lowercased title markers, which are the only source with the bridge excluded. The numeric→case mapping is fixture-gated (B-8). | `RFR-10`; `source-inventory.md:559-564`; `PARITY.md` B-8 |
| R-65 | L2 | URL and text redaction runs on the write path; secure-input events carry the flag **and** have payload text redacted; the flag/structure remain, and the handling is fixture-gated by B-8 rather than invented. | `DESIGN.md` §6.5; RD-8; `RFR-10`; `source-inventory.md:565-566`; `PARITY.md` B-8 |
| R-66 | L2 | Storage is `~/Library/Application Support/AntonCU/recordings/<session>/` with `events.jsonl`, `session.json` and `actions.jsonl` plus a session lock; JSONL appends return a byte offset and support truncate/replace/zero; mismatched-session events are dropped. | `DESIGN.md` §6.5; RD-8, RD-11; `RFR-10`; `source-inventory.md:581-583` |
| R-67 | L2 | A single-session lock refuses a second start; Stop finalises `session.json`; Discard removes the directory; startup marks an interrupted session interrupted rather than complete; shutdown finalises a live session as interrupted. | `ARCHITECTURE.md` §5.4; `RFR-10`; `source-inventory.md:575-576` |
| R-68 | L2 | A 1800 s default limit on the monotonic clock finalises the session with an end reason and tells the user; the value is a setting, not a hard-coded constant. | `DESIGN.md` Q9; RD-8; `RFR-10`; `source-inventory.md:577,708` |
| R-69 | L2 | `recording_task_id` (UUID) binds a connection and its calls to a recording task; scoped receipts attribute agent actions, and the action journal `actions.jsonl` records every tool call's phase and outcome with bounded caps. | `RFR-10`; `source-inventory.md:579-583` |

## 8. Permissions and onboarding (R-70..R-79)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-70 | L1 | Accessibility and Screen Recording are probed **without prompting**; the app guides but never bypasses TCC; Input Monitoring is advisory unless a feature explicitly needs it. | `ARCHITECTURE.md` §7.5; `RFR-11`; `source-inventory.md:462-467` |
| R-71 | L2 | The permission waiter polls every 0.5 s for up to 240 s, fires each completion exactly once, and at timeout returns the **current values**, not an error. | `RFR-11`; `source-inventory.md:464-466` |
| R-72 | L2 | The onboarding card docks beside System Settings, offers the drag-the-app hint, advances through "I've turned it on" → "Finish & apply", warns that Screen Recording may need a relaunch, and returns to the route that raised it. | `DESIGN.md` Q7; `RFR-11`; `source-inventory.md:486` |
| R-73 | L2 | Desktop access is a persisted toggle: off refuses new desktop-driving requests with `desktop_access_denied` and lets an in-progress operation finish; the write is serialised under an exclusive lock, and `desktop-access.json` uses a versioned envelope per RD-14 (target divergence). | `ARCHITECTURE.md` §7.5; RD-4A, RD-14; `RFR-11`; `source-inventory.md:473-475` |
| R-74 | L3 | Agent detection lists detected/none with per-agent rows and a copyable MCP stdio block; the per-agent connect switch is copy-only and never silently edits third-party configuration; the Dashboard `Use Safari MCP` toggle is the only writer (Q12, amended by RD-15). | `DESIGN.md` Q12; RD-15; `RFR-11`, `RFR-13`; `source-inventory.md:488` |
| R-75 | L1 | TCC grants bind to code identity: a differently signed Anton-cu must re-prompt, must not inherit grants from the original or another signature, and must not assume a grant is present. | `ARCHITECTURE.md` §8.2; `RFR-12` (`up09`); `source-inventory.md:467` |
| ~~R-76~~ | L2 | ~~Permission polling emits a user notification.~~ **Retired** — merged into R-71 (the waiter's completion contract is the observable); no id renumbered. | `source-inventory.md:464-466` |

## 9. UI routes (R-80..R-89)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-80 | L2 | The app is one `LSUIElement` accessory with **no Dock icon** and one menu-bar status item; a click toggles the panel and there is no dropdown menu. | `ARCHITECTURE.md` §4.3; RD-3; `RFR-11`; `source-inventory.md:440,494-497` |
| R-81 | L2 | Exactly nine panel routes exist with the frozen slugs, titles, state machines and test ids: `01-panel-dashboard`, `02-computer-apps`, `03-permissions-onboarding`, `04-browser-bridge`, `05-agent-connections`, `06-recording-hud`, `07-operation-preview`, `08-settings-updates`, `09-security-local-only`. | `ARCHITECTURE.md` §4.3; `RFR-11`; `source-inventory.md:482-497` |
| R-82 | L2 | The panel owns a route stack with Back, a remembered back destination and per-route heights; a permission guide returns to the route that raised it; HUD and preview are floating surfaces outside the route stack. | `DESIGN.md` Q7; `RFR-11`; `source-inventory.md:496-497` |
| R-83 | L2 | Dashboard shows the Computer apps and Browser bridge rows, three detected agents, the permissions-required row, and version/update state, with the frozen test ids. | `RFR-11`; `source-inventory.md:484` |
| R-84 | L2 | Computer apps shows the desktop-access toggle, Accessibility / Screen Recording / Input Monitoring rows, and the capability list, with the frozen test ids. | `RFR-11`; `source-inventory.md:485` |
| R-85 | L2 | The Browser bridge route is **presentation only**: four states (`not-installed`, `verifying`, `connected`, `failed`), the browser picker, the loopback/authenticated security line and frozen test ids; no bridge daemon, extension, install, status poll, WebSocket or network call. | `ARCHITECTURE.md` §4.3; RD-10; `RFR-11`; `source-inventory.md:629-638` |
| R-86 | L2 | Agent connections shows detected/none, per-agent switches, the restart hint and a copyable MCP stdio block whose text matches the shipped front-end invocation. | `RFR-11`; `source-inventory.md:488` |
| R-87 | L2 | The recording HUD is a floating, draggable, non-activating pill with an elapsed timer, Stop and Discard plus confirmation; it is not a route entry and never steals focus. | `DESIGN.md` §6.5; RD-8; `RFR-10`, `RFR-11`; `source-inventory.md:489` |
| R-88 | L2 | Operation preview shows waiting / live / unavailable, a paused secondary preview, retry and a local-only caption; the preview frame is memory-only from the service. | `RFR-11`; `source-inventory.md:490` |
| R-89 | L3 | Settings & updates and Security & privacy are Anton-cu proposals: settings exposes launch-at-login, menu-bar icon, user-initiated update states and About; security is read-only local-only posture (no telemetry, no cloud, loopback-only, permission state, bridge auth). | `RFR-11`; `source-inventory.md:491-492,706` |

## 10. Presentation-shell contract (R-90..R-99)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-90 | L1 | The Swift shell is a **UDS client only**: it draws, lays out and holds view state; it contains no tool logic, no observation parsing, no direct service-state writes and no second protocol; every state change is a service settings op per RD-4A. | `ARCHITECTURE.md` §4.3; RD-3, RD-4A; `DESIGN.md` §4.2 rule 4; `RFR-11` |
| R-91 | L2 | The Swift shell stays within the frozen 3,000-line ceiling enforced by the CI line-count gate (O-10; `CI-AND-RELEASE.md` §4.1 step 9; `PROJECTPLAN.md` §5.6). | RD-3; `CI-AND-RELEASE.md` §4.1 step 9; `PROJECTPLAN.md` §5.6; `RFR-11` |
| R-92 | L2 | Every route has an accessibility-identifier snapshot test using the frozen test ids, and `docs/ui-control-registry.json` is generated and drift-gated with a non-empty input assert. | `DESIGN.md` §8.1-§8.2; `CI-AND-RELEASE.md` §4.1 steps 9, 11; `RFR-11` |
| R-93 | L2 | The shell's UDS client connects lazily on panel open, HUD action or preview, correlates requests, reconnects with bounded backoff, and does not poll while the panel is hidden. | `ARCHITECTURE.md` §3 container lifecycle; `RFR-11` |
| R-94 | L2 | The shell never decides a permission, interprets a snapshot or writes the state directory; those remain service truths; writes go through the service settings ops (RD-4A), and a denied action is rendered from the service's typed error. | `DESIGN.md` §4.2 rule 4; RD-3, RD-4A; `RFR-11` |

## 11. Update, distribution and install (R-100..R-109)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-100 | L1 | Identifiers are frozen: bundle `io.github.mbuckaway.anton-cu`, launch label `io.github.mbuckaway.anton-cu.service`, protocol `ANTON-CU-UDS-1`, env prefix `ANTON_CU_`; the port shares no bundle, label, socket, token, state directory or recordings root with the original. | `ARCHITECTURE.md` §1.1; RD-11; `RFR-12` (`D-06`, `D-11`); `source-inventory.md:452-456` |
| R-101 | L1 | The app registers a per-user launch agent with `RunAtLoad`, `ProgramArguments [anton-cu, service]` and **no** `MachServices`; the agent restarts the service after an abnormal exit, and the service (not launchd) binds, chmods and watches the socket. | `ARCHITECTURE.md` §3; RD-2A; `RFR-12` (`up08`); `source-inventory.md:441-442` |
| R-102 | L1 | Releases are arm64, Developer ID Application signed with hardened runtime, notarized and stapled; assets are a `.dmg` and `.zip` plus `SHA256SUMS` and `SHA256SUMS.minisig`; there is no `.pkg`, privileged helper, system extension or kernel extension. | `ARCHITECTURE.md` §8.1; RD-9; `RFR-12`; `CI-AND-RELEASE.md` §5.6, §5.9 |
| R-103 | L1 | A release is tag-driven from `main` only: the tag equals the workspace version, the commit is an ancestor of `origin/main`, the full `Gate success` check is green on that commit, and CI is the routine publish path; a documented outage fallback is allowed. | `CI-AND-RELEASE.md` §1, §5.1; `RFR-12` |
| R-104 | L1 | A release is green only after a fresh-host round-trip: download only published assets, verify minisign **before** digests, install both `.dmg` and `.zip` legs, assert version/signature/Gatekeeper, and pass both negative tests (tampered artifact, modified checksum file). | `CI-AND-RELEASE.md` §5.8; `RFR-12` |
| R-105 | L1 | Updates are user-initiated only: check GitHub Releases, download, verify checksum and signature, stage, write a recovery journal, apply via the short-lived `update` helper with backup, restart the agent and roll back on any failure; there is no background poll or unattended retry. | `ARCHITECTURE.md` §8.3; RD-7, RD-9; `RFR-12`; `source-inventory.md:513-515` |
| R-106 | L2 | The update UI has six frozen states (checking, available, verifying, applying, failed, up to date) and says when a live recording or in-flight operation blocks apply. | `UI-CONTRACT.md` §4.8, §5.5; `RFR-12`; `source-inventory.md:491` |
| R-107 | L1 | Rollback keeps the previous bundle and the recovery journal until the new version has served one successful session; a downgrade that cannot read the stored schema refuses rather than guessing or discarding data. | `ARCHITECTURE.md` §8.5; `DESIGN.md` §9.3; `RFR-12` |
| R-108 | L2 | Install is drag-to-`/Applications` with first-launch bootstrap; uninstall removes the launch agent; there is **no state migration** from the original application and no original recording is imported. | `ARCHITECTURE.md` §8.2, §8.4; `DESIGN.md` §9.1; `RFR-12`; `source-inventory.md:432-438` |

## 12. Platform seam, portability, agent MCP configuration and Safari automation (R-110..R-120)

| R-id | Level | Requirement | Trace |
|---|---|---|---|
| R-110 | L1 | `cu-macos` implements six core traits — observation, capture, input, permissions, process/windows, security/installation — plus tiny clock and path traits for injection; no platform type appears in `cu-core`. | `ARCHITECTURE.md` §4.4; RD-1; `RFR-7`, `RFR-8`, `RFR-9` |
| R-111 | L1 | The crate graph is one-way: `apps/AntonCU → cu-service → {cu-core, cu-macos → cu-core}`; `cu-core` has no macOS and no network dependency. | `DESIGN.md` §3.1; RD-1; `RFR-1` |
| R-112 | L2 | `cu-macos` never exposes a macOS type across its public API except through core traits and opaque handles; platform errors are mapped into the core error taxonomy. | `DESIGN.md` §4.2 rule 1; RD-1; `RFR-7` |
| R-113 | L2 | Windows and Linux can implement the same six traits in their own crates without changing a core API; the seam is present in this phase even though those crates are owned elsewhere. | `ARCHITECTURE.md` §9.5; RD-1; `RFR-5` |
| R-114 | L1 | Feature posture is explicit: `dev-allow-unsigned` is compiled out of release; `debug-tap` is off by default and release-gated; `test-platform` exists only in test builds. | `DESIGN.md` §3.5; `RFR-3`, `RFR-9` |
| R-115 | L1 | Static containment gates fail the build on `TcpListener`, `TcpStream`, `UdpSocket`, `NWListener` or an HTTP-server dependency in `cu-core`, `cu-service` or `cu-macos`; `cargo deny` rejects network-server crates and telemetry dependencies. | `ARCHITECTURE.md` §7.2; RD-7; `RFR-1` |
| R-116 | L2 | The Dashboard has a `Use Safari MCP` toggle, **off by default**; when on it configures a `safari-mcp` stdio entry (`command = /usr/bin/safaridriver`, `args = ["--mcp"]`) only for detected agents, and when off it removes only entries Anton-CU wrote. | `ARCHITECTURE.md` §6 Flow 6; `DESIGN.md` §6.4A; RD-15; `RFR-13` |
| R-117 | L2 | Per-agent adapters write at **user scope**: Claude Code through its CLI (`claude mcp add --scope user safari-mcp -- /usr/bin/safaridriver --mcp`), Codex through `~/.codex/config.toml` (`toml_edit`, `[mcp_servers.safari-mcp]`), and Gemini through `~/.gemini/settings.json` (comment-preserving JSONC, no `type` field); every other agent stays copy-only. | `DESIGN.md` §6.4A; RD-15; `RFR-13` |
| R-118 | L1 | Ownership is classified `absent` / `equivalent` / `conflict`; Anton-CU **never overwrites** a user's `safari-mcp` entry and refuses a conflict with a diff; each write is journalled at `~/Library/Application Support/AntonCU/agent-setup.json` with backup, atomic write, read-back verification and rollback; removal touches only an entry that still matches what Anton-CU wrote. | `DESIGN.md` §6.4A; RD-15; `RFR-13` |
| R-119 | L1 | The user still enables Safari (Settings ▸ Advanced ▸ Show features for web developers; Settings ▸ Developer ▸ Allow remote automation); the UI names the pane and both label variants. Anton-CU never runs `safaridriver --enable` and never wraps, proxies, bundles or spawns Apple's Safari MCP server. | `ARCHITECTURE.md` §1.1 RD-15; `DESIGN.md` §6.4A; `RFR-13` |
| R-120 | L2 | The Dashboard reports `Safari automation: Not verified / Checking… / Disabled / Enabled / Unknown`, defaulting to `Not verified` and kept separate from the `Use Safari MCP` toggle. The hint is the boolean `AllowRemoteAutomation` in `~/Library/WebDriver/com.apple.Safari.plist`; the authoritative state comes only from a **user-initiated** WebDriver probe (`/usr/bin/safaridriver -p 0`, `GET /status`, `POST /session` with `browserName: safari`), which never runs `safaridriver --enable`. The verified enable path (2026-12-12, Safari 27.2.1 / macOS 27.2.1) is to write that key, then **quit Safari fully (Cmd+Q) and reopen it** before probing; `safaridriver --enable` is not required. A missing plist, a `false` hint, a timeout (a running Safari can accept the request and then time out after ~30 s) or a failed handshake is **never** rendered as "off" — a timeout is `Unknown`, never `Disabled`. | `ARCHITECTURE.md` §1.1 RD-15, §6 Flow 6; `DESIGN.md` §6.4A; `RFR-13`; `runbooks/safari-automation.md` |

---

## Register integrity

| Check | Result |
|---|---|
| Ids defined | 107 active (`R-01`..`R-120`, gaps at the retired rows and unused band slots) plus 2 retired rows |
| Bands | 12, monotonic, each row in ascending order |
| Retired | `R-47` → R-88; `R-76` → R-71; both struck through, no renumbering |
| Trace coverage | Every active row cites at least one of `RFR-n`, an `ARCHITECTURE.md`/`DESIGN.md` section, or a `source-inventory.md` fact |
| Orphan check | No active row lacks a `RFR`/design/inventory trace; `RFR-1`..`RFR-13` are defined only in `PARITY.md`; `RD-1`..`RD-15` only in `ARCHITECTURE.md` §1.1 |
| Task coverage | Every active row maps to at least one `RTnn` in `PROJECTPLAN.md` §5.7; the two retired rows are excluded by design |
