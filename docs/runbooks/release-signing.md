# Release signing and notarization — Anton-CU

**Status:** Target (RE9). The CI pipeline and `scripts/release-macos.sh` do not exist yet; this runbook
is the executable procedure they must implement, and the manual fallback for a CI outage. No signing
credential exists in the repo or in the CI secret set. The golden host holds the G2 identity
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` in the non-repo `~/traillens-signing` store
(public path only; no key material or secrets recorded; RD-20, `docs/spikes/17-observation-plane.md`),
which is not the CI credential set; no notarization credential is claimed to exist.

**Decides:** RD-9 (Developer ID Application only; notarized `.app` in a `.dmg` and a `.zip`;
`SHA256SUMS` + minisign; arm64; user-initiated update), with RD-7 (the only egress is a user-initiated
GitHub release download). CI policy and job inventory live in `docs/CI-AND-RELEASE.md` §2–§5 and §10.

**Applies to:** the release host (macOS 14+, arm64, Xcode command-line tools, `minisign`, `gh`
authenticated to `mbuckaway/anton-cu`) and GitHub Actions job `Build and sign` on `macos-15`.

**Companions:** `docs/CI-AND-RELEASE.md` (§5 signing, §7 fail-loud, §8 checklist, §10 rollback);
`docs/ANTON-CU-DESIGN-AND-FLOW.md` §11 (update path) and §13 (supply chain);
`${HOME}/.agents/rules/asc.md`, `${HOME}/.agents/rules/secrets.md`; upstream
`${HOME}/.agents/runbooks/releasing-rust-applications.md` §3–§7 (the Forgejo/`tea` original this file
adapts).

---

## The rules, up front

1. **One certificate: Developer ID Application.** No Developer ID Installer, no `.pkg`, no
   `productsign`, no privileged helper. The release is a signed, notarized, stapled `AntonCU.app`
   inside a `.dmg` and a `.zip`.
2. **Developer ID certificates are created in the Apple Developer Portal, by the Account Holder.**
   `asc certificates create` covers App Store distribution types only; it cannot create a Developer
   ID certificate. Do not try.
3. **Six secrets, one variable, names only.** `DEVELOPER_ID_APPLICATION_P12`,
   `DEVELOPER_ID_APPLICATION_P12_PASSWORD`, `APPSTORE_API_KEY_BASE64`, `APPSTORE_API_KEY_ID`,
   `APPSTORE_API_ISSUER_ID`, `MINISIGN_SECRET_KEY`; `DEVELOPER_ID_APPLICATION_IDENTITY` is a
   **variable**. Never a value in this file, a log, or a PR. On the command line the invariant is
   **never echo, log, or persist** — not "never on a command line": the two `security` passphrases in
   §2 are the sole argv exposure, because those subcommands accept a passphrase no other way.
4. **Missing credential = stop before the build.** `packaging/check-signing.sh` fails first. There is
   no unsigned, unnotarized, or unstapled release.
5. **Sign inside-out, with hardened runtime and a timestamp.** Every Mach-O (service binary, shell
   binary), then the bundle. `--deep` is for *verification*, never for signing.
6. **The entitlements file is empty.** Accessibility, Screen Recording, and Input Monitoring are TCC
   grants, not entitlements (`docs/runbooks/permissions-and-tcc.md`). No `get-task-allow`, no
   `disable-library-validation`, no `allow-*` entitlement without a recorded spike and reason.
7. **Notarize the app, staple the app; sign, notarize, and staple the DMG.** Gatekeeper assesses each
   container. A ticket in the app does not travel to the image.
8. **The distribution zip is made after stapling.** A zip made before stapling ships an app without a
   ticket.
9. **Checksums over every asset, then a minisign signature over the checksum file.** The public key is
   committed (`packaging/minisign.pub`); the secret key is a CI secret, materialized `0600` and deleted
   in the same job.
10. **The tag equals `[workspace.package] version`, is an ancestor of `origin/main`, and its
    `Gate success` check is green.** The guard enforces it, peeling annotated tags before any
    comparison, and a human never overrides it. The tag is also asserted new — no release exists
    under it — or unchanged (a re-run of the same commit).
11. **A tag is immutable.** A bad release is fixed by a new patch tag. Never move, delete, re-push, or
    re-point a tag; never rewrite `Cargo.toml` at tag time. The sole exception is scoped in
    `CI-AND-RELEASE.md` §10 to a tag with **no release under it**, and this runbook never deletes a
    tag at all — it only cuts a new one.
12. **CI publishes.** The manual path below is the same script run by a human, used only during a CI
    outage, with the owner's explicit approval recorded in the release issue. It is never a precedent.

## How to use this file

| You need to… | Read |
|---|---|
| Set up the credentials once | §1 |
| Cut a release through CI (the normal path) | §2 |
| Run the same release by hand during a CI outage | §3 |
| Publish the assets and assert they are attached | §4 |
| Prove the published release installs and runs | §5 |
| Verify someone else's release before installing | §6 |
| Rotate the minisign key | §7 |
| Diagnose a signing/notarization failure | Rules 5–9, §9 gotchas, §10 checklist |

## 1. One-time credentials (owner, once — not automatable)

### 1.1 Confirm the identity

```sh
security find-identity -v -p codesigning
```

Must list `Developer ID Application: <org> (<TEAMID>)`. On the golden host the G2 identity is
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only;
no key material or secrets recorded; RD-20). The CI variable must match the identity available to the
release job; the identity string is public and goes in `DEVELOPER_ID_APPLICATION_IDENTITY`.

### 1.2 Create the Developer ID Application certificate

1. Generate a CSR: `asc certificates csr` (or Keychain Access → Certificate Assistant → Request a
   Certificate from a Certificate Authority → save to disk).
2. In the Apple Developer Portal → Certificates, IDs & Profiles → Certificates, create **Developer ID
   Application**. The Account Holder role is required. **Do not** use `asc certificates create`; the
   App Store Connect API does not create or list Developer ID certificates.
3. Download the `.cer`, import it into the login keychain, and export the certificate **with its
   private key** as a password-protected `.p12` (Keychain Access → right-click → Export). The upstream
   runbook names `asc certificates export` as a packaging alternative; confirm the subcommand exists
   with `asc certificates --help` before relying on it.
4. Record the identity string. It is public: `Developer ID Application: <org> (<TEAMID>)`.
5. Check the Sub-CA — Apple rotated the Developer ID intermediate, and certificates issued from the
   old one expire **2027-02-01**:

```sh
asc certificates list
asc certificates developer-id-check     # flags certificates on the expiring Sub-CA
```

A flagged certificate is re-issued and re-exported well before the date; it is never used past it.

### 1.3 Create the notarization key

App Store Connect → Integrations → API Keys, with the **App Manager** role or higher. Download
`AuthKey_<KEY-ID>.p8` **once** (it cannot be downloaded again), and record the key ID and the issuer
ID. Verify the key resolves:

```sh
asc auth doctor
```

The `.p8` is a secret. It is consumed from the owner's store (or the CI secret) and is never printed.

### 1.4 Create the minisign keypair

```sh
minisign -G -W      # writes minisign.pub and ~/.minisign/minisign.key
```

Commit `packaging/minisign.pub` (the trust root, embedded by the updater). Store the secret key as
`MINISIGN_SECRET_KEY` (base64 of the key file). The secret key never enters the repo.

### 1.5 Register the secret names and the variable

Values are supplied to `gh` on stdin or from the owner's stored file; nothing is pasted into a
transcript. `gh` prompts, hidden, when `--body` is omitted.

```sh
R=mbuckaway/anton-cu
base64 -i "$P12" | gh secret set DEVELOPER_ID_APPLICATION_P12 -R "$R"
gh secret set DEVELOPER_ID_APPLICATION_P12_PASSWORD -R "$R"
base64 -i "$P8"  | gh secret set APPSTORE_API_KEY_BASE64 -R "$R"
gh secret set APPSTORE_API_KEY_ID -R "$R"
gh secret set APPSTORE_API_ISSUER_ID -R "$R"
base64 -i "$MINISIGN_KEY" | gh secret set MINISIGN_SECRET_KEY -R "$R"
gh variable set DEVELOPER_ID_APPLICATION_IDENTITY -R "$R" \
  --body "Developer ID Application: <org> (<TEAMID>)"

gh secret list -R "$R"      # names only; verify presence, never a value
gh variable list -R "$R"
```

### 1.6 Machine-readable backing

| Credential | Kind | Name | Lives in | Never |
|---|---|---|---|---|
| Application certificate + key | secret | `DEVELOPER_ID_APPLICATION_P12` | repo secret (base64 `.p12`) | repo, PR, log; decoded to a `0600` temp file |
| `.p12` password | secret | `DEVELOPER_ID_APPLICATION_P12_PASSWORD` | repo secret | anywhere but the one `security import -P` call (§2) |
| Notarization `.p8` | secret | `APPSTORE_API_KEY_BASE64` | repo secret (base64) | repo, `cat`, `echo` |
| Notarization key ID | secret | `APPSTORE_API_KEY_ID` | repo secret | printed output |
| Notarization issuer ID | secret | `APPSTORE_API_ISSUER_ID` | repo secret | printed output |
| minisign secret key | secret | `MINISIGN_SECRET_KEY` | repo secret (base64) | repo, `0600` temp file survives the step |
| Signer identity | variable | `DEVELOPER_ID_APPLICATION_IDENTITY` | repo variable | — (public signer name) |
| minisign public key | committed | `packaging/minisign.pub` | repo | — (trust root) |

Artifacts a release publishes — exactly four assets:

| Asset | Built from | Verified by |
|---|---|---|
| `anton-cu-<version>-arm64.dmg` | `dist/dmgroot` (the stapled `AntonCU.app` + an `/Applications` symlink) | `hdiutil verify`, `codesign --verify`, `stapler validate`, `spctl --assess --type open --context context:primary-signature` |
| `anton-cu-<version>-arm64.zip` | `ditto` of the **stapled** `AntonCU.app` | `ditto -x -k`, `codesign --verify --deep --strict`, `spctl --assess` |
| `SHA256SUMS` | `shasum -a 256` over the `.dmg` and the `.zip` | `shasum -a 256 -c` |
| `SHA256SUMS.minisig` | `minisign -Sm` over `SHA256SUMS` | `minisign -Vm` |

**Filename note.** The release assets are `anton-cu-<version>-arm64.dmg` and
`anton-cu-<version>-arm64.zip` — the repository/product name `anton-cu`, lowercase, with the
architecture in the name. The app bundle inside both containers stays `AntonCU.app`. This is the one
string used by `ARCHITECTURE.md` §8.1, `CI-AND-RELEASE.md` §5, this runbook, `SHA256SUMS`, and the
updater's asset pattern; `CI-AND-RELEASE.md` O-11 is resolved by it. The DMG volume name stays
`AntonCU <version>`, which is why §6 mounts `/Volumes/AntonCU <version>`.

## 2. The normal path (CI, tag-driven)

Do not run any command in this section by hand for a normal release.

1. **Merge the version bump.** `[workspace.package] version` in the root `Cargo.toml` is `X.Y.Z`,
   merged through a PR. No member crate overrides it.
2. **Confirm the gate.** `Gate success` is green on `origin/main`'s head; `git fetch origin main` and
   confirm the local `main` equals it.
3. **Tag and push.** `git tag -a "vX.Y.Z" -m "Anton-CU X.Y.Z" origin/main && git push origin vX.Y.Z`.
4. **The guard runs first.** `Release guard` peels the annotated tag, asserts tag = workspace version,
   asserts the tag is new (no release under it) or unchanged, asserts ancestor-of-`main`, and asserts
   `Gate success` on the tagged commit. A red guard means nothing was built.
5. **Build and sign.** `Build and sign` imports the certificate into a temporary keychain, materializes
   the notarization key and the minisign key at `0600`, runs `packaging/check-signing.sh`, then
   `scripts/release-macos.sh --sign --version "$VERSION"`.
6. **Publish, then prove.** `Publish release` creates/updates the release and uploads the four assets;
   `Round-trip verify` downloads them from the release and runs §5. The release is green only when
   `Round-trip verify` is green — and `Release success`, the terminal aggregator, is green only when
   both are.

The keychain import, exactly as the job runs it (the login keychain stays in the search list):

```sh
KEYCHAIN_PW="$(openssl rand -hex 24)"          # ephemeral, per run; never printed
KEYCHAIN_PATH="$RUNNER_TEMP/anton-cu.keychain-db"
security create-keychain -p "$KEYCHAIN_PW" "$KEYCHAIN_PATH"
security set-keychain-settings -lut 21600 "$KEYCHAIN_PATH"
security unlock-keychain -p "$KEYCHAIN_PW" "$KEYCHAIN_PATH"
printf '%s' "$DEVELOPER_ID_APPLICATION_P12" | base64 -D -o "$RUNNER_TEMP/app.p12"
chmod 600 "$RUNNER_TEMP/app.p12"               # 0600 from the first write, before anything reads it
security import "$RUNNER_TEMP/app.p12" \
  -P "$DEVELOPER_ID_APPLICATION_P12_PASSWORD" -A -t cert -f pkcs12 -k "$KEYCHAIN_PATH"
security set-key-partition-list -S apple-tool:,apple: -s -k "$KEYCHAIN_PW" "$KEYCHAIN_PATH"
security list-keychains -d user -s "$KEYCHAIN_PATH" "$HOME/Library/Keychains/login.keychain-db"
```

**The two passphrases are the one argv exception, and it is deliberate.** `security create-keychain
-p`, `security unlock-keychain -p`, `security set-key-partition-list -k`, and `security import -P`
accept a passphrase **only** as an argv argument; there is no stdin or file form, so "never on a
command line" is not an invariant this step can honour. The invariant that is enforced is **never
echo, log, or persist**: the keychain password is generated per run and never printed, `set -x` is
banned in the step, the runner is ephemeral (a leaked argv value dies with the job), the `.p12`
password rotates with the certificate, and the decoded `.p12` is `0600` before `security import`
reads it. Everything that has a path form uses it — the `.p8` and the minisign key never appear on a
command line at all.

Then the notarization key and the minisign key:

```sh
printf '%s' "$APPSTORE_API_KEY_BASE64" | base64 -D -o "$RUNNER_TEMP/AuthKey.p8"
chmod 600 "$RUNNER_TEMP/AuthKey.p8"
printf '%s' "$MINISIGN_SECRET_KEY" | base64 -D -o "$RUNNER_TEMP/minisign.key"
chmod 600 "$RUNNER_TEMP/minisign.key"
```

Cleanup, in an `if: always()` step of the same job: `security delete-keychain "$KEYCHAIN_PATH"` and
`rm -f` the p12, the `.p8`, and the minisign key. `continue-on-error: true` is permitted **only** on
this cleanup step; never on a build, sign, or verify step.

## 3. The manual fallback (CI outage only)

Preconditions, all of them: the tree is on `origin/main`'s tagged commit, the tag exists on `origin`,
the guard's assertions hold (tag = version, tag new-or-unchanged, ancestor-of-`main`, `Gate success`
on the commit), and **the owner has approved the manual path in the release issue**.
The operator's machine is the release host, with the certificate in the login keychain.

```sh
# 0. The tag being released; it must equal [workspace.package] version.
TAG="v1.0.0"; VERSION="${TAG#v}"

# 1. Identity present, and matches the variable.
security find-identity -v -p codesigning
printf '%s\n' "${DEVELOPER_ID_APPLICATION_IDENTITY:+SET}"     # prints SET; never the value

# 2. Load the operator's stored credentials into this shell only.
#    The file is 0600, outside the repo, gitignored, and exports five values — the identity, the two
#    notarization IDs, and the two key paths (not the CI secret set).
set -a; . "$HOME/.config/anton-cu/release.env"; set +a

# 3. Preflight: fails on a missing identity, key, tool, or wrong identity string.
packaging/check-signing.sh

# 4. Assemble, sign, notarize, staple, package, checksum, sign.
scripts/release-macos.sh --sign --version "$VERSION"

# 5. The CI contract's §5.9 assertions, by hand (all must hold before publish).
codesign --verify --deep --strict --verbose=2 "dist/AntonCU.app"
codesign -dvvv "dist/AntonCU.app"            # flags=0x10000(runtime); Authority=Developer ID Application: …
spctl --assess --type execute --verbose=4 "dist/AntonCU.app"
xcrun stapler validate "dist/AntonCU.app"
hdiutil verify "dist/anton-cu-$VERSION-arm64.dmg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "dist/anton-cu-$VERSION-arm64.dmg"
(cd dist && shasum -a 256 -c SHA256SUMS)
minisign -Vm dist/SHA256SUMS -p packaging/minisign.pub
# The developer override must be compiled out of this binary (ARCHITECTURE.md §7.3, R-03).
! strings -a "dist/AntonCU.app/Contents/MacOS/anton-cu" | grep -q 'ANTON_CU_ALLOW_UNSIGNED_PEERS'
! strings -a "dist/AntonCU.app/Contents/MacOS/anton-cu" | grep -q 'dev-allow-unsigned'
```

`release.env` holds exactly five entries — the identity, the two notarization IDs, and the two key
paths: `DEVELOPER_ID_APPLICATION_IDENTITY`; `APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`;
`APPSTORE_API_KEY_PATH`, `MINISIGN_SECRET_KEY_PATH`. It does not hold the `.p12` or its password (the
manual path uses the login keychain), and it never holds a value that is echoed. `set -a` is what
exports them to the child process.

Then §4 and §5, by hand. Record every command's exit status and the verification output in the release
issue; a manual release without a recorded round-trip is not a release.

## 4. Publish (the exact commands, shared by CI and the manual path)

```sh
PREV="$(git describe --tags --abbrev=0 "${TAG}^" 2>/dev/null || true)"
if [ -n "$PREV" ]; then git log --format='- %s' "$PREV..$TAG" > NOTES.md
else git log --format='- %s' "$TAG" > NOTES.md; fi

gh release view "$TAG" >/dev/null 2>&1 || gh release create "$TAG" --title "$TAG" --notes-file NOTES.md
gh release upload "$TAG" "dist/anton-cu-$VERSION-arm64.dmg" "dist/anton-cu-$VERSION-arm64.zip" \
  dist/SHA256SUMS dist/SHA256SUMS.minisig --clobber

gh release view "$TAG" --json assets --jq -r '.assets[].name' | sort > /tmp/assets.txt
printf '%s\n' "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.zip" SHA256SUMS SHA256SUMS.minisig \
  | sort | diff -u - /tmp/assets.txt
```

`gh release create` would mint the tag at `$GITHUB_SHA` when none exists. The release guard's dispatch
assertion makes that unreachable; if you are running by hand, confirm the tag is **new** (no release
under it) and that it peels to the commit you built, **before** the create:

```sh
gh release view "$TAG" >/dev/null 2>&1 && { echo "FAIL: $TAG is already published"; exit 1; }
[ "$(git rev-parse "refs/tags/$TAG^{commit}")" = "$(git rev-parse HEAD)" ] || {
  echo "FAIL: $TAG does not peel to this tree's commit"; exit 1; }
```

`^{commit}` is not optional: `git tag -a` creates a tag *object*, so `git rev-parse "refs/tags/$TAG"`
prints the tag object's SHA, which never equals a commit. Peel it — the CI guard does the same.

## 5. Round-trip proof (the only proof that counts)

Run from the repo root (for `packaging/minisign.pub`), against the published release only:

```sh
PUBKEY="$PWD/packaging/minisign.pub"
RT="$(mktemp -d)"; mkdir -p "$RT/mnt"; cd "$RT"
gh release download "$TAG" --dir "$RT"
minisign -Vm SHA256SUMS -p "$PUBKEY"
shasum -a 256 -c SHA256SUMS

hdiutil verify "anton-cu-$VERSION-arm64.dmg"
hdiutil attach -nobrowse -readonly -mountpoint "$RT/mnt" "anton-cu-$VERSION-arm64.dmg"
codesign --verify --deep --strict --verbose=2 "$RT/mnt/AntonCU.app"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
     "$RT/mnt/AntonCU.app/Contents/Info.plist")" = "$VERSION" ]
spctl --assess --type execute --verbose=4 "$RT/mnt/AntonCU.app"
[ "$("$RT/mnt/AntonCU.app/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
hdiutil detach "$RT/mnt"

ditto -x -k "anton-cu-$VERSION-arm64.zip" "$RT/zip"
codesign --verify --deep --strict --verbose=2 "$RT/zip/AntonCU.app"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
     "$RT/zip/AntonCU.app/Contents/Info.plist")" = "$VERSION" ]
spctl --assess --type execute --verbose=4 "$RT/zip/AntonCU.app"
xcrun stapler validate "$RT/zip/AntonCU.app"    # the ticket travelled with the zipped app
[ "$("$RT/zip/AntonCU.app/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]

# Negative 1: a byte-appended artifact fails the digest check.
mkdir "$RT/neg"; cp "anton-cu-$VERSION-arm64.zip" "$RT/neg/"
printf 'x' >> "$RT/neg/anton-cu-$VERSION-arm64.zip"
grep -F " anton-cu-$VERSION-arm64.zip" SHA256SUMS > "$RT/zip.sha256"
if (cd "$RT/neg" && shasum -a 256 -c "$RT/zip.sha256"); then echo FAIL; exit 1; fi

# Negative 2: a modified SHA256SUMS fails the signature.
cp SHA256SUMS "$RT/tampered"; printf '\n' >> "$RT/tampered"
if minisign -Vm "$RT/tampered" -p "$PUBKEY"; then echo FAIL; exit 1; fi
```

`-p <file>` is the public-key **file**; `-P` takes the bare base64 key string, not the file with its
comment line. Use `-p`.

## 6. Verify a release before installing it (anyone, public repo)

```sh
V=1.0.0
gh release download "v$V" -R mbuckaway/anton-cu --dir "/tmp/anton-cu-$V"
cd "/tmp/anton-cu-$V"
curl -fsSL "https://raw.githubusercontent.com/mbuckaway/anton-cu/v$V/packaging/minisign.pub" -o minisign.pub
minisign -Vm SHA256SUMS -p minisign.pub
shasum -a 256 -c SHA256SUMS
hdiutil verify "anton-cu-$V-arm64.dmg"
hdiutil attach -nobrowse -readonly "anton-cu-$V-arm64.dmg"
codesign --verify --deep --strict --verbose=2 "/Volumes/AntonCU $V/AntonCU.app"
spctl --assess --type execute --verbose=4 "/Volumes/AntonCU $V/AntonCU.app"
```

Then drag `AntonCU.app` to `/Applications`. An artifact that fails the signature or a digest is never
installed, and the failure is reported, not worked around.

## 7. Rotating the minisign key

An installed app trusts only the key embedded at its build. Rotation is two releases, never one:

1. Release N embeds the **new** public key and is still signed with the **old** secret key.
2. Release N+1 is signed with the new secret key and keeps the new public key; the old key is retired.

Both releases keep `packaging/minisign.pub` as the trust root for that tag, so an old release always
verifies with its own tag's key.

## 8. Banned here, and why

| Never | Why |
|---|---|
| `asc certificates create` for a Developer ID certificate | the API cannot create Developer ID certs; the portal, Account Holder only |
| Shipping a `.pkg`, a Developer ID Installer cert, or `productsign` | RD-9 drops the `.pkg`; there is no installer and no privileged helper |
| `codesign --deep` as the *signing* command | it re-signs nested code with the wrong order/options; verify with `--deep`, sign inside-out |
| Signing a Mach-O or a bundle without `--options runtime` **and** `--timestamp` | no hardened runtime / no post-expiry validation. A DMG is the exception and not an omission: a disk image is not Mach-O code, `--options runtime` does not apply to it, and the image is signed with `--timestamp` only (`CI-AND-RELEASE.md` §5.5) |
| Entitlements for Accessibility, Screen Recording, or Input Monitoring | they are TCC grants; an entitlement changes nothing and widens the attack surface |
| `get-task-allow` or `disable-library-validation` in a release | debugger attach / unsigned dylib loading; a release never carries them |
| Publishing a signed-but-unnotarized or unstapled artifact | Gatekeeper rejects it on the user's machine |
| Notarizing only the app and not the DMG | Gatekeeper assesses the image itself |
| Making the distribution zip before stapling | the ticket is added after the zip is made; the zip must be re-made |
| `sha256sum` on macOS, `base64 -d` on macOS | the tools are `shasum -a 256` and `base64 -D` (BSD) |
| Editing `Cargo.toml` / `Cargo.lock` at tag time | the release would not be reproducible from committed source |
| Re-tagging a version, or publishing by hand outside the outage fallback | a tag is immutable; CI is the only publish path. Deleting an *unpublished* tag (§10 of `CI-AND-RELEASE.md`) is not a re-tag; this runbook never deletes one |
| Echoing or logging a secret, `set -x` around a secret, or putting a secret on argv | it lands in durable logs and process lists. The only argv use is the two `security` passphrases in §2, both per-run and ephemeral; everything with a path form goes by path |

## 9. Gotchas (each a real symptom, with the fix as the standard)

- **G-1 — `codesign` says `identity not found`.** The `.p12` was never imported, or the variable
  string drifted from `security find-identity -v -p codesigning`. Fix: run
  `packaging/check-signing.sh`; compare the two strings; re-import. Never re-type the identity from
  memory.
- **G-2 — the certificate expires 2027-02-01.** It is on the pre-rotation Developer ID Sub-CA.
  Fix: `asc certificates developer-id-check` before every release; re-issue and re-export if flagged.
- **G-3 — `notarytool` returns `403` or "invalid credentials".** The API key was revoked, or the key
  ID / issuer does not match the `.p8`. Fix: `asc auth doctor`; rotate the secret. Never print the
  `.p8` to compare.
- **G-4 — the notarization verdict is `Invalid` with no visible reason.** Fix: `xcrun notarytool log
  <submission-id> --key "$APPSTORE_API_KEY_PATH" --key-id "$APPSTORE_API_KEY_ID" --issuer
  "$APPSTORE_API_ISSUER_ID"`. The id is in the submit output and in `xcrun notarytool history`.
- **G-5 — `stapler staple` fails.** The submission was not Accepted, or the app changed after
  submission. Fix: re-run the whole sign → submit → staple sequence; never staple a different build.
- **G-6 — Gatekeeper rejects the DMG though the app inside is fine.** The DMG was not signed,
  notarized, and stapled itself. Fix: run §5.5 on the image; `spctl --assess --type open --context
  context:primary-signature`.
- **G-7 — the zip installs but Gatekeeper asks for the internet.** The zip was made before stapling,
  so the ticket is absent. Fix: `ditto` the **stapled** app; never ship the notarization scratch zip.
- **G-8 — `hdiutil` says "no mountable file systems" / the image is corrupt.** The image was created
  from a live or partially written staging directory. Fix: stage `dist/dmgroot` fully, `sync`, then
  `hdiutil create … -ov -format UDZO`; verify with `hdiutil verify`.
- **G-9 — the guard says `tag vX does not equal workspace version Y`.** The bump did not merge, or a
  member crate declares its own version. Fix: read the **root** `[workspace.package] version` (never a
  leaf crate's `version.workspace = true`), bump through a PR, push a new tag. Never rewrite the
  manifest.
- **G-10 — a release run with a green `Publish release` and a red `Round-trip verify`.** The assets
  are bad. Fix: do not re-tag; mark the release `--prerelease`, fix forward with a new patch version.
  The publish job's job is to upload; the round-trip job is the proof.

## 10. Per-unit checklist

**Every release (CI)**

- [ ] Version bumped by its own merged PR; `[workspace.package] version` = the tag without `v`.
- [ ] `Gate success` green on the tagged commit; tag is an ancestor of `origin/main`.
- [ ] The tag is new: `gh release view <tag>` 404s — or this is a re-run of the same tag commit (guard's tag-new-or-unchanged assertion).
- [ ] `Release guard` green (it also peels the annotated tag).
- [ ] `Build and sign` green: `flags=0x10000(runtime)`, the expected `Authority`, notarization Accepted, both staplers validate, `0` hits for `ANTON_CU_ALLOW_UNSIGNED_PEERS`.
- [ ] `Publish release` green; exactly four assets attached.
- [ ] `Round-trip verify` green, including both negative cases.
- [ ] `Release success` green — the terminal aggregator; without it the run has no verdict.
- [ ] Run id, job results, asset names, and round-trip lines recorded in the release issue.

**Every credential change**

- [ ] `security find-identity -v -p codesigning` shows the new identity; the variable matches it.
- [ ] `asc certificates developer-id-check` clean.
- [ ] The new secret is present by name (`gh secret list`); the old one is deleted after one green release.
- [ ] A rehearsal (`workflow_dispatch`, `publish: false`) is green.

**Every manual fallback (outage)**

- [ ] Owner approval recorded in the release issue before the first command.
- [ ] `packaging/check-signing.sh` green; §5.9 assertions all hold.
- [ ] §4 asset assertion passes; §5 round-trip passes.
- [ ] The issue records that the manual path was used and why.

## 11. Keeping this file true

Update this file in the same PR as the underlying fact:

| When this changes | Update |
|---|---|
| A secret or variable name | Rules 3, §1.6, §2, §3, and `CI-AND-RELEASE.md` §2.3 |
| The certificate type, the notarization mechanism, or the artifact set | Rules 1, 5–9, §1, §2, §4, `CI-AND-RELEASE.md` §5–§6, and the RD that authorizes it |
| The identity string format or the team ID | §1.1–§1.2, the variable, and the round-trip's `Authority` assert |
| A tool pin (`minisign`, Xcode, `asc`) | §1, §2, and `CI-AND-RELEASE.md` §2.2 |
| The manual fallback's script or environment contract | §3 and `CI-AND-RELEASE.md` §5.10 |
| The minisign key | §1.4, §7, `packaging/minisign.pub`, and the embedded key in the updater |
