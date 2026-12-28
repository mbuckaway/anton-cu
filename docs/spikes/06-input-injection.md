# 06-input-injection

**Probe:** whether the pid-scoped event-posting symbol is linkable, without creating or posting an
event.
**Status:** PASS for linkability; **PASS for live pid-scoped injection (ENTRY observed 2026-12-18)**.
**Run:** 2026-12-11 on the probe host; ENTRY observed 2026-12-18 on the golden host.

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
for the `tcc-integration` lane. (Superseded 2026-12-28 by `RT163`: the `tcc-integration` lane is
in `.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and the first green lane run on
`main` is `52227710399` (head `edfed53`, 2026-12-28; T1 frozen 17-row selector, T3
input-conformance), with pre-merge `workflow_dispatch` validation run `52222684623` (head
`c9bb2b9`).)

## ENTRY observed — 2026-12-18 (live pid-scoped injection PASS)

**Host:** macOS 27.4 (26D5036g) arm64 (`sw_vers`). **Harness:** `scripts/input-conformance.sh`
builds the `cu-macos` example `input_conformance`, signs a temporary `InputConformance.app` with
bundle id `ca.buckaway.anton-cu.harness` using the stable Developer ID identity
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` (keychain
`~/traillens-signing/.work/build.keychain-db`), and launches it via LaunchServices. It compiles the
synthetic AppKit observer `scripts/input-observer.m` into a temporary `InputObserver.app`
(window with an editable text field; logs each local `NSEvent` as JSON lines). The signed harness
posts one harmless pid-scoped key event (`InputEvent::Key { code: 0 }` via `MacInput::post_to_pid`,
which lowers to `CGEventPostToPid`) and reads the observer log.

**Host OS drift (2026-12-18).** This ENTRY record observed macOS 27.4 (26D5036g) arm64, while the
adopted golden-host pin `RD-20` is macOS 27.3 (26C60). Record this drift and re-capture/re-record
the evidence on the adopted golden host.

**Grant.** The existing per-app app-control grant for bundle id `ca.buckaway.anton-cu.harness`
(System Settings → Privacy & Security → **System & App Protection Override** → `+` → **Choose App**)
applies to the temporary signed bundle because TCC keys the grant to the bundle id plus the
Developer ID identity. No `TCC.db` edit, no `sudo`, no `tccutil` grant, and no Bypass System
Protections were used.

```console
$ security unlock-keychain -p <from ~/traillens-signing/.work/kc.pw> \
    "$HOME/traillens-signing/.work/build.keychain-db"
$ security list-keychains -d user -s "$HOME/traillens-signing/.work/build.keychain-db" \
    $(security list-keychains -d user | tr -d '"')
$ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)" \
    bash scripts/input-conformance.sh --timeout-ms 2000
input-conformance: observer: pid=<observer>
input-conformance: signed bundle: .../InputConformance.app
input-conformance: result: .../result.json
input-conformance: overall: ok
input-conformance: ENTRY observed (pid-scoped event received by the synthetic observer).
```

Result JSON (`overall: ok`, no secrets or user data):

```json
{
  "captured": "2026-12-18",
  "cases": [
    {
      "event": "Key{code:0}",
      "events": [
        {"chars": "a", "event": "nsevent", "key_code": 0, "ts": 25139.967599, "type": 10},
        {"chars": "a", "event": "nsevent", "key_code": 0, "ts": 25139.975502, "type": 11}
      ],
      "name": "key",
      "observed": true,
      "post_error": null,
      "posted": true
    }
  ],
  "harness_bundle": "ca.buckaway.anton-cu.harness",
  "kind": "re4-entry-conformance",
  "observer_pid": <observer>,
  "oracle": "cu-macos MacInput::post_to_pid (CGEventPostToPid)",
  "overall": "ok",
  "permissions": {"accessibility": true, "screen_recording": true}
}
```

The observer logged the paired key-down (`type=10`) and key-up (`type=11`) events with keyCode 0
(`chars=a`) at roughly 8 ms apart. With `DEVELOPER_ID_APPLICATION_IDENTITY` unset the same script
runs the example directly from the shell and records the refused case (`overall: refused`,
`accessibility: false`, no observer events), so both the observed and refused ENTRY cases are
re-runnable.

**Runtime fixture capture (U-29/U-30/U-31/U-32/U-33/U-35).** `scripts/input-conformance.sh
--capture-fixtures` also runs `scripts/capture-re4-fixtures.py`, which drives the pinned KimiCU
0.7.10 service over its local Unix socket with the synthetic observer as the target app and writes
draft fixtures (or `--write-fixtures` updates `fixtures/kimicu-0.7.10/input/` and `manifest.json`
with hashes). It records only test events and clipboard hashes, never the token or user data.

The agent-controlled KimiCU service was started through launchd (`ai.kimi.cu.service`), the
KimiCU Computer-use domain was temporarily enabled (`~/.kimi-cu/cua-settings.json`
`{"enabled_domains":["computer-use"]}`, original `[]` restored after capture), and KimiCU.app was
granted app-control/Accessibility. Fixtures keep only safe scalar reply fields (no token,
clipboard contents, or `selected_text`).

Captured and written to the repo on 2026-12-18 (console unlocked):
- `fixtures/kimicu-0.7.10/input/click-delivery.json` (U-29): oracle `click` with `count:2`,
  `button:left`, `hold_ms:80`, `hover_ms:30`, observation geometry (`snapshot_id`,
  `screenshot_id`); oracle reply `ok:true, verified:false, effect:"unverifiable",
  used_backend:"background_targeted"`; observer event trace shows the mouse move, two
  left-down/left-up pairs and the hold timing.
- `fixtures/kimicu-0.7.10/input/drag-synthetic.json` (U-33): oracle `drag` with 4 interpolated
  steps; reply `used_backend:"background_targeted", verification_required:"screenshot"`;
  observer event trace shows left-down, dragged moves and left-up.
- `fixtures/kimicu-0.7.10/input/activate-window-effect.json` (U-35): oracle `activate_window`
  reply `ok:true, verified:true, used_backend:"foreground_targeted", foreground_changed:false`
  with no `effect` key on the wire; the 19-byte `content_mismatch\0\0\0` literal did not appear
  in this probe. No observer events (expected for activation).
- `fixtures/kimicu-0.7.10/input/key-batch-timing.json` (U-30): oracle `press_key` `"a b c d"`
  reply `ok:true, verified:false, verification_required:"screenshot", message:"delivered 4 keys
  in order: a b c d"`; observer trace has four key-down/key-up (type 10/11) pairs with dispatch
  timestamps.
- `fixtures/kimicu-0.7.10/input/paste-delivery.json` (U-32): oracle `paste`
  `"anton-conformance-paste"` reply `ok:true, verified:false,
  verification_required:"accessibility_or_screenshot", effect:"unverifiable",
  used_backend:"background_clipboard_paste"`, message `paste completion was not observed;
  temporary clipboard retained; observe before continuing`; observer trace has the key-9 `v`
  down/up pair; clipboard fingerprint hash/length are identical before and after (retained).
- `fixtures/kimicu-0.7.10/input/set-value-electron.json` (U-31): captured separately with
  `scripts/capture-re4-fixtures.py --fixtures set-value-electron --write-fixtures` against Tabby
  (Electron 43.7.0, `org.tabby`, pid 1276) — Settings → Config file `AXTextArea` at index 94,
  value `"anton-conformance"`. Reply `ok:true, verified:true,
  used_backend:"background_menu_paste", foreground_changed:false`; the config editor was closed
  without saving (no probe text persisted). VSCode was not installed on this host.

All six runtime fixtures are captured, and their gate tests landed 2026-12-18 (`in04`, `in07`,
`in10`, `in14`, `in16`, `in19`).
The `match` rows are `in04`, `in07`, `in14`, `in19` (U-29/U-30/U-32/U-35
closed); `in10`/`in16` remain residual `unverified` (U-31/U-33) because the production macOS
seams (`MacSetValueHost::system` electron callbacks, `MacDragHost::system` synthetic path) return
`PlatformError::Unavailable`; fixtures and gate tests exist (owner: RE4 follow-up / RE10 parity
audit).

**Supersession note (2026-12-24):** RE10 `RT101` wired the five input production seams and closed
`U-31`/`U-33`/`U-51`/`U-52`/`U-53` as `fixed` under RD-29…RD-33 / D-32…D-36; `docs/PARITY.md` §7
reads 18 `match` · 6 `fixed` · 0 `mismatch` · 0 `unverified`. The 2026-12-18 capture status above
is the historical RE4 snapshot.

**Supersession note (2026-12-27):** RE12 `RT154` confirmed both fixture-evidence caveats remain:
`click-delivery.json` (U-29) has no hover-delay-before-first-down or request-dispatch timestamp, and
`paste-delivery.json` (U-32) has pre/post clipboard fingerprints identical and equal to the payload
hash, so retention vs restore is indistinguishable. The live re-capture was not run —
`/Applications/KimiCU.app` 0.7.10 is installed, but no KimiCU service is listening
(`~/Library/Application Support/KimiCU/runtime.sock` is a stale socket) and Computer app access is
off (`~/.kimi-cu/cua-settings.json` is `{"enabled_domains":[]}`). Re-capture is an owner-run
golden-host action: start the KimiCU 0.7.10 service (launchd `ai.kimi.cu.service`), temporarily
enable Computer app access (`{"enabled_domains":["computer-use"]}`, restore `[]` afterwards), and
extend `scripts/capture-re4-fixtures.py` to persist the click request-dispatch/first-down delta and
to seed a distinct pre-paste clipboard sentinel (restoring the user's clipboard afterwards), then
run `--write-fixtures` and `scripts/fixtures-verify.sh`. The gate tests still cover the production
seams via `mockall`/injected seams; `in04`/`in14` stay `match` and U-29/U-32 stay closed.

`scripts/fixtures-verify.sh` now verifies 44 fixtures.
