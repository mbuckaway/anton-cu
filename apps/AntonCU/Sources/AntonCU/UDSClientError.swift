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
