//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

/// Deterministic replacement for the preview refresh loop's sleep, so a refresh tick happens only
/// when the test drives it (no wall-clock dependency). Each pending sleep is keyed so cancelling an
/// old loop never resumes the continuation of a newer one.
@MainActor
final class PreviewTickDriver {
    private var pending: [Int: CheckedContinuation<Void, Error>] = [:]
    private var nextID = 0
    private(set) var intervals: [Duration] = []

    var isWaiting: Bool {
        !pending.isEmpty
    }

    func sleep(_ interval: Duration) async throws {
        intervals.append(interval)
        try Task.checkCancellation()
        let id = nextID
        nextID += 1
        try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Void, Error>) in
                pending[id] = continuation
            }
        } onCancel: {
            Task { @MainActor in self.cancel(id: id) }
        }
    }

    func tick() {
        let current = pending
        pending.removeAll()
        for continuation in current.values {
            continuation.resume()
        }
    }

    func cancel(id: Int) {
        guard let continuation = pending.removeValue(forKey: id) else { return }
        continuation.resume(throwing: CancellationError())
    }
}

/// Poll a main-actor predicate with short hops; never asserts on the sleep duration itself.
@MainActor
func waitForPreview(
    _ condition: () -> Bool,
    attempts: Int = 400,
    step: Duration = .milliseconds(5)
) async throws {
    for _ in 0 ..< attempts {
        if condition() {
            return
        }
        try await Task.sleep(for: step)
    }
}

let liveJSON = #"{"ok":true,"state":"live","frame_base64":"aGVsbG8="}"#
let waitingJSON = #"{"ok":true,"state":"waiting"}"#
let unavailableJSON = #"{"ok":true,"state":"unavailable"}"#
let pausedJSON = #"{"ok":true,"state":"live","frame_base64":"cGF1c2Vk"}"#

@MainActor
func makePreviewServer(
    _ environment: TestEnvironment,
    replies: [FakeAdminReply],
    delayMicroseconds: UInt32 = 0
) throws -> FakeRuntimeServer {
    var configuration = FakeRuntimeConfiguration()
    configuration.adminReplies["preview.get"] = replies
    configuration.adminDelayMicroseconds = delayMicroseconds
    let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
    server.start()
    return server
}

@MainActor
func makePreviewModel(
    _ environment: TestEnvironment,
    driver: PreviewTickDriver,
    interval: Duration = .seconds(1)
) -> PreviewModel {
    let sleep: @Sendable (Duration) async throws -> Void = { duration in
        try await driver.sleep(duration)
    }
    return PreviewModel(client: environment.client(), refreshInterval: interval, refreshSleep: sleep)
}

@MainActor
@Suite(.serialized) struct PreviewRefreshLoopTests {
    @Test("open fetches once immediately then one preview.get per 1 s tick")
    func openFetchesImmediatelyThenOncePerTick() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(server.adminRequestCount(op: "preview.get") == 1)
        #expect(model.state == .live)
        try await waitForPreview { driver.isWaiting }
        #expect(driver.intervals == [.seconds(1)])

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 2 && driver.isWaiting }
        #expect(model.state == .live)
        #expect(model.frameData == Data("hello".utf8))

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 3 }
        try await waitForPreview { driver.intervals.count == 3 }
        #expect(driver.intervals == [.seconds(1), .seconds(1), .seconds(1)])
    }

    @Test("the refresh loop sleeps the injected interval", arguments: [
        Duration.milliseconds(250), .seconds(1), .seconds(60),
    ])
    func sleepsInjectedInterval(interval: Duration) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver, interval: interval)
        defer { model.panelDidHide() }

        await model.panelDidOpen()

        try await waitForPreview { driver.isWaiting }
        #expect(driver.intervals == [interval])
    }

    @Test("panelDidHide cancels the refresh loop and a later tick sends no request")
    func hideStopsRefreshLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)

        await model.panelDidOpen()
        try await waitForPreview { driver.isWaiting }
        model.panelDidHide()
        try await waitForPreview { !driver.isWaiting }

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))

        #expect(server.adminRequestCount(op: "preview.get") == 1)
        #expect(model.state == .waiting)
        #expect(model.frameData == nil)
        #expect(!model.isVisible)
    }

    @Test("preview-close cancels the running refresh loop")
    func closeStopsRefreshLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)

        await model.panelDidOpen()
        try await waitForPreview { driver.isWaiting }
        await model.handle("preview-close")
        try await waitForPreview { !driver.isWaiting }

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))

        #expect(server.adminRequestCount(op: "preview.get") == 1)
        #expect(!model.isVisible)
        #expect(model.state == .waiting)
    }

    @Test("a waiting reply keeps the loop ticking at 1 Hz")
    func waitingReplyKeepsTicking() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(waitingJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(model.state == .waiting)
        try await waitForPreview { driver.isWaiting }

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 2 && driver.isWaiting }
        #expect(model.state == .waiting)
        #expect(model.frameData == nil)

        driver.tick()
        try await waitForPreview { server.adminRequestCount(op: "preview.get") == 3 }
        #expect(model.state == .waiting)
    }

    @Test("an unavailable reply stops the loop and further ticks send no request")
    func unavailableReplyStopsLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON), .ok(unavailableJSON)])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        #expect(model.state == .live)
        try await waitForPreview { driver.isWaiting }

        driver.tick()
        try await waitForPreview { model.state == .unavailable }
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.frameData == nil)
        #expect(!driver.isWaiting)
        #expect(driver.intervals.count == 1)

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("a transport error reply stops the loop and further ticks send no request")
    func errorReplyStopsLoop() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let server = try makePreviewServer(environment, replies: [.ok(liveJSON), .error("invalid_request")])
        defer { server.stop() }
        let driver = PreviewTickDriver()
        let model = makePreviewModel(environment, driver: driver)
        defer { model.panelDidHide() }

        await model.panelDidOpen()
        try await waitForPreview { driver.isWaiting }

        driver.tick()
        try await waitForPreview { model.state == .unavailable }
        #expect(server.adminRequestCount(op: "preview.get") == 2)
        #expect(model.frameData == nil)
        #expect(!driver.isWaiting)

        driver.tick()
        try await Task.sleep(for: .milliseconds(20))
        #expect(server.adminRequestCount(op: "preview.get") == 2)
    }

    @Test("the default refresh sleep waits for the interval")
    func defaultRefreshSleepWaits() async throws {
        let clock = ContinuousClock()
        let start = clock.now

        try await defaultRefreshSleep(.milliseconds(10))

        #expect(start.duration(to: clock.now) >= .milliseconds(10))
    }

    @Test("the default refresh sleep throws CancellationError when cancelled")
    func defaultRefreshSleepHonoursCancellation() async {
        let task = Task {
            try await defaultRefreshSleep(.seconds(60))
        }

        task.cancel()
        await #expect(throws: CancellationError.self) {
            try await task.value
        }
    }
}
