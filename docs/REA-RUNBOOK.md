# Runbook — analysis setup and commands

## Prerequisites
- **Node 24** for REA (`rea-agents@7.0.0` rejects Node 26.10; use `npx -p node@24`).
- **Ghidra 12.2**: `brew install ghidra` (installs `openjdk@25`).
- **r2ghidra** for radare2: `r2pm -U && r2pm -ci r2ghidra`.
- **REA**: clone into `vendor/rea` with `scripts/setup-rea.sh` (or use `npx rea-agents@7.0.0`).

## Environment

```bash
source scripts/env.sh
# exports GHIDRA_INSTALL_DIR=/opt/homebrew/opt/ghidra/libexec
#         JAVA_HOME=/opt/homebrew/opt/openjdk@25
# defines rea() -> npx -y -p node@24 -p rea-agents@7.0.0 rea
```

## Verify Ghidra is visible to REA

```bash
rea doctor          # expect ghidra: configured true, available true, version 12.2
rea capabilities    # expect id: ghidra, status: available
```

## Decompile with Ghidra (REA)

```bash
rea decompile "$KIMICU_BIN" 0x1004077b8 --provider ghidra --json
# tool runs headless AnalyzeHeadless in an ephemeral project; first import is slow.
```

## Decompile with r2ghidra (fast, low-level)

```bash
scripts/decompile.sh 0x1004077b8
# equivalent:
r2 -q -e scr.color=0 -e bin.relocs.apply=true \
   -c 's 0x1004077b8; af; pdg' \
   /Applications/KimiCU.app/Contents/MacOS/kimi-cu
```

## Address sources

- `artifacts/key-functions.txt` — curated `address<TAB>demangled` map.
- `docs/re/data/rea-demangled.txt` — all 8,428 demangled exports.
- `docs/re/data/rea-dispatch.json` — Swift/ObjC dispatch metadata (3.2 MB).
- `docs/re/data/rea-macho-bin.json`, `rea-hardening.json`, `rea-go-*.json`.

## Notes

- r2 `pdc` also works without r2ghidra, but `pdg` (Ghidra decompiler) gives cleaner C.
- Ghidra needs `GHIDRA_INSTALL_DIR` pointing at the directory containing `Ghidra/` and
  `support/analyzeHeadless` (Homebrew: `/opt/homebrew/opt/ghidra/libexec`).
- Swift async functions (e.g. `Screenshot.capture`) may decompile poorly; rely on Ghidra.

## Large binaries (KimiCU)

Ghidra's default startup deadline is 330 s; the 14 MB Swift binary needs longer.

```bash
export REA_GHIDRA_STARTUP_TIMEOUT_MS=2400000        # 40 min
export REA_GHIDRA_CHECKPOINT_DIR="$ROOT/docs/re/ghidra/checkpoint"
export REA_GHIDRA_CHECKPOINT_SAVE_WAIT_MS=600000
export _JAVA_OPTIONS="-Xmx8g"                       # 16 GB host
```

The checkpoint dir lets later `rea decompile` calls reuse the analyzed program instead
of re-importing from scratch. If it still fails, `REA_GHIDRA_DISABLED_ANALYZERS` can
skip expensive analyzers, or use `REA_GHIDRA_PROJECT_PATH` with an analyzed project.
