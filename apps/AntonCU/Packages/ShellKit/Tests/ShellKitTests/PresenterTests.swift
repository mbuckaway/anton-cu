//
import CoreGraphics
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@MainActor
struct PresenterTests {
    private func makeDefaults() -> UserDefaults {
        let suite = "io.github.mbuckaway.anton-cu.tests.\(UUID().uuidString)"
        return UserDefaults(suiteName: suite) ?? .standard
    }

    private func makePresenter() -> PanelPresenter {
        let configuration = UDSClientConfiguration(
            socketPath: "/tmp/antoncu-missing.sock",
            tokenPath: "/tmp/antoncu-missing.token"
        )
        return PanelPresenter(client: UDSClient(configuration: configuration), defaults: makeDefaults())
    }

    @Test("ui10_presenter_and_status_item")
    func ui10_presenter_and_status_item() {
        let presenter = makePresenter()

        #expect(presenter.statusItemCount == 1)
        #expect(presenter.hasDropdownMenu == false)
        #expect(presenter.isPanelVisible == false)

        presenter.statusItemClicked()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)

        presenter.statusItemClicked()
        #expect(!presenter.isPanelVisible)

        presenter.show(.dashboard)
        presenter.push(.computerApps)
        presenter.push(.settingsUpdates)
        #expect(presenter.currentRoute == .settingsUpdates)
        #expect(presenter.pop() == .computerApps)
        #expect(presenter.pop() == .dashboard)

        presenter.push(.computerApps)
        presenter.raiseOnboarding(from: .computerApps)
        #expect(presenter.isOnboardingVisible)
        #expect(presenter.rememberedDestination == .computerApps)
        #expect(presenter.dismissOnboarding() == .computerApps)
        #expect(!presenter.isOnboardingVisible)
        #expect(presenter.currentRoute == .computerApps)
    }

    @Test("toggles the panel from the status item with no dropdown")
    func togglePanelWithNoDropdown() {
        let presenter = makePresenter()

        presenter.toggle()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)
        presenter.toggle()
        #expect(!presenter.isPanelVisible)
        #expect(presenter.hasDropdownMenu == false)
        let appSources = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
        let containsMenu = appSources.contains { file in
            ((try? String(contentsOf: file, encoding: .utf8)) ?? "").contains("NSMenu")
        }
        #expect(!containsMenu)
    }

    @Test("caps reconnect backoff and connection attempts")
    func reconnectUsesBoundedBackoff() {
        let configuration = UDSClientConfiguration(
            socketPath: "socket",
            tokenPath: "token",
            maxConnectAttempts: 3,
            baseRetryDelay: .milliseconds(150),
            maxRetryDelay: .seconds(2)
        )

        #expect(configuration.retryDelay(afterAttempt: 1) == .milliseconds(150))
        #expect(configuration.retryDelay(afterAttempt: 4) == .milliseconds(1200))
        #expect(configuration.retryDelay(afterAttempt: 5) == .seconds(2))
        #expect(configuration.retryDelay(afterAttempt: 50) == .seconds(2))
        #expect(configuration.maxConnectAttempts == 3)
    }

    @Test("keeps the shell free of service-state writes")
    func noServiceStateWrite() throws {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        let writeTokens = [".write(to:", "createFile(", "createDirectory(", "removeItem("]
        var hits: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            for token in writeTokens where text.contains(token) {
                hits.append("\(file.lastPathComponent):\(token)")
            }
        }
        #expect(hits.isEmpty)
    }

    @Test("keeps chrome identifiers host-owned and never adds the theme toggle")
    func chromeIdsAreHostOwned() throws {
        let files = RepoPaths.swiftFiles(under: "apps/AntonCU/Sources")
            + RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources")
        var hits: [String] = []
        for file in files {
            let text = try String(contentsOf: file, encoding: .utf8)
            if text.contains("chrome.toggle-theme") {
                hits.append(file.lastPathComponent)
            }
        }
        #expect(hits.isEmpty)
        #expect(try !(RepoPaths.text(at: "apps/AntonCU/Sources/AntonCU/App.swift")).contains("NSMenu"))
    }

    @Test("anchors the panel top edge at the visible frame and clamps horizontally")
    func panelGeometryAnchorsAndClamps() {
        let visible = CGRect(x: 0, y: 0, width: 1440, height: 900)
        let frame = PanelGeometry.frame(route: .dashboard, statusItemTrailingEdge: 1300, visibleFrame: visible)

        let expectedX: CGFloat = 880
        #expect(frame.size == CGSize(width: 420, height: 736))
        #expect(frame.maxY == visible.maxY)
        #expect(frame.minX == expectedX)
        #expect(frame.minX <= visible.maxX - 8)

        let clamped = PanelGeometry.frame(route: .settingsUpdates, statusItemTrailingEdge: 2500, visibleFrame: visible)
        #expect(clamped.minX == visible.maxX - 8)
        let narrow = PanelGeometry.frame(route: .computerApps, statusItemTrailingEdge: 100, visibleFrame: visible)
        #expect(narrow.minX == visible.minX + 8)
        let short = PanelGeometry.frame(
            route: .securityLocalOnly,
            statusItemTrailingEdge: 1300,
            visibleFrame: CGRect(x: 0, y: 0, width: 1440, height: 500)
        )
        let expectedShortHeight: CGFloat = 484
        #expect(short.height == expectedShortHeight)
        #expect(short.maxY == 500)
    }

    @Test("uses the frozen non-activating panel style")
    func panelStyleIsNonActivating() {
        #expect(PanelWindowStyle.styleMask.contains(.nonactivatingPanel))
        #expect(PanelWindowStyle.styleMask.contains(.borderless))
        #expect(PanelWindowStyle.isFloatingPanel)
        #expect(PanelWindowStyle.collectionBehavior.contains(.moveToActiveSpace))
        #expect(PanelWindowStyle.collectionBehavior.contains(.fullScreenAuxiliary))
        #expect(!PanelWindowStyle.collectionBehavior.contains(.canJoinAllSpaces))
        #expect(!PanelWindowStyle.hidesOnDeactivate)
        #expect(!PanelWindowStyle.isReleasedWhenClosed)
    }
}
