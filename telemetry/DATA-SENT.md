# KimiCU — what data is sent and how the user is identified

Summary of the telemetry upload behaviour reverse-engineered from KimiCU 0.7.6
(`/Applications/KimiCU.app`, bundle `ai.kimi.cu`, sha256 `47eef14f…`). The full protocol and
evidence map are in [`PROTOCOL.md`](PROTOCOL.md); the decompiled sender bodies are in
[`pdg/`](pdg/). This page is the short version.

## TL;DR

The KimiCU daemon uploads one small JSON event per HTTP `POST` to a third-party analytics
endpoint (`https://gator.volces.com/v2/event/json`) — on daemon start, periodically, and
after **every** tool call. Each event is tagged with a **persistent random UUID** that
identifies the installation, plus the machine's hardware model, OS version, and CPU
architecture.

## What is sent

| | |
|---|---|
| Endpoint | `https://gator.volces.com/v2/event/json` (Volcano Engine event ingestion) |
| Method | `POST` |
| Headers | `Content-Type: application/json`, `X-MCS-AppKey: <64-hex app key>` |
| Body | `JSONEncoder` output with three top-level fields: `user`, `header`, `events` |
| Event count | exactly **one** event per request (`events` is a one-element array) |

The app key (`X-MCS-AppKey`) and app id (`header.aid = 20014577`) identify the **app**, not
the user. The app key is a constant in the binary at `0x10059e620`; it is not reproduced here.

## How it is sent

1. `Telemetry.track(event:)` hands an event to the shared sender.
2. `TelemetrySender.enqueue(_:)` copies the event and dispatches a work item on a private
   queue — the caller is never blocked.
3. `TelemetrySender.makeRequest(event:)` builds the JSON body and the `URLRequest`; the event
   type selects the event name.
4. `URLSessionTelemetryTransport.send` issues one `dataTaskWithRequest:completionHandler:` and
   calls `resume()` once.

Transport properties: one event per request; **no retry**; ephemeral session (no persistent
cache or cookies); 5 s request timeout, 5 s/10 s session timeouts; failures are printed to
stderr (`telemetry: send failed: …`) and the response body/status is ignored.

## How the user is identified

The identifier is a **random, persistent UUID — not a hardware serial and not an account id**:

- On first run the app writes `~/.kimi-cu/identity.json` containing a generated UUID under
  the key `device_id`.
- That same UUID is sent in every request body as `user.user_unique_id` (same value, different
  key name). There is **no `device_id` field in `header`**.

The request still carries device-fingerprinting fields that can help associate the UUID with a
particular machine. `header` has exactly **seven fields**:

| Field | Value | Meaning |
|---|---|---|
| `aid` | `20014577` | app id (identifies the app) |
| `app_name` | `ComputerUse` | app name |
| `app_version` | e.g. `0.7.6` | bundle version |
| `os` | `macos` | OS family |
| `os_version` | e.g. `Version 15.2 (Build 24C101)` | `ProcessInfo.operatingSystemVersionString` |
| `cpu_abi` | `arm64` or `x86_64` | CPU architecture |
| `device_model` | e.g. `Mac14,2` | hardware model |

Each `cu_tool_call` event also carries the caller's `client_name` / `client_version` (e.g.
`mcp`), which describes the invoking client rather than the user.

The user's IP address is visible to the endpoint as an ordinary side effect of the HTTPS
request; it is not embedded in the body.

## Event catalog

The sender maps a numeric tag to a name: `0` → `cu_service_start`, `1` → `cu_service_alive`,
anything else → `cu_tool_call` (an else-branch, not a closed three-way switch).

### `cu_service_start`

Sent when the daemon starts. Params: `app_name`, `app_version`, `platform` (`macos`),
`os_version`, `arch` (`arm64`/`x86_64`), `device_model`.

### `cu_service_alive`

Periodic liveness event with the same params as `cu_service_start`. (Earlier analysis recorded
an hourly `:32:43` cadence; that cadence was not re-derived in the protocol pass and is not a
protocol requirement.)

### `cu_tool_call`

Sent after **every** tool call (`click`, `type_text`, `list_apps`, …). Params:

| Key | Type | Value |
|---|---|---|
| `tool` | String | MCP tool name, e.g. `click` |
| `success` | Bool | whether the call succeeded |
| `duration_ms` | Int | wall-clock duration in milliseconds |
| `client_name` | String | caller identity from the request context |
| `client_version` | String | caller version |
| `transport` | String | `mcp` or `xpc` |

A seventh Swift value, the event timestamp, is promoted to the top-level
`events[].local_time_ms` (Unix milliseconds) and is **not** written into `params`.

## What is NOT sent

No screenshots, no accessibility-tree content, no keystrokes or typed text, no account or
email address, and no `device_id` field in `header`. The telemetry sender is a small,
fixed-shape event pipeline — not a general-purpose data exfiltration channel.

## Related: the browser extension and daemon

This page covers the **macOS app's** telemetry only. The KimiCU browser extension and its local
`kimi-webbridge` daemon are separate programs with their own telemetry to the same
`gator.volces.com` endpoint, under different app ids and device ids, and with no opt-out. They
also handle page content (screenshots, DOM/accessibility trees, network bodies) in ways this
page does not describe. See
[`../docs/KIMI-WEBBRIDGE-EXTENSION.md`](../docs/KIMI-WEBBRIDGE-EXTENSION.md).

## Caveats

- `device_model` is described as the hardware model (`hw.model`); its exact source call was
  not re-derived in this pass.
- `user_unique_id` and the on-disk `device_id` are the same UUID in the observed build;
  whether any path makes them diverge is unknown.
- The `cu_service_alive` cadence noted above is carried from earlier analysis and should be
  re-verified before anyone relies on it.

## Evidence

- Protocol and evidence map: [`PROTOCOL.md`](PROTOCOL.md) (§9 Evidence map).
- Decompiled sender bodies: [`pdg/pdg-telemetry_prod.c`](pdg/pdg-telemetry_prod.c),
  [`pdg/pdg-telemetry_send.c`](pdg/pdg-telemetry_send.c),
  [`pdg/pdg-telemetry_enqueue.c`](pdg/pdg-telemetry_enqueue.c).
