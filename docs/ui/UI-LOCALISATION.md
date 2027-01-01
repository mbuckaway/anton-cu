# UI localisation — English ships now, additional languages by resource

**Status:** contract. **English (United States) is the only language shipped in this project.** The
localization mechanism must not assume one language: adding a language later is resource-only — a
`localizations` table for the same keys in the catalog plus the compiled `<locale>.lproj` — with no
Swift, key or deck change. French is likely first and out of scope; no French copy ships. The
language picker appears if and only if more than one localization is available; with English only it
is hidden. Every user-visible string is externalised behind a stable key so copy edits stay data
changes and the key set is testable.

This fixes the string scheme for the macOS shell: one development region, one String Catalog, stable
dotted keys from the copy deck, the API rules for keyed text, resource ownership, and the review
gates. It sits under [`README.md`](README.md)'s authority order;
[`../DESIGN.md`](../DESIGN.md) §6.6 freezes the rule that tool names, result keys, error codes and
filenames are never localised (RD-5A). [`UI-INVENTORY.md`](UI-INVENTORY.md) carries the `copyKey` per
control, and [`UI-COPY-DECK.md`](UI-COPY-DECK.md) is the frozen copy source of truth (§2).

The catalog format and tooling are Mac-only. The keys, values and plural arguments are portable,
and a future shell compiles the same English key list to its own format —
[`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md).

## 1. Decision

**This project ships only `en`.** The app ships exactly one localization, `en` (United States). Do
not add non-English copy now: no non-English catalog table, no non-English `.lproj`, no French
strings. The mechanism stays extensible: adding a language later adds its catalog table and
compiles `<locale>.lproj`; keys and deck are unchanged and no Swift or shell change is needed.

Available localizations are read from `Bundle.main.localizations` minus `Base`, deduplicated and
sorted. The `choose-language` control on Settings is visible iff that count is greater than 1; with
English only it is absent. Adding a language adds its catalog table, compiles `<locale>.lproj`, and
makes the picker appear automatically once more than one localization exists.

One development region, `en`. One string format, the **String Catalog** (`Localizable.xcstrings`),
plus `InfoPlist.xcstrings` if the app's `Info.plist` ever carries user-visible text. No `.strings`,
no `.stringsdict`, no committed `.lproj`: those are build products, and a checked-in one forks the
source of truth. The only compiled locale directory this project ships is `en.lproj`.

| Setting | Value | Why |
|---|---|---|
| Development region | `en` (`DEVELOPMENT_LANGUAGE = en`) | One source language; the catalog's `sourceLanguage` is `en`. |
| `SWIFT_EMIT_LOC_STRINGS` | `YES` | The Swift compiler extracts literals and interpolation, so catalog extraction sees the keys the source uses instead of a `genstrings` guess. |
| `LOCALIZATION_PREFERS_STRING_CATALOGS` | `YES` | Catalog extraction writes catalog-shaped tables, not legacy `.strings` tables. Xcode's default is `NO`; unset, the project slides back to `.strings`. |
| `LOCALIZATION_EXPORT_SUPPORTED` | `YES` (Xcode default) | Set explicitly so no target is excluded from catalog extraction by accident. |
| `CFBundleLocalizations` | **absent** | The `.lproj` directories compiled from the catalog tables are the available-localization list; listing languages in the plist duplicates that and drifts. |
| `CFBundleDevelopmentRegion` | `en` | The development region and the bundle fallback. |

`scripts/release-macos.sh` assembles `AntonCU.app` with a fixed `Info.plist` key list
([`../CI-AND-RELEASE.md`](../CI-AND-RELEASE.md) §5.2); that list gains `CFBundleDevelopmentRegion`
and never `CFBundleLocalizations`. A catalog holds the English keys and their English values with
plural variants and review comments in one diffable file
([String Catalogs](https://developer.apple.com/documentation/xcode/localizing-and-varying-text-with-a-string-catalog)).

`InfoPlist.xcstrings` appears only when the plist grows user-visible text — today it has none: the
bundle name is `AntonCU`, and TCC and the launch agent read the identifier, never a display name.
When it does, `xcstringstool compile` emits `Contents/Resources/en.lproj/InfoPlist.strings` alongside
the app catalog (and a matching `<locale>.lproj/InfoPlist.strings` for each later localization).

## 2. Key rules

A key is a stable name in dotted kebab form, `<namespace>.<segment>[.<segment>][.<variant>]`: ASCII,
lowercase, dot-separated, hyphen-separated inside a segment, matching the generator's pattern
`^[a-z0-9.-]+$` in [`../../scripts/gen-ui-registry.mjs`](../../scripts/gen-ui-registry.mjs). Real
keys: `panel.dashboard`, `panel.safari-mcp-status`,
`computer-apps.permission-input-monitoring`, `browser-bridge.state.not-installed`,
`preview.state.waiting`, `security.bridge-token`.

The nine screen namespaces are `panel`, `computer-apps`, `onboarding`, `browser-bridge`, `agents`,
`recording`, `preview`, `settings`, `security`, plus `common` for shared chrome and format copy
(`common.footer.version`, `common.date`). They follow the copy, not the route: screen 05 is route
`agent-connections` and its keys are `agents.*`. A key is never derived from an id.

1. **Never the English copy.** `Local only — nothing leaves this Mac` cannot be a key: the em dash,
   the spacing and the sentence are the value, not the lookup handle.
2. **Never an accessibility identifier or test id.** `anton-cu.panel-dashboard.open-settings`
   identifies a control for VoiceOver and snapshots; a copy key identifies a string. One control may
   own several keys; one key may be shown by several controls.
3. **Never a wire value.** No key may be a tool name, result key, error code, state token or path.
   `list_apps`, `stale_window`, `mcp.safari.set` and `/usr/bin/safaridriver --enable` are data
   (RD-5A); they appear inside a sentence only as arguments.
4. **One control, one key.** A control's `copyKey` in
   [`../ui-control-registry.json`](../ui-control-registry.json) is the key the deck defines
   (`browser-bridge.state.not-installed`), and that control's state variants live in that key's value.
   The deck's coverage check is a substring check, so a new key only has to appear in the deck.
5. **A key outlives its English, and holds one sentence.** Rewording a value never changes a key;
   retiring one is a deck change. No key holds two sentences, and no sentence is assembled from two
   keys — the key owns the whole sentence and its arguments.

**The copy deck is the source of truth.** It is frozen with this contract and lists every key with its
English value, where it renders, and its interpolation; the catalog is generated from the deck's Key
column, never hand-edited in Xcode. `node scripts/gen-ui-registry.mjs --check` names the key when a
control's `copyKey` has no deck row, so adding a control is a two-file change: the spec, then the
deck.

**Current key set (2027-01-01).** The deck and the generated catalog hold **312 keys** — the
`CopyKeys.all` count is 312 after the Anton identity revision (it removes the five menu-bar-icon
keys, the three Proposal keys `settings.proposal.tag`, `settings.proposal.note` and
`security.proposal.note`, and adds `onboarding.guide.screen-recording`, leaving 312 from the
zero-FDA Safari setup revision's 319). History: the permission guide had added five `03` keys
(`onboarding.guide.done`, `onboarding.guide.choose-app`, `onboarding.guide.screen-recording.hint`,
`onboarding.guide.screen-recording.on`, `onboarding.guide.screen-recording.waiting`) and their
variants; the deck's Key column remains the single source and every new guide key uses the
`onboarding.` namespace, while the Safari setup keys use the `panel.`, `computer-apps.`,
`browser-bridge.` and `error.` namespaces. English only; the catalog contains only `en`, and Gate L1
diffs the deck keys against the catalog keys with an empty diff.

## 3. API rules

SwiftUI decides between a *key* and *verbatim text* by type, not by the value of the string. These
API rules are SwiftUI/Foundation and Mac-only; the rule they enforce — a key resolves, a `String`
renders verbatim — is what ports to another shell.

| Position | Type | Behaviour |
|---|---|---|
| `Text("panel.dashboard")` | `LocalizedStringKey` ([docs](https://developer.apple.com/documentation/swiftui/localizedstringkey)) | Looked up in the catalog. The only way a literal should reach `Text`. |
| `Text(someString)`, `someString: String` | `StringProtocol` overload | Rendered verbatim: a model, service or computed string never resolves. |
| `Text(verbatim: someString)` | explicit | Intended verbatim — user data, paths, ids, version numbers ([docs](https://developer.apple.com/documentation/swiftui/text/init(verbatim:))). |
| `Text(LocalizedStringResource(…))` | `LocalizedStringResource` ([docs](https://developer.apple.com/documentation/foundation/localizedstringresource)) | Keyed lookup with arguments; the resource carries the key. |
| `String(localized: "key", defaultValue: …)` | non-view code | Keyed lookup returning a `String` ([docs](https://developer.apple.com/documentation/swift/string/init(localized:table:bundle:locale:comment:))). |

- **Model-sourced text is a resource, not a `String`.** A view model returning
  `"Safari — \(title)"` has already lost the key. It returns a `LocalizedStringResource`, or a key
  plus arguments the view turns into one:

  ```swift
  // view: the key is decided where the copy is, not where the value is
  Text(LocalizedStringResource("preview.window", defaultValue: "Safari — \(title)"))
  // non-view code: the same key, resolved to a String
  String(localized: "preview.window", defaultValue: "Safari — \(title)")
  ```

- **`LocalizedStringKey(variable)` and `NSLocalizedString` are both review flags.**
  `LocalizedStringKey(variable)` compiles but defeats the type rule, so it is allowed only when the
  variable is one of a closed set of key constants declared next to the deck. `NSLocalizedString`
  bypasses the SwiftUI key path and is invisible to compiler extraction
  ([when to use which](https://developer.apple.com/documentation/xcode/adding-support-for-languages-and-regions)).
- **Every keyed call carries a comment.** `comment:` takes the deck's *Where it renders* column
  verbatim; it documents the context for review in the catalog.

## 4. Plurals, inflection and formatting

**English first.** English has two plural categories, `one` and `other`; this project ships only
those English categories. A later locale adds its own plural categories in its own catalog table
for the same keys, with keys and arguments unchanged.

**Plurals.** One key per count phrase, and the variations live in the catalog. The deck reserves
`agents.count` for the first count surface; set **Vary by Plural** on that key. The specifier follows
the deck's rules (`%lld` for a count, `%@` for one string argument, `%1$@`/`%2$lld` positional when
two arguments appear):

```json
"agents.count": {
  "comment": "Deck §7: reserved count copy; the zero case is the empty state.",
  "localizations": { "en": { "variations": { "plural": {
    "one": { "stringUnit": { "state": "translated", "value": "%lld agent detected" } },
    "other": { "stringUnit": { "state": "translated", "value": "%lld agents detected" } } } } } }
}
```

`xcstringstool compile` turns that entry into the `.stringsdict` the runtime reads. An entry with only
`other` compiles and is wrong. Never branch on `count == 1` in Swift: the catalog supplies the `one`
and `other` forms, and zero is the empty state (`agents.empty.title`), not a plural row.

**Inflection.** Where a noun must agree with a number or gender, use automatic grammar agreement —
bracket the phrase and attach the `inflect: true` attribute (`^[\(count) agent]` immediately followed
by `(inflect: true)`) — rather than building the sentence in code. The markup belongs to the English
value (the `defaultValue:` when the key is explicit), and the catalog marks the string for
inflection. A later locale supplies its own inflection in its own table.

**Formatting is not concatenation.**

- Elapsed time is `mm:ss`, formatted, not assembled:
  `Duration.seconds(elapsed).formatted(.time(pattern: .minuteSecond(padMinuteToLength: 2)))` gives
  `04:12`, and the 30-minute limit caps it, so no hour form exists. The `recording-timer` control
  renders that string verbatim through the deck's `recording.timer` (`%@`)
  ([Duration.TimeFormatStyle](https://developer.apple.com/documentation/swift/duration/timeformatstyle)).
- Counts, sizes, percentages, byte totals and dates use `formatted()` styles (`Int`, `ByteCount`,
  `Date`, `Duration`), not `String(format:)`.
- **Version strings are not localised.** The deck's `v%@` keeps the `v` as copy and passes the bundle
  version as an argument; the digits never enter the catalog.

## 5. Never localise

These are data. They may appear in a catalog entry only as an argument, placed with a specifier
rather than contained as text.

| Class | Examples | Source |
|---|---|---|
| Control ids and test ids | `panel-dashboard`, `toggle-safari-mcp` | the spec / registry |
| Accessibility identifiers | `anton-cu.panel-dashboard.open-settings` | [`UI-CONTRACT.md`](../UI-CONTRACT.md) §2 |
| Wire keys and tool names | `list_apps`, `window_id`, `screenshot_id`, `ok` | RD-5A; [`../DESIGN.md`](../DESIGN.md) §3 |
| Error codes | `stale_window`, `invalid_request`, `bad args: …` | [`../DESIGN.md`](../DESIGN.md) §7 |
| Protocol and env names | `ANTON-CU-UDS-1`, `ANTON_CU_DATA_DIR` | [`../ARCHITECTURE.md`](../ARCHITECTURE.md) |
| Paths, executables, commands | `/usr/bin/safaridriver`, `/usr/bin/safaridriver --enable`, `~/Library/Application Support/AntonCU`, `~/.kimi-code/mcp.json` | UI-CONTRACT §5.6 |
| Third-party product names | Safari, Chrome, Edge, GitHub, Claude Code, Codex, Gemini, Kimi Code | detection adapters |
| Agent-supplied text | app names, window titles, file names, page titles | the service, as `String` |

The last row is what breaks layouts: a window title can be 60 characters and contain arbitrary
characters. Model text renders with `Text(verbatim:)` and is never spliced into a keyed sentence
with `+`; where a sentence must name a target, the name is an argument to the key that owns the
sentence (`preview.window` = `Safari — %@`). The deck's §8 list is the authority for this table.

## 6. Resource ownership and layout

The catalog lives with the app, and only with the app. Presentation code in the local `ShellKit`
package names copy but never owns it.

```text
apps/AntonCU/
  Package.swift                       defaultLocalization: "en"; .process("Resources")
  Sources/AntonCU/
    App.swift  StatusItem.swift  Panel/  Onboarding/  Preview/
    Resources/
      Assets.xcassets
      Localizable.xcstrings           ← the only string catalog in the repository (ships `en`)
  Packages/ShellKit/
    Package.swift                     no resources: — ShellKit ships no catalog
    Sources/ShellKit/                 view models, key constants, LocalizedStringResource builders
```

- **`ShellKit` returns keys and resources, never resolved text.** A `LocalizedStringResource` built
  with the default `bundle:` resolves against the main bundle, and so does `String(localized:)`
  without a bundle — which is why the package can name copy the app owns.
- **Compilation and assembly.** `swift build` compiles each catalog table to
  `AntonCU_AntonCU.bundle/Contents/Resources/<locale>.lproj/Localizable.strings`, with plural entries
  in a sibling `.stringsdict` (verified locally with Swift 6.4); this project ships only `en`, so
  that is `en.lproj/Localizable.strings`. SwiftPM names the bundle `<package>_<target>`.
  `Bundle.module` looks for that bundle under `Bundle.main.resourceURL`, i.e.
  `AntonCU.app/Contents/Resources/`, so `scripts/release-macos.sh --assemble-only` must copy it
  there: a missing copy traps on the first string lookup rather than rendering an empty label, and
  assembly asserts the bundle, an `en.lproj/Localizable.strings` inside it (the project ships only
  `en.lproj`), and that every `.lproj` present matches a catalog table.
- **The bundle that owns the catalog is the app's.** `Bundle.module` is synthesised only in a target
  that declares resources. `ShellKit` declares none (§ above) and neither does the `AntonCUTests`
  target, so neither has a `Bundle.module` accessor; code and tests resolve the app bundle instead —
  `Bundle.main` in the hosted test, `Bundle(for:)` if the suite ever moves out of the host. §8's
  runtime gate is written that way.
- **The catalog is in the app.** `apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings` and
  the `Packages/ShellKit` layout landed with RE6 (2026-12-19), and the `en` localization ships with
  it ([`../epic-task-sheets/RE6-menu-bar-app.md`](../epic-task-sheets/RE6-menu-bar-app.md)). A route's
  copy is added to the catalog; it never adds a temporary `.strings`.

## 7. Language scope, picker and adding a language

This project ships only `en`: no French copy and no non-English catalog table. Copy changes are
made in one place: edit the deck's English value, update the matching catalog entry, then the view.
The catalog's `en` table is the only table shipped in this project.

- **Available localizations.** `Bundle.main.localizations` minus `Base`, deduplicated and sorted.
- **Picker visibility.** `choose-language` on Settings is visible iff that count is greater than 1;
  with English only it is absent — not rendered, not disabled.
- **Options.** Each available localization is shown by its autonym (its own language name).
- **Stored preference.** The saved code is validated against the available list; if absent or not
  available, use the system preferred language when it is available, otherwise `en`.
- **Persistence.** The shell persists the choice in `UserDefaults` under key `language` (BCP-47
  `String`) and applies it immediately.
- **Action and control.** The picker action is `host:set-language`; the registered control is
  `choose-language` with copy key `settings.language`.
- **Adding a language.** Add a `localizations` table for the same keys in `Localizable.xcstrings`
  and compile `<locale>.lproj`; keys, deck, Swift and shell are unchanged, and the picker appears
  automatically when more than one localization is available. French is likely first; out of scope.
- Do not add a `CFBundleLocalizations` list; the compiled `.lproj` directories are the available
  list.
- Do not ship non-English copy in this project. Non-English text in shipped copy is a defect.

## 8. Review and test

Three checks run before review: Gate L0 guards release locale scope and picker visibility, and
Gates L1 and L2 are the pass/fail catalog gates.

**Gate L0 — release locale scope and picker visibility.** This release ships `en` and no
non-English catalog tables are in scope; the catalog's `localizations` objects contain only `en`;
the app bundle contains only `en.lproj` and has no `CFBundleLocalizations`; no `.lproj` other than
`en.lproj` is present. Test the picker with an injected available-localization list: one
localization (`en`) hides the picker, and two (`en` plus a test code such as `fr`) shows it — no
French resources are needed for the test. A later approved language adds its catalog table and
`<locale>.lproj` and updates the release-scope assertion while keeping the picker tests.

**Gate L1 — static: the catalog's keys equal the deck's keys.** `xcrun xcstringstool print` emits the
catalog's keys, one per line (312 on both sides at 2027-01-01). The extraction covers every deck key
table (its keys contain a dot) plus
the §6 `error.*` keys and excludes the §6 wire-code column. Diff the two key lists, both `LC_ALL=C sort -u`;
an empty diff is the pass, and every output line is a key to add or delete:

```sh
mkdir -p build
{ grep -oE '^\| `[a-z0-9.-]+`' docs/ui/UI-COPY-DECK.md | tr -d '|` ' | grep '\.' ; grep -oE '`error\.[a-z0-9_-]+`' docs/ui/UI-COPY-DECK.md | tr -d '`' ; } | LC_ALL=C sort -u > build/deck-keys.txt
xcrun xcstringstool print apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings | LC_ALL=C sort -u > build/catalog-keys.txt
diff -u build/deck-keys.txt build/catalog-keys.txt
```

**Gate L2 — runtime: every deck key resolves.** The owning target is `AntonCUTests`
(`apps/AntonCU/Tests/AntonCUTests/LocalisationTests.swift`), hosted by `AntonCU` through
`TEST_HOST`. The test walks the deck's keys (`CopyKeys.all`, the constants `ShellKit` declares) and
asserts each resolves against the app bundle through a sentinel a real value can never equal, so a
missing key is a test failure rather than a label that quietly shows its own key. It resolves
`Bundle.main` — the host app's bundle — because the catalog is the app target's resource:
`Bundle.module` does not exist in `AntonCUTests` or in `ShellKit`, neither declaring resources, and
must not appear in a test.

```swift
func testEveryDeckKeyResolves() throws {
    let bundle = Bundle.main   // AntonCUTests is hosted by AntonCU (TEST_HOST)
    let sentinel = "\u{0}MISSING"
    for key in CopyKeys.all {
        let v = bundle.localizedString(forKey: key, value: sentinel, table: nil)
        XCTAssertNotEqual(v, sentinel, "missing catalog key: \(key)")
        XCTAssertFalse(v.isEmpty || v == key, "unusable value: \(key)")
    }
}
```

If the suite is ever moved out of the app host, use `Bundle(for: CopyKeysProbe.self)` with the probe
declared in the `AntonCU` target — still the bundle the app resolves, never `Bundle.module`.

**Visual — nothing overflows.** Panel geometry is fixed and measured. The longest English deck
strings are checked at the frozen sizes: every label wraps, truncates by design or grows, nothing
clips its hit target, and no label carries a fixed `.frame(width:)` or a `lineLimit` the design does
not require.

**English copy changes go through the deck first.** Edit `UI-COPY-DECK.md`, then the catalog entry,
then the view; an untracked copy change fails review.

## 9. When the Windows and Linux shells arrive

A future shell keeps the same keys and deck and replaces only the format and the tooling: WinUI
compiles the key list to `.resx`, GTK/Qt to `.po`, one table per language, with that platform's
plural machinery for the two English categories. Where the rendered string differs, the deck
carries a platform variant key (`.macos` / `.win`), not a branch in a view; where a concept does
not exist (a platform's permission prompt, e.g. macOS Accessibility), the control is absent, not reworded. English remains the only
localization shipped in this project on every platform; adding a language later adds its catalog
table and the picker appears automatically when more than one localization is available. The
service never localises on any platform: tool names, result keys and error codes are English by
contract (RD-5A), and the accessibility id `anton-cu.<screen>.<testid>` is unchanged.

This section is a note, not a format design: no Windows or Linux catalog exists yet, and no key is
renamed. The full portable/Mac-only split is [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md).
