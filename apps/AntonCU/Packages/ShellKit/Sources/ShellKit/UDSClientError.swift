//
// Copyright (c) 2026. All rights reserved.
//
import Darwin

/// Every failure the shell can show on the status card is one of these cases.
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
        case .tokenUnavailable:
            return "The runtime token is missing."
        case let .serviceUnavailable(reason):
            return reason.displayMessage
        case let .handshakeRejected(_, message):
            return message ?? "The local service rejected the handshake."
        case .protocolMismatch:
            return "The local service speaks a different protocol."
        case .unsupportedVersion:
            return "The local service uses an unsupported protocol version."
        case let .requestRejected(_, message):
            return message ?? "The local service rejected the request."
        case .malformedFrame:
            return "The local service sent a reply the app could not read."
        case let .malformedReply(message):
            return message
        case .invalidObservationContext:
            return "The local service sent an invalid observation context."
        case .missingCapabilities:
            return "The local service does not support a required capability."
        case .connectionLost:
            return "The local service closed the connection."
        case .timedOut:
            return "The local service did not answer in time."
        case .unexpectedReplyID:
            return "The local service sent a reply for a different request."
        case .cancelled:
            return "The request was cancelled."
        }
    }
}

/// The typed mapping of the closed admin `error_code` set (`UI-DATA-MAP.md` §6).
enum AdminError: Error, Equatable, Sendable {
    case unauthorized
    case invalidRequest
    case deadlineExceeded
    case disconnected
    case desktopAccessDenied
    case webdriverPlistDenied
    case safariRestartRequired
    case approvalRequired
    case cancelled
    case unavailable(op: String)
    case unexpected(code: String)

    init(code: String?) {
        switch code {
        case "unauthorized": self = .unauthorized
        case "invalid_request": self = .invalidRequest
        case "deadline_exceeded": self = .deadlineExceeded
        case "disconnected": self = .disconnected
        case "desktop_access_denied": self = .desktopAccessDenied
        case "webdriver_plist_denied": self = .webdriverPlistDenied
        case "safari_restart_required": self = .safariRestartRequired
        case "approval_required": self = .approvalRequired
        case "cancelled": self = .cancelled
        default: self = .unexpected(code: code ?? "unknown")
        }
    }

    /// The frozen copy key for the error's user-facing sentence.
    var copyKey: String {
        switch self {
        case .unauthorized: return "error.unauthorized"
        case .invalidRequest: return "error.invalid_request"
        case .deadlineExceeded: return "error.deadline_exceeded"
        case .disconnected: return "error.disconnected"
        case .desktopAccessDenied: return "error.desktop_access_denied"
        case .webdriverPlistDenied: return "error.webdriver_plist_denied"
        case .safariRestartRequired: return "error.safari_restart_required"
        case .approvalRequired: return "error.approval_required"
        case .cancelled: return "error.cancelled"
        case .unavailable, .unexpected: return "error.unexpected"
        }
    }
}

enum ConnectFailure: Equatable, Sendable {
    case socketMissing
    case connectionRefused
    case system(code: Int32)

    init(code: Int32) {
        switch code {
        case ENOENT:
            self = .socketMissing
        case ECONNREFUSED:
            self = .connectionRefused
        default:
            self = .system(code: code)
        }
    }

    var displayMessage: String {
        switch self {
        case .socketMissing:
            return "The local service is not running."
        case .connectionRefused:
            return "The local service refused the connection."
        case .system:
            return "The local service could not be reached."
        }
    }
}
