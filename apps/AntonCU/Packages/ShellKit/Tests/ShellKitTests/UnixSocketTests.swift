//
import Darwin
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

struct UnixSocketTests {
    @Test("maps a receive on a closed descriptor to a typed failure")
    func receiveFailure() {
        #expect(throws: UnixSocketError.receiveFailed(EBADF)) {
            _ = try UnixSocket.readSome(from: -1, maxBytes: 16)
        }
    }

    @Test("maps a send on a closed descriptor to a typed failure")
    func sendFailure() {
        #expect(throws: UnixSocketError.sendFailed(EBADF)) {
            try UnixSocket.write(Data([1]), to: -1)
        }
    }

    @Test("writes empty data without touching the descriptor")
    func emptyWrite() throws {
        try UnixSocket.write(Data(), to: -1)
    }
}
