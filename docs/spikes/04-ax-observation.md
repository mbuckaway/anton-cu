# 04-ax-observation

**Probe:** whether the Accessibility preflight API is callable and what this host currently reports,
before any AX tree capture is attempted.
**Status:** PASS for the preflight check; ENTRY for tree capture and Electron priming.
**Run:** 2026-12-11 on the probe host.

## What was run

Source (`/tmp/anton-cu-spike04.*/AXTrust.swift`):

```swift
import ApplicationServices
print("AXIsProcessTrusted() = \(AXIsProcessTrusted())")
```

```console
$ swiftc -o /tmp/.../ax-trust /tmp/.../AXTrust.swift
compile exit=0

$ /tmp/.../ax-trust
AXIsProcessTrusted() = false
run exit=0
```

`AXIsProcessTrusted()` does not prompt; this call was safe to run and returned immediately.

## Observed result

- The Accessibility API is present and links (`import ApplicationServices`, compile exit 0).
- `AXIsProcessTrusted()` returns **`false`** for this ad-hoc, unsigned probe binary. The host has no
  Accessibility grant for it.
- No TCC prompt appeared. A prompt requires `AXIsProcessTrustedWithOptions` with the
  `kAXTrustedCheckOptionPrompt` option, or an actual AX call that the system refuses; neither was
  used.
- The result is a property of this binary's code identity, not a statement that Accessibility is
  unavailable on the host. TCC grants are per signed app; `AntonCU.app` will have its own grant.

## Decision it unblocks

`RE2` can use `AXIsProcessTrusted()` as the cheap, non-prompting status check in the service and in
onboarding, and reserve the prompting variant for the shell (the only process allowed to ask the
user; see `docs/runbooks/permissions-and-tcc.md`). It also confirms that the Phase-0 host cannot
produce AX evidence without a grant.

## ENTRY (RE2)

`ENTRY: RE2` — AX tree capture and Electron priming. This needs a running GUI session with the
**Accessibility** TCC grant for the capturing binary, which cannot be granted non-interactively
(no `tccutil` grant path exists; editing `TCC.db` is forbidden by the project's permission rules).
The first RE2 task must:

- launch a signed `AntonCU.app` (or a signed test harness) and have the user grant Accessibility
  once on the golden host;
- capture a bounded AX tree for a native app and for an Electron app, recording node count, depth,
  truncation and page-lease timing;
- verify the Electron priming path (activation/first-tree warm-up) against a real Electron target.

Until that grant exists, `RE2` has API-level confidence only.
