//
// Copyright (c) 2026. All rights reserved.
//
@testable import AntonCU
import AppKit
import CoreGraphics
import Foundation
import ShellKit
import Testing

private enum WindowRepo {
    static func root(file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file).deletingLastPathComponent()
        let marker = "docs/ui-control-registry.json"
        while url.path != "/" {
            if FileManager.default.fileExists(atPath: url.appendingPathComponent(marker).path) {
                return url
            }
            url.deleteLastPathComponent()
        }
        return url
    }

    static func text(_ relativePath: String, file: String = #filePath) throws -> String {
        try String(contentsOf: root(file: file).appendingPathComponent(relativePath), encoding: .utf8)
    }
}

private final class TestDefaults {
    let suiteName: String
    let defaults: UserDefaults

    init() {
        suiteName = "AntonCU.RecordingHudWindowTests.\(UUID().uuidString)"
        defaults = UserDefaults(suiteName: suiteName)!
        defaults.removePersistentDomain(forName: suiteName)
    }

    func cleanUp() {
        defaults.removePersistentDomain(forName: suiteName)
    }
}

@MainActor
private func makeHudWindow(
    defaults: UserDefaults,
    visibleFrame: CGRect,
    clock: @escaping () -> UInt64 = { 1_700_000_000_000 }
) -> RecordingHudWindow {
    let client = UDSClient(configuration: .applicationDefault)
    let model = RecordingHudModel(client: client, now: clock)
    return RecordingHudWindow(model: model, visibleFrame: { visibleFrame }, defaults: defaults)
}

@MainActor
private func persistedOrigin(_ defaults: UserDefaults) -> CGPoint {
    let x = defaults.double(forKey: RecordingHudWindow.originXKey)
    return CGPoint(x: x, y: defaults.double(forKey: RecordingHudWindow.originYKey))
}

@MainActor
struct RecordingHudWindowTests {
    private let visibleFrame = CGRect(x: 0, y: 0, width: 1440, height: 900)

    @Test("uses the non-activating borderless status-bar panel style")
    func nonActivatingStyle() {
        #expect(RecordingHudWindowStyle.styleMask == [.borderless, .nonactivatingPanel])
        #expect(RecordingHudWindowStyle.isFloatingPanel)
        #expect(RecordingHudWindowStyle.level == .statusBar)
        #expect(RecordingHudWindowStyle.collectionBehavior.contains(.moveToActiveSpace))
        #expect(RecordingHudWindowStyle.collectionBehavior.contains(.fullScreenAuxiliary))
        #expect(!RecordingHudWindowStyle.collectionBehavior.contains(.canJoinAllSpaces))
        #expect(!RecordingHudWindowStyle.hidesOnDeactivate)
        #expect(!RecordingHudWindowStyle.isReleasedWhenClosed)
    }

    @Test("anchors bottom-centre 54 pt above the visible frame and clamps to the 8 pt inset")
    func anchorBottomCentreAndClamp() {
        let frame = RecordingHudGeometry.anchor(in: visibleFrame)
        #expect(frame.size == CGSize(width: Route.recordingHud.width, height: Route.recordingHud.height))
        #expect(frame.minY == visibleFrame.minY + 54)
        #expect(frame.midX == visibleFrame.midX)
        #expect(frame.minX == visibleFrame.midX - Route.recordingHud.width / 2)
        #expect(frame.minX >= visibleFrame.minX + 8)
        #expect(frame.maxX <= visibleFrame.maxX - 8)

        let short = CGRect(x: 0, y: 0, width: 1440, height: 80)
        let clampedTop = RecordingHudGeometry.anchor(in: short)
        #expect(clampedTop.maxY == short.maxY - 8)
        #expect(clampedTop.midX == short.midX)

        let narrow = CGRect(x: 1200, y: 100, width: 200, height: 120)
        let clampedLeft = RecordingHudGeometry.anchor(in: narrow)
        #expect(clampedLeft.minX == narrow.minX + 8)
        #expect(clampedLeft.minY == narrow.minY + 54)
    }

    @Test(
        "nudges 8 pt, or 1 pt with Shift",
        arguments: [
            (RecordingHudDirection.left, false, -8.0, 0.0),
            (RecordingHudDirection.left, true, -1.0, 0.0),
            (RecordingHudDirection.right, false, 8.0, 0.0),
            (RecordingHudDirection.right, true, 1.0, 0.0),
            (RecordingHudDirection.up, false, 0.0, 8.0),
            (RecordingHudDirection.up, true, 0.0, 1.0),
            (RecordingHudDirection.down, false, 0.0, -8.0),
            (RecordingHudDirection.down, true, 0.0, -1.0),
        ]
    )
    func nudgesByDirection(
        direction: RecordingHudDirection, shift: Bool, dx: CGFloat, dy: CGFloat
    ) {
        let base = RecordingHudGeometry.anchor(in: visibleFrame)
        let nudged = RecordingHudGeometry.nudged(base, direction: direction, shift: shift, in: visibleFrame)
        #expect(nudged.origin.x == base.origin.x + dx)
        #expect(nudged.origin.y == base.origin.y + dy)
        #expect(nudged.size == base.size)
    }

    @Test("clamps nudges inside the 8 pt inset on every edge")
    func nudgesClamp() {
        let size = CGSize(width: Route.recordingHud.width, height: Route.recordingHud.height)
        let leftEdge = CGRect(x: visibleFrame.minX + 8, y: 100, width: size.width, height: size.height)
        let nudgedLeft = RecordingHudGeometry.nudged(
            leftEdge, direction: .left, shift: false, in: visibleFrame
        )
        #expect(nudgedLeft.minX == visibleFrame.minX + 8)

        let rightEdge = CGRect(
            x: visibleFrame.maxX - 8 - size.width, y: 100, width: size.width, height: size.height
        )
        let nudgedRight = RecordingHudGeometry.nudged(
            rightEdge, direction: .right, shift: false, in: visibleFrame
        )
        #expect(nudgedRight.maxX == visibleFrame.maxX - 8)

        let bottomEdge = CGRect(x: 100, y: visibleFrame.minY + 8, width: size.width, height: size.height)
        let nudgedDown = RecordingHudGeometry.nudged(
            bottomEdge, direction: .down, shift: false, in: visibleFrame
        )
        #expect(nudgedDown.minY == visibleFrame.minY + 8)

        let topEdge = CGRect(
            x: 100, y: visibleFrame.maxY - 8 - size.height, width: size.width, height: size.height
        )
        let nudgedUp = RecordingHudGeometry.nudged(
            topEdge, direction: .up, shift: false, in: visibleFrame
        )
        #expect(nudgedUp.maxY == visibleFrame.maxY - 8)
    }

    @Test("maps arrow key codes to nudge directions", arguments: [
        (UInt16(123), RecordingHudDirection.left),
        (UInt16(124), RecordingHudDirection.right),
        (UInt16(125), RecordingHudDirection.down),
        (UInt16(126), RecordingHudDirection.up),
    ])
    func mapsArrowKeys(keyCode: UInt16, expected: RecordingHudDirection) {
        #expect(RecordingHudDirection(keyCode: keyCode) == expected)
    }

    @Test("ignores non-arrow key codes")
    func ignoresNonArrowKeys() {
        #expect(RecordingHudDirection(keyCode: 0) == nil)
        #expect(RecordingHudDirection(keyCode: 36) == nil)
    }

    @Test(
        "Escape and Return cancel the open discard confirmation",
        arguments: [UInt16(53), UInt16(36), UInt16(76)]
    )
    func dialogKeysCancelDiscard(keyCode: UInt16) {
        let command = RecordingHudKeyCommand(
            keyCode: keyCode, shift: false, isDiscardConfirmOpen: true
        )
        #expect(command == .cancelDiscard)
    }

    @Test(
        "Escape and Return do nothing outside the discard confirmation",
        arguments: [UInt16(53), UInt16(36), UInt16(76)]
    )
    func dialogKeysIgnoredOutsideConfirmation(keyCode: UInt16) {
        let command = RecordingHudKeyCommand(
            keyCode: keyCode, shift: false, isDiscardConfirmOpen: false
        )
        #expect(command == nil)
    }

    @Test(
        "maps arrow keys to nudges with a fine step while Shift is held",
        arguments: [
            (UInt16(123), false, RecordingHudKeyCommand.nudge(.left, shift: false)),
            (UInt16(124), true, RecordingHudKeyCommand.nudge(.right, shift: true)),
            (UInt16(125), false, RecordingHudKeyCommand.nudge(.down, shift: false)),
            (UInt16(126), true, RecordingHudKeyCommand.nudge(.up, shift: true)),
        ]
    )
    func arrowKeysMapToNudgeCommands(
        keyCode: UInt16, shift: Bool, expected: RecordingHudKeyCommand
    ) {
        let command = RecordingHudKeyCommand(
            keyCode: keyCode, shift: shift, isDiscardConfirmOpen: false
        )
        #expect(command == expected)
    }

    @Test(
        "Escape and Return cancel the dialog when the HUD is key",
        arguments: [UInt16(36), UInt16(76), UInt16(53)]
    )
    func keyDownCancelsDiscardConfirmation(keyCode: UInt16) async throws {
        _ = NSApplication.shared
        let store = TestDefaults()
        defer { store.cleanUp() }
        let client = UDSClient(configuration: .applicationDefault)
        let model = RecordingHudModel(client: client, now: { 1_700_000_000_000 })
        let window = RecordingHudWindow(model: model, visibleFrame: { visibleFrame }, defaults: store.defaults)
        defer { window.updateVisibility(isLive: false) }
        await model.handle("discard-recording")
        #expect(model.mode == .discardConfirm)
        let event = try #require(NSEvent.keyEvent(
            with: .keyDown,
            location: .zero,
            modifierFlags: [],
            timestamp: 0,
            windowNumber: window.windowNumber,
            context: nil,
            characters: "\r",
            charactersIgnoringModifiers: "\r",
            isARepeat: false,
            keyCode: keyCode
        ))

        window.keyDown(with: event)
        try await Task.sleep(for: .milliseconds(20))

        #expect(model.mode == .recording)
    }

    @Test("creates a key-capable non-main panel anchored above the bottom edge")
    func panelPropertiesAndAnchor() {
        _ = NSApplication.shared
        let store = TestDefaults()
        defer { store.cleanUp() }
        let window = makeHudWindow(defaults: store.defaults, visibleFrame: visibleFrame)
        defer { window.updateVisibility(isLive: false) }

        #expect(window.canBecomeKey)
        #expect(!window.canBecomeMain)
        #expect(window.becomesKeyOnlyIfNeeded)
        #expect(window.isFloatingPanel)
        #expect(window.level == .statusBar)
        #expect(!window.hidesOnDeactivate)
        #expect(!window.isReleasedWhenClosed)
        #expect(window.styleMask == [.borderless, .nonactivatingPanel])
        #expect(!window.collectionBehavior.contains(.canJoinAllSpaces))
        #expect(window.frame.minY == visibleFrame.minY + 54)
        #expect(abs(window.frame.midX - visibleFrame.midX) <= 0.5)
        #expect(window.frame.size == CGSize(width: Route.recordingHud.width, height: Route.recordingHud.height))
    }

    @Test("orders the panel in while live and out when idle")
    func visibilityFollowsLiveness() {
        _ = NSApplication.shared
        let store = TestDefaults()
        defer { store.cleanUp() }
        let window = makeHudWindow(defaults: store.defaults, visibleFrame: visibleFrame)
        defer { window.updateVisibility(isLive: false) }

        window.updateVisibility(isLive: true)
        #expect(window.isVisible)

        window.updateVisibility(isLive: false)
        #expect(!window.isVisible)
    }

    @Test("moves the panel by arrow-key nudges and clamped grip drags")
    func nudgeAndDrag() {
        _ = NSApplication.shared
        let store = TestDefaults()
        defer { store.cleanUp() }
        let window = makeHudWindow(defaults: store.defaults, visibleFrame: visibleFrame)
        defer { window.updateVisibility(isLive: false) }
        let start = window.frame

        window.nudge(.right, shift: false)
        #expect(window.frame.origin.x == start.origin.x + 8)
        #expect(window.frame.origin.y == start.origin.y)

        window.nudge(.up, shift: true)
        #expect(window.frame.origin.x == start.origin.x + 8)
        #expect(window.frame.origin.y == start.origin.y + 1)

        window.dragGrip(to: CGSize(width: 40, height: -20))
        #expect(window.frame.origin.x == start.origin.x + 48)
        #expect(window.frame.origin.y == start.origin.y + 21)
        window.endGripDrag()

        window.dragGrip(to: CGSize(width: -10000, height: 10000))
        #expect(window.frame.minX == visibleFrame.minX + 8)
        #expect(window.frame.minY == visibleFrame.minY + 8)
        window.endGripDrag()
    }

    @Test("the HUD window and app delegate never activate the app")
    func neverActivatesApp() throws {
        let windowSource = try WindowRepo.text("apps/AntonCU/Sources/AntonCU/RecordingHudWindow.swift")
        let appSource = try WindowRepo.text("apps/AntonCU/Sources/AntonCU/App.swift")
        #expect(!windowSource.contains("NSApp.activate"))
        #expect(!appSource.contains("NSApp.activate"))
        #expect(!windowSource.contains("activate(ignoringOtherApps"))
        #expect(!appSource.contains("activate(ignoringOtherApps"))
    }

    @Test("the app delegate hosts the recording HUD window and refreshes its status")
    func appWiring() throws {
        let appSource = try WindowRepo.text("apps/AntonCU/Sources/AntonCU/App.swift")
        #expect(appSource.contains("RecordingHudWindow(model: presenter.hud"))
        #expect(appSource.contains("presenter.hud.refreshStatus()"))
    }
}

@MainActor
struct RecordingHudOriginPersistenceTests {
    private let visibleFrame = CGRect(x: 0, y: 0, width: 1440, height: 900)
    private func withHudWindow(savedOrigin: CGPoint? = nil, _ body: (RecordingHudWindow, UserDefaults) -> Void) {
        _ = NSApplication.shared
        let store = TestDefaults()
        defer { store.cleanUp() }
        if let savedOrigin {
            store.defaults.set(Double(savedOrigin.x), forKey: RecordingHudWindow.originXKey)
            store.defaults.set(Double(savedOrigin.y), forKey: RecordingHudWindow.originYKey)
        }
        let window = makeHudWindow(defaults: store.defaults, visibleFrame: visibleFrame)
        defer { window.updateVisibility(isLive: false) }
        body(window, store.defaults)
    }

    @Test("persists the HUD origin when nudged")
    func nudgePersistsOrigin() {
        withHudWindow { window, defaults in
            window.nudge(.right, shift: false)
            #expect(persistedOrigin(defaults) == window.frame.origin)
        }
    }

    @Test("restores the nudged origin in a new window created with the same defaults")
    func relaunchRestoresPersistedOrigin() {
        withHudWindow { first, defaults in
            first.nudge(.left, shift: false)
            first.nudge(.up, shift: false)
            let expected = first.frame.origin
            let second = makeHudWindow(defaults: defaults, visibleFrame: visibleFrame)
            defer { second.updateVisibility(isLive: false) }
            #expect(second.frame.origin == expected)
            #expect(second.frame.size == first.frame.size)
        }
    }

    @Test("restores a saved far-off-screen origin clamped to the 8 pt inset")
    func restoresOffscreenOriginClamped() {
        withHudWindow(savedOrigin: CGPoint(x: 5000, y: -5000)) { window, _ in
            #expect(window.frame.maxX == visibleFrame.maxX - 8)
            #expect(window.frame.minY == visibleFrame.minY + 8)
            #expect(window.frame.size == CGSize(width: Route.recordingHud.width, height: Route.recordingHud.height))
        }
    }

    @Test("persists a shift nudge at 1 pt resolution")
    func shiftNudgePersistsFineOrigin() {
        withHudWindow { window, defaults in
            let start = window.frame.origin
            window.nudge(.right, shift: true)
            #expect(window.frame.origin.x == start.x + 1)
            #expect(window.frame.origin.y == start.y)
            #expect(persistedOrigin(defaults) == CGPoint(x: start.x + 1, y: start.y))
        }
    }

    @Test("persists the dragged grip origin")
    func dragGripPersistsOrigin() {
        withHudWindow { window, defaults in
            window.dragGrip(to: CGSize(width: 40, height: -20))
            window.endGripDrag()
            #expect(persistedOrigin(defaults) == window.frame.origin)
        }
    }

    @Test("anchors bottom-centre when no origin has been saved")
    func anchorsWithoutSavedOrigin() {
        withHudWindow { window, defaults in
            #expect(window.frame.minY == visibleFrame.minY + 54)
            #expect(abs(window.frame.midX - visibleFrame.midX) <= 0.5)
            #expect(defaults.object(forKey: RecordingHudWindow.originXKey) == nil)
            #expect(defaults.object(forKey: RecordingHudWindow.originYKey) == nil)
        }
    }
}
