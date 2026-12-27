//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

/// Never ticks: the refresh loop exits at once, so these tests keep their exact request counts
/// without depending on wall-clock time.
private func frozenRefreshSleep(_: Duration) async throws {
    throw CancellationError()
}

@MainActor
@Suite(.serialized) struct PreviewRouteTests {
    private func makeServer(_ environment: TestEnvironment, replies: [FakeAdminReply]) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["preview.get"] = replies
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    @Test("ui07_operation_preview")
    func ui07_operation_preview() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [
            .ok(#"{"ok":true,"state":"live","frame_base64":"aGVsbG8="}"#),
        ])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)

        let registry = try RegistryFixture.load()
        let screen = try #require(registry.screens.first { $0.route == "07-operation-preview" })
        #expect(model.controls.map(\.a11y) == screen.controls.map(\.a11y))
        #expect(model.controls.map(\.role) == screen.controls.map(\.role))
        #expect(model.controls.map(\.copyKey) == screen.controls.map(\.copyKey))
        #expect(model.controls.count == 8)
        #expect(server.adminRequestCount(op: "preview.get") == 0)

        await model.panelDidOpen()

        #expect(server.adminRequestCount(op: "preview.get") == 1)
        #expect(model.state == .live)
        #expect(model.frameData == Data("hello".utf8))
        let paused = try #require(model.controls.first { $0.testID == "preview-paused" })
        let window = try #require(model.controls.first { $0.testID == "preview-window" })
        let retryPaused = try #require(model.controls.first { $0.testID == "preview-retry-paused" })
        let retry = try #require(model.controls.first { $0.testID == "preview-retry" })
        #expect(paused.a11y == "anton-cu.operation-preview.preview-paused")
        #expect(paused.a11y != window.a11y)
        #expect(retryPaused.a11y != retry.a11y)

        await model.retry()
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.state == .live)
        #expect(model.frameData == Data("hello".utf8))
        model.panelDidHide()
        #expect(model.frameData == nil)
        #expect(model.pausedFrameData == nil)
        #expect(model.state == .waiting)
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("a nil or unavailable frame renders unavailable and never keeps a stale image", arguments: [
        #"{"ok":true,"state":"unavailable"}"#,
        #"{"ok":true,"state":"live"}"#,
        #"{"ok":true,"state":"waiting"}"#,
    ])
    func missingFrameClearsStaleImage(replyJSON: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let live = #"{"ok":true,"state":"live","frame_base64":"aGVsbG8="}"#
        let server = try makeServer(environment, replies: [.ok(live), .ok(replyJSON)])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(model.frameData != nil)

        await model.handle("preview-retry")

        #expect(model.frameData == nil)
        let expected: PreviewState = replyJSON.contains("waiting") ? .waiting : .unavailable
        #expect(model.state == expected)
        #expect(model.controls.first { $0.testID == "preview-state-unavailable" }?.isOn == (expected == .unavailable))
        #expect(model.controls.first { $0.testID == "preview-retry" }?.isVisible == (expected == .unavailable))
    }

    @Test("a missing or unknown state renders unavailable", arguments: [
        #"{"ok":true}"#,
        #"{"ok":true,"state":"bogus"}"#,
    ])
    func unknownStateRendersUnavailable(replyJSON: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [.ok(replyJSON)])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)

        await model.panelDidOpen()

        #expect(model.state == .unavailable)
        #expect(model.frameData == nil)
        #expect(model.controls.first { $0.testID == "preview-retry" }?.isVisible == true)
    }

    @Test("retry issues exactly one preview.get and does not poll")
    func retryIssuesOneRequest() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [.ok(#"{"ok":true,"state":"unavailable"}"#)])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(server.adminRequestCount(op: "preview.get") == 1)

        await model.retry()
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        await Task.yield()
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("the paused surface keeps its own frame and never aliases the live preview")
    func pausedSurfaceSeparate() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [
            .ok(#"{"ok":true,"state":"waiting"}"#),
            .ok(#"{"ok":true,"state":"live","frame_base64":"cGF1c2Vk"}"#),
        ])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(model.state == .waiting)

        await model.handle("preview-retry-paused")

        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.frameData == nil)
        #expect(model.pausedFrameData == Data("paused".utf8))
        #expect(model.state == .waiting)
        #expect(model.controls.first { $0.testID == "preview-paused" }?.isVisible == true)
    }

    @Test("the preview is a floating surface, not a panel route entry")
    func floatingSurfaceNotOnRouteStack() throws {
        #expect(Route.operationPreview.isPanelRoute == false)
        var navigation = PanelNavigation()
        navigation.push(.operationPreview)
        #expect(navigation.current == .dashboard)
        let path = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewWindow.swift"
        let source = try RepoPaths.text(at: path)
        for token in ["Timer", "Task.sleep", "UserDefaults", "FileManager", "write(to:"] {
            #expect(!source.contains(token))
        }
        let previewSources = RepoPaths.swiftFiles(under: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview")
        #expect(previewSources.contains { $0.lastPathComponent == "PreviewRefresh.swift" })
        for file in previewSources {
            let text = try String(contentsOf: file, encoding: .utf8)
            for token in ["UserDefaults", "FileManager", "write(to:"] {
                #expect(!text.contains(token))
            }
        }
    }

    @Test("the default refresh sleep seam lives in PreviewRefresh.swift, not PreviewWindow.swift")
    func refreshSleepIsolatedInItsOwnFile() throws {
        let window = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewWindow.swift"
        )
        let refresh = try RepoPaths.text(
            at: "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewRefresh.swift"
        )
        #expect(window.contains("defaultRefreshSleep"))
        #expect(!window.contains("Task.sleep"))
        #expect(refresh.contains("func defaultRefreshSleep"))
        #expect(refresh.contains("Task.sleep(for: interval)"))
    }
}
