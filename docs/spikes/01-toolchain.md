# 01-toolchain

**Probe:** the exact Rust/Swift compiler, target and gate-tool versions the port can pin, and whether
a branch-coverage nightly is provisioned.
**Status:** PASS for the installed toolchain; ENTRY for the dated coverage nightly.
**Run:** 2026-12-11 on the probe host (macOS 27.2.1, arm64).

## What was run

```console
$ rustc --version
rustc 1.100.0 (0ef1bc386 2026-11-09)

$ cargo --version
cargo 1.100.0 (3acc79c0c 2026-11-05)

$ rustup toolchain list
stable-aarch64-apple-darwin (active, default)
nightly-aarch64-apple-darwin
nightly-2025-11-21-aarch64-apple-darwin
nightly-2026-08-21-aarch64-apple-darwin
nightly-2026-11-01-aarch64-apple-darwin
nightly-2026-11-05-aarch64-apple-darwin
1.85-aarch64-apple-darwin
1.88-aarch64-apple-darwin
1.94-aarch64-apple-darwin
1.95-aarch64-apple-darwin
1.95.0-aarch64-apple-darwin
1.100-aarch64-apple-darwin
1.100.0-aarch64-apple-darwin

$ for t in cargo-nextest cargo-llvm-cov cargo-deny cargo-machete cargo-hack; do printf '%s: ' "$t"; command -v "$t" || echo "NOT FOUND"; done
cargo-nextest: /Users/mark/.cargo/bin/cargo-nextest
cargo-llvm-cov: /Users/mark/.cargo/bin/cargo-llvm-cov
cargo-deny: /Users/mark/.cargo/bin/cargo-deny
cargo-machete: /Users/mark/.cargo/bin/cargo-machete
cargo-hack: /Users/mark/.cargo/bin/cargo-hack

$ cargo nextest --version
cargo-nextest 0.9.152 (26ebeda79 2026-11-13)
$ cargo llvm-cov --version
cargo-llvm-cov 0.9.2
$ cargo deny --version
cargo-deny 0.22.0
$ cargo machete --version
0.10.1
$ cargo hack --version
cargo-hack 0.6.46

$ swift --version
swift-driver version: 1.168.6 Apple Swift version 6.4.2 (swiftlang-6.4.2.1.9 clang-2100.4.1.1.1)
Target: arm64-apple-macosx27.2.0

$ uname -m
arm64

$ sw_vers
ProductName:		macOS
ProductVersion:		27.2.1
BuildVersion:		26B131
```

Edition 2024 was proved against the pinned compiler rather than inferred from its version:

```console
$ printf 'fn main() { println!("edition2024 ok"); }\n' > /tmp/edition2024.rs
$ rustc --edition 2024 /tmp/edition2024.rs -o /tmp/edition2024 && /tmp/edition2024
edition2024 ok
$ rustc +1.100.0 --version
rustc 1.100.0 (0ef1bc386 2026-11-09)
```

Nightly and `llvm-tools-preview` state:

```console
$ rustup run nightly rustc --version
rustc 1.102.0-nightly (064405c5f 2026-12-02)

$ rustup component list --toolchain nightly --installed | grep -i llvm
(no output — no llvm-tools component installed)

$ rustup run nightly-2026-11-05 rustc --version
rustc 1.101.0-nightly (2d20b42b8 2026-11-04)

$ rustup component list --toolchain nightly-2026-11-05 --installed | grep -i llvm
llvm-tools-aarch64-apple-darwin
```

At probe time (2026-12-11) there was no `rust-toolchain.toml` in the repository (`ls rust-toolchain*`
→ no file), so the active toolchain was the rustup default (`stable`, 1.100.0). **Updated (2026-12-14):**
`rust-toolchain.toml` now pins `channel = "1.100.0"` with the `rustfmt` and `clippy` components; the
dated coverage nightly is pinned in `.github/workflows/ci.yml` (`nightly-2026-12-01`,
`llvm-tools-preview`), per `docs/CI-AND-RELEASE.md` §2.2.

## Observed result

- Stable `rustc`/`cargo` are exactly **1.100.0**, the version named in `docs/CI-AND-RELEASE.md` §2.2.
- **Edition 2024 compiles and runs** on that stable.
- All five local gate tools are installed and executable: `cargo-nextest 0.9.152`,
  `cargo-llvm-cov 0.9.2`, `cargo-deny 0.22.0`, `cargo-machete 0.10.1`, `cargo-hack 0.6.46`. They are
  installed per-user under `~/.cargo/bin`; CI pins these exact versions in `.github/workflows/ci.yml`
  (see Resolution below).
- Swift is **6.4.2** with an **arm64** target; the host is Apple Silicon. `xcode-select -p` is
  `/Applications/Xcode.app/Contents/Developer`.
- The newest **floating** nightly is `1.102.0-nightly (064405c5f 2026-12-02)` — on or after the
  `2026-12-01` floor — but it is a floating name, and it has **no `llvm-tools-preview` component**.
- The newest **dated** nightly installed is `nightly-2026-11-05` (`1.101.0-nightly`, 2026-11-04),
  which has `llvm-tools`, but it is **older than the `2026-12-01` floor**. No dated nightly
  ≥ `2026-12-01` is installed.
- `cargo llvm-cov` without `llvm-tools-preview` cannot produce branch profiles. The coverage pin is
  therefore not satisfied by the installed set.

## Decision it unblocks

RE1 wrote `rust-toolchain.toml` pinning `channel = "1.100.0"` (with the `rustfmt` and `clippy`
components), set `edition = "2024"` in the workspace manifests, and pinned the gate tools in
`.github/workflows/ci.yml` via `taiki-e/install-action` (`cargo-nextest@0.9.152`,
`cargo-llvm-cov@0.9.2`, `cargo-deny@0.22.0`, `cargo-machete@0.10.1`, `cargo-hack@0.6.46`). It also
states the deployment-target rule for Swift: `arm64-apple-macos14.0` explicitly, because the host
SDK is 27.2.

It does **not** unblock the 90/90 coverage job, which needs a dated nightly ≥ `2026-12-01` with
`llvm-tools-preview`.

## ENTRY (RE1)

`ENTRY: RE1` — provision the coverage pin before the first coverage-gated job:

- install a **dated** nightly ≥ `2026-12-01` (for example the next dated toolchain after
  `2026-12-02`), never a floating `nightly`;
- add `llvm-tools-preview` to that toolchain;
- record the exact date in both `.github/workflows/ci.yml` (`NIGHTLY`) and `docs/CI-AND-RELEASE.md`
  §2.2/O-1, and run `cargo llvm-cov --branch` once to prove non-zero line and branch counts.

This host cannot prove the pin without a toolchain install, which is a provisioning step, not a
read-only probe.

**Resolution (2026-12-14).** RE1 provisioned the coverage pin: `.github/workflows/ci.yml` installs
`nightly-2026-12-01 --profile minimal --component llvm-tools-preview` and runs
`RUSTUP_TOOLCHAIN="nightly-2026-12-01" cargo llvm-cov --branch --locked --workspace --all-targets`;
`docs/CI-AND-RELEASE.md` §2.2 records the same date (O-1 closed). The probe result above is kept as
observed on 2026-12-11.
