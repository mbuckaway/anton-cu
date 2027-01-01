# Release signing and notarization — Anton-CU

**Status:** Live GitHub release pipeline (`mbuckaway/anton-cu`). `scripts/release-macos.sh`
(`--assemble-only`, `--verify-app`, `--sign`), `scripts/release-negative.sh`,
`packaging/check-signing.sh`, `packaging/AntonCU.entitlements`, `packaging/minisign.pub`,
`Casks/anton-cu.rb` and `.github/workflows/release.yml` exist. The six CI secrets and the two
identity variables (`DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`) are the
credential contract provisioned in the `mbuckaway/anton-cu` GitHub repo (names only; no value
recorded); the combined `.p12` secret already carries both the Developer ID Application and
Developer ID Installer certificate+key. A local signed/notarized/stapled rehearsal on 2026-12-17
succeeded with the G2 identities from `~/traillens-signing` (public path only; no key material or
secrets recorded; RD-20, `docs/spikes/17-observation-plane.md`): the app and DMG were Accepted by the
notary service, stapled, `spctl`-accepted and the checksum signature verified. **PKG is a required
release asset per owner direction 2026-12-17** in addition to the DMG: the release ships four assets
— `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG +
PKG), and `SHA256SUMS.minisig` — and no distribution `.zip` is shipped (owner decision 2026-12-17).
The `.pkg` is signed with the Developer ID Installer identity, notarized and stapled, and installs
`AntonCU.app` to `/Applications`. A tag push (`v*`) publishes; a `workflow_dispatch` with
`publish:false` run as a rehearsal on a branch/ref exercises the GitHub Actions path; a
`workflow_dispatch` with `publish:true` publishes only for an existing tag that peels to the
dispatched commit, is an ancestor of `origin/main`, and has no existing release (it never creates or
moves a tag).
`Publish release` also updates the Homebrew cask and opens a `chore/cask-<version>` PR. The manual fallback is the same script for a CI outage, with owner
approval recorded in the release issue.

**Decides:** RD-9 (Developer ID Application and Developer ID Installer; notarized `.app` in a `.dmg`
and a signed, notarized, stapled `.pkg` installing `AntonCU.app` to `/Applications`, no distribution
`.zip`; `SHA256SUMS` over both containers + `SHA256SUMS.minisig`; arm64; user-initiated update), with
RD-7 (the only egress is a user-initiated GitHub release download). CI policy and job inventory live in
`docs/CI-AND-RELEASE.md` §2–§5 and §10.

**Applies to:** the release host (macOS 14+, arm64, Xcode command-line tools, pinned XcodeGen 2.49.1,
pinned `minisign` 2.0.1, `gh` authenticated to `mbuckaway/anton-cu`) and the GitHub Actions jobs in
`.github/workflows/release.yml` (`Release guard`, `Build and sign`, `Publish release`,
`Round-trip verify`, `Release success`) on `macos-15`; the Homebrew tap `mbuckaway/anton-cu` and
`Casks/anton-cu.rb`.

**Companions:** `docs/CI-AND-RELEASE.md` (§5 signing, §7 fail-loud, §8 checklist, §10 rollback);
`docs/ANTON-CU-DESIGN-AND-FLOW.md` §11 (update path) and §13 (supply chain); `Casks/anton-cu.rb` and
`README.md` (install); `${HOME}/.agents/runbooks/apple-code-signing.md` (certificates, `.p12`,
notarization, troubleshooting); `${HOME}/.agents/runbooks/brew-cask-apt-repo.md` (Homebrew tap/cask
layout, `brew style`, offline `brew audit`, cask PR flow); `${HOME}/.agents/rules/asc.md`,
`${HOME}/.agents/rules/secrets.md`.

**Machine-backed pins:**

| Pin | Value | Recorded in |
|---|---|---|
| Runner label | `macos-15` (GitHub-hosted arm64) for every release job | `.github/workflows/release.yml` |
| `minisign` | `2.0.1`; `minisign-2.0.1-macos.zip` sha256 `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6`; checksum-verified install in `build-sign` and `round-trip`; the Verify steps assert `test "$(minisign -v)" = "minisign 2.0.1"` | `.github/workflows/release.yml`; `docs/CI-AND-RELEASE.md` §2.2 |
| XcodeGen | `2.49.1`; `xcodegen.zip` sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`; checksum-verified install in `build-sign`; the Verify step asserts `test "$(xcodegen --version)" = "Version: 2.49.1"`; `xcodegen generate --spec apps/AntonCU/project.yml` | `.github/workflows/release.yml`; `scripts/release-macos.sh`; `packaging/check-signing.sh` |
| Xcode / Swift | Xcode 16.4, Apple Swift 6.1.2 on `macos-15` (image `20261207.0585`) | `docs/CI-AND-RELEASE.md` §2.2; `.github/workflows/ci.yml` |
| Script interface | `scripts/release-macos.sh --assemble-only --version <v> [--bundle-version <n>]`; `--verify-app <path> [--version <v>] [--bundle-version <n>]`; `--sign --version <v> [--bundle-version <n>]` (preflight `packaging/check-signing.sh`, then assemble) | `scripts/release-macos.sh`; `docs/CI-AND-RELEASE.md` §5.10 |
| Negative harness | `scripts/release-negative.sh [--app <path>] [--signed]` (cases a–e); run by `build-sign` after signing and verification | `scripts/release-negative.sh`; `.github/workflows/release.yml` |
| Bundle / launch-agent contract | Bundle id `io.github.mbuckaway.anton-cu`; bundled plist `AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`; `BundleProgram = Contents/MacOS/anton-cu`; `ProgramArguments = [anton-cu, service]`; no `MachServices` | `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`; `crates/cu-macos/src/launchd.rs`; `apps/AntonCU/project.yml`; `scripts/release-macos.sh` `verify_app` |
| PKG tooling | `pkgbuild --component dist/AntonCU.app --install-location /Applications --identifier io.github.mbuckaway.anton-cu --version "$VERSION" --scripts packaging/pkg-scripts` + rendered `packaging/pkg-distribution.xml` + `productbuild --distribution … --package-path … --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp`; PackageInfo identifier asserted; executable component `Scripts/preinstall` (stops running Anton-CU/legacy KimiCU processes) and `Scripts/postinstall` (links `/usr/local/bin/anton-cu` → `/Applications/AntonCU.app/Contents/MacOS/anton-cu` and restarts the service) declared in the component `PackageInfo` and asserted; cask uninstall `pkgutil: "io.github.mbuckaway.anton-cu"` | `scripts/release-macos.sh` `assert_pkg_identifier` / `assert_pkg_cli_link` / `assert_pkg_stop_running`; `packaging/pkg-scripts/{preinstall,postinstall}`; `packaging/pkg-distribution.xml`; `scripts/verify-release-artifacts.sh pkg`; `Casks/anton-cu.rb` |
| Release assets | `anton-cu-<version>-arm64.dmg`, `anton-cu-<version>-arm64.pkg`, `SHA256SUMS` (two lines: DMG + PKG), `SHA256SUMS.minisig`; no distribution `.zip` | `.github/workflows/release.yml` asset-set diff |
| GitHub credentials | Secrets `DEVELOPER_ID_APPLICATION_P12`, `DEVELOPER_ID_APPLICATION_P12_PASSWORD`, `APPSTORE_API_KEY_BASE64`, `APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`, `MINISIGN_SECRET_KEY`; variables `DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY` | `mbuckaway/anton-cu` repo settings; `docs/CI-AND-RELEASE.md` §2.3 |
| Homebrew cask | `Casks/anton-cu.rb`: arm64, macOS Sonoma, `pkg "anton-cu-#{version}-arm64.pkg"`, `uninstall pkgutil: "io.github.mbuckaway.anton-cu"`; `brew style Casks/anton-cu.rb`; offline `brew audit --cask anton-cu` from a temporary trusted tap | `Casks/anton-cu.rb`; `.github/workflows/release.yml` `publish` |

---

## The rules, up front

1. **Two certificates: Developer ID Application and Developer ID Installer.** The release is a signed,
   notarized, stapled `AntonCU.app` inside a `.dmg`, plus a `.pkg` signed with the Developer ID
   Installer identity, notarized and stapled, that installs `AntonCU.app` to `/Applications`. **PKG is
   now a required release asset per owner direction 2026-12-17**; it carries a `preinstall` script
   that stops any running Anton-CU or legacy KimiCU process and a `postinstall` script that links
   the bundled CLI as `/usr/local/bin/anton-cu` and restarts the service, and no privileged helper.
   No distribution `.zip` is shipped (owner decision 2026-12-17).
2. **Developer ID certificates are created in the Apple Developer Portal, by the Account Holder.**
   `asc certificates create` covers App Store distribution types only; it cannot create a Developer
   ID certificate. Do not try.
3. **Six secrets, two variables, names only.** `DEVELOPER_ID_APPLICATION_P12`,
   `DEVELOPER_ID_APPLICATION_P12_PASSWORD`, `APPSTORE_API_KEY_BASE64`, `APPSTORE_API_KEY_ID`,
   `APPSTORE_API_ISSUER_ID`, `MINISIGN_SECRET_KEY`; `DEVELOPER_ID_APPLICATION_IDENTITY` and
   `DEVELOPER_ID_INSTALLER_IDENTITY` are **variables**. The combined `DEVELOPER_ID_APPLICATION_P12`
   secret already carries both the Developer ID Application and Developer ID Installer
   certificate+key. Never a value in this file, a log, or a PR. On the command line the invariant is
   **never echo, log, or persist** — not "never on a command line": the two `security` passphrases in
   §2 are the signing-step argv exposure, because those subcommands accept a passphrase no other way
   (the `publish` job's cask-update `git push` URL also carries the ephemeral `github.token`; §2 and
   the table in §8 record that exposure).
4. **Missing credential = stop before the build.** `packaging/check-signing.sh` fails first. There is
   no unsigned, unnotarized, or unstapled release.
5. **Sign inside-out, with hardened runtime and a timestamp.** Every Mach-O (service binary, shell
   binary), then the bundle. `--deep` is for *verification*, never for signing.
6. **The entitlements file is empty.** Accessibility, Screen Recording, and Input Monitoring are TCC
   grants, not entitlements (`docs/runbooks/permissions-and-tcc.md`). No `get-task-allow`, no
   `disable-library-validation`, no `allow-*` entitlement without a recorded spike and reason.
7. **Notarize the app, staple the app; sign, notarize, and staple the DMG and the PKG.** Gatekeeper
   assesses each container. A ticket in the app does not travel to the image or the package.
8. **No distribution `.zip` is shipped (owner decision 2026-12-17).** The notarization scratch zip
   is never published; the DMG and the PKG are built from the **stapled** app, so the app ticket is
   present.
9. **Checksums over every asset, then a minisign signature over the checksum file.** The public key is
   committed (`packaging/minisign.pub`); the secret key is a CI secret, materialized `0600` and deleted
   in the same job.
10. **A published tag equals `[workspace.package] version`, is an ancestor of `origin/main`, and
    its `Gate success` check is green.** The guard enforces it, peeling annotated tags before any
    comparison, and a human never overrides it. The tag is also asserted new — no release exists
    under it — or unchanged (a re-run of the same commit, verified against the release's recorded
    tag commit). A `workflow_dispatch` with `publish:false` is a rehearsal on the dispatched ref
    (only the `origin/main` ancestry check is skipped; tag-existence consistency, release immutability
    and `Gate success` still apply, and nothing is published); `publish:true` requires an existing tag
    on `origin` that peels to the dispatched commit, is an ancestor of `origin/main`, and has no
    existing release.
11. **A tag is immutable.** A bad release is fixed by a new patch tag. Never move, delete, re-push, or
    re-point a tag; never rewrite `Cargo.toml` at tag time. The sole exception is scoped in
    `CI-AND-RELEASE.md` §10 to a tag with **no release under it**, and this runbook never deletes a
    tag at all — it only cuts a new one.
12. **CI publishes.** The manual path below is the same script run by a human, used only during a CI
    outage, with the owner's explicit approval recorded in the release issue. It is never a precedent.
13. **The GitHub release workflow updates the Homebrew cask.** `Publish release` rewrites `version`
    and `sha256` in `Casks/anton-cu.rb` from the verified `SHA256SUMS`, gates the cask with
    `brew style` and an offline `brew audit` from a temporary trusted tap, and opens or updates the
    `chore/cask-<version>` PR. No one hand-edits the cask digest.

## How to use this file

| You need to… | Read |
|---|---|
| Set up the credentials once | §1 |
| Cut a release through GitHub Actions (the normal path) | §2 |
| Understand the bundle contract, XcodeGen 2.49.1 pin, and script interface | §2.2–§2.3 |
| Run the same release by hand during a CI outage | §3 |
| Publish the assets and assert they are attached | §4 |
| Update and validate the Homebrew cask | §4.1 |
| Prove the published release installs and runs | §5 |
| Verify someone else's release before installing | §6 |
| Rotate the minisign key | §7 |
| Diagnose a signing/notarization failure | Rules 5–9, §9 gotchas, §10 checklist |

## 1. One-time credentials (owner, once — not automatable)

### 1.1 Confirm both identities

```sh
security find-identity -v -p codesigning
security find-identity -v -p basic
```

The first must list `Developer ID Application: <org> (<TEAMID>)`; the second must list
`Developer ID Installer: <org> (<TEAMID>)`. On the golden host the G2 identities are
`Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` and
`Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` from `~/traillens-signing` (public path only;
no key material or secrets recorded; RD-20). Both CI variables must match the identities available to
the release job; the identity strings are public and go in `DEVELOPER_ID_APPLICATION_IDENTITY` and
`DEVELOPER_ID_INSTALLER_IDENTITY`.

### 1.2 Create the Developer ID Application and Developer ID Installer certificates

1. Generate a CSR: `asc certificates csr` (or Keychain Access → Certificate Assistant → Request a
   Certificate from a Certificate Authority → save to disk).
2. In the Apple Developer Portal → Certificates, IDs & Profiles → Certificates, create **Developer ID
   Application** and **Developer ID Installer**. The Account Holder role is required. **Do not** use
   `asc certificates create`; the App Store Connect API does not create or list Developer ID
   certificates.
3. Download each `.cer`, import it into the login keychain, and export the certificates **with their
   private keys** as password-protected `.p12` material (Keychain Access → right-click → Export). The
   combined `DEVELOPER_ID_APPLICATION_P12` secret already carries both the Developer ID Application
   and Developer ID Installer certificate+key; no second `.p12` secret is needed. The upstream runbook
   names `asc certificates export` as a packaging alternative; confirm the subcommand exists with
   `asc certificates --help` before relying on it.
4. Record both identity strings. They are public: `Developer ID Application: <org> (<TEAMID>)` and
   `Developer ID Installer: <org> (<TEAMID>)`.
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

Use the pinned CLI (`minisign 2.0.1`; check `test "$(minisign -v)" = "minisign 2.0.1"`). On minisign 2.x pass `-E` to force
Ed25519 — without it 2.x defaults to SLH-DSA and writes `SHA256SUMS.minisig2`, which the release
workflow does not look for (`${HOME}/.agents/runbooks/apple-code-signing.md` §6):

```sh
minisign -G -W -E -p packaging/minisign.pub -s "$HOME/.minisign/minisign.key"
```

Commit `packaging/minisign.pub` (the trust root, embedded by the updater from
`crates/cu-service/src/update.rs` `EMBEDDED_PUBLIC_KEY`). Store the secret key as
`MINISIGN_SECRET_KEY` (base64 of the key file). The secret key never enters the repo.

### 1.5 Register the secret names and the variables

Values are supplied to `gh` on stdin or from the owner's stored file; nothing is pasted into a
transcript. `gh` prompts, hidden, when `--body` is omitted. The combined `.p12` secret already
carries both the Developer ID Application and Developer ID Installer certificate+key; no second
`.p12` secret is set.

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
gh variable set DEVELOPER_ID_INSTALLER_IDENTITY -R "$R" \
  --body "Developer ID Installer: <org> (<TEAMID>)"

gh secret list -R "$R"      # names only; verify presence, never a value
gh variable list -R "$R"
```

### 1.6 Machine-readable backing

| Credential | Kind | Name | Lives in | Never |
|---|---|---|---|---|
| Application + Installer certificates + keys | secret | `DEVELOPER_ID_APPLICATION_P12` | repo secret (base64 combined `.p12`) | repo, PR, log; decoded to a `0600` temp file |
| `.p12` password | secret | `DEVELOPER_ID_APPLICATION_P12_PASSWORD` | repo secret | anywhere but the one `security import -P` call (§2) |
| Notarization `.p8` | secret | `APPSTORE_API_KEY_BASE64` | repo secret (base64) | repo, `cat`, `echo` |
| Notarization key ID | secret | `APPSTORE_API_KEY_ID` | repo secret | printed output |
| Notarization issuer ID | secret | `APPSTORE_API_ISSUER_ID` | repo secret | printed output |
| minisign secret key | secret | `MINISIGN_SECRET_KEY` | repo secret (base64) | repo, `0600` temp file survives the step |
| Application signer identity | variable | `DEVELOPER_ID_APPLICATION_IDENTITY` | repo variable | — (public signer name) |
| Installer signer identity | variable | `DEVELOPER_ID_INSTALLER_IDENTITY` | repo variable | — (public signer name) |
| minisign public key | committed | `packaging/minisign.pub` | repo | — (trust root) |

**Defense-in-depth ignore rules (2026-12-28, RT171).** `.gitignore` ignores `*.p12`, `*.p8`,
`*.pem`, `.env` and `.env.*` as defense-in-depth so signing credentials and environment files can
never be staged; no tracked file matches these patterns (`git ls-files` shows no match). Signing
material stays in `~/traillens-signing`, never in the repo. The stale topic remote-tracking refs
were pruned the same day with `git fetch --prune`.

Artifacts a release publishes — **four assets** (PKG is now a required release asset per owner
direction 2026-12-17):

| Asset | Built from | Verified by |
|---|---|---|
| `anton-cu-<version>-arm64.dmg` | `dist/dmgroot` (the stapled `AntonCU.app` + an `/Applications` symlink) | `hdiutil verify`, `codesign --verify`, `stapler validate`, `spctl --assess --type open --context context:primary-signature` |
| `anton-cu-<version>-arm64.pkg` | `pkgbuild --component dist/AntonCU.app --install-location /Applications --identifier io.github.mbuckaway.anton-cu --version "$VERSION" --scripts packaging/pkg-scripts <scratch>/io.github.mbuckaway.anton-cu.pkg`; `sed` renders `packaging/pkg-distribution.xml` with `$VERSION` / `$BUNDLE_VERSION`; `productbuild --distribution <scratch>/Distribution.xml --package-path <scratch> --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp dist/anton-cu-$VERSION-arm64.pkg` (the same stapled app; installs `AntonCU.app` to `/Applications`; `assert_pkg_identifier` confirms the component `PackageInfo` identifier; `assert_pkg_stop_running` confirms the executable component `Scripts/preinstall` stops running Anton-CU/legacy KimiCU processes; `assert_pkg_cli_link` confirms the executable component `Scripts/postinstall` links `/usr/local/bin/anton-cu` and restarts the service — scripts must live in the component package; a product-level `Scripts/` directory is not executed by `installer -pkg`) | `pkgutil --check-signature` (Developer ID Installer), `spctl --assess --type install`, `stapler validate`, `pkgutil --expand-full` payload app signature/version/`anton-cu --version`, component `PackageInfo` identifier `io.github.mbuckaway.anton-cu`, component `Scripts/preinstall` + `Scripts/postinstall` + `<preinstall`/`<postinstall` declaration assertions (`verify-release-artifacts.sh pkg`) |
| `SHA256SUMS` | `shasum -a 256` over the `.dmg` and `.pkg` (two lines) | `shasum -a 256 -c` |
| `SHA256SUMS.minisig` | `minisign -Sm` over `SHA256SUMS` | `minisign -Vm ... -x SHA256SUMS.minisig -p <pubkey>` |

No distribution `.zip` is published (owner decision 2026-12-17); the notarization zip is scratch and
never leaves the signing job. The `.pkg` is signed with the Developer ID Installer identity, notarized
and stapled; it carries no scripts and no privileged helper.

**Filename note.** The release assets follow `anton-cu-<version>-arm64.<ext>` — the repository/product
name `anton-cu`, lowercase, with the architecture in the name — for both the `.dmg` and the `.pkg`.
The app bundle inside both containers stays `AntonCU.app`. This is the naming scheme used by
`ARCHITECTURE.md` §8.1, `CI-AND-RELEASE.md` §5, this runbook, `SHA256SUMS`, and the updater's asset
pattern; `CI-AND-RELEASE.md` O-11 is resolved by it. The DMG volume name stays `AntonCU <version>`,
which is why §6 mounts `/Volumes/AntonCU <version>`; the `.pkg` installs `AntonCU.app` to
`/Applications`.

## 2. The normal path (GitHub Actions, tag-driven)

Do not run any command in this section by hand for a normal release. `.github/workflows/release.yml`
has five jobs in order: `Release guard` (`guard`) → `Build and sign` (`build-sign`) → `Publish
release` (`publish`) → `Round-trip verify` (`round-trip`) → `Release success` (`success`). A release
is green only when `Release success` is green.

### 2.1 Steps

1. **Merge the version bump.** `[workspace.package] version` in the root `Cargo.toml` is `X.Y.Z`,
   merged through a PR. No member crate declares a divergent version. The guard reads the workspace
   version through `cargo metadata --no-deps --format-version 1 --locked` (one unique package version;
   a disagreement fails the guard).
2. **Confirm the gate.** `Gate success` is green on `origin/main`'s head; `git fetch origin main` and
   confirm the local `main` equals it.
3. **Tag and push.** `git tag -a "vX.Y.Z" -m "Anton-CU X.Y.Z" origin/main && git push origin vX.Y.Z`.
   A `workflow_dispatch` run with `version` and `publish: false` is a rehearsal that runs on the
   dispatched branch/ref: `guard` and `build-sign` run, `publish` and `round-trip` are skipped, and
   `Release success` is green only when those two skips are the guard's `publish=false` output. The
   rehearsal branch must have `Gate success` green on the dispatched commit; it does not need to be
   `origin/main`, and no tag or release is created or published.
4. **`Release guard` runs first.** It peels the annotated tag (`refs/tags/<TAG>^{commit}`) when a tag
   exists and asserts tag = workspace version. For `publish:true` (a tag push, or a dispatch with
   `publish:true`) the tag must exist on `origin`, the tagged commit must be an ancestor of
   `origin/main`, and the tag must be new (no release under it) or — only on a tag-push re-run
   (`run_attempt > 1`) — an unchanged re-run of the same tag commit. When a release already exists
   and `run_attempt > 1`, the guard also verifies the tag still points to the original tag commit
   recorded by that release — the `anton-cu-tag-commit: <sha>` marker the publish job writes into the
   release body, or a 40-hex `target_commitish`; a release with neither record fails closed, and a
   moved or re-pushed tag fails. A `workflow_dispatch` against a version that already has a
   published release fails before building, regardless of `publish`, so a dispatch with `publish:true`
   runs only for a new release under an existing tag that peels to the dispatched commit. For a
   `publish:false` rehearsal the dispatched ref is the built commit (a tag, if present, must peel to
   that commit), `publish` stays false, and only the `origin/main` ancestry check is skipped;
   tag-existence consistency, release immutability and `Gate success` still apply. The guard waits
   (bounded 60 × 30 s) for `Gate success`
   on the commit it builds, then writes `tag`, `tag_commit`, `version`, `bundle_version` (`git
   rev-list --count "$TAG_COMMIT"`), and `publish` outputs. A red guard means nothing was built.
5. **`Build and sign`.** On `macos-15`: install pinned `minisign` 2.0.1 (checksum-verified; the
   Verify step asserts `test "$(minisign -v)" = "minisign 2.0.1"`), install pinned XcodeGen 2.49.1
   (checksum-verified; the Verify step asserts `test "$(xcodegen --version)" = "Version: 2.49.1"`),
   smoke-assemble
   with `scripts/release-macos.sh --assemble-only --version 0.0.0`, import the combined `.p12` (which
   carries both the Developer ID Application and Developer ID Installer certificate+key) into a
   temporary keychain, materialize the notarization key and the minisign key at `0600`, run
   `packaging/check-signing.sh` (identities, notarization variables, minisign key path, and the
   `xcodegen`/`minisign`/`notarytool`/`productbuild` tools), then `scripts/release-macos.sh --sign
   --version "$VERSION"` with `BUNDLE_VERSION` set from the guard. It then verifies the signed
   artifacts (§5 and `CI-AND-RELEASE.md` §5.9, including `CFBundleVersion`, `pkgutil
   --check-signature` showing `Developer ID Installer:`, the PKG payload, the checksum file and the
   minisign signature, and the `strings`/`nm` override asserts), runs the unsigned-nested-Mach-O
   negative, runs `scripts/release-negative.sh`, tars `dist/` as the `release-dist` artifact, and in
   an `if: always()` step deletes the temporary keychain and credential files.
6. **`Publish release`.** Creates/updates the GitHub release and uploads the four assets (`.dmg`,
   `.pkg`, `SHA256SUMS`, `SHA256SUMS.minisig`), asserts the exact asset set, then updates the
   Homebrew cask and opens the cask PR (§4.1). It needs `contents: write` and `pull-requests: write`.
7. **`Round-trip verify`.** Downloads only the published assets from the release and runs §5
   (minisign first, then digests; DMG and PKG legs; both negatives). A green `Publish release` proves
   only that four names were uploaded.
8. **`Release success`** is the terminal aggregator (`if: always()`). It checks `guard` and
   `build-sign` are `success`; with `publish=true` it also requires `publish` and `round-trip` to be
   `success`; with `publish=false` (rehearsal) it requires both to be `skipped`. Without it the run
   has no verdict.

### 2.2 The bundle contract (XcodeGen 2.49.1 → `dist/AntonCU.app`)

`--assemble-only` and `--sign` install nothing; both require the pinned XcodeGen archive on `PATH`.
`--assemble-only` checks `xcodegen` directly in `assemble` (dying with `xcodegen not found on PATH`
when it is absent) and never runs `packaging/check-signing.sh`. `--sign` runs
`packaging/check-signing.sh` first (which also requires `xcodegen`), then assembles. CI installs the
archive checksum-verified:

```sh
XCODEGEN_VERSION=2.49.1
XCODEGEN_SHA256=85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
curl -fsSL -o "$RUNNER_TEMP/xcodegen.zip" \
  "https://github.com/yonaskolb/XcodeGen/releases/download/${XCODEGEN_VERSION}/xcodegen.zip"
echo "${XCODEGEN_SHA256}  $RUNNER_TEMP/xcodegen.zip" | shasum -a 256 -c -
unzip -q "$RUNNER_TEMP/xcodegen.zip" -d "$RUNNER_TEMP/xcodegen"
export PATH="$RUNNER_TEMP/xcodegen/xcodegen/bin:$PATH"
test "$(xcodegen --version)" = "Version: 2.49.1"
```

The zip unpacks to `xcodegen/bin/xcodegen` plus `xcodegen/share/xcodegen/SettingPresets`; the binary
resolves its presets relatively. Put `.../xcodegen/bin` on `PATH`; never copy the binary out of that
tree.

`scripts/release-macos.sh --assemble-only --version "$VERSION" [--bundle-version "$BUNDLE_VERSION"]`
is the whole build/assemble contract:

- `cargo build --release --locked --target aarch64-apple-darwin --workspace`;
  `xcodegen generate --spec apps/AntonCU/project.yml`; `xcodebuild -project
  apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU -configuration Release -destination
  'platform=macOS,arch=arm64' -archivePath build/AntonCU.xcarchive archive CODE_SIGNING_ALLOWED=NO
  MARKETING_VERSION="$VERSION" CURRENT_PROJECT_VERSION="$BUNDLE_VERSION"`; `ditto` the archived
  `AntonCU.app` to `dist/AntonCU.app`. The generated `.xcodeproj` and archive are intermediates and
  are never committed.
- `verify_app` asserts both Mach-O files (`Contents/MacOS/anton-cu` and `Contents/MacOS/AntonCU`) are
  arm64-only (`lipo -archs` == `arm64`), `plutil -lint` passes, and the required `Info.plist` values
  are exact: `CFBundleIdentifier=io.github.mbuckaway.anton-cu`, `CFBundleExecutable=AntonCU`,
  `CFBundlePackageType=APPL`, `LSUIElement=true`, `CFBundleShortVersionString=$VERSION`,
  `CFBundleVersion=$BUNDLE_VERSION`, `LSMinimumSystemVersion=14.0`.
- **Bundled launch-agent plist.** Source `apps/AntonCU/Resources/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`
  is copied by `apps/AntonCU/project.yml` (`copyFiles`, destination `wrapper`, subpath
  `Contents/Library/LaunchAgents`) to
  `dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist`.
  `verify_app` lints it and asserts `ProgramArguments:0 = anton-cu`, `ProgramArguments:1 = service`,
  exactly two program arguments, and `BundleProgram = Contents/MacOS/anton-cu` (the service executable
  is bundle-relative; `ProgramArguments` supplies `[anton-cu, service]`). The same contract is frozen
  in `crates/cu-macos/src/launchd.rs` (`LAUNCH_AGENT_LABEL`, `LAUNCH_AGENT_ARGV0`,
  `LAUNCH_AGENT_ARGV1`, `LAUNCH_AGENT_BUNDLE_PROGRAM`, `LAUNCH_AGENT_PLIST_NAME`). The plist also
  has `RunAtLoad=true`, `KeepAlive={SuccessfulExit:false}`, `ProcessType=Interactive`,
  `AssociatedBundleIdentifiers=[io.github.mbuckaway.anton-cu]`, and no `MachServices`.
- The compiled `en.lproj/Localizable.strings` ships and resolves `agents.agent-claude`.
- No unsigned-peer override is compiled in: `strings -a` and `nm -a` on
  `Contents/MacOS/anton-cu` contain neither `ANTON_CU_ALLOW_UNSIGNED_PEERS` nor `dev-allow-unsigned`.
- **`--version` compare.** `verify_app` reads `[workspace.package] version` from the root
  `Cargo.toml` (`WORKSPACE_VERSION`) and asserts the bundled binary's `--version` equals
  `WORKSPACE_VERSION`. The plist `CFBundleShortVersionString` is compared to the `--version` argument
  / `--bundle-version` value instead. This is why the CI smoke `--assemble-only --version 0.0.0`
  passes while the binary reports the real workspace version; on a real release the guard enforces
  `tag without v` = workspace version, so the CI round-trip's `--version` = `$VERSION` assert is the
  same comparison.
- **`--bundle-version`.** `CFBundleVersion` is a monotonic integer string. `--sign` and
  `--assemble-only` accept `--bundle-version <n>` or the `BUNDLE_VERSION` environment variable; when
  omitted they derive `git rev-list --count HEAD`. CI passes the guard's `bundle_version` output
  (`git rev-list --count "$TAG_COMMIT"`). `--verify-app` defaults a missing `--version` /
  `--bundle-version` to the bundle's `Info.plist`.

### 2.3 `scripts/release-macos.sh` and `scripts/release-negative.sh`

`packaging/check-signing.sh` is the preflight (`--sign` runs it before any build): it fails, naming
the missing item and never a value, when either identity variable is empty, when `security
find-identity -v -p codesigning` / `-p basic` does not list the respective identity, when the
notarization key path or minisign key path is empty/unreadable, or when `xcodegen`, `minisign`,
`xcrun notarytool` or `xcrun productbuild` is absent.

| Invocation | Does |
|---|---|
| `scripts/release-macos.sh --assemble-only --version <v> [--bundle-version <n>]` | Build with the XcodeGen 2.49.1 archive path, assemble `dist/AntonCU.app`, run the structural asserts above; no preflight, no signing, no secrets |
| `scripts/release-macos.sh --verify-app <path> [--version <v>] [--bundle-version <n>]` | Run the same structural asserts against an existing bundle; no build, no sign; omitted versions come from the bundle's `Info.plist`; the binary `--version` still compares against the workspace version |
| `scripts/release-macos.sh --sign --version <v> [--bundle-version <n>]` | Run the preflight `packaging/check-signing.sh`, then assemble, sign every nested Mach-O (`--options runtime --timestamp --identifier io.github.mbuckaway.anton-cu`, asserted; the UDS peer gate rejects a nested helper whose `kSecCodeInfoIdentifier` does not match the app bundle id) then the bundle, notarize and staple the app, build/sign/notarize/staple the DMG, build the component (`pkgbuild --component ... --scripts packaging/pkg-scripts`) and product (`productbuild --distribution <rendered packaging/pkg-distribution.xml> --package-path ... --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp`) PKG / assert the component PackageInfo identifier, the component `Scripts/preinstall` stop-running logic and the component `Scripts/postinstall` CLI link + service kickstart / notarize and staple the PKG, write `SHA256SUMS` over the DMG and PKG, sign it with `minisign -Sm`, and write `SHA256SUMS.minisig` |

`scripts/release-negative.sh [--app <path>] [--signed]` is the negative harness run by `build-sign`
after the signed artifacts are verified. It resolves a baseline (`--app <path>`, else an existing
`dist/AntonCU.app` that `--verify-app` accepts, else `scripts/release-macos.sh --assemble-only
--version 0.0.0`), requires the baseline to pass `--verify-app`, then mutates temporary copies:

- **a** — replaces `Contents/MacOS/anton-cu` with an `x86_64` Mach-O built by `clang -arch x86_64`;
  `--verify-app` fails `not arm64-only`.
- **b** — deletes `LSUIElement` from `Info.plist`; `--verify-app` fails on `LSUIElement`.
- **c** — deletes the bundled launch-agent plist; `--verify-app` fails `launch-agent plist missing`.
- **d** — replaces `Contents/MacOS/anton-cu` in a signed bundle with the unsigned cargo build; `codesign
  --verify --deep --strict` fails. It runs when the baseline is signed, `DEVELOPER_ID_APPLICATION_IDENTITY`
  is set, or `--signed` is passed (the last dies if neither a signed bundle nor an identity exists);
  otherwise it is skipped with a message, and `build-sign` has a signed bundle and runs it.
- **e** — proves the workflow's `grep -q 'Developer ID Installer:'` check rejects a sample signed by
  `Developer ID Application`.

### 2.4 Keychain, notarization key, and minisign key

The keychain import, exactly as the job runs it (the login keychain stays in the search list; the
single combined `.p12` makes both signing identities available):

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

**The two passphrases are the required argv exception, and it is deliberate.** `security create-keychain
-p`, `security unlock-keychain -p`, `security set-key-partition-list -k`, and `security import -P`
accept a passphrase **only** as an argv argument; there is no stdin or file form, so "never on a
command line" is not an invariant this step can honour. The invariant that is enforced is **never
echo, log, or persist**: the keychain password is generated per run and never printed, `set -x` is
banned in the step, the runner is ephemeral (a leaked argv value dies with the job), the `.p12`
password rotates with the certificate, and the decoded `.p12` is `0600` before `security import`
reads it. Everything that has a path form uses it — the `.p8` and the minisign key never appear on a
command line at all. One further argv exposure exists outside this signing step: the `publish` job's
cask-update step passes the ephemeral `github.token` in the `git push` URL
(`https://x-access-token:${GH_TOKEN}@github.com/...`, `.github/workflows/release.yml:436-438`); the
token is masked in logs and dies with the ephemeral runner, and this is recorded as a known point for
the release-workflow hardening config (RT139) if unchanged.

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
The operator's machine is the release host, with the XcodeGen 2.49.1 archive and `minisign` 2.0.1 on
`PATH`, the certificate in the login keychain, and `gh` authenticated to `mbuckaway/anton-cu`. The
script runs the same assembly, signing, notarization, packaging, checksum and minisign steps as CI.

```sh
# 0. The tag being released; it must equal [workspace.package] version.
TAG="v1.0.0"; VERSION="${TAG#v}"
BUNDLE_VERSION="$(git rev-list --count HEAD)"        # CFBundleVersion: commit count, as the guard computes

# 1. Identities present, and match the variables.
security find-identity -v -p codesigning
security find-identity -v -p basic
printf '%s\n' "${DEVELOPER_ID_APPLICATION_IDENTITY:+SET}"       # prints SET; never the value
printf '%s\n' "${DEVELOPER_ID_INSTALLER_IDENTITY:+SET}"         # prints SET; never the value
xcodegen --version                                              # Version: 2.49.1
minisign -v                                                     # 2.0.1

# 2. Load the operator's stored credentials into this shell only.
#    The file is 0600, outside the repo, gitignored, and exports six values — the two identities,
#    the two notarization IDs, and the two key paths (not the CI secret set).
set -a; . "$HOME/.config/anton-cu/release.env"; set +a

# 3. Preflight: fails on a missing identity, key, tool, or wrong identity string.
packaging/check-signing.sh

# 4. Assemble, sign, notarize, staple, package, checksum, sign.
scripts/release-macos.sh --sign --version "$VERSION" --bundle-version "$BUNDLE_VERSION"

# 5. The CI contract's §5.9 assertions, by hand (all must hold before publish).
codesign --verify --deep --strict --verbose=2 "dist/AntonCU.app"
codesign -dvvv "dist/AntonCU.app" 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv "dist/AntonCU.app" 2>&1 | grep -q 'Authority=Developer ID Application:'
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "dist/AntonCU.app/Contents/Info.plist")" = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "dist/AntonCU.app/Contents/Info.plist")" = "$BUNDLE_VERSION" ]
[ "$("dist/AntonCU.app/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
spctl --assess --type execute --verbose=4 "dist/AntonCU.app"
xcrun stapler validate "dist/AntonCU.app"
hdiutil verify "dist/anton-cu-$VERSION-arm64.dmg"
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "dist/anton-cu-$VERSION-arm64.dmg"
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg"   # Developer ID Installer: …
pkgutil --check-signature "dist/anton-cu-$VERSION-arm64.pkg" | grep -q 'Developer ID Installer:'
xcrun stapler validate "dist/anton-cu-$VERSION-arm64.pkg"
spctl --assess --type install -vv "dist/anton-cu-$VERSION-arm64.pkg"
PKG_CHECK="$(mktemp -d)"
pkgutil --expand-full "dist/anton-cu-$VERSION-arm64.pkg" "$PKG_CHECK/pkg"
PKG_APP="$(find "$PKG_CHECK/pkg" -type d -name AntonCU.app -print -quit)"
[ -n "$PKG_APP" ]
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$PKG_APP/Contents/Info.plist")" = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' "$PKG_APP/Contents/Info.plist")" = "$BUNDLE_VERSION" ]
[ "$("$PKG_APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
PKG_INFO="$(find "$PKG_CHECK/pkg" -type f -name PackageInfo -print -quit)"
[ -n "$PKG_INFO" ]
grep -q 'identifier="io.github.mbuckaway.anton-cu"' "$PKG_INFO"
rm -rf "$PKG_CHECK"
(cd dist && shasum -a 256 -c SHA256SUMS)
minisign -Vm dist/SHA256SUMS -x dist/SHA256SUMS.minisig -p packaging/minisign.pub
# The developer override must be compiled out of this binary (ARCHITECTURE.md §7.3, R-03).
for needle in ANTON_CU_ALLOW_UNSIGNED_PEERS dev-allow-unsigned; do
  [ "$(strings -a "dist/AntonCU.app/Contents/MacOS/anton-cu" | grep -c -F "$needle" || true)" = "0" ]
  [ "$(nm -a "dist/AntonCU.app/Contents/MacOS/anton-cu" | grep -c -F "$needle" || true)" = "0" ]
done
```

`release.env` holds exactly six entries — the two identities, the two notarization IDs, and the two
key paths: `DEVELOPER_ID_APPLICATION_IDENTITY`, `DEVELOPER_ID_INSTALLER_IDENTITY`;
`APPSTORE_API_KEY_ID`, `APPSTORE_API_ISSUER_ID`; `APPSTORE_API_KEY_PATH`,
`MINISIGN_SECRET_KEY_PATH`. It does not hold the `.p12` or its password (the manual path uses the
login keychain, where the combined `.p12` already makes both identities available), and it never
holds a value that is echoed. `set -a` is what exports them to the child process.

Then §4 and §5, by hand, including the cask update (§4.1). Record every command's exit status and
the verification output in the release issue; a manual release without a recorded round-trip is not
a release.

## 4. Publish (the exact commands, shared by CI and the manual path)

```sh
PREV="$(git describe --tags --abbrev=0 "${TAG}^" 2>/dev/null || true)"
if [ -n "$PREV" ]; then git log --format='- %s' "$PREV..$TAG" > NOTES.md
else git log --format='- %s' "$TAG" > NOTES.md; fi
# Record the tag commit in the release body so a re-run can prove the tag was not re-pointed
# (guard step 3 reads this marker, or a 40-hex target_commitish).
TAG_COMMIT="$(git rev-parse "refs/tags/$TAG^{commit}")"
printf '\n<!-- anton-cu-tag-commit: %s -->\n' "$TAG_COMMIT" >> NOTES.md

gh release view "$TAG" >/dev/null 2>&1 || gh release create "$TAG" --title "$TAG" --notes-file NOTES.md
gh release upload "$TAG" "dist/anton-cu-$VERSION-arm64.dmg" \
  "dist/anton-cu-$VERSION-arm64.pkg" dist/SHA256SUMS dist/SHA256SUMS.minisig --clobber

gh release view "$TAG" --json assets --jq '.assets[].name' | sort > /tmp/assets.txt
printf '%s\n' "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg" \
  SHA256SUMS SHA256SUMS.minisig \
  | sort | diff -u - /tmp/assets.txt
```

`gh release create` would mint the tag at `$GITHUB_SHA` when none exists. The release guard makes
that unreachable: `publish:true` requires the tag to exist on `origin` and peel to the commit being
released, while a `publish:false` rehearsal skips `publish` and `round-trip` entirely. If you are
running by hand, confirm the tag is **new** (no release under it) and that it peels to the commit
you built, **before** the create:

```sh
gh release view "$TAG" >/dev/null 2>&1 && { echo "FAIL: $TAG is already published"; exit 1; }
[ "$(git rev-parse "refs/tags/$TAG^{commit}")" = "$(git rev-parse HEAD)" ] || {
  echo "FAIL: $TAG does not peel to this tree's commit"; exit 1; }
```

`^{commit}` is not optional: `git tag -a` creates a tag *object*, so `git rev-parse "refs/tags/$TAG"`
prints the tag object's SHA, which never equals a commit. Peel it — the CI guard does the same.

`--jq` takes the jq expression directly; there is no `-r` flag there, and passing one makes `gh`
consume `-r` as the expression and the quoted string as a second positional argument (`accepts at
most 1 arg(s), received 2`). The `v0.9.0` publish job failed on the stray `-r` right after the
four assets uploaded; fixed in PR #44 (squash `76b0823`; corrected 2026-12-29, see the `v0.9.2`
release rehearsal record).

### 4.1 Homebrew cask (published by the same job)

The repository is a Homebrew tap and carries `Casks/anton-cu.rb`. The cask installs the signed,
notarized `.pkg` into `/Applications` and uninstalls by its package receipt:

```sh
# Tap with the explicit URL, trust the tap, then install (Homebrew tap trust,
# introduced in Homebrew 5 and enforced by default since Homebrew 6.0.0):
brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu
brew trust mbuckaway/anton-cu
brew install --cask anton-cu
brew upgrade --cask anton-cu
brew uninstall --cask anton-cu     # removes the app and its pkg receipt io.github.mbuckaway.anton-cu
```

The three-part shorthand `brew install --cask mbuckaway/anton-cu/anton-cu` does **not** work:
Homebrew maps `user/repo/cask` to `github.com/user/homebrew-repo`, and `mbuckaway/homebrew-anton-cu`
does not exist, so only the explicit-URL tap above resolves the cask (corrected 2026-12-28, RT168;
the earlier claim that the shorthand auto-taps was wrong).

`Casks/anton-cu.rb` declares `depends_on arch: :arm64`, `depends_on macos: :sonoma`,
`pkg "anton-cu-#{version}-arm64.pkg"`, `uninstall pkgutil: "io.github.mbuckaway.anton-cu"`, a
`livecheck` with `url :url` / `strategy :github_latest`, and caveats that state the first-run launch
agent and the manual Accessibility/Screen Recording grants (no `sudo`). The receipt identifier is
what `scripts/release-macos.sh` asserts with `assert_pkg_identifier` from the PKG's `PackageInfo`
(`productbuild --identifier io.github.mbuckaway.anton-cu`).

`Publish release` updates the cask after the four assets are attached, using the already-verified
`SHA256SUMS`:

```sh
(cd dist && shasum -a 256 -c SHA256SUMS)
pkg="anton-cu-${VERSION}-arm64.pkg"
sha="$(awk -v name="$pkg" '$2 == name { print $1 }' dist/SHA256SUMS)"
case "$sha" in ""|*[!0-9a-f]*) echo "FAIL: invalid PKG sha256: $sha"; exit 1 ;; esac
[ "${#sha}" = "64" ]

sed -i '' -E "s/^  version \".*\"$/  version \"${VERSION}\"/" Casks/anton-cu.rb
sed -i '' -E "s/^  sha256 .*$/  sha256 \"${sha}\"/" Casks/anton-cu.rb
grep -Fx "  version \"${VERSION}\"" Casks/anton-cu.rb
grep -Fx "  sha256 \"${sha}\"" Casks/anton-cu.rb
brew style Casks/anton-cu.rb
```

Then it audits the cask **offline** from a temporary trusted tap (no `--online`; trust stays in
`RUNNER_TEMP`):

```sh
TAP_ROOT="$RUNNER_TEMP/cask-tap"
rm -rf "$TAP_ROOT"; mkdir -p "$TAP_ROOT/Casks"
cp Casks/anton-cu.rb "$TAP_ROOT/Casks/anton-cu.rb"
git -C "$TAP_ROOT" init -q
git -C "$TAP_ROOT" add Casks/anton-cu.rb
git -C "$TAP_ROOT" -c user.name=release -c user.email=release@example.invalid commit -qm "cask"
brew untap mbuckaway/anton-cu >/dev/null 2>&1 || true
mkdir -p "$RUNNER_TEMP/homebrew-config"
export XDG_CONFIG_HOME="$RUNNER_TEMP/homebrew-config"
brew tap --custom-remote mbuckaway/anton-cu "file://$TAP_ROOT"
brew trust --tap mbuckaway/anton-cu
brew audit --cask anton-cu
brew untap mbuckaway/anton-cu
```

If the cask diff is non-empty, the job commits it on `chore/cask-<version>`, force-pushes that
branch, and creates or edits the PR to `main` (`gh pr create --base main --head "$BRANCH"`; it needs
`contents: write` and `pull-requests: write`). A cask already recording the version is a no-op. No
one hand-edits `Casks/anton-cu.rb` for a release.

The repository must allow GitHub Actions to create pull requests: `can_approve_pull_request_reviews`
must be `true` (`PUT /repos/mbuckaway/anton-cu/actions/permissions/workflow`) while
`default_workflow_permissions` stays `read`, or `gh pr create` fails with `GitHub Actions is not
permitted to create or approve pull requests (createPullRequest)` (the `v0.9.1` publish failure). A
PR opened with `GITHUB_TOKEN` holds its `pull_request` CI run in `action_required` until a
maintainer approves the run (`POST /repos/mbuckaway/anton-cu/actions/runs/<run-id>/approve`); wait
for `Gate success` on the PR head, squash-merge, and delete the `chore/cask-<version>` branch
(recorded 2026-12-29 in the `v0.9.2` release rehearsal record).

## 5. Round-trip proof (the only proof that counts)

Run from the repo root (for `packaging/minisign.pub`), against the published release only:

```sh
PUBKEY="$PWD/packaging/minisign.pub"
RT="$(mktemp -d)"; mkdir -p "$RT/mnt" "$RT/pkg"; cd "$RT"
gh release download "$TAG" --repo mbuckaway/anton-cu --dir "$RT"
# Signature first, then digests. Never trust the order.
minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p "$PUBKEY"
shasum -a 256 -c SHA256SUMS

# DMG leg
hdiutil verify "anton-cu-$VERSION-arm64.dmg"
hdiutil attach -nobrowse -readonly -mountpoint "$RT/mnt" "anton-cu-$VERSION-arm64.dmg"
codesign --verify --deep --strict --verbose=2 "$RT/mnt/AntonCU.app"
codesign -dvvv "$RT/mnt/AntonCU.app" 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv "$RT/mnt/AntonCU.app" 2>&1 | grep -q 'Authority=Developer ID Application:'
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
     "$RT/mnt/AntonCU.app/Contents/Info.plist")" = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' \
     "$RT/mnt/AntonCU.app/Contents/Info.plist")" = "$BUNDLE_VERSION" ]
spctl --assess --type execute --verbose=4 "$RT/mnt/AntonCU.app"
xcrun stapler validate "$RT/mnt/AntonCU.app"
[ "$("$RT/mnt/AntonCU.app/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
hdiutil detach "$RT/mnt"
xcrun stapler validate "anton-cu-$VERSION-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "anton-cu-$VERSION-arm64.dmg"

# PKG leg
pkgutil --check-signature "anton-cu-$VERSION-arm64.pkg"     # Developer ID Installer: …
pkgutil --check-signature "anton-cu-$VERSION-arm64.pkg" | grep -q 'Developer ID Installer:'
spctl --assess --type install -vv "anton-cu-$VERSION-arm64.pkg"
xcrun stapler validate "anton-cu-$VERSION-arm64.pkg"
pkgutil --expand-full "anton-cu-$VERSION-arm64.pkg" "$RT/pkg"
PKG_APP="$(find "$RT/pkg" -type d -name AntonCU.app -print -quit)"
[ -n "$PKG_APP" ]
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
codesign -dvvv "$PKG_APP" 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv "$PKG_APP" 2>&1 | grep -q 'Authority=Developer ID Application:'
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' \
     "$PKG_APP/Contents/Info.plist")" = "$VERSION" ]
[ "$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' \
     "$PKG_APP/Contents/Info.plist")" = "$BUNDLE_VERSION" ]
[ "$("$PKG_APP/Contents/MacOS/anton-cu" --version)" = "$VERSION" ]
PKG_INFO="$(find "$RT/pkg" -type f -name PackageInfo -print -quit)"
[ -n "$PKG_INFO" ]
grep -q 'identifier="io.github.mbuckaway.anton-cu"' "$PKG_INFO"

# Negative 1: a byte-appended artifact fails the digest check (both containers).
for a in "anton-cu-$VERSION-arm64.dmg" "anton-cu-$VERSION-arm64.pkg"; do
  rm -rf "$RT/neg"; mkdir "$RT/neg"; cp "$a" "$RT/neg/"
  printf 'x' >> "$RT/neg/$a"
  grep -F " $a" SHA256SUMS > "$RT/one.sha256"
  if (cd "$RT/neg" && shasum -a 256 -c "$RT/one.sha256"); then echo FAIL; exit 1; fi
done

# Negative 2: a modified SHA256SUMS must fail against the real signature (non-vacuous:
# pass the published signature explicitly with -x; a byte-different file cannot verify).
cp SHA256SUMS "$RT/tampered-SHA256SUMS"; printf '\n' >> "$RT/tampered-SHA256SUMS"
if minisign -Vm "$RT/tampered-SHA256SUMS" -x SHA256SUMS.minisig -p "$PUBKEY"; then
  echo FAIL; exit 1; fi
```

`-p <file>` is the public-key **file**; `-P` takes the bare base64 key string, not the file with its
comment line. Use `-p`. `-x` names the signature file explicitly, so the modified checksum is tested
against the published signature rather than failing because no `.minisig` file exists beside the
tampered copy. The workflow's `round-trip` job performs the same non-vacuous check with no sidecar
copy: it copies `SHA256SUMS` to `tampered-SHA256SUMS`, appends a newline, and runs
`minisign -Vm "$RT/tampered-SHA256SUMS" -x SHA256SUMS.minisig -p
"$GITHUB_WORKSPACE/packaging/minisign.pub"`. There is no `tampered-SHA256SUMS.minisig` beside the
copy, so the check cannot pass through a misplaced sidecar.

`--repo` is explicit because the snippet `cd`s into `$RT`, outside the checkout, so `gh` cannot infer
the repository from git (`failed to run git: fatal: not a git repository`); the `round-trip` job
passes `--repo "$GITHUB_REPOSITORY"` for the same reason (the `v0.9.1` round-trip failure, fixed in
PR #47, squash `3d5a6ba`; corrected 2026-12-29).

## 6. Verify a release before installing it (anyone, public repo)

```sh
V=1.0.0
gh release download "v$V" -R mbuckaway/anton-cu --dir "/tmp/anton-cu-$V"
cd "/tmp/anton-cu-$V"
curl -fsSL "https://raw.githubusercontent.com/mbuckaway/anton-cu/v$V/packaging/minisign.pub" -o minisign.pub
minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p minisign.pub
shasum -a 256 -c SHA256SUMS

# DMG
hdiutil verify "anton-cu-$V-arm64.dmg"
hdiutil attach -nobrowse -readonly "anton-cu-$V-arm64.dmg"
codesign --verify --deep --strict --verbose=2 "/Volumes/AntonCU $V/AntonCU.app"
codesign -dvvv "/Volumes/AntonCU $V/AntonCU.app" 2>&1 | grep -q 'flags=0x10000(runtime)'
codesign -dvvv "/Volumes/AntonCU $V/AntonCU.app" 2>&1 | grep -q 'Authority=Developer ID Application:'
spctl --assess --type execute --verbose=4 "/Volumes/AntonCU $V/AntonCU.app"
xcrun stapler validate "/Volumes/AntonCU $V/AntonCU.app"
xcrun stapler validate "anton-cu-$V-arm64.dmg"
spctl --assess --type open --context context:primary-signature -vv "anton-cu-$V-arm64.dmg"

# PKG
pkgutil --check-signature "anton-cu-$V-arm64.pkg"
pkgutil --check-signature "anton-cu-$V-arm64.pkg" | grep -q 'Developer ID Installer:'
spctl --assess --type install -vv "anton-cu-$V-arm64.pkg"
xcrun stapler validate "anton-cu-$V-arm64.pkg"
mkdir -p "/tmp/anton-cu-$V/pkg"
pkgutil --expand-full "anton-cu-$V-arm64.pkg" "/tmp/anton-cu-$V/pkg"
PKG_APP="$(find "/tmp/anton-cu-$V/pkg" -name AntonCU.app -type d -print -quit)"
codesign --verify --deep --strict --verbose=2 "$PKG_APP"
spctl --assess --type execute --verbose=4 "$PKG_APP"
PKG_INFO="$(find "/tmp/anton-cu-$V/pkg" -type f -name PackageInfo -print -quit)"
grep -q 'identifier="io.github.mbuckaway.anton-cu"' "$PKG_INFO"
```

Then drag `AntonCU.app` from the mounted DMG to `/Applications`, or run the verified `.pkg` (which
installs `AntonCU.app` to `/Applications`). An artifact that fails the signature or a digest is never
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
| Signing the `.pkg` with the Developer ID Application identity (or an ad-hoc/untrusted certificate) | the package must carry the Developer ID Installer signature (`pkgutil --check-signature`); `DEVELOPER_ID_INSTALLER_IDENTITY` and the combined `.p12` supply it |
| Signing or building the `.pkg` without `--identifier io.github.mbuckaway.anton-cu` and `--version "$VERSION"` | the Homebrew cask uninstalls by `pkgutil: "io.github.mbuckaway.anton-cu"`; `scripts/release-macos.sh` asserts the `PackageInfo` identifier and the workflow verifies the PKG payload |
| Shipping a `.pkg` with scripts, a privileged helper or without notarization/staple | PKG is a required release asset per owner direction 2026-12-17; it installs `AntonCU.app` to `/Applications`, is notarized and stapled, and carries no scripts or helper |
| A floating `brew install xcodegen` or an unchecked XcodeGen archive | XcodeGen is pinned at 2.49.1 with sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b`; a floating formula generates the project with a tool nobody chose |
| Hand-editing the cask digest or skipping the offline `brew audit` | `Publish release` writes `version`/`sha256` from the verified `SHA256SUMS`, gates with `brew style`, and audits offline from a temporary trusted tap; the cask PR is the only cask change |
| `codesign --deep` as the *signing* command | it re-signs nested code with the wrong order/options; verify with `--deep`, sign inside-out |
| Signing a Mach-O or a bundle without `--options runtime` **and** `--timestamp` | no hardened runtime / no post-expiry validation. A DMG is the exception and not an omission: a disk image is not Mach-O code, `--options runtime` does not apply to it, and the image is signed with `--timestamp` only (`CI-AND-RELEASE.md` §5.5). A PKG is not Mach-O code either: it is signed by `productbuild` with the Developer ID Installer identity and a timestamp (§5.5.1) |
| Entitlements for Accessibility, Screen Recording, or Input Monitoring | they are TCC grants; an entitlement changes nothing and widens the attack surface |
| `get-task-allow` or `disable-library-validation` in a release | debugger attach / unsigned dylib loading; a release never carries them |
| Publishing a signed-but-unnotarized or unstapled artifact | Gatekeeper rejects it on the user's machine |
| Notarizing only the app and not the DMG or PKG | Gatekeeper assesses each container itself |
| Publishing a distribution `.zip` (or building the DMG or PKG from an unstapled app) | no distribution `.zip` is shipped (owner decision 2026-12-17); an unstapled app lacks its ticket — staple it before building the DMG and PKG |
| `sha256sum` on macOS, `base64 -d` on macOS | the tools are `shasum -a 256` and `base64 -D` (BSD) |
| Editing `Cargo.toml` / `Cargo.lock` at tag time | the release would not be reproducible from committed source |
| Re-tagging a version, or publishing by hand outside the outage fallback | a tag is immutable; CI is the only publish path. Deleting an *unpublished* tag (§10 of `CI-AND-RELEASE.md`) is not a re-tag; this runbook never deletes one |
| Echoing or logging a secret, `set -x` around a secret, or putting a secret on argv | it lands in durable logs and process lists. The argv uses are the two `security` passphrases in §2, both per-run and ephemeral, and the `publish` job's cask-update `git push` URL carrying the ephemeral `github.token` (`https://x-access-token:${GH_TOKEN}@…`, `release.yml:436-438`; masked in logs, dies with the job) — a known point for the RT139 release-workflow hardening config if unchanged; everything with a path form goes by path |

## 9. Gotchas (each a real symptom, with the fix as the standard)

- **G-1 — `codesign` or the preflight says `identity not found`.** The combined `.p12` was never
  imported, or an identity variable drifted from `security find-identity -v -p codesigning` (app) or
  `-p basic` (installer). Fix: run `packaging/check-signing.sh`; compare the strings; re-import the
  combined `.p12` (it carries both certificates). Never re-type an identity from memory.
- **G-2 — a certificate expires 2027-02-01.** It is on the pre-rotation Developer ID Sub-CA.
  Fix: `asc certificates developer-id-check` before every release; re-issue and re-export if flagged.
  The check lists the account's certificates, not only the signing keychain's: a flagged legacy
  Sub-CA certificate in the account while the signing keychain's Application and Installer
  certificates are G2 (expire 2027-12-22) does not affect the signing identity (see the `v0.9.2`
  release rehearsal record, 2026-12-29).
- **G-3 — `notarytool` returns `403` or "invalid credentials".** The API key was revoked, or the key
  ID / issuer does not match the `.p8`. Fix: `asc auth doctor`; rotate the secret. Never print the
  `.p8` to compare.
- **G-4 — the notarization verdict is `Invalid` with no visible reason.** Fix: `xcrun notarytool log
  <submission-id> --key "$APPSTORE_API_KEY_PATH" --key-id "$APPSTORE_API_KEY_ID" --issuer
  "$APPSTORE_API_ISSUER_ID"`. The id is in the submit output and in `xcrun notarytool history`.
- **G-5 — `stapler staple` fails.** The submission was not Accepted, or the app/DMG/PKG changed
  after submission. Fix: re-run the whole sign → submit → staple sequence; never staple a different
  build.
- **G-6 — Gatekeeper rejects the DMG or PKG though the app inside is fine.** The container was not
  signed, notarized, and stapled itself. Fix: run §5.5 on the image (`spctl --assess --type open
  --context context:primary-signature`) or §5.5.1 on the package (`spctl --assess --type install`,
  `pkgutil --check-signature`).
- **G-7 — the DMG or PKG installs but Gatekeeper asks for the internet (or rejects the app).** The
  app was not stapled before the container was built, so its ticket is absent. Fix: staple the app
  first, then build `dist/dmgroot`/the DMG and the PKG from the stapled app; never ship the
  notarization scratch zip.
- **G-8 — `hdiutil` says "no mountable file systems" / the image is corrupt.** The image was created
  from a live or partially written staging directory. Fix: stage `dist/dmgroot` fully, `sync`, then
  `hdiutil create … -ov -format UDZO`; verify with `hdiutil verify`.
- **G-9 — the guard says `tag vX does not equal workspace version Y`.** The bump did not merge, or a
  member crate declares its own version. Fix: read the **root** `[workspace.package] version` (never
  a leaf crate's `version.workspace = true`; the guard reads `cargo metadata` and requires one unique
  package version), bump through a PR, push a new tag. Never rewrite the manifest.
- **G-10 — a release run with a green `Publish release` and a red `Round-trip verify`.** The assets
  are bad. Fix: do not re-tag; mark the release `--prerelease`, fix forward with a new patch version.
  The publish job's job is to upload; the round-trip job is the proof.
- **G-11 — `pkgutil --check-signature` shows the app identity or reports an unsigned package.** The
  `.pkg` was signed with the wrong identity or not signed by `productbuild`. Fix: rebuild with
  `productbuild --component dist/AntonCU.app /Applications --identifier io.github.mbuckaway.anton-cu
  --version "$VERSION" --sign "$DEVELOPER_ID_INSTALLER_IDENTITY" --timestamp
  "dist/anton-cu-$VERSION-arm64.pkg"`; confirm `security find-identity -v -p basic` lists the
  Developer ID Installer identity and that the combined `.p12` was imported. If the PKG payload
  installs but Homebrew cannot uninstall, check the `PackageInfo` identifier with
  `scripts/release-macos.sh` `assert_pkg_identifier` (it must be
  `io.github.mbuckaway.anton-cu`).
- **G-12 — `xcodegen: command not found` or the wrong version.** `assemble` and
  `packaging/check-signing.sh` require the pinned XcodeGen 2.49.1 archive on `PATH`. Fix: install the
  checksum-verified archive (§2.2), put `.../xcodegen/bin` on `PATH`, and confirm
  `xcodegen --version` is `Version: 2.49.1`.
- **G-13 — `minisign` is not 2.0.1 or signs `SHA256SUMS.minisig2`.** The workflow pins 2.0.1 and
  its Verify step asserts `minisign -v` reports `2.0.1`; minisign 2.x needs `-E` to force Ed25519 at key generation (else it writes
  `.minisig2`). Fix: install 2.0.1 and generate with `minisign -G -W -E` (§1.4).
- **G-14 — the app installs but the service never starts, or `SMAppService` reports `notFound`.** The
  bundled launch-agent plist is missing or its contract drifted. Fix: verify the bundled plist at
  `dist/AntonCU.app/Contents/Library/LaunchAgents/io.github.mbuckaway.anton-cu.service.plist` has
  `BundleProgram = Contents/MacOS/anton-cu`, `ProgramArguments = [anton-cu, service]`, and no
  `MachServices`; run `scripts/release-macos.sh --verify-app dist/AntonCU.app`.
- **G-15 — the cask PR has the wrong digest or fails `brew audit`.** The digest was hand-edited, or
  the offline audit ran without the temporary trusted tap. Fix: let `Publish release` rewrite
  `version`/`sha256` from `dist/SHA256SUMS`, run `brew style Casks/anton-cu.rb`, and run the offline
  `brew audit --cask anton-cu` from the temporary tap (§4.1); never edit the cask in a feature PR.

## 10. Per-unit checklist

**Every release (CI) — in workflow job order**

- [ ] `guard` (`Release guard`): the version bump merged as its own PR; `[workspace.package] version`
      = the tag without `v`; for `publish:true` the tag exists on `origin` and peels (`^{commit}`)
      to a commit that is an ancestor of `origin/main`; tag is new (`gh release view <tag>` 404s)
      or a re-run of the same tag commit (`run_attempt > 1`) with the tag still pointing to the
      original tag commit recorded by the existing release (the release body
      `anton-cu-tag-commit` marker or a 40-hex `target_commitish`; a missing record fails closed);
      `Gate success` green on the built commit; a
      `publish:false` rehearsal runs on the dispatched ref and skips only the `origin/main` ancestry
      check (tag-existence consistency, release immutability and `Gate success` still apply); outputs
      `tag`, `tag_commit`, `version`, `bundle_version`, `publish`.
- [ ] `build-sign` (`Build and sign`): `minisign` 2.0.1 and XcodeGen 2.49.1 checksum-verified and
      version-asserted (`minisign -v` reports `2.0.1`; `xcodegen --version` is `Version: 2.49.1`);
      `scripts/release-macos.sh --assemble-only --version 0.0.0` green; keychain import and `0600`
      materialization; `packaging/check-signing.sh` green; `scripts/release-macos.sh --sign --version
      "$VERSION"` green; §5.9 assertions pass (`flags=0x10000(runtime)`, both `Authority=Developer ID`
      lines, notarization accepted for app/DMG/PKG, staplers validate, `pkgutil --check-signature`
      `Developer ID Installer:`, PKG payload + identifier, `CFBundleVersion`, `0` hits for
      `ANTON_CU_ALLOW_UNSIGNED_PEERS` and `dev-allow-unsigned` in `strings`/`nm`); unsigned-nested
      negative fails; `scripts/release-negative.sh` green; `release-dist` artifact uploaded; cleanup
      step ran.
- [ ] `publish` (`Publish release`): exactly four assets attached (`.dmg`, `.pkg`, `SHA256SUMS`,
      `SHA256SUMS.minisig`); asset-set diff clean; `Casks/anton-cu.rb` `version`/`sha256` rewritten
      from the verified `SHA256SUMS`; `brew style` green; offline `brew audit --cask anton-cu` green
      from the temporary trusted tap; `chore/cask-<version>` PR opened/updated (or the cask already
      records the version).
- [ ] `round-trip` (`Round-trip verify`): downloads only the published assets; minisign verified
      before shasum; DMG leg (verify, attach, codesign verify + `flags=0x10000(runtime)` + Developer
      ID Application authority, `CFBundleShortVersionString`/`CFBundleVersion`/`--version`, `spctl`
      execute, app stapler validate, DMG stapler validate + open assess) and PKG leg (`pkgutil
      --check-signature` with `Developer ID Installer:`, `spctl --assess --type install`, stapler
      validate, expanded payload signature/runtime/authority/versions/`--version`); both negatives
      fail closed (byte-appended DMG/PKG; modified `SHA256SUMS` verified with explicit
      `-x SHA256SUMS.minisig` against the real signature, no sidecar copy).
- [ ] `success` (`Release success`): terminal aggregator green — `guard`/`build-sign` success and,
      for `publish=true`, `publish`/`round-trip` success (or both `skipped` for a `publish=false`
      rehearsal); without it the run has no verdict.
- [ ] Run id, five job results, asset names, cask PR, and round-trip lines recorded in the release
      issue.

**Every credential change**

- [ ] `security find-identity -v -p codesigning` shows the Developer ID Application identity and `security find-identity -v -p basic` shows the Developer ID Installer identity; both variables match them.
- [ ] The combined `.p12` carries both certificate+key pairs.
- [ ] `asc certificates developer-id-check` clean for both certificates.
- [ ] The new secret is present by name (`gh secret list`); the old one is deleted after one green release.
- [ ] A rehearsal (`workflow_dispatch`, `publish: false` on a branch/ref whose `Gate success` is
      green) is green.

**Every manual fallback (outage)**

- [ ] Owner approval recorded in the release issue before the first command.
- [ ] `xcodegen --version` is 2.49.1 and `minisign -v` is 2.0.1; `packaging/check-signing.sh` green;
      `BUNDLE_VERSION="$(git rev-list --count HEAD)"` matches the guard's commit count.
- [ ] §3 checks pass: `scripts/release-macos.sh --sign --version "$VERSION" --bundle-version
      "$BUNDLE_VERSION"`; §5.9 assertions hold (app, DMG, PKG, PackageInfo identifier); §4 asset
      assertion passes; §4.1 cask update/PR done; §5 round-trip passes (both legs and both negatives).
- [ ] The issue records that the manual path was used and why.

## 11. Keeping this file true

Update this file in the same PR as the underlying fact:

| When this changes | Update |
|---|---|
| A secret or variable name | Rules 3, §1.6, §2, §3, and `CI-AND-RELEASE.md` §2.3 |
| The certificate type, the notarization mechanism, or the artifact set | Rules 1, 5–9, §1, §2, §4, `CI-AND-RELEASE.md` §5–§6, and the RD that authorizes it |
| The identity string format or the team ID | §1.1–§1.2, the variable, and the round-trip's `Authority` assert |
| A tool pin (`minisign`, XcodeGen, Xcode, `asc`) | header machine-backed pins, §1, §2, and `CI-AND-RELEASE.md` §2.2 / `.github/workflows/release.yml` |
| The app bundle or launch-agent contract (`BundleProgram`, `ProgramArguments`, plist path) | header machine-backed pins, §2.2, `scripts/release-macos.sh`, `apps/AntonCU/project.yml`, `crates/cu-macos/src/launchd.rs` |
| The script interface or negative harness | §2.3–§2.4, §3, `scripts/release-macos.sh`, `scripts/release-negative.sh`, and `CI-AND-RELEASE.md` §5.10 |
| The Homebrew cask flow or PKG identifier | §4.1, `Casks/anton-cu.rb`, and `scripts/release-macos.sh` `assert_pkg_identifier` |
| The release workflow jobs, triggers, or permissions | header machine-backed pins, §2, §4, and `CI-AND-RELEASE.md` §3.2 |
| The manual fallback's script or environment contract | §3 and `CI-AND-RELEASE.md` §5.10 |
| The minisign key | §1.4, §7, `packaging/minisign.pub`, and the embedded key in the updater |

## Release rehearsal record — v0.9.2 (2026-12-29)

The tag-driven `Release` pipeline was exercised end-to-end for the first time on `v0.9.0`, `v0.9.1`
and `v0.9.2` (RE13 `RT173`; recorded 2026-12-29 on branch `topic/re13-rt173-records`). The first
fully green run is `v0.9.2`; the two earlier tags each exposed one workflow bug and were fixed
forward, never re-tagged (rule 11; G-10; `CI-AND-RELEASE.md` §10). Both `v0.9.0` and `v0.9.1` are
marked pre-release (`gh release edit --prerelease`).

**Repo prerequisite — Actions may create pull requests.** `Publish release` opens the cask PR with
the workflow's `GITHUB_TOKEN`, so the repository must allow GitHub Actions to create pull requests:
`can_approve_pull_request_reviews` is `true` (set via `PUT
/repos/mbuckaway/anton-cu/actions/permissions/workflow`) while `default_workflow_permissions` stays
`read`; the job-level `permissions:` in `release.yml` grant `contents: write` and `pull-requests:
write` where needed. Without the setting, `gh pr create` fails with `GitHub Actions is not permitted
to create or approve pull requests (createPullRequest)` — the `v0.9.1` publish failure.

**Cask PR CI approval (operational step).** A PR opened by `GITHUB_TOKEN` holds its `pull_request`
CI run in `action_required` until a maintainer approves it. After `Publish release` opens or
updates `chore/cask-<version>`: approve the run (`POST
/repos/mbuckaway/anton-cu/actions/runs/<run-id>/approve`), wait for `Gate success` to go green on
the PR head, squash-merge the PR, and delete the `chore/cask-<version>` branch.

**`v0.9.2` — the first fully green release run.** Tag `v0.9.2` on `151e749` (the `0.9.2` version
bump merged as PR #48): `Release` run 52420555404 is green through `guard`, `build-sign`, `publish`,
`round-trip` and `Release success`, with four assets attached — `anton-cu-0.9.2-arm64.dmg` (sha256
`f5f006ea9f925aa79ee53f749f1978d56ea90b61af5bb44ef9fe0a5046ec7088`), `anton-cu-0.9.2-arm64.pkg`
(sha256 `2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`), `SHA256SUMS` and
`SHA256SUMS.minisig`.

**Incident chain (fixed forward, never re-tagged).**

- `v0.9.0` (tag on `5eec573`, `Release` run 52403917163): `guard` and `build-sign` green; `publish`
  failed right after the four assets uploaded, on `gh release view "$TAG" --json assets --jq -r
  '.assets[].name'`. `gh --jq` takes the jq expression directly: `-r` was consumed as the
  expression and the quoted jq string became a second positional argument (`accepts at most 1
  arg(s), received 2`), so `round-trip` never ran. Fix: PR #44 (squash `76b0823`) drops the stray
  `-r` (§4).
- `v0.9.1` (tag on `ed7fcd0`, `Release` run 52412061483): `guard` and `build-sign` green; `publish`
  failed at `gh pr create` with `GitHub Actions is not permitted to create or approve pull requests
  (createPullRequest)`; the repo setting above was applied and attempt 2 of `publish` was green,
  but `round-trip` failed with `failed to run git: fatal: not a git repository` because `gh release
  download` ran after `cd "$RUNNER_TEMP/round-trip"` (outside the checkout) without `--repo`. Fix:
  PR #47 (squash `3d5a6ba`) adds `--repo "$GITHUB_REPOSITORY"` (§5).
- Both `v0.9.0` and `v0.9.1` are marked pre-release (`gh release edit --prerelease`) per
  `CI-AND-RELEASE.md` §10 and fixed forward; the green `v0.9.2` supersedes them.

**Local verification of the published `v0.9.2` assets** (re-run against the downloaded release; the
`round-trip` job is the proof):

| Check | Outcome |
|---|---|
| `minisign -Vm SHA256SUMS -x SHA256SUMS.minisig -p packaging/minisign.pub` | `Signature and comment signature verified` |
| `shasum -a 256 -c SHA256SUMS` | both OK |
| `spctl --assess --type open --context context:primary-signature -vv anton-cu-0.9.2-arm64.dmg` | accepted: `source=Notarized Developer ID`, `origin=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` |
| `pkgutil --check-signature anton-cu-0.9.2-arm64.pkg` | Notarization trusted by the Apple notary service; signed with a trusted timestamp 2026-12-29 01:01:26 +0000; `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` |
| `spctl --assess --type install -vv anton-cu-0.9.2-arm64.pkg` | accepted: Notarized Developer ID, `Developer ID Installer: MARK BUCKAWAY (XYXZZT45G4)` |
| Mounted DMG app | `CFBundleShortVersionString` 0.9.2; binary `--version` 0.9.2; `codesign -dvvv` shows `flags=0x10000(runtime)` and `Authority=Developer ID Application: MARK BUCKAWAY (XYXZZT45G4)` |

**`asc certificates developer-id-check` nuance.** The pre-tag check still reports two legacy Sub-CA
Developer ID Application certificates in the account (expire 2027-02-01; G-2), but they are not the
signing identity: the signing keychain's certificates are both G2 (expire 2027-12-22) — Developer ID
Application serial `293E7D758984CA3A9B489024DC17102D` and Developer ID Installer serial
`575B446940E5ADAF49642624CB0E2BC9`. The release signing identity is not affected; the flagged
account certificates are not the ones the release job uses.

**Cask PR and pending owner smoke.** The cask PR opened by the `v0.9.2` publish job is PR #49
(`chore/cask-0.9.2`, head `12ce5426`); its `pull_request` CI run 52421926405 was held in
`action_required`, was approved (`POST /actions/runs/52421926405/approve`), `Gate success` went
green, and the PR was squash-merged as `e683af1`. `main` `Casks/anton-cu.rb` now reads `version
"0.9.2"` and `sha256 2d34f0078f7b790795f93446ebc479b1dacdfeb45dc6813d4b8901b8480d7bb3`, matching
`SHA256SUMS`. **Pending next step — owner install and Homebrew smoke of 0.9.2:** install from the
tap (`brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu`; `brew trust
mbuckaway/anton-cu`; `brew install --cask anton-cu`, §4.1), or open the DMG or PKG from the `v0.9.2`
release, and test the release on the host.
