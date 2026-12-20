//
// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

struct ErrorMessageCase: Sendable {
    let error: UDSClientError
    let message: String
}

struct UDSClientErrorTests {
    @Test("gives every typed error a plain-language message", arguments: [
        ErrorMessageCase(error: .tokenUnavailable, message: "The runtime token is missing."),
        ErrorMessageCase(error: .serviceUnavailable(reason: .socketMissing),
                         message: "The local service is not running."),
        ErrorMessageCase(error: .serviceUnavailable(reason: .connectionRefused),
                         message: "The local service refused the connection."),
        ErrorMessageCase(error: .serviceUnavailable(reason: .system(code: 1)),
                         message: "The local service could not be reached."),
        ErrorMessageCase(error: .handshakeRejected(code: "unauthorized", message: "Invalid token."),
                         message: "Invalid token."),
        ErrorMessageCase(error: .handshakeRejected(code: nil, message: nil),
                         message: "The local service rejected the handshake."),
        ErrorMessageCase(error: .protocolMismatch(expected: "ANTON-CU-UDS-1", actual: "KimiCU-UDS-1"),
                         message: "The local service speaks a different protocol."),
        ErrorMessageCase(error: .unsupportedVersion(found: 2),
                         message: "The local service uses an unsupported protocol version."),
        ErrorMessageCase(error: .unsupportedVersion(found: nil),
                         message: "The local service uses an unsupported protocol version."),
        ErrorMessageCase(error: .requestRejected(code: "deadline_exceeded", message: "Too slow."),
                         message: "Too slow."),
        ErrorMessageCase(error: .requestRejected(code: nil, message: nil),
                         message: "The local service rejected the request."),
        ErrorMessageCase(error: .malformedFrame,
                         message: "The local service sent a reply the app could not read."),
        ErrorMessageCase(error: .connectionLost,
                         message: "The local service closed the connection."),
        ErrorMessageCase(error: .timedOut,
                         message: "The local service did not answer in time."),
        ErrorMessageCase(error: .unexpectedReplyID,
                         message: "The local service sent a reply for a different request."),
        ErrorMessageCase(error: .invalidObservationContext(value: "not-a-uuid"),
                         message: "The local service sent an invalid observation context."),
        ErrorMessageCase(error: .missingCapabilities(["snapshot_binding"]),
                         message: "The local service does not support a required capability."),
        ErrorMessageCase(error: .malformedReply(message: "The invoke reply has no ok field."),
                         message: "The invoke reply has no ok field."),
        ErrorMessageCase(error: .cancelled,
                         message: "The request was cancelled."),
    ])
    func displayMessage(example: ErrorMessageCase) {
        #expect(example.error.displayMessage == example.message)
    }
}
