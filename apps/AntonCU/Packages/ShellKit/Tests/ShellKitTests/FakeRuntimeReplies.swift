//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

/// Builds the JSON bodies the fake runtime writes back.
enum FakeAdminReply: Sendable {
    case value(ok: Bool, valueJSON: String, errorCode: String?, error: String?)

    static func ok(_ valueJSON: String) -> Self {
        .value(ok: true, valueJSON: valueJSON, errorCode: nil, error: nil)
    }

    static func error(_ code: String, message: String = "rejected") -> Self {
        .value(ok: false, valueJSON: #"{"ok":false}"#, errorCode: code, error: message)
    }

    static func notImplemented(_ op: String) -> Self {
        let message = "\(op) is not implemented in this runtime"
        let json = #"{"ok":false,"op":"\#(op)","state":"unavailable","reason":"not_implemented","error":"\#(message)"}"#
        return .value(ok: false, valueJSON: json, errorCode: nil, error: message)
    }
}

enum FakeRuntimeReplies {
    static func hello(configuration: FakeRuntimeConfiguration, requestID: Any) -> Data {
        var reply: [String: Any] = [:]
        switch configuration.helloIDStyle {
        case .echo:
            reply["id"] = requestID
        case .wrong:
            reply["id"] = "wrong-id"
        case .missing:
            break
        case .number:
            reply["id"] = 42
        case .null:
            reply["id"] = NSNull()
        case .boolean:
            reply["id"] = true
        }
        reply["ok"] = configuration.helloOK
        reply["protocol"] = configuration.helloProtocol
        reply["version"] = configuration.helloVersion
        reply["runtime_version"] = configuration.helloRuntimeVersion
        reply["session_id"] = configuration.helloSessionID
        reply["error_code"] = configuration.helloErrorCode
        reply["error"] = configuration.helloErrorMessage
        reply["observation_context"] = configuration.helloObservationContext
        reply["methods"] = configuration.helloMethods
        reply["capabilities"] = configuration.helloCapabilities
        return json(reply)
    }

    static func apps(id: Any, requestID: String, sessionID: String, count: Int) -> [String: Any] {
        let apps: [[String: Any]] = (0 ..< count).map { index in
            [
                "name": "App \(index)",
                "bundle_id": "com.example.app\(index)",
                "pid": 0,
                "is_running": false,
            ]
        }
        return [
            "id": id,
            "ok": true,
            "request_id": requestID,
            "session_id": sessionID,
            "value": ["ok": true, "apps": apps],
            "attachments": [],
        ]
    }

    static func error(id: Any, requestID: String, sessionID: String, code: String, text: String) -> [String: Any] {
        [
            "id": id,
            "ok": false,
            "request_id": requestID,
            "session_id": sessionID,
            "error_code": code,
            "error": text,
            "attachments": [],
        ]
    }

    static func valueError(id: Any, requestID: String, sessionID: String, text: String) -> [String: Any] {
        [
            "id": id,
            "ok": true,
            "request_id": requestID,
            "session_id": sessionID,
            "value": ["ok": false, "apps": [], "error": text],
            "attachments": [],
        ]
    }

    static func missingValue(id: Any, requestID: String, sessionID: String) -> [String: Any] {
        [
            "id": id,
            "ok": true,
            "request_id": requestID,
            "session_id": sessionID,
            "attachments": [],
        ]
    }

    static func missingTopLevelOK(id: Any, requestID: String, sessionID: String) -> [String: Any] {
        [
            "id": id,
            "request_id": requestID,
            "session_id": sessionID,
            "value": ["ok": true, "apps": []],
            "attachments": [],
        ]
    }

    static func adminEnvelope(id: Any, reply: FakeAdminReply) -> [String: Any] {
        switch reply {
        case let .value(ok, valueJSON, errorCode, error):
            var envelope: [String: Any] = ["id": id, "ok": ok, "attachments": []]
            if let value = try? JSONSerialization.jsonObject(with: Data(valueJSON.utf8)) {
                envelope["value"] = value
            }
            if let errorCode {
                envelope["error_code"] = errorCode
            }
            if let error {
                envelope["error"] = error
            }
            return envelope
        }
    }

    static func json(_ object: [String: Any]) -> Data {
        (try? JSONSerialization.data(withJSONObject: object)) ?? Data()
    }
}
