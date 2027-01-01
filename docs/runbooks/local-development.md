# Local development — Anton-CU

**Status:** Current. The Cargo workspace (`crates/cu-core`, `crates/cu-macos`, `crates/cu-service`),
the SwiftUI shell (`apps/AntonCU`, generated from `apps/AntonCU/project.yml`; the generated
`AntonCU.xcodeproj` is never committed; local package `apps/AntonCU/Packages/ShellKit`),
`.github/workflows/ci.yml`, `.github/workflows/release.yml`, `scripts/release-macos.sh`,
`scripts/release-negative.sh`, `packaging/check-signing.sh`, `scripts/gen-ui-registry.mjs`,
`scripts/fixtures-verify.sh` and `scripts/fixtures-verify-selftest.sh` exist. RE1–RE11 are merged to
`main` (RE9 distribution/update merged via PR #31, squash `68391f9`; RE10 parity closure via PR #33,
squash `e6e56aa`; RE11 UI contract conformance via PR #35, squash `240b4ab`); RE12 is in progress
(`RT148`–`RT163` DONE, `RT160` and `RT164`–`RT171` DONE in the closeout PR; `RT161` is closed as
superseded by the 2026-12-31 zero-FDA Safari setup and `RT162` remains owner-run copy-only
verification, no longer on the product path). Safari automation needs no TCC permission and no Full
Disk Access (`docs/runbooks/safari-automation.md`). The gate commands below match
`docs/CI-AND-RELEASE.md` §4 and §9 and `.github/workflows/ci.yml` exactly. There is no docs gate
(removed 2026-12-21; docs conformance is verified in review, RE11).

**Updated 2027-01-01:** branch `topic/permission-guide` (Phases 0–5 complete; uncommitted working
tree; not merged and not released) adds own-code UI capture and visual conformance (§2.1), the
per-tool `anton-cu` CLI subcommands (§2.2), and the Anton identity UI state (9 screens / 136
controls / 312 copy keys, English only; screen 08 and 09 render no Proposal tag or policy line,
the menu-bar icon chooser `choose-menu-bar-icon` is removed, and the Anton mark is used on the app
icon, panel logo, status item, guide row and drag source).

**Decides:** RD-1 (crate graph: `crates/cu-core`, `crates/cu-macos`, `crates/cu-service`,
`apps/AntonCU`), RD-2 (one UDS control plane), RD-11 (identifiers, `ANTON_CU_` env prefix). Test design
is `DESIGN.md` §8; this file only says how to run it.

**Applies to:** a developer machine, macOS 14+, Apple Silicon (arm64 only). An Intel Mac is not a
supported development target for this product; the binaries, the app, and the gate are arm64.

**Companions:** `docs/CI-AND-RELEASE.md` (gate policy, release pipeline),
`docs/runbooks/protocol-compatibility.md`, `docs/runbooks/permissions-and-tcc.md`,
`docs/runbooks/release-signing.md`, `${HOME}/.agents/rules/coding-guidelines.md` (test categories,
TDD, 90/90), `${HOME}/.agents/rules/asc.md`, `${HOME}/.agents/runbooks/apple-code-signing.md`,
`${HOME}/.agents/runbooks/brew-cask-apt-repo.md`.

**Machine-backed pins:** Rust stable `1.100.0` / edition 2024 (`rust-toolchain.toml`, root
`Cargo.toml`); coverage nightly `nightly-2026-12-01` with `llvm-tools-preview`
(`.github/workflows/ci.yml` `test` job; `RUSTUP_TOOLCHAIN` in the local gate); MSRV `1.85` (root
`Cargo.toml`); `cargo-nextest@0.9.152`, `cargo-llvm-cov@0.9.2`, `cargo-deny@0.22.0`,
`cargo-machete@0.10.1`, `cargo-hack@0.6.46` (`.github/workflows/ci.yml` `taiki-e/install-action`
pin); Xcode 16.4 / Apple Swift 6.1.2, SwiftFormat `0.64.7`, SwiftLint `0.65.1` (`.github/workflows/ci.yml`);
XcodeGen `2.49.1` archive `xcodegen.zip` sha256
`85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b` (`.github/workflows/release.yml`,
`scripts/release-macos.sh`); `minisign` `2.0.1` sha256
`ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6` (`.github/workflows/release.yml`);
Homebrew tools `gh`, `minisign`, `jq` (`brew install gh minisign jq`) and `asc` (`brew install asc` per
`${HOME}/.agents/rules/asc.md`); Node is the `macos-15` `ui-registry` runner default (`node -v`
printed in CI; previous verification v22.23.5). The table in §1 is the local checklist.

---

## The rules, up front

1. **Rust 2024, and the toolchain is pinned.** `rust-toolchain.toml` pins stable `1.100.0`; a dated
   nightly is used **only** for branch coverage. `rustup default nightly` is forbidden — it makes every
   local build differ from CI.
2. **arm64 only.** No `x86_64-apple-darwin` target, no universal binary, no Rosetta test run.
3. **`#![forbid(unsafe_code)]` by default.** `unsafe` is allowed only behind the `cu-macos` platform
   boundary, in a module whose file says why. No `unwrap`/`expect`/`panic` in library code.
4. **TDD, four categories only.** Unit → functional (→ integration/smoke where the boundary exists).
   A technique is not a category. No `#[ignore]`, no skipped test, no lowered floor to get local green.
5. **The local gate is the CI gate.** Same commands, same order, same pins. A local pass with a
   relaxed flag is not evidence.
6. **No network in the product.** No telemetry, no analytics, no crash reporting, no update poll, no
   cloud call. The only egress is a user-initiated release download, and it is not exercised in tests.
7. **Never commit evidence.** `docs/re/`, `vendor/`, `mockups/node_modules/`, `mockups/dist/`,
   `.playwright-cli/`, `target/`, and `dist/` stay out of git. `git ls-files docs/re/` must be empty.
8. **Bash 3.2 compatibility.** Scripts run under `/bin/bash` on macOS 14 (3.2). No associative arrays,
   no `mapfile`, no `${var,,}`.
9. **The state directory is per-user and `0600`.** Tests use a temp state dir via `ANTON_CU_DATA_DIR`;
   they never write `~/Library/Application Support/AntonCU/`.
10. **No `sudo`.** The service is per-user, the launch agent is per-user, and no privileged helper is
    installed. A step that needs `sudo` is a design bug, not a setup step.

## How to use this file

| You need to… | Read |
|---|---|
| Set up a machine from zero | §1 |
| Build and run the service and the shell app | §2 |
| Run the gate exactly as CI does | §3 |
| Work on the mockups and the UI registry | §4 |
| Capture the app UI and run visual conformance | §2.1 |
| Drive the app from the `anton-cu` CLI | §2.2 |
| Keep a change reviewable and mergeable | §5 |
| Diagnose a local-only failure | §7 gotchas, §8 checklist |

## 1. First setup

```sh
# 0. Homebrew tools. `asc` is Rork's App Store Connect CLI; the workspace rule is
#    ${HOME}/.agents/rules/asc.md (installed via `brew install asc`).
brew install gh minisign jq
brew install asc
gh --version
minisign -v            # must report 2.0.1 (the pin in .github/workflows/release.yml)
jq --version
asc --version

# 1. Toolchains. Stable is pinned by rust-toolchain.toml (1.100.0, edition 2024).
rustup toolchain install 1.100.0
rustup target add aarch64-apple-darwin --toolchain 1.100.0

# 2. The dated nightly, for branch coverage only (exact date per CI-AND-RELEASE.md §2.2).
rustup toolchain install nightly-2026-12-01 --profile minimal --component llvm-tools-preview

# 3. Gate tools (exact versions pinned in .github/workflows/ci.yml; never `latest`).
cargo install --locked \
  cargo-nextest@0.9.152 cargo-llvm-cov@0.9.2 cargo-deny@0.22.0 \
  cargo-machete@0.10.1 cargo-hack@0.6.46

# 4. Apple tooling: full Xcode 16.4 (swift build, swiftformat, swiftlint, codesign,
#    notarytool, productbuild) and the pinned SwiftFormat/SwiftLint.
xcodebuild -version   # Xcode 16.4
swift --version       # Apple Swift 6.1.2
swiftformat --version # 0.64.7
swiftlint version     # 0.65.1

# 5. XcodeGen 2.49.1, pinned by checksum (the same archive CI installs). Unpack anywhere;
#    put the bin directory on PATH and never copy the binary out of the tree.
XCODEGEN_VERSION=2.49.1
XCODEGEN_SHA256=85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b
curl -fsSL -o /tmp/xcodegen.zip \
  "https://github.com/yonaskolb/XcodeGen/releases/download/${XCODEGEN_VERSION}/xcodegen.zip"
echo "${XCODEGEN_SHA256}  /tmp/xcodegen.zip" | shasum -a 256 -c -
unzip -q /tmp/xcodegen.zip -d "$HOME/.local/xcodegen-${XCODEGEN_VERSION}"
export PATH="$HOME/.local/xcodegen-${XCODEGEN_VERSION}/xcodegen/bin:$PATH"
xcodegen --version    # Version: 2.49.1

# 6. Mockup toolchain (Node), only if you touch mockups/ or the UI registry.
node --version
```

The Homebrew cask is the released install path and the way to test the shipped package flow locally:

```sh
# Tap + trust + install the cask with the explicit URL form (RT168). The three-part shorthand
# `brew install --cask mbuckaway/anton-cu/anton-cu` does NOT work: Homebrew maps `user/repo/cask`
# to github.com/user/homebrew-repo, and mbuckaway/homebrew-anton-cu does not exist. Homebrew tap
# trust was introduced in Homebrew 5 and is enforced by default since 6.0.0.
brew tap mbuckaway/anton-cu https://github.com/mbuckaway/anton-cu
brew trust mbuckaway/anton-cu
brew install --cask anton-cu

brew upgrade --cask anton-cu       # install the next release
brew uninstall --cask anton-cu     # remove the app and its pkg receipt io.github.mbuckaway.anton-cu

# Validate a cask edit offline (the same gates as the release workflow's publish job).
brew style Casks/anton-cu.rb
```

The cask installs the signed, notarized `anton-cu-<version>-arm64.pkg` into `/Applications` (arm64,
macOS 14+). `version` and `sha256` in `Casks/anton-cu.rb` are template values (`0.0.0` and zeros)
that `Publish release` rewrites from the verified `SHA256SUMS`; never hand-edit them. On first launch the app registers the
per-user launch agent; grant Accessibility and Screen Recording manually in System Settings (the
app guides and never prompts via a TCC API; no `sudo`). For the local development build, keep
`dist/AntonCU.app` and the throwaway state dir below; do not mix a cask-installed
`/Applications/AntonCU.app` with a test that assumes `dist/`.

### Machine-backed pins

These are the pins this file assumes (change them here and in `CI-AND-RELEASE.md` §2.2 in the same
PR):

| Tool | Pin | Where |
|---|---|---|
| Rust stable | `1.100.0`, edition 2024 | `rust-toolchain.toml`, `[workspace.package] edition` |
| Rust nightly | `nightly-2026-12-01` (exact), with `llvm-tools-preview` | `RUSTUP_TOOLCHAIN="nightly-2026-12-01"` hardcoded in the `.github/workflows/ci.yml` coverage step; local gate |
| MSRV | `1.85` (`[workspace.package] rust-version`, edition-2024 floor) | root `Cargo.toml` |
| `cargo-nextest`, `cargo-llvm-cov`, `cargo-deny`, `cargo-machete`, `cargo-hack` | `0.9.152`, `0.9.2`, `0.22.0`, `0.10.1`, `0.6.46` | `.github/workflows/ci.yml` (`taiki-e/install-action`) |
| Xcode / Swift | Xcode 16.4, Apple Swift 6.1.2 on `macos-15` (image `20261207.0585`) | `.github/workflows/ci.yml` `swift` job; `CI-AND-RELEASE.md` §2.2 |
| `swiftformat`, `swiftlint` | `SwiftFormat 0.64.7`, `SwiftLint 0.65.1` (checksum-verified installs in CI) | `.github/workflows/ci.yml` `swift` job |
| XcodeGen | `2.49.1`; `xcodegen.zip` sha256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b` | `.github/workflows/release.yml`; `scripts/release-macos.sh`; `packaging/check-signing.sh` |
| `minisign` | `2.0.1`; `minisign-2.0.1-macos.zip` sha256 `ee31659a00637be255009ebfe056a3cd99d7fce08bc4e48dfdabf7e89c95aea6` | `.github/workflows/release.yml`; `docs/runbooks/release-signing.md` |
| Homebrew tools | `gh`, `minisign`, `jq` (`brew install gh minisign jq`); `asc` (`brew install asc`, `${HOME}/.agents/rules/asc.md`) | this file §1 |
| Node | `macos-15` `ui-registry` runner default; `node -v` printed in CI (previous verification v22.23.5) | `.github/workflows/ci.yml` |

## 2. Build and run

```sh
# The whole workspace, the way the release builds it (arm64 host, committed lockfile).
cargo build --workspace --locked --target aarch64-apple-darwin

# The service binary (per-user daemon, UDS + MCP front-end) from crates/cu-service.
./target/aarch64-apple-darwin/debug/anton-cu service

# A second instance against a throwaway state dir — never against your real state.
ANTON_CU_DATA_DIR="$(mktemp -d)" ./target/aarch64-apple-darwin/debug/anton-cu service

# The SwiftUI shell (presents Rust-owned state; holds no tool logic).
swift build -c release --package-path apps/AntonCU --arch arm64

# The XcodeGen project (never commit the generated AntonCU.xcodeproj; XcodeGen 2.49.1 is pinned above).
xcodegen generate --spec apps/AntonCU/project.yml
xcodebuild test -project apps/AntonCU/AntonCU.xcodeproj -scheme AntonCU \
  -destination 'platform=macOS,arch=arm64'

# Assemble the same bundle layout the release ships (requires XcodeGen 2.49.1; no signing/secrets).
scripts/release-macos.sh --assemble-only --version 0.0.0
scripts/release-macos.sh --verify-app dist/AntonCU.app
scripts/release-negative.sh
```

- The state directory is `~/Library/Application Support/AntonCU/` (`runtime.sock`, `runtime.token`,
  `runtime.approval`, `settings.json`, `desktop-access.json`, `recordings/`), created user-only with
  `0700` root and `0600` runtime files. `ANTON_CU_DATA_DIR` relocates the whole tree for development
  and tests; it is an explicit override, never a silent fallback.
- The app is an `LSUIElement` accessory: no Dock icon, no window at launch, one menu-bar item. Clicking
  it opens the control panel; there is no dropdown menu.
- The MCP front-end is a separate invocation of the same binary and talks JSON-RPC over stdio; the
  subcommand and its flags are fixed by `DESIGN.md` §4.1, not by this file.
- `cargo run --locked -p cu-service --bin anton-cu -- service` is equivalent when you want Cargo to
  pick the target directory. Do not mix it with a `--target` build in the same shell session without
  noticing that the two binaries live in different directories.

### 2.1 Own-code UI capture and visual conformance

The app captures its own surfaces in-process: `apps/AntonCU/Sources/AntonCU/WindowCapture.swift`
renders the window view with `CALayer.render(in:)` for layer-backed views and falls back to
`cacheDisplay`; no `/usr/sbin/screencapture` and no subprocess is used. Capture is driven by
verification hooks read from the environment: `ANTON_CU_UI_PREVIEW`, `ANTON_CU_UI_ROUTE`,
`ANTON_CU_UI_ONBOARDING`, `ANTON_CU_UI_GUIDE`, `ANTON_CU_UI_HUD`, `ANTON_CU_UI_FLASH_PREVIEW`,
`ANTON_CU_UI_APPEARANCE=light|dark`, and `ANTON_CU_CAPTURE_WINDOW=<png path>`.
`ANTON_CU_UI_GUIDE=1` uses the verification-only
`PanelPresenter.showPermissionGuideForVerification` path, which shows the guide panel without
probing permissions and without opening a System Settings pane; it has no user-facing entry point.

```sh
ANTON_CU_APP=dist/AntonCU.app bash scripts/capture-app.sh   # → build/ui-captures/
bash scripts/visual-conformance.sh                          # capture + compare → report.md
swift scripts/compare-ui-captures.swift --self-test
```

- `scripts/capture-app.sh` launches the built app once per route/theme and polls for the PNG the
  app writes in-process, then terminates the app. It writes `<slug>-<theme>.png` for routes 01, 02,
  04, 05, 06, 07, 08 and 09, and separate `03-card-<theme>.png` / `03-guide-<theme>.png` captures
  for route 03. `ANTON_CU_APP` and `ANTON_CU_CAPTURE_DIR` override the bundle and output directory.
- `scripts/visual-conformance.sh` runs `capture-app.sh` and then `scripts/compare-ui-captures.swift`
  against `mockups/screenshots` and `docs/ui/ui-measurements.json`, writing
  `build/ui-captures/report.md` (default mean-absolute RGB tolerance 45; `ANTON_CU_VISUAL_TOLERANCE`
  overrides).
- The comparator accepts png/jpg/jpeg mockups and captures, normalizes Retina captures, resolves
  route 03 as separate card/guide files (a host permission-state dimension mismatch is reported as
  REVIEW, not FAIL), compares route 07's top-left primary-preview crop review-only, and has a
  `--self-test` mode.
- Service-backed guide data needs a Developer ID-signed app: the service enforces the app-identity
  peer gate, so an unsigned local build cannot fetch `permissions.guide` and captures only the
  non-service panels. Use a signed `AntonCU.app` for the route 03 guide capture.
- Latest live comparison on this branch: 14 PASS (deltas 11.1–19.9), 6 REVIEW, overall PASS.

### 2.2 The `anton-cu` tool CLI

`anton-cu` is the service, the MCP stdio front-end, and a tool client in one binary:

```sh
anton-cu service                  # per-user daemon (UDS + MCP server)
anton-cu mcp                      # MCP stdio front-end (JSON-RPC, one JSON object per line)
anton-cu update                   # prepared-update helper (one-line JSON result)
anton-cu session                  # tool subcommands from stdin over one persistent UDS connection
anton-cu list-apps --json         # one subcommand per MCP tool, kebab-case
anton-cu get-app-state --app Safari
```

- Per-tool subcommands mirror the MCP tool names in kebab-case: 24 in the release build (20 invoke
  tools + the 4 recording subcommands `event-stream-start`, `event-stream-status`,
  `event-stream-stop`, `event-stream-start-task`), 25 with
  `--features cu-service/debug-tap` (adds `debug-tap`).
- Global flags: `--deadline-ms <MS>` (default `180000`), `--attachment-dir <DIR>` (writes returned
  image attachments and adds `attachment_files` to the JSON reply), and `--json` (one-line JSON).
- Recording starts require consent: an interactive TTY prompt or `--consent`; a non-TTY without
  `--consent` denies consent and forwards nothing.
- `get_app_state` reports its primary screenshot as `screenshot: W×H px`. When a UDS reply carries
  attachments, the `anton-cu mcp` tool result carries the additive `attachments` array (including
  `data_base64`).
- `scripts/uds-probe.sh` reads the runtime token and sends a read-only UDS `hello` + `list_apps`;
  its defaults are `~/Library/Application Support/AntonCU/runtime.sock` and `ANTON-CU-UDS-1`.

## 3. The gate, locally (identical to CI)

Run the whole block from the repo root. It is `docs/CI-AND-RELEASE.md` §9; if the two ever differ, the
CI document wins and this block is corrected in the same PR.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
# (the former rustdoc step `cargo doc` was removed from CI 2026-12-27, RD-41)
cargo nextest list --locked --message-format json \
  | jq -e '[."rust-suites"[].testcases | length] | add > 0'
cargo nextest run --locked
RUSTUP_TOOLCHAIN="nightly-2026-12-01" \
  cargo llvm-cov --branch --locked --workspace --all-targets \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 90 \
    --json --summary-only --output-path target/coverage-summary.json
jq -e '(.data[0].totals.lines.percent >= 90) and (.data[0].totals.branches.percent >= 90) and (.data[0].totals.lines.count > 0) and (.data[0].totals.branches.count > 0)' \
  target/coverage-summary.json
cargo deny check
cargo machete
cargo hack check --rust-version --workspace
swift build -c release --package-path apps/AntonCU --arch arm64
swift test --package-path apps/AntonCU
# O-14: the route snapshot suite and package tests live in the ShellKit package (two runs, both required).
swift test --package-path apps/AntonCU/Packages/ShellKit
swiftformat --lint apps/AntonCU
swiftlint lint --strict --config apps/AntonCU/.swiftlint.yml apps/AntonCU
if grep -RInE --include='*.swift' 'NWListener|NWConnection' apps/AntonCU; then
  echo "FAIL: apps/AntonCU references NWListener/NWConnection (RD-7: one UDS control plane)"; exit 1
fi
[ -n "$(find apps/AntonCU -name '*.swift' -not -path '*/.build/*' -print -quit)" ]
# The ~3,000-line Swift budget is a design goal tracked in review, not a CI gate.
node scripts/gen-ui-registry.mjs --check
```

Local-only fixture gate (not in CI; `docs/CI-AND-RELEASE.md` §3.1). Run it when fixtures, the
manifest or artifacts change:

```sh
bash scripts/fixtures-verify.sh
bash scripts/fixtures-verify-selftest.sh
```

Local-only PARITY selector check (not in CI; mirrors `docs/CI-AND-RELEASE.md` §9). It asserts that
every `target_tests` selector on a `PARITY.md` row whose rationale records a landed gate test exists
in the default nextest list:

```sh
cargo nextest list --locked > target/nextest-list.txt
grep '^|' docs/PARITY.md | grep 'landed' \
  | grep -oE '\-P [a-z]+: [^`;|]+' \
  | sed -E 's/^-P [a-z]+: //' | tr -d ' ' | sort -u \
  > target/parity-selectors.txt
while IFS= read -r t; do
  grep -q "$t" target/nextest-list.txt || { echo "FAIL: selector $t missing"; exit 1; }
done < target/parity-selectors.txt
```

Future-epic rows whose tests have not landed remain obligations and are not asserted here.

While iterating, run the fast subset (`cargo nextest run -p cu-core`) and keep the full block for the
final pass. Coverage is not a per-edit loop; it is a test-complete gate.

## 4. Mockups, UI contract, and the generated registry

The mockups are a design artifact, not the product. They are the source of the frozen UI registry.

```sh
cd mockups
npm install            # once
npm run typecheck
npm run build
cd ..
scripts/capture-mockups.sh    # light + dark, fails on any browser-console error
```

- `mockups/src/screens/control-spec.json` is the source of truth for routes, control/test ids and
  their semantics. `registry.ts` only binds each slug to its React component.
- `docs/ui-control-registry.json` is **generated**: `node scripts/gen-ui-registry.mjs --write`.
  Never hand-edit it; `node scripts/gen-ui-registry.mjs --check` fails on drift, and CI runs it.
- The capture script requires `mockups/node_modules` and `mockups/dist`; both are gitignored. It starts
  a local preview on `127.0.0.1:8766` (`MOCKUPS_PORT` overrides) and never leaves the loopback.
- Current registry state on `topic/permission-guide`: **9 screens, 136 controls, 312 copy keys**
  (English only; screen 08 has 10 controls, screen 09 has 12). `node scripts/measure-mockups.mjs
  --check` reports 22 route/theme measurements match. The app capture and visual conformance
  workflow is §2.1.

## 5. What a change must carry

- A PR to `main` (squash), never a direct push.
- Tests written first for the behaviour; the four categories only; no `#[ignore]`.
- The full local gate green on the final commit (not an earlier one).
- A version bump only as its own PR, when you are preparing a release — never inside a feature change.
- `docs/` and `docs/ui-control-registry.json` regenerated when UI routes or ids change.
- `.gitignore` updated in the same PR that first creates `target/`, `dist/`, or any new build
  output (`target/` and `dist/` are ignored by `.gitignore`).

## 6. Banned, and why

| Never | Why |
|---|---|
| Committing `docs/re/`, `vendor/`, `mockups/node_modules/`, `mockups/dist/`, `.playwright-cli/`, `target/`, `dist/` | evidence tree, vendor clone, build output; the public repo must stay clean (`git ls-files docs/re/` empty) |
| `rustup default nightly` / a floating `stable` | the local build must be the CI build; the nightly is for coverage only |
| A rustfmt/clippy from a different toolchain than the 1.100.0 pin | the local build must be the CI build; "works on my rustfmt" is not evidence |
| `#[ignore]`, `--no-tests=pass`, `--fail-under-*` edits, added coverage exclusions | covers nothing; invariant 6 in `CI-AND-RELEASE.md` |
| `unwrap` / `expect` / `panic!` in library code | the service must return typed failures, not crash |
| `sudo` for the service, the agent, or the socket | per-user by design; a privileged step is a design bug |
| Editing `~/Library/Application Support/com.apple.TCC/TCC.db` or disabling SIP | TCC is the security boundary; see `permissions-and-tcc.md` |
| Writing to the real state dir from tests | tests use `ANTON_CU_DATA_DIR`; a test that touches real state is a bug |
| A TCP listener, a LAN bind, or a cloud call "for testing" | RD-7 and design §0; the product is loopback-only |
| Bash 4 syntax (`declare -A`, `mapfile`) in `scripts/` | macOS `/bin/bash` is 3.2 |
| `brew install xcodegen` or an unpinned XcodeGen archive | the pin is 2.49.1 by digest (`85a9fc...`); a floating formula generates the project with a tool nobody chose |
| Adding a docs gate or `scripts/check-docs.sh` | the docs gate was removed 2026-12-21 (owner decision); docs conformance is verified in review (RE11) |
| Committing `apps/AntonCU/AntonCU.xcodeproj` or `build/AntonCU.xcarchive` | the project is generated from `apps/AntonCU/project.yml`; the archive is a build intermediate (`*.xcodeproj` is gitignored) |
| Installing a third-party tap cask without `brew trust`, or relying on the `user/repo/cask` shorthand | Homebrew refuses untrusted taps (tap trust enforced by default since Homebrew 6.0.0); use the explicit-URL tap + trust flow (`release-signing.md` §4.1); the shorthand maps to `github.com/user/homebrew-repo`, which does not exist for this tap (RT168) |

## 7. Gotchas

- **G-1 — a green coverage run that reports branch `0`.** You ran on stable. Fix: run the coverage
  block with `RUSTUP_TOOLCHAIN=nightly-<date>`; the non-zero assert exists to catch exactly this.
- **G-2 — `swiftlint --strict` fails on a warning you cannot see.** `--strict` promotes every warning
  to an error. Fix: run `swiftlint lint --path apps/AntonCU` without `--strict` to read the list, fix
  it, then re-run strict. Never add a `// swiftlint:disable` without a one-line reason.
- **G-3 — the shell app builds but the panel shows nothing.** The shell is a UDS client; it is showing
  the service's state. Fix: start the service, check `runtime.sock` and `runtime.token` under the state
  dir, and read the service log. Do not add state logic to Swift.
- **G-4 — the app cannot see a permission that is visibly on.** A rebuilt ad-hoc bundle is a new code
  identity; TCC grants do not follow it. Fix: see `permissions-and-tcc.md` §5; re-grant, or sign the
  dev bundle with a stable self-signed identity.
- **G-5 — two instances fight over the socket.** Both used the default state dir. Fix: give one
  `ANTON_CU_DATA_DIR`.
- **G-6 — `scripts/capture-mockups.sh` exits immediately.** `mockups/node_modules` or `mockups/dist` is
  missing; the script checks and names it. Fix: `npm install && npm run build` in `mockups/`.
- **G-7 — a relative link resolves locally but 404s on GitHub.** A relative link resolves on a
  case-insensitive APFS volume but not on a case-sensitive host. Fix: match the filename's exact
  case; link and id conformance is verified during review (RE11), with no automated check.
- **G-8 — `cargo machete` flags a dependency you know is used.** It is used only behind a `cfg` or a
  generated target it cannot see. Fix: document the exception in the manifest/comment the way
  `cargo-machete` supports, or remove the dependency. Never delete the check.
- **G-9 — `cargo deny` works locally and fails on a clean runner.** Your local advisory database is
  stale or fresh; CI fetches it. Fix: `cargo deny fetch` (or re-run) before treating a local pass as
  evidence.
- **G-10 — the unsigned assembled app is not runnable by double-click.** An ad-hoc assembly has no
  notarization; Gatekeeper blocks it. This is expected. Fix: run the embedded binary from the terminal
  (`dist/AntonCU.app/Contents/MacOS/anton-cu --version`), or use a signed build for a UI test.
- **G-11 — `xcodegen: command not found` or a version other than 2.49.1.** The release script and
  `packaging/check-signing.sh` require the pinned archive on `PATH`. Fix: install the 2.49.1 archive
  with the checksum check in §1 and put its `xcodegen/bin` directory on `PATH`; `xcodegen --version`
  must print `Version: 2.49.1`.
- **G-12 — Homebrew refuses the cask or the audit fails.** A non-official tap is untrusted until
  `brew trust mbuckaway/anton-cu` (Homebrew tap trust, introduced in Homebrew 5 and enforced by
  default since 6.0.0). The explicit-URL tap form is the supported flow; the three-part shorthand
  `brew install --cask mbuckaway/anton-cu/anton-cu` does NOT work (Homebrew maps `user/repo/cask`
  to `github.com/user/homebrew-repo`, and `mbuckaway/homebrew-anton-cu` does not exist; RT168).
  Fix: tap + trust, then validate with
  `brew style Casks/anton-cu.rb` and the offline temporary-tap `brew audit` sequence in
  `release-signing.md` §4.1; the cask's `version` and `sha256` are template values (`0.0.0` and
  zeros) that `Publish release` rewrites from the verified `SHA256SUMS`.
- **G-13 — `scripts/release-negative.sh` skips case (d).** The baseline is unsigned and
  `DEVELOPER_ID_APPLICATION_IDENTITY` is empty; sign the bundle or pass `--signed` with an identity.
  Never treat that skip as a pass for a release: `build-sign` runs the harness on a signed bundle and
  also runs the unsigned-nested negative directly.
- **G-14 — `minisign -v` reports a version other than 2.0.1, or key generation writes `.minisig2`.**
  The workflow pins 2.0.1; minisign 2.x needs `-E` for Ed25519 (see `release-signing.md` §1.4) or it
  writes `.minisig2`, which the release workflow does not sign or publish.
- **G-15 — route 03 guide capture is missing or blank on a local build.** The guide capture needs
  service-backed `permissions.guide` data, and the service enforces the app-identity peer gate; an
  unsigned local build therefore captures only the non-service panels. Fix: build a Developer
  ID-signed `AntonCU.app` (see `release-signing.md`) and point `ANTON_CU_APP` at it. The
  `ANTON_CU_UI_GUIDE=1` hook uses the verification-only
  `showPermissionGuideForVerification` path (no probe, no System Settings pane).

## 8. Per-change checklist

- [ ] Tests written first, in the right category, none ignored.
- [ ] `cargo build --workspace --locked` green.
- [ ] The full §3 gate green on the final commit.
- [ ] No new dependency without `cargo deny` / `cargo machete` clean.
- [ ] No new file under a gitignored tree; `git status --short` contains only intended files.
- [ ] UI routes/ids changed? `node scripts/gen-ui-registry.mjs --write` run and the JSON committed.
- [ ] Docs changed? Conformance verified in review (RE11); no automated check exists.
- [ ] Script/workflow/cask changed? Commands match `scripts/release-macos.sh`,
  `scripts/release-negative.sh`, `.github/workflows/ci.yml`, `.github/workflows/release.yml`, and
  `Casks/anton-cu.rb`; cask changes pass `brew style` and the offline audit.
- [ ] No secret, token, or personal path in the diff.
- [ ] No Chinese text, AI attribution, or non-GitHub forge instructions in docs or release material.

## 9. Keeping this file true

| When this changes | Update |
|---|---|
| A toolchain pin, a gate command, or the coverage floor | §1, §3, and `CI-AND-RELEASE.md` §2.2 / §4.1 in one PR |
| The crate graph or a binary/subcommand name | §2 and `DESIGN.md` §3 |
| The state directory, the env prefix, or `ANTON_CU_DATA_DIR` | Rules 9, §2, and `DESIGN.md` §3.1 |
| The mockup commands or the registry generator | §4 and `UI-CONTRACT.md` |
| The UI capture workflow, verification hooks, or visual comparator | §2.1, `scripts/capture-app.sh`, `scripts/compare-ui-captures.swift`, `scripts/visual-conformance.sh`, and `README.md` |
| A CLI subcommand, flag, consent or attachment behaviour | §2.2 and `docs/runbooks/protocol-compatibility.md` §1.9 |
| A new build output directory | §5 and `.gitignore` |
| The Swift app's package layout | §2, §3, and `CI-AND-RELEASE.md` §4.1 step 9 |
| The Homebrew tools, XcodeGen pin, or `minisign` pin | §1 and `CI-AND-RELEASE.md` §2.2 / `.github/workflows/release.yml` |
| The Homebrew cask install/audit flow | §1 and `release-signing.md` §4.1; `Casks/anton-cu.rb` |
| The generated Xcode project or archive path | §1, §2, and `CI-AND-RELEASE.md` §5.2.1 |
