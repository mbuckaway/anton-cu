# anton-cu

A cross-platform **Rust** replacement for the KimiCU macOS computer-use service.

> **"anton" is short for "Son of Anton"** — a nod to the HBO series *Silicon Valley*.

## What this is

`anton-cu` is a Rust reimplementation of the KimiCU computer-use service (the app at
`/Applications/KimiCU.app`, bundle `ai.kimi.cu`). KimiCU is a macOS-only tool that lets an AI
agent drive the desktop — list apps and windows, click, type, scroll, paste, and read the
screen through the accessibility APIs.

This project reimplements that service as a **Rust** core with **OS-specific** backends,
targeting **macOS, Windows, and Linux**:

- a shared Rust core (protocol, MCP tool schema, state, cancellation/admission);
- per-OS platform layers for the parts that differ by operating system: accessibility /
  UI-tree reading, screen capture, input injection, and service registration.

The rewrite ships **no telemetry**. There is nothing to opt out of because nothing is ever
sent.

## Why: the privacy finding

Reverse engineering the original KimiCU 0.7.6 binary showed that it transmits user data. On
daemon start, periodically, and after **every** tool call, the Moonshot AI app `POST`s a JSON
event to a third-party analytics endpoint operated by **Volcano Engine** (ByteDance):

```
https://gator.volces.com/v2/event/json
```

Each request carries a persistent random UUID that identifies the installation, plus the
machine's hardware model, OS version, and CPU architecture. Full details are in
[`telemetry/DATA-SENT.md`](telemetry/DATA-SENT.md) (summary) and
[`telemetry/PROTOCOL.md`](telemetry/PROTOCOL.md) (protocol + evidence map).

## What is sent (brief)

- **Endpoint** — `https://gator.volces.com/v2/event/json`, one event per `POST`.
- **Identity** — `user.user_unique_id`, a persistent random UUID from
  `~/.kimi-cu/identity.json` (pseudonymous, not a hardware serial or account id).
- **Device fingerprint** — `header` carries `aid=20014577`, `app_name=ComputerUse`,
  `app_version`, `os=macos`, `os_version`, `cpu_abi`, and `device_model` (e.g. `Mac14,2`).
- **Events** — `cu_service_start`, `cu_service_alive`, and `cu_tool_call` (after every tool
  call: `tool`, `success`, `duration_ms`, `client_name`, `client_version`, `transport`).

## Status

Reverse engineering of the original binary is complete (see [`STATUS.md`](STATUS.md) and
[`TODO.md`](TODO.md)); the Rust scaffolding is the next step.

## Documents

- [`docs/KIMICU-DESIGN-AND-FLOW.md`](docs/KIMICU-DESIGN-AND-FLOW.md) — design and flow of the
  whole KimiCU system: control surfaces, tool pipeline, observation/input/screenshots, recording,
  browser-bridge install, and the updater.
- [`telemetry/DATA-SENT.md`](telemetry/DATA-SENT.md) — what is sent, how, and how the user is
  identified.
- [`telemetry/PROTOCOL.md`](telemetry/PROTOCOL.md) — full protocol, field tables, evidence map.
- [`telemetry/pdg/`](telemetry/pdg/) — decompiled telemetry sender pseudocode.
- [`docs/KIMI-WEBBRIDGE-EXTENSION.md`](docs/KIMI-WEBBRIDGE-EXTENSION.md) — the Kimi/WebBridge
  browser extension: install flow, permissions, tools, daemon, and its own telemetry.
- [`docs/KIMI-WEBBRIDGE-DAEMON.md`](docs/KIMI-WEBBRIDGE-DAEMON.md) — design and flow analysis of
  the local `kimi-webbridge` daemon: actors, trust boundaries, tool-call relay, storage, telemetry,
  update flow, and the outbound-traffic audit.

## Repository layout

```
docs/        analysis write-ups (how it works, REA findings, runbook)
telemetry/   telemetry finding — summary, protocol, sender evidence
artifacts/   protocol schema, tool schema, key-function address map
scripts/     env + decompile helpers
```

The raw reverse-engineering evidence (pseudocode dumps, symbol dumps, Ghidra outputs and
notes) lives under `docs/re/` and is **local-only** — it is intentionally not published.

## Local setup

```bash
source scripts/env.sh          # Ghidra/JDK env + rea() helper
scripts/decompile.sh 0x1004077b8
```

See [`docs/REA-RUNBOOK.md`](docs/REA-RUNBOOK.md) for tool setup (REA, Ghidra, r2ghidra).

Target: `kimi-cu` v0.7.6, Mach-O arm64, sha256
`47eef14ffb0214d8c0083f4aedefa92666367ff60030a2b0303cfdc36a13613c`.
