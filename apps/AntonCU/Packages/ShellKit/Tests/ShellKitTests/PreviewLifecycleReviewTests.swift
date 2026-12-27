//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

/// Never ticks: the refresh loop exits at once, so these tests keep their exact request counts
/// without depending on wall-clock time.
private func frozenRefreshSleep(_: Duration) async throws {
    throw CancellationError()
}

@MainActor
@Suite(.serialized) struct PreviewLifecycleReviewTests {
    private func makeServer(_ environment: TestEnvironment, replies: [FakeAdminReply]) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["preview.get"] = replies
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    private let liveJSON = #"{"ok":true,"state":"live","frame_base64":"aGVsbG8="}"#
    private let waitingJSON = #"{"ok":true,"state":"waiting"}"#

    @Test("a failed or unavailable paused retry leaves the primary preview untouched", arguments: [
        FakeAdminReply.ok(#"{"ok":true,"state":"unavailable"}"#),
        FakeAdminReply.error("invalid_request"),
    ])
    func pausedFailureKeepsPrimary(pausedReply: FakeAdminReply) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [.ok(liveJSON), pausedReply])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(model.state == .live)
        #expect(model.frameData == Data("hello".utf8))

        await model.handle("preview-retry-paused")

        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.state == .live)
        #expect(model.frameData == Data("hello".utf8))
        #expect(model.pausedFrameData == nil)
    }

    @Test("preview-close dismisses without closing the shared UDSClient")
    func closeDoesNotCloseSharedClient() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [.ok(liveJSON), .ok(waitingJSON)])
        defer { server.stop() }
        let client = environment.client()
        let model = PreviewModel(client: client, refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(model.frameData == Data("hello".utf8))

        await model.handle("preview-close")

        #expect(model.frameData == nil)
        #expect(model.pausedFrameData == nil)
        #expect(model.state == .waiting)
        #expect(!model.isVisible)

        let second = PreviewModel(client: client, refreshSleep: frozenRefreshSleep)
        await second.panelDidOpen()
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(second.state == .waiting)
    }

    @Test("panelDidHide clears frames and blocks requests while hidden")
    func hideClearsFramesAndBlocksRequests() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makeServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let model = PreviewModel(client: environment.client(), refreshSleep: frozenRefreshSleep)
        await model.panelDidOpen()
        #expect(model.frameData != nil)

        model.panelDidHide()
        await model.retry()
        await model.retryPaused()

        #expect(model.frameData == nil)
        #expect(model.pausedFrameData == nil)
        #expect(model.state == .waiting)
        #expect(server.adminRequestCount(op: "preview.get") == 1)
    }

    @Test("the preview view loads on open and clears on disappear")
    func viewLifecycleWired() throws {
        let path = "apps/AntonCU/Packages/ShellKit/Sources/ShellKit/Preview/PreviewWindow.swift"
        let source = try RepoPaths.text(at: path)
        #expect(source.contains(".task { await model.panelDidOpen() }"))
        #expect(source.contains(".onDisappear { model.panelDidHide() }"))
    }
}
