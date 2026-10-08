# Agent 05 — Operator Docs Consistency for Phase 1 Linux Path

Date: 2026-06-12
Scope: report-only review of operator documentation against the current Linux/CachyOS Phase 1 path.

## Files inspected

Required docs:

- `docs/operations/tallow-doctor.md`
- `docs/operations/phase1-smoke-ladder.md`
- `docs/operations/quickstart.md`
- `docs/operations/operator-checklist.md`
- `docs/operations/troubleshooting.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`

Implementation/evidence cross-checks used for consistency:

- `src/main.rs` native non-Windows `run_doctor()` implementation
- `scripts/phase1_smoke_ladder.py`
- `docs/mega/phase1-linux-doctor-smoke-report.md`

Additional Phase 1 operator docs discovered during targeted search:

- `docs/operations/tallow-runtime-bootstrap.md`
- `docs/operations/release-bootstrap-checklist.md`

## Current implementation truth checked

### Native `tallow doctor`

`src/main.rs` confirms that non-Windows `tallow doctor` is native Rust, not PowerShell delegation:

- Windows branch delegates to `scripts/tallow_doctor.ps1` only under `#[cfg(target_os = "windows")]`.
- Non-Windows branch writes `artifacts/doctor/tallow_doctor_report.json` under the current working directory.
- Non-Windows checks include:
  - platform
  - `cargo --version`
  - `rustc --version`
  - `git --version`
  - advisory `node --version`
  - advisory `npm --version`
  - artifact write probe under `artifacts/doctor`
  - current executable `--version`, `version`, and `browser path`
  - Chrome/Chromium resolver and advisory browser `--version`
- Report target is `linux-cachyos`; report write uses temp file plus rename.

### Phase 1 smoke ladder

`scripts/phase1_smoke_ladder.py` confirms the active Linux/CachyOS ladder:

- Default command: `python3 scripts/phase1_smoke_ladder.py`
- Default binary: `target/debug/tallow`
- Default report: `artifacts/phase1/phase1_smoke_ladder_report.json`
- Fresh-shell metadata is recorded.
- Required rungs include locked cargo check/build, targeted non-live browser/compiler tests, `tallow --version`, `tallow version`, `tallow doctor`, `tallow check/run examples/hello_simple.tl`, and `tallow browser path`.
- It forces `TALLOW_RUN_BROWSER_LIVE_TESTS=0` for the targeted browser tests; live browser launch is not part of the default Phase 1 ladder.

`docs/mega/phase1-linux-doctor-smoke-report.md` records prior passing evidence for the Linux/CachyOS doctor and smoke ladder, including doctor `pass=12 warn=0 fail=0` and smoke `pass=17 warn=0 fail=0`.

## Findings by required doc

### `docs/operations/tallow-doctor.md`

Verdict: consistent with current Linux/CachyOS Phase 1 path.

Good/current lines:

- Line 3 correctly says Linux/CachyOS native doctor is the active Phase 1 gate and Windows PowerShell is non-target legacy.
- Lines 9-12 give the current Linux command:
  - `cargo build --locked --bin tallow`
  - `./target/debug/tallow doctor`
- Lines 14-18 give the correct report path: `artifacts/doctor/tallow_doctor_report.json`.
- Lines 22-41 accurately list the current non-Windows doctor checks.
- Lines 50-58 correctly scope Windows/PowerShell as deferred legacy usage.

No stale statement found in this file.

### `docs/operations/phase1-smoke-ladder.md`

Verdict: consistent with current Linux/CachyOS Phase 1 path.

Good/current lines:

- Line 3 correctly says Linux/CachyOS is the active Phase 1 target and Windows/PowerShell evidence is historical/non-target.
- Line 5 correctly describes `scripts/phase1_smoke_ladder.py` as the active Linux/CachyOS gate runner.
- Lines 11-19 give the current normal and fresh-shell Linux invocations.
- Lines 22-27 give the correct defaults:
  - binary: `target/debug/tallow`
  - report: `artifacts/phase1/phase1_smoke_ladder_report.json`
- Lines 31-35 match current script options.
- Lines 38-59 match current required rungs in `scripts/phase1_smoke_ladder.py`.
- Lines 60-62 correctly document the default non-live browser safety behavior.
- Lines 82-84 correctly classify `scripts/phase1_smoke_ladder.ps1` as legacy/non-active.

Minor note: the fresh-shell example on line 19 hardcodes `/mnt/Personal/Nixe`. That is correct for this workspace/evidence path, but if this doc is intended for portable operator use later it may need a placeholder or `$(pwd)` variant.

No blocking stale statement found in this file.

### `docs/operations/quickstart.md`

Verdict: stale for Phase 1 Linux/CachyOS operator quickstart.

Stale/Windows-only lines:

- Line 3: `Run all commands from repo root (`E:\Nixe`).`
- Lines 7-10: PowerShell preflight requiring `.\.tallow-bin\tallow.exe`.
- Lines 16-55: all launch examples are PowerShell `.ps1` invocations.
- Lines 78-96: failure-inspection commands are PowerShell-only.

Gaps:

- No Linux/CachyOS repo root path or shell examples.
- No native `cargo build --locked --bin tallow && ./target/debug/tallow doctor` preflight.
- No `python3 scripts/phase1_smoke_ladder.py` smoke ladder gate.
- No mention that Windows/PowerShell is legacy/deferred for current Phase 1.

This doc should be updated before claiming the operator docs consistently describe the Phase 1 Linux path.

### `docs/operations/operator-checklist.md`

Verdict: stale for Phase 1 Linux/CachyOS operator checklist.

Stale/Windows-only lines:

- Line 21: `Confirm binary is the validated runtime (`E:\Nixe\.tallow-bin\tallow.exe`) ...`
- Line 22: `Confirm script exists ... (`E:\Nixe\scripts\...`)`.
- Lines 71-89: quick verification commands are PowerShell-only.

Gaps:

- Does not include native Linux/CachyOS `tallow doctor` as a pre-run/release gate.
- Does not include `scripts/phase1_smoke_ladder.py` or its report path.
- Does not describe Windows/PowerShell as deferred/non-target.
- Still centers scraper batch artifacts rather than the Phase 1 runtime/toolchain/smoke evidence path.

This doc should be updated before claiming Phase 1 operator docs are consistent.

### `docs/operations/troubleshooting.md`

Verdict: partially stale / incomplete for Phase 1 Linux path.

Stale-ish line:

- Line 70: `If one `tallow.exe` succeeds and another fails ...` is Windows-specific wording.

Gaps:

- No Linux/CachyOS triage path for `./target/debug/tallow doctor` failures.
- No smoke ladder report path or active blocker mapping.
- No guidance to inspect `artifacts/doctor/tallow_doctor_report.json` or `artifacts/phase1/phase1_smoke_ladder_report.json`.
- The file remains useful for high-parallel scraper runtime/capability issues, but not sufficient as the Phase 1 Linux/CachyOS troubleshooting entrypoint.

Recommended update before final Phase 1 docs signoff: add a short top-level Linux/CachyOS Phase 1 triage section and make `tallow.exe` wording platform-neutral or explicitly Windows-only.

### `docs/mega/tallow-1000x-docs-contract-map.md`

Verdict: mostly useful but stale/incomplete for post-Phase-1 docs authority.

Stale/incomplete lines:

- Lines 3-4: `Date: 2026-05-31` and `Status: Phase 0 integrated baseline` are stale relative to the Phase 1 Linux/CachyOS closure evidence.
- Line 45: quickstart caution says it `Should point to canonical binary and safe PowerShell invocation after Phase 1`; Phase 1 Linux/CachyOS is now the active path, so this caution should be updated to say the quickstart is stale until it points to native Linux/CachyOS doctor/smoke commands and treats PowerShell as legacy/deferred.
- Line 51: operator checklist caution says it `Should include Phase 1 smoke ladder`; this is still an open gap and should be retained/escalated.
- Line 52: tallow-doctor row is current and correctly identifies active Linux/CachyOS `tallow doctor` plus legacy Windows script.

Gaps:

- `docs/operations/phase1-smoke-ladder.md` is not listed as an implemented helper doc even though it is now an active Phase 1 gate doc.
- `docs/mega/phase1-linux-doctor-smoke-report.md` is not listed as evidence in the map.
- The map does not flag `docs/operations/quickstart.md` and `docs/operations/operator-checklist.md` strongly enough as drift risk for the active Linux/CachyOS target.

This map should be refreshed before using it as a final Phase 1 documentation authority index.

## Additional stale Phase 1 operator docs found outside the required list

These were not in the requested inspection list, but they are under `docs/operations/` and directly describe Phase 1 bootstrap/release. They should be updated before saying Phase 1 operator docs are finished.

### `docs/operations/tallow-runtime-bootstrap.md`

Major stale lines:

- Lines 7-19: `Current Gate` still says to run only PowerShell scripts:
  - `powershell ... .\scripts\tallow_doctor.ps1`
  - `powershell ... .\scripts\phase1_smoke_ladder.ps1`
- Lines 24-25: report paths use Windows backslashes only.
- Lines 28-38: `Current Known Failure` centers Windows `0xC0000135` as current.
- Lines 87-90: browser checks use `.\.tallow-bin\tallow.exe` only.
- Lines 96-107: Phase 1 exit criteria use `.\.tallow-bin\tallow.exe` and PowerShell scripts instead of the native Linux/CachyOS commands.

This appears to be the biggest stale Phase 1 operator doc outside the required list.

### `docs/operations/release-bootstrap-checklist.md`

Major stale lines:

- Lines 7-8: checklist requires `scripts\tallow_doctor.ps1` and `scripts\phase1_smoke_ladder.ps1`.
- Line 11: browser path check uses `.\.tallow-bin\tallow.exe browser path`.
- Lines 18-28: commands are from `E:\Nixe`, PowerShell, and `.\.tallow-bin\tallow.exe`.
- Line 46: evidence asks for Windows version/shell.
- Lines 53-54: report paths use Windows backslashes only.

This release checklist should be updated or explicitly marked Windows legacy/deferred before final Phase 1 operator docs signoff.

## Overall consistency result

Not ready to claim all operator docs consistently describe the current Phase 1 Linux/CachyOS path.

Current and aligned:

- `docs/operations/tallow-doctor.md`
- `docs/operations/phase1-smoke-ladder.md`

Needs update before final Phase 1 docs signoff:

- `docs/operations/quickstart.md`
- `docs/operations/operator-checklist.md`
- `docs/operations/troubleshooting.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`
- Also discovered: `docs/operations/tallow-runtime-bootstrap.md`
- Also discovered: `docs/operations/release-bootstrap-checklist.md`

## Confidence

High.

Reason: the two active Linux/CachyOS gate docs were checked against the actual Rust doctor implementation and Python smoke ladder script, and stale Windows/PowerShell references were line-scanned in the requested docs plus adjacent Phase 1 operations docs. No files were modified except this report.
