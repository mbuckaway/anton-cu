# 02-ui-shell-boundary

**Probe:** whether the shell can be a SwiftUI `@main App` with a `MenuBarExtra` scoped window and a
`Settings` scene, compiled against the macOS 14 deployment floor.
**Status:** PASS (compile/type-check only; no GUI was launched).
**Run:** 2026-12-11 on the probe host.

## What was run

```console
$ swiftc --version
swift-driver version: 1.168.6 Apple Swift version 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1.1)
Target: arm64-apple-macosx27.2.0
```

Source, written to a temp file (`/tmp/anton-cu-spike02.*/MenuBarSpike.swift`):

```swift
import SwiftUI

@main
struct MenuBarSpike: App {
    @State private var status = "idle"

    var body: some Scene {
        MenuBarExtra("Anton-cu spike", systemImage: "sparkles") {
            Text("status: \(status)")
            Divider()
            Button("Quit") { NSApplication.shared.terminate(nil) }
        }
        .menuBarExtraStyle(.window)

        Settings {
            Text("settings")
        }
    }
}
```

First invocation, without `-parse-as-library`:

```console
$ swiftc -parse /tmp/.../MenuBarSpike.swift
parse exit=0

$ swiftc -typecheck /tmp/.../MenuBarSpike.swift
/tmp/.../MenuBarSpike.swift:3:1: error: 'main' attribute cannot be used in a module that contains top-level code
  | `- note: pass '-parse-as-library' to compiler invocation if this is intentional
 3 | @main
   | `- error: 'main' attribute cannot be used in a module that contains top-level code
typecheck exit=1
```

Repeat with library parsing and the deployment floor:

```console
$ swiftc -parse -parse-as-library /tmp/.../MenuBarSpike.swift
parse exit=0

$ swiftc -typecheck -parse-as-library /tmp/.../MenuBarSpike.swift
typecheck exit=0

$ swiftc -typecheck -parse-as-library -target arm64-apple-macos14.0 /tmp/.../MenuBarSpike.swift
macos14 exit=0
```

No `open`, `launchctl`, or app bundle run was performed; the probe is compiler-only.

## Observed result

- `MenuBarExtra`, `.menuBarExtraStyle(.window)`, `Settings`, and the `@main App` shape **exist and
  type-check** against the macOS 14.0 target with Swift 6.4.2.
- A file that contains `@main App` must be compiled in library mode. In single-file `swiftc` mode the
  compiler treats it as top-level code and rejects `@main`; **`-parse-as-library` is required** (it is
  the default for a SwiftPM executable target, so this is a command-line caveat, not an API
  limitation).
- `-parse` alone exits 0 even for the rejected variant: **parse success is not API proof**. The
  type-check is what proves the symbols and their availability on macOS 14.
- The host toolchain is Swift 6.4.2 with SDK 27.2; without `-target`, availability checks would be
  made against macOS 27.2 and could admit API newer than the macOS 14 floor.

## Decision it unblocks

The shell architecture is viable as specified: one `LSUIElement` SwiftUI app whose primary surface
is a `MenuBarExtra` window plus a `Settings` scene, built for `arm64-apple-macos14.0`. RE6 can adopt
this scene graph without a fallback to AppKit-only status items, and the build must pass an explicit
deployment target on every `swiftc`/`swift build` invocation.

The probe does not cover runtime behaviour (menu-bar rendering, activation policy, window
positioning) or the line-budget/module boundary; those remain RE6 work.

## ENTRY

None for the API proof. Runtime shell verification is ordinary RE6 work on the golden host, not a
Phase-0 entry condition.
