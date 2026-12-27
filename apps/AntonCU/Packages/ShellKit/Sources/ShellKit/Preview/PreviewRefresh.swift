//
// Copyright (c) 2026. All rights reserved.
//
import Foundation

/// Default sleeper for the preview 1 Hz refresh loop. It lives in this file so `PreviewWindow.swift`
/// carries no timer or sleep token.
func defaultRefreshSleep(_ interval: Duration) async throws {
    try await Task.sleep(for: interval)
}

extension PreviewModel {
    /// Starts the 1 Hz `preview.get` loop: one fetch per interval while the preview is visible and
    /// the latest state is not `unavailable`. `preview-retry` is the only way back after `unavailable`.
    func startRefreshLoop() {
        cancelRefreshLoop()
        let interval = refreshInterval
        let sleep = refreshSleep
        refreshTask = Task { [weak self] in
            while !Task.isCancelled {
                do {
                    try await sleep(interval)
                } catch {
                    return
                }
                guard let self, !Task.isCancelled else { return }
                await self.fetchPrimary()
                guard self.isVisible, self.state != .unavailable else { return }
            }
        }
    }

    func cancelRefreshLoop() {
        refreshTask?.cancel()
        refreshTask = nil
    }
}
