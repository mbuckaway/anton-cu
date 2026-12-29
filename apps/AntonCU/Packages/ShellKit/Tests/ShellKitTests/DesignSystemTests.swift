//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
@testable import ShellKit
import Testing

@MainActor
struct DesignSystemTests {
    @Test("every frozen icon has an available SF Symbol")
    func iconSymbolsResolve() {
        for icon in IconName.allCases {
            #expect(icon.isAvailable, "missing SF Symbol for \(icon.rawValue)")
        }
    }

    @Test("the semantic colour assets resolve from the ShellKit bundle")
    func colorAssetsResolve() {
        let names = [
            "ColorSurface", "ColorSurfaceSecondary", "ColorGlassFallback", "ColorGlassBorder",
            "ColorFill1", "ColorFill2", "ColorAccent", "ColorAccentHover", "ColorAccentPressed",
            "ColorAccentContrast", "ColorAccentSoft", "ColorPositive", "ColorPositiveSoft",
            "ColorPositiveOnSoft", "ColorDanger", "ColorDangerSoft", "ColorWarning",
            "ColorWarningSoft", "ColorWarningOnSoft", "ColorFocusRing", "ColorShadowPanel",
            "ColorShadowAmbient", "ColorShadowSoft", "ColorShadowDialog", "ColorShadowHud",
            "ColorHudScrim", "ColorRecordingRed", "ColorRecordingRedHover", "ColorPreviewChrome",
            "ColorPreviewText", "ColorPreviewCanvas", "ColorScrim", "ColorAgentClaude",
            "ColorAgentCodex", "ColorAgentGemini", "ColorAgentKimi", "ColorAgentOther",
            "ColorLogoGradientEnd",
        ]
        for name in names {
            #expect(NSColor(named: NSColor.Name(name), bundle: .module) != nil, "missing asset \(name)")
        }
    }

    @Test("footer version never exposes the format placeholder")
    func footerVersionHasNoPlaceholder() {
        let text = LocalizedCopy.footerVersion(runtime: nil)
        #expect(!text.contains("%@"))
    }
}
