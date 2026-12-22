//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit

final class FakeUpdateHelperRunner: UpdateHelperRunner, @unchecked Sendable {
    private let lock = NSLock()
    private let outcomes: [UpdateHelperOutcome]
    private let delay: Duration?
    private var calls = 0

    init(_ outcomes: [UpdateHelperOutcome], delay: Duration? = nil) {
        self.outcomes = outcomes
        self.delay = delay
    }

    var runCount: Int {
        lock.lock()
        defer { lock.unlock() }
        return calls
    }

    func run() async -> UpdateHelperOutcome {
        let outcome = nextOutcome()
        if let delay {
            try? await Task.sleep(for: delay)
        }
        return outcome
    }

    private func nextOutcome() -> UpdateHelperOutcome {
        lock.lock()
        defer { lock.unlock() }
        let outcome = outcomes[min(calls, max(0, outcomes.count - 1))]
        calls += 1
        return outcome
    }
}

final class AnnouncementLog: @unchecked Sendable {
    private let lock = NSLock()
    private var entries: [String] = []

    func add(_ message: String) {
        lock.lock()
        entries.append(message)
        lock.unlock()
    }

    var messages: [String] {
        lock.lock()
        defer { lock.unlock() }
        return entries
    }
}
