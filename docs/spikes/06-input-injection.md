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
