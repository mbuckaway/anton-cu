//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum RepoPaths {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        let marker = "docs/ui-control-registry.json"
        while url.path != "/" {
            let candidate = url.appendingPathComponent(marker).path
            if FileManager.default.fileExists(atPath: candidate) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func swiftFiles(under relativePath: String, file: String = #filePath) -> [URL] {
        let base = root(file: file).appendingPathComponent(relativePath)
        guard let enumerator = FileManager.default.enumerator(at: base, includingPropertiesForKeys: nil) else {
            return []
        }
        return enumerator.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
    }

    static func text(at relativePath: String, file: String = #filePath) throws -> String {
        try String(contentsOf: root(file: file).appendingPathComponent(relativePath), encoding: .utf8)
    }

    static func data(at relativePath: String, file: String = #filePath) throws -> Data {
        try Data(contentsOf: root(file: file).appendingPathComponent(relativePath))
    }
}

struct RegistryControl: Decodable {
    let id: String
    let testid: String
    let a11y: String
    let role: String
    let kind: String
    let action: String
    let copyKey: String
}

struct RegistryScreen: Decodable {
    let number: String
    let route: String
    let title: String
    let surface: String
    let controls: [RegistryControl]
}

struct RegistryChrome: Decodable {
    let id: String
}

struct RegistryFixture: Decodable {
    let version: Int
    let screens: [RegistryScreen]
    let chrome: [RegistryChrome]

    static func load(file: String = #filePath) throws -> RegistryFixture {
        let path = "docs/ui-control-registry.json"
        let data = try RepoPaths.data(at: path, file: file)
        return try JSONDecoder().decode(RegistryFixture.self, from: data)
    }
}

struct PanelRouteEntry: Decodable {
    let slug: String
    let surface: String
    let width: Double
    let height: Double
    let scroll: Bool?
    let hiddenPx: Int?

    enum CodingKeys: String, CodingKey {
        case slug, surface, width, height, scroll
        case hiddenPx = "hidden_px"
    }
}

struct PanelNavigationFixture: Decodable {
    let schema: Int
    let routes: [PanelRouteEntry]

    static func load(file: String = #filePath) throws -> PanelNavigationFixture {
        let path = "fixtures/kimicu-0.7.10/ui/panel-navigation.json"
        let data = try RepoPaths.data(at: path, file: file)
        return try JSONDecoder().decode(PanelNavigationFixture.self, from: data)
    }
}

struct CatalogStringUnit: Decodable {
    let value: String
}

struct CatalogLocalization: Decodable {
    let stringUnit: CatalogStringUnit?
}

struct CatalogEntry: Decodable {
    let localizations: [String: CatalogLocalization]
}

struct CatalogFixtureDecodable: Decodable {
    let sourceLanguage: String?
    let strings: [String: CatalogEntry]
}

enum CatalogFixture {
    private static func load(file: String) throws -> CatalogFixtureDecodable {
        let path = "apps/AntonCU/Sources/AntonCU/Resources/Localizable.xcstrings"
        let data = try RepoPaths.data(at: path, file: file)
        return try JSONDecoder().decode(CatalogFixtureDecodable.self, from: data)
    }

    static func value(for key: String, file: String = #filePath) throws -> String? {
        let catalog = try load(file: file)
        return catalog.strings[key]?.localizations["en"]?.stringUnit?.value
    }

    static func allKeys(file: String = #filePath) throws -> [String] {
        try load(file: file).strings.keys.sorted()
    }
}
