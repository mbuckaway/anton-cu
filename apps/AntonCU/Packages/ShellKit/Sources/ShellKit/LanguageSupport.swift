//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

public enum LanguageSupport {
    public static func availableLocalizations(_ raw: [String]) -> [String] {
        Array(Set(raw.filter { $0 != "Base" })).sorted()
    }

    public static func showsLanguagePicker(_ raw: [String]) -> Bool {
        availableLocalizations(raw).count > 1
    }
}
