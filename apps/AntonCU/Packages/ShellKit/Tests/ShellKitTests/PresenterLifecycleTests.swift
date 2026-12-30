//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct PresenterLifecycleTests {
    private func makeDefaults() -> UserDefaults {
        UserDefaults(suiteName: "io.github.mbuckaway.anton-cu.presenter.\(UUID().uuidString)") ?? .standard
    }

    @Test("hideAndClose clears preview frames and closes the shared client")
    func hideAndClose() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["preview.get"] = [
            .ok(#"{"ok":true,"state":"live","frame_base64":"aGVsbG8="}"#),
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()
        let presenter = PanelPresenter(client: client, defaults: makeDefaults())
        presenter.panelDidAppear()
        presenter.push(.computerApps)
        await presenter.preview.panelDidOpen()
        #expect(presenter.preview.frameData == Data("hello".utf8))
        #expect(await client.hasOpenConnection())

        await presenter.hideAndClose()

        #expect(!presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)
        #expect(presenter.preview.frameData == nil)
        #expect(presenter.preview.state == .waiting)
        #expect(await !client.hasOpenConnection())
    }

    @Test("panelDidAppear opens on dashboard and keeps the current route when already visible")
    func panelLifecycle() {
        let configuration = UDSClientConfiguration(socketPath: "/tmp/absent.sock", tokenPath: "/tmp/absent.token")
        let presenter = PanelPresenter(client: UDSClient(configuration: configuration), defaults: makeDefaults())

        presenter.panelDidAppear()
        #expect(presenter.isPanelVisible)
        #expect(presenter.currentRoute == .dashboard)
        presenter.push(.settingsUpdates)
        presenter.panelDidAppear()
        #expect(presenter.currentRoute == .settingsUpdates)
    }

    @Test("the AppKit host wires panel visibility and launch auto-open to the presenter")
    func hostWiring() throws {
        let hostSource = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Panel/PanelHostController.swift"
        )
        #expect(hostSource.contains("presenter.onPanelVisibilityChanged"))
        #expect(hostSource.contains("presenter.onRouteChanged"))
        #expect(hostSource.contains("window.orderFrontRegardless()"))
        let appSource = try RepoPaths.text(at: "apps/AntonCU/Sources/AntonCU/App.swift")
        #expect(appSource.contains("Task { await presenter.start() }"))
        #expect(appSource.contains("PanelHostController"))
    }
}
