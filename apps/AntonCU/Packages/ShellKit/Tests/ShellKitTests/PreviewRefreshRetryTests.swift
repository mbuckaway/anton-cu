//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@MainActor
@Suite(.serialized) struct PreviewRefreshRetryTests {
    @Test("preview-retry after unavailable issues one fetch and resumes the 1 Hz loop")
    func retryAfterUnavailableResumesLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(unavailableJSON), .ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(model.state == .unavailable)
        #expect(!driver.isWaiting)

        await model.handle("preview-retry")
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.state == .live)
        try await waitForPreview { driver.isWaiting }
        #expect(driver.intervals == [.seconds(1)])

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 3 && driver.isWaiting }
        #expect(model.state == .live)
    }

    @Test("preview-retry that still returns unavailable leaves the loop stopped")
    func retryStillUnavailableStaysStopped() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(unavailableJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(model.state == .unavailable)

        await model.retry()
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.state == .unavailable)
        #expect(!driver.isWaiting)

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("preview-retry replaces a running loop so one tick issues one fetch")
    func retryReplacesRunningLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        try await waitForPreview { driver.isWaiting }
        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 2 && driver.isWaiting }

        await model.retry()
        #expect(server.adminRequestCount(op: "preview.get") == 3)
        #expect(model.state == .live)
        try await waitForPreview { driver.isWaiting }

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 4 && driver.isWaiting }
        #expect(model.state == .live)
    }

    @Test("preview-retry-paused stays one-shot and does not restart the loop")
    func retryPausedStaysOneShot() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(unavailableJSON), .ok(pausedJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(model.state == .unavailable)

        await model.handle("preview-retry-paused")
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.pausedFrameData == Data("paused".utf8))
        #expect(model.state == .unavailable)
        #expect(!driver.isWaiting)
        #expect(driver.intervals.isEmpty)

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("hiding while an initial fetch is in flight starts no refresh loop")
    func hideDuringInitialOpenStartsNoLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)], delayMicroseconds: 50000)
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)

        let open = Task { await model.panelDidOpen() }
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 1 }
        model.panelDidHide()
        await open.value
        try await Task.sleep(for: .milliseconds(20))

        #expect(!driver.isWaiting)
        #expect(driver.intervals.isEmpty)
        #expect(!model.isVisible)
        #expect(server.adminRequestCount(op: "preview.get") == 1)
    }

    @Test("hiding while a refresh fetch is in flight stops the loop")
    func hideDuringRefreshFetchStopsLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)], delayMicroseconds: 50000)
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)

        await model.panelDidOpen()
        try await waitForPreview { driver.isWaiting }
        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 2 }
        model.panelDidHide()
        try await Task.sleep(for: .milliseconds(100))

        #expect(!driver.isWaiting)
        #expect(driver.intervals.count == 1)
        driver.tick()
        try await Task.sleep(for: .milliseconds(20))
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }
}
