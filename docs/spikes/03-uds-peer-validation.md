# 03-uds-peer-validation

**Probe:** whether the Security-framework calls needed to validate a same-user UDS peer can be
resolved and linked from Swift, and what the Rust path must add.
**Status:** PASS for linkability; ENTRY for the live same-user gate.
**Run:** 2026-12-11 on the probe host.

## What was run

```console
$ swiftc -parse -parse-as-library /tmp/.../PeerValidation.swift
parse exit=0

$ swiftc -typecheck -parse-as-library -framework Security /tmp/.../PeerValidation.swift
typecheck exit=0

$ swiftc -emit-library -parse-as-library -framework Security -o /tmp/.../libpeer.dylib /tmp/.../PeerValidation.swift
link exit=0
```

Source (compile/link probe; nothing is called at runtime):

```swift
import Foundation
import Security

public func spikePeerValidation(pid: pid_t) {
    let attrs = [kSecGuestAttributePid as String: pid] as CFDictionary
    var guest: SecCode?
    let rc = SecCodeCopyGuestWithAttributes(nil, attrs, [], &guest)
    guard rc == errSecSuccess, let guest else { return }
    var staticCode: SecStaticCode?
    _ = SecCodeCopyStaticCode(guest, [], &staticCode)
    if let staticCode {
        var requirement: SecRequirement?
        _ = SecRequirementCreateWithString("anchor apple generic" as CFString, [], &requirement)
        if let requirement {
            _ = SecStaticCodeCheckValidity(staticCode, [], requirement)
        }
    }
}

public func spikeEntitlement() -> CFTypeRef? {
    guard let task = SecTaskCreateFromSelf(nil) else { return nil }
    return SecTaskCopyValueForEntitlement(task, "com.apple.security.get-task-allow" as CFString, nil)
}
```

Link evidence:

```console
$ nm -u /tmp/.../libpeer.dylib | grep -E 'SecCodeCopyGuestWithAttributes|SecTaskCopyValueForEntitlement|SecRequirementCreateWithString|SecStaticCodeCheckValidity'
_SecCodeCopyGuestWithAttributes
_SecRequirementCreateWithString
_SecStaticCodeCheckValidity
_SecTaskCopyValueForEntitlement

$ otool -L /tmp/.../libpeer.dylib | grep -i security
	/System/Library/Frameworks/Security.framework/Versions/A/Security (compatibility version 1.0.0, current version 62460.40.78)
```

Socket-level constants in the SDK header (`$(xcrun --show-sdk-path)/usr/include/sys/un.h`):

```console
88:#define LOCAL_PEERCRED          0x001           /* retrieve peer credentials */
89:#define LOCAL_PEERPID           0x002           /* retrieve peer pid */
93:#define LOCAL_PEERTOKEN         0x006           /* retrieve peer audit token */
```

## Observed result

- All four calls resolve and link: `SecCodeCopyGuestWithAttributes`,
  `SecRequirementCreateWithString`, `SecStaticCodeCheckValidity`, and
  `SecTaskCopyValueForEntitlement`. The dylib records them as undefined symbols and links
  `Security.framework` 62460.40.78.
- `swiftc -parse` alone does not consult the framework; the `-framework Security` type-check and
  `-emit-library` link are the meaningful proof.
- An executable build of this source needs a `main`; the link proof therefore uses
  `-emit-library`.
- The current SDK exposes **both** `LOCAL_PEERPID` (0x002, peer pid) and `LOCAL_PEERTOKEN` (0x006,
  32-byte audit token). The REA analysis of the pinned KimiCU 0.7.6 binary recorded peer validation
  via `LOCAL_PEERTOKEN` plus `SecCodeCopyGuestWithAttributes(kSecGuestAttributePid)`. The two are
  different kernel contracts: a pid is racy under pid reuse, an audit token is not.

## Re-pin note (2026-12-13)

The oracle was re-pinned from KimiCU 0.7.6 to **KimiCU 0.7.10** on 2026-12-13: binary SHA-256
`30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398`, with the contract artifacts
re-hashed and the `hello` fixture captured under `fixtures/kimicu-0.7.10/`. The linkability evidence
above is unaffected — it proves SDK headers and `Security.framework` symbols, not a property of the
KimiCU build. The `LOCAL_PEERTOKEN` + `SecCodeCopyGuestWithAttributes` note in §Observed result was
recorded against 0.7.6 and is kept as history; it has **not** been re-derived from the 0.7.10
binary, so the `ENTRY: RE5` below still stands for the peer-validation path.

## Decision it unblocks

`RE5` can implement the same-user gate in Rust as `getsockopt(fd, SOL_LOCAL, LOCAL_PEERPID,
&pid, &len)` followed by a Security-framework call with `kSecGuestAttributePid`, either through the
`security-framework` crate or a thin FFI shim in `cu-macos`. The symbols and framework are present;
no private API is needed for the signature check. The signed-requirement string
(`SecRequirementCreateWithString`) is the enforcement point, and `SecTaskCopyValueForEntitlement`
covers the entitlement check.

The `LOCAL_PEERPID` vs `LOCAL_PEERTOKEN` choice is a design decision for RE5, not a Phase-0 blocker:
both constants exist and both calls link. The audit-token variant needs the 32-byte token and
`SecCodeCopyGuestWithAttributes` with the audit-token guest attribute; the pid variant is simpler but
must accept the pid-reuse window or re-check after `SecCodeCopyStaticCode`.

## ENTRY (RE5)

`ENTRY: RE5` — the live same-user gate. It needs an actual socket pair, two processes, a signed
client identity, and a peer that is either accepted or refused. None of that exists yet, and a
self-signed throwaway cert is not a substitute for the real requirement string. First RE5 task:
open a UDS listener, connect a same-user peer, read the peer pid (and audit token if adopted), run
the `SecCode`/`SecTask` checks against a **signed** test peer, and record an accept and a reject
transcript. Until then the probe proves linkability only, not the gate.
