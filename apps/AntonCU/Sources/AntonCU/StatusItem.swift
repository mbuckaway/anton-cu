//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import ShellKit

public enum StatusItemChrome {
    public static let identifier = "chrome.status-item"
}

@MainActor
final class StatusItemController: NSObject {
    let statusItem: NSStatusItem
    var onClick: (() -> Void)?

    override init() {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        super.init()
        if let button = statusItem.button {
            button.imagePosition = .imageOnly
            button.target = self
            button.action = #selector(clicked)
            button.sendAction(on: [.leftMouseDown])
            button.setAccessibilityIdentifier(StatusItemChrome.identifier)
            button.setAccessibilityLabel("Anton-CU")
            button.image = AntonMarkAsset.templateImage
        }
    }

    @objc private func clicked() {
        onClick?()
    }
}
