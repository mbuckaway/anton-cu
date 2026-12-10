# Kimi WebBridge daemon (`kimi-webbridge`) — deep analysis

Companion to [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md). This is a
function-level reconstruction of the local Go daemon that the Kimi browser extension and local
agents talk to. It was produced with **REA 7.0.0 + Ghidra 12.2** (`inspect-go-binary` for the
build and dependency graph, `decompile-all` for the app packages) on the pinned binary:

| | |
|---|---|
| Binary | `kimi-webbridge-darwin-arm64` (v2.0.41) |
| SHA-256 | `c704a48a7da993ea2c14762edcbc207b89afe062fff6d055fe6fccf6210912f8` |
| Module | `dev.msh.team/harness/agent-extension` |
| Build | Go 1.24.11, `CGO_ENABLED=0`, `-s -w`, GitLab CI, VCS `bc2cb2fc2365` |

> The daemon is **proprietary**; there is no public source. The pseudocode referenced below lives
> in the local-only RE tree (`docs/re/pdg/daemon-re/<pkg>/functions/<addr>.c`) and is not
> published. Addresses are from the shipped v2.0.41 build.

---

## 1. What it is, in one paragraph

`kimi-webbridge` is a **loopback HTTP + WebSocket relay**. It listens on `127.0.0.1:10086`
(configurable), accepts exactly one browser-extension WebSocket at a time, and exposes a small
local JSON API (`/command`, `/status`, `/internal/*`, `/sites`, `/skills`, `/shutdown`). A local
agent or CLI posts `{"action":"<tool>","args":{…},"session":"…"}` to `/command`; the daemon
forwards it to the extension as a `tool_call` over the WebSocket, receives the `tool_result`,
and returns it to the caller. It also stores agent "trajectories" (recorded action logs) as
local ndjson files, self-updates from `cdn.kimi.com`, installs the bridge "skills" into local
agent tool directories, and sends its own analytics to `gator.volces.com`.

**It is not a cloud proxy.** In the tool-call path there is no upload of page content, tool
results, or trajectories. Its only outbound traffic is telemetry (`gator.volces.com`) and the
update check/download (`cdn.kimi.com`). See §9 for the verified audit.

---

## 2. Process model and CLI

One binary, a Cobra command tree (`internal/cli`):

| Command | Behaviour |
|---|---|
| `run` | run the server in the foreground |
| `start` / `stop` / `restart` | daemonize / signal / restart via pid file |
| `status` | query `GET /status` |
| `upgrade` | self-update (§8) |
| `install-skill` | install the bridge skill tarballs into agent dirs (§8.4) |
| `uninstall` | remove daemon state |
| `logs` | tail the daemon log |

- `daemon.Register` (`0x1003bc0a0`) builds the commands; `newRunCmd.func1` → `runServer`.
- `resolveBindAddr` (`0x1003bbf60`) resolves the listen address: `--addr` for this run only,
  otherwise `"addr"` from `~/.kimi-webbridge/config.json`; the default is `127.0.0.1:10086`.
  The help text warns that binding `0.0.0.0` exposes the daemon to the network.
- `lifecycle.Daemonize`, `WritePID`/`ReadPID`/`ProcessAlive`, `RotateLog`/`SizeAwareLogWriter`
  implement the pid file and log rotation.

`runServer` (`0x1003bd0c0`) is the startup path: it initializes telemetry, sends
`webbridge_daemon_start`, builds the server and hub, starts the heartbeat, kicks an async
update fetch, and calls `ListenAndServe`.

---

## 3. HTTP server and routes

`(*Server).handler` (`0x1003aa4a0`) builds a `net/http.ServeMux` and registers:

| Route | Methods | Guard | Handler | Purpose |
|---|---|---|---|---|
| `/command` | POST | `guardLocalOrigin` | `handleCommand` | local tool-call API |
| `/status` | GET | — | `handleStatus` | daemon/extension status |
| `/shutdown` | POST | `guardLocalOrigin` | `handleShutdown` | stop the daemon |
| `/internal/upgrade` | POST | `guardLocalOrigin` | `handleUpgrade` | trigger self-update |
| `/ws` | GET (upgrade) | `allowOrigin` (strict) | `handleWS` | extension WebSocket |
| `/sites` / `/skills` | GET | — | `handleSitesRoute` | site-knowledge catalog |
| `/internal/trajectory` | GET/POST | `guardLocalOrigin` | `handleTrajectory` | list / append trajectories |
| `/internal/trajectory/<id>` | GET/DELETE | `guardLocalOrigin` | `handleTrajectory` | read / delete a trajectory |
| `/internal/sidepanel-control` | GET/POST | `guardLocalOrigin` | `handleSidepanelControl` | push/queue side-panel controls |

`writeJSON` (`0x1003ad250`) serialises responses; errors use the shared
`protocol.CommandResponse`/`ErrorDetail` shape (`code`, `message`, optional `data`).

### 3.1 The origin guard is CSRF defence, not authentication

`guardLocalOrigin` (`0x1003ab2a0`, `allowlist.go:56`) reads `Origin` and `Sec-Fetch-Site`:

1. If an `Origin` header is present, it must pass `allowOrigin` (`0x1003a8b40`): the value must
   start with `chrome-extension://` (19 chars), have any trailing `/` trimmed, and its extension
   ID must be in a hard-coded allowlist (the shipped unpacked ID is
   `hinhmbbmelmmgiehkfmmkmfndadahmkk`).
2. If `Origin` is absent, the request is allowed **unless** `Sec-Fetch-Site` is `cross-site` or
   `same-site`.
3. On refusal the guard writes `200` with an empty body (non-`/ws` routes).

Consequence: a **local non-browser process** (curl, any user program) sends no `Origin` and no
`Sec-Fetch-Site`, so it is served. This stops DNS-rebinding/CSRF from a web page; it does **not**
authenticate local callers. `/ws` is stricter: `handleWS` calls `allowOrigin` directly and
returns `403 forbidden origin` unless the Origin is an allowlisted `chrome-extension://<id>`.

---

## 4. WebSocket protocol (`/ws`)

`handleWS` (`0x1003abdd0`, `server.go:215`): reads `Origin` → `allowOrigin` (403 if not
allowed) → reads `?client=<id>` → `sanitizeClientID` → `coder/websocket.Accept` →
`Hub.HandleConnection`.

`(*Hub).HandleConnection` (`0x1003b3d80`, `ws.go:169`):

- `context.WithCancel`.
- Takes the hub mutex. **Only one extension connection is allowed**; a second is closed with a
  close frame and logged (`[ws] refused extension … slot held by extension …`). The extension
  reports close code **4409** ("daemon already driven by another browser").
- Records the connection, timestamps, starts a ping loop (`pingLoop`), then loops:
  `wsjson.Read` → `markReceived` → `handleMessage`. A read error closes the session.

`(*Hub).handleMessage` (`0x1003b5410`, `ws.go:336`) dispatches inbound message `type`:

| Inbound type | Behaviour |
|---|---|
| `hello` | unmarshal `HelloPayload` (`extensionVersion`, `capabilities.tab_lifecycle`); store version + tab-lifecycle support; reply `hello_ack` with `{runtime_version:"v2.0.41", capabilities:{tab_lifecycle:1}}` |
| `ping` | reply `pong` |
| `pong` | ignore |
| `tool_result` | resolve the pending request keyed by `responseToRequestId`; hand the payload to the waiting caller |
| other | log and ignore |

Outbound from the daemon is `tool_call` (`{requestId, payload:{name, args}}`). So the wire
protocol is: `hello`/`hello_ack`, `ping`/`pong`, `tool_call` (daemon→extension),
`tool_result` (extension→daemon).

---

## 5. The local command API (`/command`)

`(*Server).handleCommand` (`0x1003ac310`, `server.go:281`):

1. **POST only** — anything else → `405` `method_not_allowed`.
2. `json.Decode` into `protocol.CommandRequest` (`action`/`tool`, `args`, `session`, …); parse
   errors → `400`.
3. Empty action → `400`.
4. Build telemetry params and emit **`webbridge_command_call`** (§7.3).
5. `Hub.CallTool(action, args, session)` — the relay (§5.1).
6. On error: map `no_extension_connected` to a distinct error code and respond; other errors
   → `500`.
7. On success: `json.Unmarshal` the extension result into `{error, data}`; for `save_as_pdf`
   and `screenshot`, run local post-processing (`postProcessSaveAsPdfTo` `0x1003a9100`,
   `postProcessScreenshotTo` `0x1003a97f0`, e.g. base64→file); respond `200` with `data`.

### 5.1 `Hub.CallTool` and `callToolInternal`

`(*Hub).CallTool` (`0x1003b5ec0`, `ws.go:441`):

- Parses the tab id (`tabIDArg`), waits for an extension connection (`awaitExtension`).
- Decodes `args` into `map[string]json.RawMessage`.
- Enforces per-tool requirements: `attach_tab` needs a `tabId`; `close_session` needs a `mode`;
  `mark_tab`/`finish_browser_work` need negotiated `tab_lifecycle`.
- Checks tab ownership via `SessionManager.GetAllTabs` (unless the tool is exempt), returning
  `stale window`/`no such tab` style errors.
- Injects session args (`injectSessionArgs`: `_session`, `_tabId`, `_workId`, `_readCursor…`),
  then `callToolInternal`.
- On a stale-tab error it removes the tab (`SessionManager.RemoveTab`) and, for `navigate` with
  `_session`, retries once. It records the resulting tab id (`captureTabID`) on success.

`(*Hub).callToolInternal` (`0x1003b79b0`, `ws.go:706`): generates a UUID request id, stores a
result channel in `pending`, writes the `tool_call` frame, then `select`s on the channel vs
`ctx.Done()`. Timeout/cancel deletes the pending entry and logs a late-result warning. **No
network hop and no persistence of the payload here** — the result goes straight back to the
HTTP caller.

---

## 6. Other endpoints

### 6.1 `/status` — `handleStatus` (`0x1003ab400`, `server.go:128`)

Returns a JSON map:

| Key | Value |
|---|---|
| `running` | `true` |
| `port` | port parsed from the listen address |
| `version` | `v2.0.41` |
| `extension_connected` | bool |
| `extension_id` | connected extension's id |
| `extension_version` | reported version |
| `uptime_seconds` | seconds since listen |
| `supports_tab_lifecycle` | bool |
| `skills` | `skillpaths.ScanInstalled()` |
| `skill_mismatch` | `computeSkillMismatch(...)` |
| `version_mismatch` | `computeVersionMismatch(...)` |
| `update_notice` | `update.NewNotice(...)` |

It also calls `RefreshLatestAsync()` so a status poll refreshes the cached update manifest.

### 6.2 `/internal/trajectory` — local action-log store

`handleTrajectory` (`0x1003b13a0`, `trajectory.go:299`) routes by path:
`/internal/trajectory` (list/append) and `/internal/trajectory/<id>` (get/delete), with a regex
check on the id.

- `postTrajectory` (`0x1003b1770`): decode `trajectoryPostRequest`, validate, call
  `trajectoryStore.Append`, respond `200 {ok:true, …}`.
- `listTrajectories` (`0x1003b1c40`): `trajectoryStore.List`, respond
  `{trajectories:[…]}`.
- `getTrajectory` (`0x1003b1ff0`): `trajectoryStore.Open(id)`, stream the file (`io.Copy`)
  with a `Content-Type` and `200`.
- `deleteTrajectory` (`0x1003b2430`): `trajectoryStore.Delete(id)`, respond `{ok, deleted}`.

`(*trajectoryStore).Append` (`0x1003b0260`, `trajectory.go:144`): under a mutex, find the max
sequence, open `filepath.Join(rootDir, "<name>.ndjson")` with `O_WRONLY|O_CREATE|O_APPEND`
(mode 0644), write a header line, then each compacted JSON line, and update the sidecar meta
(`writeMetaLocked`). `rootDir` (`0x1003afd50`) resolves once to
**`~/.kimi-webbridge/trajectories`**. Everything is local; nothing is uploaded.

### 6.3 `/internal/sidepanel-control` — side-panel control queue

`handleSidepanelControl` (`0x1003aeee0`, `sidepanel_control.go:102`), path prefix 27
(`/internal/sidepanel-control`):

- `GET` with no suffix → `sidepanelControlStore.TakeNext()` (poll the next queued control).
- `GET <id>` → `sidepanelControlStore.Take(id)`.
- `POST` → decode `sidepanelControlPostRequest` (requires non-empty action + payload). If the
  hub is connected, `Hub.PushDevControl` (5 s timeout) pushes it over the WebSocket and replies
  `{ok:true, status:"push"}`; otherwise `sidepanelControlStore.Set(...)` queues it and replies
  `{ok:true, status:"queued"}`.

So a local caller can drive the extension's side panel (open it, inject a turn) through this
queue. It is a control surface, gated only by the CSRF guard.

### 6.4 `/sites` and `/skills` — site-knowledge catalog

`handleSitesRoute` (`0x1003ad400`, `server.go:411`) serves the `sites.Store` (`sites.load`,
`sites.loadFile`): a catalog of known websites (`siteInfo{name, domain, description}` and
`SiteKnowledge` recipes). Path suffix empty → list; `?domain=…` → `sites.MatchDomain`;
`<name>` → match by name. Used by the browser agent to know how to operate specific sites.

### 6.5 `/internal/upgrade` and `/shutdown`

- `handleUpgrade` (`0x1003b2860`, `upgrade.go:23`): POST only; validates the requested target
  and spawns a detached upgrade process; replies `202 {ok:true}` when started, `500` on error.
- `handleShutdown` (`0x1003abb50`): stops the server.

---

## 7. Telemetry — what the daemon itself sends

### 7.1 Transport and identity

`telemetry.Init` → `Init.func1` configures the Volcengine **DataRangers** SDK in `http` mode:

- Endpoint: **`https://gator.volces.com`**
- App id: **`20013735`** (confirms `0x13162a7` in `Track`)
- App key: a 64-byte constant (not reproduced here)
- Platform defaults (`mcs.tobsnssdk.com`, `mcs.ctobsnssdk.com`) are linked but not selected.

`LoadOrCreateDeviceID` (`0x1003a7790`, `identity.go:25`): reads
`~/.kimi-webbridge/identity.json` (`{device_id}`); if missing/invalid it creates an `rs/xid`
(20 chars), writes it, and returns it. This id is passed to every event. There is **no
config switch or env var to opt out**.

`Track` (`0x1003a79d0`, `telemetry.go:58`): if telemetry is enabled, builds
`datarangers_sdk.EventV3{Event, LocalTimeMs, Params}` and calls
`SendEventInfo(..., appID=20013735, deviceID, event, 0)`. It sends **only** the event name,
params, and timestamp — the SDK adds the standard device envelope. No page content is involved
here; the params are whatever the caller supplies.

### 7.2 Events

| Event | When | Params |
|---|---|---|
| `webbridge_daemon_start` | daemon start (`runServer`) | `daemon_version`, `os`, `arch`, `extension_connected` |
| `webbridge_daemon_alive` | immediately, then every **3600 s** (`runDaemonHeartbeat` `0x1003bd610`) | same |
| `webbridge_command_call` | every `/command` | `tool`, `session`, `os`, `arch`, `extension_connected`, `extension_version`, and **`host`** (lower-cased hostname) when the tool is `navigate` |

`navigateHost` (`0x1003ac100`, `server.go:254`) only returns a value for action `navigate`: it
parses the `url`, requires scheme `http`/`https`, strips the port, and lower-cases the host.
`extensionTelemetryParams` (`0x1003b3950`) supplies `{extension_connected, extension_version}`.

So the one privacy-sensitive field in the daemon's telemetry is the **hostname you navigate
to** — not the full URL, path, query, page content, or tool arguments.

### 7.3 The exfiltration question, answered

The daemon's complete outbound surface, from the decompiled call sites:

- `https://gator.volces.com` — the three telemetry events above.
- `https://cdn.kimi.com/webbridge/latest/version.json` — update manifest (`doFetch` `0x1003b27d0`
  → `update.fetchURL` `0x10029cef0`, GET, 3 s timeout, ≤256 KiB, JSON).
- `https://cdn.kimi.com/webbridge/v<ver>/releases/kimi-webbridge-<platform>` — the update binary
  (`downloadVerified` `0x1003c0310`, GET, 60 s timeout, SHA-256 verified).
- `https://cdn.kimi.com/…/skills/kimi-webbridge*.tar.gz` — skill tarballs (§8.4).

`agent-gw.kimi.com` is **not** in the daemon (it is the extension's side-panel path). There is
**no** code that posts tool results, page text, DOM, screenshots, cookies, or trajectories to any
remote endpoint. Tool results are returned to the local caller; trajectories are written to
`~/.kimi-webbridge/trajectories`. This is the definitive answer to "does the daemon exfiltrate
what the extension reads?" — **no, not beyond the `navigate` hostname in telemetry.**

---

## 8. Self-update and skills

### 8.1 Manifest and version compare

`update.fetchURL` parses `update.Manifest` (`version`, `binaries[platform]{url,sha256}`), as seen
in the real `https://cdn.kimi.com/webbridge/latest/version.json`. `update.FetchVersion`,
`IsNewer`, `SameVersion`, `NormalizeTag`, `MajorMinorMatch` compare versions.

### 8.2 `runUpgrade` (`0x1003bf390`, `upgrade.go:98`)

Validate target → fetch/derive the manifest → decide (`decideUpgradeTarget`) → if current,
`refreshInstalledSkills` and stop; otherwise select the platform binary from `binaries`, resolve
the executable path, `downloadVerified` (SHA-256 checked), stop the running daemon
(`exec.Command(bin, "stop")`), `swapBinary`, start the new daemon (`exec.Command(newBin,
"start")`), and `refreshInstalledSkills`. `spawnDetachedUpgrade` lets `/internal/upgrade` trigger
this out-of-process.

### 8.3 Trust boundary

Integrity is a SHA-256 taken from the manifest fetched from the **same** `cdn.kimi.com` origin.
There is no independent signature check, so a CDN/manifest compromise yields code execution.

### 8.4 Skill installation

`installSkillTo` (`0x1003bb240`) extracts the skill tarball and copies it into detected agent
directories via `skillpaths` (`0x1002a4630`–`0x1002a5840`): Claude Code, Codex, Kimi, OpenClaw,
and Hermes skill dirs (`~/.claude`, `~/.codex`, `~/.kimi-code`, `~/.openclaw`, `~/.hermes`
family). `refreshInstalledSkills` (`0x1003be470`) re-installs/updates them after an upgrade.

---

## 9. Local storage layout

`~/.kimi-webbridge/` (root from `lifecycle.Root` `0x10029c410`):

| Path | Contents |
|---|---|
| `config.json` | `{ "addr": "127.0.0.1:10086" }` |
| `identity.json` | `{ "device_id": "<xid>" }` (mode 0600) — telemetry device id |
| `daemon.pid`, `daemon.log`, `upgrade.log`, `version.json` | process/log/version state |
| `bin/kimi-webbridge` | the installed daemon binary |
| `trajectories/` | `<name>.ndjson` + `.meta.json` action logs |
| `extension/` (when the app installs it) | unpacked browser extension |

There is no SQLite; `database/sql/driver` appears only as a Go stdlib path.

---

## 10. Security findings (daemon-specific)

1. **The local control plane is unauthenticated.** Origin/`Sec-Fetch-Site` are CSRF defences;
   any local process (no Origin) can call `/command`, `/internal/trajectory`,
   `/internal/sidepanel-control`, `/internal/upgrade`, and `/shutdown`. The WebSocket is stricter
   (allowlisted `chrome-extension://` Origin), but `/command` is not.
2. **`0.0.0.0` binding exposes full browser control to the LAN** to any client without a
   browser Origin. The CLI explicitly warns about this.
3. **The relay is thin; the extension is powerful.** Whoever reaches `/command` inherits the
   extension's `debugger`/`<all_urls>` capability surface (read pages, screenshots, network
   bodies, `evaluate`, `cdp`).
4. **`/internal/upgrade` is a supply-chain lever reachable from the local API**, and the update
   trusts a SHA-256 from the same CDN.
5. **Telemetry is default-on with a stable xid**, no opt-out; `webbridge_command_call` leaks the
   `session` string and the navigated **hostname**.
6. **Skill installers write into other agents' directories** (`~/.claude`, `~/.codex`,
   `~/.kimi-code`, `~/.openclaw`, `~/.hermes`), which is a cross-tool persistence surface.

---

## 11. Evidence map

| Claim | Evidence (address) |
|---|---|
| Routes / guard wiring | `(*Server).handler` `0x1003aa4a0` |
| Origin guard | `handler.guardLocalOrigin.func1` `0x1003ab2a0`; `allowOrigin` `0x1003a8b40` |
| `/command` | `handleCommand` `0x1003ac310` |
| `/status` | `handleStatus` `0x1003ab400` |
| `/ws` + handshake | `handleWS` `0x1003abdd0`; `HandleConnection` `0x1003b3d80`; `handleMessage` `0x1003b5410` |
| Tool relay | `CallTool` `0x1003b5ec0`; `callToolInternal` `0x1003b79b0` |
| Navigate host | `navigateHost` `0x1003ac100` |
| Extension telemetry params | `extensionTelemetryParams` `0x1003b3950` |
| Trajectories | `handleTrajectory` `0x1003b13a0`; `Append` `0x1003b0260`; `rootDir` `0x1003afd50` |
| Side-panel control | `handleSidepanelControl` `0x1003aeee0` |
| Upgrade | `handleUpgrade` `0x1003b2860`; `runUpgrade` `0x1003bf390`; `downloadVerified` `0x1003c0310` |
| Telemetry | `Track` `0x1003a79d0`; `LoadOrCreateDeviceID` `0x1003a7790`; `Init.func1` `0x1003a7c40` |
| Update fetch | `doFetch` `0x1003b27d0`; `update.fetchURL` `0x10029cef0` |
| Heartbeat | `runDaemonHeartbeat` `0x1003bd610` |
| Sites catalog | `handleSitesRoute` `0x1003ad400` |
| Skills | `installSkillTo` `0x1003bb240`; `skillpaths.*` `0x1002a4630`+ |

---

## 12. Gaps

- Only the `darwin-arm64` build was decompiled; Windows/Linux builds and platform-specific
  skill tarballs were not inspected.
- `/internal/upgrade`, `/internal/trajectory`, and `/internal/sidepanel-control` handlers were
  traced at the routing/behaviour level; the deepest helper closures (e.g. the detached-upgrade
  child, `sidepanelControlStore` internals) were not individually decompiled.
- The daemon was **not executed**; the DataRangers envelope beyond `device_id` + explicit
  params, retry/flush cadence, and server-side correlation are unobserved.
- The 64-byte DataRangers app key was recovered but not reproduced here.
