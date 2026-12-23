//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

enum UpdateHelperOutcome: Equatable, Sendable {
    case ok
    case failed(errorCode: String)
    case launchFailed
    case timedOut
    case malformedOutput
}

protocol UpdateHelperRunner: Sendable {
    func run() async -> UpdateHelperOutcome
}

struct ProcessUpdateHelperRunner: UpdateHelperRunner {
    let executableURL: URL
    let argument: String
    let timeout: Duration

    init(
        executableURL: URL = ProcessUpdateHelperRunner.defaultExecutableURL,
        argument: String = "update",
        timeout: Duration = .seconds(120)
    ) {
        self.executableURL = executableURL
        self.argument = argument
        self.timeout = timeout
    }

    static func helperURL(bundleURL: URL) -> URL {
        bundleURL.appendingPathComponent("Contents/MacOS/anton-cu")
    }

    static var defaultExecutableURL: URL {
        helperURL(bundleURL: Bundle.main.bundleURL)
    }

    func run() async -> UpdateHelperOutcome {
        let process = Process()
        process.executableURL = executableURL
        process.arguments = [argument]
        let pipe = Pipe()
        process.standardOutput = pipe
        process.standardError = FileHandle.nullDevice
        let waiter = ExitWaiter()
        process.terminationHandler = { _ in waiter.markExited() }
        do {
            try process.run()
        } catch {
            return .launchFailed
        }
        try? pipe.fileHandleForWriting.close()
        let box = HelperProcessBox(
            process: process, handle: pipe.fileHandleForReading, waiter: waiter
        )
        return await withTaskGroup(of: UpdateHelperOutcome.self) { group in
            group.addTask {
                await box.waitForExit()
                return box.readOutcome()
            }
            group.addTask {
                try? await Task.sleep(for: timeout)
                if Task.isCancelled {
                    return .timedOut
                }
                box.terminate()
                return .timedOut
            }
            let first = await group.next() ?? .timedOut
            group.cancelAll()
            return first
        }
    }
}

private final class ExitWaiter: @unchecked Sendable {
    private let lock = NSLock()
    private var continuation: CheckedContinuation<Void, Never>?
    private var exited = false

    func markExited() {
        lock.lock()
        exited = true
        let pending = continuation
        continuation = nil
        lock.unlock()
        pending?.resume()
    }

    func wait() async {
        await withCheckedContinuation { continuation in
            lock.lock()
            if exited {
                lock.unlock()
                continuation.resume()
            } else {
                self.continuation = continuation
                lock.unlock()
            }
        }
    }
}

private final class HelperProcessBox: @unchecked Sendable {
    private let process: Process
    private let handle: FileHandle
    private let waiter: ExitWaiter

    init(process: Process, handle: FileHandle, waiter: ExitWaiter) {
        self.process = process
        self.handle = handle
        self.waiter = waiter
    }

    func waitForExit() async {
        await waiter.wait()
    }

    func terminate() {
        if process.isRunning {
            process.terminate()
        }
    }

    func readOutcome() -> UpdateHelperOutcome {
        let data = (try? handle.readToEnd()) ?? Data()
        try? handle.close()
        return Self.parse(data)
    }

    static func parse(_ data: Data) -> UpdateHelperOutcome {
        guard let text = String(data: data, encoding: .utf8) else { return .malformedOutput }
        let line = text.split(whereSeparator: \.isNewline).first.map(String.init) ?? ""
        guard let lineData = line.data(using: .utf8),
              let value = try? JSONDecoder().decode(JSONValue.self, from: lineData),
              let ok = value["ok"]?.bool
        else {
            return .malformedOutput
        }
        if ok {
            return .ok
        }
        guard let code = value["error_code"]?.string, !code.isEmpty else {
            return .malformedOutput
        }
        return .failed(errorCode: code)
    }
}
