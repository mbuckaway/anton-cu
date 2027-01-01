# Safari automation — Anton-CU

**Status:** Current. Verified 2026-12-31 against the landed code and tests: Safari automation is
now **manual and zero-Full-Disk-Access**. The user enables it in Safari Settings; Anton-CU never
reads or writes `~/Library/WebDriver/com.apple.Safari.plist`, never runs `/usr/bin/safaridriver
--enable`, never opens Terminal and never asks for Full Disk Access. `mcp.safari.enable` is removed
(16 frozen admin ops); the error codes `webdriver_plist_denied` and `safari_restart_required` are
removed; `mcp.safari.check` is a Full-Disk-Access-free, user-initiated `safaridriver` session probe
and the Dashboard reports its state. The WebDriver handshake itself was verified 2026-12-12 on
Safari 27.2.1 / macOS 27.2.1 (`probe: ENABLED (session C065A7D1-…)`); the pre-2026-12-31 plist-write
path (PR-16 / RT161) is superseded and closed by this design.

**Decides:** `docs/ARCHITECTURE.md` RD-15 (agent configuration and Safari automation detection) and
RD-16 (Safari automation — manual enable, zero Full Disk Access, amended 2026-12-31), §6 Flow 6;
`docs/DESIGN.md` §6.4A and §7.1; `docs/REQUIREMENTS.md` `R-77`, `R-119`, `R-120`, `R-121`. The
Safari Settings labels, the WebDriver handshake and TCC's private-folder protection are Apple
platform behaviour, not project facts.

**Applies to:** the user's Mac (Safari 27+), the service's `mcp.safari.get` / `mcp.safari.set` /
`mcp.safari.check` ops, `scripts/enable-safari-mcp.sh` (the user-run helper), the Dashboard's
`Use Safari MCP` toggle, the `Safari automation` line, `Check status`, the Safari setup dialog and
the Restart Safari dialog, the Browser bridge Safari card, and any MCP client configured for
`/usr/bin/safaridriver --mcp`.

**Companions:** `docs/runbooks/permissions-and-tcc.md` (Safari automation is **not** a TCC
permission and needs no Full Disk Access), `docs/runbooks/local-development.md`,
`docs/KIMI-WEBBRIDGE-EXTENSION.md` §Safari (setup), `docs/UI-CONTRACT.md` §5.6 and §3 row 01,
`docs/ui/UI-DATA-MAP.md` §2, `docs/ui/UI-GAP-REGISTER.md` §4 (`OPEN-1`, `PR-16`).

**Machine-backed pins:** probe program `/usr/bin/safaridriver`; `POST /session` body
`{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}`; probe poll 30 × 100 ms on `GET /status`
with a 30 s request timeout (`ProbeTiming::SYSTEM`); wire states `not_verified`, `disabled`,
`enabled`, `unknown` (`crates/cu-macos/src/safari_automation.rs`); `mcp.safari.check` reply
`{ok:true, state, label, user_initiated:true}`; setup copy keys `panel.safari-setup-dialog`,
`panel.safari-automation-steps`, `panel.safari-driver-optional`, `panel.copy-safaridriver-enable`,
`panel.safari-setup-done`, `panel.restart-safari-dialog`; copy-only literal
`/usr/bin/safaridriver --enable`; helper `test` port default 4455; Admin ops
`crates/cu-service/src/admin.rs` `FROZEN_ADMIN_OPS` (16, includes `mcp.safari.get`,
`mcp.safari.set`, `mcp.safari.check`; no `mcp.safari.enable`).

---

## The rules, up front

1. **Safari automation is enabled in Safari Settings by the user.** Primary path: Safari ▸
   Settings ▸ Advanced ▸ **Show features for web developers**, then Safari ▸ Settings ▸ Developer ▸
   **Allow remote automation and external agents** (older builds label it "Allow remote
   automation"; the docs name the current label). Anton-CU writes no Safari setting, never reads or
   writes `~/Library/WebDriver/com.apple.Safari.plist`, and needs no TCC/FDA grant. Safari's own
   Developer checkbox is Apple's documented Safari MCP setup.
2. **The optional `safaridriver --enable` fallback is user-run.** If the checkbox does not stick,
   the user pastes `/usr/bin/safaridriver --enable` into Terminal and enters their administrator
   password. Anton-CU offers only a **Copy command** control with that literal — it never opens
   Terminal, never runs `--enable`, never uses `sudo`, and never asks for or stores credentials.
   The user-run helper (`scripts/enable-safari-mcp.sh enable`) may offer the same command in an
   interactive Terminal after an explicit `y` (see §1.1); that is the user running it, not Anton-CU.
3. **Quit Safari fully and reopen it once after enabling.** The setting takes effect for a fresh
   Safari process. Quit with **Cmd+Q** (closing windows is not enough; check `pgrep -x Safari`),
   reopen, then probe. Skipping the relaunch is the single most common false "not enabled"; the
   product therefore shows the Restart Safari dialog after setup and does not probe while it is
   pending.
4. **A timeout is `Unknown`, never "off".** A running Safari can accept `POST /session` and then
   time out after ~30 s (`requesting new automation session` → `The session timed out while
   connecting to a Safari instance`). That is **TIMED OUT / UNKNOWN**. `Disabled` is reachable only
   from the literal `Allow remote automation` gate message or a driver startup stderr message that
   says not-configured, mentions `--enable`, or reports authentication failure.
5. **No Full Disk Access, no plist read/write, no container preferences.** Safari automation needs
   no FDA because `safaridriver` is Apple-signed with
   `com.apple.private.security.storage.WebDriver`. `~/Library/WebDriver` is TCC
   private-folder-protected and a non-FDA process cannot read or write it; Anton-CU never tries.
   Its presence, contents or absence is never probed and is never evidence of "off".
6. **No `sudo`, no escalation, no credential handling.** Neither the service, the shell nor the
   helper escalates. The helper's optional `--enable` runs in the user's own interactive Terminal
   with the TTY inherited so the password prompt stays local; the script never sees or stores it.
7. **One WebDriver session slot per machine.** The probe takes it. Do not run it while a
   Selenium/WebDriver session is active; report `Unknown` rather than queueing.
8. **The probe may open a Safari automation window.** It is brief, isolated from the user's
   logged-in tabs, and runs only on an explicit user action (`Check status` / the helper's `test`
   or `enable`). The driver child is always terminated; a successful session is deleted.
9. **No Safari write path exists.** `mcp.safari.enable`, the plist write, its backup/rollback and
   the `webdriver_plist_denied` / `safari_restart_required` error codes are removed. The frozen
   admin set is 16 ops.
10. **Anton-CU never wraps the server.** It writes agent config (RD-15) and reports a probe state
    (R-120); it does not spawn, proxy, bundle or re-expose `/usr/bin/safaridriver --mcp`. The one
    `safaridriver` spawn is the user-initiated `mcp.safari.check` probe (`safaridriver -p <port>`).

## How to use this file

| You need to… | Read |
|---|---|
| Turn Safari automation on from the app | §1.0 |
| Enable Safari automation from a shell (user-run helper) | §1.1 |
| Add the `safari-mcp` entry to Kimi Code's MCP config | §1.2 |
| Understand the procedure and why the relaunch matters | §2 |
| Read the probe states | §3 |
| Diagnose a 30 s timeout | §4 |
| Turn the setting off and undo app changes | §5 |
| Review the security boundaries | §6 |
| See what is banned, and why | §7 |
| Check my change before proposing it | §9 |
| Know which documents move with this one | §10 |
| Run the remaining owner verification (RT162 / `OPEN-1`) | §11 |
| See why PR-16 / RT161 is closed | §11 |

## 1. Enabling: the product path, then the user-run helper

### 1.0 The product path

The **Dashboard** separates agent configuration from Safari automation:

1. The user turns on `Use Safari MCP` (`toggle-safari-mcp`). The shell sends **`mcp.safari.set`
   only** — it writes or removes the `safari-mcp` stdio entry (`command = /usr/bin/safaridriver`,
   `args = ["--mcp"]`) in the detected agents' user-scope config (RD-15). It never enables or
   changes Safari automation and writes no Safari setting.
2. When automation is not already `Enabled`, the shell opens the local **Safari setup dialog**
   (`safari-setup-dialog`, title "Enable Safari automation") — also opened by the `Set up` button
   (`open-safari-setup`) beside `Check status`. It contains:
   - `safari-automation-steps` — three ordered steps:
     1. Open Settings ▸ Advanced and turn on **Show features for web developers**.
     2. Open Settings ▸ Developer and turn on **Allow remote automation and external agents**.
     3. Quit Safari fully (**Cmd+Q**) and reopen it once after enabling.
   - `open-safari-settings` ("Open Safari Settings") — opens Safari's Settings pane (host action;
     no wire call).
   - `safari-driver-optional` — optional hint naming the literal `/usr/bin/safaridriver --enable`
     and stating that Anton-CU never opens Terminal for the user.
   - `copy-safaridriver-enable` ("Copy command" / "Copied") — copies exactly
     `/usr/bin/safaridriver --enable` to the clipboard and nothing else.
   - `close-safari-setup` ("Close") and `safari-setup-done` ("I've enabled it").
   There is **no Terminal-open** control or action, no control runs `--enable`, and none uses
   `sudo`. The dialog calls no write op.
3. `safari-setup-done` closes the setup dialog, sets the shell's restart-pending note with the
   Safari `launchDate` baseline, and opens the existing **Restart Safari** dialog locally
   (`restart-safari-dialog`, "Restart Safari to finish enabling Safari automation"), with
   `dismiss-restart-safari` (**Later**), `check-safari-restart` (**Check Again**) and `open-safari`
   (**Open Safari**). It is not triggered by a wire error code.
4. **Check Again** re-reads `NSRunningApplication.launchDate`, clears the pending note and resets
   the automation line to `Not verified` — it does not probe. **`Check status`** is the only
   control that runs the probe, and it is disabled while the check is in flight or the restart
   dialog is pending.
5. `Check status` sends the user-initiated, FDA-free **`mcp.safari.check`**: it picks an explicit
   free loopback port, spawns `/usr/bin/safaridriver -p <port>`, polls `GET /status`, sends
   `POST /session`, classifies the answer (§3) and always terminates the driver. It never reads the
   WebDriver plist, never runs `--enable`, and never uses `sudo`.
6. The `Safari automation` status line is independent of the toggle: an off toggle means "no agent
   config written", not "automation off". `mcp.safari.get` reports the configured agents and the
   status line naming both Safari panes; it does not probe the setting.

**Browser bridge (`04`) Safari card.** Mirrors the same manual setup in `safari-setup-steps` — five
ordered steps:

1. In Safari, open Settings ▸ Advanced and turn on Show features for web developers.
2. Open Settings ▸ Developer and turn on Allow remote automation and external agents.
3. Point your MCP client at `/usr/bin/safaridriver --mcp` (e.g.
   `claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp`).
4. Quit Safari fully (`Cmd+Q`) and reopen it once after enabling.
5. Optional: if the checkbox doesn't stick, run `/usr/bin/safaridriver --enable` in Terminal (it
   asks for your administrator password).

It has `open-safari-settings` (opens Safari), `copy-safari-setup` (copies the five steps),
`safari-driver-optional` (copy-only hint), and `copy-safaridriver-enable` (copies the literal
command only). Never opens Terminal; never runs `--enable`.

### 1.1 The user-run helper (manual fallback)

`scripts/enable-safari-mcp.sh` is a user-run helper, not part of Anton-CU. It explains the Safari
Settings path and can optionally add the Kimi Code MCP entry. It never reads or writes
`~/Library/WebDriver`, never uses `sudo`, and never captures a password.

```sh
# Show the Safari Settings steps, optionally offer --enable inside this Terminal, then probe.
bash scripts/enable-safari-mcp.sh enable

# Quit Safari fully (Cmd+Q), reopen it, then probe again without changing settings.
bash scripts/enable-safari-mcp.sh test
```

Other invocations:

```sh
bash scripts/enable-safari-mcp.sh status       # explain the Settings path and how to probe; no probe, no disk read
bash scripts/enable-safari-mcp.sh disable      # explain how to turn the setting off in Safari
bash scripts/enable-safari-mcp.sh enable --no-test
bash scripts/enable-safari-mcp.sh all          # enable + probe (probe does not change the exit status)
bash scripts/enable-safari-mcp.sh test --port 4460
```

What each action actually does:

- **`enable` (default)** notes when Safari is running, prints the two Safari Settings steps and the
  note that no Full Disk Access is required, then — only when stdin and stdout are a TTY — asks
  `Run '/usr/bin/safaridriver --enable' now? It asks for your password in this Terminal. [y/N]`.
  Answering `y` runs `/usr/bin/safaridriver --enable` directly with the TTY inherited (no `sudo`,
  no password capture); any other answer skips it. In a non-interactive shell it never runs the
  command and instead prints the optional instruction to run it yourself in an interactive
  Terminal. Unless `--no-test` is given, it then probes.
- **`test`** probes only; it changes no setting. It speaks HTTP to `http://127.0.0.1:<port>` after
  spawning `/usr/bin/safaridriver -p <port>`: it polls `GET /status` (up to 40 × 0.2 s) and sends
  `POST /session` with the Safari capability body (40 s timeout), then classifies the answer (§3).
  On success it sends `DELETE /session/<id>` and always kills the driver.
- **`status`** prints the Safari Settings steps and the note that the script does not read Safari's
  WebDriver plist — the probe is the source of truth — and tells you to run `test`. It probes
  nothing, reads no file, and never claims the setting is absent or off.
- **`disable`** explains how to turn off **Allow remote automation and external agents** in Safari ▸
  Settings ▸ Developer and to quit/reopen Safari. It restores no plist backup because none exists.
  With `--kimi` it also removes the Kimi Code entry.
- **`all`** is `enable` plus a probe whose failure does not change the exit status.
- **`--port N`** (or the `PORT` environment variable) picks the driver port for the probe (default
  4455; the helper checks `lsof` and walks forward to the next free port, up to 10 tries).
- **`--no-test`** stops `enable`/`all` before the probe.
- **`--kimi`** with `enable`/`all`/`disable` also updates or removes Kimi's config (§1.2).
- The only backups the helper writes are Kimi config backups under
  `~/Library/Application Support/AntonCU/backups/` (see §1.2); there is no Safari plist backup.

The equivalent by hand (only if the helper is unavailable):

1. In Safari, turn on **Settings ▸ Advanced ▸ Show features for web developers**.
2. In Safari, turn on **Settings ▸ Developer ▸ Allow remote automation and external agents**.
3. Quit Safari fully (**Cmd+Q**), reopen it, and run the probe in §2 (or
   `bash scripts/enable-safari-mcp.sh test`).
4. Optional, only if the checkbox does not stick: open Terminal, run
   `/usr/bin/safaridriver --enable` yourself, enter your administrator password there, then quit
   and reopen Safari. Anton-CU never does this for you.

### 1.2 Adding the entry to Kimi Code

The same helper can write the `safari-mcp` stdio entry into **Kimi Code's** MCP config,
`~/.kimi-code/mcp.json`. Kimi Code reads that file **at startup**, so start a new Kimi Code session
after the write; an already-running session does not pick the server up.

```sh
bash scripts/enable-safari-mcp.sh kimi            # config only: add the Kimi entry
bash scripts/enable-safari-mcp.sh enable --kimi   # show Settings / optional --enable / probe, and add the entry
bash scripts/enable-safari-mcp.sh kimi-remove     # remove the entry (config only)
bash scripts/enable-safari-mcp.sh disable --kimi  # explain turning the setting off and remove the entry
```

The entry written is exactly:

```json
{
  "mcpServers": {
    "safari-mcp": {
      "command": "/usr/bin/safaridriver",
      "args": ["--mcp"]
    }
  }
}
```

- The helper merges into the existing file: other `mcpServers` entries are preserved, and the new
  file is created with mode `0600` (an existing file keeps its mode).
- It backs the existing config up first, to
  `~/Library/Application Support/AntonCU/backups/mcp.json.<timestamp>.bak`.
- If `safari-mcp` already exists with the same command and args, `kimi` is a no-op (`kimi: already
  configured (no write)`). If it exists with **different** values, the helper refuses and prints the
  entry — it never overwrites a user's server, and `kimi-remove` likewise leaves a non-matching entry
  in place.
- The write is atomic (temp file in the same directory, then `os.replace`).
- `KIMI_MCP_FILE=/path/to/mcp.json bash scripts/enable-safari-mcp.sh kimi` overrides the config path
  (the helper's tests use it against a temporary file).

## 2. The procedure

Current (zero-FDA, 2026-12-31):

1. The user turns on **Safari ▸ Settings ▸ Advanced ▸ Show features for web developers**.
2. The user turns on **Safari ▸ Settings ▸ Developer ▸ Allow remote automation and external
   agents** (older builds label it "Allow remote automation"; Apple's documentation says "Allow
   remote automation and external agents"). This is a manual Safari setting — Anton-CU does not
   write it, and no Full Disk Access or other TCC grant is involved.
3. Safari is quit fully with **Cmd+Q** and reopened.
4. The probe — `/usr/bin/safaridriver -p <port>`, `GET /status`, then `POST /session` with
   `{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}` — returns a session id:
   `enabled` / `Enabled` (helper: `probe: ENABLED (session …)`). The probe deletes the session and
   terminates the driver.
5. Optional fallback only if the checkbox does not stick and the user chooses to use it: the user
   pastes `/usr/bin/safaridriver --enable` into Terminal and enters their administrator password.
   Anton-CU never runs it; the helper's interactive `enable` may offer it after `y`.

Notes:

- `GET /status` alone answers `ready` even when automation is off, so the `POST /session` handshake
  is the discriminator, not the status endpoint.
- The product picks an **explicit free loopback port** (a short-lived bind to `127.0.0.1:0` is
  dropped before the spawn, then `safaridriver -p <port>`) because macOS 27.4's `safaridriver -p 0`
  prints no port line. Do not rely on `-p 0` port discovery. The helper walks from 4455 instead.
- The handshake was verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1 (`probe: ENABLED (session
  C065A7D1-…)`). The earlier plist-write step in that run is superseded by the 2026-12-31 zero-FDA
  design and is no longer part of the product.

## 3. The states

The service's `mcp.safari.check` returns `{ok:true, state, label, user_initiated:true}` with:

| Wire state | Label | Meaning | What the Dashboard shows |
|---|---|---|---|
| `not_verified` | `Not verified` | Default; no probe has run (the shell's initial state) | `Not verified` |
| `disabled` | `Disabled` | The `POST /session` gate carries the literal `Allow remote automation` message, or the driver's startup stderr says not configured / mentions `--enable` / reports an authentication failure | `Disabled` |
| `enabled` | `Enabled` | The driver returned a session id; the probe deletes the session and terminates the driver | `Enabled` |
| `unknown` | `Unknown` | A timeout, an unexpected answer, or the driver did not start | `Unknown` |

`Checking…` is the in-flight UI state while `mcp.safari.check` runs (the check control is
disabled). The probe never reads the WebDriver plist, so the plist's existence or value is not a
state and is never evidence of "off".

The rest of how the Dashboard renders setup is **shell-local, not a wire state or error code**:

- The **Safari setup dialog** (`safari-setup-dialog`) is open/closed local state; it is opened by
  `Use Safari MCP` turning on while automation is not already `Enabled`, or by `Set up`.
- The **Restart Safari dialog** (`restart-safari-dialog`) opens locally from `safari-setup-done`
  and carries the shell's restart-pending note with the Safari `launchDate` baseline. A pending
  restart is not `Disabled`; the probe is not run until the dialog clears.

The helper prints five outcomes:

| Output | Exit | Meaning | Maps to UI state |
|---|---|---|---|
| `probe: ENABLED (session …)` | 0 | Safari created an automation session; the setting is on | `Enabled` |
| `probe: NOT ENABLED` | 1 | The response carried the literal `Allow remote automation` gate message, or startup stderr matched not-configured / `--enable` / authenticate / allow remote automation | `Disabled` |
| `probe: TIMED OUT / UNKNOWN (HTTP 000, curl exit 28)` | 3 | The driver accepted the request; Safari did not complete the session | `Unknown` |
| `probe: UNKNOWN` | 3 | Any other answer that is not the gate message | `Unknown` |
| `probe: safaridriver did not start` | 2 | The driver never answered `GET /status` and did not report a not-enabled stderr (port or binary problem) | `Unknown` |

## 4. Timeout handling

The failure signature:

```
requesting new automation session
The session timed out while connecting to a Safari instance
```

after roughly 30 s, with the HTTP layer reporting `000` and curl exiting `28` (the product probe
has its own 30 s request timeout and classifies a timeout as `unknown`). That means Safari was
running but did not hand back an automation session — **not** that automation is disabled.

Fix, in order:

1. Quit Safari fully (**Cmd+Q**). Closing windows is not enough; check with `pgrep -x Safari`.
2. Reopen Safari.
3. `bash scripts/enable-safari-mcp.sh test` again (or `Check status` in the app).
4. Confirm the two Safari Settings toggles are still on, in order: Show features for web
   developers, then Allow remote automation and external agents.

If it still times out, check that no other WebDriver/Selenium client holds the single session slot.
Do not conclude "off", do not probe in a loop, and do not run `--enable` on the user's behalf.
Report `Unknown` and let the user decide.

## 5. Turning it off and undoing app changes

- **Safari setting:** in Safari ▸ Settings ▸ Developer, turn off **Allow remote automation and
  external agents**; quit Safari fully (**Cmd+Q**) and reopen it. Verify with
  `bash scripts/enable-safari-mcp.sh test` — `NOT ENABLED` (classified `Disabled`) is the only
  evidence the setting is off; a timeout remains `Unknown`.
- **Helper:** `bash scripts/enable-safari-mcp.sh disable` prints those steps. There is no plist
  backup to restore and no key to remove.
- **App agent config:** turning off `Use Safari MCP` calls `mcp.safari.set{enabled:false}`, which
  removes only the `safari-mcp` entries Anton-CU wrote and leaves a user-owned entry in place (a
  conflict is refused with a diff). It does not change the Safari setting.
- **Kimi Code entry:** `bash scripts/enable-safari-mcp.sh kimi-remove` (or `disable --kimi`)
  removes the entry the helper wrote; a non-matching entry is left in place.

## 6. Security

- **No Safari write path.** Anton-CU writes no Safari setting and never reads or writes
  `~/Library/WebDriver/com.apple.Safari.plist` or Safari's container preferences. There is no Full
  Disk Access requirement, probe or pane. The optional `/usr/bin/safaridriver --enable` command is
  supplied to the user as a literal copy only; Anton-CU never opens Terminal, never runs it, never
  uses `sudo`, and never asks for or stores credentials. The user-run helper only offers `--enable`
  in the user's own interactive Terminal after an explicit `y`, with the TTY inherited.
- **Probe transport.** `mcp.safari.check` talks only to its own `safaridriver` child on a loopback
  ephemeral port it picked itself (a short-lived bind to `127.0.0.1:0`, dropped before spawn); it
  binds nothing afterwards, carries no user data and sends nothing off the machine. Every path
  terminates the driver child, and a successful session is deleted.
- **Automation window.** The Safari automation window is isolated: no logged-in tabs, saved
  passwords or normal-session cookies.
- **User-initiated only.** The probe runs only from an explicit `Check status` or helper `test` /
  `enable`; it never runs at launch, on a timer, or while a restart is pending.

## 7. Banned here, and why

| Never | Why |
|---|---|
| Anton-CU (app, service or shell) running `/usr/bin/safaridriver --enable`, opening Terminal, or asking for an administrator password | the user enables Safari automation in Safari Settings; the optional `--enable` is user-run only |
| The user-run helper running `--enable` without an explicit interactive `y`, or using `sudo`, or capturing the password | the helper only offers the command in a TTY and lets the driver inherit it; never captures credentials |
| Reading or writing `~/Library/WebDriver`, its plist, or Safari's container preferences | TCC private-folder-protected; Anton-CU needs no FDA and never touches it (`ARCHITECTURE.md` RD-16) |
| Reintroducing a Full Disk Access probe, `needs_fda`, `full_disk_access`, an FDA pane/control, or an FDA requirement | Safari automation is not a TCC permission and needs no FDA; the zero-FDA design removed them (2026-12-31) |
| Reintroducing `mcp.safari.enable`, plist backup/rollback, `webdriver_plist_denied` or `safari_restart_required` | there is no Safari write path; the frozen admin set is 16 ops and restart is a local UI dialog |
| Quitting Safari on the user's behalf | `NSRunningApplication.terminate()` is an Apple Event and needs the Automation grant; a signal loses private windows and downloads |
| Probing while a restart is pending | the value is stale; show the Restart-Safari dialog instead |
| Treating the plist or `~/Library/WebDriver` as "off" evidence | Anton-CU never reads them; the probe is the only authority |
| Classifying a timeout as `Disabled` | a running Safari times out on the first session; the state is `Unknown` |
| Probing on a timer or in a loop | each probe can open an automation window and takes the single session slot |
| Running the probe while Selenium holds the session | one WebDriver session per machine; report `Unknown` |
| Leaving the driver process running | every path must terminate the child |
| Wrapping, spawning, proxying or bundling Apple's Safari MCP server | the one `safaridriver` spawn is the user-initiated `mcp.safari.check` probe; Anton-CU never re-exposes `--mcp` (RD-15) |

## 8. Gotchas

- **G-1 — the checkbox is on, but the probe reports `Disabled`.** Safari was not relaunched. Fix:
  Cmd+Q (confirm `pgrep -x Safari` is empty), reopen, `test`.
- **G-2 — the probe times out at 30 s.** Safari is running and did not complete the session. Fix:
  §4. This is `Unknown`, not `Disabled`.
- **G-3 — `ls ~/Library/WebDriver` returns `Operation not permitted`.** Expected: the directory is
  TCC private-folder-protected. It is irrelevant to the product and never a step; do not grant
  Full Disk Access or work around TCC.
- **G-4 — the checkbox is not where the docs say.** Safari 27.2 labels it **Allow remote
  automation and external agents**; older builds say **Allow remote automation**. The first gate is
  Settings ▸ Advanced ▸ Show features for web developers.
- **G-5 — the helper offers `--enable`.** That is the documented optional fallback, offered only in
  an interactive Terminal after an explicit `y`; Anton-CU itself never runs it and never opens
  Terminal. In a non-interactive shell the helper only prints the instruction.
- **G-6 — the probe reports `Unknown` while a Selenium run is active.** Expected: the single
  session slot is taken. Stop the other client, then `test`.
- **G-7 — a Safari update resets the checkbox.** Re-check Settings ▸ Developer after a major Safari
  update. Probe before claiming `Enabled`.
- **G-8 — `safaridriver -p 0` prints no port line on macOS 27.4.** The product picks an explicit
  free port before spawning; the helper walks from 4455. Do not use `-p 0` for discovery.
- **G-9 — `Privacy_AllFiles` opens the Privacy & Security root on macOS 27.4.** Background only:
  Apple changed that pane's navigation, and the product no longer needs or opens it. There is no
  Full Disk Access sub-pane guidance in this design.
- **G-10 — the helper's `status` says nothing about enabled/disabled.** By design: it reads no
  plist and never claims the setting is absent. Run `test` for the authoritative state.
- **G-11 — a timeout is not "off".** A running Safari can accept the request and time out; only the
  `Allow remote automation` gate message or the driver's not-configured / `--enable` / authenticate
  startup stderr is `Disabled`.

## 9. Per-change checklist

**Enabling Safari automation for a user or a dev machine**

- [ ] Both Safari settings are on, in order: Show features for web developers, then Allow remote
      automation and external agents.
- [ ] Safari was quit fully (`pgrep -x Safari` empty) and reopened after enabling.
- [ ] The probe reported `Enabled` with a session id; the driver process is gone afterwards.
- [ ] If it timed out, it was reported `Unknown` — not "off" — and Anton-CU did not run `--enable`.
- [ ] No Full Disk Access or other TCC grant was requested, required or granted for Safari
      automation.
- [ ] The user pasted `/usr/bin/safaridriver --enable` themselves only if the checkbox did not
      stick; Anton-CU never opened Terminal or typed the password.

**Changing the setup dialog, Browser bridge card or copy**

- [ ] The setup dialog lists the three ordered steps; the fifth Browser bridge step is the optional
      `/usr/bin/safaridriver --enable` command.
- [ ] `copy-safaridriver-enable` copies exactly `/usr/bin/safaridriver --enable`; no control opens
      Terminal, runs `--enable`, or uses `sudo`.
- [ ] `safari-setup-done` opens the Restart Safari dialog locally; Check Again re-reads the launch
      date without probing; `Check status` is the only probe control.
- [ ] No Full Disk Access row, control, pane or copy exists on `01`, `02`, `03`, `04` or `09`.

**Changing the detection contract**

- [ ] `Disabled` is reachable only from the literal `Allow remote automation` gate message or the
      driver's not-configured / `--enable` / authenticate startup stderr.
- [ ] Timeout, spawn failure, unexpected answer and `not_verified` map to `Unknown` / `Not verified`
      as specified; none renders as "off".
- [ ] No path reads or writes the WebDriver plist or Safari container preferences.
- [ ] The probe picks an explicit free loopback port (not `-p 0`), always terminates the driver,
      and deletes a created session.
- [ ] No path in the app, service or shell runs `safaridriver --enable`, opens Terminal, uses
      `sudo`, or asks for/stores credentials.
- [ ] The single-session-slot and automation-window side effects are stated in the UI copy.

## 10. Keeping this file true

| When this changes | Update |
|---|---|
| Safari's setting label or Settings location | Rules 1–3, §2, §8 G-4, `docs/KIMI-WEBBRIDGE-EXTENSION.md` §Safari (setup) |
| The enable path or the optional `--enable` copy-only rule | Rules 1–2, §1, §6, §7, RD-16, `DESIGN.md` §6.4A, `R-119`, `R-121` |
| The no-FDA / no-plist boundary or the helper's behavior | Rules 5–6, §1.1, §5, §6, §7, RD-16, `R-77`, `R-120`, `docs/runbooks/permissions-and-tcc.md`, `README.md` |
| The setup dialog, copy-only command, or restart dialog | §1.0, §3, §7, `docs/UI-CONTRACT.md` §5.6, `RT115`, `RT116` |
| The probe states, classification, timing or explicit-port rule | §2, §3, §4, `docs/UI-CONTRACT.md` §5.6, `docs/ui/UI-DATA-MAP.md` §2, `RT113`, `R-120` |
| The helper's flags, ports, probe output or Kimi config path | §1.1, §1.2, §3, `README.md` (repository layout) |
| The admin op set or removal of a Safari op/error code | §1.0, §7, `crates/cu-service/src/admin.rs` `FROZEN_ADMIN_OPS`, `docs/runbooks/protocol-compatibility.md`, `ARCHITECTURE.md` §4.2 |
| Apple changes the WebDriver handshake or Safari's Settings label | §2, §4, §6, §8 |
| The UI registry/counts or copy keys | `docs/ui/UI-INVENTORY.md`, `docs/ui/UI-COPY-DECK.md`, `docs/ui/UI-GAP-REGISTER.md` §2 |
| The remaining owner verification (RT162 / `OPEN-1`) | §11, `docs/ui/UI-GAP-REGISTER.md` §4 |

## 11. Owner-run verification and superseded PR-16 / RT161

### PR-16 / RT161 — closed 2026-12-31 as superseded

The pre-2026-12-31 design had Anton-CU write `~/Library/WebDriver/com.apple.Safari.plist` through
`mcp.safari.enable` under a Full Disk Access grant, and PR-16 / RT161 was the owner-run spike to
prove that the launch-agent child's FDA grant reached the write and survived an update. The
zero-FDA design removed the probe, the write, the backup/rollback, the op and the error codes from
the product, so there is no grant to prove and no write to perform. **PR-16 is closed as
superseded** (recorded in `docs/ui/UI-GAP-REGISTER.md` §4 and `docs/UI-CONTRACT.md` §6); RT161 is
no longer on the product path. Background facts recorded during the review that remain accurate:

- On macOS 27.4 `Privacy_AllFiles` opens the Privacy & Security root (no sub-pane).
- Safari automation needs no Full Disk Access because `safaridriver` is Apple-signed with
  `com.apple.private.security.storage.WebDriver`.
- `~/Library/WebDriver` is TCC private-folder-protected; non-FDA processes cannot read or write it.
- Earlier review findings about FDA scoping on macOS 27.3+ (Choose Folders) are background only:
  the product now uses zero-FDA manual enable, not a folder grant.
- Safari's own Developer checkbox is Apple's documented Safari MCP setup.

### RT162 (`OPEN-1`) — remaining owner-run verification (optional, no product dependency)

`OPEN-1` remains a copy-only residual: the Developer-features prerequisite is user-performed in
Safari Settings and Anton-CU cannot detect it separately. One fact from the 2026-12-28 analysis was
**not owner-verified**: whether Safari's 27.4 Developer checkbox writes the plist without an
administrator password prompt (RT162). The product no longer depends on the answer — it never
reads or writes the plist — so this is an optional observation, not a release gate. To run it:

1. In Safari Settings ▸ Advanced, keep **Show features for web developers** on.
2. In Safari Settings ▸ Developer, toggle **Allow remote automation and external agents** on;
   note whether macOS asks for an administrator password and record the exact prompt/result.
3. Quit Safari fully (**Cmd+Q**); confirm `pgrep -x Safari` is empty.
4. Reopen Safari and let it settle.
5. Probe: `bash scripts/enable-safari-mcp.sh test`. Record `Enabled`, `NOT ENABLED`, `TIMED OUT /
   UNKNOWN` or `UNKNOWN` — a timeout is `Unknown`, not off.
6. Record the observed result in this runbook and `docs/ui/UI-GAP-REGISTER.md` §4 (`OPEN-1`).

Rules for the verification: no `sudo`, no editing `TCC.db`, no `safaridriver --enable` run by
Anton-CU on the user's behalf (the user may paste it in Terminal as the documented optional
fallback), and no change to the copy unless the recorded result requires it. `safari-setup-steps`
and `safari-automation-steps` stay as written until a result is recorded.
