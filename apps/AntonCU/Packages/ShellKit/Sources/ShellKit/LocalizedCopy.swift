//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum LocalizedCopy {
    nonisolated(unsafe) static var bundle = Bundle.main

    static func rawValue(for key: String) -> String {
        bundle.localizedString(forKey: key, value: key, table: nil)
    }

    static func variantValue(for key: String, variant: Int) -> String {
        let raw = rawValue(for: key)
        let parts = raw.components(separatedBy: " / ")
        return parts.indices.contains(variant) ? parts[variant] : raw
    }

    static func footerVersion(runtime: String?) -> String {
        let template = rawValue(for: "common.footer.version")
        let trimmed = runtime?.trimmingCharacters(in: .whitespacesAndNewlines)
        let bundle = LocalizedCopy.bundle.infoDictionary?["CFBundleShortVersionString"] as? String
        let version = (trimmed?.isEmpty == false ? trimmed : nil) ?? bundle ?? "0"
        return String(format: template, version)
    }
}
