//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum LanguageSupport {
    static func availableLocalizations(_ raw: [String]) -> [String] {
        Array(Set(raw.filter { $0 != "Base" })).sorted()
    }

    static func showsLanguagePicker(_ raw: [String]) -> Bool {
        availableLocalizations(raw).count > 1
    }
}
