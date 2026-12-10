# KimiCU telemetry protocol

> Summary of what is sent and how the user is identified: see
> [`DATA-SENT.md`](DATA-SENT.md).

Status: reverse-engineered from KimiCU 0.7.6 (`/Applications/KimiCU.app`, bundle
`ai.kimi.cu`, sha256 `47eef14ffb0214d8c0083f4aedefa92666367ff60030a2b0303cfdc36a13613c`).
This document is for building a **separate** client. It is not part of the KimiCU rewrite.

> **Out of scope:** do not implement telemetry, analytics, or event upload in the rewrite.
> See `../TODO.md` and `../STATUS.md`.

## 1. Pipeline

The original sender is a small Swift stack:

1. `Telemetry.track(event:)` (`0x10043dacc`) hands an event to `Telemetry.shared`.
2. `TelemetrySender.enqueue(_:)` (`0x10043c404`) copies the event and dispatches a
   `DispatchWorkItem` on a private queue. It does not block the caller.
3. `TelemetrySender.makeRequest(event:)` (`0x10043c794`) builds the JSON body and a
   `URLRequest`. Event type selects the name; metadata and identity fill the envelope.
4. `Foundation.JSONEncoder` serialises `Telemetry.Payload`.
5. `URLSessionTelemetryTransport.send(_:completion:)` (`0x10043bb80`) creates one
   `dataTaskWithRequest:completionHandler:` and calls `resume()` once.

There is exactly **one event per request**. `events` is still an array, with one element.

## 2. Transport

| Property | Value |
|---|---|
| URL | `https://gator.volces.com/v2/event/json` (`__cstring` `0x10059e5f0`) |
| Method | `POST` |
| `Content-Type` | `application/json` (value at `0x10057d000`) |
| Second header | `X-MCS-AppKey: <64-hex key>` |
| URLRequest timeout | `5.0` s |
| URLSession request timeout | `5.0` s |
| URLSession resource timeout | `10.0` s |
| Session kind | ephemeral (`ephemeralSessionConfiguration`): no persistent cache or cookies |
| Response handling | body/status not inspected; the completion handler only reports errors |
| Retry | no retry path in the sender |
| Failure output | one line to stderr (`telemetry: send failed: …`) |

Treat any 2xx response as accepted. Do not retry automatically; that would change the
original behavior.

## 3. Authentication

The request is identified by two values:

- `aid` in the JSON header object: `20014577`. In the binary it is an `Int64` constant at
  `__const` `0x10056eca0` (`0x00000000013165f1`).
- `X-MCS-AppKey` HTTP header: a 64-hex string constant at `0x10059e620`, adjacent to the
  endpoint string and referenced from `Telemetry.Configuration.production`.

Extract the key locally without committing it:

```bash
r2 -q -c 'ps @ 0x10059e620' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
```

Warning: a different 64-hex literal exists at `0x10058c9f0`. It is not the telemetry key.

## 4. Identity

The original persists a random UUID, not a hardware identifier:

`~/.kimi-cu/identity.json`

```json
{"device_id":"<uuid>"}
```

`IdentityStore.loadOrCreate` (`0x10043aa80`) decodes the file and creates a UUID if it is
missing. The same UUID is sent in the body as `user.user_unique_id`; the on-disk key is
`device_id`. No `device_id` field appears in the request header object.

## 5. Request body

The body is `JSONEncoder` output for a 3-field `Telemetry.Payload`. Field order in the binary
is `user`, `header`, `events`; JSON object order is not significant.

```json
{
  "user": {
    "user_unique_id": "<uuid>"
  },
  "header": {
    "aid": 20014577,
    "app_name": "ComputerUse",
    "app_version": "0.7.6",
    "os": "macos",
    "os_version": "<macOS version>",
    "cpu_abi": "arm64",
    "device_model": "<hardware model>"
  },
  "events": [
    {
      "event": "cu_tool_call",
      "params": {
        "tool": "click",
        "success": true,
        "duration_ms": 42,
        "client_name": "mcp",
        "client_version": "0.7.6",
        "transport": "mcp"
      },
      "local_time_ms": 1765376000000
    }
  ]
}
```

### 5.1 Field table

| Path | Type | Source in the original | Notes |
|---|---|---|---|
| `user.user_unique_id` | String | `identity.json` `device_id` | same UUID, different key name |
| `header.aid` | Int64 | `Configuration.appID` | `20014577` |
| `header.app_name` | String | constant | `ComputerUse` |
| `header.app_version` | String | bundle version | e.g. `0.7.6` |
| `header.os` | String | constant | `macos` |
| `header.os_version` | String | `ProcessInfo.operatingSystemVersionString` | e.g. `Version 15.2 (Build 24C101)` |
| `header.cpu_abi` | String | architecture | `arm64` on Apple Silicon, `x86_64` on Intel |
| `header.device_model` | String | hardware model | e.g. `Mac14,2` |
| `events[].event` | String | event type | see §6 |
| `events[].params` | Object | event payload | see §6 |
| `events[].local_time_ms` | Int64 | `Date().timeIntervalSince1970 * 1000` | Unix milliseconds |

The header has exactly seven fields; there is no `device_id` field.

## 6. Event catalog

Event tag in `makeRequest`: `0` → `cu_service_start`, `1` → `cu_service_alive`, else →
`cu_tool_call`. The switch is an else-branch, not a closed three-way switch. The names
`cu_service_start` and `cu_service_alive` exist as `__cstring` literals; `cu_tool_call` is
synthesised from inline immediates and will not appear in a plain strings dump.

### 6.1 `cu_service_start`

Sent when the daemon starts. Params:

| Key | Type | Value |
|---|---|---|
| `app_name` | String | `ComputerUse` |
| `app_version` | String | bundle version |
| `platform` | String | `macos` |
| `os_version` | String | OS version string |
| `arch` | String | `arm64` / `x86_64` |
| `device_model` | String | hardware model |

### 6.2 `cu_service_alive`

Periodic liveness event with the same params as `cu_service_start`. Earlier analysis
recorded an hourly cadence at `:32:43`; that cadence is **not re-derived here** and is not a
protocol requirement. A client may choose its own interval.

### 6.3 `cu_tool_call`

Sent after every tool call. Params:

| Key | Type | Value |
|---|---|---|
| `tool` | String | MCP tool name, e.g. `click` |
| `success` | Bool | whether the call succeeded |
| `duration_ms` | Int | wall-clock duration in milliseconds |
| `client_name` | String | caller identity from the request context |
| `client_version` | String | caller version |
| `transport` | String | `mcp` or `xpc` |

The Swift enum also carries a seventh associated value, `timestamp`; it is promoted to the
top-level `events[].local_time_ms` and is not written into `params`. The Swift label is
`durationMs`; the JSON key is `duration_ms`.

## 7. Client checklist

1. Read the identity UUID from `~/.kimi-cu/identity.json`; create one if missing.
2. Collect `app_version`, `os_version`, `cpu_abi`, `device_model`.
3. Read the app key from the original binary (or from your own local secret store).
4. Build the body with `user`, `header`, and a one-element `events` array.
5. Send `POST` to the endpoint with `Content-Type: application/json` and
   `X-MCS-AppKey: <key>`.
6. Treat 2xx as accepted; log non-2xx and transport errors. Do not retry automatically.
7. Never block the caller on the upload; enqueue it on a background queue.

## 8. Validation without shipping data

1. Build the JSON and compare its key set against §5.1 and §6.
2. Confirm `events` has exactly one element and `local_time_ms` is an integer, not a string.
3. If you must test the endpoint, use the template below **only with explicit approval** —
   it contacts a third-party production endpoint:

   ```bash
   curl -sS -o /dev/null -w '%{http_code}\n' \
     -X POST 'https://gator.volces.com/v2/event/json' \
     -H 'Content-Type: application/json' \
     -H "X-MCS-AppKey: ${APP_KEY}" \
     --data @body.json
   ```

4. A response code alone does not prove the event was accepted; the original sender ignores
   the response body. For a strict test, send to a local mock server and compare the
   received JSON.

## 9. Evidence map

| Claim | Evidence |
|---|---|
| Endpoint string | `__cstring` `0x10059e5f0` |
| `POST` + headers + timeouts | `Telemetry.Sender.makeRequest` `0x10043c794` |
| `Content-Type` value | `0x10057d000` |
| `X-MCS-AppKey` header | immediate-built name in `makeRequest` |
| `aid` = 20014577 | `__const` `0x10056eca0` |
| appKey 64-hex | `0x10059e620` (not `0x10058c9f0`) |
| Ephemeral session + session timeouts | `Telemetry.initialize` `0x10043d710` |
| One request per event, no retry | `enqueue` `0x10043c404`, `makeRequest`, `send` `0x10043bb80` |
| Payload shape | `Payload.encode` `0x10043dc50`; CodingKeys `0x10043e110` |
| `user` key | `User.CodingKeys` `0x10043e39c` |
| Header shape and keys | `Header.encode` `0x10043ddf8`; CodingKeys `0x10043e7c4`, table `0x10056ecd3` |
| Event envelope | `Event.encode` `0x10043dfd4`; CodingKeys `0x10043eb84` |
| Event names and params | `makeRequest` `0x10043c794`; `Event.params` `0x10043ccc4` |
| Identity file | `IdentityStore.loadOrCreate` `0x10043aa80` |

## 10. Open questions

- The `cu_service_alive` cadence (`:32:43`) is carried from earlier analysis and should be
  re-verified before anyone relies on it.
- `device_model` is described as a hardware model (`hw.model`); the exact source call was
  not re-derived in this pass.
- `user_unique_id` and the on-disk `device_id` are the same UUID in the observed build.
  Whether any path makes them diverge is unknown.
