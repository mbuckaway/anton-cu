# Kimi WebBridge daemon — design and flow

Companion to [`KIMI-WEBBRIDGE-EXTENSION.md`](KIMI-WEBBRIDGE-EXTENSION.md). This document
explains **what the `kimi-webbridge` daemon does and how it is put together** — the actors,
the trust boundaries, the main flows, the data it keeps, and what leaves the machine. It
deliberately stays at the design level: no addresses, no decompiled listing. The behaviour was
reconstructed by static analysis of the shipped daemon (v2.0.41, Go, proprietary); the goal here
is to make the design reproducible, not to mirror the binary.

> **Scope.** This document describes the **original Kimi system only** — the shipped
> `kimi-webbridge` daemon, its CDN update path and its telemetry. Anton-cu **excludes** the
> browser bridge entirely (RD-10): there is no daemon, no extension, no installer and no relay.
> Only the `Browser bridge` panel route is in scope, as a presentation-only seam; see
> [`ANTON-CU-DESIGN-AND-FLOW.md`](ANTON-CU-DESIGN-AND-FLOW.md) §10.

---

## 1. Role in the system

The daemon is the **bridge between local agents and the user's browser**. It is a small
loopback service; it owns no AI logic and renders no UI. Its jobs are:

1. **Relay tool calls.** Accept a tool request from a local agent/CLI, hand it to the browser
   extension, and return the result.
2. **Hold session state.** Which tabs the current agent session owns, the current tab, pending
   requests, and a side-panel control queue.
3. **Store trajectories.** Persist recorded agent action logs locally.
4. **Keep itself current.** Check for and apply daemon updates, and install the "bridge skills"
   that teach local agents how to use the bridge.
5. **Report status** to the app/CLI.

It is **not** a cloud proxy: in the tool-call path nothing is forwarded to Kimi's servers.

### Actors

```
 local agent / CLI ──HTTP /command──▶  kimi-webbridge  ──WS tool_call──▶  browser extension ──CDP──▶ browser
 (Kimi Work, Codex, …)                    daemon          ◀─tool_result──
                                            │
                                            ├── state:  ~/.kimi-webbridge/  (config, identity, trajectories, logs)
                                            ├── telemetry ──▶ gator.volces.com     (metadata only)
                                            └── updates   ──▶ cdn.kimi.com         (manifest, binary, skills)

 side-panel agent:  browser extension ──HTTPS──▶ agent-gw.kimi.com   (LLM/agent — not the daemon)
```

Two independent "brains" share the extension: the **local agent** (drives `/command` through
the daemon) and the **side panel** (talks directly to `agent-gw.kimi.com`). The daemon only
serves the first.

### Why it exists

The browser extension can drive a browser (via the DevTools protocol) but cannot, by itself, be
called by an arbitrary local program. The daemon gives local tools a stable local HTTP/WebSocket
contract, and gives the extension a single, supervised controller. It also centralises session
and tab bookkeeping that the stateless extension would otherwise have to duplicate.

---

## 2. Trust boundaries

| Boundary | Mechanism | What it actually provides |
|---|---|---|
| Local process → daemon | none (only a browser-origin check) | **Weak by design.** Any local process can call the API. |
| Web page → daemon | `Origin` / `Sec-Fetch-Site` check | Stops cross-site request forgery and DNS rebinding from a browser page. |
| Extension → daemon (`/ws`) | `chrome-extension://<id>` origin allowlist | Identifies that the caller is *a* Chrome extension origin, not that it is the genuine one. |
| Daemon → extension | single supervised connection | One controller at a time; not authentication. |
| Update | SHA-256 listed in a manifest from the same CDN | Integrity, not independent authenticity. |
| Telemetry | fixed app key | Identifies the app, not the user. |

The key design assumption is **"localhost is trusted"**. The origin check is there to keep web
pages out, not to authenticate local programs. This is the central security property of the
daemon and the reason the threat model matters (see §9).

---

## 3. Process model and lifecycle

One binary with subcommands: `run` (foreground), `start`/`stop`/`restart` (daemonize/signal),
`status`, `upgrade`, `install-skill`, `uninstall`, `logs`. The daemon can also be started by the
KimiCU app or by another local agent.

**Startup sequence**

1. Load config (`~/.kimi-webbridge/config.json`); the only meaningful key is the listen
   address. A per-run `--addr` overrides it without persisting.
2. Resolve the bind address; default `127.0.0.1:10086`. Binding a non-loopback address is
   possible but exposed to the network.
3. Initialise telemetry and send the "daemon started" event.
4. Build the server and the connection hub; start the **heartbeat** (one "alive" event per hour).
5. Kick an **asynchronous update check**.
6. Serve.

**Shutdown** removes the pid file and stops the listener; `/shutdown` (or `stop`) drives it.

---

## 4. The extension channel

The daemon exposes one WebSocket endpoint for the extension. Design choices:

- **One connection at a time.** A second extension connection is refused with a "daemon already
  driven by another browser" close; this is a *single-driver* lock, not a capacity limit.
- **Handshake.** The extension announces itself with its version and capabilities (notably
  whether it supports tab lifecycle events); the daemon acknowledges with the daemon version and
  the capabilities it will use.
- **Keepalive.** Ping/pong frames keep the link alive and let both sides detect a dead peer.
- **Message model.** The daemon sends `tool_call` (a request id plus a tool name and arguments);
  the extension replies `tool_result` (same request id plus data or an error). This is a simple
  request/response RPC over the socket, with the daemon as the broker.
- **Origin rule.** The WebSocket requires a `chrome-extension://` origin that is on an allowlist
  — stricter than the HTTP API, because the extension is the only legitimate WebSocket client.

The extension is the powerful half: it holds the browser debugging session and the page access.
The daemon never interprets page content; it moves opaque JSON.

---

## 5. The local command API

`/command` is the contract local agents use. A request is `{action/tool, args, session}`; a
response is `{ok, data}` or `{ok:false, error}`.

**Flow of a tool call**

```
agent ──POST /command {tool,args,session}──▶ daemon
  1. method/route check (POST only)
  2. decode + validate the request (missing/unknown tool → error)
  3. emit one telemetry event (tool, session, os/arch, extension state; + hostname for navigate)
  4. wait for an extension connection, if needed
  5. resolve the target tab and check the session owns it
  6. inject session bookkeeping into the args
  7. send tool_call over the WebSocket, await tool_result (with a deadline)
  8. post-process special results (screenshot / save-as-PDF payloads)
  9. reply to the agent
```

Design notes:

- **Session ownership.** The daemon tracks which tabs belong to the current agent session and
  refuses to act on tabs it does not own. This prevents one agent session from silently operating
  another's tabs.
- **Tab lifecycle is negotiated.** Some tools (`mark tab`, `finish work`, `close session`) only
  work if the extension advertised tab-lifecycle support.
- **Deadlines and cancellation.** Each call has a deadline; if the extension is slow or gone, the
  pending request is abandoned and the caller gets an error rather than hanging.
- **Stale tabs.** If a tab disappeared under the agent, the daemon reports a stale-tab error and
  drops it from the session (retrying once for `navigate`).
- **Opaque payloads.** The daemon does not inspect or transform DOM/screenshot content; it
  relays it.

The daemon also accepts a small number of internal post-processing paths used by the app/CLI
(e.g. writing a screenshot or PDF to a path), but these are local conveniences, not browser
actions.

---

## 6. Other local endpoints

### Status

A read-only summary used by the app and `status`: whether the daemon is running, the listen
port, the daemon version, whether an extension is connected and its version, uptime, whether tab
lifecycle is supported, the installed skills and any version/skill mismatch, and any pending
update notice. A status poll also refreshes the cached update manifest.

### Trajectories (local action logs)

A "trajectory" is a recorded sequence of agent actions. Design:

- The agent **posts** a trajectory; the daemon appends it to a local newline-delimited JSON file
  under the state directory, with a small sidecar of metadata (sequence, size).
- The agent can **list**, **read**, and **delete** trajectories through the same endpoint.
- Everything is local. Trajectories are never uploaded by the daemon.

This is the daemon's only persistence of agent activity, and it is explicitly local.

### Side-panel control

A small command queue for the extension's side panel. A local caller can **enqueue** a control
(open the panel, inject a turn) and the extension **takes** it; if the extension is connected the
daemon pushes immediately, otherwise it queues for the next poll. This lets local agents drive
the side panel without a separate channel.

### Update trigger and shutdown

`/internal/upgrade` asks the daemon to update itself (see §8); `/shutdown` stops it. Both are
local administrative actions.

### Site knowledge (`/sites`, `/skills`)

A catalog of known websites and "recipes" (how to operate a given site). The extension/agent
queries it by name or by domain. It is static reference data, not user data.

---

## 7. State and storage

All state lives under `~/.kimi-webbridge/`:

| Item | Purpose |
|---|---|
| config | listen address |
| identity | the daemon's pseudonymous telemetry id |
| pid / logs / version | process and update bookkeeping |
| binary | the installed daemon |
| trajectories | local action logs |
| extension (when present) | the unpacked browser extension the app installs |

Nothing here is synced or uploaded. There is no database server; trajectories are plain files.

---

## 8. Update and skill distribution

The daemon updates itself from a version manifest on the CDN:

1. Fetch the manifest (version + per-platform binary URLs and hashes).
2. Compare with the running version.
3. If newer, download the platform binary and **verify its SHA-256** against the manifest.
4. Stop the running daemon, swap the binary atomically, start the new one.
5. Refresh the installed "bridge skills".

`/internal/upgrade` can trigger this out-of-process. The trust model is "the CDN and its manifest
are trusted"; there is no second, independent signature check.

**Skills** are small bundles that teach local agents how to drive the bridge. On install/upgrade
the daemon copies them into the skill directories of the agents it detects (Claude Code, Codex,
Kimi, OpenClaw, Hermes). This is convenient but is also a cross-tool write surface.

---

## 9. Telemetry and outbound traffic

### What the daemon sends

The daemon has its own analytics pipeline, independent of both the macOS app and the extension:

- **Transport:** HTTPS to a Volcengine/DataRangers collector (`gator.volces.com`), with a fixed
  app id and app key.
- **Identity:** a persistent random id in `identity.json`, plus the app/platform envelope.
- **Events:** daemon started; daemon alive (hourly); and one event per `/command`.
- **Per-command fields:** tool name, session string, OS/arch, whether an extension is connected,
  its version, and — for `navigate` only — the **destined hostname** (lower-cased, port removed).
- **No opt-out** exists in the daemon.

Crucially, the per-command event carries **metadata only**: no page text, DOM, screenshot, tool
arguments, tool result, file content, or full URL. The one content-adjacent field is the
navigated hostname.

### Complete outbound surface

| Destination | Purpose | Data |
|---|---|---|
| `gator.volces.com` | analytics | the events above |
| `cdn.kimi.com` | update manifest / binary / skills | version, platform, downloaded artifact |

There is no third destination, and no code path that uploads tool results or trajectories. The
extension's own agent traffic to `agent-gw.kimi.com` is a separate path and does **not** flow
through the daemon.

### Privacy verdict

The daemon is not the exfiltration point. It collects pseudonymous usage metadata (including the
sites you navigate to) with no opt-out, but it does not ship what the browser actually reads.
The heavier data path is the extension's side panel → `agent-gw.kimi.com`, and the extension's
telemetry; those are documented in the extension write-up.

---

## 10. Flow walkthroughs

**A tool call.** Agent posts to `/command` → daemon validates, logs one metadata event, waits
for the extension, checks session/tab ownership, sends `tool_call`, awaits `tool_result`,
post-processes special payloads, returns JSON. The extension executes via the browser debugging
protocol; the daemon stays content-blind.

**Recording a trajectory.** Agent posts a trajectory → daemon appends to a local ndjson file and
updates metadata → later list/read/delete via the same endpoint. Nothing leaves the machine.

**Driving the side panel.** Local caller posts a control → daemon pushes it to the extension if
connected, else queues it → extension takes it on its next poll.

**Checking for updates.** Startup (and status polls) fetch the CDN manifest asynchronously;
`upgrade` downloads, verifies the hash, swaps the binary, restarts, and refreshes skills.

**Status poll.** App/CLI asks `/status` → daemon reports liveness, versions, connection,
skills/mismatch, and any update notice.

---

## 11. Design observations

- **Good separation.** The daemon is a thin, content-blind broker; the capability lives in the
  extension. That is a clean split and easy to reimplement in another language.
- **Localhost-as-trust is the weak point.** The API has no authentication; the origin check only
  stops web pages. A local process (or a non-loopback bind) gets full browser control.
- **Single-driver is deliberate.** One extension connection avoids two agents fighting over the
  browser, at the cost of a hard "already driven" failure when a second one connects.
- **Cloud-assisted but not cloud-proxied.** Telemetry and updates are cloud-dependent; the
  actual browser work is local. A reimplementation can drop telemetry entirely and keep the
  relay/update mechanics.
- **Upgrade is the supply-chain surface.** Same-origin manifest + hash is the entire trust chain.
- **Trajectories are a local audit log.** Useful for replay/debugging; privacy-sensitive only if
  the machine is shared.

---

## 12. How this was reconstructed

Static reverse engineering of the shipped Go daemon (v2.0.41) with REA 7.0.0 and Ghidra 12.2:
build/dependency inspection, then decompilation of the daemon's packages to recover the route
table, handshake, relay, storage, telemetry, and update flows. No source was available and none
is reproduced here; this document describes behaviour, not implementation.
