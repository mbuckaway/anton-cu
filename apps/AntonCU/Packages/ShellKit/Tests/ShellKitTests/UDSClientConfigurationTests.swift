//
import Foundation

// Copyright (c) 2026. All rights reserved.
//
@testable import ShellKit
import Testing

struct UDSClientConfigurationTests {
    @Test("uses the Application Support socket and token paths")
    func applicationDefaultPaths() {
        let configuration = UDSClientConfiguration.applicationDefault
        let directory = "/Library/Application Support/AntonCU/"

        #expect(configuration.socketPath.hasSuffix(directory + "runtime.sock"))
        #expect(configuration.tokenPath.hasSuffix(directory + "runtime.token"))
    }

    @Test(
        "retries with capped exponential backoff",
        arguments: zip([0, 1, 2, 3, 4, 5, 6], [150, 150, 300, 600, 1200, 2000, 2000])
    )
    func retryDelay(attempt: Int, expectedMilliseconds: Int) {
        let configuration = UDSClientConfiguration(socketPath: "socket", tokenPath: "token")

        #expect(configuration.retryDelay(afterAttempt: attempt) == .milliseconds(expectedMilliseconds))
    }
}
