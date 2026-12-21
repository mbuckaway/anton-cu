# Local development — Anton-CU

**Status:** Current (RE1 merged to `main` via PR #14; RE2 merged to `main` via PR #15, squash;
branch `topic/re2-observation-plane` deleted). The Cargo workspace (`crates/cu-core`, `crates/cu-macos`,
`crates/cu-service`), the Swift package (`apps/AntonCU/Package.swift`), `.github/workflows/ci.yml`,
`scripts/check-docs.sh`, `scripts/gen-ui-registry.mjs`, `scripts/fixtures-verify.sh` and
`scripts/fixtures-verify-selftest.sh` exist. The commands match `docs/CI-AND-RELEASE.md` §4 and §9
exactly.

**Decides:** RD-1 (crate graph: `crates/cu-core`, `crates/cu-macos`, `crates/cu-service`,
`apps/AntonCU`), RD-2 (one UDS control plane), RD-11 (identifiers, `ANTON_CU_` env prefix). Test design
is `DESIGN.md` §8; this file only says how to run it.

**Applies to:** a developer machine, macOS 14+, Apple Silicon (arm64 only). An Intel Mac is not a
supported development target for this product; the binaries, the app, and the gate are arm64.

**Companions:** `docs/CI-AND-RELEASE.md` (gate policy, release pipeline),
`docs/runbooks/protocol-compatibility.md`, `docs/runbooks/permissions-and-tcc.md`,
`docs/runbooks/release-signing.md`, `.agents/rules/coding-guidelines.md` (test categories, TDD, 90/90).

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
| Keep a change reviewable and mergeable | §5 |
| Diagnose a local-only failure | §7 gotchas, §8 checklist |

## 1. First setup

```sh
# 1. Toolchains. Stable is pinned by rust-toolchain.toml (1.100.0).
rustup toolchain install 1.100.0
rustup target add aarch64-apple-darwin --toolchain 1.100.0

# 2. The dated nightly, for branch coverage only (exact date per CI-AND-RELEASE.md §2.2).
rustup toolchain install nightly-2026-12-01 --profile minimal --component llvm-tools-preview

# 3. Gate tools (exact versions are pinned in the repo; install the pinned ones, never `latest`).
cargo install --locked cargo-nextest cargo-llvm-cov cargo-deny cargo-machete cargo-hack

# 4. Apple tooling: full Xcode (swift build, swiftformat, swiftlint, codesign, notarytool).
xcodebuild -version
swift --version
swiftformat --version
swiftlint version

# 5. Mockup toolchain (Node), only if you touch mockups/ or the UI registry.
node --version
```

Machine-readable backing — the pins this file assumes (change them here and in
`CI-AND-RELEASE.md` §2.2 in the same PR):

| Tool | Pin | Where |
|---|---|---|
| Rust stable | `1.100.0`, edition 2024 | `rust-toolchain.toml`, `[workspace.package] edition` |
| Rust nightly | `nightly-2026-12-01` (exact), with `llvm-tools-preview` | `RUSTUP_TOOLCHAIN="nightly-2026-12-01"` hardcoded in the `ci.yml` coverage step; local gate |
| MSRV | `1.85` (`[workspace.package] rust-version`, edition-2024 floor) | root `Cargo.toml` |
| `cargo-nextest`, `cargo-llvm-cov`, `cargo-deny`, `cargo-machete`, `cargo-hack` | exact versions pinned in `ci.yml` (0.9.152, 0.9.2, 0.22.0, 0.10.1, 0.6.46) | CI workflow |
| Xcode / Swift | exact Xcode on `macos-15` | CI workflow (`DEVELOPER_DIR`) |
| `swiftformat`, `swiftlint` | exact versions | CI workflow |
| Node | exact version | CI workflow |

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
```

- The state directory is `~/Library/Application Support/AntonCU/` (`runtime.sock`, `runtime.token`,
  `settings.json`, `desktop-access.json`, `recordings/`), created user-only. `ANTON_CU_DATA_DIR`
  relocates the whole tree for development and tests; it is an explicit override, never a silent
  fallback.
- The app is an `LSUIElement` accessory: no Dock icon, no window at launch, one menu-bar item. Clicking
  it opens the control panel; there is no dropdown menu.
- The MCP front-end is a separate invocation of the same binary and talks JSON-RPC over stdio; the
  subcommand and its flags are fixed by `DESIGN.md` §4.1, not by this file.
- `cargo run --locked -p cu-service --bin anton-cu -- service` is equivalent when you want Cargo to
  pick the target directory. Do not mix it with a `--target` build in the same shell session without
  noticing that the two binaries live in different directories.

## 3. The gate, locally (identical to CI)

Run the whole block from the repo root. It is `docs/CI-AND-RELEASE.md` §9; if the two ever differ, the
CI document wins and this block is corrected in the same PR.

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace --locked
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
bash scripts/check-docs.sh
node scripts/gen-ui-registry.mjs --check
```

Local-only fixture gate (not in CI; the CI `docs` job runs `bash scripts/check-docs.sh` only per
`docs/CI-AND-RELEASE.md` §3.1). Run it when fixtures, the manifest or artifacts change:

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
- **G-7 — `check-docs.sh` passes locally and fails in CI.** A relative link resolves on a case-
  insensitive APFS volume but not on Linux. Fix: match the filename's exact case; run the docs job's
  command (`bash scripts/check-docs.sh`) before pushing.
- **G-8 — `cargo machete` flags a dependency you know is used.** It is used only behind a `cfg` or a
  generated target it cannot see. Fix: document the exception in the manifest/comment the way
  `cargo-machete` supports, or remove the dependency. Never delete the check.
- **G-9 — `cargo deny` works locally and fails on a clean runner.** Your local advisory database is
  stale or fresh; CI fetches it. Fix: `cargo deny fetch` (or re-run) before treating a local pass as
  evidence.
- **G-10 — the unsigned assembled app is not runnable by double-click.** An ad-hoc assembly has no
  notarization; Gatekeeper blocks it. This is expected. Fix: run the embedded binary from the terminal
  (`dist/AntonCU.app/Contents/MacOS/anton-cu --version`), or use a signed build for a UI test.

## 8. Per-change checklist

- [ ] Tests written first, in the right category, none ignored.
- [ ] `cargo build --workspace --locked` green.
- [ ] The full §3 gate green on the final commit.
- [ ] No new dependency without `cargo deny` / `cargo machete` clean.
- [ ] No new file under a gitignored tree; `git status --short` contains only intended files.
- [ ] UI routes/ids changed? `node scripts/gen-ui-registry.mjs --write` run and the JSON committed.
- [ ] Docs changed? `bash scripts/check-docs.sh` green.
- [ ] No secret, token, or personal path in the diff.

## 9. Keeping this file true

| When this changes | Update |
|---|---|
| A toolchain pin, a gate command, or the coverage floor | §1, §3, and `CI-AND-RELEASE.md` §2.2 / §4.1 in one PR |
| The crate graph or a binary/subcommand name | §2 and `DESIGN.md` §3 |
| The state directory, the env prefix, or `ANTON_CU_DATA_DIR` | Rules 9, §2, and `DESIGN.md` §3.1 |
| The mockup commands or the registry generator | §4 and `UI-CONTRACT.md` |
| A new build output directory | §5 and `.gitignore` |
| The Swift app's package layout | §2, §3, and `CI-AND-RELEASE.md` §4.1 step 9 |
