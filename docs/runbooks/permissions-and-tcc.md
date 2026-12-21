# Permissions and TCC — Anton-CU

**Status:** Target (RE6/RE7). The permission flow, onboarding card, and launch agent do not exist yet;
this runbook is the contract they implement. Apple's TCC behaviour described here is stable platform
behaviour, not a project fact. §1a records the macOS 27.3 app-control grant split (Privacy & Security
→ System & App Protection Override), the RD-21/RD-22 grant-path decisions and the fine-grained
permission review resolved by those decisions (implementation tracked in RE6 `RT63` and RE7 `RT71`).

**Decides:** `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.5 (permissions and desktop access), RD-6
(background input; no global event post), RD-7 (local only), RD-11 (bundle identifier, launch-agent
label). Signing and notarization are `docs/runbooks/release-signing.md`; the app's signature is what
TCC keys a grant to.

**Applies to:** `AntonCU.app` (the `LSUIElement` shell, the only process that requests permissions),
the per-user service (`anton-cu service`), onboarding, the control panel, and local development.

**Companions:** `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.4–§4.5 and §13,
`docs/runbooks/release-signing.md` (entitlements, hardened runtime),
`docs/runbooks/local-development.md` (dev builds and the state dir),
`docs/runbooks/protocol-compatibility.md` (peer identity is not TCC).

---

## The rules, up front

1. **TCC is the boundary; the app never bypasses it.** No editing `TCC.db`, no disabling SIP, no
   `sudo` trick, no private API, no "grant on behalf of". A denied permission is a refused operation.
2. **The app requests; the service does not prompt.** TCC prompts appear in the user's GUI session. A
   launchd-spawned background service cannot show one. The `LSUIElement` app is the requesting
   process; the service consumes the resulting grant.
2a. **Full Disk Access cannot be prompted at all.** There is no request API for
   `kTCCServiceSystemPolicyAllFiles`: the app only opens
   `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`, the user adds the app and
   authenticates, and the grant must be held by the process that performs the write (RD-16). Full Disk
   Access is asked for just-in-time, only when the user turns on Safari automation, and a missing grant
   is a typed refusal, never a silent failure.
3. **No permission is requested without a user action.** Requests happen in onboarding, from a
   "Grant permissions" row, or from a feature the user just invoked. Never at launch, never in a loop,
   never on a timer.
4. **Probe without prompting; guide when denied.** `probe/ensure` checks silently and polls (~0.5 s,
   ~240 s timeout) and returns the current values — a timeout is not an error. `guide` opens the
   System Settings pane and shows the onboarding card.
5. **Accessibility, Screen Recording, and Input Monitoring are TCC grants, not entitlements.** The
   release entitlements file is empty. No `com.apple.security.*` entitlement grants any of them.
6. **Input Monitoring is advisory, not core.** It is needed only by a feature that listens to global
   input. The core tool path uses Accessibility + Screen Recording and posts input to a target pid.
7. **Desktop access is an app setting, not a TCC permission.** It is a separate toggle in
   `desktop-access.json`; tools that drive the desktop are refused with `desktop_access_denied` when it
   is off. Turning it off lets an in-progress operation finish safely.
8. **A grant is revocable at any moment.** The app re-probes before capture/input; it never caches
   "granted" for the process lifetime. A revoked grant yields a typed failure, never a silent no-op.
9. **Screen Recording may require a relaunch.** The UI says so. The app does not pretend a grant took
   effect before the relaunch.
10. **The service runs as the user, with no privileged helper.** The launch agent is per-user
    (`~/Library/LaunchAgents/`), the socket and token are `0600`, and `sudo` is never part of install,
    update, or operation.
11. **The release carries no debug entitlement.** No `get-task-allow`; hardened runtime on; the app is
    signed and notarized with Developer ID Application.
12. **A permission failure is typed and visible.** The panel names the missing permission; a screenshot
    without Screen Recording fails immediately and does not prompt behind the user's back.

## How to use this file

| You need to… | Read |
|---|---|
| Understand which permission a feature needs | §1, and §1a for the macOS 27.3 app-control grant |
| Implement or debug onboarding | §2; §1a for the 27.3 override flow and the fine-grained review |
| Grant/reset permissions on a dev machine | §3 |
| Diagnose "it's on in Settings but the app can't use it" | §4 gotchas |
| Install/start the launch agent | §5 |
| Ship a build and keep grants stable | §6, and `release-signing.md` |

## 1. The permissions

| Permission | TCC service | Check (no prompt) | Request (prompts) | System Settings pane | Reset | Denied behaviour |
|---|---|---|---|---|---|---|
| Accessibility | `Accessibility` | `AXIsProcessTrusted()` | `AXIsProcessTrustedWithOptions([kAXTrustedCheckOptionPrompt: true] as CFDictionary)` | below macOS 27.3: `x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`; macOS 27.3+: Privacy & Security → System & App Protection Override (`+` → **Choose App**, RD-21; §1a) | `tccutil reset Accessibility io.github.mbuckaway.anton-cu` | no AX tree, no element actions; input cannot be targeted; typed failure |
| Screen Recording | `ScreenCapture` | `CGPreflightScreenCaptureAccess()` | `CGRequestScreenCaptureAccess()` | `x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture` | `tccutil reset ScreenCapture io.github.mbuckaway.anton-cu` | screenshots fail immediately; no prompt on the capture path; relaunch after grant |
| Input Monitoring | `ListenEvent` | `IOHIDCheckAccess(kIOHIDRequestTypeListenEvent)` | `IOHIDRequestAccess(kIOHIDRequestTypeListenEvent)` | `x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent` | `tccutil reset ListenEvent io.github.mbuckaway.anton-cu` | global listeners unavailable; core tool path unaffected |
| Full Disk Access | `SystemPolicyAllFiles` | `open("~/Library/WebDriver", O_RDONLY\|O_DIRECTORY\|O_CLOEXEC)` — `EPERM` is denied, `ENOENT` is "not created yet"; `stat`/`fileExists` is never the probe | **none** — no request API; open `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` and the user adds the app | `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` | `tccutil reset SystemPolicyAllFiles io.github.mbuckaway.anton-cu` | the Safari plist write is refused with `webdriver_plist_denied`; agent config still proceeds; nothing is written |
| Desktop access (app) | none | read `desktop-access.json` | the toggle | the app's Computer apps route | delete/reset the setting | `desktop_access_denied`; in-progress operation finishes |

- `AXIsProcessTrusted()` and the two `CG*ScreenCaptureAccess` functions cache within the process in
  ways that are not part of the API contract. Re-probe at operation boundaries; never trust a value
  read minutes ago.
- `AXIsProcessTrustedWithOptions(prompt: true)` shows the system prompt **once per call**. Calling it
  repeatedly is user-hostile and is a review failure.
- Screen Recording: after the user grants it, the running process keeps its old (denied) state until a
  relaunch. The onboarding card says "granted — relaunch to finish" and offers the relaunch.
- ScreenCaptureKit can return empty or failed frames when the permission is absent. Preflight and
  refuse; never ship a blank image as a successful screenshot.

### 1a. macOS 27.3 — app-control grants under System & App Protection Override

Below macOS 27.3 the guide opens Privacy & Security → Accessibility
(`x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility`). On macOS 27.3
and later that legacy pane is assistive-technology-only; it is no longer where general app-control
(desktop automation) grants are enabled. App-control grants live under **Privacy & Security → System
& App Protection Override**.

- **Grant path (RD-21).** Below macOS 27.3 the guide opens the legacy Accessibility pane. On macOS
  27.3 and later the guide opens Privacy & Security → System & App Protection Override and instructs
  `+` → **Choose App** for the signed Anton-CU app. The service produces the guide variant and the
  shell renders it; `probe` and `ensure` keep their no-prompt and timeout semantics (§2). The
  override pane deep link is not proven, so it is recorded as `DESIGN.md` Q15 and verified on the
  golden host in RE7 `RT71`, with a Privacy & Security root fallback if no deep link exists. The
  public trust probe does not report whether a grant came from Choose App or the broad override, so
  no scope-probe API is invented.
- **Fine-grained posture (RD-22).** The supported grant path on macOS 27.3 and later is per-app
  Choose App scoping for the signed Anton-CU app. The pane also offers a broad machine-wide override
  (the bypass option for System Protections); it is a platform fact and is **forbidden as a product
  path**: never instruct, request, require or rely on it. The development host's broad override
  grant is a recorded test-host fact only (`docs/spikes/17-observation-plane.md` §Golden-host /
  real-AX ENTRY record), never a product path.
- **TCC keys to the signed code identity.** The grant follows the bundle id plus the designated
  requirement/signing identity, not a path or process name. A rebuilt ad-hoc binary is a new identity
  and needs a fresh grant (§4 G-1, G-9).
- **Responsible-process attribution.** A direct shell child (for example a binary spawned from
  Terminal or the `kimi` parent) is attributed to its responsible process (the terminal / parent app),
  not to the binary's own bundle. A bundle launched via LaunchServices (`open` / Finder) is attributed
  to its own signed bundle identity. To obtain a grant for a signed test harness, launch it as a
  signed bundle — for example bundle id `ca.buckaway.anton-cu.harness` — via LaunchServices and grant
  that app explicitly; a bare CLI launched from a shell does not inherit the harness's own grant.
  The golden-host RE2 conformance harness was granted this way and verified with
  `AXIsProcessTrusted() == true`.
- **No grant shortcuts.** Only the user can make the grant. There is no `tccutil` grant path, never
  edit `TCC.db` (user or system), never disable SIP, and never use `sudo`.
- **Review resolved.** The user-requested fine-grained permission review is resolved by RD-21 and
  RD-22: the onboarding/guide flow uses the OS-aware variant and per-app Choose App scoping, never
  the broad override. Implementation is tracked in RE6 `RT63` (onboarding copy and guide variant) and
  RE7 `RT71` (service guide routing, golden-host pane verification and `Q15` fallback). The frozen
  UI gap register records the follow-up (`docs/ui/UI-GAP-REGISTER.md` §4).

## 2. The permission flow (what the app implements)

**`probe`** — read all required values with the no-prompt APIs; return a typed state per permission
(`granted`, `denied`, `not_determined`, `restricted`) plus the desktop-access toggle. No dialog, no
side effect.

**`ensure`** — probe; if everything required is granted, complete immediately; otherwise start a
waiter that polls (~0.5 s) until granted or ~240 s elapse. On timeout, return the current values — it is
**not** an error, and it does not escalate to a prompt.

**`guide`** — the service returns the OS-aware guide variant and the shell renders it (below macOS
27.3 the legacy Accessibility pane; on macOS 27.3 and later Privacy & Security → System & App
Protection Override with `+` → **Choose App**, RD-21), opens the service-returned pane
(`open "x-apple.systempreferences:…"` or the Privacy & Security root fallback), shows the floating
onboarding card docked beside Settings, and polls. The card explains the benefit, offers a draggable
app icon for the TCC list below macOS 27.3 (on macOS 27.3+ it instead points to `+` → **Choose App**
for the signed app; §1a), and advances through "I've turned it on" → "Finish & apply". Screen
Recording adds the relaunch step. The guide variant changes the pane and copy only; `probe` and
`ensure` semantics are unchanged.

**Onboarding order** — Accessibility first (the core capability), then Screen Recording. Input
Monitoring is offered only when the user enables a feature that needs it. Full Disk Access is never
prompted and never a waiter condition: `permissions.ensure{needs_fda:true}` reports its current state
(`granted`/`denied`/`absent`, probed with `open(2)` per §1), never blocks the onboarding waiter or
auto-open, and the user is guided to the Full Disk Access pane just in time when Safari automation
needs it (there is no prompt API). Desktop access is explained in the Computer apps route, separately
from TCC.

**Denials do not crash the app.** The panel reports exactly which permission is missing; operations
that need it return the typed failure.

## 3. Granting and resetting on a development machine

```sh
# What the app is, and what it is signed with (the identity TCC keys the grant to).
codesign -dvvv dist/AntonCU.app
codesign -d --entitlements :- dist/AntonCU.app     # must be an empty <dict/>

# Open the pane the onboarding card opens (OS-aware variant, §1a).
# Below macOS 27.3, Accessibility opens the legacy pane:
open "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
# On macOS 27.3+, the guide opens Privacy & Security → System & App Protection Override
# (RD-21; its deep link is unproven, DESIGN.md Q15), falling back to the Privacy & Security root:
open "x-apple.systempreferences:com.apple.preference.security"
# then navigate to the pane and use + → Choose App for the signed Anton-CU app.
open "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
open "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
open "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles"

# Reset only this app's grant for one service (development only).
tccutil reset Accessibility   io.github.mbuckaway.anton-cu
tccutil reset ScreenCapture   io.github.mbuckaway.anton-cu
tccutil reset ListenEvent     io.github.mbuckaway.anton-cu
tccutil reset SystemPolicyAllFiles io.github.mbuckaway.anton-cu

# Reset every service for this app only.
tccutil reset All io.github.mbuckaway.anton-cu
```

Never run `tccutil reset All` **without** the bundle id: it resets every app's grants on the machine.
Never edit `~/Library/Application Support/com.apple.TCC/TCC.db` or
`/Library/Application Support/com.apple.TCC/TCC.db`; both are SIP-protected and editing them is both
fragile and a security-boundary violation.

## 4. Gotchas

- **G-1 — the permission is on in Settings, but the app says denied.** A rebuilt ad-hoc bundle is a new
  code identity; the old grant belongs to the previous build. Fix: sign the dev bundle with a stable
  self-signed identity (spike 07's throwaway cert), or reset and re-grant after each rebuild. This is
  the single most common false alarm.
- **G-2 — Screen Recording was granted and capture still fails.** The process predates the grant. Fix:
  relaunch the app. The onboarding card must say so; do not retry the capture in a loop.
- **G-3 — no prompt appears from the service.** The launchd-spawned service has no UI session and
  cannot present a TCC prompt. Fix: request from the app, and have the app hand the result to the
  service through the state/permission surface — never call the request API from the service.
- **G-4 — the prompt appears twice, or on every launch.** `AXIsProcessTrustedWithOptions(prompt:
  true)` was called outside a user action. Fix: only `guide` (or an explicit "Grant") prompts; launch
  probes silently.
- **G-5 — the Computer apps toggle is off, and the app blames TCC.** Desktop access is a separate app
  setting, not a TCC grant. Fix: read `desktop-access.json` and return `desktop_access_denied`; the
  panel points at the toggle, not at System Settings.
- **G-6 — a reset broke unrelated apps.** `tccutil reset All` ran without a bundle id. Fix: always
  pass `io.github.mbuckaway.anton-cu`.
- **G-7 — Accessibility is granted, but clicks land on the wrong element.** AX is trusted; the snapshot
  binding is stale. Fix: re-observe and re-bind (snapshot id + index + screenshot id); do not post
  input against an expired page lease (`protocol-compatibility.md` G-6).
- **G-8 — a CI or headless run tries to test the permission flow.** TCC prompts do not exist there.
  Fix: unit-test the state machine with injected permission probes; the GUI flow is proven manually,
  never in CI.
- **G-9 — the drag-to-Applications install keeps the old grant; the `dist/` copy does not.** They are
  different bundle paths/signatures. Fix: TCC follows the signed identity, so use one signed build; for
  ad-hoc dev, expect a fresh grant per build.
- **G-10 — the app is notarized, but a permission still fails on a user's Mac.** Screen Recording
  consent can be re-asked by macOS (Sequoia introduced periodic re-consent) and can be revoked at any
  time. Fix: re-probe at every operation boundary and return the typed failure; never assume a grant is
  permanent.
- **G-11 — macOS 27.3: the app is granted under Accessibility but still cannot control other apps.**
  On 27.3 the Accessibility pane is assistive-technology-only; app-control grants live under Privacy
  & Security → System & App Protection Override. Fix: use the pane's `+` → **Choose App** per-app
  scoping for the signed Anton-CU app (RD-21/RD-22), ensure the process is the signed bundle identity
  launched via LaunchServices (a direct shell child is attributed to its responsible
  terminal/parent process), and re-probe `AXIsProcessTrusted()`. Never instruct or rely on the broad
  machine-wide override; it is a test-host fact only. See §1a.

## 5. The launch agent (the service's lifecycle)

- Path: `~/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (per-user, created on first
  run). `ProgramArguments = [<bundle>/Contents/MacOS/anton-cu, service]`.
- `SMAppService` is the modern registration path; `launchctl bootstrap` is the documented fallback.
- Commands for development:

```sh
launchctl bootstrap "gui/$(id -u)" "$HOME/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist"
launchctl print    "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
launchctl kickstart -k "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
launchctl bootout  "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
```

- The agent binds nothing but the per-user UDS; the socket and token are `0600`; the service runs as
  the user. If a step needs `sudo`, the design is wrong.
- A crashed or replaced daemon rebinds the socket (the watchdog probes and rebinds); the app reports
  the connection state rather than silently reconnecting forever.

## 6. Shipping a build that keeps its grants

- Sign with Developer ID Application, hardened runtime, timestamp; notarize and staple
  (`docs/runbooks/release-signing.md`). The stable signature is what keeps a user's grants across
  updates.
- The entitlements file is empty; `codesign -d --entitlements :-` must show an empty dictionary.
- No `get-task-allow`; the release never attaches a debugger.
- The bundle id is `io.github.mbuckaway.anton-cu` and does not change between versions. A bundle-id
  change is a new app as far as TCC is concerned, and every user re-grants.

## 7. Banned here, and why

| Never | Why |
|---|---|
| Editing `TCC.db` (user or system) | SIP-protected; a boundary violation and a fragile hack |
| Disabling SIP, or `sudo`-ing around a permission | the security boundary is the product's premise |
| `sudo` or a root helper to write `~/Library/WebDriver` | Full Disk Access is a user grant; escalation is the same boundary violation (`docs/ARCHITECTURE.md` RD-16) |
| Adding an Accessibility/Screen Recording/Input Monitoring/Full Disk Access entitlement | they are TCC grants; an entitlement changes nothing (Full Disk Access has no entitlement at all) |
| Treating Full Disk Access like a promptable permission | there is no request API; the app guides only |
| The broad machine-wide override (the override pane's bypass option) | forbidden as a product path (RD-22); Choose App per-app scoping is the supported grant path |
| `get-task-allow` in a release | allows debugger attach; never in a notarized build |
| Requesting a permission at launch, on a timer, or in a loop | user-hostile, and a review failure |
| Calling the TCC request APIs from the launchd service | it has no UI session and cannot prompt |
| Treating `ensure` timeout as an error | the design returns current values; the user decides |
| Assuming a grant is permanent | it is revocable at any time (re-consent, revocation, a new signature) |
| Caching "granted" for the process lifetime | Screen Recording in particular needs a relaunch/reprobe |
| `tccutil reset All` without a bundle id | resets every app's grants on the machine |
| Prompting behind the user's back on the capture path | `docs/ANTON-CU-DESIGN-AND-FLOW.md` §13; a screenshot without permission fails immediately |

## 8. Per-unit checklist

**A new feature that touches the desktop**

- [ ] It names which permission it needs (AX / Screen Recording / Input Monitoring / Full Disk Access / desktop-access).
- [ ] It probes at the operation boundary, not from a cached boolean.
- [ ] A denied permission returns a typed failure; the panel can name it.
- [ ] Full Disk Access is probed with `open(2)`, not `stat`, and a denial is not reported as "off".
- [ ] The desktop-access toggle is checked separately and returns `desktop_access_denied`.
- [ ] It is unit-tested with an injected permission state; no CI test prompts TCC.

**Onboarding / panel changes**

- [ ] `probe` never prompts; `guide` opens the OS-aware exact pane (legacy Accessibility pane below
      macOS 27.3; Privacy & Security → System & App Protection Override or the root fallback on
      macOS 27.3+, per §1a) and shows the card.
- [ ] Screen Recording includes the relaunch step.
- [ ] "Granted" is re-probed before it is displayed as granted.
- [ ] Input Monitoring is offered only for a feature that needs it.
- [ ] Full Disk Access is never prompted and never a waiter condition; `permissions.ensure{needs_fda:true}` reports its current state and the guide points at the pane just in time.

**A release build**

- [ ] `codesign -d --entitlements :-` shows an empty dictionary.
- [ ] `codesign -dvvv` shows `flags=0x10000(runtime)` and the Developer ID authority.
- [ ] `spctl --assess --type execute` accepts the app.
- [ ] The bundle id is unchanged; the signature is stable across the previous release.

## 9. Keeping this file true

| When this changes | Update |
|---|---|
| A TCC service, API, pane URL, or reset command | §1, §3, §4 in one PR |
| A permission with no prompt API (Full Disk Access) | Rule 2a, §1, §2, §3, §7, §8 and `R-77`; `docs/ARCHITECTURE.md` RD-16 |
| The permission flow (`probe`/`ensure`/`guide` semantics) | §2 and `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.5 |
| The desktop-access toggle or its file | Rules 7, §4 G-5, and `DESIGN.md` §3.1 |
| The launch-agent registration path or label | §5 and `DESIGN.md` §3.1–§3.2 |
| An entitlement decision | Rules 5 and 11, §6, and `release-signing.md` (the entitlements file) |
| The bundle identifier | §6 and `DESIGN.md` §3.1 |
| macOS behaviour (a new re-consent rule, a changed API) | §1, §4, and the minimum-OS statement in `CI-AND-RELEASE.md` §5.2 |
| macOS 27.3 app-control grant flow, the guide pane variant, or the fine-grained permission review | §1a, §2, §4 G-11, §7, and `docs/ui/UI-GAP-REGISTER.md` §4; RD-21/RD-22; implementation RE6 `RT63` and RE7 `RT71` (`DESIGN.md` Q15) |
