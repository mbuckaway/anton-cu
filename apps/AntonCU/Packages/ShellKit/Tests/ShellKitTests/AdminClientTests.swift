//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

@Suite(.serialized) struct AdminClientTests {
    private static func statusJSON(enabled: Bool = true) -> String {
        """
        {"ok":true,"runtime_version":"0.7.10","status":"listening",
         "permissions":{"state":"available","accessibility":true,"screen_recording":false},
         "desktop_access":{"state":"available","enabled":\(enabled)},
         "agents":{"state":"available","detected":[]},
         "recording":{"state":"idle"},"update":{"state":"idle"}}
        """
    }

    @Test("sends the frozen admin envelope with snake_case fields and decodes the reply")
    func adminEnvelopeAndReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["status.get"] = [.ok(Self.statusJSON())]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let reply = try await client.admin(op: "status.get", args: ["flag": .bool(true)])

        #expect(reply.ok == true)
        #expect(reply.value?["runtime_version"]?.string == "0.7.10")
        let request = try #require(server.adminRequest(op: "status.get"))
        #expect(request["type"] as? String == "admin")
        #expect(request["admin_version"] as? Int == 1)
        #expect(request["op"] as? String == "status.get")
        #expect(request["session_id"] as? String == FakeRuntimeConfiguration.sessionID)
        #expect((request["id"] as? String)?.isEmpty == false)
        let args = try #require(request["args"] as? [String: Any])
        #expect(args["flag"] as? Bool == true)
        await client.close()
    }

    @Test("maps every closed error_code to its typed AdminError", arguments: [
        ("unauthorized", AdminError.unauthorized),
        ("invalid_request", AdminError.invalidRequest),
        ("deadline_exceeded", AdminError.deadlineExceeded),
        ("disconnected", AdminError.disconnected),
        ("desktop_access_denied", AdminError.desktopAccessDenied),
        ("approval_required", AdminError.approvalRequired),
        ("cancelled", AdminError.cancelled),
        ("something_new", AdminError.unexpected(code: "something_new")),
    ])
    func mapsErrorCode(code: String, expected: AdminError) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["desktop_access.set"] = [.error(code)]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: expected) {
            try await client.admin(op: "desktop_access.set", args: ["enabled": .bool(true)])
        }
        await client.close()
    }

    @Test("maps a not_implemented value reply to typed unavailable")
    func notImplementedReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["settings.get"] = [.notImplemented("settings.get")]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: AdminError.unavailable(op: "settings.get")) {
            try await client.admin(op: "settings.get", args: nil)
        }
        await client.close()
    }

    @Test("maps a missing service to typed disconnected")
    func disconnectedService() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        let client = environment.client(maxAttempts: 1)

        await #expect(throws: AdminError.disconnected) {
            try await client.admin(op: "status.get", args: nil)
        }
    }

    @Test("decodes a status.get reply on the shared admin connection")
    func decodesStatusReply() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["status.get"] = [.ok(Self.statusJSON())]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        let reply = try await client.admin(op: "status.get", args: nil)
        #expect(reply.value?["status"]?.string == "listening")
        await client.close()
    }

    @Test("surfaces a non-implemented admin op by its frozen name")
    func unimplementedOpName() async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["permissions.guide"] = [.notImplemented("permissions.guide")]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: AdminError.unavailable(op: "permissions.guide")) {
            try await client.admin(op: "permissions.guide", args: ["kind": .string("accessibility")])
        }
        await client.close()
    }

    @Test("maps a value error_code and an unknown value failure", arguments: [
        (
            #"{"ok":false,"error_code":"desktop_access_denied"}"#,
            AdminError.desktopAccessDenied
        ),
        (#"{"ok":false}"#, AdminError.unexpected(code: "unknown")),
    ])
    func mapsValueFailureCodes(valueJSON: String, expected: AdminError) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies["status.get"] = [
            .value(ok: true, valueJSON: valueJSON, errorCode: nil, error: nil),
        ]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: expected) {
            try await client.admin(op: "status.get", args: nil)
        }
        await client.close()
    }

    @Test("maps unavailable state and safari_unavailable reasons to typed unavailable", arguments: [
        (#"{"ok":false,"op":"mcp.safari.get","state":"unavailable","reason":"not_implemented"}"#, "mcp.safari.get"),
        (#"{"ok":false,"op":"mcp.safari.check","state":"unavailable","reason":"safari_unavailable"}"#,
         "mcp.safari.check"),
        (#"{"ok":false,"op":"settings.get","state":"unavailable"}"#, "settings.get"),
        (#"{"ok":false,"state":"unavailable"}"#, "status.get"),
    ])
    func mapsUnavailableStates(valueJSON: String, op: String) async throws {
        let environment = try TestEnvironment()
        defer { environment.cleanup() }
        var configuration = FakeRuntimeConfiguration()
        configuration.adminReplies[op] = [.value(ok: false, valueJSON: valueJSON, errorCode: nil, error: "stub")]
        let server = try FakeRuntimeServer(environment: environment, configuration: configuration)
        server.start()
        defer { server.stop() }
        let client = environment.client()

        await #expect(throws: AdminError.unavailable(op: op)) {
            try await client.admin(op: op, args: nil)
        }
        await client.close()
    }
}
