//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

extension UDSClient {
    /// Sends one admin op on the shared connection and maps its reply to a typed result or `AdminError`.
    func admin(op: String, args: [String: JSONValue]?) async throws(AdminError) -> AdminReply {
        await acquire()
        defer { release() }
        let connection: Connection
        do {
            connection = try await ensureConnection()
        } catch {
            throw mapAdmin(error)
        }
        let request = AdminRequest(
            op: op,
            id: UUID().uuidString.lowercased(),
            sessionID: connection.sessionID,
            args: args ?? [:]
        )
        let envelope: AdminReply
        do {
            try write(request, to: connection.fileDescriptor)
            envelope = try readAdminEnvelope(expectedID: request.id, from: connection.fileDescriptor)
        } catch {
            discardConnection()
            throw mapAdmin(error)
        }
        return try validatedAdminReply(envelope, op: op)
    }

    private func readAdminEnvelope(
        expectedID: String,
        from fileDescriptor: Int32
    ) throws(UDSClientError) -> AdminReply {
        while true {
            let body = try readFrame(from: fileDescriptor)
            let reply = try decode(AdminReply.self, from: body)
            guard let replyID = reply.id else { continue }
            guard replyID == .string(expectedID) else { throw .unexpectedReplyID }
            return reply
        }
    }

    private func validatedAdminReply(_ reply: AdminReply, op: String) throws(AdminError) -> AdminReply {
        guard let ok = reply.ok else {
            throw .unexpected(code: "malformed_reply")
        }
        if let code = reply.errorCode {
            throw AdminError(code: code)
        }
        let valueFailure = reply.value?["ok"]?.bool == false
        if !ok || valueFailure {
            if reply.value?["reason"]?.string == "not_implemented" {
                throw .unavailable(op: reply.value?["op"]?.string ?? op)
            }
            if let valueCode = reply.value?["error_code"]?.string {
                throw AdminError(code: valueCode)
            }
            throw .unexpected(code: "unknown")
        }
        return AdminReply(id: reply.id, ok: true, value: reply.value, error: nil, errorCode: nil)
    }

    private func mapAdmin(_ error: UDSClientError) -> AdminError {
        switch error {
        case .cancelled:
            return .cancelled
        case .tokenUnavailable:
            return .unauthorized
        case let .handshakeRejected(code, _):
            return AdminError(code: code ?? "unauthorized")
        case let .requestRejected(code, _):
            return AdminError(code: code)
        case .serviceUnavailable, .connectionLost, .timedOut:
            return .disconnected
        case .unexpectedReplyID:
            return .unexpected(code: "unexpected_reply_id")
        case .malformedFrame, .malformedReply:
            return .unexpected(code: "malformed_reply")
        case .protocolMismatch, .unsupportedVersion, .invalidObservationContext, .missingCapabilities:
            return .unexpected(code: "transport")
        }
    }
}
