# Anton-CU — measured UI geometry

This is the frozen size contract for the SwiftUI shell in `apps/AntonCU`. It records what the nine
mockups render, what the shell must build from it, and which numbers are design choices rather than
measurements.

Authority follows [`README.md`](README.md#authority-order). `DESIGN.md` Q7 freezes the nine route ids
and asks for fixed heights in SwiftUI plus one snapshot golden per route (`../DESIGN.md` §11 Q7);
[`../UI-CONTRACT.md`](../UI-CONTRACT.md) §3 is the nine-screen inventory, and §1 gives the shell the
layout, heights and the route enum. The numbers are re-derived from the mockups, not from the
original binary: route heights and case names were not recovered (`U-46`, `../PARITY.md` §Unverified register).

Evidence and document are separate on purpose. [`ui-measurements.json`](ui-measurements.json) is the
machine-checked record (`node scripts/measure-mockups.mjs --check` fails on drift); this file is the
human table over it. Every number below is copied from that JSON unless marked **(derived)** — exact
arithmetic on measured values — or **(design)**.

## 1. Measurement method

| Item | Value |
|---|---|
| Canvas | 1280 × 800 fixed, `.desktop { width: 1280px; height: 800px; overflow: hidden }` (`mockups/src/styles.css:37-46`) |
| Viewport at capture | 1280 × 800 (`playwright-cli resize`, `scripts/measure-mockups.mjs:141`) |
| Themes | Every route measured twice, `?theme=light` and `?theme=dark`; all 22 records are byte-identical between themes |
| Records | 22 = 6 panel routes × 2 + (2 onboarding cards + 1 HUD + 2 previews) × 2 |
| Selector | The outermost surface per route: `.panel` (01, 02, 04, 05, 08, 09), `.onboarding-card` (03, two matches), `.hud` (06), `.preview` (07, two matches) |
| Text settled | `await document.fonts.ready` then two `requestAnimationFrame` ticks before reading boxes (`measure-mockups.mjs:106-123`) |
| Metric read | `getBoundingClientRect()` rounded to integers; `scrollHeight`/`clientHeight` of `.panel__body` when the surface has one, else of the surface node itself |
| Fit rule | `fits = scrollHeight ≤ clientHeight + 1 && scrollWidth ≤ clientWidth + 1` — one pixel for sub-pixel layout |
| Host | macOS 27.2.1, build 26B131, arm64; Xcode 27.2 (27B52); Swift 6.4.2; `playwright-cli` 0.1.13 (Chromium); built mockups served by `vite preview` 7.3.8 on `127.0.0.1:8767` |
| Deployment floor | macOS 14.0, arm64 (`../DESIGN.md:7`). The host above is the macOS 27.2.1 (26B131) measurement host, not the RD-20 macOS 27.3 (26C60) golden host and not the macOS 14 deployment floor |

Two things to know before reading the tables. **For a panel route `clientHeight` is the body, not the
panel**, so `panel − body` is the fixed chrome (header, optional back row, footer, borders) — that is
where §2 comes from. And **widths are border-box**: `.panel` declares 420 with a 1 px border, so the
inner width is 418; every panel route reports `scrollWidth = clientWidth` (418 or 558), i.e. no route
overflows horizontally in either theme. All overflow here is vertical.

```sh
cd mockups && npm run build
node scripts/measure-mockups.mjs          # rewrites docs/ui/ui-measurements.json
node scripts/measure-mockups.mjs --check  # exits 1 on drift
```

## 2. Height model (derived)

Arithmetic over the measured pairs, exact to the pixel for all six panel routes. Use it to compute a
new route's height instead of guessing.

| Component | Height | Where it comes from |
|---|---|---|
| Panel border | 2 × 1 px | `.panel { border: 1px }` (`styles.css:140`) |
| Header, no back row | 62 px | 736 − 2 − 628 − 44 (route 01) |
| Back row | 16 px | (736 − 2 − 612 − 44) − 62 (04/05 vs 01) |
| Header with back row | 78 px | 676 − 2 − 596 (09); 639 − 2 − 559 (08) |
| Footer | 44 px | 736 − 2 − 628 − 62 (01) |
| Header only, no footer | 78 px | 676 − 2 − 596 (09); 639 − 2 − 559 (08) |

So `panel height = 2 + header (62|78) + body + footer (44|0)`. Reversed, it gives each route's
natural, unclamped height (02's measured rect rounds to 683 for a 560 px body — the same 78 px
header and 44 px footer with 1 px sub-pixel rounding):

| Route | Natural height | Frozen height | Hidden |
|---|---|---|---|
| 01 | 2 + 62 + 712 + 44 = 820 | 736 (clamp) | 84 px |
| 02 | 2 + 78 + 560 + 44 = 684 (measured 683) | 683 (auto) | 0 |
| 04 | 2 + 78 + 701 + 44 = 825 | 736 (clamp) | 25 px (frozen policy; mockup 701/612 = 89 px) |
| 05 | 2 + 78 + 855 + 44 = 979 | 736 (clamp) | 243 px |
| 08 | 2 + 78 + 559 = 639 | 639 (auto) | 0 |
| 09 | 2 + 78 + 596 = 676 | 676 (auto) | 0 |

`max-height: 736px` (`styles.css:135`) is what turns 820/825/979 into 736. The panel is a flex
column with `overflow: hidden` and a `flex: 1; min-height: 0` body, so the clamp lands entirely on the
body (`styles.css:130-148`, `203-208`). Route 04's mockup scroll pair is 701/612 (89 px), but the
frozen hidden-px policy value in `Route.swift` and the `ui/panel-navigation.json` fixture is **25 px**;
that frozen policy value is authoritative for the shell.

## 3. Per-route geometry

### 3.1 Panel routes

`fit`/`clamp` is the measured verdict; "frozen shell height" is the height the Swift panel opens at.

| # | Route | Surface | Selector | Width × height | Body scroll / client | Fit or clamp | Frozen shell height |
|---|---|---|---|---|---|---|---|
| 01 | `01-panel-dashboard` | panel | `.panel` | 420 × 736 | 712 / 628 | clamp — 84 px hidden | 736 |
| 02 | `02-computer-apps` | panel | `.panel` | 560 × 683 | 560 / 560 | fit | 683 |
| 04 | `04-browser-bridge` | panel | `.panel` | 560 × 736 | 701 / 612 | clamp — 25 px hidden (frozen policy; mockup scroll 89 px) | 736 |
| 05 | `05-agent-connections` | panel | `.panel` | 560 × 736 | 855 / 612 | clamp — 243 px hidden | 736 |
| 08 | `08-settings-updates` | panel | `.panel` | 560 × 639 | 559 / 559 | fit | 639 |
| 09 | `09-security-local-only` | panel | `.panel` | 560 × 676 | 596 / 596 | fit | 676 |

Route 01's surface is `panel` in this document; it is the only dashboard-width route at 420, while
02, 04, 05, 08 and 09 are `.panel--wide` at 560 (`styles.css:146-148`). Routes 03, 06 and 07 have no
panel height: their surfaces are floating and, per
[`../UI-CONTRACT.md`](../UI-CONTRACT.md) §3, not entries in the panel's route stack.

### 3.2 Floating surfaces

| # | Route | Surface | Selector (match) | Width × height | Content scroll / client | Fit or clamp | Shell size |
|---|---|---|---|---|---|---|---|
| 03 | `03-permissions-onboarding` | first-run card | `.onboarding-card` (0) | 430 × 337 | 335 / 335 | fit | content-sized |
| 03 | `03-permissions-onboarding` | guide panel | `.onboarding-card` (1) | 430 × 366 | 364 / 364 | fit | content-sized (minimum height 200) |
| 06 | `06-recording-hud` | HUD pill | `.hud` | 319 × 42 | 42 / 42 | fit | content-sized |
| 07 | `07-operation-preview` | preview | `.preview` (0) | 320 × 278 | 276 / 276 | fit | content-sized |
| 07 | `07-operation-preview` | paused preview | `.preview` (1) | 280 × 210 | 208 / 208 | fit | content-sized |

Both 03 cards are 430 wide by declaration (`styles.css:953`) with content heights. The preview
declares no height: `aspect-ratio: 16 / 10` on `.preview__canvas` (`styles.css:932-935`) sets the
canvas to `inner width × 0.625` (199 at 320, 174 at 280), and the rest is chrome. **(derived)**
toolbar ≈ 34 px, state row ≈ 43 px: the 68 px difference between the two previews is 42 px of width
(≈ 25 px of canvas) plus the 43 px segmented row the paused preview does not render.

## 4. Per-route scroll policy

The panel has exactly one scroll container: `.panel__body`. Header and footer never move, and no route
scrolls the whole window.

| # | Frozen height | Policy | Decision recorded |
|---|---|---|---|
| 01 | 736 | Scroll inside the body | The 84 px overflow is the Safari-MCP helper block under the `Use Safari MCP` row (status line, automation line with Check status and Set up, and note; `01-panel-dashboard.tsx`). Scroll accepted; a copy-fit remediation is proposed below, not applied. |
| 02 | 683 | Fixed content — no scrollbar | 560 / 560, exact fit. No indicator, not even transiently. |
| 04 | 736 | Scroll inside the body | **25 px hidden** (the frozen hidden-px policy value in `Route.swift` / `ui/panel-navigation.json`; the mockup's own scroll pair is 701/612 = 89 px): the tail of the Safari setup card (five steps and the optional copy-only command) and the Advanced section. Accepted. |
| 05 | 736 | Scroll inside the body | 243 px hidden: two code blocks plus the Kimi Code section. Accepted; this is the longest route and the reason the cap is 736 rather than content height. |
| 08 | 639 | Fixed content — no scrollbar (English only) | 559 / 559, exact fit. No indicator. If an additional localization makes `choose-language` visible, the route must be re-measured and frozen then; use the standard 736 cap with body scroll until measured. |
| 09 | 676 | Fixed content — no scrollbar | 596 / 596, exact fit. No indicator. |
| 03 | — | Content-sized, never scrolls | Two cards at 337 (first-run card) and 366 (guide panel), each fitting its own content. The route-03 capture records them as separate `03-card-<theme>.png` and `03-guide-<theme>.png` files; the mockup places both side by side at x = 30 and x = 820 (y = 58). |
| 06 | — | Content-sized, never scrolls | 42 px pill; the consent card is a separate floating card, not part of the pill. |
| 07 | — | Content-sized, never scrolls | Fixed-ratio canvas; a long toolbar string ellipsises instead of growing the window (`07-operation-preview.tsx:99-108`). |

One `ScrollView` in the body covers both policies: `.scrollBounceBehavior(.basedOnSize)` plus
`.scrollIndicators(overflows ? .automatic : .hidden)`, where `overflows` is a static per-route constant
from the table. Deriving it at runtime from `GeometryReader` is unnecessary — the heights are frozen —
and would let an unbounded string silently change the layout.

**Route 08 with an additional localization (not applied).** The frozen 08 numbers — 560 × 639,
559 / 559, no scrollbar — are the English-only baseline, where `choose-language` is hidden. When an
additional localization makes `choose-language` visible, route 08 gains a row and must be re-measured
and frozen before it ships, using the standard 736 cap with body scroll until measured. The frozen
baseline numbers and `ui-measurements.json` do not change.

**Proposed copy-fit for 01 (not applied).** Dropping the trailing helper blocks under the toggle
returns roughly 84 px and makes 01 fixed-content like 02, 08 and 09. It
changes frozen copy, so it is a contract change under `../UI-CONTRACT.md` §7, not a layout tweak; until
it lands, 01 scrolls. Nothing else here changes a screen: the measured control set, order and copy
stand.

## 5. Shell window geometry

| Property | Value | Source |
|---|---|---|
| Panel width, dashboard | 420 (inner 418) | `.panel { width: 420px }` (`styles.css:134`) |
| Panel width, wide routes | 560 (inner 558) | `.panel--wide { width: 560px }` (`styles.css:146-148`) |
| Max height | 736 | `.panel { max-height: 736px }` (`styles.css:135`) |
| Frozen heights | 736 for 01/04/05; 683 for 02; 639 for 08; 676 for 09 | measured; `min(736, natural)` |
| Top offset, mockup canvas | 42 | `.panel { top: 42px }` (`styles.css:132`) = 28 px menubar + 14 px screenshot gap **(derived)**. Canvas only: the app gap is 0 (§8) |
| Right inset, mockup canvas | 24 | `.panel { right: 24px }` (`styles.css:133`); 1280 − 24 − width = x 836 / 696 (measured). Canvas only: the app anchors on the status item (§8) |
| Corner radius | `--radius-lg` | `.panel { border-radius: var(--radius-lg) }` |
| Material | translucent, blurred | `--glass`, `--glass-border`, `backdrop-filter: blur(30px) saturate(1.3)`; the SwiftUI equivalent is `.background(.regularMaterial)` clipped to the radius |
| Anchor | `x = min(statusItemTrailingEdge − width, visibleFrame.maxX − 8)`, floored at `visibleFrame.minX + 8`; `top = visibleFrame.maxY` | §8; `UI-BEHAVIOUR.md` §8 (`:562`); `../ANTON-CU-DESIGN-AND-FLOW.md:290` |

**Panel sizing in AppKit.** `NSPanel`, `styleMask = [.borderless, .nonactivatingPanel]`,
`isFloatingPanel = true`, `level = .statusBar`, `collectionBehavior = [.moveToActiveSpace,
.fullScreenAuxiliary]`, `hidesOnDeactivate = false`, `isReleasedWhenClosed = false`,
`animationBehavior = .utilityWindow`, a clear window background with the material and corner radius
drawn by the hosted SwiftUI root. This is the configuration in [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md)
§2.2: `.transient` and `.canJoinAllSpaces` are deliberately absent (the panel moves to the active
space, and dismissal is the panel's own rule, not a hide-on-deactivate), and nothing releases the
window when it closes. The content size is set explicitly per route from §2/§3: self-sizing means
one implementation covers every route, not that the hosting view's intrinsic size decides — each
route's height is a frozen constant (`DESIGN.md` Q7, "fixed heights in SwiftUI"). This paragraph is
Mac-only; a future shell replaces it, not translates it
([`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md)).

**Anchor behaviour.** The top edge is the anchor (`visibleFrame.maxY`, gap 0) and the height changes
downward on a route push, so a push never drags the top away from the status item: 01 (736) → 02 (683)
→ 01 (736) grows and shrinks without a vertical jump at the top. Horizontally the trailing edge sits
on the status item's trailing edge — the panel is not centred under the item — then clamps:
`x = min(statusItemTrailingEdge − width, visibleFrame.maxX − 8)`, floored at
`visibleFrame.minX + 8` (§8).

**Non-activating.** The panel takes key without activating the app: `canBecomeKey = true`,
`canBecomeMain = false`, `becomesKeyOnlyIfNeeded = true`, process stays `LSUIElement` with no Dock icon
(`../epic-task-sheets/RE6-menu-bar-app.md:137`; `../PARITY.md:522`). Clicking outside dismisses it, and
losing key is host behaviour, not a route change ([`../UI-CONTRACT.md`](../UI-CONTRACT.md) §5.1).

**No scrollbar on 02, 08 or 09.** All three fit exactly (560 / 560, 634 / 634, 615 / 615). An
indicator on any of them is a defect.

## 6. Floating surfaces

All three are non-activating floating panels outside the route stack: no Back navigation, no resize
when the panel does. That window behaviour is Mac-only; the sizes, ratios and offsets in this section
are portable ([`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md)).

### 6.1 Recording HUD (route 06)

- **Size:** 319 × 42, content-sized, pill radius (`--radius-full`). No declared width — the pill is
  `padding: 7px 9px 7px 13px` with `gap: 12px` around a 16 px grip, 8 px dot, 13 px monospaced timer,
  11 px label and two 28 px round buttons (`styles.css:838-906`).
- **Placement, canvas:** horizontally centred, `bottom: 54px`; measured x = 481, y = 704.
- **Placement, app (design):** bottom-centre of the screen the operation runs on, 54 px above the
  visible-frame bottom, clamped fully inside the frame; centre-x from the visible frame, not the canvas.
- **Drag:** `.hud__grip` is the handle (cursor `grab`, `aria-label="Move recording controls"`); dragging
  moves the pill and never resizes it. Persisting the dragged position across launches is **(design)**;
  session-only view state satisfies RD-3 and is the safer default.
- **30-minute limit:** the timer counts up as `mm:ss` from a local start time; the service finalises at
  1800 s on the monotonic clock (`../DESIGN.md` Q9; `U-43`, `../PARITY.md:749`). The HUD never enforces the
  limit and never polls per tick; it hides at finalisation.
- **Controls:** Stop and Discard exist for the whole recording; the discard confirmation is a separate
  floating card, not part of the 319 × 42 pill (`06-recording-hud.tsx:72-105`).
- **Discard card (mockup-sourced, design choice):** width 360, horizontally centred and positioned
  above the pill at `bottom: 120` in the mockup (`06-recording-hud.tsx:72-105`); content-sized
  height. Recorded from the mockup as the design choice for the separate confirmation card.

### 6.2 Operation preview (route 07)

- **Primary:** 320 × 278 (inner 318, canvas 199 at 16:10), measured at x = 930, y = 62 —
  `top: 62px; right: 30px` (`styles.css:910-920`).
- **Secondary, paused:** 280 × 210, measured at x = 970, y = 344 — `top: 344, right: 30, width: 280`
  (`07-operation-preview.tsx:173`). **(derived)** the stack gap is 4 px: 344 − 62 − 278. Freeze 4 px;
  a 12 pt stack offset is a different layout and is not this contract.
- **Stack cap (design):** the mockup shows two; freeze a cap of three, where a fourth request replaces
  the oldest. The cap keeps a chatty agent from tiling the screen; the number is a choice. Recorded
  with the 4 px gap and the timing targets in [`../ARCHITECTURE.md`](../ARCHITECTURE.md) RD-39.
- **Default position:** top-right of the screen the operation targets, 62 px below the menu bar and
  30 px from the right edge, each preview nudged down by `height + 4`, all clamped to the visible frame.
  A preview wider than the frame is the only surface that shrinks (to 280) rather than clipping.
- **No scroll, ever:** the toolbar string ellipsises, the canvas is a fixed ratio, and the unavailable
  state replaces the canvas instead of growing it.

### 6.3 Onboarding card and guide panel (route 03)

- **Size:** 430 wide (`styles.css:953`) for both route-03 surfaces: 337 tall for the first-run card
  and 366 for the guide panel; both content-height, neither scrolls. The guide panel's Swift hosting
  view is content-sized at 430 wide with a 200 pt minimum height and radius 20
  (`PermissionGuidePanelStyle`). The route-03 capture records the two surfaces as separate files,
  `03-card-<theme>.png` (430 × 337) and `03-guide-<theme>.png` (430 × 366); the mockup places both
  side by side on its 1280 × 800 canvas (x = 30 and x = 820, y = 58), which is gallery framing, not
  an app position.
- **Guide panel docking.** The `PermissionGuidePanel` is a borderless, non-activating floating
  `NSPanel` (`styleMask = [.borderless, .nonactivatingPanel]`, `level = .modalPanel`,
  `isFloatingPanel = true`, `collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]`,
  `hidesOnDeactivate = false`, `isReleasedWhenClosed = false`, `animationBehavior = .utilityWindow`,
  clear background, `hasShadow = true`, radius 20). `SettingsWindowTracker` docks it **16 pt to the
  left or right** of the System Settings window (`SettingsWindowDock.gap = 16`, **design**), on
  whichever side has more room inside that screen's `visibleFrame` (`SettingsWindowDock.dockSide`;
  a tie chooses the right), **top-aligned with the Settings window** and clamped inside the visible
  frame — never below it. The screen is the one containing the Settings window's centre, with the
  primary screen's height as the Core Graphics flip height (so second displays and displays
  above/below the primary flip correctly). When no System Settings window is on screen, or it is off
  every screen, the panel centres in the main screen's visible frame. This replaces the earlier
  "leading or trailing side" and "centred below" choices (`R-72`, `../REQUIREMENTS.md:150`); the
  mockup's side-by-side layout is a gallery arrangement, not an app position
  (`03-permissions-onboarding.tsx`).
- **Tracker.** While the guide panel is visible, `SettingsWindowTracker` polls about 30 times per
  second (33 ms cadence, **design**) and repositions on every tick. It matches System Settings by
  window owner PID whose `NSRunningApplication.bundleIdentifier` is `com.apple.systempreferences`
  and reads only `kCGWindowBounds`; it never reads `kCGWindowName` and needs no Accessibility or
  Screen Recording grant (spike 28; the title is `nil` without Screen Recording while owner and
  bounds are always returned). Tracking stops on hide, close and Done.
- **Behaviour:** the user-facing `grant-permissions` start probes first
  (`permissions.ensure{needs_ax:false, needs_screen:false}`) and short-circuits when both required
  permissions are already granted — nothing opens (no panel, no System Settings pane). Otherwise the
  guide opens the service-returned
  pane — `accessibility` below macOS 27.3 and `system_app_protection_override` on macOS 27.3 and
  later (Q15 re-resolved in spike 28; `override_pane_verified: true`), mapped to
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
  (Screen Recording: `…PrivacySecurity.extension?Privacy_ScreenCapture`; legacy
  `com.apple.preference.security?…` only as a fallback when the modern URL fails to open, and
  `privacy_and_security_root` only as a fallback) — while its copy names Accessibility below macOS
  27.3 and System & App Protection Override on macOS 27.3 and later (the 27.4 copy names **System &
  App Protection Override** and **Screen & System Audio Recording**), alongside its variant-matched
  hint (drag-the-app below macOS 27.3; `+` → Choose App on macOS 27.3 and later). The service
  remains the probe authority; while the guide panel is visible the shell refreshes every 0.5 s with
  the immediate probe `permissions.ensure{needs_ax:false, needs_screen:false}` in
  `Permissions/PermissionGuideModel` (design choice). `Onboarding/` runs no `Timer` or sleep loop.
  A user-started, visible guide opens the next required Screen Recording pane once when Accessibility
  flips to granted. When both required permissions are granted the Done state holds for 1 s before
  the panel closes (design choice). The two-step card advances "I've turned it on" → "Finish & apply"
  ([`../UI-CONTRACT.md`](../UI-CONTRACT.md) §5.2). On completion the shell returns to the route that
  raised it (`../PARITY.md:522`).

## 7. Settings and Security

Routes 08 and 09 are ordinary panel routes at 560 wide: 08 is 639 tall (559 body, exact fit), 09 is
676 tall (596 body, exact fit). Both have a back row and no footer, hence 78 chrome rather than 122.

A real macOS Settings window conventionally uses one fixed size per pane, and `Settings` is a scene
shape the shell also compiles (`../spikes/02-ui-shell-boundary.md`). **A Settings scene with per-pane
fixed sizes is permitted, but the frozen contract is the panel**: the dashboard gear pushes route 08 at
560 × 639 in the same panel, and the security route pushes on top of it at 560 × 676. A separate
Settings window must reproduce both sizes so the snapshot goldens stay valid; a different size is a
contract change, not an implementation detail.

## 8. Multi-display and clamping

The rules in this section are Mac-only: `NSScreen`, `visibleFrame` and the AppKit notifications have
no portable equivalent. The arithmetic is portable, and a future shell implements it against its own
work-area API ([`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md)).

| Rule | Requirement |
|---|---|
| Screen of record | `statusItem.button?.window?.screen`. For a hotkey or daemon-initiated open use that same screen — never `NSEvent.mouseLocation`, which reports wherever the pointer happened to be. |
| Anchor | `top = screen.visibleFrame.maxY` on the status item's screen: `visibleFrame` already excludes the menu bar, so that is the bar's bottom edge. The app gap is **0**; the canvas's 28 + 14 is a screenshot allowance, not a value to reproduce (§5). |
| Horizontal clamp | `x = min(statusItemTrailingEdge − width, visibleFrame.maxX − 8)`, then `max(visibleFrame.minX + 8, x)`. The 8 px margin is **(design)**. |
| Vertical clamp | If `2 + chrome + body > visibleFrame.height − 16`, use `visibleFrame.height − 16` and let the body scroll; 736 is then no longer the binding constraint. |
| Recompute on | `NSApplication.didChangeScreenParametersNotification` (resolution, arrangement, Dock moved), any menu-bar visibility change, any status-item geometry change. The panel moves or hides with its screen; it is never left straddling two displays. |
| Screen disappears | Hide the panel and re-anchor on the next open. Floating surfaces clamp to whichever visible frame now contains most of them, and are otherwise moved to the main screen rather than drawn off-screen. |
| Floating surfaces, several displays | HUD and previews follow the operation's screen when the service reports one, else the status item's screen **(design)**. |
| Guide panel docking | Docked 16 pt to the left or right of the System Settings window — whichever side has more room inside that screen's `visibleFrame` — top-aligned with the window and clamped inside the visible frame (never below); the screen is the one containing the window's centre, and the primary screen drives the Core Graphics flip height so a display above or below the primary still maps correctly; centred in the main screen's visible frame when System Settings is missing or off every screen. The tracker repositions about 30 times per second while the guide panel is visible and stops on hide, close and Done. |

Clamping is a post-layout step on every show, not a one-time computation at launch: displays are added,
mirrored and rearranged while the app runs, and `visibleFrame` moves with the Dock and the menu bar.

## 9. Invariants

| Invariant | Value | Rule that produced it |
|---|---|---|
| Mockup canvas | 1280 × 800 | `.desktop { width: 1280px; height: 800px }` — `styles.css:37-46` |
| Mockup menubar | 28 | `.menubar { height: 28px }` — `styles.css:48-61` |
| Panel width, dashboard | 420 (inner 418) | `.panel { width: 420px }` — `styles.css:134` |
| Panel width, wide routes | 560 (inner 558) | `.panel--wide { width: 560px }` — `styles.css:146-148` |
| Panel top, mockup canvas | 42 (= 28 + 14) | `.panel { top: 42px }` — `styles.css:132`; canvas only, the app gap is 0 (§8) |
| Panel right inset, canvas | 24 | `.panel { right: 24px }` — `styles.css:133` |
| Panel max height | 736 | `.panel { max-height: 736px }` — `styles.css:135` |
| Panel header | 62, or 78 with a back row | derived from measured panel/body pairs (§2) |
| Panel footer | 44, or 0 | derived (§2) |
| Body scrolls | 01, 04, 05 | `scrollHeight > clientHeight` in the JSON |
| Body fixed | 02, 08, 09 | `scrollHeight = clientHeight` in the JSON |
| Preview width | 320 primary, 280 paused | `.preview { width: 320px }` — `styles.css:910-915`; inline `width: 280` — `07-operation-preview.tsx:173` |
| Preview canvas ratio | 16 : 10 | `.preview__canvas { aspect-ratio: 16 / 10 }` — `styles.css:932-935` |
| Preview stack gap | 4 | derived: 344 − 62 − 278 |
| HUD size | 319 × 42, content-sized | no width on `.hud`; padding 7/9/7/13 + `gap: 12px` — `styles.css:838-851` |
| HUD offset, canvas | centred, 54 from the bottom | `.hud { left: 50%; bottom: 54px; translate: -50% 0 }` |
| Onboarding card width | 430 (inner 428) | `.onboarding-card { width: 430px }` — `styles.css:953` |
| Onboarding card height | 337 | measured `.onboarding-card` (0); 335 / 335 |
| Onboarding guide height | 366 | measured `.onboarding-card` (1); 364 / 364 |
| Route 03 capture | separate files | `03-card-<theme>.png` (430 × 337) and `03-guide-<theme>.png` (430 × 366); the mockup places both side by side at x = 30 and x = 820 (y = 58) as gallery framing |
| Onboarding card radius | `--radius-xl` | `.onboarding-card { border-radius: var(--radius-xl) }` |
| Guide panel minimum height | 200 | `PermissionGuidePanelStyle.minimumHeight` (Swift, design) |
| Horizontal overflow | none, every route, both themes | `scrollWidth = clientWidth` in all 22 records |

## 10. Design choices, not measurements

| Choice | Value here | Note |
|---|---|---|
| Gap under the menu bar | 0 px in the app | The canvas is 28 + 14; the app anchors at `visibleFrame.maxY` with no gap. |
| Visible-frame margin | 8 px | Horizontal and vertical clamp inset. |
| Panel attachment | Right edge on the status item's trailing edge | Not centred under the item. |
| Preview stack cap | 3 | The mockup shows two; the 4 px inter-preview gap is derived, the cap is not. Recorded in [`../ARCHITECTURE.md`](../ARCHITECTURE.md) RD-39. |
| HUD default position | Bottom-centre, 54 px above the visible-frame bottom | Screen choice and drag persistence are also design. |
| Guide panel docking | 16 pt to the left or right of the System Settings window (whichever side has more room inside the visible frame, a tie choosing the right), top-aligned with the window, clamped inside the visible frame and never below; centred in the main screen's visible frame when Settings is missing | Gap 16 pt (`SettingsWindowDock.gap`), side/top-alignment and fallback are design choices (`SettingsWindowDock.dockSide` / `computeDock`); replaced the earlier leading/trailing-side and centred-below choices. |
| Guide panel tracker cadence | 33 ms (~30 Hz) while visible | `SettingsWindowTracker` interval; design choice (plan adopts the oracle cadence). |
| Guide panel live refresh | 0.5 s while visible | `PermissionGuideModel.refreshInterval`; immediate `permissions.ensure{needs_ax:false, needs_screen:false}`; design choice. |
| Done hold | 1 s | `PermissionGuideModel.doneHold`; the panel shows Done for 1 s before closing; design choice. |
| Drag icon | 48 × 48 | `AppDragSourceView.iconSize`; design choice. |
| Guided panel chrome | Radius 20, minimum height 200, `.modalPanel` level | `PermissionGuidePanelStyle`; design choices. |
| Shrink budget on a short display | 16 px | Applied before the body scrolls. |
| Settings scene | Per-pane fixed sizes allowed | Permitted, outside the frozen contract (§7). |
| Route 01 copy-fit | Proposed, not applied | Recorded in §4. |

Measured, for contrast: every size in §3, the three clamped routes and their hidden pixel counts, the
exact-fit routes 02, 08 and 09, all floating-surface sizes and canvas positions, and the 62 / 78 / 44
chrome values derived from them.

## 11. Provenance

- Measurements: [`ui-measurements.json`](ui-measurements.json) via
  [`../../scripts/measure-mockups.mjs`](../../scripts/measure-mockups.mjs); visual source
  [`../../mockups/src/styles.css`](../../mockups/src/styles.css) and `../../mockups/src/screens/0*.tsx`.
- Decisions: `../DESIGN.md` §11 Q7 (`:779`), `../REQUIREMENTS.md` R-72/R-82, `../UI-CONTRACT.md` §3/§5.1,
  `../PARITY.md` §Unverified register `U-46` (`:752`), and for the guide panel / deep links / tracker
  [`../spikes/28-settings-deep-links-macos-27-4.md`](../spikes/28-settings-deep-links-macos-27-4.md).
- Platform seam: [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md) separates the portable sizes and rules
  from the Mac-only window, display and permission behaviour marked in §5, §6 and §8.
- Gate: `node scripts/measure-mockups.mjs --check` must pass before any geometry edit lands.
