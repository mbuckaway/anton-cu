//
// Copyright (c) 2026. All rights reserved.
//
import AppKit
import Foundation
@testable import ShellKit
import Testing

@MainActor
struct PanelWindowTests {
    private func keyEvent(
        characters: String, keyCode: UInt16, modifiers: NSEvent.ModifierFlags = []
    ) throws -> NSEvent {
        try #require(NSEvent.keyEvent(
            with: .keyDown,
            location: .zero,
            modifierFlags: modifiers,
            timestamp: 0,
            windowNumber: 0,
            context: nil,
            characters: characters,
            charactersIgnoringModifiers: characters,
            isARepeat: false,
            keyCode: keyCode
        ))
    }

    @Test("Escape and cancelOperation dismiss the panel")
    func escapeDismissesPanel() throws {
        _ = NSApplication.shared
        let window = PanelWindow(route: .dashboard)
        var dismissals = 0
        window.onDismiss = { dismissals += 1 }

        let escape = try keyEvent(characters: "\u{1b}", keyCode: 53)
        window.cancelOperation(nil)
        window.keyDown(with: escape)

        #expect(dismissals == 2)
    }

    @Test("other keys pass through keyDown without dismissing")
    func otherKeyPassesThrough() throws {
        _ = NSApplication.shared
        let window = PanelWindow(route: .dashboard)
        var dismissals = 0
        window.onDismiss = { dismissals += 1 }

        let key = try keyEvent(characters: "a", keyCode: 0)
        window.keyDown(with: key)

        #expect(dismissals == 0)
    }

    @Test("command-comma opens settings and command-w closes the window")
    func commandChordsRouteToHostActions() throws {
        _ = NSApplication.shared
        let window = PanelWindow(route: .dashboard)
        var settings = 0
        var closes = 0
        window.onSettings = { settings += 1 }
        window.onCloseWindow = { closes += 1 }

        let comma = try window.performKeyEquivalent(
            with: keyEvent(characters: ",", keyCode: 43, modifiers: .command)
        )
        let close = try window.performKeyEquivalent(
            with: keyEvent(characters: "w", keyCode: 13, modifiers: .command)
        )
        let other = try window.performKeyEquivalent(
            with: keyEvent(characters: "q", keyCode: 12, modifiers: .command)
        )

        #expect(comma)
        #expect(close)
        #expect(!other)
        #expect(settings == 1)
        #expect(closes == 1)
    }
}
