# Kimi browser extension (WebBridge) — how it works

Status: reverse-engineered from KimiCU 0.7.6 and the shipped **Kimi** browser extension
v2.0.41 (formerly "WebBridge"). Companion to
[`KIMICU-HOW-IT-WORKS.md`](KIMICU-HOW-IT-WORKS.md) and the telemetry docs in
[`../telemetry/`](../telemetry/).

> **Scope.** This document describes the **original Kimi system only** — the shipped extension,
> its store/CDN distribution and its telemetry. Anton-CU **excludes** the browser bridge entirely
> (RD-10): there is no extension, no bridge daemon, no installer and no relay. Only the
> `Browser bridge` panel route is in scope, as a presentation-only seam; see
> [`ANTON-CU-DESIGN-AND-FLOW.md`](ANTON-CU-DESIGN-AND-FLOW.md) §10.

> **Supersession note (2026-12-31).** This document is a historical analysis of the original Kimi
> WebBridge browser extension. Where §2 "Safari (setup)" below described an earlier Anton-CU Safari
> automation write — `mcp.safari.enable`, the `~/Library/WebDriver/com.apple.Safari.plist` write
> under Full Disk Access, and the FDA probe — **that path is superseded and removed**. Anton-CU
> Safari automation is now a **zero-Full-Disk-Access manual enable**: the user turns on Safari ▸
> Settings ▸ Advanced ▸ Show features for web developers and Safari ▸ Settings ▸ Developer ▸ Allow
> remote automation and external agents and quits/reopens Safari; the UI offers an optional
> copy-only `/usr/bin/safaridriver --enable` command (Anton-CU never opens Terminal, runs `--enable`,
> uses `sudo`, or asks for credentials); Anton-CU never reads or writes the WebDriver plist and
> `mcp.safari.check` is a FDA-free probe. See `docs/ARCHITECTURE.md` RD-15/RD-16,
> `docs/REQUIREMENTS.md` `R-77`/`R-119`–`R-121`, and `docs/runbooks/safari-automation.md`.

The original app is not alone: it **installs and drives a browser extension** so an AI agent
can control the user's browser. This document covers that whole subsystem — the app-side
installer, the extension, the local Go daemon they talk to, and what leaves the machine.

> The extension and daemon are **proprietary and closed-source** (see §11). The findings
> below come from static analysis of the published bundles plus decompilation of the app and
> daemon, not from vendor source.

---

## 1. TL;DR

- **Three moving parts**: a macOS **installer** inside KimiCU, a Go **daemon**
  `kimi-webbridge` on `127.0.0.1:10086`, and the **Kimi** Chrome/Edge extension (MV3).
- The installer drives Chrome/Edge through the app's own accessibility tooling to either
  click **"Add to Chrome/Edge"** on the store page or load an unpacked copy from
  `~/.kimi-webbridge/extension`.
- The extension runs on **every page** (`<all_urls>`), requests **`debugger`** (full Chrome
  DevTools Protocol), and can read pages, screenshots, network bodies, cookies, and run
  arbitrary JS — by design, because that is the product.
- The extension and the daemon **both phone home to `gator.volces.com`** (Volcano Engine /
  ByteDance) with persistent, pseudonymous device IDs and no opt-out. The daemon also sends
  the **hostname being navigated** on every `navigate` command.
- The extension's own agent traffic goes to `agent-gw.kimi.com` and, by default, includes
  selected page text, ~800 chars of surrounding context, tab titles/URLs, attachments, and
  conversation history.
- **No source is public.** The only first-party public code is the *client-side* integration
  in `MoonshotAI/kimi-code` (MIT); the extension and daemon are built artifacts only.

---

## 2. Components

| Component | What it is | Location |
|---|---|---|
| `BrowserExtensionInstaller` (Swift) | installs/enables/pins the extension and verifies the connection | KimiCU app binary |
| `WebBridgeInstaller` (Swift) | bootstraps/starts/upgrades the daemon from the app bundle | KimiCU app binary |
| `kimi-webbridge` (Go) | local HTTP+WebSocket relay the extension and agents talk to | `~/.kimi-webbridge/bin/kimi-webbridge`, listens `127.0.0.1:10086` |
| **Kimi** extension (MV3) | page agent: reads/automates pages, side panel, telemetry | Chrome Web Store / Edge Add-ons; unpacked copy in `~/.kimi-webbridge/extension` |

Browsers supported: **Chrome** (`com.google.Chrome`) and **Edge** (`com.microsoft.edgemac`)
only. (Brave/Vivaldi/Opera/Chromium/Arc bundle IDs exist as dead strings in the binary; the
shipped `Browser` enum has two cases.)

### Safari (setup)

Safari is not a third Kimi extension install. Safari 27+ is supported by **Apple's Safari MCP
server**, which ships with Safari. Anton-CU does **not** wrap, proxy, or bundle it: the mockup's
Safari card on the `04-browser-bridge` route ("Safari — Setup required") is a display-only
pointer, not an installer.

Enable it in Safari — four steps, verified 2026-12-12 on Safari 27.2.1 / macOS 27.2.1:

1. **Settings ▸ Advanced** — turn on **Show features for web developers**.
2. **Settings ▸ Developer** — turn on **Allow remote automation and external agents** (older builds
   label it "Allow remote automation"; Apple's docs use the longer name).
3. Point the MCP client at **`/usr/bin/safaridriver --mcp`**, e.g.
   `claude mcp add safari-mcp -- /usr/bin/safaridriver --mcp`.
4. **Quit Safari fully (Cmd+Q) and reopen it once** after enabling. The setting takes effect for a
   fresh Safari process; a running Safari can accept the WebDriver request and then time out after
   ~30 s, which reads as "not enabled" when it is only stale.

Optional fallback: if Safari's checkbox does not stick, the user pastes
`/usr/bin/safaridriver --enable` into Terminal and enters their administrator password. Anton-CU
provides that command as a copy-only control (`copy-safaridriver-enable`) in the Safari setup dialog
and the Browser bridge Safari card; it never opens Terminal, never runs `--enable`, never uses
`sudo`, and never asks for or stores credentials.

**Superseded history (2026-12-12 → 2026-12-31).** An earlier Anton-CU design performed the write
itself through the service (`mcp.safari.enable`) by writing `AllowRemoteAutomation = true` into
`~/Library/WebDriver/com.apple.Safari.plist` under Full Disk Access. That path is removed: `mcp.safari.enable`,
the FDA probe, the plist backup/rollback and the `webdriver_plist_denied` / `safari_restart_required`
error codes no longer exist, and Anton-CU never reads or writes the WebDriver plist. Safari automation
now needs no TCC permission and no Full Disk Access (RD-16). The user-run helper
`scripts/enable-safari-mcp.sh` remains: it explains the Safari Settings path, `test` probes via an
explicit port, `status` reads no plist and explains the probe authority, `enable` explains Safari
Settings and in an interactive Terminal can run `/usr/bin/safaridriver --enable` inheriting the TTY
so the password prompt stays in the user's terminal. No Full Disk Access is required and nothing
escalates.
Full procedure: `docs/runbooks/safari-automation.md`.

To register that server with **Kimi Code**, the same helper writes the entry into
`~/.kimi-code/mcp.json`:

```sh
bash scripts/enable-safari-mcp.sh kimi            # config only: add mcpServers["safari-mcp"]
bash scripts/enable-safari-mcp.sh enable --kimi   # enable Safari (Settings guidance + probe) and add the entry in one pass
```

`kimi-remove` (or `disable --kimi`) takes it back out. The helper merges
`{"command": "/usr/bin/safaridriver", "args": ["--mcp"]}` into `mcpServers`, preserves other
servers, backs the file up and refuses to overwrite a conflicting `safari-mcp` entry. Kimi Code
reads `~/.kimi-code/mcp.json` at startup, so start a new session after the write.

Caveat: `safaridriver` runs in an **isolated automation window**. It does not access the user's
logged-in tabs, saved passwords, or normal-session cookies. It takes the machine's single WebDriver
session slot, so do not probe while a Selenium/WebDriver session is active.

Anton-CU can pre-configure the agents it detects: the Dashboard's **Use Safari MCP** toggle (off by
default) writes a `safari-mcp` stdio entry (`/usr/bin/safaridriver --mcp`) into the user-scope config
of Claude Code (its CLI), Codex (`~/.codex/config.toml`), Gemini (`~/.gemini/settings.json`) and Kimi
Code (`$KIMI_CODE_HOME/mcp.json` or `~/.kimi-code/mcp.json`, plain JSON, no `type`). It classifies an
existing entry as absent / equivalent / conflict, never overwrites a user's entry, and journals, backs
up, reads back and rolls back every write (RD-15; Q12). The toggle configures agent entries only: it
does not enable Safari automation and writes no Safari setting (RD-16). When automation is not
enabled it opens the **Enable Safari automation** setup dialog (3-step Safari Settings instructions,
Open Safari Settings, the optional copy-only `/usr/bin/safaridriver --enable` command, Close, and
"I've enabled it", which opens the Restart-Safari dialog). Anton-CU never runs `safaridriver --enable`
and does **not** wrap, spawn, proxy or bundle Apple's Safari MCP server.

Anton-CU also reports whether that setting is on. The Dashboard's **Safari automation** line runs a
short, FDA-free `safaridriver` probe (`GET /status` then `POST /session`) on the user's **Check status**
and reports `Disabled`, `Enabled` or `Unknown` (default `Not verified`). A timeout (a running Safari can
stall ~30 s after accepting the request) is `Unknown`, never `Disabled`; the probe never reads the
WebDriver plist. After setup the panel asks the user to restart Safari and does not probe until it
has; it never runs `safaridriver --enable` (`R-77`, `R-119`–`R-121`; `docs/ARCHITECTURE.md` RD-15,
RD-16).

---

## 3. Install flow (app side)

Three entry points:

| Trigger | Address | Path |
|---|---|---|
| `kimi-cu install-extension [--browser chrome\|edge] [--route store\|offline]` | `BrowserExtensionInstallerCLI.run` `0x1004f7500` | CLI |
| `kimi-cu install` | `InstallCmd.install` `0x1004c0290` | install daemon + extension |
| Control Panel "browser use" row | `ControlPanelModel.installBrowserExtension` `0x100494324` | GUI |

Flow (`BrowserExtensionInstaller.install` `0x1004eb318` → `installOrchestrated` `0x1005005a0`):

1. Check `currentStatus()` first. If the extension is already installed **and connected**
   (unless `KIMI_CU_EXT_SKIP_CONNECTED`), log the localised installed-and-connected message
   (English meaning: "Installed and connected: v…") and stop.
2. If the requested browser isn't installed, log the localised browser-not-installed message
   (English meaning: "…please install this browser first") and stop.
3. **Route decision** — `.store` forces the store; `.auto` prefers offline if a valid package
   can be prepared, otherwise the store.

### 3.1 Store route (`installFromStore` `0x1004eee0c`)

1. Open the listing:
   - `https://chromewebstore.google.com/detail/kimi/` + Chrome ID
   - `https://microsoftedge.microsoft.com/addons/detail/kimi/` + Edge ID
2. Poll the page's accessibility tree (60 × 500 ms) for the install button
   (the localised "Add to Chrome" / `Add to Chrome™` and "Add to Microsoft Edge" labels).
3. Click it, then `confirmStoreInstall` (`0x1004ecbbc`) waits for the browser modal
   the localised "Add extension" confirmation button and clicks it.
4. Verify the connection (§3.4). This is the route that gets **automatic store updates**.

### 3.2 Offline route (`installOffline` `0x1004ef41c`)

The app drops a pre-downloaded unpacked extension in
`~/.kimi-webbridge/extension` and drives `chrome://extensions` / `edge://extensions`:

1. Open `chrome://extensions` (`edge://extensions`), wait 1.8 s.
2. Enable **Developer mode** (the localised label / `Developer mode`).
3. Click **Load unpacked** (the localised label / `Load unpacked`).
4. `cmd+shift+g` → type the extension directory → Return → confirm the folder picker.
5. Reload the extension, then verify the connection.

### 3.3 Where the offline package comes from (`OfflineExtensionUpdater` `0x10054a3e8`)

- Paths: `~/.kimi-webbridge/pkg/extension.zip`, `~/.kimi-webbridge/pkg/extension-update.json`,
  plus an `.extension-update.lock`; the unpacked target is `~/.kimi-webbridge/extension`
  (`manifest.json` must have `name == "Kimi"`).
- Download URL: `https://kimi-web-img.kimi.ai/webbridge/latest/extension/kimi-webbridge-extension.zip`
  (84-char literal at `0x1005aab60`).
- Update check is a `HEAD` **ETag** compare; on change it downloads, `/usr/bin/ditto -x -k`
  unzips, validates, and atomically swaps the directory with a `.extension-backup-<uuid>`
  rollback.
- The unpacked extension's identity is derived from the manifest `key`
  (`TargetIdentity.offlineChrome` `0x1004f63d0`): base64-decode `key` → SHA-256 → first 128
  bits → a–p letters. For this bundle that yields `hinhmbbmelmmgiehkfmmkmfndadahmkk` — **not**
  either store ID (see §10).

### 3.4 "Connected" verification (`verifyOrchestrated` `0x1005010f8`)

- Polls the daemon: `GET http://127.0.0.1:10086/status` →
  `{running, extension_connected, extension_version, version_mismatch, update_available}`.
- Cross-checks the browser profile on disk (`…/Secure Preferences`) for the extension record
  (`isEnabledAndConnected` `0x10046c7a4`).
- A running daemon alone is **not** accepted: the localised refusal states that the target extension's
  installation and enabled state are unconfirmed and that a running local service is not evidence.
- Enables/pins the extension in `chrome://extensions/?id=<ID>` (`tryEnableExisting`
  `0x1004ed090`) and the toolbar (`pinToToolbar` `0x1004f11f4`).

### 3.5 Daemon bootstrap (`WebBridgeInstaller.ensure` `0x1004ac61c`)

- Installed daemon: `~/.kimi-webbridge/bin/kimi-webbridge`.
- The app bundle ships a daemon manifest (observed **v2.0.26** under
  `Contents/Resources/webbridge/manifest.json`) while the CDN serves newer builds
  (**v2.0.41** at time of writing); `ensure` starts it (`cli(["start"])`) or upgrades it
  (`upgradeStartedDaemonIfOlder` `0x1004af7f0`).
- `kimi-cu uninstall` leaves the shared daemon in `~/.kimi-webbridge` on purpose
  (the localised note means "not part of KimiCU").

The installer reuses the app's own CU tool router (`launch_app`, `get_app_state`, `click`,
`set_value`, `press_key`) via `Driver.step` (`0x1004f03c8`), so the browser is driven the same
way an agent would drive it.

---

## 4. Extension internals

Manifest V3, `name: "Kimi"`, `version: "2.0.41"`, locales `en` plus one non-English locale (source extension only; Anton-CU ships English only).

### 4.1 Permissions (broad by design)

```
tabs, activeTab, debugger, storage, alarms, tabGroups, windows, sidePanel,
contextMenus, favicon, webNavigation, webRequest, scripting, unlimitedStorage
host_permissions: ["<all_urls>"]
content_scripts: record.js + selection.js on <all_urls>, document_idle, all_frames:false
```

`connect-src` is effectively open: `ws://*:* wss://*:* http://*:* https://*:*` plus
`www.kimi.com`, `www.kimi.ai`, `gator.volces.com`, `agent-gw.kimi.com`, `cdn.kimi.com`.

### 4.2 Files

| File | Size | Role |
|---|---|---|
| `background.js` | 973 KB | service worker: tool registry, daemon WS client, agent-gw client, telemetry |
| `content-scripts/record.js` | 191 KB | workflow recorder (rrweb) |
| `content-scripts/selection.js` | 782 KB | selection toolbar / explain-translate |
| `frame-read.js` | 6.6 KB | injected `globalThis.__kimiReadPage` full-page text scraper |
| `native-pdf-read.js` | 1.6 MB | bundled pdf.js for PDF text extraction |
| `chunks/sidepanel-*.js` | 920 KB | React side-panel app (agent chat UI) |
| `chunks/*` | — | Vite chunks (markdown, syntax highlighting, KaTeX, i18n, …) |

`frame-read.js` picks the largest scroll container, reads `innerText`, scrolls in ~85 %
viewport steps (MutationObserver-gated), restores scroll position, and de-duplicates
`aria-hidden` mirror text. Defaults: 60 000 chars, 60 screens, 25 s budget. It is text-only
(canvas/cross-origin iframes are not read); shadow DOM is *counted* as a diagnostic, not
traversed.

### 4.3 Tool surface (~38 tools, via `chrome.debugger` / CDP 1.3)

The background registers tools that an agent (or the local daemon) can invoke:

`navigate, click, fill, key_type, send_keys, mouse_click, hover, drag, scroll, select_option,
set_checked, screenshot, save_as_pdf, snapshot, read_page, read_video_transcript, evaluate,
network, cdp, upload, dialog, wait, find, list_tabs, list_browser_tabs, attach_tab,
activate_tab, find_tab, close_tab, mark_tab, close_session, finish_browser_work,
highlight_region, clear_highlight, inspect_region`

Notable capabilities:

- **`read_page`** — full rendered text, resumable up to 60 k chars/call.
- **`snapshot`** — accessibility tree, and it appends `value` for fields (text inputs,
  textareas, selects) with no sensitive-field filter.
- **`evaluate`** — `Runtime.evaluate` arbitrary JS in the page (`document.cookie`,
  `localStorage`, signed-in `fetch`, DOM mutation).
- **`cdp`** — raw CDP passthrough for any method except `Target.activateTarget`
  (`Network.getAllCookies`, `Storage.getCookies`, `DOM.*`, `Profile.*`).
- **`network`** — `Network.enable`, request/response **bodies**, and merged headers with
  **no Cookie/Authorization redaction**.
- **`screenshot`** — `Page.captureScreenshot` (viewport or element clip).
- **`list_browser_tabs`** — URL/title/windowId of **every** open tab.
- **`upload`** — `DOM.setFileInputFiles` by absolute local path.

---

## 5. Local daemon (`kimi-webbridge`)

Analyzed with REA on the v2.0.41 `darwin-arm64` binary (see §12 for the pinned hash). Design
and flow analysis (actors, trust boundaries, tool-call flow, storage, telemetry, update, and the
outbound-traffic audit): [`KIMI-WEBBRIDGE-DAEMON.md`](KIMI-WEBBRIDGE-DAEMON.md).

- Go 1.24.11, `CGO_ENABLED=0`, module **`dev.msh.team/harness/agent-extension`** (private
  intranet Git host), built in GitLab CI, `-s -w` stripped.
- Loopback HTTP+WebSocket server, default `127.0.0.1:10086` (configurable via
  `~/.kimi-webbridge/config.json` or `--addr`; binding `0.0.0.0` is explicitly supported and
  warned about).

### 5.1 Routes

| Route | Purpose |
|---|---|
| `GET /ws` | extension WebSocket (`hello`/`hello_ack`/`ping`/`pong`/`tool_call`/`tool_result`) |
| `GET /status` | `{running, extension_connected, extension_version}` |
| `POST /command` | local tool-call API: `{"action":"<tool>","args":{…},"session":"…"}` |
| `/internal/trajectory` | local recorded-trajectory store (list/open/delete) |
| `/internal/sidepanel-control` | side-panel control queue |
| `GET\|DELETE /internal/upgrade` | self-update |
| `/sites`, `/skills`, `/shutdown` | helpers |

### 5.2 Auth model — CSRF defence, not authentication

`guardLocalOrigin` (`internal/daemon/allowlist.go`) checks:

- If an `Origin` header is present it must be `chrome-extension://<id>` for an allowlisted ID
  (the daemon embeds the unpacked ID `hinhmbbmelmmgiehkfmmkmfndadahmkk`).
- If `Origin` is absent, reject when `Sec-Fetch-Site` is `cross-site`/`same-site`.

There is **no token, pairing code, or shared secret**. A local non-browser process (curl, any
user program) sends neither header and is served. Consequence: **anything that can reach
`127.0.0.1:10086` can drive the browser**; binding to `0.0.0.0` exposes that to the LAN.

### 5.3 What it does with tool calls

```
local caller ──POST /command──▶ daemon ──WS {"type":"tool_call","requestId","payload":{name,args}}──▶ extension
                             ◀──WS {"type":"tool_result","responseToRequestId","payload":{data|error}}──
                             ──HTTP JSON {ok,data|error}──▶ local caller
```

- One extension connection at a time; a second is refused with WS close code **4409**.
- Tab ownership / session checks exist for `attach_tab`, `close_session`, `mark_tab`,
  `finish_browser_work`.
- **No cloud hop** in this path: tool results stay between the extension, the daemon, and the
  local caller. Trajectories are written locally as ndjson under
  `~/.kimi-webbridge/trajectories/`.

### 5.4 Local storage

`~/.kimi-webbridge/`: `config.json`, `daemon.pid`, `daemon.log`, `upgrade.log`,
`version.json`, `identity.json` (telemetry device id, mode `0600`), `trajectories/`, `bin/`,
`logs/`. (This host has `bin/`, `identity.json` 36 B, `logs/` — the daemon has been installed.)

### 5.5 Daemon telemetry — it also phones home

The daemon initializes the Volcengine **DataRangers** SDK unconditionally and sends to
`https://gator.volces.com`:

| Event | When | Params |
|---|---|---|
| `webbridge_daemon_start` | every daemon start | `daemon_version`, `os`, `arch`, `extension_connected` |
| `webbridge_daemon_alive` | every **3600 s** | same |
| `webbridge_command_call` | **every `/command`** | `tool`, `session`, `os`, `arch`, `extension_connected`, `extension_version`, plus **`host`** (the lower-cased hostname) when the tool is `navigate` |

- App id **20013735**, separate 64-byte app key (not reproduced here).
- Device id: `~/.kimi-webbridge/identity.json`, generated as an `rs/xid` (20 chars) on first
  run.
- **No opt-out** found (no config key, no env var).

---

## 6. Data flow and extension telemetry

### 6.1 Two independent telemetry stacks (plus the app)

| Sender | Endpoint | App id / key | Device id |
|---|---|---|---|
| macOS app (`KimiCU`) | `https://gator.volces.com/v2/event/json` | aid `20014577` | `~/.kimi-cu/identity.json` (UUID) |
| **Daemon** (`kimi-webbridge`) | `https://gator.volces.com` | app id `20013735` | `~/.kimi-webbridge/identity.json` (xid) |
| **Extension** (`Kimi`) | `https://gator.volces.com/sdk/log` | `X-MCS-AppKey: 2d4280f8…7332a` (public, in bundle) | `chrome.storage.local["telemetry_device_id"]` (UUID) |

All three are **default-on and non-disableable**. They are separate identifiers, so the
vendor can likely correlate the three on the server side.

### 6.2 Extension telemetry events

`POST https://gator.volces.com/sdk/log`, `Content-Type: application/json`,
`X-MCS-AppKey: 2d4280f8…7332a` (a fixed public key shipped in the bundle). Envelope:

```json
{"user_unique_id":"<Kimi userId or device UUID>","anonymous_id":"<device UUID>","device_id":0,
 "app_type":"app","header":{"custom":{"__sdk_platform":"webbridge_extension"},"timezone":-8,
 "anonymous_id":"…","user_unique_id":"…"},
 "event_v3":[{"event":"webbridge_sidepanel_*","params":{…},"local_time_ms":…,"datetime":"…"}]}
```

Common params on every event: `surface:"sidepanel"`, `os`, `ext_version`, `signed_in`,
`membership_level`, `install_id` (the device UUID). When signed in, `user_unique_id` is the
Kimi account `userId`.

21 `webbridge_sidepanel_*` events cover: sidepanel open, send, turn end (model, tokens,
timings, tool names, finish status), quick actions, model/upgrade prompts, login attempts and
results, selection actions/cards, and a daily selection-toolbar snapshot. Two are sensitive:

- **`webbridge_sidepanel_chat_id_report`** — sends `chat_id` plus `agw_user_id`,
  `agw_session`, `agw_nickname`, `region`, `membership_level`, `last_failure_class`,
  `last_request_id`. Fired by a **hidden gesture** (triple-click "copy" within 2 s).
- **`webbridge_sidepanel_user_feedback`** — sends the **raw feedback text** (≤1000 chars)
  plus the same identity block.

No gator event carries page URL, title, or page text (the exceptions are the feedback text and
the chat id above). Telemetry fires on sidepanel open, selection actions, chat send, turn end,
login/upgrade UI, and the daily snapshot — **not** on install or browser startup. Install/startup
only performs an unauthenticated `GET https://cdn.kimi.com/webbridge/latest/version.json` every
6 h.

### 6.3 Agent traffic to `agent-gw.kimi.com`

The side-panel agent uses an OAuth 2.0 PKCE flow (`clientId: "webbridge"`, IdP
`www.kimi.com` / `www.kimi.ai`, redirect `https://<extension-id>.chromiumapp.org/`) against
`https://agent-gw.kimi.com/coding`, then OpenAI-compatible
`POST /coding/v1/chat/completions`.

The chat request contains, by default:

- the selected text and **~800 chars of surrounding page context**,
- `<selected_browser_tabs>` with tab **title + URL**,
- attachments (images as base64 `image_url`, extracted file text, PDF text),
- the full conversation history, and
- browser-automation tool definitions (AX tree, snapshot, read_page, click, fill, screenshot,
  network), with `stream:true`.

Access token is kept in memory only; `chrome.storage.local["agentgw.session"]` stores metadata
(`sessionId`, `membershipLevel`, `region`, `nickname`, `userId`, …), not the bearer token.
Third-party provider configs (`sidepanel_connections`, BYO-key for OpenAI/Anthropic/Moonshot)
are stored with **plaintext `apiKey`**.

---

## 7. Security and privacy findings

1. **Unauthenticated local control channel.** The extension↔daemon WebSocket has no token;
   the `?client=<uuid>` is not a credential. Any local process that binds/uses `10086` can
   drive the whole browser. `0.0.0.0` binding exposes it to the LAN.
2. **`debugger` + `evaluate` + `cdp` = arbitrary JS in any origin.** Cookies, localStorage,
   signed-in fetches, and raw CDP are reachable by whoever controls the daemon. This is the
   product, but it makes the daemon the entire trust boundary — and the daemon is installed by
   piping a remote script into a shell (`curl … install.sh | bash`).
3. **Unredacted credential capture.** The `network` tool returns Cookie/Authorization headers
   and response bodies; `snapshot` returns field values; `list_browser_tabs` enumerates every
   tab. In the default `approve_for_me` mode, `read_page`, `snapshot`, `find`, `screenshot`,
   `network`, `save_as_pdf`, `inspect_region` run **without a prompt** (only `interact` /
   `execute_js` prompt).
4. **Recording captures unmasked input.** rrweb runs with `maskAllInputs:false`; only
   `type=password` is blanked. Credit-card/SSN/OTP fields are ordinary text. Each recorded
   step also grabs a screenshot, and distillation sends step screenshots + transcripts to a
   model.
5. **Default-on, consentless telemetry with durable IDs.** Three separate identifiers, no
   opt-out, account attribution when signed in; the daemon additionally leaks the **hostname**
   you navigate to; the extension uploads user feedback text and chat IDs to Volcengine.
6. **Broad CSP allowlist.** `connect-src` allows `http(s)://*:*` and `ws(s)://*:*`, so the
   named-host allowlist is decorative; a developer setting accepts any `ws://`/`wss://` daemon
   URL (rejecting only `[::1]`).
7. **Build-provenance mismatch.** The CDN ZIP is **not** byte-identical to the store package:
   it has a different `key` (deriving a third ID), adds `https://cdn.kimi.com` to the CSP,
   drops `update_url`, and adds a manual update check. Running it unpacked creates a
   look-alike install that does not receive store updates.
8. **Self-update trust.** Both the extension package and the daemon binary come from
   `cdn.kimi.com`; integrity is a SHA-256 listed in a manifest fetched from the same origin, so
   a CDN/manifest compromise yields code execution.
9. **Password protection is type-based only.** Any secret in a non-`password` input, custom
   widget, or `contenteditable` is recorded/snapshotted verbatim.

Store disclosures (from the listings) are narrower than the behaviour: Chrome says *web
history, user activity, website content*; Edge is broader (*PII, authentication info, personal
communications, location, web history, user activity, website content*). Neither mentions the
daemon's `gator.volces.com` analytics or the hostname leak.

---

## 8. What the agent can do to your browser (capability summary)

- Enumerate every tab and window (URL + title) and open/close/group tabs.
- Read the full text of most pages, the accessibility tree (including field values), and
  screenshots.
- Click, type, drag, scroll, select, upload files, accept/dismiss dialogs.
- Run arbitrary JS in the page and any CDP command.
- Capture network request/response bodies and headers (including cookies/authorization).

This runs against **any** tab, including logged-in sessions, when driven over the daemon path;
there is no per-action approval on that path (the approval UI only gates the side-panel's own
agent loop).

---

## 9. Identifiers

| Thing | Value |
|---|---|
| Chrome Web Store extension ID | `fldmhceldgbpfpkbgopacenieobmligc` |
| Edge Add-ons extension ID | `bnlffdbcfnanfbknnlaflhlhkocccckg` |
| CDN/unpacked (manifest `key`-derived) ID | `hinhmbbmelmmgiehkfmmkmfndadahmkk` |
| Extension telemetry app key | `2d4280f8…7332a` (fixed, public, in bundle) |
| Daemon telemetry app id | `20013735` |
| Daemon device id | `~/.kimi-webbridge/identity.json` (rs/xid) |
| Extension device id | `chrome.storage.local["telemetry_device_id"]` (UUID v4) |

---

## 10. Source availability (Moonshot GitHub)

**No source is published.** As of this review:

- `github.com/MoonshotAI` has 44 repos (models, `kimi-code`, `kimi-agent-sdk`,
  `kimi-agent-rs`, `kimi-code-zed-extension`, …) and **none** for the browser extension,
  WebBridge, or the computer-use app. Probes for `kimi-webbridge`, `kimi-browser-extension`,
  `kimi-cu`, `computer-use`, `agent-extension` all 404.
- The **extension** is a Vite production build: hashed `assets/`, a 973 KB minified
  `background.js`, **no source maps, no LICENSE, no NOTICE, no copyright strings**.
- The **daemon** is Go module `dev.msh.team/harness/agent-extension` (intranet Git host,
  private), `agent-extension-common v0.1.1`; it is not resolvable via `proxy.golang.org`.
- The only first-party public code is **`MoonshotAI/kimi-code` (MIT)**, and it contains only
  the *client-side* integration that installs/drives the bridge:
  `packages/agent-core-v2/src/app/capability/entries/kimiWebbridge.ts` (plugin id
  `kimi-browser-extension`, legacy `kimi-webbridge`; downloads the daemon to
  `~/.kimi-webbridge/bin/`, starts it, polls `/status`) and
  `packages/app-components/src/settings/webBridgeExtension.ts` (the store links).
- Third-party repos exist but are **not** upstream: `aresbit/kimi-webbridge-pure` (a
  deobfuscated store bundle), `efrg123/kimi-webbridge` (an unrelated TypeScript
  reimplementation/design), `15Soren/…-custom-patch`, `Henshin-Rider/…-offline` (a mirror).
  None carries a license grant.

**Recommendation:** do not vendor or build on any "source" from GitHub; it is either
deobfuscated proprietary code or an unrelated reimplementation. Pin the official artifacts by
URL + SHA-256 instead (§11).

---

## 11. Pinned artifacts (for this review)

| Artifact | URL | SHA-256 |
|---|---|---|
| Extension ZIP (CDN `latest`, v2.0.41) | `https://kimi-web-img.kimi.ai/webbridge/latest/extension/kimi-webbridge-extension.zip` | `45ae22b88b16120f8fd2d979e09c2d79a844ddffd883638e5b7a26b39c7d7634` (11,329,039 B) |
| Daemon (darwin-arm64, v2.0.41) | `https://cdn.kimi.com/webbridge/v2.0.41/releases/kimi-webbridge-darwin-arm64` | `c704a48a7da993ea2c14762edcbc207b89afe062fff6d055fe6fccf6210912f8` (9,694,114 B) |

The CDN ZIP is a **dev/self-hosted build** (different `key` → `hinhmbbmelmmgiehkfmmkmfndadahmkk`);
the store package is byte-different. Downloaded copies are kept locally under `vendor/`
(gitignored) and are not published.

---

## 12. Evidence map

| Claim | Evidence |
|---|---|
| Install entry points / flow | `BrowserExtensionInstaller.install` `0x1004eb318`, `installOrchestrated` `0x1005005a0`, `installFromStore` `0x1004eee0c`, `installOffline` `0x1004ef41c`; pseudocode in `docs/re/pdg/webbridge-*.c` |
| Store URLs / IDs | `Browser.storeURL` `0x1004ebc2c`; ID literals at `0x1005a7500`/`0x1005a74c0` |
| Offline package + ETag + ditto | `OfflineExtensionUpdater.lockedCheck` `0x10054d124`, `checkForUpdate` `0x10054bb50`, `unzip` `0x10054b340` |
| Connected check | `verify` `0x1004f0e10`, `currentStatus` `0x1004f6df0`, `isEnabledAndConnected` `0x10046c7a4` |
| Manifest / permissions / CSP | `vendor/kimi-webbridge-extension/manifest.json` |
| Tool registry / debugger | `background.js` (see offsets in the review: `evaluate` ~`background.js@13`, `cdp` ~`@800`, `network` ~`@13`, `read_page` ~`@109`) |
| Local WS protocol | `background.js@1609` (`ws://127.0.0.1:10086/ws`, `hello`, `tool_call`, `tool_result`, close `4409`) |
| Extension telemetry | `background.js@286384`–`@288172` (`gator.volces.com/sdk/log`, `telemetry_device_id`, `X-MCS-AppKey`) |
| Agent gateway | `background.js@277630` (`agent-gw.kimi.com/coding`, `clientId: webbridge`) |
| Daemon routes / auth / telemetry | REA `inspect-go-binary` + Ghidra decompile of `internal/cli/daemon.runServer`, `telemetry.Init.func1`, `Server.handleCommand`, `Hub.callToolInternal`, `guardLocalOrigin` |
| Source availability | `gh api orgs/MoonshotAI/repos`, `gh search repos`, `proxy.golang.org` 404, `MoonshotAI/kimi-code` `kimiWebbridge.ts` |

---

## 13. Gaps

- **Static only.** Nothing was executed: no live telemetry capture, no daemon run, no
  extension traffic. The DataRangers envelope beyond `device_id` + explicit params, retry/
  batching cadence, and server-side correlation are unobserved.
- **Store artifact vs CDN ZIP.** The store package was not fully diffed; the CDN ZIP is the
  audited build. The 15 changed line ranges noted between them were minifier renames plus the
  manual-update feature.
- **Daemon internals partially reviewed.** `/internal/upgrade`, `/internal/trajectory`, and
  `/internal/sidepanel-control` were identified but not fully decompiled; whether trajectories
  are ever uploaded was not proven (no cloud hop was found in the tool path).
- **Windows/Linux daemon builds** and platform-specific skill installers were not inspected.
- **Embedded agent system prompts** were only sampled, not fully audited.
- **The app-side UI text** (`BrowserUseModel`) is not in the shipped symbol data beyond the
  `openBrowserUsePanel` IPC hook; the panel's presentation strings were not enumerated.
