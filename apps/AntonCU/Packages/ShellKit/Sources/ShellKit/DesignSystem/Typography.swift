//
// Copyright (c) 2026. All rights reserved.
//
import SwiftUI

extension Font {
    static var antonPanelTitle: Font {
        .title3.weight(.semibold)
    }

    static var antonPanelSubtitle: Font {
        .subheadline
    }

    static var antonOnboardingTitle: Font {
        .title2.weight(.semibold)
    }

    static var antonDialogTitle: Font {
        .headline.weight(.semibold)
    }

    static var antonRowTitle: Font {
        .headline
    }

    static var antonStatusRowTitle: Font {
        .callout.weight(.semibold)
    }

    static var antonButton: Font {
        .callout.weight(.semibold)
    }

    static var antonSmallButton: Font {
        .caption.weight(.semibold)
    }

    static var antonParagraph: Font {
        .callout
    }

    static var antonDialogBody: Font {
        .subheadline
    }

    static var antonRowSub: Font {
        .subheadline
    }

    static var antonSectionTitle: Font {
        .caption.weight(.bold)
    }

    static var antonBadge: Font {
        .caption.weight(.semibold)
    }

    static var antonTiny: Font {
        .footnote
    }

    static var antonCode: Font {
        .system(.caption, design: .monospaced)
    }

    static var antonHudTimer: Font {
        .system(.headline, design: .monospaced).monospacedDigit()
    }

    static var antonFooterVersion: Font {
        .system(.footnote, design: .monospaced)
    }
}
