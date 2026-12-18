# 06-input-injection

**Probe:** whether the pid-scoped event-posting symbol is linkable, without creating or posting an
event.
**Status:** PASS for linkability; ENTRY for live injection.
**Run:** 2026-12-11 on the probe host.

## What was run

Source (`/tmp/anton-cu-spike06c.*/EventPost.swift`):

```swift
import CoreGraphics

// Compile/link probe only: no event is created or posted.
public func spikePostToPid(event: CGEvent?, pid: pid_t) {
    event?.postToPid(pid)
}
```

```console
$ swiftc -parse -parse-as-library /tmp/.../EventPost.swift
parse exit=0

$ swiftc -emit-library -parse-as-library -o /tmp/.../libeventpost.dylib /tmp/.../EventPost.swift
link exit=0

$ nm -u /tmp/.../libeventpost.dylib | grep -iE 'CGEventPostToPid|postToPid'
_CGEventPostToPid

$ otool -L /tmp/.../libeventpost.dylib | grep -i coregraphics
	/System/Library/Frameworks/CoreGraphics.framework/Versions/A/CoreGraphics (compatibility version 64.0.0, current version 2050.1.6)
```

An earlier form of the probe failed and is recorded here because both failures are API facts:

```console
$ # let post: (CGEvent?, pid_t) -> Void = CGEventPostToPid
error: cannot convert value of type '(pid_t, CGEvent?) -> Void' to specified type '(CGEvent?, pid_t) -> Void'

$ # same reference, executable link
error: 'CGEventPostToPid' has been replaced by instance method 'CGEvent.postToPid(_:)'
note: 'CGEventPostToPid' was obsoleted in Swift 3
```

## Observed result

- The **C symbol** `CGEventPostToPid` is exported by CoreGraphics 2050.1.6 and is linkable: the
  emitted dylib carries `_CGEventPostToPid` as an undefined symbol.
- The C signature is `void CGEventPostToPid(pid_t pid, CGEventRef event)` — **pid first**, event
  second.
- Swift 3 obsoleted the imported free function in favour of the instance method
  `CGEvent.postToPid(_:)`. The instance method still lowers to the same `_CGEventPostToPid` symbol,
  which is why the link proof uses it.
- Nothing was posted. A `CGEvent` was never created, so no Input Monitoring or Accessibility check
  was exercised at runtime.

## Decision it unblocks

`RE4` can bind `CGEventPostToPid` directly from Rust (`extern "C" { fn CGEventPostToPid(pid: pid_t,
event: CGEventRef); }` in `cu-macos`) and does not need an Objective-C/Swift shim just to reach the
symbol. It also fixes the argument order and the availability floor (macOS 10.11) before any input
code is written. The port must never use the focus-stealing `CGEventPost`; this probe validates the
pid-scoped alternative named in the design.

## ENTRY (RE4)

`ENTRY: RE4` — live pid-scoped injection. Posting needs:

- a target process with a known pid and an observable effect (a synthetic app on the golden host);
- the **Input Monitoring** and/or **Accessibility** TCC grant for the posting binary, which cannot be
  granted non-interactively;
- a signed binary, because TCC keys the grant to the code identity.

The first RE4 task must post a harmless event (for example a key-up or a click at a known point) to a
synthetic app's pid, verify the app observed it, and record the refused case with no grant. This
probe proves linkability only.

## ENTRY attempt — 2026-12-17 (refused / no grant; not a pass)

**Host:** macOS 27.3 (26C60) arm64 (`sw_vers`). **Attempt:** post one harmless key-up
(virtual key `0x00`, `keyDown=false`) to a synthetic AppKit observer's pid and record what the
observer saw. No TCC database edit, no `sudo`, no grant shortcut, and no attempt to move the cursor.

**Signing identity.** The G2 identity is not present in this host's keychain, so a new signed bundle
grant could not be created (the existing granted harness binary cannot post events):

```console
$ security find-identity -v -p codesigning
     0 valid identities found

$ codesign --force --options runtime --sign "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" dummy
Developer ID Application: MARK BUCKAWAY (XYXZZT45G4): no identity found
codesign_exit=1
```

**Synthetic observer.** A minimal AppKit app (`Observer.swift`, temporary under
`/tmp/anton-cu-entry/`) writes its pid to a file, opens a window, installs
`NSEvent.addLocalMonitorForEvents(matching: [.keyDown, .keyUp, .flagsChanged])`, logs each observed
event, and self-enqueues one `NSEvent.keyEvent(.keyUp, keyCode: 0x00)` at +2 s to prove the monitor
path works. Built with `swiftc -O Observer.swift -o observer` (exit 0), wrapped as an ad-hoc signed
`Observer.app` (`codesign --force --sign - Observer.app`, exit 0) and launched with
`open -n /tmp/anton-cu-entry/Observer.app --args /tmp/anton-cu-entry/events.log /tmp/anton-cu-entry/pid.txt`.

**Poster.** `Poster.swift` prints `AXIsProcessTrusted()`, creates
`CGEvent(keyboardEventSource: nil, virtualKey: 0x00, keyDown: false)` and calls
`event.postToPid(pid)` (the Swift instance method that lowers to `_CGEventPostToPid`). Built with
`swiftc -O Poster.swift -o poster` (exit 0). Run twice against the observer pid: directly from the
shell, and as an ad-hoc signed `Poster.app` launched with
`open -n -W /tmp/anton-cu-entry/Poster.app --args <pid> /tmp/anton-cu-entry/open-result.txt`.

**Observed output:**

```console
$ /tmp/anton-cu-entry/poster 80565 /tmp/anton-cu-entry/direct-result.txt
AXIsProcessTrusted=false postToPid=pid:80565,virtualKey:0x00,keyDown:false

$ open -n -W /tmp/anton-cu-entry/Poster.app --args 80565 /tmp/anton-cu-entry/open-result.txt
open_exit=0
$ cat /tmp/anton-cu-entry/open-result.txt
AXIsProcessTrusted=false postToPid=pid:80565,virtualKey:0x00,keyDown:false

$ cat /tmp/anton-cu-entry/events.log
observer-ready pid=80565
observer-state active=false keyWindow=false
observer-local-selftest-enqueue
event type=11 keyCode=0 chars=a
```

**Result: refused / no grant (recorded as-is).** Both posters reported `AXIsProcessTrusted=false`,
and the synthetic observer saw only its own locally enqueued key-up (`type=11`, keyCode 0), never
the externally posted pid-scoped event. This is the no-grant refused case required by the ENTRY
rule, not a live-injection pass. A signed bundle with the G2 identity grant (or a harness binary
that performs the post) is still needed to record the observed-effect case; tracked as `BLOCKING:`
for the `tcc-integration` lane.
