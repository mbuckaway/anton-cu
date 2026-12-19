//
// Copyright (c) 2026. All rights reserved.
//
import Darwin
import Foundation

/// POSIX AF_UNIX stream helpers. The shell never opens a listener.
enum UnixSocket {
    static func connect(to path: String, timeout: TimeInterval) throws(UnixSocketError) -> Int32 {
        let fileDescriptor = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fileDescriptor >= 0 else {
            throw .createFailed(errno)
        }
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let pathBytes = Array(path.utf8)
        guard pathBytes.count < MemoryLayout.size(ofValue: address.sun_path) else {
            _ = close(fileDescriptor)
            throw .pathTooLong
        }
        withUnsafeMutableBytes(of: &address.sun_path) { buffer in
            buffer.initializeMemory(as: UInt8.self, repeating: 0)
            buffer.copyBytes(from: pathBytes)
        }
        let connected = withUnsafePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { socketAddress in
                Darwin.connect(fileDescriptor, socketAddress, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard connected == 0 else {
            let code = errno
            _ = close(fileDescriptor)
            throw .connectFailed(code)
        }
        configure(fileDescriptor, timeout: timeout)
        return fileDescriptor
    }

    static func readSome(from fileDescriptor: Int32, maxBytes: Int) throws(UnixSocketError) -> Data {
        var chunk = [UInt8](repeating: 0, count: maxBytes)
        let received = chunk.withUnsafeMutableBytes { raw in
            recv(fileDescriptor, raw.baseAddress, maxBytes, 0)
        }
        if received == 0 {
            throw .connectionClosed
        }
        guard received > 0 else {
            let code = errno
            if code == EAGAIN || code == EWOULDBLOCK {
                throw .timedOut
            }
            throw .receiveFailed(code)
        }
        return Data(chunk[0 ..< received])
    }

    static func write(_ data: Data, to fileDescriptor: Int32) throws(UnixSocketError) {
        var failure: UnixSocketError?
        data.withUnsafeBytes { raw in
            guard let base = raw.baseAddress else { return }
            var offset = 0
            while offset < raw.count {
                let sent = send(fileDescriptor, base.advanced(by: offset), raw.count - offset, 0)
                if sent < 0 {
                    let code = errno
                    failure = code == EAGAIN || code == EWOULDBLOCK ? .timedOut : .sendFailed(code)
                    return
                }
                guard sent > 0 else {
                    failure = .connectionClosed
                    return
                }
                offset += sent
            }
        }
        if let failure {
            throw failure
        }
    }

    private static func configure(_ fileDescriptor: Int32, timeout: TimeInterval) {
        var enabled: Int32 = 1
        _ = setsockopt(fileDescriptor, SOL_SOCKET, SO_NOSIGPIPE, &enabled, socklen_t(MemoryLayout<Int32>.size))
        let seconds = Int(timeout)
        let microseconds = Int32((timeout - TimeInterval(seconds)) * 1_000_000)
        var value = timeval(tv_sec: seconds, tv_usec: microseconds)
        let size = socklen_t(MemoryLayout<timeval>.size)
        _ = setsockopt(fileDescriptor, SOL_SOCKET, SO_RCVTIMEO, &value, size)
        _ = setsockopt(fileDescriptor, SOL_SOCKET, SO_SNDTIMEO, &value, size)
    }
}

enum UnixSocketError: Error, Equatable {
    case createFailed(Int32)
    case pathTooLong
    case connectFailed(Int32)
    case sendFailed(Int32)
    case receiveFailed(Int32)
    case connectionClosed
    case timedOut
}
