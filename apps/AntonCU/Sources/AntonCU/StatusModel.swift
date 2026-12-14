//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
import Observation

@MainActor
@Observable
final class StatusModel {
    enum State: Equatable {
        case connecting
        case connected(runtimeVersion: String, appCount: Int)
        case failed(UDSClientError)
    }

    private(set) var state: State = .connecting
    private let client: UDSClient

    init(client: UDSClient) {
        self.client = client
    }

    func refresh() async {
        state = .connecting
        do {
            let status = try await client.fetchStatus()
            state = .connected(runtimeVersion: status.runtimeVersion, appCount: status.appCount)
        } catch {
            switch error {
            case .cancelled:
                return
            default:
                state = .failed(error)
            }
        }
    }

    func close() async {
        await client.close()
    }
}
