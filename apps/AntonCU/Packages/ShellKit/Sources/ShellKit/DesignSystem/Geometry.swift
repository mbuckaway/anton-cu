//
// Copyright (c) 2026. All rights reserved.
//
import CoreGraphics
import SwiftUI

enum Space {
    static let xs: CGFloat = 4
    static let sm: CGFloat = 8
    static let md: CGFloat = 12
    static let lg: CGFloat = 16
    static let xl: CGFloat = 24
    static let xxl: CGFloat = 32
    static let xxxl: CGFloat = 40
}

enum Radius {
    static let xs: CGFloat = 4
    static let sm: CGFloat = 6
    static let md: CGFloat = 10
    static let lg: CGFloat = 14
    static let xl: CGFloat = 20
    static let full: CGFloat = 999
}

enum Inset {
    static let row = EdgeInsets(top: 10, leading: 10, bottom: 10, trailing: 10)
    static let cardBody = EdgeInsets(top: 10, leading: 12, bottom: 10, trailing: 12)
    static let panelHeader = EdgeInsets(top: 14, leading: 14, bottom: 10, trailing: 14)
    static let panelBody = EdgeInsets(top: 2, leading: 10, bottom: 12, trailing: 10)
    static let panelFooter = EdgeInsets(top: 10, leading: 14, bottom: 10, trailing: 14)
    static let statusRow = EdgeInsets(top: 8, leading: 10, bottom: 8, trailing: 10)
    static let hud = EdgeInsets(top: 7, leading: 13, bottom: 7, trailing: 9)
    static let dialog: CGFloat = 14
    static let onboarding: CGFloat = 20
    static let badge = EdgeInsets(top: 2, leading: 7, bottom: 2, trailing: 7)
    static let button = EdgeInsets(top: 6, leading: 11, bottom: 6, trailing: 11)
    static let smallButton = EdgeInsets(top: 4, leading: 8, bottom: 4, trailing: 8)
    static let securityLine = EdgeInsets(top: 6, leading: 8, bottom: 6, trailing: 8)
    static let code = EdgeInsets(top: 9, leading: 10, bottom: 9, trailing: 10)
    static let sectionTitle = EdgeInsets(top: 0, leading: 8, bottom: 5, trailing: 8)
    static let segmentedItem = EdgeInsets(top: 3, leading: 7, bottom: 3, trailing: 7)
    static let dialogBody = EdgeInsets(top: 8, leading: 0, bottom: 0, trailing: 0)
    static let dialogFooter = EdgeInsets(top: 12, leading: 0, bottom: 0, trailing: 0)
    static let settingsPaneTitle = EdgeInsets(top: 8, leading: 12, bottom: 8, trailing: 12)
    static let settingsPaneRow = EdgeInsets(top: 9, leading: 12, bottom: 9, trailing: 12)
    static let previewToolbar = EdgeInsets(top: 8, leading: 10, bottom: 8, trailing: 10)
    static let cardHeader = EdgeInsets(top: 14, leading: 14, bottom: 10, trailing: 14)
}

enum Size {
    static let panelWidth: CGFloat = 420
    static let panelWideWidth: CGFloat = 560
    static let panelMaxHeight: CGFloat = 736
    static let dialogWidth: CGFloat = 360
    static let onboardingWidth: CGFloat = 430
    static let previewWidth: CGFloat = 320
    static let previewCompactWidth: CGFloat = 280
    static let hudHeight: CGFloat = 42
    static let rowIcon: CGFloat = 36
    static let statusIcon: CGFloat = 26
    static let iconButton: CGFloat = 28
    static let panelLogo: CGFloat = 38
    static let headerHeight: CGFloat = 62
    static let headerWithBackHeight: CGFloat = 78
    static let footerHeight: CGFloat = 44
    static let agentLogo: CGFloat = 30
    static let badgeTick: CGFloat = 10
    static let hudDot: CGFloat = 8
    static let hudButton: CGFloat = 28
    static let previewAppSquare: CGFloat = 18
    static let previewToolbarClose: CGFloat = 24
    static let dialogClose: CGFloat = 17
    static let logoRadius: CGFloat = 11
    static let rowIconRadius: CGFloat = 10
    static let statusIconRadius: CGFloat = 8
    static let agentLogoRadius: CGFloat = 9
    static let appSquareRadius: CGFloat = 4
    static let previewChromeRadius: CGFloat = 3
    static let reconnectStatusRadius: CGFloat = 7
    static let reconnectIcon: CGFloat = 13
    static let previewAspect: CGFloat = 16.0 / 10.0
    static let previewStackGap: CGFloat = 4
    static let previewTop: CGFloat = 62
    static let previewRight: CGFloat = 30
    static let previewPausedWidth: CGFloat = 280
    static let hudAnchorOffset: CGFloat = 54
    static let visibleFrameMargin: CGFloat = 8
    static let shrinkBudget: CGFloat = 16
    static let pressScale: CGFloat = 0.98
    static let hairline: CGFloat = 1
    static let focusLine: CGFloat = 2
    static let sectionTop: CGFloat = 14
    static let cardBodyTop: CGFloat = 10
    static let rowGap: CGFloat = 11
    static let rowSubGap: CGFloat = 2
    static let statusRowGap: CGFloat = 9
    static let headerGap: CGFloat = 10
    static let headerTop: CGFloat = 2
    static let buttonGap: CGFloat = 6
    static let footerGap: CGFloat = 8
    static let securityLineGap: CGFloat = 6
    static let securityLineMargin: CGFloat = 4
    static let securityLineBottom: CGFloat = 6
    static let badgeGap: CGFloat = 4
    static let segmentedGap: CGFloat = 2
    static let segmentedPadding: CGFloat = 2
    static let settingsPaneGap: CGFloat = 8
    static let settingsPaneRowGap: CGFloat = 9
    static let previewToolbarGap: CGFloat = 7
    static let hudGap: CGFloat = 12
    static let hudDotRing: CGFloat = 4
    static let onboardingTitleGap: CGFloat = 4
    static let onboardingSubGap: CGFloat = 14
    static let onboardingStepGap: CGFloat = 8
    static let onboardingStepTop: CGFloat = 14
    static let onboardingResultTop: CGFloat = 10
    static let smallButtonLine: CGFloat = 1
    static let cardBorder: CGFloat = 1
    static let dialogFooterGap: CGFloat = 8
    static let statusSubTop: CGFloat = 1
    static let rowTrailingGap: CGFloat = 8
    static let launchAppSquareFont: CGFloat = 1
    static let cardFillOpacity: Double = 0.58
    static let footerFillOpacity: Double = 0.28
    static let hoverFillOpacity: Double = 0.72
    static let codeFillOpacity: Double = 0.07
    static let disabledOpacity: Double = 0.55
    static let pressedOpacity: Double = 0.85
    static let sectionTracking: CGFloat = 0.8
    static let badgeTracking: CGFloat = 0.01
    static let buttonIcon: CGFloat = 12
    static let inlineIcon: CGFloat = 14
    static let securityIcon: CGFloat = 13
    static let statusIconGlyph: CGFloat = 15
    static let rowIconGlyph: CGFloat = 19
    static let badgeIcon: CGFloat = 10
    static let sectionTitleTop: CGFloat = 14
    static let onboardingCardWidth: CGFloat = 430
    static let onboardingCardPadding: CGFloat = 20
    static let onboardingTitleBottom: CGFloat = 4
    static let onboardingSubBottom: CGFloat = 14
    static let dialogTitleGap: CGFloat = 8
    static let dialogFooterTop: CGFloat = 12
    static let settingsPaneRadius: CGFloat = 10
    static let codeBlockRadius: CGFloat = 6
    static let previewToolbarHeight: CGFloat = 34
    static let previewClose: CGFloat = 24
    static let hudCapsuleHeight: CGFloat = 42
    static let hudTimerDigits: CGFloat = 13
    static let badgeTextMin: CGFloat = 10
    static let buttonSmallMin: CGFloat = 10
}

enum Shadow {
    static let panelRadius: CGFloat = 25
    static let panelY: CGFloat = 18
    static let panelAmbientRadius: CGFloat = 4
    static let panelAmbientY: CGFloat = 2
    static let softRadius: CGFloat = 9
    static let softY: CGFloat = 6
    static let dialogRadius: CGFloat = 22
    static let dialogY: CGFloat = 18
    static let hudRadius: CGFloat = 20
    static let hudY: CGFloat = 16
}

enum Motion {
    static let curve = Animation.timingCurve(0.25, 0.1, 0.25, 1)
    static let hover: Double = 0.12
    static let control: Double = 0.14
    static let state: Double = 0.18
    static let panel: Double = 0.24
    static let route: Double = 0.28
    static let onboarding: Double = 0.32
}
