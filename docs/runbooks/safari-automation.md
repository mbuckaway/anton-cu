# Safari automation — Anton-cu

**Status:** Verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1. The recipe below was executed and
the WebDriver probe returned a session id (`probe: ENABLED (session C065A7D1-…)`). Anton-CU does not
run this itself; it is the user-facing setup that gates Apple's Safari MCP server, and the contract
the Dashboard's `Safari automation` line reports against (`R-120`, `RT113`).

**Decides:** `docs/ARCHITECTURE.md` RD-15 (Safari automation detection), §6 Flow 6;
`docs/DESIGN.md` §6.4A; `docs/REQUIREMENTS.md` `R-120`. The settings label and the WebDriver
handshake are Apple platform behaviour, not a project fact.

**Applies to:** the user's Mac (Safari 27+), `scripts/enable-safari-mcp.sh` (a user-run helper, not
part of Anton-CU), the Dashboard `Safari automation` / `Check status` controls, and any MCP client
configured for `/usr/bin/safaridriver --mcp`.

**Companions:** `docs/runbooks/permissions-and-tcc.md` (the `~/Library/WebDriver` TCC boundary is the
same class of gate), `docs/runbooks/local-development.md`, `docs/KIMI-WEBBRIDGE-EXTENSION.md` §Safari
(setup), `docs/UI-CONTRACT.md` §4.1 and §4.4.

---

## The rules, up front

1. **The plist is the enable path; `--enable` is not needed.** Writing
   `~/Library/WebDriver/com.apple.Safari.plist` with `AllowRemoteAutomation = true` **does** enable the
   Safari setting. `safaridriver --enable` was not needed for the verified run, and Anton-CU never runs
   it.
2. **Quit Safari fully and reopen it once after enabling.** The setting takes effect for a fresh Safari
   process. Write the plist → **Cmd+Q** → reopen → probe. Skipping the relaunch is the single most
   common false "not enabled".
3. **A timeout is `Unknown`, never "off".** A running Safari can accept `POST /session` and then time
   out after ~30 s (`requesting new automation session` → `The session timed out while connecting to a
   Safari instance`). That is **TIMED OUT / UNKNOWN**. Only the literal
   `Allow remote automation` gate message means "not enabled".
4. **`~/Library/WebDriver` is protected.** A normal non-user process gets `EPERM` even on `mkdir` or
   `touch` there. The user's own shell can write it. Run the helper from that shell (for example
   Terminal with Full Disk Access); never work around the gate.
5. **No `sudo`, no `--enable`, no container-preference writes.** The helper never escalates and never
   mutates the setting through Safari's own authorisation path.
6. **One WebDriver session slot per machine.** The probe takes it. Do not run it while a Selenium/WebDriver
   session is active; the helper reports `Unknown` rather than queueing.
7. **The probe may open a Safari automation window.** It is brief, isolated from the user's logged-in
   tabs, and only runs on an explicit user action (or an explicit `test` run of the helper).
8. **The helper is reversible.** It backs the plist up before writing and restores the backup (or removes
   the key) on `disable`.
9. **Anton-CU never wraps the server.** It writes agent config (RD-15) and reports the setting (R-120);
   it does not spawn, proxy, bundle or re-expose `/usr/bin/safaridriver --mcp`.

## How to use this file

| You need to… | Read |
|---|---|
| Enable Safari automation from a shell | §1 |
| Add the `safari-mcp` entry to Kimi Code's MCP config | §1.1 |
| Understand the verified sequence and why the relaunch matters | §2 |
| Read the probe states | §3 |
| Diagnose a 30 s timeout | §4 |
| Undo the change | §5 |
| See what is banned, and why | §7 |
| Check my change before proposing it | §9 |
| Know which documents move with this one | §10 |

## 1. Enabling, by hand or with the helper

Write the plist, then relaunch Safari, then probe:

```sh
# 1. Write AllowRemoteAutomation = true (backs the old plist up first) and probe.
bash scripts/enable-safari-mcp.sh enable

# 2. Quit Safari fully (Cmd+Q), reopen it, then probe again without rewriting the plist.
bash scripts/enable-safari-mcp.sh test
```

Other invocations:

```sh
bash scripts/enable-safari-mcp.sh status       # read the key only; no probe, no side effect
bash scripts/enable-safari-mcp.sh disable      # restore the newest backup, or remove the key
bash scripts/enable-safari-mcp.sh enable --no-test
bash scripts/enable-safari-mcp.sh test --port 4460
```

- `enable` (the default when no action is given) writes the key, verifies it reads back `true`, then
  probes. `--no-test` stops after the write.
- `test` probes only; it never writes. `status` reads only; it never probes.
- `all` is `enable` plus a probe that does not change the exit status.
- `--port N` picks the driver port (default 4455; the helper walks forward to the next free port).
- Backups land in `~/Library/Application Support/AntonCU/backups/`.
- The helper warns when Safari is running and prints the Safari 27.2 label —
  **"Allow remote automation and external agents"** — when the probe does not report `ENABLED`.

The equivalent by hand (only if the helper is unavailable):

```sh
mkdir -p ~/Library/WebDriver
plutil -replace AllowRemoteAutomation -bool true ~/Library/WebDriver/com.apple.Safari.plist \
  || plutil -insert AllowRemoteAutomation -bool true ~/Library/WebDriver/com.apple.Safari.plist
plutil -extract AllowRemoteAutomation raw ~/Library/WebDriver/com.apple.Safari.plist   # must print: true
```

Then quit Safari (Cmd+Q), reopen it, and run the probe in §2.

### 1.1 Adding the entry to Kimi Code

The same helper can write the `safari-mcp` stdio entry into **Kimi Code's** MCP config,
`~/.kimi-code/mcp.json`. Kimi Code reads that file **at startup**, so start a new Kimi Code session
after the write; an already-running session does not pick the server up.

```sh
bash scripts/enable-safari-mcp.sh kimi            # config only: add the Kimi entry
bash scripts/enable-safari-mcp.sh enable --kimi   # enable Safari (plist + probe) and add the entry
bash scripts/enable-safari-mcp.sh kimi-remove     # remove the entry (config only)
bash scripts/enable-safari-mcp.sh disable --kimi  # restore the plist and remove the entry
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

## 2. The verified procedure

Verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1:

1. The user turns on **Settings ▸ Advanced ▸ Show features for web developers**.
2. The user turns on **Settings ▸ Developer ▸ Allow remote automation and external agents**
   (older builds label it "Allow remote automation"; Apple's documentation says "Allow remote
   automation and external agents").
3. `~/Library/WebDriver/com.apple.Safari.plist` is written with `AllowRemoteAutomation = true`. This
   **does** flip the Safari setting — it is the enable path, not merely a hint file.
4. Safari is quit fully with **Cmd+Q** and reopened.
5. The probe — `/usr/bin/safaridriver -p <port>`, `GET /status`, then `POST /session` with
   `{"capabilities":{"alwaysMatch":{"browserName":"safari"}}}` — returns a session id. Result:
   `probe: ENABLED (session C065A7D1-…)`.
6. `safaridriver --enable` was **not** required. Do not add it; it mutates the setting through Apple's
   authorisation path and asks for a password.

`GET /status` alone answers `ready` even when automation is off, so the `POST /session` handshake is
the discriminator, not the status endpoint.

## 3. The states

The helper prints five outcomes:

| Output | Exit | Meaning | What Anton-CU shows |
|---|---|---|---|
| `probe: ENABLED (session …)` | 0 | Safari created an automation session; the setting is on | `Enabled` |
| `probe: NOT ENABLED` | 1 | The response carried the literal `Allow remote automation` gate message | `Disabled` |
| `probe: TIMED OUT / UNKNOWN (HTTP 000, curl exit 28)` | 3 | The driver accepted the request; Safari did not complete the session | `Unknown` |
| `probe: UNKNOWN` | 3 | Any other answer that is not the gate message | `Unknown` |
| `probe: safaridriver did not start` | 2 | The driver never answered `GET /status` (port or binary problem) | `Unknown` |

The Dashboard adds the two bookends: `Not verified` (no check has run) and `Checking…` (probe in
flight, button disabled). A missing plist or a `false` key is **not** "off" — it renders
`Not verified`, because the key is also `--enable`'s authorisation cache and is not guaranteed to be
written by the setting.

## 4. Timeout handling

The failure signature:

```
requesting new automation session
The session timed out while connecting to a Safari instance
```

after roughly 30 s, with the HTTP layer reporting `000` and curl exiting `28`. That means Safari was
running but did not hand back an automation session — **not** that automation is disabled.

Fix, in order:

1. Quit Safari fully (**Cmd+Q**). Closing windows is not enough; check with `pgrep -x Safari`.
2. Reopen Safari.
3. `bash scripts/enable-safari-mcp.sh test` again.

If it still times out, check that no other WebDriver/Selenium client holds the single session slot,
and that the plist still reads `true` (`status`). Do not conclude "off" and do not run `--enable`
on the user's behalf. Report `Unknown` and let the user decide.

## 5. Disabling and restoring

```sh
bash scripts/enable-safari-mcp.sh disable
```

The helper restores the newest backup under `~/Library/Application Support/AntonCU/backups/`
(`com.apple.Safari.plist.<timestamp>.bak`); if there is no backup it removes `AllowRemoteAutomation`
from the plist. Either way, quit and reopen Safari once for the change to take effect in the running
process. Removing the key is not a guarantee that the setting is off — verify with a probe (`test`),
which reports `Disabled` only on the literal gate message.

## 6. Security

- The helper is user-run, writes only `~/Library/WebDriver/com.apple.Safari.plist`, and never uses
  `sudo`, never runs `safaridriver --enable`, and never reads Safari's container preferences.
- The probe talks only to its own `safaridriver` child on that child's local port, binds nothing, and
  sends no data anywhere.
- The automation window is isolated: no logged-in tabs, saved passwords or normal-session cookies.
- Anton-CU's own detection is the same shape: a plist hint plus a user-initiated `POST /session`, with
  the driver always terminated (`docs/ARCHITECTURE.md` RD-15).

## 7. Banned here, and why

| Never | Why |
|---|---|
| `safaridriver --enable` (by Anton-CU, the helper, or on the user's behalf) | it mutates the setting through Apple's authorisation path and asks for a password; the plist path is verified and reversible |
| `sudo` around `~/Library/WebDriver` | the directory is TCC-protected; escalation is a boundary violation, and the user's own shell can write it |
| Writing Safari's container preferences | TCC-gated; a private, unsupported mutation |
| Reading the plist as "off" evidence | the key missing/`false` is `Not verified`, never `Disabled` |
| Classifying a timeout as `Disabled` | a running Safari times out on the first session; the state is `Unknown` |
| Probing on a timer or in a loop | each probe can open an automation window and takes the single session slot |
| Running the probe while Selenium holds the session | one WebDriver session per machine; report `Unknown` |
| Leaving the driver process running | every path must terminate the child |

## 8. Gotchas

- **G-1 — the plist is `true`, but the probe is `NOT ENABLED`.** Safari was not relaunched. Fix: Cmd+Q,
  reopen, `test`.
- **G-2 — the probe times out at 30 s.** Safari is running and did not complete the session. Fix: §4.
  This is `Unknown`, not `Disabled`.
- **G-3 — `mkdir ~/Library/WebDriver` returns `EPERM`.** The process is not the user's shell. Fix: run
  the helper from a shell that can write there (Terminal with Full Disk Access); do not escalate.
- **G-4 — the checkbox is not where the docs say.** Safari 27.2 labels it **Allow remote automation and
  external agents**; older builds say **Allow remote automation**. The first gate is Settings ▸
  Advanced ▸ Show features for web developers.
- **G-5 — help text mentions `--enable`.** The helper's timeout hint mentions it as an alternative. That
  is not permission to run it, and Anton-CU never does.
- **G-6 — the probe reports `Unknown` while a Selenium run is active.** Expected: the single session
  slot is taken. Stop the other client, then `test`.
- **G-7 — a Safari update resets the checkbox.** Re-check Settings ▸ Developer after a major Safari
  update; the plist may or may not survive. Probe before claiming `Enabled`.

## 9. Per-change checklist

**Enabling Safari automation for a user or a dev machine**

- [ ] Both Safari settings are on, in order: web-developer features, then remote automation.
- [ ] The plist was written from the user's own shell, not an escalated one.
- [ ] Safari was quit fully (Cmd+Q) and reopened after the write.
- [ ] The probe reported `ENABLED` with a session id; the driver process is gone afterwards.
- [ ] If it timed out, it was reported `Unknown` — not "off" — and `--enable` was not run.

**Changing the detection contract**

- [ ] `Disabled` is reachable only from the literal `Allow remote automation` gate message.
- [ ] Timeout, spawn failure and every other answer map to `Unknown`.
- [ ] A missing plist or `false` key renders `Not verified`, never "off".
- [ ] No path runs `safaridriver --enable`, reads container preferences, or escalates.
- [ ] The single-session-slot and automation-window side effects are stated in the UI copy.

## 10. Keeping this file true

| When this changes | Update |
|---|---|
| Safari's setting label or pane location | Rule 2, §2, §8 G-4, `docs/KIMI-WEBBRIDGE-EXTENSION.md` §Safari (setup) |
| The enable path (plist vs `--enable`) | Rules 1, §1, §7, RD-15, `DESIGN.md` §6.4A, `R-120` |
| The probe states or their classification | §3, §4, `docs/UI-CONTRACT.md` §4.1, `RT113` |
| The helper's flags, ports or backup path | §1, §1.1, §5, `README.md` (repository layout) |
| The Kimi Code config path or entry shape | §1.1, `docs/KIMI-WEBBRIDGE-EXTENSION.md` §Safari (setup), `README.md` |
| Apple changes the WebDriver handshake or the TCC gate | §2, §4, §6, and `docs/runbooks/permissions-and-tcc.md` |
