# 24-rollback-rehearsal

**Probe:** RE10 RT105 — rollback rehearsal on the adopted golden host (`install N → update N+1 →
forced rollback → uninstall/reinstall → side-by-side`).
**Run:** 2026-12-24 UTC on the golden host (`markmacmini`, user `mark`), against the current tree
with all three RT105 fixes applied (uncommitted).
**Status:** **PASS** — fresh LaunchServices install registers/starts the agent; `N → N+1` apply
through the real admin UDS + `anton-cu update` helper completes healthy; forced-failure rollback
against a deliberately broken payload restores the previous bundle and restarts the agent with a
typed `update_apply_failed`; the state directory is intact and the interrupted recording is
finalised `interrupted`, never `complete`; uninstall removes the agent and reinstall re-bootstraps
it; side-by-side with KimiCU shares no bundle, label, socket, token, state directory or recordings
root; KimiCU is untouched.
**Evidence kind:** host commands against signed bundles built by `scripts/release-macos.sh` from the
current tree (no `cargo run`), local fixture update roots (`ANTON_CU_UPDATE_MANIFEST`), the signed
bundle's own admin UDS path, and a host-local signed UDS admin client. Secret values are not
recorded anywhere in this file.

## Host facts

```console
$ sw_vers
ProductName:		macOS
ProductVersion:		27.4
BuildVersion:		26D5036g
$ uname -m
arm64
$ xcodebuild -version            # Xcode 27.2 / Build version 27B52
$ swift --version                # Apple Swift version 6.4.2, target arm64-apple-macosx27.4.0
$ xcodegen --version             # Version: 2.49.1 (.tools/xcodegen/xcodegen/bin)
$ minisign -v                    # minisign 2.0.1
$ xcrun notarytool --version     # 1.1.4 (43)
```

Before the run: no `/Applications/AntonCU.app`, no `~/Library/Application Support/AntonCU`, no
`io.github.mbuckaway.anton-cu.service` job or SMAppService registration. KimiCU 0.7.10
(`ai.kimi.cu`, label `ai.kimi.cu.service`, state `~/Library/Application Support/KimiCU`) was left
untouched and read-only.

## Credentials and signing preflight (secrets redacted)

A temporary keychain was created and the combined `.p12` imported exactly as
`docs/runbooks/release-signing.md` §2.4 describes. Passphrases were generated/read into shell
variables and never printed, logged or recorded; only boolean results are recorded.

```sh
KC="/tmp/anton-cu-rt105c/rt105.keychain-db"
KPW="$(openssl rand -hex 24)"                         # ephemeral, never printed
security create-keychain -p "$KPW" "$KC"
security set-keychain-settings -lut 21600 "$KC"
security unlock-keychain -p "$KPW" "$KC"
cp "$HOME/traillens-signing/.work/combined.p12" /tmp/anton-cu-rt105c/combined.p12
chmod 600 /tmp/anton-cu-rt105c/combined.p12
P12PW="$(cat "$HOME/traillens-signing/.work/p12.pw")" # never printed
security import /tmp/anton-cu-rt105c/combined.p12 -P "$P12PW" -A -t cert -f pkcs12 -k "$KC"
security set-key-partition-list -S apple-tool:,apple: -s -k "$KPW" "$KC"
security list-keychains -d user -s "$KC" "$HOME/Library/Keychains/login.keychain-db"
# exported for release-macos.sh; values never printed:
#   DEVELOPER_ID_APPLICATION_IDENTITY="Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)"
#   DEVELOPER_ID_INSTALLER_IDENTITY="Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)"
#   APPSTORE_API_KEY_PATH="$HOME/traillens-signing/AuthKey_5BNBH2G7NZ.p8"
#   APPSTORE_API_KEY_ID=...       (matched programmatically against the asc profile key id)
#   APPSTORE_API_ISSUER_ID=...    (read programmatically from ~/traillens-signing/issuer-id.txt)
#   MINISIGN_SECRET_KEY_PATH="$HOME/traillens-signing/.work/anton-minisign.key"
$ packaging/check-signing.sh
signing preflight OK
```

Identities in the temp keychain: `Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)`;
`-p basic` also lists `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)`. The local minisign key
verifies against `packaging/minisign.pub`. No signing item was missing; notarization was exercised
on both builds (all submissions `Accepted`).

## Defects found and fixed (history, kept honest)

Three product defects were found by earlier RT105 attempts on this golden host and have since been
fixed in the working tree:

1. **Fresh-install registration never called `register()`.** On macOS 27.4
   `SMAppService.agent(plistName:).status()` returns `3` (`notFound`) for a never-registered agent;
   the app registered only on `.notRegistered` (0) and `cu-macos::launchd::map_status` mapped `3` to
   `LaunchdFailure`, so LaunchServices launch logged `Launch agent notFound…` and started no
   service. **Fixed:** Swift treats `.notFound` like `.notRegistered`; Rust maps raw `3` to
   `NotRegistered`. Verified here by a fresh install that registers and runs.
2. **The update helper could not start the agent with the `BundleProgram` plist.** `launchctl
   bootstrap` on the shipped bundled plist failed `Bootstrap failed: 5: Input/output error` on macOS
   27.4 (`man launchd.plist`: `BundleProgram` is only supported for plists installed through
   SMAppService); `launchctl bootout` of a missing job returned `3: No such process`, which
   `stop_agent` did not recognise. **Fixed:** `stop_agent` accepts code 3 / “No such process”;
   `start_agent` no longer bootstraps the plist and instead restarts through SMAppService. Verified
   here: `stop_agent` unloads the registered job without error and the helper completes restart.
3. **Residual from the second run: status stays `Registered` after bootout.** `launchctl bootout`
   succeeded (job removed; `launchctl print` → `Bad request. Could not find service
   "io.github.mbuckaway.anton-cu.service" in domain for user gui: 501`, rc 113), but SMAppService
   still reported `status=1`, so the fixed `start_agent` took the `Registered` branch and
   `launchctl kickstart -k` of the removed job returned `Could not find service …` rc 113; the
   helper reported `update_apply_failed`. The probe showed `SMAppService.register()` with status
   `1` succeeds and re-submits the job. **Fixed:** `ensure_agent_started`/`restart_registered_agent`
   now run `kickstart`; when kickstart reports the job is not loaded (rc 113/3 or “Could not find
   service”/“Could not find specified service”/“No such process”) they call
   `LaunchAgent.register()` (SMAppService re-submit) and then wait for the socket; unrelated
   kickstart failures stay typed with no fallback. Verified here by successful N → N+1 apply and
   both forced-failure rollback restarts.

Earlier-run artifacts (pre-fix) were: run 1 N `0.1.0` DMG `05e83f3d…b5556` / PKG `fd6ead5e…2ea2`,
N+1 `0.1.1` DMG `59a49973…2f1c` / PKG `dfb2ba39…d2f6`, broken 0.1.1 `ae7379c0…5482`; run 2 N
`0.1.0` DMG `08df64ca…dea0` / PKG `ed8c95f1…492b`, N+1 `0.1.1` DMG `d22ce42b…1b93` / PKG
`8c9ecbe5…8138`, broken 0.1.2 `6fc1aff7…d89e`. This final run's artifacts are below.

## Artifacts and fixture roots (final run)

### N (0.1.0) and N+1 (0.1.1), signed/notarized from the current tree

```sh
# N (workspace version 0.1.0)
scripts/release-macos.sh --sign --version 0.1.0 --bundle-version 40
# N+1 (temporary workspace version 0.1.1 in Cargo.toml/Cargo.lock; restored byte-for-byte after)
scripts/release-macos.sh --sign --version 0.1.1 --bundle-version 41
```

Both builds: `--verify-app` green, `codesign --verify --deep --strict` valid, `stapler validate`
worked, `spctl` accepted, `pkgutil --check-signature` Developer ID Installer, `shasum -c` OK,
`minisign -Vm` verified, all notarization submissions `Accepted`.

```text
N 0.1.0 (bundle 40):
3cb152e4e3db16f8c57ef604c9e9d5c79e5e6b5023cabf2c187d9b840f327d6e  anton-cu-0.1.0-arm64.dmg
1d2a06723f628f8553e21f623ff9629c14008b81a64deb2cf3c91a6eae6c7025  anton-cu-0.1.0-arm64.pkg
N+1 0.1.1 (bundle 41):
02c86d7f20ee2096852d60553f33f17a321b5fe1d19f83871b95e26f610e255f  anton-cu-0.1.1-arm64.dmg
e04be7727d784559ca1185df6e95c23fd4360371a03debe9e2f404343c3a5746  anton-cu-0.1.1-arm64.pkg
```

### Fixture roots (`ANTON_CU_UPDATE_MANIFEST`)

- **Good root (`v0.1.1`):** `release.json {"tag_name":"v0.1.1"}`, the signed 0.1.1 DMG
  (`02c86d7f…255f`), `SHA256SUMS`, `SHA256SUMS.minisig` (verified with `packaging/minisign.pub`).
- **Broken 0.1.2 root (`v0.1.2`):** `anton-cu-0.1.2-arm64.dmg`
  `9b0dc6ef833f3b19d2c8519796375f1a85c0b3f6c41539e3577494d4e61ca2aa`, built from the 0.1.1 app by
  setting `CFBundleShortVersionString=0.1.2`/`CFBundleVersion=42`, removing the bundled launch-agent
  plist and re-signing the bundle with Developer ID Application (`codesign --verify --deep --strict`
  valid). Passes `update.prepare` extraction checks; fails apply at `start_agent` because the
  destination plist is missing. `SHA256SUMS`/`SHA256SUMS.minisig` verify.
- **Broken 0.1.1 root (`v0.1.1`):** `anton-cu-0.1.1-arm64.dmg`
  `8cb2221ba592b3aa40c11d2cc0fc4824344215be167fdfb51e80db99a61625a1`, built from the 0.1.1 app by
  removing the bundled launch-agent plist and re-signing the bundle; same prepare/apply failure
  path, used to force rollback from an installed 0.1.0 to a missing-agent 0.1.1 payload.

### Harness (host-local, not shipped)

- **Admin UDS client:** source sha256
  `f52e0d4063710ea8071d004931c642550bb7126b28020720db36d4a499aebdb9`, binary sha256
  `d7e20ce2f0ad14cfe917afca9d9cbb15ee99dee61c4114e4a475107f732fbd65`.

  ```text
  Identifier=io.github.mbuckaway.anton-cu
  Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)
  TeamIdentifier=XYXZZT45G4
  ```

  It performs the real `hello` (`ANTON-CU-UDS-1`, token from `runtime.token`) and one admin request
  (`admin_version: 1`, same session id), printing replies only, so the server's Admin-tier peer gate
  is exercised.
- **Host-local SMAppService helper app:** a small signed app containing a copy of the bundled
  AntonCU plist and calling `SMAppService.agent(plistName: "io.github.mbuckaway.anton-cu.service.plist").unregister()`/`status()`,
  used for uninstall (the production `bootstrap::uninstall` is a library op with no host CLI
  trigger, OPEN-3). Removed during cleanup.

## Observed steps (final run)

### 1. Fresh install via LaunchServices — PASS

```sh
hdiutil attach -nobrowse -readonly -mountpoint "$MNT" .../anton-cu-0.1.0-arm64.dmg
ditto "$MNT/AntonCU.app" /Applications/AntonCU.app
open -a /Applications/AntonCU.app
```

Observed (no `Launch agent notFound` error logged):

```text
socket: yes
gui/501/io.github.mbuckaway.anton-cu.service = {
  path = (submitted by smd.79331)
  managed_by = com.apple.xpc.ServiceManagement
  state = running
  program identifier = Contents/MacOS/anton-cu (mode: 2)
  parent bundle version = 40
  pid = 39424
}
state root drwx------; runtime.sock / runtime.token / runtime.approval -rw-------
```

### 2. `N → N+1` update apply through admin UDS + `anton-cu update` helper — PASS

`launchctl setenv ANTON_CU_UPDATE_MANIFEST <good root>` and `launchctl kickstart -k` let the
launchd-started service read the fixture. Real admin calls:

```text
admin update.check (args {}) ->
  {"ok":true,"state":"available","version":"0.1.1",
   "asset_url":"https://github.com/mbuckaway/anton-cu/releases/download/v0.1.1/anton-cu-0.1.1-arm64.dmg",
   "sha256":"02c86d7f20ee2096852d60553f33f17a321b5fe1d19f83871b95e26f610e255f",
   "signature_url":"https://github.com/mbuckaway/anton-cu/releases/download/v0.1.1/SHA256SUMS.minisig"}
admin update.prepare (same four values) -> {"ok":true,"staged":true,"state":"available"}
```

Helper:

```sh
/Applications/AntonCU.app/Contents/MacOS/anton-cu update
```

Observed:

```text
helper rc=0
{"ok":true}
app: version=0.1.1 bundle=41
codesign --verify --deep --strict: satisfies its Designated Requirement
launchd job: managed_by com.apple.xpc.ServiceManagement, state = running,
             parent bundle version = 41, pid = 39491
socket: yes
auto-upgrade-status.json: {"succeeded":{"_0":"0.1.1"}}
backup exists: no; journal exists: no; staging dirs: 0
service hello runtime_version= 0.1.1
token unchanged: yes; approval unchanged: yes
```

The new bundle is live and the agent was re-submitted/running from the new bundle (parent bundle
41, new pid); the service reports healthy 0.1.1 over the real UDS.

### 3. Forced-failure rollback against broken payloads — PASS

Both forced-failure scenarios were run; the helper returned the typed error and the restored agent
was re-submitted/running from the restored bundle.

**(a) Installed 0.1.1 → broken 0.1.2 payload (previous 0.1.1 restored):**

```text
admin update.check -> available 0.1.2, sha 9b0dc6ef…a2aa; update.prepare -> staged:true
session seeded in-progress: {"id":"rt105-interrupted-session", ... no endReason/endedAtMs}
helper rc=1
{"ok":false,"error_code":"update_apply_failed"}
update failed: the update could not be applied
app: version=0.1.1 bundle=41, signature valid
backup: 0.1.1
auto-upgrade-status.json: {"failed":{"_0":"update_apply_failed"}}
journal phase: rollbackPending
launchd job: state = running, parent bundle version = 41, pid = 39586
socket: yes
session.json: endReason="interrupted", endedAtMs absent, isComplete=false
token unchanged: yes; approval unchanged: yes; update-state unchanged: yes
staging dirs retained: 1
```

**(b) Reinstalled 0.1.0 → broken 0.1.1 payload (previous 0.1.0 restored):**

```text
admin update.check -> available 0.1.1, sha 8cb2221b…25a1; update.prepare -> staged:true
helper rc=1
{"ok":false,"error_code":"update_apply_failed"}
update failed: the update could not be applied
app: version=0.1.0 bundle=40, signature valid
backup: 0.1.0
auto-upgrade-status.json: {"failed":{"_0":"update_apply_failed"}}
journal phase: rollbackPending
launchd job: state = running, parent bundle version = 40, pid = 39857
socket: yes
session.json: endReason="interrupted", endedAtMs absent, isComplete=false
token unchanged: yes; approval unchanged: yes; update-state unchanged: yes
```

The interrupted recording is finalised `interrupted` (not clean `tool_stopped`, never presented as
complete) by the restarted service's startup recovery; the state directory and its modes/contents
are intact.

### 4. Uninstall/reinstall — PASS

- Uninstall: SMAppService `unregister()` via the same-plist helper app (same backend as
  `bootstrap::uninstall`): `before status=1`, `unregister ok`, `after status=0`; launchd job absent;
  socket gone; `/Applications/AntonCU.app` removed. Default state retained: `dir=yes token=yes
  approval=yes recordings=yes`, mode `drwx------`.
- Reinstall: pristine signed N 0.1.0 copied from the DMG to `/Applications/AntonCU.app` and
  launched via LaunchServices: `socket after reinstall: yes`; launchd job `state = running`,
  `managed_by com.apple.xpc.ServiceManagement`, `parent bundle version = 40`; no launch-agent error
  logged; token/approval byte-identical across uninstall/reinstall; `recordings/` retained.

### 5. Side-by-side with KimiCU — PASS (no shared namespace)

KimiCU was not launched or modified; both services ran concurrently.

| Item | Anton-CU | KimiCU (original 0.7.10) | Shared? |
|---|---|---|---|
| Bundle id | `io.github.mbuckaway.anton-cu` | `ai.kimi.cu` | no |
| Launch label | `io.github.mbuckaway.anton-cu.service` | `ai.kimi.cu.service` | no |
| Bundled plist | `…/io.github.mbuckaway.anton-cu.service.plist` | `…/ai.kimi.cu.service.plist` | no |
| Socket | `~/Library/Application Support/AntonCU/runtime.sock` (live) | `~/Library/Application Support/KimiCU/runtime.sock` (live) | no |
| Token path | `…/AntonCU/runtime.token` | `…/KimiCU/runtime.token` | no |
| Token content | 36-byte random, 0600 | 36-byte random, 0600 | no (`cmp` differs) |
| State dir | `~/Library/Application Support/AntonCU` (0700) | `~/Library/Application Support/KimiCU` (0700) | no |
| Recordings root | `…/AntonCU/recordings` (synthetic `rt105-interrupted-session` only) | `…/KimiCU/recordings` (absent) | no |
| Original recordings imported | none | — | no |

Both launchd jobs were loaded and both sockets were live at the same time; AntonCU admin UDS
(`status.get`) succeeded. KimiCU tree listing and file metadata were identical before and after
(`diff -u` empty).

## Could not be exercised locally (honest limits)

- **GitHub Releases round trip / tag publish:** not exercised (no tag cut, no publish); the local
  `ANTON_CU_UPDATE_MANIFEST` fixture roots were used as the task permits.
- **Notarization:** exercised successfully for both signed builds (all submissions Accepted).
- **Live capture recording:** `recording.start` needs the capture/Input Monitoring TCC grant for
  this identity; TCC grants were not altered per the task. The interrupted-recording check used the
  service's session-state contract (`session.json` open) as allowed.

## Cleanup (host left clean)

- Unregistered the SMAppService registration properly (`status 1 → 0`); launchd job absent;
  removed `/Applications/AntonCU.app`, `/Applications/AntonCU.app.update-backup`, the host-local
  helper app, `~/Library/Application Support/AntonCU`, all `$TMPDIR/kimi-cu-upgrade-*` staging
  directories, and `/tmp/anton-cu-rt105c` (including the temporary keychain and copied `.p12`).
- Deleted the temporary keychain and restored the user keychain search list to
  `login.keychain-db` + `System.keychain`; `launchctl unsetenv` for the fixture env overrides.
- Restored `Cargo.toml` and `Cargo.lock` byte-for-byte to `0.1.0`; restored `dist/` from the pre-run
  copy (original Dec 17 0.1.0 DMG/PKG + `SHA256SUMS`/`.minisig` + unsigned 0.0.0 smoke app,
  `shasum -c` OK).
- KimiCU launchd job remained loaded and its state tree/file metadata were unchanged.
