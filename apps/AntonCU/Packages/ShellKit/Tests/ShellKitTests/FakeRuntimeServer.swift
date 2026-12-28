//
// Copyright (c) 2026. All rights reserved.
//
import Darwin
import Foundation

struct FakeRuntimeConfiguration: Sendable {
    static let sessionID = "11111111-1111-1111-1111-111111111111"
    static let observationContext = "8421F7FB-16EA-4E68-81F9-ED13EFBE45A1"

    /// The 21 tool names in the artifact's enum order (runbook §1.4).
    static let methods = [
        "list_apps", "list_windows", "get_window", "launch_app", "get_app_state",
        "get_window_state", "activate_window", "click", "type_text", "press_key",
        "scroll", "set_value", "perform_secondary_action", "select_text", "drag",
        "paste", "drag_paths", "debug_tap", "subscribe_system_state",
        "get_system_state", "unsubscribe_system_state",
    ]

    /// The 14 negotiated capability keys the service advertises (runbook §1.3).
    static let capabilities = [
        "state_diff": true,
        "attachments": true,
        "moves_real_pointer": false,
        "observation_contexts": true,
        "snapshot_binding": true,
        "foreground_fallback_supported": true,
        "supports_cancellation": true,
        "requires_approval_token": false,
        "supports_audio_recording": false,
        "supports_window_objects": true,
        "supports_app_policy": false,
        "supports_plain_text_paste": true,
        "supports_rich_paste": true,
        "context_menu_handoff": true,
    ]

    var helloOK: Bool? = true
    var helloProtocol: String? = "ANTON-CU-UDS-1"
    var helloVersion: Int? = 1
    var helloRuntimeVersion: String? = "0.7.10"
    var helloSessionID: String? = FakeRuntimeConfiguration.sessionID
    var helloObservationContext: String? = FakeRuntimeConfiguration.observationContext
    var helloMethods: [String] = FakeRuntimeConfiguration.methods
    var helloCapabilities: [String: Bool]? = FakeRuntimeConfiguration.capabilities
    var helloErrorCode: String?
    var helloErrorMessage: String?
    var helloIDStyle: HelloIDStyle = .echo
    var invokeEchoID = true
    var invoke: InvokeReply = .apps(2)
    var invokeDelayMicroseconds: UInt32 = 0
    var sendIDlessFrame = false
    var adminReplies: [String: [FakeAdminReply]] = [:]
    var adminDelayMicroseconds: UInt32 = 0

    static func standard(appCount: Int) -> FakeRuntimeConfiguration {
        var configuration = FakeRuntimeConfiguration()
        configuration.invoke = .apps(appCount)
        return configuration
    }
}

enum HelloIDStyle: Sendable {
    case echo
    case wrong
    case missing
    case number
    case null
    case boolean
}

enum InvokeReply: Sendable {
    case apps(Int)
    case error(code: String, message: String)
    case valueError(message: String)
    case missingValue
    case missingTopLevelOK
    case malformedBody
    case rawFrame(Data)
    case truncated
    case silent
}

enum ServerResponse {
    case frames([Data])
    case raw(Data)
    case truncated
    case hang
    case close
}

/// A test-owned AF_UNIX listener. It answers `hello` then the first `invoke`.
final class FakeRuntimeServer: @unchecked Sendable {
    let socketPath: String

    private let listenFD: Int32
    private let configuration: FakeRuntimeConfiguration
    private let queue = DispatchQueue(label: "AntonCU.FakeRuntimeServer")
    let stopSignal = DispatchSemaphore(value: 0)
    private let lock = NSLock()
    private let gateLock = NSLock()
    private let lifecycleLock = NSLock()
    private var storedMessages: [[String: Any]] = []
    private var adminCursors: [String: Int] = [:]
    private var serveGateStorage: DispatchSemaphore?
    private var adminReplyGateStorage: DispatchSemaphore?
    private var isStopped = false

    /// Test-only gate: when set, `serve()` waits on it before entering `accept()`.
    var serveGate: DispatchSemaphore? {
        get {
            gateLock.lock()
            defer { gateLock.unlock() }
            return serveGateStorage
        }
        set {
            gateLock.lock()
            serveGateStorage = newValue
            gateLock.unlock()
        }
    }

    /// Test-only gate: when set, every admin reply waits on it after the request is recorded.
    var adminReplyGate: DispatchSemaphore? {
        get {
            gateLock.lock()
            defer { gateLock.unlock() }
            return adminReplyGateStorage
        }
        set {
            gateLock.lock()
            adminReplyGateStorage = newValue
            gateLock.unlock()
        }
    }

    init(socketPath: String, configuration: FakeRuntimeConfiguration) throws {
        self.socketPath = socketPath
        self.configuration = configuration
        listenFD = try Self.makeListener(at: socketPath)
    }

    convenience init(environment: TestEnvironment, configuration: FakeRuntimeConfiguration) throws {
        try self.init(socketPath: environment.socketPath, configuration: configuration)
    }

    var messages: [[String: Any]] {
        lock.lock()
        defer { lock.unlock() }
        return storedMessages
    }

    func requestCount(ofType type: String) -> Int {
        messages.filter { $0["type"] as? String == type }.count
    }

    func request(ofType type: String) -> [String: Any]? {
        messages.first { $0["type"] as? String == type }
    }

    func adminRequestCount(op: String) -> Int {
        messages.filter { $0["type"] as? String == "admin" && $0["op"] as? String == op }.count
    }

    func adminRequest(op: String) -> [String: Any]? {
        messages.first { $0["type"] as? String == "admin" && $0["op"] as? String == op }
    }

    func adminRequests(op: String) -> [[String: Any]] {
        messages.filter { $0["type"] as? String == "admin" && $0["op"] as? String == op }
    }

    func start() {
        queue.async { [self] in
            serve()
        }
    }

    func stop() {
        lifecycleLock.lock()
        isStopped = true
        lifecycleLock.unlock()
        stopSignal.signal()
    }

    private func serve() {
        serveGate?.wait()
        defer { close(listenFD) }
        guard waitForClient() else { return }
        let clientFD = accept(listenFD, nil, nil)
        guard clientFD >= 0 else { return }
        serveClient(clientFD)
    }

    /// Wait for a pending connection without blocking in `accept()`, so a stop signal ends the
    /// loop and `serve()` — the only owner of `listenFD` — closes the listener exactly once.
    private func waitForClient() -> Bool {
        while !stopRequested() {
            var descriptor = pollfd(fd: listenFD, events: Int16(POLLIN), revents: 0)
            if poll(&descriptor, 1, 20) > 0, (descriptor.revents & Int16(POLLIN)) != 0 {
                return true
            }
        }
        return false
    }

    private func stopRequested() -> Bool {
        lifecycleLock.lock()
        defer { lifecycleLock.unlock() }
        return isStopped
    }

    func record(_ message: [String: Any]) {
        lock.lock()
        storedMessages.append(message)
        lock.unlock()
    }

    func response(for message: [String: Any]) -> ServerResponse {
        switch message["type"] as? String {
        case "hello":
            let requestID = message["id"] ?? ""
            return .frames([FakeRuntimeReplies.hello(configuration: configuration, requestID: requestID)])
        case "invoke":
            return invokeResponse(for: message)
        case "admin":
            return adminResponse(for: message)
        default:
            return .close
        }
    }

    private func invokeResponse(for message: [String: Any]) -> ServerResponse {
        if configuration.invokeDelayMicroseconds > 0 {
            usleep(configuration.invokeDelayMicroseconds)
        }
        let replyID: Any = configuration.invokeEchoID ? (message["id"] ?? "") : "other-id"
        let requestID = message["request_id"] as? String ?? ""
        let sessionID = message["session_id"] as? String ?? ""
        var frames = configuration.sendIDlessFrame ? [FakeRuntimeReplies.json(["ok": true])] : []
        switch configuration.invoke {
        case let .apps(count):
            frames.append(FakeRuntimeReplies.json(
                FakeRuntimeReplies.apps(id: replyID, requestID: requestID, sessionID: sessionID, count: count)
            ))
        case let .error(code, text):
            frames.append(FakeRuntimeReplies.json(
                FakeRuntimeReplies.error(
                    id: replyID,
                    requestID: requestID,
                    sessionID: sessionID,
                    code: code,
                    text: text
                )
            ))
        case let .valueError(text):
            frames.append(FakeRuntimeReplies.json(
                FakeRuntimeReplies.valueError(id: replyID, requestID: requestID, sessionID: sessionID, text: text)
            ))
        case .missingValue:
            frames.append(FakeRuntimeReplies.json(
                FakeRuntimeReplies.missingValue(id: replyID, requestID: requestID, sessionID: sessionID)
            ))
        case .missingTopLevelOK:
            frames.append(FakeRuntimeReplies.json(
                FakeRuntimeReplies.missingTopLevelOK(id: replyID, requestID: requestID, sessionID: sessionID)
            ))
        case .malformedBody:
            frames.append(Data("this is not JSON".utf8))
        case let .rawFrame(data):
            return .raw(data)
        case .truncated:
            return .truncated
        case .silent:
            return .hang
        }
        return .frames(frames)
    }

    private func nextAdminReply(for op: String) -> FakeAdminReply {
        let replies = configuration.adminReplies[op] ?? []
        guard !replies.isEmpty else { return .notImplemented(op) }
        lock.lock()
        let index = adminCursors[op] ?? 0
        adminCursors[op] = index + 1
        lock.unlock()
        return replies[min(index, replies.count - 1)]
    }

    private func adminResponse(for message: [String: Any]) -> ServerResponse {
        adminReplyGate?.wait()
        if configuration.adminDelayMicroseconds > 0 {
            usleep(configuration.adminDelayMicroseconds)
        }
        let op = message["op"] as? String ?? ""
        let reply = nextAdminReply(for: op)
        let envelope = FakeRuntimeReplies.adminEnvelope(id: message["id"] ?? "", reply: reply)
        return .frames([FakeRuntimeReplies.json(envelope)])
    }
}
