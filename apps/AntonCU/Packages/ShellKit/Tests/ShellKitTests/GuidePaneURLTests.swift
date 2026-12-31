//
// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

struct GuidePaneURLTests {
    @Test("maps each guide pane to its exact System Settings URL", arguments: [
        (
            GuidePane.accessibility,
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility"
        ),
        (.fullDiskAccess, "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"),
        (
            .screenRecording,
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture"
        ),
        (
            .systemAppProtectionOverride,
            "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility"
        ),
        (.privacyAndSecurityRoot, "x-apple.systempreferences:com.apple.preference.security"),
    ])
    func guidePaneSettingsURL(pane: GuidePane, expected: String) {
        #expect(pane.systemSettingsURL.absoluteString == expected)
    }

    @Test("keeps the legacy Settings URL only as the fallback for the modern panes", arguments: [
        (
            GuidePane.accessibility,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        ),
        (
            .systemAppProtectionOverride,
            "x-apple.systempreferences:com.apple.preference.security"
        ),
        (
            .screenRecording,
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        ),
    ])
    func legacyFallbackURLs(pane: GuidePane, expected: String) {
        #expect(pane.legacySystemSettingsURL?.absoluteString == expected)
    }

    @Test("the Full Disk Access and root panes have no second fallback URL", arguments: [
        GuidePane.fullDiskAccess, .privacyAndSecurityRoot,
    ])
    func panesWithoutFallback(pane: GuidePane) {
        #expect(pane.legacySystemSettingsURL == nil)
        #expect(pane.systemSettingsURL.absoluteString.hasPrefix("x-apple.systempreferences:"))
    }
}
