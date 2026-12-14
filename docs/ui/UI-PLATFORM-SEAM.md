# UI platform seam

**Status:** contract. This document marks the boundary between the UI contract every shell inherits
and the behaviour only the macOS shell implements. It adds no requirements and renames nothing; it
tabulates what a future Windows or Linux shell may copy verbatim and what it must rebuild against its
own platform API.

**Authority.** [`README.md`](README.md#authority-order) wins. Each row below is owned by the document
it cites: ids and actions by [`UI-INVENTORY.md`](UI-INVENTORY.md) and the generated
[`../ui-control-registry.json`](../ui-control-registry.json), copy by
[`UI-COPY-DECK.md`](UI-COPY-DECK.md), sizes by [`UI-GEOMETRY.md`](UI-GEOMETRY.md), tokens by
[`UI-DESIGN-SYSTEM.md`](UI-DESIGN-SYSTEM.md), keys by [`UI-LOCALISATION.md`](UI-LOCALISATION.md),
interaction by [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md). The wire names behind the admin and error rows
are frozen in [`../DESIGN.md`](../DESIGN.md) §6–§7 and never vary by platform (RD-5A).

## 1. The seam, row by row

The middle column is portable by contract: a shell may implement it, but it may not rename it. The
right column is this shell's adapter and is replaced, not rewritten.

| Contract seam | Ports to a Windows/Linux shell | Mac-only in this shell |
|---|---|---|
| Screen ids | The nine frozen ids `01-panel-dashboard` … `09-security-local-only`; 03/06/07 are floating surfaces outside the panel stack; screen 01's surface token is `panel` | The `#/01-panel-dashboard` hash route is the mockup gallery's, not the app's |
| Copy keys | The deck's dotted kebab keys (`panel.dashboard`, `browser-bridge.state.not-installed`, `recording.timer`, `agents.count`); one key per string, variants in the value | `Localizable.xcstrings` in the app bundle; the key strings are identical |
| State names | The control spec's tokens: `idle`, `checked`, `applied`, `not-installed`, `waiting`, `live`, `unavailable`, `checking`, `up-to-date`, `granted`, `missing`, `optional` | SwiftUI rendering of the state; the state machine itself lives in `ShellKit` |
| Action verbs | The namespaced verbs `nav:`, `open:`, `host:`, `copy:`, `state:` (`nav:security`, `open:accessibility`, `state:waiting`) plus the admin op names used as actions | `Button`, `Toggle` and `Link` wiring; the chord bindings are Mac-only |
| Admin ops | The 17 frozen ops `status.get` … `update.prepare`, `type: "admin"`, `admin_version: 1`, over `ANTON-CU-UDS-1` | Nothing: the socket and the refusal rules are the same on every shell |
| Error codes | `unauthorized`, `invalid_request`, `deadline_exceeded`, `cancelled`, `desktop_access_denied`, `stale_window`, `native_sheet_guard`, `ax_window_move`, `unverifiable`, `webdriver_plist_denied`, `safari_restart_required`, `response_too_large` | The remedy prose names TCC panes and Safari; another shell maps the same code to its own recovery |
| Token semantic names | `Color.surface`, `Color.accent`, `Color.positiveOnSoft`, `Space.md`, `Radius.lg`, `Shadow.panel`, `Motion.state`, `IconName.check` — the names, their roles and their pairings | The asset catalog and system colours; the values are Mac-measured |
| Status item and panel | A shell chooses its own affordance (tray icon, toolbar button) and its own window type; the open/close contract stays: click toggles, dismissal never quits | `NSStatusItem` and `NSPanel`: `styleMask`, `collectionBehavior = [.moveToActiveSpace, .fullScreenAuxiliary]`, `level = .statusBar`, `hidesOnDeactivate = false` |
| Menu-bar and panel behaviour | One panel, a route stack with a top-anchored resize, Back as the only sub-route chrome, outside-click and second-click dismissal, Escape and `⌘W` hide | AppKit key-window handling in an inactive app, the status item's own menu, and menu-item mirroring |
| Permissions (TCC) | The three permission concepts, their copy keys, the two promptable ones, the poll-while-off rule, and the never-write-TCC rule | `AXIsProcessTrustedWithOptions`, `CGPreflightScreenCaptureAccess()`, `x-apple.systempreferences:` pane URLs, and the relaunch semantics |
| Icons | `IconName`, its meaning and its optical size (34 members); a shell substitutes its own set | SF Symbols, the macOS 14 availability test, and the template status-item symbol |
| Accessibility identifiers | `anton-cu.<screen>.<testid>` (`anton-cu.panel-dashboard.open-settings`): stable, ASCII, never localised, never derived from copy | The AX element each identifier resolves to, and its presence in the platform's accessibility tree |
| Focus order and route stack | Order and default focus per screen, Back as the only sub-route chrome, and the remembered back-destination rule (`UI-BEHAVIOUR.md` §2.6, §3) | The Tab-ring implementation, Full Keyboard Access behaviour, and AppKit's focus engine |
| Key equivalents | The command set and its scope: Escape, Return, Tab ring, arrow scrolling, Space, settings, close, quit | `⌘,`, `⌘W`, pass-through `⌘Q`, and chord routing while the app is inactive |
| Accessibility | Per-control label, value, hint and announcement text; focus order; the "absence is not a pass" rule | `NSAccessibility`, VoiceOver announcements, the six macOS audit types and their allowlists |
| Display clamping | The rules: anchor on the screen of record, `top = visibleFrame.maxY` with gap 0, 8 px side margin, vertical shrink before scroll, recompute on change | `NSScreen.visibleFrame`, `didChangeScreenParametersNotification`, menu-bar, Dock, notch and Stage Manager geometry |
| Materials and motion | The semantic roles (glass chrome, opaque content, 120–320 ms timings) and both gates (Reduce Motion, Reduce Transparency) | `.regularMaterial` / `.glassEffect`, `NSVisualEffectView`, and `NSPanel` shadow behaviour |
| String resources | The English key list, the deck and plural arguments | String Catalogs and `xcstringstool`; `en` is the only localization shipped in this project |

## 2. Rules that keep it portable

- **One name, one meaning.** A shell never renames an id, key, state token, action verb, admin op,
  error code or token name. A different name is a different contract.
- **Platform differences are data, not branches.** Where the rendered string differs — `⌘Q` vs
  `Ctrl+Q`, `System Settings` vs `Settings`, `menu bar` vs `system tray` — the deck carries a variant
  key (`.macos` / `.win`); where a concept does not exist, the control is absent, not reworded.
- **The wire is platform-neutral.** snake_case keys, tool names, result keys, error codes, admin op
  names and recorded filenames are frozen (RD-5A); a non-Apple shell maps a returned code to its own
  key and never renames the code.
- **Geometry ports as arithmetic.** Panel 420 / 560, max height 736, frozen 736 / 714 per route,
  preview 320 / 280 with a 4 px stack gap, HUD 319 × 42, 8 px visible-frame margin. A new shell
  reproduces the numbers with its own layout and screen API.
- **Semantics port, rendering does not.** Token names, icon meanings, state names and motion tokens
  are reusable; the material, symbol set and animation engine are the platform's.

The values a new shell copies without re-deriving them:

- Panel: 420 (dashboard) and 560 (wide) wide, 736 max; routes 01/04/05/09 open at 736, 02/08 at 714;
  the body is the only scroll container, and 02/08 never show an indicator.
- Floating surfaces: preview 320 × 278 primary and 280 × 210 paused, 16:10 canvas, 4 px stack gap,
  cap of three; HUD 319 × 42; onboarding card 430 × 367 and guide 430 × 246.
- Placement: top edge on the visible frame's top with no gap, 8 px side margin, previews 62 px below
  the menu bar and 30 px from the right edge, HUD 54 px above the bottom, all clamped.
- Chrome: header 62 px (78 with the back row), footer 44 px, radii `xs`–`xl` as tokenised.
- Motion: 120 / 140 / 180 / 240 / 280 / 320 ms, the standard curve, no springs; HUD and preview do
  not animate at all.

## 3. What a new shell implements itself

Each item is Mac-only in this shell and has a named authority; the portable half beside it is what
the shell must keep.

1. **Window and status affordance** — `UI-BEHAVIOUR.md` §2, `UI-GEOMETRY.md` §5. Rebuild the
   click-to-toggle panel and the top-anchored resize; keep the nine routes and the frozen heights.
2. **Permissions** — [`../ARCHITECTURE.md`](../ARCHITECTURE.md) RD-16 and
   [`../ANTON-CU-DESIGN-AND-FLOW.md`](../ANTON-CU-DESIGN-AND-FLOW.md) §4.5. Replace TCC panes and
   probes with the platform's permission model; keep the copy keys and the polling rule.
3. **Icons** — `UI-DESIGN-SYSTEM.md` §5. Substitute the icon set; keep `IconName`, meaning and size.
4. **Key equivalents** — `UI-BEHAVIOUR.md` §4. Rebind the chords; keep the command set and scope,
   including "no chord on a destructive action" and "quit is a menu path".
5. **Accessibility** — `UI-BEHAVIOUR.md` §6 and §9. Implement the platform's accessibility API, but
   keep every label, value, hint, announcement and the focus order verbatim.
6. **Display clamping** — `UI-GEOMETRY.md` §8. Use the platform's work-area API with the same
   arithmetic and the same recompute triggers.
7. **Materials and motion** — `UI-DESIGN-SYSTEM.md` §2 and §6. Provide an equivalent glass-or-opaque
   chrome and a reduced-motion path; the token durations and the 320 ms ceiling do not change.
8. **String resources** — `UI-LOCALISATION.md` §1, §7 and §9. Compile the same English key list into
   the platform's format; the deck stays the source of truth. English is the only locale shipped in
   this project; adding a language later is a catalog/resource change, and the picker appears when
   more than one localization exists.

## 4. Where the seam is marked

The Mac-only sections carry a one-line note; nothing was rewritten to make them platform-neutral.

| Document | Marked sections |
|---|---|
| [`UI-GEOMETRY.md`](UI-GEOMETRY.md) | §5 AppKit window configuration, §6 floating-window behaviour, §8 display clamping and notifications |
| [`UI-DESIGN-SYSTEM.md`](UI-DESIGN-SYSTEM.md) | Platform paragraph, §2 materials and system colours, §5 SF Symbols |
| [`UI-LOCALISATION.md`](UI-LOCALISATION.md) | Header note, §1 String Catalog (English ships; additional languages by table), §3 SwiftUI API rules, §9 future shells |
| [`UI-BEHAVIOUR.md`](UI-BEHAVIOUR.md) | Mac-only by construction: §2 panel and status item, §4 chords, §6 VoiceOver, §9 audit types |

`UI-BEHAVIOUR.md` is the interaction contract for this shell and is not split by seam; a future
shell takes its labels, values, hints, focus order and command set from it and implements them with
its own event and accessibility APIs.

## 5. How the seam is tested

- **Registry gate.** `node scripts/gen-ui-registry.mjs --check` proves the spec, the registry and the
  inventory agree; a shell that adds a control without a deck key fails it. The seam adds no second
  list.
- **Key gate.** `UI-LOCALISATION.md` §8 diffs the catalog against the deck; a platform catalog is
  judged the same way, key for key, and holds `en` in this project; a second localization adds a
  table without changing keys and shows the picker.
- **Geometry gate.** `node scripts/measure-mockups.mjs --check` holds the mockup numbers; a shell's
  implementation is checked against the frozen values in §2, not against its own measurements.
- **Seam audit.** Before a non-Apple shell ships, walk §1 row by row: every portable cell must match
  the owning document, and every Mac-only cell must have a named replacement.

## 6. Change process

- **Adding a portable item is a two-document change.** The owning document gets the value and this
  table gets the row (or names the existing row) in the same change; a row here never contradicts
  its owner.
- **Adding a Mac-only behaviour needs a marker.** New AppKit, TCC, symbol, chord, accessibility or
  screen API gets a one-line note in its section pointing here, so the seam stays legible.
- **Nothing is versioned per platform.** Ids, keys, ops and error codes are versioned by the wire and
  the deck, not by the shell; a Windows shell is a new renderer, not a new contract.
