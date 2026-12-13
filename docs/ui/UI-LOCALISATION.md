# UI localisation

**Status:** contract. **English-only in v1; every user-visible string is externalised** so a second
language is a resource change, not a code change.

This fixes the localisation scheme for the macOS shell: one development region, String Catalogs only,
stable dotted keys from the copy deck, the API rules that keep model text localisable, resource
ownership, the XLIFF round trip, and the review gates. It sits under
[`UI-CONTRACT.md`](../UI-CONTRACT.md) §2 of [`README.md`](README.md)'s authority order;
[`../DESIGN.md`](../DESIGN.md) §6.6 freezes the rule that tool names, result keys, error codes and
filenames are never translated (RD-5A). [`UI-INVENTORY.md`](UI-INVENTORY.md) carries the `copyKey` per
control, and [`UI-COPY-DECK.md`](UI-COPY-DECK.md) is the frozen copy source of truth (§2).

The catalog format and the Xcode export tooling are Mac-only. The keys, values, plural arguments and
the deck are portable, and a future shell compiles the same key list to its own format —
[`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md).

## 1. Decision

One development region, `en`. One string format, the **String Catalog** (`Localizable.xcstrings`),
plus `InfoPlist.xcstrings` if the app's `Info.plist` ever carries user-visible text. No `.strings`,
no `.stringsdict`, no committed `.lproj`: those are build products, and a checked-in one forks the
source of truth.

| Setting | Value | Why |
|---|---|---|
| Development region | `en` (`DEVELOPMENT_LANGUAGE = en`) | One source language; the catalog's `sourceLanguage` is `en`. |
| `SWIFT_EMIT_LOC_STRINGS` | `YES` | The Swift compiler extracts literals and interpolation, so export sees the keys the source uses instead of a `genstrings` guess. |
| `LOCALIZATION_PREFERS_STRING_CATALOGS` | `YES` | Export writes catalog-shaped tables, not legacy `.strings` tables. Xcode's default is `NO`; unset, the project slides back to `.strings`. |
| `LOCALIZATION_EXPORT_SUPPORTED` | `YES` (Xcode default) | Set explicitly so no target is excluded from export by accident. |
| `CFBundleLocalizations` | **absent** | Available localisations are the `.lproj` directories in `Contents/Resources`; listing languages in the plist duplicates that and drifts. |
| `CFBundleDevelopmentRegion` | `en` | The fallback for a bundle with no localised resource. |

`scripts/release-macos.sh` assembles `AntonCU.app` with a fixed `Info.plist` key list
([`../CI-AND-RELEASE.md`](../CI-AND-RELEASE.md) §5.2); that list gains `CFBundleDevelopmentRegion`
and never `CFBundleLocalizations`. A catalog holds every language, plural variant and translator
comment in one diffable file and exports to XLIFF as a supported path
([String Catalogs](https://developer.apple.com/documentation/xcode/localization)).

`InfoPlist.xcstrings` appears only when the plist grows localisable text — today it has none: the
bundle name is `AntonCU`, and TCC and the launch agent read the identifier, never a display name.
When it does, `xcstringstool compile` emits `Contents/Resources/en.lproj/InfoPlist.strings` alongside
the app catalog.

## 2. Key rules

A key is a stable, locale-independent name in dotted kebab form,
`<namespace>.<segment>[.<segment>][.<variant>]`: ASCII, lowercase, dot-separated, hyphen-separated
inside a segment, matching the generator's pattern `^[a-z0-9.-]+$` in
[`../../scripts/gen-ui-registry.mjs`](../../scripts/gen-ui-registry.mjs). Real keys:
`panel.dashboard`, `panel.safari-mcp-status`, `computer-apps.permission-full-disk-access`,
`browser-bridge.state.not-installed`, `preview.state.waiting`, `security.bridge-token`.

The nine screen namespaces are `panel`, `computer-apps`, `onboarding`, `browser-bridge`, `agents`,
`recording`, `preview`, `settings`, `security`, plus `common` for shared chrome and format copy
(`common.footer.version`, `common.date`). They follow the copy, not the route: screen 05 is route
`agent-connections` and its keys are `agents.*`. A key is never derived from an id.

1. **Never the English copy.** `Local only — nothing leaves this Mac` cannot be a key: the em dash,
   the spacing and the sentence are translation input, and editing them orphans every translation.
   The key is `panel.security-line`; the sentence is its value.
2. **Never an accessibility identifier or test id.** `anton-cu.panel-dashboard.open-settings`
   identifies a control for VoiceOver and snapshots; a copy key identifies a string. One control may
   own several keys; one key may be shown by several controls.
3. **Never a wire value.** No key may be a tool name, result key, error code, state token or path.
   `list_apps`, `webdriver_plist_denied`, `AllowRemoteAutomation` and `~/Library/WebDriver` are data
   (RD-5A); they appear inside a sentence only as arguments.
4. **One control, one key.** A control's `copyKey` in
   [`../ui-control-registry.json`](../ui-control-registry.json) is the key the deck defines
   (`browser-bridge.state.not-installed`), and that control's state variants live in that key's value.
   The deck's coverage check is a substring check, so a new key only has to appear in the deck.
5. **A key outlives its English, and holds one sentence.** Rewording a value never changes a key;
   retiring one is a deck change plus a translation loss. No key holds two sentences, and no sentence
   is assembled from two keys — word order is a translation decision, not a layout decision.

**The copy deck is the source of truth.** It is frozen with this contract and lists every key with its
English value, where it renders, and its interpolation; the catalog is generated from it, never
hand-edited in Xcode. `node scripts/gen-ui-registry.mjs --check` names the key when a control's
`copyKey` has no deck row, so adding a control is a two-file change: the spec, then the deck.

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
  verbatim; it reaches the translator as an XLIFF `<note>` and decides whether "Open" reads as a verb
  or an adjective.

## 4. Plurals, inflection and formatting

**Plurals.** One key per count phrase, and the variations live in the catalog. The deck reserves
`agents.count` for the first count surface; set **Vary by Plural** on that key. The specifier follows
the deck's rules (`%lld` for a count, `%@` for one string argument, `%1$@`/`%2$lld` positional when
two arguments may reorder):

```json
"agents.count": {
  "comment": "Deck §7: reserved count copy; the zero case is the empty state.",
  "localizations": { "en": { "variations": { "plural": {
    "one": { "stringUnit": { "state": "translated", "value": "%lld agent detected" } },
    "other": { "stringUnit": { "state": "translated", "value": "%lld agents detected" } } } } } }
}
```

`xcstringstool compile` turns that entry into the `.stringsdict` the runtime reads. An entry with only
`other` compiles and is wrong, and a language whose rules need `few`/`many` (Polish, Russian, Arabic)
adds those categories on import. Never branch on `count == 1` in Swift: English has two categories,
and zero is the empty state (`agents.empty.title`), not a plural row.

**Inflection.** Where a noun must agree with a number or gender, use automatic grammar agreement —
bracket the phrase and attach the `inflect: true` attribute (`^[\(count) agent]` immediately followed
by `(inflect: true)`) — rather than building the sentence in code. The markup belongs to the English
value (the `defaultValue:` when the key is explicit), and the catalog marks the string for
inflection. Check it in the pseudo-localisation pass (§8).

**Formatting is not concatenation.**

- Elapsed time is `mm:ss`, formatted, not assembled:
  `Duration.seconds(elapsed).formatted(.time(pattern: .minuteSecond(padMinuteToLength: 2)))` gives
  `04:12`, and the 30-minute limit caps it, so no hour form exists. The `recording-timer` control
  renders that string verbatim through the deck's `recording.timer` (`%@`)
  ([Duration.TimeFormatStyle](https://developer.apple.com/documentation/swift/duration/timeformatstyle)).
- Counts, sizes, percentages, byte totals and dates use `formatted()` styles (`Int`, `ByteCount`,
  `Date`, `Duration`), not `String(format:)`, which fixes separators and digit order to the source
  language.
- **Version strings are not localised.** The deck's `v%@` keeps the `v` as copy and passes the bundle
  version as an argument; the digits never change with the locale and never enter the catalog.

## 5. Never localise

These are data. They may appear in a catalog entry only as an argument, placed with a specifier
rather than contained as text.

| Class | Examples | Source |
|---|---|---|
| Control ids and test ids | `panel-dashboard`, `toggle-safari-mcp` | the spec / registry |
| Accessibility identifiers | `anton-cu.panel-dashboard.open-settings` | [`UI-CONTRACT.md`](../UI-CONTRACT.md) §2 |
| Wire keys and tool names | `list_apps`, `window_id`, `screenshot_id`, `ok` | RD-5A; [`../DESIGN.md`](../DESIGN.md) §3 |
| Error codes | `webdriver_plist_denied`, `stale_window`, `bad args: …` | [`../DESIGN.md`](../DESIGN.md) §7 |
| Protocol and env names | `ANTON-CU-UDS-1`, `ANTON_CU_DATA_DIR` | [`../ARCHITECTURE.md`](../ARCHITECTURE.md) |
| Paths, executables, plist keys | `/usr/bin/safaridriver`, `~/Library/WebDriver`, `~/Library/Application Support/AntonCU`, `AllowRemoteAutomation` | UI-CONTRACT §5.5 |
| Third-party product names | Safari, Chrome, Edge, GitHub, Claude Code, Codex, Gemini, Kimi Code | detection adapters |
| Agent-supplied text | app names, window titles, file names, page titles | the service, as `String` |

The last row is what breaks layouts: a window title can be 60 characters and mixed-script. Model text
renders with `Text(verbatim:)` and is never spliced into a keyed sentence with `+`; where a sentence
must name a target, the name is an argument to the key that owns the sentence
(`preview.window` = `Safari — %@`). The deck's §8 list is the authority for this table.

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
      Localizable.xcstrings           ← the only string catalog in the repository
  Packages/ShellKit/
    Package.swift                     no resources: — ShellKit ships no catalog
    Sources/ShellKit/                 view models, key constants, LocalizedStringResource builders
```

- **`ShellKit` returns keys and resources, never translated text.** A `LocalizedStringResource` built
  with the default `bundle:` resolves against the main bundle, and so does `String(localized:)`
  without a bundle — which is why the package can name copy the app owns.
- **Compilation and assembly.** `swift build` compiles the catalog to
  `AntonCU_AntonCU.bundle/Contents/Resources/en.lproj/Localizable.strings`, with plural entries in a
  sibling `.stringsdict` (verified locally with Swift 6.4); SwiftPM names the bundle
  `<package>_<target>`. `Bundle.module` looks for that bundle under `Bundle.main.resourceURL`,
  i.e. `AntonCU.app/Contents/Resources/`, so `scripts/release-macos.sh --assemble-only` must copy it
  there: a missing copy traps on the first string lookup rather than rendering an empty label, and
  assembly asserts the bundle and an `en.lproj/Localizable.strings` inside it.
- **The bundle that owns the catalog is the app's.** `Bundle.module` is synthesised only in a target
  that declares resources. `ShellKit` declares none (§ above) and neither does the `AntonCUTests`
  target, so neither has a `Bundle.module` accessor; code and tests resolve the app bundle instead —
  `Bundle.main` in the hosted test, `Bundle(for:)` if the suite ever moves out of the host. §8's
  runtime gate is written that way.
- **No catalog exists yet.** `apps/AntonCU` and `ShellKit` are still plan; the catalog and its first
  keys land with the RE6 shell tasks that render the nine routes
  ([`../epic-task-sheets/RE6-menu-bar-app.md`](../epic-task-sheets/RE6-menu-bar-app.md)). The first PR
  that renders a route adds its keys to the catalog; it does not add a temporary `.strings`.

## 7. Export and import

Export is a translation hand-off, not a build step: it produces an **Xcode Localization Catalog**
(`.xcloc`, one per language and region) whose `Localized Contents/` holds an **XLIFF 1.2** file
([exporting](https://developer.apple.com/documentation/xcode/exporting-localizations)). The shipping
build is SwiftPM, so export runs against a thin tooling-only project
(`apps/AntonCU/Localization.xcodeproj`, created with the first translated language, no build
products) that references the package and carries §1's settings. Xcode's path is
**Product ▸ Export Localizations…**:

```sh
# Product ▸ Export Localizations…
xcodebuild -exportLocalizations -project apps/AntonCU/Localization.xcodeproj \
  -localizationPath build/localizations -defaultLanguage en -exportLanguage de

# Product ▸ Import Localizations…, after the translator returns the folder
xcodebuild -importLocalizations -project apps/AntonCU/Localization.xcodeproj \
  -localizationPath build/localizations/de.xcloc
```

`-exportLanguage` repeats per target language; `-includeScreenshots` adds UI-test screenshots to
`Notes/`.

| Item in the `.xcloc` | Contents | Owner |
|---|---|---|
| `contents.json` | development region, locale, tool and catalog version | Xcode |
| `Localized Contents/<lang>.xliff` | one `<trans-unit>` per key with `<source>`, `<note>` and, on return, `<target>` | translator |
| `Notes/` | our translator brief: the deck's *Where it renders* column, screenshots of the affected panel state | us |
| `Source Contents/` | the source catalog and assets, for reference | Xcode |

Round-trip rules:

- **One catalog per language per hand-off, never merged.** Two returned folders imported together let
  a second importer win silently, and the first translator's work disappears; the keys and `<note>`
  are read-only for the translator, because a changed `id` imports as a new key and orphans the
  translation.
- **The catalog is committed; the `.xcloc` folders are not.** `build/localizations/` stays out of git,
  and the export is reproducible from the catalog and the deck. Import, review that diff, commit: it
  is the only place a changed English value sits next to its existing translations.
- **No translation ships in v1.** Export is exercised against `en` alone to prove the XLIFF is
  complete; the pipeline exists so the second language is a data change.

## 8. Review and test

Two gates are pass/fail, and both run before review.

**Gate L1 — static: the catalog's keys equal the deck's keys.** `xcstringstool print` emits the
catalog's keys, one per line. Diff that against the deck's Key column, both `LC_ALL=C sort -u`; an
empty diff is the pass, and every output line is a key to add or delete:

```sh
mkdir -p build
grep -oE '^\| `[a-z0-9.-]+`' docs/ui/UI-COPY-DECK.md | tr -d '|` ' | LC_ALL=C sort -u > build/deck-keys.txt
xcstringstool print apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings \
  | LC_ALL=C sort -u > build/catalog-keys.txt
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

**Visual — nothing overflows, nothing is hard-coded to a side.**

- **Pseudo-localisation pass, and the long-string check.** Run the shell with the scheme's *Double
  Length Pseudolanguage*, or at runtime with `-NSDoubleLocalizedStrings YES` (verified: values render
  doubled). Panel geometry is fixed and measured, so a doubled string is the real layout test: every
  label wraps, truncates by design or grows, nothing clips its hit target, and no label carries a
  fixed `.frame(width:)` or a `lineLimit` the design does not require. The *Accented Pseudolanguage*
  catches copy baked into an image or a `Text(verbatim:)` that should have been keyed.
- **RTL is out of scope for v1**, but do not foreclose it: use `leading`/`trailing` and `Text`
  alignment, never `.left`/`.right`, `NSTextAlignment.left` or a mirrored `offset(x:)`.
- **English copy changes go through the deck first.** Edit `UI-COPY-DECK.md`, then the catalog entry,
  then the view; an untracked English change invalidates every earlier export and fails review.

## 9. When the Windows and Linux shells arrive

A future shell keeps the keys and the deck and replaces only the format and the tooling: WinUI
compiles the same key list to `.resx`, GTK/Qt to `.po`, one file per language per platform, with that
platform's plural machinery (ICU categories, `QuantityString`). Where the rendered string differs,
the deck carries a platform variant key (`.macos` / `.win`), not a branch in a view; where a concept
does not exist (Full Disk Access), the control is absent, not mistranslated. The service never
localises on any platform: tool names, result keys and error codes are English by contract (RD-5A),
and the accessibility id `anton-cu.<screen>.<testid>` is unchanged.

This section is a note, not a format design: no Windows or Linux catalog exists yet, and no key is
renamed. The full portable/Mac-only split is [`UI-PLATFORM-SEAM.md`](UI-PLATFORM-SEAM.md).
