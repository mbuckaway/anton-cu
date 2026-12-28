# Client conformance vectors — `ANTON-CU-UDS-1`

These JSON files are **derived** client conformance vectors, not captured wire observations. Each
file is authored from the committed protocol artifact (`artifacts/kimicu-uds-protocol.json`), the
0.7.10 UDS fixtures (`fixtures/kimicu-0.7.10/uds/`), the frozen wire-key table
(`crates/cu-core/src/uds/json/wire_keys_golden.rs` / `WireKeys`), and the implementation in
`crates/cu-core/src/uds/` and `crates/cu-service/src/dispatch.rs`. Every vector names its exact
sources in its `derived_from` array. No live capture was taken for this directory (RE12 `RT170`).

The vectors use the target `ANTON-CU-UDS-1` wire vocabulary: snake_case keys with the exact casing
of the production codec (`id`, `type`, `ok`, `value`, `attachments`, `error_code`, `error`, `meta`,
`request_id`, `session_id`, `deadline_ms`, `approval_token`, `protocol`, `versions`, `client_name`,
`client_version`, `token`, `session_id`, `observation_context`, `methods`, `capabilities`, ...).
Values that are examples rather than pin material (the `token` and `approval_token` placeholders,
the sample session UUIDs) are carried from the corpus fixtures or are obviously synthetic
placeholders; the token placeholders are not real runtime secrets.

## Files

| File | Shape | Notes |
|---|---|---|
| `hello-request.json` | `hello` request | `type`, optional `id`, `protocol`, `versions:[1]`, `token`, `client_name`, `client_version` |
| `hello-reply.json` | `hello` reply | `id`, `ok`, `protocol`, `version`, `runtime_version`, `session_id`, `observation_context`, `methods`, 14-key `capabilities`, `service_identity` |
| `invoke-request.json` | `invoke` request | numeric `id:42`, `request_id`, `session_id`, `method`, `arguments`, `deadline_ms`, optional `approval_token` |
| `invoke-reply.json` | `invoke` success reply | canonical result envelope with `value`, one `attachments` entry and `meta` |
| `invoke-error-reply.json` | `invoke` typed-error reply | canonical result envelope carrying the oracle's typed `feature_disabled` refusal and numeric `id:42` |
| `cancel-request.json` | `cancel` request | `type`, `id`, `request_id`, `session_id` |
| `cancel-reply.json` | `cancel` reply | the production six-key cancelled reply (`ok:false`, `error_code:"cancelled"`, `error:"runtime request cancelled"`) |
| `error-reply.json` | protocol error reply | the `unauthorized` handshake refusal (`error_code:"unauthorized"`, exact handshake error text) |

## Schema

Each file is a JSON object with metadata and one wire body:

- `kind` — always `"conformance-vector"`.
- `name` — matches the file stem.
- `shape` — one of the eight shapes in the table above.
- `message` — the version-1 message the vector belongs to (`hello`, `invoke` or `cancel`).
- `protocol` — always `"ANTON-CU-UDS-1"`.
- `version` — always `1`.
- `result_envelope` — `true` when the body is a canonical `ResultEnvelope` body (round-tripping
  through `ResultEnvelope::from_body` and `to_body` preserves the body semantically), `false` for
  the hello reply, cancel reply and minimal protocol-error reply, whose production encoders emit a
  smaller shape than `ResultEnvelope` writes.
- `derived_from` — the source paths the vector was authored from.
- `body` — the complete JSON message body sent inside one length-prefixed frame.

## Round-trip contract

The functional test `conformance_vectors_round_trip` in
`crates/cu-core/tests/functional/conformance.rs` discovers every `*.json` file in this directory
and asserts, for each:

1. **Framing** — `FrameCodec::encode`, `FrameCodec::decode` and `FrameCodec::read_frame` return the
   exact body bytes with no trailing data.
2. **JSON** — parsing, re-serialising and re-parsing the body yields the same JSON value.
3. **Classification** — request bodies classify through `MessageKind::from_body` as their
   `message` and pass `parse_envelope` in the authenticated state; `hello` passes pre-auth and the
   other requests are refused pre-auth with their `id` preserved; the request `id` type (number or
   string) is preserved exactly.
4. **Reply envelope** — reply bodies decode with `ResultEnvelope::from_body`, preserve `id` and
   `ok`, re-encode with `to_body`, and re-decode to an identical envelope; canonical
   `result_envelope: true` bodies are semantically identical after `to_body`.
5. **Vocabulary** — keys stay within the production wire keys for the shape, capability keys
   equal `WireKeys::CAPABILITY_KEYS`, reject codes use constants from the production modules, and
   the set of shapes covers `hello`, `invoke`, `cancel`, request directions and reply directions.

## Notes on selected values

- `hello-reply.json` advertises the 21-method artifact list (including the feature-gated
  `debug_tap`) and the 14 capability keys. `requires_approval_token` is `true` per the target
  default (`docs/runbooks/protocol-compatibility.md` §1.4, D-25/RD-25); the 0.7.10 capture carried
  `false` with its policy off. `service_identity` keeps the pinned oracle digest from
  `hello-0.7.10.json` as a shape example; a live server emits the digest of its own executable.
- `invoke-error-reply.json` carries `feature_disabled`, a typed domain code observed from 0.7.10,
  outside the eight frozen protocol error codes.
- `cancel-reply.json` and `error-reply.json` are the exact smaller shapes the production
  `cancel::encode_reply` and `dispatch::error_body` encoders emit, not full `ResultEnvelope`
  bodies, which is why `result_envelope` is `false` for them.
