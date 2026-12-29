//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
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

    @Test("the semantic colour assets exist in the ShellKit resource catalog")
    func colorAssetsResolve() throws {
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
        // The asset catalog is compiled by Xcode builds; SwiftPM's command-line build
        // system copies it verbatim, so the test validates the source colorsets.
        let catalog = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Resources/Assets.xcassets"
        for name in names {
            let contents = try RepoPaths.text(at: "\(catalog)/\(name).colorset/Contents.json")
            #expect(!contents.isEmpty, "missing asset \(name)")
        }
    }

    @Test("footer version never exposes the format placeholder")
    func footerVersionHasNoPlaceholder() {
        let text = LocalizedCopy.footerVersion(runtime: nil)
        #expect(!text.contains("%@"))
    }
}
