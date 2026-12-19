//
// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

struct LanguageSupportTests {
    @Test("hides the language picker when only English is available")
    func hidesPickerForEnglishOnly() {
        #expect(!LanguageSupport.showsLanguagePicker(["en"]))
    }

    @Test("shows the language picker when a second localization exists")
    func showsPickerWithFrench() {
        #expect(LanguageSupport.showsLanguagePicker(["en", "fr"]))
    }

    @Test("ignores Base and duplicate localizations")
    func ignoresBaseAndDuplicates() {
        #expect(LanguageSupport.availableLocalizations(["fr", "Base", "en", "fr"]) == ["en", "fr"])
        #expect(!LanguageSupport.showsLanguagePicker(["Base", "en", "en"]))
    }
}
