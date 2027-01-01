//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import AppKit
import ShellKit
import Testing

@MainActor
struct StatusItemTests {
    @Test("the status item uses the Anton template image and its accessibility label")
    func statusItemUsesAntonTemplateImage() throws {
        _ = NSApplication.shared
        let controller = StatusItemController()
        defer { NSStatusBar.system.removeStatusItem(controller.statusItem) }
        let button = try #require(controller.statusItem.button)

        #expect(button.image?.isTemplate == true)
        #expect(button.accessibilityLabel() == "Anton-CU")
    }

    @Test("the status item click forwards to the injected action")
    func statusItemClickForwards() throws {
        _ = NSApplication.shared
        let controller = StatusItemController()
        defer { NSStatusBar.system.removeStatusItem(controller.statusItem) }
        let button = try #require(controller.statusItem.button)
        var clicks = 0
        controller.onClick = { clicks += 1 }

        button.performClick(nil)

        #expect(clicks == 1)
    }
}
