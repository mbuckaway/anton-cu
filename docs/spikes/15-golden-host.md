# 15-golden-host

**Probe:** RT06 — identify the golden host, compare it with the committed recipe, record the TCC
grant state.
**Status:** **ENTRY for RE7 — not PASS.** The host matches 1/7 recipe checks; five
deviations/unrecorded items and the unreadable TCC grant matrix stay open, with
`BLOCKING: GOLDEN-HOST` applying to grant-dependent work. The host is the capture host for all
Phase-0 fixtures; it does not match the golden-host recipe. *(2026-12-28 annotation: RT06 is closed
by disposition by `RT160` — see the RT160 resolution / closeout section below; the earlier ENTRY
history is retained.)*
**Run:** 2026-12-13.
**Evidence kind:** read-only host commands, a TCC database read attempt, `codesign -dv`, and
`docs/spikes/07-signing-notarization.md`.

## Command

```console
$ sw_vers                     # ProductVersion 27.3, BuildVersion 26C60
$ uname -m                    # arm64
$ id -un                      # mark
$ csrutil status              # System Integrity Protection status: enabled.
$ codesign -dv /Applications/KimiCU.app
Executable=/Applications/KimiCU.app/Contents/MacOS/kimi-cu
Identifier=ai.kimi.cu
CodeDirectory v=20500 size=30070 flags=0x10000(runtime) hashes=933+3 location=embedded
TeamIdentifier=2J9472RW75
$ shasum -a 256 /Applications/KimiCU.app/Contents/MacOS/kimi-cu
30185f52695bd799246bb91abacaca1a7c895924b486e207092a866af8377398
```

## TCC grant matrix — not readable

```console
$ ls -l "/Library/Application Support/com.apple.TCC/TCC.db"
-rw-r--r--  1 root  wheel  118784 Dec 10 13:48 .../TCC.db
$ sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" \
    "select service, client, auth_value from access limit 1;"
Error: unable to open database ".../TCC.db": authorization denied
```

The user-level `~/Library/Application Support/com.apple.TCC/TCC.db` does not exist. The system
database is root-owned and SIP/TCC refuses the read, so Accessibility, Screen Recording and Input
Monitoring rows cannot be inspected non-interactively. The before/after re-sign matrix RT06 needs
is not producible and the Input Monitoring raw string (Gap 46) is **missing** — ENTRY for RE7.

## Match against the recipe

Recipe (`docs/DESIGN.md` §8.3; `docs/PROJECTPLAN.md` Phase-0 Entry): macOS 14, arm64, fixed
scaling, no network, a dedicated user, synthetic apps only, TCC grants held by the build.

| Recipe item | Observed | Verdict |
|---|---|---|
| macOS 14 | macOS 27.3 (26C60) | deviation |
| arm64 | arm64 | match |
| fixed scaling | not verified | unrecorded |
| no network | network on | deviation |
| dedicated user | daily-use user `mark` | deviation |
| synthetic apps only | none provisioned | deviation |
| TCC grants held | matrix unreadable; no signed build | ENTRY (RE7) |

The host also differs from `docs/spikes/00-README.md` (27.2.1 / 26B131); the OS is now 27.3 / 26C60.

## Decision / blocking

- **Capture host, not a certified golden host.** RT05 and the runtime/static fixtures are facts
  about this host and binary `30185f52…7398`; they are valid at the pin. No user data was captured;
  only OS, build and signature metadata was read.
- **RT06 is not PASS.** At the 2026-12-13 probe the re-sign re-prompt proof needed a Developer ID
  identity (none in the default keychain at that time —
  `docs/spikes/07-signing-notarization.md`) and a readable grant matrix. *(2026-12-15 annotation:
  the G2 Developer ID identity now exists in the non-repo `~/traillens-signing` store on this host
  per `RD-20` and `docs/spikes/17-observation-plane.md`; the readable grant matrix remains an open
  RT06 item. See the Resolution note below.)*
- **BLOCKING: GOLDEN-HOST** applies to tasks needing the recipe's host or a TCC-granted build (AX
  capture, ScreenCaptureKit, input posting); RE1's `RT01`–`RT05`, `RT07`, `RT08` do not.

## Dependents

RE7 (`RT69`–`RT74`), RE4 (input grants), RE6 (permission guidance), RE3 (Screen Recording) and RE9
(signed release). RT06 stays ENTRY until RE7 can read the matrix and a signed re-sign probe runs.

## Resolution (2026-12-15)

The host recorded above is adopted as the plan's golden host by `RD-20`: macOS 27.3 (build 26C60),
arm64, with the recorded accepted deviations from the macOS 14 recipe (macOS 27.3/26C60 vs macOS 14,
network on, daily-use user); fixed display scaling and synthetic-app provisioning were not accepted
and remain host-preparation/RT06 items. macOS 14 remains the deployment floor. The observed results
above are unchanged.

## RT160 resolution / closeout (2026-12-28)

Read-only host recon on the adopted golden host for `RT160` (`topic/re12-rt160-rt171-closeout`):

```console
$ sw_vers
ProductName:		macOS
ProductVersion:		27.4
BuildVersion:		26D5036l
$ uname -m
arm64
$ system_profiler SPDisplaysDataType
Graphics/Displays:

    Apple M4:

      Chipset Model: Apple M4
      Type: GPU
      Bus: Built-In
      Total Number of Cores: 10
      Vendor: Apple (0x106b)
      Metal Support: Metal 4
      Displays:
        Odyssey G75F:
          Resolution: 3440 x 1440 (UWQHD - Ultra-Wide Quad HD)
          UI Looks like: 3440 x 1440 @ 60.00Hz
          Main Display: Yes
          Mirror: Off
          Online: Yes
          Rotation: Supported
          Display Asleep: Yes
$ ls -la scripts/ax-target.m
-rw-r--r--@ 1 mark  staff  3786 Dec 27 16:46 scripts/ax-target.m
```

The display was asleep at the moment of the read (`Display Asleep: Yes`); this does not change the
reported display geometry or mode. `system_profiler SPDisplaysDataType -json` reports the same facts
(`_spdisplays_pixels` `3440 x 1440`, `spdisplays_resolution` `3440 x 1440 @ 60.00Hz`,
`spdisplays_main` `spdisplays_yes`, `spdisplays_pixelresolution` `spdisplays_uwqhd`).

- **OS drift note.** The host is now macOS 27.4 (build 26D5036l), the same arm64 host (`markmacmini`).
  This is the OS point-release drift from `RD-20`'s adopted macOS 27.3 (26C60) and a build drift from
  `RD-27`'s 2026-12-23 observation of macOS 27.4 (26D5036g, `docs/spikes/25-golden-host-drift.md`);
  macOS 14 remains the deployment floor. No fixture re-capture is claimed by this record.
- **Fixed display scaling — resolved as observed fixed/native.** `system_profiler SPDisplaysDataType`
  reports the single main display `Odyssey G75F` at native `3440 x 1440 (UWQHD - Ultra-Wide Quad HD)`
  with `UI Looks like: 3440 x 1440 @ 60.00Hz` (`spdisplays_main` `spdisplays_yes`, `spdisplays_mirror`
  `spdisplays_off`), i.e. a 1:1 native mode with no scaled resolution. This records what was verified
  by a read-only command; it is not a claim that display scaling is locked or cannot be changed on
  the host.
- **Synthetic-app provisioning — closed by disposition.** The adopted host is the daily-use host
  under `RD-20`'s accepted deviation, and no permanent synthetic-only host or persistent synthetic
  target set is installed. Synthetic targets are provisioned per run by the conformance lane:
  `scripts/ax-target.m` is compiled by `clang -fobjc-arc -framework Cocoa` into a temporary
  `AXTarget.app` (bundle id `ca.buckaway.anton-cu.ax-target`) inside the per-run `mktemp -d` workdir
  of `scripts/ax-conformance.sh` (`RT157`), and `scripts/capture-conformance.sh`,
  `scripts/input-conformance.sh`, `scripts/tcc-reidentity-conformance.sh` and
  `scripts/auth-mask-conformance.sh` each build and sign a temporary bundle
  `ca.buckaway.anton-cu.harness` with the Developer ID identity in a per-run `mktemp -d` directory
  and launch it through LaunchServices (`open -n -W`). The TCC grants are held on the lane host for
  bundle id `ca.buckaway.anton-cu.harness` plus the Developer ID identity (`XYXZZT45G4`; the
  persistent `~/Applications/Anton-CU Harness.app` with the same bundle id and identity shares that
  grant id, `25-golden-host-drift.md`). No permanent synthetic-only host is needed.
- **TCC grant matrix — still not read, observed indirectly.** `TCC.db` was not read (`sqlite3` was
  not run) and the grant matrix remains unreadable non-interactively. The grant state became
  observable indirectly through the public trust probes in the conformance runs (`RT156`/`RT157`/
  `RT158`: `tcc-reidentity-conformance.sh`, `ax-conformance.sh`, `auth-mask-conformance.sh`), and the
  live proofs are now exercised by the green `tcc-integration` lane on `main` (CI run `52227710399`,
  head `edfed53`, 2026-12-28; `RT163`, lane steps T0–T7 all success).
- **Disposition.** `RT160` closes `RT06` by disposition: both remaining host-preparation items are
  resolved or dispositioned on the adopted host as recorded above; the earlier `ENTRY` history is
  kept; no user data was captured.
