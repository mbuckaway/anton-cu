//
// Copyright (c) 2026. All rights reserved.
//
import ShellKit
import SwiftUI

/// The single menu-bar status item's label. There is no dropdown menu; the panel is the menu.
struct StatusItemLabel: View {
    var body: some View {
        Image(systemName: "shield")
            .accessibilityIdentifier(StatusItemChrome.identifier)
    }
}

enum StatusItemChrome {
    static let identifier = "chrome.status-item"
}
