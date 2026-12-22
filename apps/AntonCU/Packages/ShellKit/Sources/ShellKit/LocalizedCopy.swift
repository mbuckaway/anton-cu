//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum LocalizedCopy {
    static func rawValue(for key: String) -> String {
        Bundle.main.localizedString(forKey: key, value: key, table: nil)
    }

    static func variantValue(for key: String, variant: Int) -> String {
        let raw = rawValue(for: key)
        let parts = raw.components(separatedBy: " / ")
        return parts.indices.contains(variant) ? parts[variant] : raw
    }
}
