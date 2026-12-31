//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit

@MainActor
final class PermissionGuideTaskSink {
    private(set) var bodies: [@MainActor () async -> Void] = []

    func submit(_ body: @escaping @MainActor () async -> Void) -> Task<Void, Never>? {
        bodies.append(body)
        return nil
    }

    func run(at index: Int) async {
        guard bodies.indices.contains(index) else { return }
        await bodies[index]()
    }
}

@MainActor
final class PermissionGuideSleeper {
    private(set) var durations: [Duration] = []
    private let throwAfter: Int?
    private let onSleep: (@MainActor () -> Void)?

    init(throwAfter: Int? = nil, onSleep: (@MainActor () -> Void)? = nil) {
        self.throwAfter = throwAfter
        self.onSleep = onSleep
    }

    func sleep(_ duration: Duration) async throws {
        durations.append(duration)
        onSleep?()
        if let throwAfter, durations.count >= throwAfter {
            throw CancellationError()
        }
    }
}

@MainActor
final class PermissionGuideActionRecorder {
    private(set) var panes: [GuidePane] = []
    private(set) var applied = 0
    private(set) var done = 0

    func recordPane(_ pane: GuidePane) {
        panes.append(pane)
    }

    func recordApply() async {
        applied += 1
    }

    func recordDone() {
        done += 1
    }
}

@MainActor
enum PermissionGuideTestSupport {
    static func ensureJSON(accessibility: Bool, screen: Bool) -> String {
        """
        {"ok":true,"accessibility":\(accessibility),"screen_recording":\(screen),
         "input_monitoring":"not_required","full_disk_access":"optional"}
        """
    }

    static func snapshot(accessibility: Bool, screen: Bool) -> PermissionSnapshot {
        PermissionSnapshot(json: .object([
            "accessibility": .bool(accessibility),
            "screen_recording": .bool(screen),
        ]))
    }

    static func makeServer(
        _ environment: TestEnvironment, admin: [String: [FakeAdminReply]]
    ) throws -> FakeRuntimeServer {
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies = admin
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        return server
    }

    static func makeModel(
        _ environment: TestEnvironment,
        sleeper: PermissionGuideSleeper = PermissionGuideSleeper(),
        sink: PermissionGuideTaskSink = PermissionGuideTaskSink(),
        actions: PermissionGuideActionRecorder = PermissionGuideActionRecorder()
    ) -> PermissionGuideModel {
        let model = PermissionGuideModel(
            client: environment.client(),
            sleep: { try await sleeper.sleep($0) },
            runTask: { body in sink.submit(body) }
        )
        model.onOpenPane = { actions.recordPane($0) }
        model.onApply = { await actions.recordApply() }
        model.onDone = { actions.recordDone() }
        return model
    }
}
