//
// Copyright (c) 2026. All rights reserved.
//
import Darwin

enum UDSClientError: Error, Equatable, Sendable {
    case tokenUnavailable
    case serviceUnavailable(reason: ConnectFailure)
    case handshakeRejected(code: String?, message: String?)
    case protocolMismatch(expected: String, actual: String)
    case unsupportedVersion(found: Int?)
    case requestRejected(code: String?, message: String?)
    case malformedFrame
    case malformedReply(message: String)
    case invalidObservationContext(value: String)
    case missingCapabilities([String])
    case connectionLost
    case timedOut
    case unexpectedReplyID
    case cancelled

    var displayMessage: String {
        switch self {
        case .tokenUnavailable: "The runtime token is missing."
        case let .serviceUnavailable(reason): reason.displayMessage
        case let .handshakeRejected(_, message): message ?? "The local service rejected the handshake."
        case .protocolMismatch: "The local service speaks a different protocol."
        case .unsupportedVersion: "The local service uses an unsupported protocol version."
        case let .requestRejected(_, message): message ?? "The local service rejected the request."
        case .malformedFrame: "The local service sent a reply the app could not read."
        case let .malformedReply(message): message
        case .invalidObservationContext: "The local service sent an invalid observation context."
        case .missingCapabilities: "The local service does not support a required capability."
        case .connectionLost: "The local service closed the connection."
        case .timedOut: "The local service did not answer in time."
        case .unexpectedReplyID: "The local service sent a reply for a different request."
        case .cancelled: "The request was cancelled."
        }
    }
}

enum AdminError: Error, Equatable, Sendable {
    case unauthorized, invalidRequest, deadlineExceeded, disconnected, desktopAccessDenied
    case webdriverPlistDenied, safariRestartRequired, approvalRequired, cancelled
    case unavailable(op: String), unexpected(code: String)

    init(code: String?) {
        self = switch code {
        case "unauthorized": .unauthorized
        case "invalid_request": .invalidRequest
        case "deadline_exceeded": .deadlineExceeded
        case "disconnected": .disconnected
        case "desktop_access_denied": .desktopAccessDenied
        case "webdriver_plist_denied": .webdriverPlistDenied
        case "safari_restart_required": .safariRestartRequired
        case "approval_required": .approvalRequired
        case "cancelled": .cancelled
        default: .unexpected(code: code ?? "unknown")
        }
    }

    var copyKey: String {
        switch self {
        case .unauthorized: "error.unauthorized"
        case .invalidRequest: "error.invalid_request"
        case .deadlineExceeded: "error.deadline_exceeded"
        case .disconnected: "error.disconnected"
        case .desktopAccessDenied: "error.desktop_access_denied"
        case .webdriverPlistDenied: "error.webdriver_plist_denied"
        case .safariRestartRequired: "error.safari_restart_required"
        case .approvalRequired: "error.approval_required"
        case .cancelled: "error.cancelled"
        case .unavailable, .unexpected: "error.unexpected"
        }
    }
}

enum ConnectFailure: Equatable, Sendable {
    case socketMissing, connectionRefused
    case system(code: Int32)

    init(code: Int32) {
        self = switch code {
        case ENOENT: .socketMissing
        case ECONNREFUSED: .connectionRefused
        default: .system(code: code)
        }
    }

    var displayMessage: String {
        switch self {
        case .socketMissing: "The local service is not running."
        case .connectionRefused: "The local service refused the connection."
        case .system: "The local service could not be reached."
        }
    }
}
