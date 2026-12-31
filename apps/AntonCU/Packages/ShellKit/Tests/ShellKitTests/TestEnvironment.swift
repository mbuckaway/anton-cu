//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit

struct TestEnvironment: Sendable {
    let directory: URL
    let socketPath: String
    let tokenPath: String
    let token: String

    init(token: String = "test-token-0123456789") throws {
        // AF_UNIX paths are 104 bytes, so the fixture root stays short under /tmp.
        // Each environment gets its own full-UUID directory so parallel suites never share a
        // socket path. (The cross-suite flake was an fd-reuse race in FakeRuntimeServer, not a
        // path collision; see FakeRuntimeServerLifecycleTests.)
        directory = URL(fileURLWithPath: "/tmp/antoncu-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        socketPath = directory.appendingPathComponent("runtime.sock").path
        tokenPath = directory.appendingPathComponent("runtime.token").path
        self.token = token
        try Data(token.utf8).write(to: URL(fileURLWithPath: tokenPath))
    }

    func client(
        maxAttempts: Int = 1,
        retryDelay: Duration = .milliseconds(20),
        receiveTimeout: TimeInterval = 10
    ) -> UDSClient {
        UDSClient(configuration: UDSClientConfiguration(
            socketPath: socketPath,
            tokenPath: tokenPath,
            maxConnectAttempts: maxAttempts,
            baseRetryDelay: retryDelay,
            maxRetryDelay: retryDelay,
            receiveTimeout: receiveTimeout
        ))
    }

    func removeToken() throws {
        try FileManager.default.removeItem(atPath: tokenPath)
    }

    func cleanup() {
        try? FileManager.default.removeItem(at: directory)
    }
}
