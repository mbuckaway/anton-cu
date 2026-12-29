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
            button.setAccessibilityIdentifier(StatusItemChrome.identifier)
            button.setAccessibilityLabel("Anton-CU")
        }
        setIcon(.shield)
    }

    func setIcon(_ icon: MenuBarIcon) {
        let symbol = switch icon {
        case .shield: "shield"
        case .grid: "square.grid.2x2"
        case .aMark: "a.square"
        }
        let image = NSImage(systemSymbolName: symbol, accessibilityDescription: "Anton-CU")
        image?.isTemplate = true
        statusItem.button?.image = image
    }

    @objc private func clicked() {
        onClick?()
    }
}
