//
// Copyright (c) 2026. All rights reserved.
//
import Foundation
@testable import ShellKit
import Testing

struct UpdateHelperRunnerTests {
    private func makeScript(_ body: String) throws -> URL {
        let directory = FileManager.default.temporaryDirectory
            .appendingPathComponent("antoncu-helper-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let url = directory.appendingPathComponent("anton-cu")
        try Data(body.utf8).write(to: url)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: url.path)
        return url
    }

    @Test("runs the helper with the update argument and parses the ok line")
    func parsesOkLineAndPassesUpdateArgument() async throws {
        let script = try makeScript("""
        #!/bin/sh
        if [ "$1" = "update" ]; then
          printf '{"ok":true}\\n'
        else
          printf '{"ok":false,"error_code":"wrong_argument"}\\n'
        fi
        """)
        defer { try? FileManager.default.removeItem(at: script.deletingLastPathComponent()) }

        let outcome = await ProcessUpdateHelperRunner(executableURL: script).run()

        #expect(outcome == .ok)
    }

    @Test("parses a refused helper line into its machine error code")
    func parsesRefusedLine() async throws {
        let script = try makeScript("""
        #!/bin/sh
        printf '{"ok":false,"error_code":"update_blocked_recording"}\\n'
        """)
        defer { try? FileManager.default.removeItem(at: script.deletingLastPathComponent()) }

        let outcome = await ProcessUpdateHelperRunner(executableURL: script).run()

        #expect(outcome == .failed(errorCode: "update_blocked_recording"))
    }

    @Test("reads only the first JSON line from stdout")
    func readsFirstJSONLine() async throws {
        let script = try makeScript("""
        #!/bin/sh
        printf '{"ok":true}\\n{"ok":false,"error_code":"ignored"}\\n'
        """)
        defer { try? FileManager.default.removeItem(at: script.deletingLastPathComponent()) }

        let outcome = await ProcessUpdateHelperRunner(executableURL: script).run()

        #expect(outcome == .ok)
    }

    @Test("maps malformed or missing helper output to malformedOutput")
    func malformedOutputCases() async throws {
        let script = try makeScript("""
        #!/bin/sh
        printf 'not json\\n'
        """)
        defer { try? FileManager.default.removeItem(at: script.deletingLastPathComponent()) }

        let malformed = await ProcessUpdateHelperRunner(executableURL: script).run()
        #expect(malformed == .malformedOutput)

        let silentScript = try makeScript("""
        #!/bin/sh
        exit 0
        """)
        defer { try? FileManager.default.removeItem(at: silentScript.deletingLastPathComponent()) }
        let silent = await ProcessUpdateHelperRunner(executableURL: silentScript).run()
        #expect(silent == .malformedOutput)

        let missingCodeScript = try makeScript("""
        #!/bin/sh
        printf '{"ok":false}\\n'
        """)
        defer { try? FileManager.default.removeItem(at: missingCodeScript.deletingLastPathComponent()) }
        let missingCode = await ProcessUpdateHelperRunner(executableURL: missingCodeScript).run()
        #expect(missingCode == .malformedOutput)
    }

    @Test("maps a missing helper executable to launchFailed")
    func missingExecutable() async {
        let missing = URL(fileURLWithPath: "/tmp/antoncu-absent-\(UUID().uuidString)/anton-cu")

        let outcome = await ProcessUpdateHelperRunner(executableURL: missing).run()

        #expect(outcome == .launchFailed)
    }

    @Test("terminates the helper and returns timedOut after the bounded timeout")
    func boundedTimeout() async throws {
        let script = try makeScript("""
        #!/bin/sh
        exec /bin/sleep 5
        """)
        defer { try? FileManager.default.removeItem(at: script.deletingLastPathComponent()) }

        let outcome = await ProcessUpdateHelperRunner(
            executableURL: script, timeout: .milliseconds(300)
        ).run()

        #expect(outcome == .timedOut)
    }

    @Test("builds the default helper URL under Contents/MacOS")
    func defaultHelperURL() {
        let bundle = URL(fileURLWithPath: "/Applications/AntonCU.app", isDirectory: true)

        let helper = ProcessUpdateHelperRunner.helperURL(bundleURL: bundle)

        #expect(helper.path == "/Applications/AntonCU.app/Contents/MacOS/anton-cu")
        #expect(ProcessUpdateHelperRunner.defaultExecutableURL.path.hasSuffix("Contents/MacOS/anton-cu"))
        #expect(ProcessUpdateHelperRunner().argument == "update")
    }
}
