# Update test fixture

Synthetic release tree for the RT93 update trust-chain tests. No file here is a
real Anton-CU release artifact and no network access is involved. The DMG is
43 bytes of placeholder text; the checksum, minisign signature and public key
exist only to exercise `FixtureSource`, `FixtureFetcher` and
`verify_minisign`.

The private signing key was generated in a temporary directory, used to sign
`SHA256SUMS`, and deleted; it is never committed. Only the public key
`test-minisign.pub` and the signature `SHA256SUMS.minisig` are kept.

## Layout

| File | Purpose |
|---|---|
| `release.json` | `FixtureSource` latest-release stub (`tag_name`). |
| `SHA256SUMS` | One shasum line for the synthetic DMG. |
| `SHA256SUMS.minisig` | Minisign 2.0.1 `-E` Ed25519 signature over `SHA256SUMS`. |
| `anton-cu-0.2.0-arm64.dmg` | Dummy artifact bytes. |
| `test-minisign.pub` | Test-only minisign public key (never the production key). |

## Generation commands

Run from this directory with minisign 2.0.1 on `PATH`. `$KEYDIR` must be a
temporary directory outside the repository and must be removed afterwards.

```sh
T=$(mktemp -d /tmp/upfixture.XXXXXX)
cd crates/cu-service/tests/fixtures/update
minisign -G -W -E -p test-minisign.pub -s "$T/test-minisign.key"
printf 'synthetic Anton-CU 0.2.0 DMG fixture bytes\n' > anton-cu-0.2.0-arm64.dmg
shasum -a 256 anton-cu-0.2.0-arm64.dmg > SHA256SUMS
minisign -S -s "$T/test-minisign.key" -m SHA256SUMS -x SHA256SUMS.minisig
minisign -V -m SHA256SUMS -x SHA256SUMS.minisig -p test-minisign.pub
rm -rf "$T"
```

`-W` writes the secret key without a passphrase and `-E` selects Ed25519.
Minisign 2.0.1 hashes the signed file (`trusted comment: ... hashed`), which
matches the release script's `minisign -Sm SHA256SUMS`.
