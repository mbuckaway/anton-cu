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

    @Test("loads the Anton mark as a template image")
    func antonMarkTemplateImage() throws {
        let image = try #require(AntonMarkAsset.templateImage)

        #expect(image.isTemplate)
        #expect(image.size == CGSize(width: 20, height: 13))
    }

    @Test("ships the Anton template PNGs as plain bundle resources")
    func antonTemplateResourcesExist() throws {
        let resources = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Resources"
        let template = try RepoPaths.data(at: "\(resources)/AntonMarkTemplate.png")
        let retina = try RepoPaths.data(at: "\(resources)/AntonMarkTemplate@2x.png")
        let imageset = "\(resources)/Assets.xcassets/AntonMark.imageset"

        #expect(template.starts(with: [0x89, 0x50, 0x4E, 0x47]))
        #expect(retina.starts(with: [0x89, 0x50, 0x4E, 0x47]))
        #expect(try template == (RepoPaths.data(at: "\(imageset)/AntonMark.png")))
        #expect(try retina == (RepoPaths.data(at: "\(imageset)/AntonMark@2x.png")))
        #expect(Bundle.module.url(forResource: "AntonMarkTemplate", withExtension: "png") != nil)
    }

    @Test("the Anton mark imageset and app icon carry the pinned PNGs")
    func antonBrandAssetsExist() throws {
        let mark = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Resources/Assets.xcassets/AntonMark.imageset"
        let contents = try RepoPaths.text(at: "\(mark)/Contents.json")
        #expect(contents.contains("template-rendering-intent"))
        #expect(contents.contains("AntonMark.png"))
        #expect(contents.contains("AntonMark@2x.png"))
        #expect(contents.contains("AntonMark@3x.png"))
        let markFiles = ["AntonMark.png", "AntonMark@2x.png", "AntonMark@3x.png"]
        for file in markFiles {
            let data = try RepoPaths.data(at: "\(mark)/\(file)")
            #expect(data.starts(with: [0x89, 0x50, 0x4E, 0x47]))
        }

        let icon = "apps/AntonCU/Sources/AntonCU/Resources/Assets.xcassets/AppIcon.appiconset"
        let iconFiles = [
            "icon_16x16.png", "icon_16x16@2x.png", "icon_32x32.png", "icon_32x32@2x.png",
            "icon_128x128.png", "icon_128x128@2x.png", "icon_256x256.png", "icon_256x256@2x.png",
            "icon_512x512.png", "icon_512x512@2x.png",
        ]
        for file in iconFiles {
            let data = try RepoPaths.data(at: "\(icon)/\(file)")
            #expect(data.starts(with: [0x89, 0x50, 0x4E, 0x47]))
        }
    }
}
