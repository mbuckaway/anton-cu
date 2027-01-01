# Mockups → Mac app runbook

How to take a frozen mockup set and turn it into a signed, notarized macOS app with a Rust service
and a SwiftUI shell. This is the process companion to [`../ui/README.md`](../ui/README.md) (the UI
build contract) and [`../CI-AND-RELEASE.md`](../CI-AND-RELEASE.md) (the specified merge gate and
release pipeline). It records the order that works, the artifacts each phase produces, the gates,
and the failure modes that cost the previous UI program the most time.

Scope: macOS first. Windows and Linux shells are future work; the portable seam is the service
protocol and the frozen ids/copy keys, not the AppKit code.

> **Landed state.** `apps/AntonCU` (the XcodeGen app target plus the `ShellKit` Swift package) and
> the root Cargo workspace exist. `apps/AntonCU/project.yml` is the project source;
> `.github/workflows/release.yml` `build-sign` uses the pinned XcodeGen 2.49.1 archive path
> (`xcodegen generate` + unsigned `xcodebuild archive` + `ditto` to `dist/AntonCU.app`, then
> inside-out signing), and the PR merge gate (`ci.yml` `swift`/`gate`) uses SwiftPM (`swift build`
> and the two `swift test` runs) and never calls the release assembler. The shell host is
> `NSStatusItem` + `NSPanel` (`PanelHostController`) showing the Anton mark, with floating
> onboarding-card/guide-panel/HUD/preview surfaces; the rebuilt screens use `DesignSystem/` components.
> The visual conformance gate is own-code capture (`WindowCapture.swift` via `scripts/capture-app.sh`)
> plus the comparator (`scripts/compare-ui-captures.swift`), driven by `scripts/visual-conformance.sh`
> (local/epic gate, not CI; latest live run 14 PASS / 6 REVIEW, overall PASS). `CI-AND-RELEASE.md`
> §4 and §5 are the live contract; `O-14` is closed by the XcodeGen archive path.

## 0. What "done" means

A screen is done when all of these are true, in this order:

1. Its controls and states exist in `mockups/src/screens/control-spec.json` and the mockup renders the
   same `data-testid`.
2. `node scripts/gen-ui-registry.mjs --check` passes; `docs/ui/UI-INVENTORY.md` has the row.
3. The Swift view renders every inventory control with the frozen `anton-cu.<screen>.<testid>`
   identifier, the documented role, and the copy from `docs/ui/UI-COPY-DECK.md`.
4. A snapshot test asserts the inventory for that screen; a capture is compared with the mockup and
   the verdict is recorded.
5. `bash scripts/capture-mockups.sh` and
   `node scripts/measure-mockups.mjs --check` are green locally, and every copy key the screen renders
   resolves at runtime (Gate L2). Geometry and capture are epic gates, not merge-gate steps (§5),
   and both need the host tool `playwright-cli`; an absent tool leaves this item
   `OPEN: geometry-check-unavailable`, not green (Phase 9).

A screen with no capture is **pending**, never "pass". A snapshot records what was built, not what
was approved; the capture ↔ mockup comparison is the only gate that catches presentation drift.

## 1. Read the sources first

| Concern | Source |
|---|---|
| Controls, roles, states, actions, copy keys | [`../ui/UI-INVENTORY.md`](../ui/UI-INVENTORY.md) (generated) |
| Service ops and shell state | [`../ui/UI-DATA-MAP.md`](../ui/UI-DATA-MAP.md) |
| Colour, type, icons, motion | [`../ui/UI-DESIGN-SYSTEM.md`](../ui/UI-DESIGN-SYSTEM.md) |
| Focus, keyboard, VoiceOver | [`../ui/UI-BEHAVIOUR.md`](../ui/UI-BEHAVIOUR.md) |
| Strings | [`../ui/UI-COPY-DECK.md`](../ui/UI-COPY-DECK.md) |
| Geometry | [`../ui/UI-GEOMETRY.md`](../ui/UI-GEOMETRY.md) and `ui-measurements.json` |
| Localisation (English ships; picker when >1 localization) | [`../ui/UI-LOCALISATION.md`](../ui/UI-LOCALISATION.md) |
| Wire contract | [`../DESIGN.md`](../DESIGN.md) §6 |
| Architecture and RD register | [`../ARCHITECTURE.md`](../ARCHITECTURE.md) §1.1, §4 |
| Live gate and release | [`../CI-AND-RELEASE.md`](../CI-AND-RELEASE.md) §4, §5 |

Do not re-derive a control list from a screenshot. The registry is the authority; the mockup is the
presentation source.

## 2. The ten phases

### Phase 0 — Behaviour oracle

**Inputs:** the reverse-engineering record (`../source-inventory.md`, `../re/` when present), the
requirements, the existing app.

**Artifacts:** the R/RD register, the admin-op list, the evidence labels, and a written list of what
is evidence versus design.

**Gate:** every route has a source; no control is invented without an `origin` of `proposal`.

**Pitfall:** the original UI's values (sizes, intervals, enum strings) were mostly not recovered.
Label a design decision as design, not as recovered behaviour.

### Phase 1 — Approve the mockups

**Inputs:** the contract, the design direction, the token set.

**Artifacts:** the nine-screen gallery, light/dark, a per-screen state inventory, and the frozen
control ids.

**Gate:** user approval before implementation. The mockup tokens must be the same numbers the app
uses; a mockup that needs a colour not in the token table is a design bug.

**Pitfall:** happy-path-only screens. Every state that has a control (`Checking…`, `Disabled`,
`Unknown`, `conflict`, `unavailable`) must be shown or the snapshot suite will not know it exists.

### Phase 2 — Freeze the contract

**Inputs:** the approved mockups, the oracle, the service protocol.

**Artifacts:** `control-spec.json`, the generated registry JSON, the generated inventory, and the
prose contract. Four separate concerns, not one giant document:

1. identity and semantics (spec + inventory);
2. visual style (tokens, type, spacing, radii, materials, icons, motion);
3. behaviour (focus, keys, VoiceOver, pointer);
4. data binding (which op feeds which control).

**Gate:** `node scripts/gen-ui-registry.mjs --check` is green; every control has a role, owner,
origin, action and copy key.

**Pitfall:** a hand-maintained control table. It drifts silently. Generate it or do not keep it.

**Localisation artifact:** `apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings`, generated
from the deck's Key column, never typed by hand. Two pass/fail gates run before review
([`../ui/UI-LOCALISATION.md`](../ui/UI-LOCALISATION.md) §8):

```sh
mkdir -p build
{ grep -oE '^\| `[a-z0-9.-]+`' docs/ui/UI-COPY-DECK.md | tr -d '|` ' | grep '\.' ; grep -oE '`error\.[a-z0-9_-]+`' docs/ui/UI-COPY-DECK.md | tr -d '`' ; } | LC_ALL=C sort -u > build/deck-keys.txt
xcrun xcstringstool print apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings | LC_ALL=C sort -u > build/catalog-keys.txt
diff -u build/deck-keys.txt build/catalog-keys.txt      # empty diff is the pass
```

**Gate L1** is that empty diff: the catalog's key set equals the deck's. **Gate L2** is a runtime
key-resolution test in `AntonCUTests`: every key in `CopyKeys.all` must resolve against the host
app's bundle through a sentinel a real value can never equal, so a missing key is a test failure and
not a label that renders its own key. L2 cannot live in the `ShellKit` package run — the catalog is
an app-target resource and `ShellKit` declares none.

**Pitfall:** adding a control's copy to the deck and its string to the view, but not to the catalog.
Gate A checks the `copyKey` exists; only L1 and L2 check that an English value exists for it.

### Phase 3 — Tokens

**Inputs:** the mockup token table, the host platform's native token model.

**Artifacts:** one semantic token table per mode, resolved into asset-catalog colours and Swift
constants. Elevation, radii and spacing are numbers; colour and material are appearance-dependent.

**Gate:** contrast is computed, not asserted. Run a WCAG check on every foreground/background pair
used for text; record the ratios. Restrict `text-3`/`text-4` to non-essential hints if they fail AA.

**Pitfall:** collapsing theme and mode. Light/dark and high-contrast are orthogonal; an asset catalog
set resolves all three.

### Phase 4 — Widget mapping

**Inputs:** the inventory, the token vocabulary.

**Artifacts:** one row per control: SwiftUI/AppKit primitive, accessibility role, label, value, hint.

**Gate:** every frozen id appears exactly once; a custom-drawn control has an
`accessibilityRepresentation` or explicit traits.

**Pitfall — the biggest quality regression in the prior program:** nearest-primitive substitution.
A switch becomes a button, a chevron becomes a row tap, a card becomes a bare row. All of it can
pass CI. Rule: if the approved mockup shows a component the toolkit lacks, build the component or
change the mockup; never silently substitute.

### Phase 5 — Shell, window and menu

**Inputs:** the shell spec, the route table, the platform close/quit policy.

**Artifacts:** the `@main` app, the status item, the non-activating panel, the route stack,
`UDSClient`, and the first-run path.

**Order matters:** activation/repaint, then the status item/panel, then close-hides, then theming,
then views. Building views first means rebuilding them.

**Gate:** the shell launches, the panel opens from the status item, every route is reachable, and
`⌘W` hides rather than quits.

**Pitfalls:**

- `MenuBarExtra` cannot be opened programmatically and re-renders its label as an image. Use
  `NSStatusItem` + `NSPanel`.
- `.nonactivatingPanel` must be in the initial style mask, not set afterwards.
- An accessory app never gets the menu key-equivalent pass; route the frozen chords in
  `performKeyEquivalent` and install a main menu so text fields can paste.
- Anchor from the status item's window, not `NSEvent.mouseLocation`.
- `LSUIElement=true` and a runtime activation-policy switch have been reported to hide the status
  item on recent macOS. Set a stable `autosaveName` and check `isVisible` shortly after launch.

### Phase 6 — Automation and snapshots (the harness)

**Inputs:** the Phase 5 shell, the contract, and one route that already renders — the first-run path
or the dashboard — as the harness's proving case.

**Decision:** build the harness **before** the screens. Without it, every screen is verified by unit
tests and eyeballing.

**Artifacts:** the snapshot runner and its one designated golden host, the accessibility-identifier
assertion helper, a fixed clock/timezone/locale fixture, and the capture tool. Keep the capture tool
(human review) separate from the regression goldens.

**Runner, two invocations — both are needed:**

- `swift test --package-path apps/AntonCU/Packages/ShellKit` — package logic (protocol client, route
  model) and the route snapshot suite. No app bundle, no GUI session.
- `xcodebuild test -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU -destination
  'platform=macOS,arch=arm64'` — proves the app target compiles and hosts the tests. XCUITest and the
  accessibility audits need a GUI session and TCC grants, so they run on the golden host only.

A green package run does not prove the app target builds, and a green `xcodebuild test` does not prove
the package contract still holds.

**Gate:** the harness runs one route end to end before Phase 7 starts: the snapshot is written, the id
assertion is proved to fail when an id is removed (demonstrate the negative once, or it is decoration),
and the fixture clock holds a frame stable across two consecutive runs on the golden host.

**Pitfalls:** token changes invalidate every golden; a menu cannot be clicked by an in-process harness;
XCUITest needs a GUI session and TCC grants; text anti-aliasing differs across macOS versions, so keep
a small threshold; regenerate deliberately, never bump a threshold to hide a diff.

### Phase 7 — Per-screen build

**Entry:** the Phase 6 gate is green. A screen built before the harness exists is a screen nobody can
verify, and retrofitting goldens to it records whatever it happened to render.

**Inputs:** the screen spec, the mapping, the tokens, the working shell, the harness.

**Artifacts:** one view per route, one presenter/view-model per screen, one first-run path, and the
screen's rows in the snapshot suite.

**Gate per screen:** one semantic test per state, one snapshot per state, and the route×state sweep
(every enabled control returns success; every disabled control is refused). Every inventory id is
asserted on its screen; missing id = fail, not skip.

**Pitfalls:**

- Labels never composed: an input with a placeholder but no label is a VoiceOver dead end and a
  golden cannot catch it.
- Live state in fixtures makes every frame differ. Stop the clock or inject a fixed start time.
- Empty cells need a non-empty accessible name (an em dash is acceptable).
- Internal state leaking into the UI (a path, a token, a file name) is a defect even if it looks
  informative.

### Phase 8 — Accessibility

**Inputs:** the Phase 7 screens with their ids and states, `UI-BEHAVIOUR.md`, the runbook's snapshot
harness.

**Artifacts:** per-screen VoiceOver labels/values/hints (from `UI-BEHAVIOUR.md`), focus order, and a
manual audit checklist.

**Gate:** `XCUIApplication.performAccessibilityAudit` with the macOS-supported types (`contrast`,
`elementDetection`, `hitRegion`, `sufficientElementDescription`, `action`, `parentChild`), filtered to
app-owned elements, run per route/state. macOS has no `dynamicType` or `textClipped` audit; large
text and truncation are a manual pass.

**Pitfall:** treating an audit that did not run as a pass. Absence is "not run", not green.

### Phase 9 — Visual conformance and release

**Inputs:** the Phase 8 audit results, the approved mockups and their captures, and the live release
pipeline of `CI-AND-RELEASE.md` §5 — `scripts/release-macos.sh` generates the project with pinned
XcodeGen 2.49.1, archives unsigned, copies the archived app to `dist/AntonCU.app`, then signs
inside-out, notarizes, staples and packages the DMG and PKG (`O-14` closed); the PR merge gate uses
SwiftPM and does not call the assembler.

**Artifacts:** a capture per screen/state/theme, a conformance matrix with a verdict per screen, and
the release pipeline.

**Capture commands (local/epic gate, not CI):**

```sh
# Capture every route/theme from the built app into build/ui-captures/, then compare with the
# mockup screenshots and docs/ui/ui-measurements.json, writing build/ui-captures/report.md:
ANTON_CU_APP=dist/AntonCU.app bash scripts/visual-conformance.sh
# Individual steps:
ANTON_CU_APP=dist/AntonCU.app bash scripts/capture-app.sh    # build/ui-captures/<slug>-<theme>.png,
                                                             # 03-card-<theme>.png, 03-guide-<theme>.png
swift scripts/compare-ui-captures.swift build/ui-captures mockups/screenshots \
  docs/ui/ui-measurements.json build/ui-captures/report.md
swift scripts/compare-ui-captures.swift --self-test         # comparator self-test
# A missing capture is FAIL/OPEN, never PASS.
```

**Capture is own-code, not `screencapture`.** `apps/AntonCU/Sources/AntonCU/WindowCapture.swift`
captures the app's own windows in-process (`CALayer.render(in:)` for layer-backed views with a
`cacheDisplay` fallback; no `/usr/sbin/screencapture`, no subprocess, no TCC grant). The
verification hooks read from the environment in `AppVerification.swift` / `App.swift` are
`ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`, `ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`,
`ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`, `ANTON_CU_UI_APPEARANCE=light|dark` and
`ANTON_CU_CAPTURE_WINDOW=<png path>`. Only visible `NSPanel` surfaces are captured (menu-bar
status-item windows are excluded). `ANTON_CU_UI_GUIDE=1` goes through the verification-only
`PanelPresenter.showPermissionGuideForVerification` path (no probe, no System Settings pane; it has
no user-facing entry point). `scripts/capture-app.sh` launches the built app once per route/theme,
polls for the PNG the app writes, and terminates the app; it writes
`build/ui-captures/<slug>-<theme>.png` for routes 01, 02, 04, 05, 06, 07, 08 and 09 and separate
`03-card-<theme>.png` / `03-guide-<theme>.png` files for route 03. `scripts/visual-conformance.sh`
runs that capture and then `scripts/compare-ui-captures.swift` against `mockups/screenshots` and
`docs/ui/ui-measurements.json` to write `build/ui-captures/report.md` (default mean-absolute RGB
tolerance 45; `ANTON_CU_VISUAL_TOLERANCE` overrides). The comparator accepts png/jpg/jpeg images,
normalizes Retina captures to the mockup scale, treats route 03 as separate card/guide files (a host
permission-state dimension mismatch renders **REVIEW**, not FAIL), compares route 07's top-left
primary-preview crop as **REVIEW** only (state differs in the mockup), and has a `--self-test` mode.

**Signed-app caveat.** Service-backed guide data needs a Developer ID-signed app: the service
enforces the app-identity peer gate, so an unsigned local build cannot fetch `permissions.guide` and
captures only the non-service panels. Use a signed `AntonCU.app` for the route 03 guide capture.

**Latest live run:** **14 PASS (deltas 11.1–19.9), 6 REVIEW, overall PASS** — the six REVIEW rows
are route 03 card/guide in both themes (host permission state differs) and route 07 primary in both
themes (state differs in the mockup).

**Gate:** every screen has a capture compared with its mockup, with the delta recorded (latest live
run **14 PASS (deltas 11.1–19.9), 6 REVIEW, overall PASS**; the six REVIEW rows are the route 03
card/guide host permission-state mismatch and the route 07 primary mockup-state difference), and
the comparator self-test passes. Then:
`xcodegen generate`, unsigned archive, copy the archived app to `dist/AntonCU.app`, post-archive
inside-out signing over that copy, notarize the app zip, staple, build/sign/notarize/staple the DMG
and the required PKG (signed with the Developer ID Installer identity), and run the round-trip proof.

**Pitfall:** keeping capture evidence and regression goldens in one folder. The goldens are the
regression net; the captures are the approval evidence.

**Host prerequisite — `playwright-cli`, not an npm dependency.** Geometry (gate D) and the mockup
screenshot capture drive `playwright-cli` through `scripts/measure-mockups.mjs` and
`scripts/capture-mockups.sh`. It is a host tool like Xcode or XcodeGen: installed on the machine,
never listed in `mockups/package.json`, never supplied by `npm install`, and never version-pinned by
the lockfile. Check it with `command -v playwright-cli` before a measuring or mockup-capture run.
The app-side visual conformance capture (`scripts/capture-app.sh` +
`scripts/compare-ui-captures.swift`) is own-code and does not use `playwright-cli` or a TCC grant.
The host and version behind the frozen numbers are recorded in
[`../ui/UI-GEOMETRY.md`](../ui/UI-GEOMETRY.md) §1 — a different version is a different ruler, so
re-measure and record the host rather than mixing two rulers.

**Fallback — absence is an `OPEN`, never a pass.** If `playwright-cli` is missing, do not run the
check and do not report it green: record `OPEN: geometry-check-unavailable` in the PR and in the
conformance matrix, and leave the affected rows unverified. Never invent a measurement — not from
the mockup's CSS, not from its token table, not from an earlier capture, not from another host. A
geometry value with no capture behind it is fabricated evidence and reads exactly like a verified
one.

## 3. The XcodeGen target

`project.yml` is reviewable; the generated `.xcodeproj` is disposable and gitignored. A local Swift
package holds the shell logic and views; the app target is a thin `@main` shim plus resources.

```yaml
name: AntonCU
options:
  deploymentTarget: { macOS: "14.0" }
packages:
  ShellKit: { path: Packages/ShellKit }
targets:
  AntonCU:
    type: application
    platform: macOS
    sources:
      - Sources/AntonCU
      # Resources/ holds the asset catalog and Localizable.xcstrings.
      - path: Resources
        excludes:
          - Library/LaunchAgents/
      # The launch agent is a bundle resource under Contents/Library/LaunchAgents/, not a
      # loose file beside the project: launchd resolves it from the installed bundle (RD-2A).
      # The excludes entry above matters — without it XcodeGen copies the plist into
      # Contents/Resources/ as well as Contents/Library/LaunchAgents/, and the two copies
      # drift silently the next time one path is edited.
      - path: Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist
        buildPhase:
          copyFiles:
            destination: wrapper            # the .app itself; subpath is .app-relative
            subpath: Contents/Library/LaunchAgents
    info:
      path: Sources/AntonCU/Info.plist
      properties:
        LSUIElement: true
        LSMinimumSystemVersion: "14.0"
        CFBundleIdentifier: io.github.mbuckaway.anton-cu
        CFBundleShortVersionString: "$(MARKETING_VERSION)"
        CFBundleVersion: "$(CURRENT_PROJECT_VERSION)"
    settings:
      base:
        PRODUCT_BUNDLE_IDENTIFIER: io.github.mbuckaway.anton-cu
        PRODUCT_NAME: AntonCU
        MARKETING_VERSION: "0.1.0"          # the release tag's version, without the leading v
        CURRENT_PROJECT_VERSION: "1"        # O-9: commit count, set by the release
        DEBUG_INFORMATION_FORMAT: dwarf-with-dsym
        ENABLE_USER_SCRIPT_SANDBOXING: NO   # cargo writes target/
        ARCHS: arm64
        ONLY_ACTIVE_ARCH: NO
    dependencies:
      - package: ShellKit
    preBuildScripts:
      - name: Build Rust service
        script: |
          # SRCROOT is apps/AntonCU; the workspace and its target/ live at the repo root.
          cd "$SRCROOT/../.."
          cargo build --release --locked --target aarch64-apple-darwin --workspace
          mkdir -p "$TARGET_BUILD_DIR/$EXECUTABLE_FOLDER_PATH"
          cp target/aarch64-apple-darwin/release/anton-cu \
            "$TARGET_BUILD_DIR/$EXECUTABLE_FOLDER_PATH/"
        basedOnDependencyAnalysis: false # always run: a stale service binary is worse than a cargo no-op
    scheme:
      testTargets: [AntonCUTests]
  AntonCUTests:
    type: bundle.unit-test
    platform: macOS
    sources: [Tests/AntonCUTests]
    dependencies: [{ target: AntonCU }]
```

Rules that matter:

- **No FFI.** The service is a separate binary at `Contents/MacOS/anton-cu`, started by the launch
  agent and reached over UDS. Putting the engine in the UI process moves the TCC grant and every
  blocking AX call into the status-item process.
- **The launch agent ships inside the bundle, once.** `Contents/Library/LaunchAgents/…plist` comes
  from the `copyFiles` entry (`destination: wrapper`, `subpath: Library/LaunchAgents`), and the
  `excludes` on `Resources` keeps it out of the generic resource copy. It is a bundle resource — the
  bundle signature covers it, it is not separately signed — and §5.2 of `CI-AND-RELEASE.md` asserts it
  is present and names `Contents/MacOS/anton-cu` after assembly.
- **Sign after the archive, inside-out:** service binary → shell binary → bundle. The archive is the
  one artifact built unsigned, so `CODE_SIGNING_ALLOWED=NO` stays on the `xcodebuild archive` command
  line and out of `settings.base`: as a target setting it also disables signing for local builds and
  for `xcodebuild test`, and it hides which artifact is meant to be unsigned. An archive that seals
  the unsigned nested service in the wrong order fails `codesign --verify --deep --strict`.
- **Copy the archive to `dist/` before signing.** §5.3–§5.6 of `CI-AND-RELEASE.md` sign, notarize and
  package `dist/AntonCU.app`; signing in place inside
  `build/AntonCU.xcarchive/Products/Applications/` leaves the shipped path unsigned and invalidates the
  archive. Use `ditto` (it preserves the extended attributes and symlinks a bundle needs, which `cp -R`
  does not reliably do):

  ```sh
  mkdir -p dist
  ditto build/AntonCU.xcarchive/Products/Applications/AntonCU.app dist/AntonCU.app
  ```

- **Run the cargo phase every build, deliberately.** `basedOnDependencyAnalysis: false` is the
  honest setting here: Xcode cannot see the Rust dependency graph without hand-maintained
  `inputFiles`, and a phase that is "up to date" after a Rust-only change ships the previous
  `anton-cu`. A cargo no-op is cheap; a stale service binary is not. Keep
  `ENABLE_USER_SCRIPT_SANDBOXING=NO` for the cargo phase: under the sandbox it may not write cargo's
  `target/` and fails with a sandbox denial rather than a compiler error.
- **Version keys come from build settings, not literals.** `CFBundleShortVersionString` is
  `$(MARKETING_VERSION)` and `CFBundleVersion` is `$(CURRENT_PROJECT_VERSION)`, so the plist cannot
  drift from the tag the guard checks (O-9) and a version bump is one setting, not an `Info.plist`
  edit. `xcodegen generate` writes the `$(…)` references through; Xcode expands them at build time.
- **Test split:** `swift test --package-path apps/AntonCU/Packages/ShellKit` for package logic and the
  route snapshot suite; `xcodebuild test -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU
  -destination 'platform=macOS,arch=arm64'` proves the app target. XCUITest only on a TCC-prepped
  machine. See Phase 6 for why both runs are required.
- **Runner reality:** the `macos-15` image ships no XcodeGen; install and pin XcodeGen 2.49.1 by
  digest (below). The landed contract uses the image's Xcode 16.4 (Apple Swift 6.1.2, image
  `20261207.0585`; `CI-AND-RELEASE.md` §2.2 and O-14; `local-development.md` §1) and has no Xcode
  pin or install step in `ci.yml` or `release.yml`. Do not assume a newer Xcode on the runner.

Commands:

```sh
# XcodeGen 2.49.1, pinned by digest. XcodeGen publishes no checksum asset, so the digest is
# recorded here (taken from the release's xcodegen.zip):
#   sha256  85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
#   asset   https://github.com/yonaskolb/XcodeGen/releases/download/2.49.1/xcodegen.zip   (5,801,222 bytes)
XCODEGEN_VERSION=2.49.1
XCODEGEN_SHA256=85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
curl -fsSL -o "$RUNNER_TEMP/xcodegen.zip" \
  "https://github.com/yonaskolb/XcodeGen/releases/download/$XCODEGEN_VERSION/xcodegen.zip"
echo "$XCODEGEN_SHA256  $RUNNER_TEMP/xcodegen.zip" | shasum -a 256 -c -
unzip -q "$RUNNER_TEMP/xcodegen.zip" -d "$RUNNER_TEMP/xcodegen"
"$RUNNER_TEMP/xcodegen/xcodegen/bin/xcodegen" --version    # → Version: 2.49.1
# The zip's layout is xcodegen/bin/xcodegen + xcodegen/share/xcodegen/SettingPresets;
# the binary resolves its presets relatively, so keep both directories and put
# .../xcodegen/bin on PATH rather than moving the binary out of the tree.

xcodegen generate --spec apps/AntonCU/project.yml
swift test --package-path apps/AntonCU/Packages/ShellKit
xcodebuild test -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU \
  -destination 'platform=macOS,arch=arm64'
xcodebuild -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU \
  -configuration Release -destination 'platform=macOS,arch=arm64' \
  -archivePath build/AntonCU.xcarchive archive CODE_SIGNING_ALLOWED=NO
mkdir -p dist
ditto build/AntonCU.xcarchive/Products/Applications/AntonCU.app dist/AntonCU.app
# then sign, notarize and staple dist/AntonCU.app and the DMG and PKG per CI-AND-RELEASE.md §5.3–§5.5.1
```

A bare `brew install xcodegen` is not a pin — the formula moves, and the release is then generated by
a tool nobody chose. `brew install xcodegen@2.49.1` is not one either; the formula has no versioned
alias. Install from the pinned artifact above, or from a checksummed mirror of the same asset.

## 4. Signing, notarization, and TCC

- **Developer ID Application** + hardened runtime + empty entitlements. Accessibility, Screen
  Recording and Input Monitoring are TCC grants, not entitlements.
- **Timestamp every signature** (`--timestamp`); a signature without one dies when the certificate
  expires.
- **Notarize a zip of the `.app`** (the service does not accept a bare `.app`), staple the app, then
  build/sign/notarize/staple the DMG and build/sign/notarize/staple the required PKG with the
  Developer ID Installer identity (it installs `AntonCU.app` to `/Applications`).
- **Verify with all four:** `codesign -dvvv` (flags include `runtime`), `spctl --assess --type exec`
  / `--type open` (DMG) / `--type install` (PKG), `xcrun stapler validate`, the DMG/PKG assessments,
  and `pkgutil --check-signature` for the PKG.
- **TCC follows code identity, and the service is a second code identity.** A Mach-O in
  `Contents/MacOS/` is sealed by the bundle signature — tamper with it after signing and the seal
  breaks, and `codesign --verify --deep --strict` says so — but that is a *seal*, not a shared
  identity. TCC does not treat the service as the app: it is its own code object, and because it has
  no `Info.plist` it is keyed by its signing identifier rather than a bundle id. Two consequences:
  (a) the `LSUIElement` app requests and guides the permission; the launchd service cannot prompt and
  never does (`docs/runbooks/permissions-and-tcc.md` rule 2), and grants follow the
  LaunchServices-launched signed bundle identity (`RD-20`), not the shell that spawns it — the first
  run is user-initiated, never a login-time agent prompt; (b) a reset has to clear **both**
  identities, or the next launch reuses a stale grant and the failure reads as a code bug. There is
  no `TCC.db` access, no `tccutil` grant path and no `sudo`. Ad-hoc signatures void every grant on
  rebuild.
- **Reset both, then restart both.** The app's row is keyed by its bundle id; the service's by the
  identifier `codesign -dvv` prints for it. Clear both, quit the app and kill the agent, then relaunch
  — a grant only re-prompts from a fresh process:

  ```sh
  SERVICE_ID=$(codesign -dvv AntonCU.app/Contents/MacOS/anton-cu 2>&1 | sed -n 's/^Identifier=//p')
  tccutil reset Accessibility io.github.mbuckaway.anton-cu   # the app's bundle id
  tccutil reset Accessibility "$SERVICE_ID"                  # the service's code identity
  # on a disposable dev host only: `tccutil reset Accessibility` with no client clears every row
  ```

- **TCC caches per process.** After a grant, the running service may still read false; restart it.
  The shell renders the service-returned OS-aware guide variant and may open the System Settings pane
  without any grant of its own: below macOS 27.3 the Privacy & Security → Accessibility pane
  (`x-apple.systempreferences:…Privacy_Accessibility`), and on macOS 27.3 and later Privacy &
  Security → System & App Protection Override with `+` → **Choose App** for the signed app (RD-21,
  RD-22; the override pane deep link is verified — `override_pane_verified: true`, Q15 re-resolved
  in spike 28 — with the legacy URL and Privacy & Security root as fallbacks only; the 27.4 copy
  names the panes **System & App Protection Override** and **Screen & System Audio Recording**).
  It must not pretend to be the process that asks.

## 5. What CI can and cannot verify

| Can verify | Cannot verify |
|---|---|
| Build, warnings-as-errors, formatting | A real TCC prompt or grant in a hosted runner |
| Swift package tests and app snapshot tests | A GUI session for XCUITest accessibility audits |
| Registry/spec/inventory drift, copy-key coverage | The manual markup ↔ registry review (**gate E**): a `data-testid` the spec never mentions. `grep` per screen at review time; no job reads the mockup markup |
| Link and id integrity, naming scan | Visual conformance — `scripts/capture-app.sh` + `scripts/compare-ui-captures.swift` is own-code and a **local/epic gate**, not a merge-gate step; no CI job runs it. Latest live run: 14 PASS / 6 REVIEW, overall PASS; final approval of the REVIEW rows (route 03 host permission state, route 07 mockup state) is human |
| Rust clippy, tests, coverage, deny | Geometry: `measure-mockups --check` is a **local/epic gate** (gate D), not a merge-gate step — no CI job runs it |
| | Localisation (English ships; picker when >1 localization): **gate L0** (catalog scope — `en` only in this project, and the picker appears only when more than one localization exists), **gate L1** (static catalog keys vs deck keys) and **gate L2** (runtime key resolution in the app-hosted tests) are epic gates; no workflow runs either today |
| | A notarization round trip until the release workflow runs |
| | Native menus, Dock restore, the status item under space pressure |
| | Cross-renderer text anti-aliasing |
| | Service-backed guide capture on an unsigned local build: the service enforces the app-identity peer gate, so a Developer ID-signed `AntonCU.app` is needed for route 03 guide data |

Record the manual pass explicitly. "CI is green" is not "the app looks right" — and it is not "the
geometry matches" either: geometry is measured locally, graded, and its result cited in the PR. That
measurement needs the host tool `playwright-cli`; when it is absent there is no number to cite, so
the record is `OPEN: geometry-check-unavailable` (Phase 9), never a value taken from the source.

## 6. Ordering lessons (from the prior UI program)

1. **Harness before screens.** Otherwise every screen is built blind.
2. **Shell before views.** Activation, menu, close policy and theming before the screens.
3. **Conformance is a gate, not a review ritual.** The prior program shipped the mockups'
   information architecture and almost none of their presentation; every golden passed because it
   recorded what was built.
4. **Fix the first-run path first** when remediation starts. It is the path a new user sees and the
   one goldens cannot judge.
5. **One id, one target.** A shared command id that silently routes to two places is a defect that a
   route×state sweep catches and a unit test does not.
6. **No nearest-primitive substitution.** Build the component or change the mockup.

## 7. Sources

- Apple: [WindowResizability](https://developer.apple.com/documentation/swiftui/windowresizability),
  [FocusState](https://developer.apple.com/documentation/swiftui/focusstate),
  [Accessibility fundamentals](https://developer.apple.com/documentation/swiftui/accessibility-fundamentals),
  [String Catalogs](https://developer.apple.com/documentation/xcode/localizing-and-varying-text-with-a-string-catalog),
  [notarization](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow),
  [Panels](https://developer.apple.com/design/human-interface-guidelines/panels),
  [Settings](https://developer.apple.com/design/human-interface-guidelines/settings),
  [The menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar),
  [Motion](https://developer.apple.com/design/human-interface-guidelines/motion),
  [SF Symbols](https://developer.apple.com/design/human-interface-guidelines/sf-symbols).
- XcodeGen: [ProjectSpec](https://github.com/yonaskolb/XcodeGen/blob/master/Docs/ProjectSpec.md).
- Rust: [Cargo profiles / strip](https://doc.rust-lang.org/cargo/reference/profiles.html).
- Prior art: `~/src/rivercrossing-rs/docs/ui-porting-runbook.md`,
  `~/src/rivercrossing-rs/docs/artcraft-ui-runbook.md`, and
  `~/src/rivercrossing-rs/design/docs-md/ui-conformance-audit.md`.
