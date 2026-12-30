//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import SwiftUI

extension Color {
    private static func asset(_ name: String) -> Color {
        Color(name, bundle: .module)
    }

    static let surface = asset("ColorSurface")
    static let surfaceSecondary = asset("ColorSurfaceSecondary")
    static let glassFallback = asset("ColorGlassFallback")
    static let glassBorder = asset("ColorGlassBorder")
    static let fill1 = asset("ColorFill1")
    static let fill2 = asset("ColorFill2")
    static let accent = asset("ColorAccent")
    static let accentHover = asset("ColorAccentHover")
    static let accentPressed = asset("ColorAccentPressed")
    static let onAccent = asset("ColorAccentContrast")
    static let accentSoft = asset("ColorAccentSoft")
    static let positive = asset("ColorPositive")
    static let positiveSoft = asset("ColorPositiveSoft")
    static let positiveOnSoft = asset("ColorPositiveOnSoft")
    static let danger = asset("ColorDanger")
    static let dangerSoft = asset("ColorDangerSoft")
    static let warning = asset("ColorWarning")
    static let warningSoft = asset("ColorWarningSoft")
    static let warningOnSoft = asset("ColorWarningOnSoft")
    static let focus = asset("ColorFocusRing")
    static let shadowPanel = asset("ColorShadowPanel")
    static let shadowAmbient = asset("ColorShadowAmbient")
    static let shadowSoft = asset("ColorShadowSoft")
    static let shadowDialog = asset("ColorShadowDialog")
    static let shadowHud = asset("ColorShadowHud")
    static let hudScrim = asset("ColorHudScrim")
    static let recordingRed = asset("ColorRecordingRed")
    static let recordingRedHover = asset("ColorRecordingRedHover")
    static let previewChrome = asset("ColorPreviewChrome")
    static let previewText = asset("ColorPreviewText")
    static let previewCanvas = asset("ColorPreviewCanvas")
    static let scrim = asset("ColorScrim")
    static let agentClaude = asset("ColorAgentClaude")
    static let agentCodex = asset("ColorAgentCodex")
    static let agentGemini = asset("ColorAgentGemini")
    static let agentKimi = asset("ColorAgentKimi")
    static let agentOther = asset("ColorAgentOther")
    static let logoGradientEnd = asset("ColorLogoGradientEnd")

    static let antText = Color(nsColor: .labelColor)
    static let antSecondaryText = Color(nsColor: .secondaryLabelColor)
    static let antTertiaryText = Color(nsColor: .tertiaryLabelColor)
    static let antQuaternaryText = Color(nsColor: .quaternaryLabelColor)
    static let antSeparator = Color(nsColor: .separatorColor)
}
