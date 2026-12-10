# Telemetry protocol — out of scope for the rewrite

This directory documents the telemetry upload protocol of the **original** KimiCU 0.7.6
build so an independent program can reproduce it.

> **Do not implement telemetry, analytics, or event upload in the KimiCU rewrite.**
> This material is deliberately isolated from the rewrite docs. The rewrite's non-goal is
> recorded in `../TODO.md` and `../STATUS.md`. Nothing in this directory is a client
> requirement.

## Contents

- [`DATA-SENT.md`](DATA-SENT.md) — summary: what is sent, how, and how the user is identified.
- [`PROTOCOL.md`](PROTOCOL.md) — endpoint, transport, authentication, body schema, event
  catalog, identity, client checklist, evidence map.
- [`pdg/`](pdg/) — decompiled telemetry sender pseudocode.
- Remaining evidence lives in the local-only reverse-engineering tree (not published):
  `../docs/re/pdg/pdg-perform_ctx.c`, `../docs/re/notes/service-handler.md`,
  `../artifacts/kimicu-uds-protocol.json`.

## Endpoint and credential

- Endpoint: `https://gator.volces.com/v2/event/json`
- `aid` (app id): `20014577`
- `X-MCS-AppKey`: a 64-hex constant in the original binary at `0x10059e620`.
  Extract it locally; do not commit it:

  ```bash
  r2 -q -c 'ps @ 0x10059e620' /Applications/KimiCU.app/Contents/MacOS/kimi-cu
  ```

  A different 64-hex literal exists at `0x10058c9f0`; it belongs to another subsystem and
  is **not** the telemetry key.

## Scope

This is documentation for a separate program. It does not modify, restart, or reconfigure
the installed KimiCU app or its service.
