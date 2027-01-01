//
// Copyright (c) 2026. All rights reserved.
//
import AntonCU
import Foundation
import ShellKit
import Testing

private enum LocalisationRepo {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        let marker = "docs/ui-control-registry.json"
        while url.path != "/" {
            if FileManager.default.fileExists(atPath: url.appendingPathComponent(marker).path) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func data(_ relativePath: String, file: String = #filePath) throws -> Data {
        try Data(contentsOf: root(file: file).appendingPathComponent(relativePath))
    }

    static func text(_ relativePath: String, file: String = #filePath) throws -> String {
        try String(contentsOf: root(file: file).appendingPathComponent(relativePath), encoding: .utf8)
    }
}

struct LocalisationTests {
    /// The app bundle when hosted through TEST_HOST, otherwise the app target's resource bundle.
    private func appCatalogBundle() -> Bundle {
        if Bundle.main.bundleIdentifier == "io.github.mbuckaway.anton-cu" {
            return Bundle.main
        }
        return AntonCUResources.bundle
    }

    @Test("testEveryDeckKeyResolves")
    func everyDeckKeyResolves() throws {
        let bundle = appCatalogBundle()
        let sentinel = "\u{0}MISSING"
        #expect(CopyKeys.all.count == 312)
        #expect(CopyKeys.all.filter { $0.hasPrefix("error.") }.count == 9)

        let compiled = bundle.url(
            forResource: "Localizable",
            withExtension: "strings",
            subdirectory: nil,
            localization: "en"
        )
        if compiled != nil {
            // Swift 6.4 compiles the catalog to en.lproj/Localizable.strings; assert runtime resolution.
            for key in CopyKeys.all {
                let value = bundle.localizedString(forKey: key, value: sentinel, table: nil)
                #expect(value != sentinel, "missing catalog key: \(key)")
                #expect(!value.isEmpty && value != key, "unusable value: \(key)")
            }
        } else {
            // Swift 6.1's SwiftPM copies Localizable.xcstrings without compiling it (macos-15 CI).
            // Resolve every key against the bundled catalog JSON; a missing key or value fails.
            let url = bundle.url(forResource: "Localizable", withExtension: "xcstrings")
                ?? LocalisationRepo.root()
                .appendingPathComponent("apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings")
            let data = try Data(contentsOf: url)
            let root = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
            let strings = try #require(root["strings"] as? [String: Any])
            for key in CopyKeys.all {
                let entry = try #require(strings[key] as? [String: Any], "missing catalog key: \(key)")
                let en = try #require((entry["localizations"] as? [String: Any])?["en"] as? [String: Any])
                var values: [String] = []
                if let unit = en["stringUnit"] as? [String: Any], let value = unit["value"] as? String {
                    values.append(value)
                }
                let plural = (en["variations"] as? [String: Any])?["plural"] as? [String: Any] ?? [:]
                for case let variant as [String: Any] in plural.values {
                    if let unit = variant["stringUnit"] as? [String: Any], let value = unit["value"] as? String {
                        values.append(value)
                    }
                }
                let usable = values.filter { !$0.isEmpty && $0 != key }
                #expect(!usable.isEmpty, "missing or unusable value: \(key)")
            }
        }
    }

    @Test("Gate L0: catalog ships only English and no .lproj is committed")
    func gateL0ReleaseLocaleScope() throws {
        let data = try LocalisationRepo.data("apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings")
        let root = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        #expect(root["sourceLanguage"] as? String == "en")
        let strings = try #require(root["strings"] as? [String: Any])
        var locales = Set<String>()
        for case let entry as [String: Any] in strings.values {
            if let localizations = entry["localizations"] as? [String: Any] {
                locales.formUnion(localizations.keys)
            }
        }
        #expect(locales == ["en"])

        let repoRoot = LocalisationRepo.root()
        let appRoot = repoRoot.appendingPathComponent("apps/AntonCU")
        let enumerator = FileManager.default.enumerator(at: appRoot, includingPropertiesForKeys: nil)
        var lprojFiles: [String] = []
        while let url = enumerator?.nextObject() as? URL {
            if url.path.contains("/.build/") {
                continue
            }
            if url.pathExtension == "lproj" {
                lprojFiles.append(url.path)
            }
        }
        #expect(lprojFiles.isEmpty)
        // The app-bundle-only-en.lproj and no-CFBundleLocalizations assert is carried to RE9's app assembly.
        let manifest = try LocalisationRepo.text("apps/AntonCU/project.yml")
        #expect(manifest.contains("CFBundleDevelopmentRegion: en"))
        #expect(!manifest.contains("CFBundleLocalizations"))
    }

    @Test("Gate L0: the language picker is hidden with one localization and shown with two")
    func gateL0PickerVisibility() {
        #expect(LanguageSupport.availableLocalizations(["en", "Base"]) == ["en"])
        #expect(LanguageSupport.showsLanguagePicker(["Base", "en", "en"]) == false)
        #expect(LanguageSupport.showsLanguagePicker(["en", "fr"]) == true)
        #expect(LanguageSupport.availableLocalizations(["fr", "Base", "en", "fr"]) == ["en", "fr"])
    }

    @Test("Gate L1: catalog keys match the copy deck key set")
    func gateL1CatalogKeysMatchDeck() throws {
        let deck = try LocalisationRepo.text("docs/ui/UI-COPY-DECK.md")
        var deckKeys = Set<String>()
        for line in deck.split(separator: "\n") where line.hasPrefix("| `") {
            var rest = line.dropFirst(2)
            guard rest.first == "`" else { continue }
            rest = rest.dropFirst()
            let key = rest.prefix { $0.isLetter || $0.isNumber || $0 == "." || $0 == "-" }
            if !key.isEmpty, rest.dropFirst(key.count).hasPrefix("`") {
                let token = String(key)
                if token.contains(".") {
                    deckKeys.insert(token)
                }
            }
        }
        let pieces = deck.components(separatedBy: "`")
        for index in stride(from: 1, to: pieces.count, by: 2) {
            let token = pieces[index]
            guard token.hasPrefix("error.") else { continue }
            let suffix = token.dropFirst("error.".count)
            let allowed = suffix.allSatisfy { $0.isLetter || $0.isNumber || $0 == "_" || $0 == "." || $0 == "-" }
            if !suffix.isEmpty, allowed {
                deckKeys.insert(token)
            }
        }
        let data = try LocalisationRepo.data("apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings")
        let root = try #require(try JSONSerialization.jsonObject(with: data) as? [String: Any])
        let strings = try #require(root["strings"] as? [String: Any])
        let catalogKeys = Set(strings.keys)

        let retiredDeckKeys = Set(["settings.menu-bar-icon"])
        let liveDeckKeys = deckKeys.subtracting(retiredDeckKeys)
        #expect(liveDeckKeys == catalogKeys)
        #expect(Set(CopyKeys.all) == catalogKeys)
        #expect(catalogKeys.count == 312)
        #expect(liveDeckKeys.count == 312)
        #expect(deckKeys.filter { $0.hasPrefix("error.") }.count == 9)
        #expect(!deckKeys.contains("unauthorized"))
    }
}
