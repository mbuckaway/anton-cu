# Anton-CU UI design system

**Status:** frozen for the SwiftUI shell. This document is the implementation contract for colour,
typography, spacing, radii, materials, icons and motion. Its source values are
[`tokens.css`](../../mockups/src/tokens.css), [`styles.css`](../../mockups/src/styles.css),
[`icons.tsx`](../../mockups/src/components/icons.tsx) and [`ui.tsx`](../../mockups/src/components/ui.tsx).
The visual source is the mockup set; the binding control list is
[`UI-CONTRACT.md`](../UI-CONTRACT.md) and [`UI-INVENTORY.md`](UI-INVENTORY.md).

**Authority.** [`ARCHITECTURE.md`](../ARCHITECTURE.md), [`DESIGN.md`](../DESIGN.md),
[`REQUIREMENTS.md`](../REQUIREMENTS.md) and [`UI-CONTRACT.md`](../UI-CONTRACT.md) win over this
document, which wins over the mockups; where a mockup value cannot meet the accessibility rules
below, the rule wins and the deviation is recorded here.

**Platform.** macOS 14+ arm64, `LSUIElement`, one status item, nine routes. Windows/Linux shells may
reuse tokens, ids and copy keys, but not AppKit materials, system colours or SF Symbols; the split is
tabulated in [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md).

## Non-negotiables

1. No colour literal in a view (hex, `Color(r:g:b:)`, `.white`/`.black`); the HUD/preview values are assets.
2. One geometry module owns every number; views use names, plus `0` and the `1 pt` hairline.
3. Every transition is gated on `accessibilityReduceMotion`; functional indicators keep moving.
4. Glass is chrome; dense text, code and configuration sit on an opaque surface.
5. Symbol names are availability-checked; `Image(systemName:)` fails silently.
6. No hand-rolled window chrome, no density/zoom ladder, no colour-only meaning.

## 1. Token model

`tokens.css` is a two-appearance palette: `:root` / `[data-theme="light"]` and
`[data-theme="dark"]`. The Swift shell compiles it into one asset catalog. Every colour set carries
four appearances — **Any, Dark, High Contrast Any, High Contrast Dark** — so Increase Contrast is a
data change, not a view branch. Semantic system colours are the destination for text and separators;
brand and status colours are assets because the user's macOS accent colour must never repaint them.

Naming: `Color.<semantic>` is a Swift extension over an asset named `Color<Semantic>`. Never call
`Color.accentColor` for the brand: on macOS that follows the user's system accent. Use
`Color.accent` and apply `.tint(.accent)` at the root.

### 1.1 Colour tokens

All values are copied exactly from `tokens.css`.

| Token | Light | Dark | SwiftUI destination |
|---|---|---|---|
| `--bg` | `#eef0f3` | `#0f1216` | Not shipped — mockup desktop canvas |
| `--desktop-a` | `#dde5ea` | `#141a20` | Not shipped — gallery wallpaper gradient |
| `--desktop-b` | `#c7d3da` | `#0a0d11` | Not shipped — gallery wallpaper gradient |
| `--surface` | `#ffffff` | `#1b1f26` | `Color.surface` ← `ColorSurface` |
| `--surface-2` | `#f6f7f9` | `#22272f` | `Color.surfaceSecondary` ← `ColorSurfaceSecondary` |
| `--glass` | `rgba(255, 255, 255, 0.84)` | `rgba(27, 31, 38, 0.88)` | `Color.glassFallback` ← `ColorGlassFallback`; live chrome uses a system material (§2) |
| `--glass-border` | `rgba(20, 24, 31, 0.1)` | `rgba(255, 255, 255, 0.1)` | `Color.glassBorder` ← `ColorGlassBorder` (1 pt stroke on materials) |
| `--text` | `#15181d` | `#f1f3f5` | `Color(nsColor: .labelColor)` |
| `--text-2` | `#5a616b` | `#a8afb9` | `Color(nsColor: .secondaryLabelColor)` |
| `--text-3` | `#8b929c` | `#7d8590` | `Color(nsColor: .tertiaryLabelColor)` — non-essential labels only (§7) |
| `--text-4` | `#aeb4bd` | `#5f6670` | `Color(nsColor: .quaternaryLabelColor)` — decorative/disabled only |
| `--separator` | `#e4e7ec` | `#2c323b` | `Color(nsColor: .separatorColor)` |
| `--fill-1` | `#eceff3` | `#252b34` | `Color.fill1` ← `ColorFill1` |
| `--fill-2` | `#e2e6eb` | `#2e353f` | `Color.fill2` ← `ColorFill2` |
| `--primary` | `#1f6f5c` | `#5cc0a0` | `Color.accent` ← `ColorAccent`; `.tint(.accent)` |
| `--primary-hover` | `#195c4c` | `#74cfb2` | `Color.accentHover` ← `ColorAccentHover` |
| `--primary-active` | `#144a3e` | `#8adcc2` | `Color.accentPressed` ← `ColorAccentPressed` |
| `--primary-contrast` | `#ffffff` | `#0c1a15` | `Color.onAccent` ← `ColorAccentContrast` |
| `--primary-soft` | `#e3f2ed` | `#17352c` | `Color.accentSoft` ← `ColorAccentSoft` |
| `--positive` | `#2f7d4f` | `#6ccb92` | `Color.positive` ← `ColorPositive` |
| `--positive-soft` | `#e5f3ea` | `#173226` | `Color.positiveSoft` ← `ColorPositiveSoft` |
| `--danger` | `#b4402f` | `#ec8a76` | `Color.danger` ← `ColorDanger` |
| `--danger-soft` | `#f8e8e5` | `#3a1d18` | `Color.dangerSoft` ← `ColorDangerSoft` |
| `--warning` | `#a4691a` | `#e3b25e` | `Color.warning` ← `ColorWarning` |
| `--warning-soft` | `#fbf0dc` | `#3a2a14` | `Color.warningSoft` ← `ColorWarningSoft` |
| `--focus` | `#2b6fd6` | `#7db8ff` | `Color.focus` ← `ColorFocusRing` |

**On-soft pairs.** The mockup sets `positive` on `positive-soft` and `warning` on `warning-soft`; in
the light appearance both pairs fail AA (4.40:1 and 4.03:1), so badge text uses two dedicated assets.
They are darker on the light fill, identical to the base token in dark, and measured against the fill
they actually sit on:

| Asset | Light | Dark | Measured |
|---|---|---|---|
| `Color.positiveOnSoft` ← `ColorPositiveOnSoft` | `#2e7749` | `#6ccb92` | 4.76:1 light, 6.97:1 dark |
| `Color.warningOnSoft` ← `ColorWarningOnSoft` | `#965f16` | `#e3b25e` | 4.71:1 light, 7.10:1 dark |

High Contrast Any carries the next darker step — `#245f3d` (6.60:1) and `#7d4c0f` (6.39:1) on the same
fills; High Contrast Dark keeps the dark pair. Never put `Color.positive` or `Color.warning` on a soft
fill: those are exactly the two failing pairs above.

### 1.2 Elevation tokens

CSS blur is not a SwiftUI radius. The shell uses the light token's geometry for both appearances and
lets the asset carry the theme's colour; it never forks shadow geometry per theme. `radius ≈ blur ÷ 2`
is the conversion used below.

| Token | Light | Dark | SwiftUI destination |
|---|---|---|---|
| `--shadow-panel` | `0 18px 50px rgba(15, 20, 28, 0.18)`, `0 2px 8px rgba(15, 20, 28, 0.1)` | `0 22px 60px rgba(0, 0, 0, 0.55)`, `0 2px 10px rgba(0, 0, 0, 0.35)` | `Shadow.panel`: `Color.shadowPanel` (asset), radius 25, y 18 + `Color.shadowAmbient` (asset), radius 4, y 2 |
| `--shadow-soft` | `0 6px 18px rgba(15, 20, 28, 0.1)` | `0 8px 22px rgba(0, 0, 0, 0.35)` | `Shadow.soft`: `Color.shadowSoft` (asset), radius 9, y 6 |
| `Shadow.dialog` (`styles.css:648`) | `0 18px 44px rgb(0 0 0 / 28%)` | same | `Color.shadowDialog` (asset: black at 28% alpha), radius 22, y 18 |
| `Shadow.hud` (`styles.css:850`) | `0 16px 40px rgba(0, 0, 0, 0.35)` | same | `Color.shadowHud` (asset: black at 35% alpha), radius 20, y 16 |

`Shadow.dialog` and `Shadow.hud` do not fork per appearance: the mockup draws a black shadow in both
themes, so one asset carries the colour and the geometry is fixed. The panel, onboarding card and
preview use `Shadow.panel`. `Shadow.soft` has no shipping surface — the mockup applies it only to the
review bar and gallery card — so do not put it on a product view without a contract change. Only
those five product surfaces cast shadows; rows, cards and sections use a 1 pt `Color.separator` border
and no shadow, as the mockup does.

### 1.3 Radius tokens

| Token | Value | SwiftUI destination | Usage |
|---|---|---|---|
| `--radius-xs` | `4px` | `Radius.xs` = 4 | Segmented-control item, inline `code` chip, app square |
| `--radius-sm` | `6px` | `Radius.sm` = 6 | Buttons, icon buttons, back affordance, inputs, code block |
| `--radius-md` | `10px` | `Radius.md` = 10 | Rows, cards, preview, settings pane, row icon tile |
| `--radius-lg` | `14px` | `Radius.lg` = 14 | Panel, dialog |
| `--radius-xl` | `20px` | `Radius.xl` = 20 | Onboarding card |
| `--radius-full` | `999px` | `Capsule()` (or `Radius.full` for a manual path) | Switch, badges, review bar, HUD, progress track |

Use `RoundedRectangle(cornerRadius:style: .continuous)` for panels and cards; `.circular` only where
a snapshot compares corner shape (none does). `999` is never a drawn radius: anything pill-shaped is
a `Capsule`.

### 1.4 Spacing tokens

| Token | Value | SwiftUI destination | Usage |
|---|---|---|---|
| `--space-xs` | `4px` | `Space.xs` = 4 | Icon-to-label in badges, tight stacks, segmented inset |
| `--space-sm` | `8px` | `Space.sm` = 8 | Default `HStack`/`VStack` gap, footer gap, stack gap |
| `--space-md` | `12px` | `Space.md` = 12 | Card horizontal padding, panel body bottom, HUD item gap |
| `--space-lg` | `16px` | `Space.lg` = 16 | Gallery grid gap, group separation |
| `--space-xl` | `24px` | `Space.xl` = 24 | Panel right offset, onboarding card gap |
| `--space-2xl` | `32px` | `Space.xxl` = 32 | Reserved for the largest grouping; no frozen screen uses it |
| `--space-3xl` | `40px` | `Space.xxxl` = 40 | Gallery padding, 40 × 40 hero icon box |

The scale has seven steps. The component insets below are measured constants, **not** new steps:
they are declared once in `Inset` and used by name.

### 1.5 Derived fills and component constants

`styles.css` composes several fills with `color-mix`. They become constants over tokens, not new
palette entries.

| Site | Exact composition | SwiftUI |
|---|---|---|
| Card fill | `surface` 58% | `Color.surface.opacity(0.58)`; opaque `Color.surface` when the card holds code or dense copy |
| Panel footer | `surface` 28% | `Color.surface.opacity(0.28)` over the material |
| Row hover | `fill-1` 72% | `Color.fill1.opacity(0.72)` |
| Code block fill | `text` 7% | `Color.primary.opacity(0.07)` over the card |
| Row / status row | `10px`; `8px 10px` | `Inset.row`, `Inset.statusRow`; gaps 11 / 9 |
| Card / panel | card `10px 12px`; header `14 14 10`; body `2 10 12`; footer `10 14` | `Inset.cardBody`, `Inset.panelHeader/Body/Footer` |
| Dialog / onboarding / preview / HUD | 360 + 14; 430 + 20; 320 (280); 42 high, `7 9 7 13` | `Size` and `Inset` constants |

Panel widths are 420 (default) and 560 (wide); the panel max height is 736. Per-route height and
scroll policy belong to the geometry contract in `UI-GEOMETRY.md`; this document only fixes the
panel box and the insets.

### 1.6 One geometry module

`apps/AntonCU/Packages/ShellKit/Sources/ShellKit/DesignSystem/Geometry.swift` is the only file that declares numbers (the semantic colour assets live in the ShellKit resource bundle, `Packages/ShellKit/Sources/ShellKit/Resources/Assets.xcassets`):

```swift
enum Space {
    static let xs: CGFloat = 4, sm: CGFloat = 8, md: CGFloat = 12
    static let lg: CGFloat = 16, xl: CGFloat = 24, xxl: CGFloat = 32, xxxl: CGFloat = 40
}
enum Radius {
    static let xs: CGFloat = 4, sm: CGFloat = 6, md: CGFloat = 10
    static let lg: CGFloat = 14, xl: CGFloat = 20, full: CGFloat = 999
}
enum Inset {
    static let row = EdgeInsets(top: 10, leading: 10, bottom: 10, trailing: 10)
    static let cardBody = EdgeInsets(top: 10, leading: 12, bottom: 10, trailing: 12)
    static let panelHeader = EdgeInsets(top: 14, leading: 14, bottom: 10, trailing: 14)
    static let panelBody = EdgeInsets(top: 2, leading: 10, bottom: 12, trailing: 10)
    static let panelFooter = EdgeInsets(top: 10, leading: 14, bottom: 10, trailing: 14)
    static let statusRow = EdgeInsets(top: 8, leading: 10, bottom: 8, trailing: 10)
    static let hud = EdgeInsets(top: 7, leading: 13, bottom: 7, trailing: 9)
    static let dialog: CGFloat = 14
    static let onboarding: CGFloat = 20
}
enum Size {
    static let panelWidth: CGFloat = 420, panelWideWidth: CGFloat = 560
    static let panelMaxHeight: CGFloat = 736
    static let dialogWidth: CGFloat = 360, onboardingWidth: CGFloat = 430
    static let previewWidth: CGFloat = 320, previewCompactWidth: CGFloat = 280
    static let hudHeight: CGFloat = 42
    static let rowIcon: CGFloat = 36, statusIcon: CGFloat = 26, iconButton: CGFloat = 28
}
enum Shadow {
    static let panelRadius: CGFloat = 25, panelY: CGFloat = 18
    static let panelAmbientRadius: CGFloat = 4, panelAmbientY: CGFloat = 2
    static let softRadius: CGFloat = 9, softY: CGFloat = 6
    static let dialogRadius: CGFloat = 22, dialogY: CGFloat = 18
    static let hudRadius: CGFloat = 20, hudY: CGFloat = 16
}
enum Motion {
    static let curve = Animation.timingCurve(0.25, 0.1, 0.25, 1)
    static let hover: Double = 0.12, control: Double = 0.14, state: Double = 0.18
    static let panel: Double = 0.24, route: Double = 0.28, onboarding: Double = 0.32
}
```

A static scan in the shell's test target rejects numeric literals inside view files except `0` and
`1` (hairline). Adding a token means adding it here and to the table above in the same change.

The permission guide's implementation constants are likewise named, not view literals, and are
design choices held beside their implementation: `SettingsWindowDock.gap = 16` (panel dock gap),
`AppDragSourceView.iconSize = 48` (app drag icon), `SettingsWindowTracker` cadence 33 ms (~30 Hz),
`PermissionGuideModel.refreshInterval` 0.5 s and `doneHold` 1 s, and
`PermissionGuidePanelStyle` (radius 20, minimum height 200, `.modalPanel` level). They are recorded
in [`UI-GEOMETRY.md`](UI-GEOMETRY.md) §10.

## 2. Materials and elevation

The mockups' `backdrop-filter: blur(30px) saturate(1.3)` is a browser approximation. In SwiftUI the
system material is authoritative: do not re-create the blur radius or saturation. Glass belongs to
the **panel and onboarding chrome**; everything the user reads at length sits on an opaque surface.
The material itself is Mac-only; the semantic roles (glass chrome, opaque content) are portable
([`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md)).

| Surface | Mockup | macOS 14–25 | macOS 26+ | Content rule |
|---|---|---|---|---|
| Control panel `.panel` | `--glass`, blur 30, `--shadow-panel`, `--radius-lg` | `.regularMaterial` in a rounded rect, 1 pt `glassBorder`, `Shadow.panel` | `.glassEffect(.regular, in: .rect(cornerRadius: Radius.lg))` | Chrome only; rows and cards carry the content |
| Onboarding card and guide panel | `--glass`, blur 30, `--shadow-panel`, `--radius-xl` | Same as panel, radius 20 | Same with radius 20 | Short copy; no code |
| Content card `.card` | `surface` 58%, 1 pt separator | `Color.surface.opacity(0.58)` or opaque `Color.surface` | Same | **Opaque when it holds code, JSON or more than two lines** |
| Dialog | Opaque `--surface`, 14 px radius | `Color.surface`, `Shadow.dialog` | Same | Opaque, always |
| HUD | Fixed `rgba(18, 20, 24, 0.92)`, white text | `Color.hudScrim`, `Shadow.hud` | Same | Always dark; never glass |
| Preview | Opaque `--surface`, fixed dark toolbar | `Color.surface`, `Color.previewChrome` | Same | Image content, not app text |

The mockups' non-token values also become assets, never view literals: HUD scrim `rgba(18, 20, 24, 0.92)`,
record red `#e5533d` (hover `#ef6a55`), preview toolbar `#1c1f24` on `#e9ebee`, canvas `#262b32`,
dialog shadow `0 18px 44px rgb(0 0 0 / 28%)`, scrim `rgb(0 0 0 / 28%)`, agent tiles `#c96a4a`,
`#2f7d4f`, `#3c6fd6`, `#5b5bd6`, `#6b7280` with white initials.

`styles.css` also uses `--glass` for the gallery review bar and mockup menu bar; that is review chrome
and does not ship. `.thinMaterial` is unused by any frozen surface: do not add a translucent overlay
that needs it without a contract change.

### 2.1 Deployment-target fallback

`--glass` and `--glass-border` are the **fallback** values, not the live surface. The live path is:

```swift
struct PanelBackground: ViewModifier {
    @Environment(\.accessibilityReduceTransparency) private var reduceTransparency
    private let shape = RoundedRectangle(cornerRadius: Radius.lg, style: .continuous)

    func body(content: Content) -> some View {
        content.background {
            if reduceTransparency { Color.surface }
            else if #available(macOS 26.0, *) {
                Color.clear.glassEffect(.regular, in: .rect(cornerRadius: Radius.lg))
            } else { Color.clear.background(.regularMaterial, in: shape) }
        }
        .overlay { shape.strokeBorder(Color.glassBorder, lineWidth: 1) }
    }
}
```

`.regularMaterial` is available from macOS 12 (the floor); `.glassEffect` compiles behind
`#available`. An `NSPanel` for the card, guide panel, HUD or preview is borderless,
`isOpaque = false`, `backgroundColor = .clear`, `hasShadow = true`, with a system material behind it
and no drawn chrome. The guide panel (`PermissionGuidePanelStyle`) is a borderless
`.nonactivatingPanel` subclass at `.modalPanel` level with `collectionBehavior = [.moveToActiveSpace,
.fullScreenAuxiliary]`, `hidesOnDeactivate = false`, `isReleasedWhenClosed = false`,
`canBecomeKey = true`, `canBecomeMain = false`, `becomesKeyOnlyIfNeeded = true`, a clear background
with a `cornerRadius = 20` mask, and `.utilityWindow` animation behavior; it is glass chrome like the
card and carries only short copy (no code).

## 3. Typography

The mockup stack resolves to the system UI font, and its monospace stack to SF Mono. The shell uses
SwiftUI text styles, not point sizes; on macOS these resolve to largeTitle 26, title 22, title2 17,
title3 15, headline 13 (semibold), body 13, callout 12, subheadline 11, footnote 10, caption 10.

Half-point CSS values are **snapped** to the nearest system style. Never reproduce `11.5`, `10.5` or
`9.5` as a literal size: the 0.5 pt is not worth losing relative scaling. Titles are semibold even
where the CSS says 700; body copy is regular.

| Role | styles.css | SwiftUI style | Usage |
|---|---|---|---|
| Panel title | `15px` / 700 | `.title3.weight(.semibold)` | Panel heading; 700 becomes semibold |
| Panel subtitle | `11.5px` / 400 | `.subheadline` | Under the title, `text-2` |
| Onboarding title | `19px` / 700 | `.title2.weight(.semibold)` | Floating card only; 19 snaps to 17 |
| Dialog title | `13px` / 700 | `.headline.weight(.semibold)` | Dialog and confirmation headings |
| Row title | `13px` / 650 | `.headline` | `.headline` is already 13 semibold |
| Status-row title | `12px` / 650 | `.callout.weight(.semibold)` | Permission and posture rows |
| Button label | `12px` / 600 | `.callout.weight(.semibold)` | Default button; small button uses `.caption.weight(.semibold)` (10.5 → 10) |
| Paragraph | `12px` / 400 | `.callout` | State copy, explanatory text |
| Dialog body / setup steps | `11.5px` / 400 | `.subheadline` | Multi-line body copy |
| Row sub / HUD label | `11px` / 400 | `.subheadline` | Secondary line, `text-2` |
| Section title | `10px` / 750, uppercase, `0.08em` | `.caption.weight(.bold).textCase(.uppercase)` + `.tracking(0.8)` | Section headers; uppercase is a style transform on the English copy, never baked into the string value |
| Badge | `10px` / 650 | `.caption.weight(.semibold)` | 10 pt is the floor; never 9.5 |
| Tiny / helper | `10.5px` / 400 | `.footnote` | Consent copy, hints, footers |
| Code / address | `10px` / 400 mono | `.system(.caption, design: .monospaced)` | Code blocks, addresses, MCP config |
| HUD timer | `13px` / 650 mono | `.system(.headline, design: .monospaced)` + `.monospacedDigit()` | `mm:ss`; tabular numerals |
| Proposal tag *(removed)* | `9.5px` / 700 uppercase | — | Not rendered: screens 08 and 09 no longer show a Proposal tag/note; the 9.5 px value is history only |

Rules:

- **Semibold titles, regular body, 10 pt floor.** Do not use `.bold()` on paragraphs or `.ultraLight`
  anywhere. (The retired Proposal tag's `9.5px` was the only sub-10 value in the mockups; the tag is
  no longer rendered, and any future sub-10 mockup value must be raised to the 10 pt floor.)
- **No Dynamic Type audit on macOS.** There is no iOS-style audit to run. Use relative text styles,
  then test manually at the largest text size and display scaling: no clipped rows, no truncated
  button labels, no control below 28 × 28.
- Monospace is for machine text only (versions, paths, JSON, timers). `.textCase(.uppercase)` replaces
  `text-transform`; the string stays sentence case for VoiceOver. Section tracking is `0.08em`
  (`0.8` at 10 pt); badge tracking is `0.01em`.

## 4. Spacing and radii

The scale is 4 / 8 / 12 / 16 / 24 / 32 / 40. Use it for gaps and group separation. Component insets
are the measured constants in §1.5; they are not new global steps.

- **Row / card:** 10 pt row inset, 11 pt icon-to-text gap, 36 × 36 icon tile, 10 pt radius; card body
  10 pt top/bottom, 12 pt leading/trailing, 1 pt border.
- **Panel / section:** header 14/14/10, body 2/10/12, footer 10/14; section 14 pt above, 8 pt side
  inset on the 10 pt uppercase label.
- **No density ladder.** No compact mode, no per-route spacing overrides, no user zoom. If a row does
  not fit, the content is wrong, not the scale.

## 5. Icons

The mockup glyphs are a closed set of **34** members: 20 × 20 viewBox, 1.6 stroke, round caps and
joins, single colour, `aria-hidden`. The Swift shell maps each member to an SF Symbol, with the
mockup path as the fallback asset. Render monochrome with the surrounding foreground style; do not
use hierarchical or palette rendering. SF Symbols are Mac-only: `IconName`, its meaning and its
optical size are portable, and a future shell substitutes its own set
([`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md)). The guide panel adds no new glyph: it reuses `gear`,
`x`, `check`, `check-circle` and `arrow-right`. Its app row shows the **real app icon** rendered at
48 × 48 from `NSWorkspace.shared.icon(forFile:)` (not an SF Symbol), and the macOS 27.3+ `+` →
**Choose App** badge is a `BadgeView(tone: .primary)` with copy key `onboarding.guide.choose-app`.

### 5.1 Licensing

- SF Symbols are licensed only for Apple-platform app UI: not in logos, app icons, wordmarks,
  marketing or future Windows/Linux shells. Use `Image(systemName:)`; do not bundle the app or font.
- A custom symbol created with Apple's template may be used in the app's UI, but it must be original
  artwork; do not trace or imitate an Apple symbol. Ship it as a Symbol Image asset with template
  rendering and vector preservation.
- Agent identity is a **letter tile**, not a vendor logo. Do not add Claude, Codex, Gemini or Kimi
  Code logos without permission; the initials are the licensed-safe representation.

### 5.2 Availability check

`Image(systemName:)` renders nothing for an unknown name and does not fail. A macOS 26 host will
happily accept a symbol that macOS 14 lacks. Therefore:

1. `SymbolAvailabilityTests` iterates every `IconName`, asserts
   `NSImage(systemSymbolName:…)` is non-nil against the macOS 14 SDK, and the route snapshots assert a
   non-zero glyph frame, so a silent empty image fails the suite.
2. `IconView` resolves the `NSImage` first and falls back to the `Icon<Name>` asset when nil.

### 5.3 Menu-bar item and Anton identity

The Anton mark is the single identity across the product: the app icon (dark tile), the in-app panel
logo, the status-item template image, the guide app row and the drag source. The status item renders
`AntonMarkAsset.templateImage` (the Anton mark as a template image, `.renderingMode(.template)`, no
baked colour) so macOS tints it for light/dark, the menu-bar appearance and Increase Contrast. There
is **no icon chooser**: `choose-menu-bar-icon` and the `settings.menu-bar-icon*` copy keys are
removed, screens 08 and 09 render no visible Proposal tag or note, and the wire `menu_bar_icon`
field is retained server-side and ignored by the shell.

### 5.4 The 34-icon map

| `IconName` | Preferred SF Symbol | Fallback asset | Usage |
|---|---|---|---|
| `computer` | `desktopcomputer` | `IconComputer` | Computer apps row, desktop access, launch at login, Input Monitoring |
| `browser` | `globe` | `IconBrowser` | Browser bridge row, Chrome/Edge pick, Safari card |
| `shield` | `shield` | `IconShield` | Defined in the closed set; no product surface maps it now that the menu-bar icon chooser is removed |
| `shield-check` | `checkmark.shield` | `IconShieldCheck` | Local-only lines, security rows, verify step, preview |
| `gear` | `gearshape` | `IconGear` | Panel settings action, System Settings guide |
| `chevron-left` | `chevron.left` | `IconChevronLeft` | Back affordance |
| `chevron-right` | `chevron.right` | `IconChevronRight` | Row disclosure, security link |
| `check` | `checkmark` | `IconCheck` | "Included" and "Yes" badges |
| `check-circle` | `checkmark.circle` | `IconCheckCircle` | Onboarding success, connected line, granted row |
| `alert` | `exclamationmark.triangle` | `IconAlert` | Permissions required, warning card, failure card |
| `key` | `key` | `IconKey` | Accessibility, authentication, bridge token |
| `eye` | `eye` | `IconEye` | Screen Recording, screenshots, telemetry row |
| `record` | `record.circle` | `IconRecord` | Recording capability, consent card, recording posture |
| `stop` | `stop.fill` | `IconStop` | HUD stop button |
| `trash` | `trash` | `IconTrash` | HUD discard |
| `grip` | `line.3.horizontal` | `IconGrip` | HUD drag handle, drag-the-app hint |
| `download` | `square.and.arrow.down` | `IconDownload` | Install from Releases, download step |
| `package` | `shippingbox` | `IconPackage` | Extension row, load-extension step |
| `lock` | `lock` | `IconLock` | No remote clients, neutral security line, consent |
| `globe` | `network` | `IconGlobe` | Use Safari MCP, cloud-services rows |
| `refresh` | `arrow.clockwise` | `IconRefresh` | Update check, retry, rescan, check status |
| `copy` | `doc.on.doc` | `IconCopy` | Copy setup, Copy command (`copy-safaridriver-enable`), copy JSON |
| `pin` | `pin` | `IconPin` | Pin extension to toolbar |
| `x` | `xmark` | `IconX` | Dialog, onboarding and preview close |
| `sun` | `sun.max` | `IconSun` | Gallery theme toggle only — do not ship |
| `moon` | `moon` | `IconMoon` | Gallery theme toggle only — do not ship |
| `grid` | `square.grid.2x2` | `IconGrid` | Gallery link only — do not ship |
| `arrow-right` | `arrow.right` | `IconArrowRight` | Drag/instruction hint |
| `sparkle` | `sparkles` | `IconSparkle` | Defined, unused — reserve; no product surface maps it |
| `plug` | `powerplug` | `IconPlug` | Local service, network listeners, loopback |
| `clock` | `clock` | `IconClock` | Input Monitoring, 30-minute limit, waiting state |
| `external` | `arrow.up.right.square` | `IconExternal` | Open Safari, Open Safari Settings |
| `user` | `person` | `IconUser` | No-agents empty state |
| `list` | `list.bullet` | `IconList` | Observation row, provenance row |

Rendered sizes follow the component: 17 pt icon button, 19 pt row icon, 15 pt status icon, 13 pt
inline/security line, 10 pt badge tick, 14 pt HUD control, 16 pt HUD grip. Keep the mockup's optical
size rather than the symbol's default.

### 5.5 App icon

The app icon lives in `apps/AntonCU/Sources/AntonCU/Resources/Assets.xcassets/AppIcon.appiconset`
(ten macOS slots, 16–1024 px) and is compiled when `ASSETCATALOG_COMPILER_APPICON_NAME` is
`AppIcon` (`apps/AntonCU/project.yml`). It reuses the in-app logo mark — the heavy white "A" on the
accent-to-`ColorLogoGradientEnd` gradient rounded square — centred on a dark green-black tile
(`#1B2E28` → `#070D0B`, 824 pt Big Sur squircle, radius 185). The dark tile keeps the mark legible
on light and dark desktops; no SF Symbol appears in the icon.

## 6. Motion

The mockup has only two transitions: buttons at **120 ms** and switches at **140 ms**, both with CSS
`ease`, plus a `prefers-reduced-motion` block that removes them and the press scale. The shell adds
panel and route motion below; those are design values, not recovered evidence. Nothing exceeds
320 ms, and there are no springs or bounces.

| Token | Duration | Curve | Use |
|---|---|---|---|
| `Motion.hover` | 120 ms | standard | Button background/shadow/scale, row hover, state opacity |
| `Motion.control` | 140 ms | standard | Switch track and thumb (native `Toggle` handles this) |
| `Motion.state` | 180 ms | standard | Badge/status swap, inline validation reveal |
| `Motion.panel` | 240 ms | standard | Panel present/dismiss and height resize |
| `Motion.route` | 280 ms | standard | Route push/pop, back affordance |
| `Motion.onboarding` | 320 ms | standard | One fade/offset entrance for the floating card and the guide panel |
| `Motion.hud` | none | — | No entrance, exit, move or resize animation; the pill appears and disappears in place. Do not add one. |
| `Motion.preview` | none | — | No entrance, exit or reflow animation; a preview is placed, not animated. Do not add one. |

`standard` is the CSS `ease` curve: `.timingCurve(0.25, 0.1, 0.25, 1)`. Use `.linear` only for a
determinate progress fill. Do not invent a second easing family.

**Guide panel timings are not animations.** The 0.5 s live refresh while the guide panel is visible
(`PermissionGuideModel.refreshInterval`), the 1 s Done hold before the panel closes
(`PermissionGuideModel.doneHold`) and the ~30 Hz (33 ms) Settings-window tracking cadence are state
and placement timing, not motion tokens: they change text or position without an animated transition
and therefore need no Reduce Motion gate. The guide panel window uses the `.utilityWindow`
animation behavior.

**Demo-only values, not product constants.** The dashboard's 700 ms `Checking…` delay and the
browser-bridge 1.5 s `Copied` reset exist so reviewers can see those states; the product uses the
actual probe/copy result, never a hard-coded 700 or 1500.

### 6.1 Reduce Motion

Every animation is gated:

```swift
@Environment(\.accessibilityReduceMotion) private var reduceMotion

withAnimation(reduceMotion ? nil : .timingCurve(0.25, 0.1, 0.25, 1, duration: 0.18)) {
    state = next
}
```

With Reduce Motion on, state swaps are instant (matching `transition: none`), the press scale is
removed and the panel/route motion becomes a cut. **Functional indicators keep animating**: the
recording timer ticks, the determinate progress bar advances, and a system `ProgressView` spins —
they convey state, not decoration. The guide panel's step/status swaps are state swaps (instant with
Reduce Motion); its tracking repositions do not animate. Do not override the system's own
reduced-motion handling.

### 6.2 Reduce Transparency and Increase Contrast

When `accessibilityReduceTransparency` is true, the panel, onboarding card, guide panel and dialog use
opaque `Color.surface` with the same border and shadow; no blur remains. When `colorSchemeContrast` is
`.increased`, the high-contrast assets apply, the glass border becomes opaque and the ring thickens.

## 7. Dark mode and contrast

The app follows the system appearance; there is no in-app theme switch (the mockup's review-bar toggle
is screenshot chrome). Dark mode is the asset catalog's `Dark` appearance, not view branches.

**Target: WCAG AA** — 4.5:1 for normal text, 3:1 for large text (≥18 pt, or ≥14 pt bold) and UI
boundaries. Measured against `--surface`:

| Pair | Ratio | Verdict |
|---|---|---|
| `text` / `text-2` on `surface` (light) | 17.79 / 6.26:1 | Pass |
| `text-3` / `text-4` on `surface` (light) | 3.14 / 2.09:1 | Fail normal text; decorative/disabled only |
| `primary` on `surface`; `primary-contrast` on `primary` | 6.02:1 both | Pass |
| `positive` on `positive-soft` (light) | 4.40:1 | **Marginal fail** |
| `warning` on `surface` / `warning-soft` (light) | 4.55 / 4.03:1 | Pass on surface; **fail on soft** |
| `danger` on `surface` / `danger-soft` (light) | 5.65 / 4.76:1 | Pass |
| `focus` on `surface` (light) | 4.83:1 | Pass (UI needs 3:1) |
| `text` / `text-2` on `surface` (dark) | 14.86 / 7.47:1 | Pass |
| `text-3` / `text-4` on `surface` (dark) | 4.43 / 2.85:1 | Marginal fail; decorative/disabled only |
| `primary` on `surface` (dark) | 7.48:1 | Pass |
| `positive` / `warning` / `danger` on soft fills (dark) | 6.97 / 7.10 / 6.18:1 | Pass |

Consequences for the shell:

- Section labels and footer copy render in `text-2`, not `text-3`. `text-3` is repeated metadata only;
  `text-4` is decoration and disabled glyphs, never a label.
- Badge text on `positive-soft` and `warning-soft` is a **new on-soft pair** (`Color.positiveOnSoft`,
  `Color.warningOnSoft`), with the values and measured ratios in §1.1; re-measure when the asset
  changes.
- Every status is word + icon (`On`/`Off`, `Granted`/`Missing`, `Connected`, `Setup required`,
  `Optional`); the recording dot is paired with the timer and label; progress with `Step 2 of 4`.
- `Color.focus` draws a 2 pt ring at 2 pt offset (3 pt at increased contrast). Never call
  `.focusEffectDisabled()`; containers reserve 2 pt so the ring is not clipped.
- `Color.danger` is destructive/error only, `Color.warning` advisory only; recording red is separate.
  Destructive actions confirm; test both appearances, Increase Contrast and Reduce Transparency.

## 8. What not to do

- **No hand-rolled window chrome.** No traffic lights, title bars, close/minimise buttons or fake
  menu bars; `NSStatusItem`/`NSPanel` own the chrome. Preview traffic-light dots are screenshot content.
- **No custom glass without a fallback.** Every `.glassEffect` is behind `#available(macOS 26.0, *)`
  with a `.regularMaterial` path and an opaque Reduce Transparency path. No `backdrop-filter`
  imitation, no unguarded `NSVisualEffectView`, and no glass behind code, JSON or dense copy: those
  sit on opaque `Color.surface` / `Color.surfaceSecondary`.
- **No raw colour and no colour-only meaning.** No hex, `Color(red:green:blue:)`, `.white`/`.black`
  or ad-hoc `.opacity()` to fake a token; the documented HUD/preview values are assets (§1.5). Badges
  keep their words, icons keep their labels, the focus ring is never removed, and danger/warning are
  never decorative.
- **No density or zoom ladder.** One spacing scale, one type scale, no compact mode, no per-screen
  point sizes, no user zoom. Text size is the OS's setting, not the app's.
- **No motion without a Reduce Motion gate**, no transition over 320 ms, no spring or bounce, and no
  fixed demo delay (700 ms `Checking…`, 1.5 s `Copied`) in product code.
- **No icon drift, no symbol as logo.** The set is closed: a new glyph is added to `icons.tsx`, this
  table, the asset catalog and the availability test in one change. SF Symbols never appear in the
  app icon or wordmark; the status item uses a template symbol and the app icon is separate artwork.
