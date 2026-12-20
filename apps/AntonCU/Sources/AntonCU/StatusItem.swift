//
// Copyright (c) 2026. All rights reserved.
//
import ShellKit
import SwiftUI

struct StatusItemLabel: View {
    var body: some View {
        Image(systemName: "shield")
            .accessibilityIdentifier(StatusItemChrome.identifier)
    }
}

enum StatusItemChrome {
    static let identifier = "chrome.status-item"
}
