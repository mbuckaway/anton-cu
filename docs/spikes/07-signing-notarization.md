# 07-signing-notarization

**Probe:** whether the signing mechanism works on this host — throwaway keychain, self-signed
code-signing identity, `codesign` and `codesign --verify` — and whether the credentials for a real
release exist.
**Status:** PASS for the mechanism; BLOCKING for the first signed release.
**Run:** 2026-12-11 on the probe host.

## What was run

```console
$ openssl version
OpenSSL 3.6.5 29 Sep 2026 (Library: OpenSSL 3.6.5 29 Sep 2026)

$ security create-keychain -p "$PW" /tmp/.../spike.keychain-db
exit=0
$ security set-keychain-settings -lut 21600 /tmp/.../spike.keychain-db
exit=0
$ security unlock-keychain -p "$PW" /tmp/.../spike.keychain-db
exit=0

$ openssl req -x509 -newkey rsa:2048 -nodes -days 1 \
    -keyout /tmp/.../key.pem -out /tmp/.../cert.pem \
    -subj "/CN=Anton-CU Spike Self-Signed" \
    -addext "basicConstraints=critical,CA:false" \
    -addext "keyUsage=critical,digitalSignature" \
    -addext "extendedKeyUsage=critical,codeSigning"
req exit=0

$ openssl pkcs12 -export -legacy -out /tmp/.../cert.p12 \
    -inkey /tmp/.../key.pem -in /tmp/.../cert.pem -passout "pass:$PW"
pkcs12 exit=0

$ security import /tmp/.../cert.p12 -k /tmp/.../spike.keychain-db \
    -P "$PW" -f pkcs12 -T /usr/bin/codesign
exit=0
$ security set-key-partition-list -S apple-tool:,apple: -s -k "$PW" /tmp/.../spike.keychain-db
exit=0
```

Identity lookup:

```console
$ security find-identity -v -p codesigning /tmp/.../spike.keychain-db
     0 valid identities found

$ security find-identity -p codesigning /tmp/.../spike.keychain-db

Policy: Code Signing
  Matching identities
  1) DA2B9098A97049876DA89AE1DC4160BA857EB139 "Anton-CU Spike Self-Signed" (CSSMERR_TP_NOT_TRUSTED)
     1 identities found

  Valid identities only
     0 valid identities found
```

Sign and verify:

```console
$ printf 'anton-cu signing probe\n' > /tmp/.../payload.txt
$ codesign --force --sign DA2B9098A97049876DA89AE1DC4160BA857EB139 \
    --keychain /tmp/.../spike.keychain-db --timestamp=none /tmp/.../payload.txt
sign exit=0

$ codesign --verify --verbose=2 /tmp/.../payload.txt
/tmp/.../payload.txt: valid on disk
/tmp/.../payload.txt: satisfies its Designated Requirement
verify exit=0

$ codesign -dv /tmp/.../payload.txt
Identifier=payload
Format=generic
CodeDirectory v=20100 size=152 flags=0x0(none) hashes=1+2 location=embedded
Signature size=1750
TeamIdentifier=not set
```

Tooling and the real credential state:

```console
$ xcrun notarytool --version
1.1.4 (43)

$ command -v hdiutil
/usr/bin/hdiutil
$ hdiutil
hdiutil: missing verb
Usage: hdiutil <verb> <options>

$ security find-identity -v -p codesigning        # login keychain
     0 valid identities found

$ # credential paths, presence only
/Users/mark/.appstoreconnect/private_keys: absent
/Users/mark/.private_keys: absent
/Users/mark/Library/Developer/Xcode/UserData/Provisioning Profiles: EXISTS (0 entries)
appleid auth item: not found
no ~/Library/Developer/notarytool dir
```

## Observed result

- The **mechanism works end to end**: a temporary keychain was created and unlocked, an RSA-2048
  self-signed cert with the code-signing EKU was generated, imported as PKCS#12, and used to sign a
  file; `codesign --verify` reports "valid on disk" and "satisfies its Designated Requirement".
- `security find-identity -v -p codesigning` reports **0 valid identities**, not 1, because the
  self-signed cert is untrusted (`CSSMERR_TP_NOT_TRUSTED`). Without `-v` the same query reports
  **1 matching identity**. `codesign` accepts the untrusted identity for signing; "valid" in
  `find-identity` means "trusted", which a throwaway self-signed cert is not.
- `openssl pkcs12 -export` needed **`-legacy`** with OpenSSL 3.6.5 so that `security import -f
  pkcs12` could read the archive; the import then succeeded.
- `xcrun notarytool` is present (`1.1.4 (43)`) and `hdiutil` exists at `/usr/bin/hdiutil`.
- The login keychain has **0 Developer ID identities**, there is **no App Store Connect API key**
  in either standard private-key directory, no `notarytool` profile directory, and the
  `com.apple.gs.appleid.auth` keychain item was not found.
- The identity hash above belongs to a deleted throwaway keychain; it is not a usable credential.

## Decision it unblocks

`RE9` can implement `packaging/check-signing.sh` and the release script against a known-good
commands sequence: create/import is not needed in CI (the `.p12` arrives as a secret), but
`find-identity` semantics matter — the gate must check for a **Developer ID Application** identity
(and a Team ID), not merely a non-empty matching-identity list. A self-signed identity must never
satisfy the gate: it signs, but it cannot be notarized and Gatekeeper will not accept it.

`RE9` can also pin `notarytool` usage (`notarytool submit --wait`, `stapler staple`) and the DMG
and PKG steps (the PKG signed with the Developer ID Installer identity; the combined `.p12` carries
both certificates), knowing the tools are installed. It must not treat "codesign succeeded" as
"release is signable".

## BLOCKING: first signed release

`BLOCKING: first signed release` — this host cannot produce a shippable artifact:

- **No Developer ID Application certificate.** `security find-identity -v -p codesigning` returns
  `0 valid identities found`; only a self-signed throwaway identity can be created locally, and it
  cannot be notarized.
- **No notarization credential.** No `APPSTORE_API_KEY_*` material (`.p8`), no `notarytool`
  keychain profile, no Apple-ID app-specific password item.
- Therefore the Phase-0 exit condition "a signed test peer exists on the golden host" (RE5 entry)
  and the RE9 release gate are both unsatisfied here.

Resolution is credential provisioning by the Account Holder (Developer ID Application certificate
exported as `.p12`, App Store Connect API key with notarization rights), then a repeat of this probe
with the real identity. Until then the mechanism is PASS and the deliverable is BLOCKING; no
unsigned or unnotarized release may be cut to work around it.
