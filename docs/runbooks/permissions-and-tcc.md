# Permissions and TCC — Anton-CU

**Status:** Current. Updated 2026-12-31 for the zero-Full-Disk-Access Safari automation design
(`docs/runbooks/safari-automation.md`): Full Disk Access is removed from the product — there is no
FDA probe, no `needs_fda`, no `full_disk_access` field, and `crates/cu-macos/src/webdriver.rs` and
the plist write/backup/rollback are deleted. The permission runtime
(`crates/cu-macos/src/permissions.rs`), the admin ops (`permissions.ensure`, `permissions.guide`,
`status.get`, `mcp.safari.*`), the onboarding card and panel guides
(`apps/AntonCU/Packages/ShellKit`), and the bundled per-user launch agent
(`apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`,
`crates/cu-macos/src/launchd.rs`, `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/AgentRegistrar.swift`)
are landed (RE6/RE7 merged to `main`). §1a records the macOS 27.3 app-control grant split (Privacy &
Security → System & App Protection Override), the RD-21/RD-22 grant-path decisions and the resolved
fine-grained permission review. §1b records `OPEN-7` (closed 2026-12-28): the self-hosted `tcc-integration` lane on
`anton-tcc-arm64` is release-blocking and not a merge gate (the `tcc-integration` job landed in
`.github/workflows/ci.yml` since PR #39 (squash `edfed53`) and the `markmacmini-2` runner was
registered and verified online, 2026-12-27; the first green lane run on `main` is CI run
`52227710399` on `edfed53`, 2026-12-28). §1c records the golden-host lane setup and the RT156 real-TCC re-identity, RT158 live
masked-auth-dialog and RT159 real signed-peer records. §1d records the lane host setup: runner
registration, host prerequisites and verify commands. Apple's TCC behaviour described here is
stable platform behaviour, not a project fact.

**Updated 2027-01-01 (`topic/permission-guide`, uncommitted working tree; not merged and not
released):** the permission guide is a single non-activating floating panel docked 16 pt to the
left or right of the System Settings window inside the screen `visibleFrame` — never below it —
with a centered fallback when no Settings window is found; on macOS 27.4 the `Privacy_Accessibility`
link opens **System & App Protection Override** and `Privacy_ScreenCapture` opens **Screen & System
Audio Recording**; the user-facing guide start probes first and short-circuits when both required
permissions are already granted; and the verification-only `showPermissionGuideForVerification`
path shows the panel without probing or opening System Settings (§2). Full Disk Access remains
removed (rule 2a).

**Decides:** `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.5 (permissions and desktop access), RD-6
(background input; no global event post), RD-7 (local only), RD-11 (bundle identifier, launch-agent
label), RD-16 (Safari automation — manual enable, zero Full Disk Access), RD-21/RD-22 (macOS 27.3
app-control grant path and per-app scoping). Signing and notarization are
`docs/runbooks/release-signing.md`; the app's signature is what TCC keys a grant to.

**Applies to:** `AntonCU.app` (the `LSUIElement` shell, which renders the onboarding card and the
floating guide panel and opens the guide pane), the per-user service (`anton-cu service`, launched from the bundle by the launch
agent, which probes TCC state), onboarding, the control panel, local development, and the
`tcc-integration` lane definition. Safari automation is **not** a TCC permission and needs no Full
Disk Access; see `docs/runbooks/safari-automation.md`.

**Companions:** `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.4–§4.5 and §13,
`docs/runbooks/release-signing.md` (entitlements, hardened runtime, bundle contract),
`docs/runbooks/local-development.md` (dev builds and the state dir),
`docs/runbooks/protocol-compatibility.md` (peer identity is not TCC),
`docs/runbooks/safari-automation.md` (the Safari automation recipe),
`docs/CI-AND-RELEASE.md` §2.1 / §3.1 / §8 (the `tcc-integration` lane and `OPEN-7`),
`docs/DESIGN.md` §6.4 and Q15, `crates/cu-macos/src/launchd.rs`,
`apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`.

**Machine-backed pins:** bundle id `io.github.mbuckaway.anton-cu`; launch-agent label
`io.github.mbuckaway.anton-cu.service`; bundled plist
`AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (source
`apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`, copied by
`apps/AntonCU/project.yml` `copyFiles`/`wrapper`/`Contents/Library/LaunchAgents`);
`BundleProgram = Contents/MacOS/anton-cu`; `ProgramArguments = [anton-cu, service]` (two entries);
`RunAtLoad = true`; `KeepAlive = {SuccessfulExit: false}`; `ProcessType = Interactive`;
`AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]`; no `MachServices`; constants
`LAUNCH_AGENT_LABEL`, `LAUNCH_AGENT_ARGV0`, `LAUNCH_AGENT_ARGV1`,
`LAUNCH_AGENT_BUNDLE_PROGRAM`, `LAUNCH_AGENT_PLIST_NAME` in `crates/cu-macos/src/launchd.rs`; release
asserts in `scripts/release-macos.sh` `verify_app`; `SMAppService.agent(plistName:)` in
`crates/cu-macos/src/launchd.rs` and `apps/AntonCU/Packages/ShellKit/Sources/ShellKit/AgentRegistrar.swift`.
TCC probes: `accessibility_trusted_with_options_no_prompt` (`AXIsProcessTrustedWithOptions` with
`kAXTrustedCheckOptionPrompt: false`) and `screen_recording_granted`
(`CGPreflightScreenCaptureAccess`) in `crates/cu-macos/src/ffi.rs` / `permissions.rs`; poll interval
0.5 s, maximum timeout 240 s (`POLL_INTERVAL`, `MAX_TIMEOUT_MS`); wire payloads carry boolean
`accessibility`/`screen_recording` with `input_monitoring: "not_required"` and no
`full_disk_access` field (`crates/cu-service/src/admin.rs`): `status.get.permissions` is
`{state, accessibility, screen_recording, input_monitoring}`, `permissions.guide.permissions` is
`{accessibility, screen_recording, input_monitoring}`, `permissions.ensure` takes
`{needs_ax, needs_screen, timeout_ms?}` and replies `{ok, accessibility, screen_recording,
input_monitoring}`. There is no Full Disk Access probe (`crates/cu-macos/src/webdriver.rs` and
`full_disk_access_probe` are deleted). The `tcc-integration` lane
runner label is `anton-tcc-arm64` (self-hosted runner `markmacmini-2`, labels `self-hosted, macOS,
ARM64, anton-tcc-arm64`) and its fixed input filter is
`-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'` (17 TCC-free `in::` rows that already run in the default
`test` job on `macos-15`; excludes `up09_tcc_reidentity`, owned by `OPEN-7`/RE7; the lane's live
proofs are the six conformance scripts). Reset commands: `tccutil reset <Service>
io.github.mbuckaway.anton-cu`; verify a build with `codesign -dvvv dist/AntonCU.app` and
`codesign -d --entitlements :- dist/AntonCU.app`.

---

## The rules, up front

1. **TCC is the boundary; the app never bypasses it.** No editing `TCC.db`, no disabling SIP, no
   `sudo` trick, no private API, no "grant on behalf of". A denied permission is a refused operation.
2. **The app guides; the service probes, and no TCC prompt API is called.** The probes are
   non-prompting: Accessibility uses `AXIsProcessTrustedWithOptions` with `kAXTrustedCheckOptionPrompt:
   false`, and Screen Recording uses `CGPreflightScreenCaptureAccess()`. The shell renders the
   service-returned guide and opens the System Settings pane; the user grants the permission there.
   The launchd-spawned service has no UI session and never calls a prompt API.
2a. **Safari automation is not a TCC permission and needs no Full Disk Access.** There is no FDA
   probe, no `needs_fda`, no `full_disk_access` field and no FDA pane or control in the product
   (`crates/cu-macos/src/webdriver.rs` is deleted; `mcp.safari.enable`, `webdriver_plist_denied`
   and `safari_restart_required` are removed). The user enables Safari automation manually in
   Safari Settings; Anton-CU never reads or writes `~/Library/WebDriver/com.apple.Safari.plist` or
   Safari's container preferences. The recipe is `docs/runbooks/safari-automation.md` (RD-16).
3. **No permission is requested without a user action.** The service only probes silently; the guide
   pane is opened from onboarding, from a "Grant permissions" row, or from a feature the user just
   invoked. Never at launch, never from the card-only first run, never in a loop. **Guide-transition
   amendment (2026-12-31):** once the user has explicitly started the guide and the guide panel is
   visible, the panel may open the **next required** System Settings pane when the current
   permission flips to granted (Accessibility → Screen Recording); opening System Settings is still
   never done at launch, from the card-only first run, or while the guide panel is hidden. No TCC
   prompt API is ever called and no permission is granted programmatically.
4. **Probe without prompting; guide when denied.** `permissions.ensure` (and `status.get`) checks
   silently and polls (0.5 s, 240 s timeout) and returns the current values — a timeout is not an
   error. `permissions.guide` returns the OS-aware pane token; on an explicit user action the shell
   opens the System Settings pane and shows the floating guide panel (the first-run launch shows
   the onboarding card only and never opens System Settings). The shell's immediate probe is
   `permissions.ensure{needs_ax:false, needs_screen:false}`, which makes
   `wait_satisfied` true so the service returns the current values at once; a 0.5 s refresh runs
   only while the guide panel is visible. Once that guide is user-started and visible, the
   Accessibility → Screen Recording transition may open the next required pane; opening Settings is
   still never done at launch, from the card-only first run, or while the guide is hidden, and no
   TCC prompt API is ever called.
5. **Accessibility and Screen Recording are TCC grants, not entitlements.** The release
   entitlements file is empty. No `com.apple.security.*` entitlement grants any of them. Input
   Monitoring is advisory (rule 6), and Safari automation is not a TCC permission (rule 2a).
6. **Input Monitoring is advisory, not core, and is not implemented as a probe.** The service reports
   the advisory wire value `input_monitoring: "not_required"` (`OPEN-6`); the core tool path uses
   Accessibility + Screen Recording and posts input to a target pid.
7. **Desktop access is an app setting, not a TCC permission.** It is a separate toggle in
   `desktop-access.json`; tools that drive the desktop are refused with `desktop_access_denied` when it
   is off. Turning it off lets an in-progress operation finish safely.
8. **A grant is revocable at any moment.** The app re-probes before capture/input; it never caches
   "granted" for the process lifetime. A revoked grant yields a typed failure, never a silent no-op.
9. **Screen Recording may require a relaunch.** The UI says so. The app does not pretend a grant took
   effect before the relaunch.
10. **The service runs as the user, with no privileged helper.** The launch agent is per-user and
    registered from the bundled `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`
    via `SMAppService`, the socket and token are `0600`, and `sudo` is never part of install,
    update, or operation.
11. **The release carries no debug entitlement.** No `get-task-allow`; hardened runtime on; the app is
    signed and notarized with Developer ID Application.
12. **A permission failure is typed and visible.** The panel names the missing permission; a screenshot
    without Screen Recording fails immediately and does not prompt behind the user's back.

## How to use this file

| You need to… | Read |
|---|---|
| Understand which permission a feature needs | §1, and §1a for the macOS 27.3 app-control grant |
| Safari automation (not a TCC permission; no Full Disk Access) | `docs/runbooks/safari-automation.md` (rule 2a) |
| Implement or debug onboarding | §2; §1a for the 27.3 override flow and the fine-grained review |
| Grant/reset permissions on a dev machine | §3 |
| Diagnose "it's on in Settings but the app can't use it" | §4 gotchas |
| Install/start the launch agent | §5 |
| Ship a build and keep grants stable | §6, and `release-signing.md` |
| Set up the golden host and run the live lane proofs | §1c |
| Register/verify the self-hosted lane host and its prerequisites | §1d |

## 1. The permissions

No code path calls a TCC prompt API. Every probe is silent; the user grants in System Settings via the
guide pane the shell opens.

| Permission | TCC service | Check (no prompt) | Request | System Settings pane | Reset | Denied behaviour |
|---|---|---|---|---|---|---|
| Accessibility | `Accessibility` | `AXIsProcessTrustedWithOptions` with `kAXTrustedCheckOptionPrompt: false` (`crates/cu-macos/src/ffi.rs::accessibility_trusted_with_options_no_prompt`, used by `PermissionRuntime::probe`) | none — the user enables it via the guide | below macOS 27.3: `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` (legacy `com.apple.preference.security?Privacy_Accessibility` fallback); macOS 27.3+: `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility` opens Privacy & Security → System & App Protection Override (`+` → **Choose App**, RD-21; §1a); the service returns pane `system_app_protection_override` on 27.3+ (`override_pane_verified: true`, Q15 re-resolved; `privacy_and_security_root` only as fallback) | `tccutil reset Accessibility io.github.mbuckaway.anton-cu` | no AX tree, no element actions; input cannot be targeted; typed failure |
| Screen Recording | `ScreenCapture` | `CGPreflightScreenCaptureAccess()` (`ffi::screen_recording_granted`) | none — no `CGRequestScreenCaptureAccess` call exists in the code; the user enables it via the guide | `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture` (`GuidePane.screenRecording`; legacy fallback preserved) | `tccutil reset ScreenCapture io.github.mbuckaway.anton-cu` | screenshots fail immediately; no prompt on the capture path; relaunch after grant |
| Input Monitoring | `ListenEvent` | none implemented; the service reports the advisory wire value `input_monitoring: "not_required"` (`INPUT_MONITORING_NOT_REQUIRED`, `crates/cu-service/src/admin.rs`; `OPEN-6`) | none | the legacy URL is `x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent`, but no Input Monitoring guide is wired (`GuidePane` has `accessibility`, `system_app_protection_override`, `privacy_and_security_root` and `screen_recording` — no `full_disk_access`) | `tccutil reset ListenEvent io.github.mbuckaway.anton-cu` | global listeners unavailable; core tool path unaffected; advisory only |
| Desktop access (app) | none | read `desktop-access.json` (`{version, enabled, updated_at}`, version 1; absent → enabled true) | `desktop_access.set` (`args.enabled` bool) | the app's Computer apps route toggle | delete/reset the setting | `desktop_access_denied`; in-progress operation finishes |

- **Safari automation is not a TCC permission.** It has no row here and no Full Disk Access
  requirement: Anton-CU exposes no FDA probe, no `needs_fda`, no `full_disk_access` field, no FDA
  pane or control, and never reads or writes `~/Library/WebDriver/com.apple.Safari.plist` or
  Safari's container preferences. The user enables it in Safari Settings; see
  `docs/runbooks/safari-automation.md` (RD-16). `PR-16` is closed as superseded by this design
  (2026-12-31) and `OPEN-1` remains copy-only (`docs/ui/UI-GAP-REGISTER.md` §4).
- `PermissionRuntime::system()` wires the real macOS probes; the Accessibility probe always passes
  `kAXTrustedCheckOptionPrompt: false`, and the Screen Recording probe is the preflight call only.
  The probes cache within the process in ways that are not part of the API contract: re-probe at
  operation boundaries; never trust a value read minutes ago.
- `permissions.ensure` requires `needs_ax` and `needs_screen` booleans and optional `timeout_ms`;
  there is no `needs_fda`. The waiter polls every 0.5 s, clamps `timeout_ms` to 240 s
  (`DEFAULT_TIMEOUT_MS` = 240000), and returns the current values with `ok:true` on timeout — never
  an error. The reply is `{ok, accessibility, screen_recording, input_monitoring: "not_required"}`
  (no `full_disk_access`).
- Screen Recording: after the user grants it, the running process keeps its old (denied) state until a
  relaunch. The guide panel says "Screen Recording is on. Choose Finish & apply to relaunch
  Anton-CU." and offers Finish & apply; the onboarding card notes that turning on Screen Recording
  may require relaunching.
- ScreenCaptureKit can return empty or failed frames when the permission is absent. Preflight and
  refuse; never ship a blank image as a successful screenshot.

### 1a. macOS 27.3 — app-control grants under System & App Protection Override

Below macOS 27.3 the guide opens Privacy & Security → Accessibility
(`x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`;
the legacy `com.apple.preference.security?Privacy_Accessibility` form is only a fallback when the
modern URL fails to open). On macOS 27.3
and later that legacy pane is assistive-technology-only; it is no longer where general app-control
(desktop automation) grants are enabled. App-control grants live under **Privacy & Security → System
& App Protection Override**.

- **Grant path (RD-21; scope visibility RD-40).** Below macOS 27.3 the guide returns variant
  `legacy_accessibility` and pane
  `accessibility` and opens `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`.
  On macOS 27.3 and later `PermissionRuntime::guide` returns variant
  `system_app_protection_override` and pane `system_app_protection_override` (`override_pane_verified:
  true`); Q15 was re-resolved on 2026-12-31 (`docs/spikes/28-settings-deep-links-macos-27-4.md`): the
  system preference extension exports the `Privacy_Accessibility` query anchor and measured reports on
  macOS 27.3+ confirm `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
  opens the pane titled **System & App Protection Override**. On macOS 27.4 the Screen Recording
  link (`…Privacy_ScreenCapture`) opens the pane titled **Screen & System Audio Recording**; the
  guide's Screen Recording title key `onboarding.guide.screen-recording` carries that 27.3+ name
  alongside the below-27.3 **Screen Recording** name, and `onboarding.guide` carries the
  Accessibility / **System & App Protection Override** names. The shell renders the variant and opens
  the pane token (`GuidePane.systemSettingsURL`: `accessibility` and `system_app_protection_override` →
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`;
  Screen Recording → `…PrivacySecurity.extension?Privacy_ScreenCapture`; the legacy
  `x-apple.systempreferences:com.apple.preference.security` root only as fallback), instructing
  `+` → **Choose App** for the signed Anton-CU app. The public trust probe does not report whether a
  grant came from Choose App or the broad override, so no scope field, scope-probe API or new admin op
  is invented (RD-40: an accepted public-API constraint — the probes return Boolean values only and
  private TCC queries are out of bounds; scope visibility remains a documented limitation).
- **Fine-grained posture (RD-22).** The supported grant path on macOS 27.3 and later is per-app
  Choose App scoping for the signed Anton-CU app. The pane also offers a broad machine-wide override
  (**Bypass System Protections**); it is a platform fact and is **forbidden as a product path**:
  never instruct, request, require or rely on it. The development host's broad override grant is a
  recorded test-host fact only (`docs/spikes/17-observation-plane.md` §Golden-host / real-AX ENTRY
  record), never a product path.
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
  RD-22 (RD-40 records the accepted public-API scope-visibility limitation: the probes return Boolean
  values only, so no scope field or API is added): the onboarding/guide flow uses the OS-aware
  variant and per-app Choose App scoping, never
  the broad override. Implementation landed in RE6 `RT63` (onboarding copy and guide rendering) and
  RE7 `RT71` (service guide routing); Q15 was re-resolved 2026-12-31 with the modern-extension
  override deep link (`docs/spikes/28-settings-deep-links-macos-27-4.md`). The
  frozen UI gap register records the follow-up (`docs/ui/UI-GAP-REGISTER.md` §4).

### 1b. The `tcc-integration` lane and `OPEN-7` (CD-2)

- **Lane definition.** `tcc-integration` is the self-hosted lane on the runner label
  `anton-tcc-arm64` (`docs/CI-AND-RELEASE.md` §2.1, §3.1). The job now exists in
  `.github/workflows/ci.yml` (`tcc-integration`, name `TCC integration`; RE12 `RT155` / RD-34):
  `runs-on: anton-tcc-arm64`, non-PR only (`if: github.event_name != 'pull_request'`), job env
  `DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`, and
  steps T0–T7 (T0 wakes the display (`caffeinate`) and unlocks the signing keychain in the runner
  session from the 0600 file `~/traillens-signing/.work/kc.pw`; T1 frozen 17-row input selector
  with count assert == 17 then `cargo nextest run`; T2 capture; T3 input with `--timeout-ms 2000`;
  T4 tcc-reidentity; T5 ax; T6 auth-mask; T7 signed-peer conformance scripts). The self-hosted
  runner `markmacmini-2` (labels `self-hosted, macOS, ARM64, anton-tcc-arm64`) was registered on
  the arm64 macOS 27.4 host and is online, verified with
  `gh api repos/mbuckaway/anton-cu/actions/runners` (2026-12-27; §1d). The job lives in
  `.github/workflows/ci.yml` since PR #39 (squash `edfed53`). Historical (superseded 2026-12-27):
  before the job and runner landed, no `anton-tcc-arm64` runner was registered and no
  `tcc-integration` job existed in `.github/workflows/ci.yml`, which was recorded as `OPEN-7`.
  Superseded 2026-12-28: `OPEN-7` is closed — CI run `52227710399` (push, head `edfed53`) passed
  `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` (steps T0–T7), and
  pre-merge validation run `52222684623` (`workflow_dispatch`, branch head `c9bb2b9`) was green
  including the lane; `O-13` is resolved. The lane is **release-blocking** (`CI-AND-RELEASE.md`
  §8) and **not a merge gate**:
  it is not a required PR context and is never a `needs:` input to `Gate success`.
- **Fixed filter.** The lane selector is
  `-E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'`, selecting exactly 17 `in::` rows
  (`in01`, `in04`–`in17`, `in19`, `in21`). These 17 rows are TCC-free and already run in the default
  `test` job on `macos-15`; the lane runs them as T1 with a count assert of exactly 17. The lane's
  live proofs are the conformance scripts/examples: capture, input, tcc-reidentity, ax, auth-mask
  and signed-peer (T2–T7; §1c verify commands). `in18` is excluded: it is RT08's availability-gate
  test at `crates/cu-core/tests/integration/in.rs:67`. On the lane, T1 runs:
  `cargo nextest run --locked -E 'test(/in(01|0[4-9]|1[0-7]|19|21)_/)'`.
- **CD-2 — the lane filter excludes `up09_tcc_reidentity`.** `up09_tcc_reidentity`
  (`crates/cu-service/tests/integration/up.rs`) is owned by `OPEN-7`/RE7, is not one of the 17 `in::`
  rows, and is not selected by the lane filter. It runs in the default integration profile on
  `macos-15` as a grant-free LaunchServices/CDHash probe
  (`cargo nextest run --locked -P integration -E 'test(up09_tcc_reidentity)'`); its real-TCC
  re-prompt half is the `OPEN-7` host requirement, while the lane's T4 re-identity proof covers
  real-TCC re-identity separately. Never `#[ignore]` it, never filter it out of the
  default run, and never mark the lane green without a run.
- **Failure handling.** A red or absent `tcc-integration` run on the tagged commit is release-blocking
  (`CI-AND-RELEASE.md` §7, §8). Restore the grants and re-run on `anton-tcc-arm64`, or record `OPEN-7`
  with the exact host requirement; a `Gate success` URL is not evidence for the lane.

### 1c. Golden-host lane setup and live-proof records (RT156, RT157, RT158, RT159)

- **Keychain and identity.** The Developer ID identity lives in
  `~/traillens-signing/.work/build.keychain-db`. Unlock it and confirm it is in the user search list
  before any signing conformance step (identity name only; never record key material or passphrases):
  ```console
  $ security unlock-keychain "$HOME/traillens-signing/.work/build.keychain-db"
  $ security list-keychains -d user -s "$HOME/traillens-signing/.work/build.keychain-db" $(security list-keychains -d user | tr -d '"')
  $ security find-identity -v -p codesigning
  ```
  Set `DEVELOPER_ID_APPLICATION_IDENTITY` to the identity name (on the golden host,
  `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`).
- **LaunchServices launch.** TCC attributes a shell child to its responsible terminal/parent
  process, not to the binary's own bundle. Launch every harness bundle
  (`ca.buckaway.anton-cu.harness`) through LaunchServices with `open -n -W <bundle>`.
- **Grant path (RD-21/RD-22).** On macOS 27.3 and later, grant the signed harness under
  System Settings -> Privacy & Security -> System & App Protection Override -> `+` -> **Choose App**
  -> select the signed bundle -> enable it; below macOS 27.3 use the Accessibility and Screen
  Recording panes. The grant follows the signed code identity (bundle id plus designated
  requirement). Never use **Bypass System Protections**, never edit `TCC.db`, never disable SIP,
  and never use `sudo`; `tccutil` resets only.
- **Relaunch.** After a grant (especially Screen Recording), quit and relaunch the bundle before
  probing; the running process keeps its old denied state.
- **Verify commands.** Run each from the repo root with the identity name set:
  ```console
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/capture-conformance.sh --output /tmp/capture-conformance.json
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/input-conformance.sh --output /tmp/input-conformance.json
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/ax-conformance.sh --output /tmp/ax-conformance.json
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/tcc-reidentity-conformance.sh --output /tmp/tcc-reidentity-conformance.json
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/auth-mask-conformance.sh --output /tmp/auth-mask-conformance.json
  $ DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: ..." scripts/signed-peer-conformance.sh --output /tmp/signed-peer-conformance.json
  ```
  Each script refuses when the identity is unset or not in the keychain search list.
- **RT156 real-TCC re-identity record (2026-12-27).** The pure verdict helper is
  `cu_macos::permissions::reidentity::{classify, ReidentityVerdict}` in
  `crates/cu-macos/src/permissions/reidentity.rs` (unit tests
  `permissions::reidentity::tests::test_reidentity_*` in the default gate): `PASS` only when the
  granted harness reports `{accessibility: true, screen_recording: true}` and the resigned copy
  reports `{accessibility: false, screen_recording: false}`; `HOST_GRANT_MISSING` whenever the
  granted harness reports false for either probe; `FAIL` for any other relation.
  `crates/cu-macos/examples/tcc_reidentity_probe.rs` runs the two non-prompting probes
  (`PermissionRuntime::system().probe()`) and prints one JSON object with `accessibility`,
  `screen_recording`, its own `bundle_id` and `cdhash` when it runs inside a bundle (absent values
  are null and the probe never fails for them), and `status`; it never prints secrets or user data
  and exits 0 once it wrote the JSON. `scripts/tcc-reidentity-conformance.sh` builds the example,
  signs bundle A with the Developer ID identity and hardened runtime
  (`ca.buckaway.anton-cu.harness`), launches it via LaunchServices, copies it to bundle B with the
  same bundle id re-signed ad hoc (`codesign --force --sign -`) so the CDHash and designated
  requirement differ, launches B via LaunchServices, classifies the pair, and writes the combined
  JSON to `--output`. It exits 0 only on `PASS`, exits non-zero with `HOST GRANT MISSING` when the
  granted harness lacks either grant, and is never a nextest selector or `#[ignore]` test.
- **Golden-host run executed 2026-12-27 and PASS.** The TCC re-identity verify command above
  exited 0 with granted-harness CDHash `2644c69f803c89b682ac013cca88b7fe7b710900` and resigned-copy
  CDHash `39f87fb88898c76a1cd82060efd8e9072cc67bcf`, and wrote this combined JSON:
  ```json
  {
    "tool": "tcc_reidentity_conformance",
    "grantedHarness": {
      "accessibility": true,
      "screen_recording": true
    },
    "resignedCopy": {
      "accessibility": false,
      "screen_recording": false
    },
    "verdict": "PASS",
    "status": "ok"
  }
  ```
  The run used no TCC prompt, no `TCC.db` edit and no `sudo`. The result is a host-run record, not
  a CI run id: the `tcc-integration` lane job was still pending (`RT155`/`RT163`) at the time of
  this record (superseded 2026-12-27: the job and the `anton-tcc-arm64` runner now exist — §1b,
  §1d; superseded 2026-12-28: first green lane run on `main` is CI run `52227710399` on `edfed53`,
  pre-merge validation run `52222684623` on branch head `c9bb2b9`; `OPEN-7` closed — §1b, §1d).
- **RT158 live masked-auth-dialog record (2026-12-27).** `scripts/auth-mask-conformance.sh`
  builds and signs the temporary `ca.buckaway.anton-cu.harness` bundle and runs
  `crates/cu-macos/examples/auth_mask_conformance.rs` over `cu_macos::capture::conformance`
  (pure checks `capture::conformance::tests::test_conformance_*` and
  `ffi::tests::test_ffi_decode_jpeg_rgba_*` in the default unit profile). The signed harness
  triggers a real `com.apple.SecurityAgent` authorization dialog with `osascript`, captures the
  dialog-only window and the control display through `cu_macos::capture::capture`, decodes the
  dialog JPEG and exits 0 only on `{"auth_dialog_masked": true}`. Golden-host run 2026-12-27:
  exited 0 with dialog capture `260x400` `is_blank: true`, `masked_region_variance: 0.0`,
  `fnv1a64=96fda60f1ac45afa` and control display `2048x857` `is_blank: false`,
  `fnv1a64=2b6dd746dbb1f8cd`; no image bytes were printed or stored and no TCC prompt,
  `TCC.db` edit or `sudo` was used. Full JSON in `docs/spikes/05-screencapturekit.md`.
- **RT159 real signed-peer record (2026-12-27).** `scripts/signed-peer-conformance.sh` builds
  the release `anton-cu` service binary (no `ANTON_CU_ALLOW_UNSIGNED_PEERS` string), signs a
  temp service copy and a temp client bundle `io.github.mbuckaway.anton-cu` with the Developer
  ID identity + hardened runtime, serves a temp `ANTON_CU_DATA_DIR`, launches the signed client
  (`crates/cu-macos/examples/signed_peer_client.rs`) via LaunchServices for the `hello` and
  `preview.get` admin tier check, and runs an ad-hoc no-team unsigned client copy, which the
  accept gate closes with no reply and logs as `rejected peer identity`. The service copy is
  signed standalone (outside any `.app`) so the temp run never triggers the bundled-app
  `BootstrapHook` launch-agent registration; its signature carries team `XYXZZT45G4`, and the
  peer policy validates the client bundle identity `io.github.mbuckaway.anton-cu`. The unsigned
  client is ad-hoc signed with no Developer ID team because arm64 refuses to execute a fully
  unsigned Mach-O; the peer gate treats it as an unsigned same-user peer. Golden-host run
  2026-12-27: exited 0 with `{"signedPeer":"accepted","unsignedPeer":"rejected"}`,
  `signedPeerTier: "admin"`, `signedPeerBundleId: "io.github.mbuckaway.anton-cu"`,
  `signedPeerCdhash: 28e8866bd4e9c6661ea37f65ad01036f1db4d53c`; the script never printed the
  token or key material and removed its temp process, bundles and data directory. The result is
  a host-run record, not a CI run id: the `tcc-integration` lane job was still pending
  (`RT155`/`RT163`) at the time of this record (superseded 2026-12-27: the job and the
  `anton-tcc-arm64` runner now exist — §1b, §1d; superseded 2026-12-28: first green lane run on
  `main` is CI run `52227710399` on `edfed53`, pre-merge validation run `52222684623` on branch
  head `c9bb2b9`; `OPEN-7` closed — §1b, §1d).

### 1d. Lane host setup (`anton-tcc-arm64`)

- **Runner.** The lane's self-hosted GitHub runner is `markmacmini-2` on the arm64 macOS 27.4
  host: labels `self-hosted, macOS, ARM64, anton-tcc-arm64`, runner version v2.339.1 at
  `/Users/mark/actions-runner`. It is installed as the per-user LaunchAgent
  `actions.runner.mbuckaway.anton-cu.markmacmini-2`
  (`~/Library/LaunchAgents/actions.runner.mbuckaway.anton-cu.markmacmini-2.plist`), installed with
  `./svc.sh install` and started with `./svc.sh start`. The LaunchAgent runs in the user's GUI
  session: the lane needs that GUI session logged in (for the RT158 `com.apple.SecurityAgent`
  dialog) and the signing keychain unlocked in it.
- **Registration (2026-12-27).** The registration token is fetched inline and never recorded; the
  runner name is the host's `LocalHostName`:
  ```console
  $ gh api repos/actions/runner/releases/latest --jq .tag_name
  # Download actions-runner-osx-arm64-<version>.tar.gz from
  # https://github.com/actions/runner/releases/download/v<version>/actions-runner-osx-arm64-<version>.tar.gz
  # and verify its sha256 against the release asset's digest (sha256:...) from the releases API.
  $ shasum -a 256 actions-runner-osx-arm64-<version>.tar.gz
  # Extract the tarball in ~/actions-runner, then:
  $ ./config.sh --url https://github.com/mbuckaway/anton-cu \
      --token "$(gh api -X POST repos/mbuckaway/anton-cu/actions/runners/registration-token --jq .token)" \
      --name "$(scutil --get LocalHostName)" --labels anton-tcc-arm64 --unattended --work _work
  $ ./svc.sh install && ./svc.sh start
  $ gh api repos/mbuckaway/anton-cu/actions/runners
  ```
  The runner's `.path` file includes `/Users/mark/.cargo/bin`, `/usr/bin` (`jq`, `python3`) and
  `/opt/homebrew/bin`; the lane steps require those tools on the runner PATH.
- **Host prerequisites before a lane run.**
  - **T0 host readiness (display awake + signing keychain).** The lane's T0 step first wakes the
    display and holds it awake for the run (`caffeinate -u -t 2`, `caffeinate -d -t 3600`):
    ScreenCaptureKit reports `no display` on a sleeping display, and the masked-auth-dialog proof
    needs the GUI session logged in and unlocked. T0 then unlocks the signing keychain: the runner
    LaunchAgent runs in its own security session, so a keychain unlocked in the GUI login session
    is not visible to the lane. The job sets `DEVELOPER_ID_APPLICATION_IDENTITY` to
    `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`; T0 unlocks
    `~/traillens-signing/.work/build.keychain-db` with the passphrase from the 0600 file
    `~/traillens-signing/.work/kc.pw` (read inline with `$(cat …)`, never printed or recorded),
    adds the keychain to the user search list and asserts the Developer ID identity is visible
    (`security find-identity -v -p codesigning`, count >= 1). The host's display must be able to
    wake without a lock screen blocking the GUI proofs (keep the session unlocked). For
    interactive host runs, wake the display and unlock and add the keychain in the GUI session the
    same way (identity name only; never record key material or passphrases):
    ```console
    $ security unlock-keychain "$HOME/traillens-signing/.work/build.keychain-db"
    $ security list-keychains -d user -s "$HOME/traillens-signing/.work/build.keychain-db" $(security list-keychains -d user | tr -d '"')
    $ security find-identity -v -p codesigning
    ```
  - **Signed harness and grants.** The conformance scripts sign the temporary harness bundle
    `ca.buckaway.anton-cu.harness` with the Developer ID identity and launch it via LaunchServices
    (`open -n -W <bundle>`; a shell child is attributed to its responsible terminal/parent process,
    §1a). On macOS 27.3 and later grant it under System Settings -> Privacy & Security -> System &
    App Protection Override -> `+` -> **Choose App** -> enable; below macOS 27.3 use the
    Accessibility and Screen Recording panes. The grant follows the signed code identity.
  - **Relaunch.** After a grant (especially Screen Recording), quit and relaunch the bundle before
    probing; the running process keeps its old denied state.
  - **Boundaries.** The lane never edits `TCC.db` and never uses `sudo`; never use **Bypass System
    Protections** — Choose App per-app scoping is the supported path (RD-21/RD-22, §1a).
- **Verify commands.** `gh api repos/mbuckaway/anton-cu/actions/runners` (runner `markmacmini-2`
  online with label `anton-tcc-arm64`), `security find-identity -v -p codesigning` (the Developer ID
  identity is present), and the six conformance scripts from §1c: `scripts/capture-conformance.sh`,
  `scripts/input-conformance.sh`, `scripts/tcc-reidentity-conformance.sh`, `scripts/ax-conformance.sh`,
  `scripts/auth-mask-conformance.sh` and `scripts/signed-peer-conformance.sh`. Recorded green lane run
  (2026-12-28): CI run `52227710399` on `main` head `edfed53` (push, PR #39 squash `edfed53`) —
  `lint`, `test`, `swift`, `ui-registry`, `Gate success` and `TCC integration` (steps T0–T7) all
  success; pre-merge validation run `52222684623` (`workflow_dispatch`, branch head `c9bb2b9`) was
  green including the lane.
- **Workflow.** Job `tcc-integration` ("TCC integration") in `.github/workflows/ci.yml`:
  `runs-on: anton-tcc-arm64`, `if: github.event_name != 'pull_request'`, job env
  `DEVELOPER_ID_APPLICATION_IDENTITY: "Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"`, and
  steps T0–T7: T0 wakes the display and unlocks the signing keychain in the runner session (see
  above); T1 frozen 17-row
  selector with count assert == 17 then `cargo nextest run`; T2
  `scripts/capture-conformance.sh`; T3 `bash scripts/input-conformance.sh --timeout-ms 2000`; T4
  `scripts/tcc-reidentity-conformance.sh`; T5 `scripts/ax-conformance.sh`; T6
  `scripts/auth-mask-conformance.sh`; T7 `scripts/signed-peer-conformance.sh`. It is
  release-blocking and not a merge gate (§1b). The RT156 and RT159 records in §1c note the lane job
  was still pending (`RT155`/`RT163`); that absence is superseded by the landed job and the
  registered, online runner above. Superseded 2026-12-28: the lane is green on `main` — CI run
  `52227710399` (push, head `edfed53`, PR #39 squash `edfed53`) passed `lint`, `test`, `swift`,
  `ui-registry`, `Gate success` and `TCC integration` (steps T0–T7); pre-merge validation run
  `52222684623` (`workflow_dispatch`, branch head `c9bb2b9`) was green including the lane; `OPEN-7`
  is closed and `O-13` is resolved.

## 2. The permission flow (what the code implements)

There is no separate `probe` admin op; every probe runs inside `status.get`, `permissions.ensure`, or
`permissions.guide`.

- **`status.get`** — probes Accessibility and Screen Recording silently and reports the
  `permissions` object `{state, accessibility, screen_recording, input_monitoring}`
  (`input_monitoring: "not_required"`; no `full_disk_access` field; without a runtime it reports
  `{"state":"unavailable"}`). No dialog, no side effect.
- **`permissions.ensure`** — requires `needs_ax` and `needs_screen` booleans and optional
  `timeout_ms`; there is no `needs_fda` and no `full_disk_access` field. It probes first; if the
  requested `needs_ax` / `needs_screen` values are granted it completes immediately; otherwise it
  waits in 0.5 s polls up to `timeout_ms` (default and clamp 240000 ms) and returns the current
  values `{ok:true, accessibility, screen_recording, input_monitoring: "not_required"}`. On timeout
  it returns the current values — **not** an error — and never escalates to a prompt.
- **`permissions.guide`** — requires `args.kind: "accessibility"` and returns `{ok:true, variant,
  pane, permissions}` where `permissions` is `{accessibility, screen_recording, input_monitoring}`
  (no `full_disk_access`). Below macOS 27.3 the service returns
  `variant:"legacy_accessibility"` and `pane:"accessibility"`. On macOS 27.3 and later it returns
  `variant:"system_app_protection_override"` and `pane:"system_app_protection_override"`
  (`override_pane_verified: true`, Q15 re-resolved 2026-12-31); `privacy_and_security_root` remains
  only the fallback when the modern URL fails to open (§1a). The guide pane token set is
  `accessibility`, `system_app_protection_override`, `privacy_and_security_root` and
  `screen_recording` — no `full_disk_access`. The shell renders the variant and opens the pane
  token (`GuidePane.systemSettingsURL`: `accessibility` and `system_app_protection_override` →
  `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`;
  Screen Recording → `…PrivacySecurity.extension?Privacy_ScreenCapture`; legacy
  `com.apple.preference.security` root only as fallback) only from an explicit user action: the
  dashboard "Grant permissions" row or the onboarding card's Open Settings/Allow action
  (`settings-accessibility-toggle`). The first-run launch shows the onboarding card only and never
  opens System Settings. The explicit action hides the main panel, opens the first unmet pane and
  shows the non-activating floating guide panel, which tracks the System Settings window by owner
  PID/bundle id (`com.apple.systempreferences`) and `kCGWindowBounds` only — never
  `kCGWindowName` — and refreshes live every 0.5 s while visible with the immediate probe.
  The single floating guide panel is docked 16 pt to the left or right of the System Settings
  window — whichever side has more room inside that screen's `visibleFrame`, top-aligned with the
  Settings window and clamped inside the visible frame — and is never docked below the Settings
  window; with no Settings window it centers in the main screen's visible frame
  (`SettingsWindowTracker.computeDock`). The floating panel and the onboarding card are mutually
  exclusive: `PanelPresenter.presentPermissionGuide` hides the onboarding card and collapses the
  main panel, and `raiseOnboarding` closes the guide session first. On macOS 27.4 the
  `Privacy_Accessibility` link opens **System & App Protection Override** and `Privacy_ScreenCapture`
  opens **Screen & System Audio Recording**; the guide title keys `onboarding.guide` and
  `onboarding.guide.screen-recording` carry the below-27.3 and 27.3+ pane names. The immediate
  probe `permissions.ensure{needs_ax:false, needs_screen:false}` (`wait_satisfied` is true, so the
  reply returns at once, never the 240 s default). The guide panel explains the benefit, shows the
  Accessibility → Screen Recording → Done steps, offers a draggable app icon for the TCC list
  below macOS 27.3 (on macOS 27.3+ it shows an informational app row and `+` → **Choose App**
  guidance for the signed app, with no drag affordance; §1a), advances live and offers "Finish &
  apply" on the Screen Recording step (terminate and relaunch). Screen Recording adds the relaunch
  step. The guide variant changes pane and copy only; `ensure` semantics are unchanged. Once the
  user has explicitly started the guide, the visible guide panel may open the next required pane
  when the current permission flips to granted (Accessibility → Screen Recording); opening Settings
  is still never done at launch, from the card-only first run, or while the guide is hidden, and no
  TCC prompt API is ever called.
- **Onboarding and panel actions.** `OnboardingModel.loadGuide()` calls `permissions.guide`; the
  shell's immediate probe is `OnboardingModel.ensurePermissions()` / `PermissionGuideModel`
  calling `permissions.ensure{needs_ax:false, needs_screen:false}` (never the 240 s default;
  `wait_satisfied` is true, so the service returns the current values immediately). The guide panel
  refreshes with the same immediate probe every 0.5 s only while visible. The dashboard permissions
  summary is bound to live `status.get` permissions. The dashboard "Grant permissions" row calls
  `PanelPresenter.beginPermissionGuide(from:)`, which probes first (`ensurePermissions`) and
  returns without showing the guide or opening Settings when both required permissions are already
  granted; otherwise it starts explicitly: hides the main panel, opens the first unmet pane and
  shows the guide panel. `PanelPresenter.showPermissionGuideForVerification(from:)` — reached only
  through `PanelHostController.openPermissionGuide` for the `ANTON_CU_UI_GUIDE=1` verification
  hook — shows the guide panel without probing and without opening a System Settings pane; it has
  no user-facing entry point. The onboarding card action
  (`settings-accessibility-toggle`) explicitly opens the guide pane and starts the guide panel;
  closing the guide restores the remembered route and Done closes it. The Computer apps route has
  the Accessibility, Screen Recording and Input Monitoring rows (9 controls: no Full Disk Access
  row or control) plus the static `computer-apps.note.safari-automation` note that Safari
  automation needs no TCC permission; it opens the Screen Recording pane directly
  (`HostActions.openPane(.screenRecording)`) and asks `permissions.guide` for the OS-aware
  Accessibility pane.
- **Onboarding order** — Accessibility first (the core capability), then Screen Recording. Input
  Monitoring is advisory only (`not_required`). Safari automation is not a TCC permission and needs
  no Full Disk Access; it is enabled manually in Safari Settings (`docs/runbooks/safari-automation.md`).
  Desktop access is explained in the Computer apps route, separately from TCC.

**Denials do not crash the app.** The panel reports exactly which permission is missing; operations
that need it return the typed failure.

## 3. Granting and resetting on a development machine

```sh
# What the app is, and what it is signed with (the identity TCC keys the grant to).
codesign -dvvv dist/AntonCU.app
codesign -d --entitlements :- dist/AntonCU.app     # must be an empty <dict/>

# Open the pane the onboarding card opens (OS-aware variant, §1a).
# Accessibility below macOS 27.3 and System & App Protection Override on macOS 27.3+ (Q15 re-resolved):
open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility"
# then use + → Choose App for the signed Anton-CU app.
open "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_ScreenCapture"
# Input Monitoring is advisory only (no guide is wired); its legacy pane URL is:
open "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"

# Reset only this app's grant for one service (development only).
tccutil reset Accessibility   io.github.mbuckaway.anton-cu
tccutil reset ScreenCapture   io.github.mbuckaway.anton-cu
tccutil reset ListenEvent     io.github.mbuckaway.anton-cu

# Reset every service for this app only.
tccutil reset All io.github.mbuckaway.anton-cu
```

Never run `tccutil reset All` **without** the bundle id: it resets every app's grants on the machine.
Never edit `~/Library/Application Support/com.apple.TCC/TCC.db` or
`/Library/Application Support/com.apple.TCC/TCC.db`; both are SIP-protected and editing them is both
fragile and a security-boundary violation.

Safari automation is not a TCC permission and needs no Full Disk Access: there is no FDA grant to
make, no FDA pane to open and no `~/Library/WebDriver` access to grant. The user enables it in
Safari Settings and Anton-CU never reads or writes WebDriver's plist (`docs/runbooks/safari-automation.md`,
RD-16). TCC keys the remaining permissions to the signed code identity; confirm what is being
granted with `codesign -dvvv` on `dist/AntonCU.app` (or the installed `/Applications/AntonCU.app`).

## 4. Gotchas

- **G-1 — the permission is on in Settings, but the app says denied.** A rebuilt ad-hoc bundle is a new
  code identity; the old grant belongs to the previous build. Fix: sign the dev bundle with a stable
  self-signed identity (spike 07's throwaway cert), or reset and re-grant after each rebuild. This is
  the single most common false alarm.
- **G-2 — Screen Recording was granted and capture still fails.** The process predates the grant. Fix:
  relaunch the app. The guide panel and onboarding card must say so; do not retry the capture in a
  loop.
- **G-3 — no prompt ever appears when a permission is missing.** By design: the code calls no TCC
  prompt API. `permissions.ensure` polls silently and `permissions.guide` returns the pane the shell
  opens in System Settings. Fix: use the guide panel (explicitly started from the onboarding card or
  the "Grant permissions" row), grant the permission manually, and re-run `permissions.ensure`;
  never add a request API call to the service.
- **G-4 — the guide pane opens without a user action, or the onboarding card reappears every launch.**
  `HostActions.openPane` must be called only from an explicit guide/panel action; `autoOpenIfNeeded`
  may show the onboarding card only while `onboarding.completed` is unset and a required permission
  is missing, and that first-run card-only open never opens System Settings. **Guide-transition
  amendment (2026-12-31):** once the user has explicitly started the guide, the visible guide panel
  may open the next required System Settings pane when the current permission flips to granted
  (Accessibility → Screen Recording); `openPane` is still never called at launch, from the
  card-only first run, or while the guide panel is hidden, and no TCC prompt API is ever called from
  a timer, launch path or transition. Fix: do not call `openPane` at launch; complete onboarding
  once the grants are on; keep the transition bound to a user-started, visible guide panel.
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
- **G-12 — the launch agent is not found, or the service starts with the wrong argv.** The app
  registers the **bundled** plist at
  `<AntonCU.app>/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`, not a copy
  under `~/Library/LaunchAgents/`. Fix: confirm the plist is inside the bundle, has
  `BundleProgram = Contents/MacOS/anton-cu`, `ProgramArguments = [anton-cu, service]` (exactly two
  entries) and no `MachServices`; run `scripts/release-macos.sh --verify-app <app>`.
- **G-13 — the `tcc-integration` lane never runs `up09_tcc_reidentity`.** Expected (CD-2): the fixed
  `in::` filter selects only the 17 TCC-free input rows (they already run in the default `test` job
  on `macos-15`); `up09_tcc_reidentity` is owned by `OPEN-7`/RE7 and runs in the default integration
  profile on `macos-15` as a grant-free probe. Fix: run
  `cargo nextest run --locked -P integration -E 'test(up09_tcc_reidentity)'` for the probe and
  record the real-TCC half as `OPEN-7` with the host requirement (§1b); the lane's T4 re-identity
  proof covers real-TCC re-identity separately.
- **G-14 — Safari automation says `Disabled` and someone looks for a Full Disk Access grant.** Safari
  automation is not a TCC permission and needs no FDA; there is no FDA row, pane, probe or
  `full_disk_access` field, and Anton-CU never reads or writes `~/Library/WebDriver`. Fix: turn on
  Safari ▸ Settings ▸ Advanced ▸ Show features for web developers and Safari ▸ Settings ▸
  Developer ▸ Allow remote automation and external agents, quit Safari fully (Cmd+Q), reopen it,
  then `Check status` (or `bash scripts/enable-safari-mcp.sh test`). See
  `docs/runbooks/safari-automation.md`; a timeout is `Unknown`, never "off".
- **G-15 — the guide panel appears below System Settings, or the onboarding card and guide show
  together.** Both are regressions. `SettingsWindowTracker.computeDock` docks the single guide panel
  16 pt left or right of the Settings window inside that screen's `visibleFrame` (top-aligned,
  clamped, centered fallback) and never below it; `presentPermissionGuide` hides the onboarding
  card before showing the guide and `raiseOnboarding` closes the guide session first. Fix: repair
  the docking math / presentation ordering; do not add a second guide window. The verification
  hook `ANTON_CU_UI_GUIDE=1` goes through `showPermissionGuideForVerification` (no probe, no
  Settings pane) and must not become a user-facing path.

## 5. The launch agent (the service's lifecycle)

- **Bundled path:** `AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`.
  The in-repo source is
  `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`; `apps/AntonCU/project.yml`
  copies it with `copyFiles` (`destination: wrapper`, `subpath: Contents/Library/LaunchAgents`) and
  excludes it from the generic `Resources` copy so the plist exists once. It is a bundle resource
  covered by the bundle signature, not a separately signed Mach-O.
- **BundleProgram contract:** `BundleProgram = Contents/MacOS/anton-cu` (the service executable
  resolved relative to the app bundle) and `ProgramArguments = [anton-cu, service]` (exactly two
  entries; argv0/argv1). The frozen constants are in `crates/cu-macos/src/launchd.rs`
  (`LAUNCH_AGENT_LABEL`, `LAUNCH_AGENT_ARGV0`, `LAUNCH_AGENT_ARGV1`,
  `LAUNCH_AGENT_BUNDLE_PROGRAM`, `LAUNCH_AGENT_PLIST_NAME`); `scripts/release-macos.sh` `verify_app`
  asserts the plist and values. The plist also carries `Label = io.github.mbuckaway.anton-cu.service`,
  `RunAtLoad = true`, `KeepAlive = {SuccessfulExit: false}`, `ProcessType = Interactive`,
  `AssociatedBundleIdentifiers = [io.github.mbuckaway.anton-cu]`, and **no `MachServices`** (RD-2,
  D-04).
- **Registration:** the app calls `AgentLaunchRegistrar.registerOnLaunch()` at first launch
  (`apps/AntonCU/Sources/AntonCU/App.swift`); when status is `.notRegistered`,
  `ServiceManagementAgentRegistrar` calls `SMAppService.agent(plistName:
  "io.github.mbuckaway.anton-cu.service.plist").register()`. The service's own bootstrap hook
  (`crates/cu-service/src/bootstrap.rs`) also registers via `cu_macos::launchd::LaunchAgent`
  (`SMAppService`). `launchctl bootstrap` is the documented fallback and the update helper's
  stop/start path. `SMAppService` registers the per-user agent from the bundled plist; there is no
  hand-written `~/Library/LaunchAgents/...` copy.
- **Development commands** (use the bundled plist of the build under test, e.g.
  `/Applications/AntonCU.app` or `dist/AntonCU.app`; the label is
  `io.github.mbuckaway.anton-cu.service`):

```sh
APP="/Applications/AntonCU.app"     # or "$PWD/dist/AntonCU.app"
PLIST="$APP/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist"
plutil -lint "$PLIST"
/usr/libexec/PlistBuddy -c 'Print :BundleProgram' "$PLIST"       # Contents/MacOS/anton-cu
/usr/libexec/PlistBuddy -c 'Print :ProgramArguments' "$PLIST"    # anton-cu, service
launchctl bootstrap "gui/$(id -u)" "$PLIST"
launchctl print    "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
launchctl kickstart -k "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
launchctl bootout  "gui/$(id -u)/io.github.mbuckaway.anton-cu.service"
```

- The agent binds nothing but the per-user UDS; the socket and token are `0600`; the service runs as
  the user. If a step needs `sudo`, the design is wrong.
- A crashed or replaced daemon rebinds the socket (the watchdog probes and rebinds); the app reports
  the connection state rather than silently reconnecting forever.
- The update helper (`crates/cu-service/src/update.rs`) stops the agent with `launchctl bootout
  gui/<uid>/<label>`, swaps the bundle with `ditto`, restarts with `launchctl bootstrap gui/<uid>
  <app>/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` (falling back to
  `launchctl kickstart -k` when already loaded), and waits for `runtime.sock`, the expected
  `--version`, and `launchctl print` on the same label.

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
| `sudo` or a root helper to read or write `~/Library/WebDriver` or Safari's container preferences | Safari automation needs no FDA and Anton-CU never reads or writes the WebDriver plist; escalation is the same boundary violation (`docs/ARCHITECTURE.md` RD-16; `safari-automation.md`) |
| Adding an Accessibility/Screen Recording/Input Monitoring entitlement | they are TCC grants; an entitlement changes nothing |
| Treating Safari automation as a TCC permission, or asking for/relying on Full Disk Access for it | it needs no TCC permission and no FDA; the user enables it in Safari Settings (RD-16; rule 2a) |
| The broad machine-wide override (the override pane's bypass option) | forbidden as a product path (RD-22); Choose App per-app scoping is the supported grant path |
| `get-task-allow` in a release | allows debugger attach; never in a notarized build |
| Calling any TCC prompt/request API from the service or shell | the code is guide-only and probe-only; `AXIsProcessTrustedWithOptions` is called only with prompt false, and there is no `CGRequestScreenCaptureAccess` call |
| Opening a settings pane at launch, on a timer, or in a loop | the pane opens only from a user action; launch probes silently |
| Treating `ensure` timeout as an error | the design returns current values; the user decides |
| Assuming a grant is permanent | it is revocable at any time (re-consent, revocation, a new signature) |
| Caching "granted" for the process lifetime | Screen Recording in particular needs a relaunch/reprobe |
| `tccutil reset All` without a bundle id | resets every app's grants on the machine |
| Prompting behind the user's back on the capture path | `docs/ANTON-CU-DESIGN-AND-FLOW.md` §13; a screenshot without permission fails immediately |
| Expecting a hand-written plist in `~/Library/LaunchAgents/` | the agent is registered from the bundled `Contents/Library/LaunchAgents/...plist` via `SMAppService`; `BundleProgram` is bundle-relative |
| Treating `tcc-integration` as a merge gate, or expecting it to select `up09_tcc_reidentity` | `OPEN-7`: the lane is release-blocking only; CD-2: the fixed `in::` filter excludes `up09_tcc_reidentity` (owned by `OPEN-7`/RE7) |

## 8. Per-unit checklist

**A new feature that touches the desktop**

- [ ] It names which permission it needs (AX / Screen Recording / Input Monitoring advisory / desktop-access); Safari automation needs no TCC permission and no Full Disk Access.
- [ ] It probes at the operation boundary, not from a cached boolean; it never calls a TCC prompt API.
- [ ] A denied permission returns a typed failure; the panel can name it.
- [ ] No Full Disk Access probe, field, pane or requirement is added; Anton-CU never reads or writes `~/Library/WebDriver`.
- [ ] The desktop-access toggle is checked separately and returns `desktop_access_denied`.
- [ ] It is unit-tested with an injected permission state; no CI test prompts TCC.

**Onboarding / panel changes**

- [ ] Every probe is no-prompt (`AXIsProcessTrustedWithOptions` prompt false; `CGPreflightScreenCaptureAccess`);
      `permissions.guide` returns the OS-aware pane token (modern
      `x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Accessibility`
      for Accessibility below macOS 27.3 and for `system_app_protection_override` on macOS 27.3+;
      `privacy_and_security_root` only as the fallback when the modern URL fails to open, per §1a
      and record 28) and the shell opens it only from a user action; the card-only first run never
      opens Settings, and once the guide is user-started and visible the Accessibility → Screen
      Recording transition may open the next required pane; no TCC prompt API is ever called.
- [ ] The flow is guidance only: the user performs every grant; no programmatic grant, `TCC.db` access,
      `sudo`, private API or Bypass System Protections; on macOS 27.3+ the guide instructs `+` →
      **Choose App** for the signed app.
- [ ] The guide panel docks left or right of the System Settings window inside the visible frame
      (never below; centered fallback); a user-facing guide start probes first and short-circuits
      when both permissions are granted; the verification-only
      `showPermissionGuideForVerification` path has no user-facing entry point.
- [ ] Screen Recording includes the relaunch step.
- [ ] "Granted" is re-probed before it is displayed as granted.
- [ ] Input Monitoring is reported as advisory `not_required`; no probe or guide is invented.
- [ ] Safari automation is not a TCC permission and needs no Full Disk Access: no FDA row, pane, control or field exists, and the permissions payload has no `full_disk_access` (panes: `accessibility`, `system_app_protection_override`, `privacy_and_security_root`, `screen_recording`); the Safari setup is `docs/runbooks/safari-automation.md`.

**A release build**

- [ ] `codesign -d --entitlements :-` shows an empty dictionary.
- [ ] `codesign -dvvv` shows `flags=0x10000(runtime)` and the Developer ID authority.
- [ ] `spctl --assess --type execute` accepts the app.
- [ ] The bundle id is unchanged; the signature is stable across the previous release.
- [ ] The bundled plist is at `Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`
      with `BundleProgram = Contents/MacOS/anton-cu`, `ProgramArguments = [anton-cu, service]`, and no
      `MachServices`; `scripts/release-macos.sh --verify-app` is green.
- [ ] The `tcc-integration` lane on `anton-tcc-arm64` is green on the tagged commit or `OPEN-7` is
      recorded with the exact host requirement; it is release-blocking and not a merge gate (CD-2:
      `up09_tcc_reidentity` is not in the `in::` filter; run its grant-free default-profile probe
      separately).

## 9. Keeping this file true

| When this changes | Update |
|---|---|
| A TCC service, API, pane URL, or reset command | §1, §3, §4 in one PR |
| Safari automation is not a TCC permission / no Full Disk Access | Rule 2a, §1, §2, §3, §4 G-14, §7, §8, `R-77`, `R-119`; `docs/ARCHITECTURE.md` RD-16; `docs/runbooks/safari-automation.md` |
| The permission flow (`permissions.ensure`/`permissions.guide`/`status.get` semantics or the probe APIs) | §1, §2, `crates/cu-macos/src/permissions.rs`, `crates/cu-macos/src/ffi.rs`, and `docs/ANTON-CU-DESIGN-AND-FLOW.md` §4.5 |
| The desktop-access toggle or its file | Rules 7, §4 G-5, and `DESIGN.md` §3.1 |
| The launch-agent path, `BundleProgram`/`ProgramArguments` contract, or registration | header machine-backed pins, §5, `apps/AntonCU/project.yml`, `crates/cu-macos/src/launchd.rs`, and `release-signing.md` §2.2 |
| The `tcc-integration` lane, its filter, `OPEN-7`, or CD-2 | header machine-backed pins, §1b, §7, §8, and `CI-AND-RELEASE.md` §2.1 / §3.1 / §8 |
| The lane host, runner registration, or lane host prerequisites | §1d, §1b, and `.github/workflows/ci.yml` `tcc-integration` |
| An entitlement decision | Rules 5 and 11, §6, and `release-signing.md` (the entitlements file) |
| The bundle identifier | §6 and `DESIGN.md` §3.1 |
| macOS behaviour (a new re-consent rule, a changed API) | §1, §4, and the minimum-OS statement in `CI-AND-RELEASE.md` §5.2 |
| macOS 27.3 app-control grant flow, the guide pane variant, or the fine-grained permission review | §1a, §2, §4 G-11, §7, and `docs/ui/UI-GAP-REGISTER.md` §4; RD-21/RD-22; Q15 re-resolved with the modern `Privacy_Accessibility` override link (`system_app_protection_override`, `docs/spikes/28-settings-deep-links-macos-27-4.md`) |
| The guide panel docking, the verification hook, or the 27.4 pane titles | §1a, §2, `SettingsWindowTracker.swift`, `PermissionGuideModel.swift`, `AppVerification.swift`, and `docs/ui/UI-COPY-DECK.md` |
