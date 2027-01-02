//
// Copyright (c) 2026. All rights reserved.
//
import Darwin
import Foundation

extension FakeRuntimeServer {
    /// Serve one accepted client: read frames until EOF or a terminal reply.
    func serveClient(_ clientFD: Int32) {
        defer { close(clientFD) }
        setNoSigPipe(clientFD)
        // The idle timeout only bounds a test that never finishes. A short one closes the accepted
        // connection while the client is still waiting for a core under parallel load, which reads
        // as `disconnected` instead of a test failure.
        setReceiveTimeout(clientFD, seconds: 30)
        var buffer: [UInt8] = []
        while true {
            guard let body = readFrame(fileDescriptor: clientFD, buffer: &buffer) else { return }
            guard let object = try? JSONSerialization.jsonObject(with: Data(body)),
                  let message = object as? [String: Any]
            else {
                writeFrame(fileDescriptor: clientFD, body: Data("not json".utf8))
                continue
            }
            record(message)
            switch response(for: message) {
            case let .frames(frames):
                for frame in frames {
                    writeFrame(fileDescriptor: clientFD, body: frame)
                }
            case let .raw(data):
                writeRaw(fileDescriptor: clientFD, data: data)
                return
            case .truncated:
                writeRaw(fileDescriptor: clientFD, data: Data([100, 0, 0, 0, 0x7B, 0x7D, 0x00]))
                return
            case .hang:
                stopSignal.wait()
                return
            case .close:
                return
            }
        }
    }

    static func makeListener(at path: String) throws -> Int32 {
        let fileDescriptor = socket(AF_UNIX, SOCK_STREAM, 0)
        guard fileDescriptor >= 0 else { throw TestServerError.listenFailed }
        var address = sockaddr_un()
        address.sun_family = sa_family_t(AF_UNIX)
        let bytes = Array(path.utf8)
        guard bytes.count < MemoryLayout.size(ofValue: address.sun_path) else {
            close(fileDescriptor)
            throw TestServerError.pathTooLong
        }
        withUnsafeMutableBytes(of: &address.sun_path) { buffer in
            buffer.initializeMemory(as: UInt8.self, repeating: 0)
            buffer.copyBytes(from: bytes)
        }
        let bound = withUnsafePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { socketAddress in
                Darwin.bind(fileDescriptor, socketAddress, socklen_t(MemoryLayout<sockaddr_un>.size))
            }
        }
        guard bound == 0, listen(fileDescriptor, 4) == 0 else {
            close(fileDescriptor)
            throw TestServerError.listenFailed
        }
        return fileDescriptor
    }

    private func readFrame(fileDescriptor: Int32, buffer: inout [UInt8]) -> [UInt8]? {
        while true {
            if buffer.count >= 4 {
                let length = Int(buffer[0]) | Int(buffer[1]) << 8 | Int(buffer[2]) << 16 | Int(buffer[3]) << 24
                if buffer.count >= 4 + length {
                    let body = Array(buffer[4 ..< (4 + length)])
                    buffer.removeFirst(4 + length)
                    return body
                }
            }
            var chunk = [UInt8](repeating: 0, count: 4096)
            let capacity = chunk.count
            let received = chunk.withUnsafeMutableBytes { raw in
                recv(fileDescriptor, raw.baseAddress, capacity, 0)
            }
            if received <= 0 {
                return nil
            }
            buffer.append(contentsOf: chunk[0 ..< received])
        }
    }

    private func writeFrame(fileDescriptor: Int32, body: Data) {
        var frame = Data()
        let length = UInt32(body.count).littleEndian
        withUnsafeBytes(of: length) { frame.append(contentsOf: $0) }
        frame.append(body)
        writeRaw(fileDescriptor: fileDescriptor, data: frame)
    }

    private func writeRaw(fileDescriptor: Int32, data: Data) {
        data.withUnsafeBytes { raw in
            guard let base = raw.baseAddress else { return }
            var offset = 0
            while offset < raw.count {
                let sent = send(fileDescriptor, base.advanced(by: offset), raw.count - offset, 0)
                if sent <= 0 {
                    return
                }
                offset += sent
            }
        }
    }

    private func setNoSigPipe(_ fileDescriptor: Int32) {
        var enabled: Int32 = 1
        setsockopt(fileDescriptor, SOL_SOCKET, SO_NOSIGPIPE, &enabled, socklen_t(MemoryLayout<Int32>.size))
    }

    private func setReceiveTimeout(_ fileDescriptor: Int32, seconds: Int) {
        var timeout = timeval(tv_sec: seconds, tv_usec: 0)
        setsockopt(fileDescriptor, SOL_SOCKET, SO_RCVTIMEO, &timeout, socklen_t(MemoryLayout<timeval>.size))
    }
}

enum TestServerError: Error {
    case listenFailed
    case pathTooLong
}

enum TestSocket {
    /// Leaves a bound socket file with no listener, so `connect` gets ECONNREFUSED.
    static func makeRefused(at path: String) throws {
        let fileDescriptor = try FakeRuntimeServer.makeListener(at: path)
        close(fileDescriptor)
    }
}
