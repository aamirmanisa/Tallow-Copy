# Agent 07 — Smoke Ladder

## Summary

Static inspection only. I did not run the Phase 1 smoke ladder because the default target is a Windows `.exe` (`.tallow-bin\tallow.exe`) and the blocker register already records Windows runtime/PATH failures; running the broad ladder from this Linux agent would likely produce environment noise rather than useful Phase 1 evidence.

Overall: the current smoke ladder is a useful non-destructive diagnostic and already writes a structured JSON artifact, but it does not fully cover the Phase 1 minimum exit criteria. The main gaps are missing `tallow version`, using a generated artifact hello file instead of `examples\hello_simple.tl`, treating missing `cargo`/toolchain checks as warnings even though Phase 1 exit requires them, and weak fresh-shell/actionable-blocker evidence.

## Evidence inspected

- `scripts/phase1_smoke_ladder.ps1`
  - Artifact paths and generated hello source: lines 9-13, 147-152.
  - Result schema fields: lines 25-45, 175-191.
  - Command runner and exit-code capture: lines 77-111.
  - PATH tool probes: lines 113-133, 154-156.
  - Tallow/cargo ladder rungs: lines 158-168.
  - Script exit policy: lines 197-201.
- `docs/operations/phase1-smoke-ladder.md`
  - JSON artifact contract: lines 3-7.
  - Usage: lines 11-20.
  - Documented ladder: lines 23-37.
  - Non-destructive write scope: lines 39-41.
- `docs/mega/tallow-1000x-blocker-register.md`
  - Phase 1 status: lines 10-12.
  - Runtime/toolchain/browser/smoke-ladder blockers BLK-001 through BLK-006: lines 27-32.
  - Phase 1 minimum exit criteria: lines 47-61.
- Supporting Phase 1 docs inspected for consistency:
  - `docs/operations/tallow-runtime-bootstrap.md` lines 94-107.
  - `docs/operations/release-bootstrap-checklist.md` lines 1-59.
- `examples/hello_simple.tl` exists in the repository, but the smoke ladder does not use it.

## Current coverage

- `tallow --version`: covered.
  - Script runs `Invoke-SmokeCommand -Name "tallow-version" ... -Arguments @("--version")`.
  - Smoke ladder doc lists `tallow --version`.
- `tallow version`: not covered.
  - Blocker register and bootstrap docs require `.\.tallow-bin\tallow.exe version`.
  - Script runs `--version` and `--help`, but no `version` subcommand.
- `check/run hello_simple.tl`: partially covered, but not the required file.
  - Script writes `artifacts\phase1\phase1_hello_smoke.tl` and runs `check`/`run` against that generated file.
  - It does not check or run `.\examples\hello_simple.tl`, which is the file named in the Phase 1 minimum exit criteria.
  - `tallow check` uses `--format json`, which is useful, but it is attached to the generated smoke source rather than the canonical example.
- Browser path: covered.
  - Script runs `tallow browser path`.
- `cargo`/`rustc`/`git`: covered as PATH/version probes.
  - Script probes `cargo`, `rustc`, and `git` with `--version`.
  - It also probes `rg`, `node`, `npm`, and `pnpm`.
- `cargo check`: partially covered.
  - Script runs `cargo check` if `cargo` is available.
  - If `cargo` is missing, the rung is recorded as `warn`, not `fail`; this is weaker than the Phase 1 exit criteria, which require `cargo check` to pass or be explicitly waived.
- Structured JSON artifact output: covered.
  - Script writes `artifacts\phase1\phase1_smoke_ladder_report.json` with `schema_version`, timestamps, repo root, binary path, summary counts, and per-rung results.
- Exact exit codes: partially covered.
  - External command rungs capture `exit_code` from `$LASTEXITCODE`.
  - The script process exits `1` if any rung is `fail`, otherwise `0`.
  - Missing command/tool rungs often have no `exit_code`, exceptions are normalized to `1`, and expected/known Windows failure codes such as `0xC0000135` are not normalized or called out in hex.
- Actionable blockers: partially covered.
  - The ladder reports command, status, message, exit code, duration, and output.
  - It does not map failures to BLK IDs, VC++ runtime remediation, PATH remediation, browser remediation, or waiver guidance.
- Fresh-shell reproducibility: partially covered.
  - Bootstrap/checklist docs say Phase 1 evidence should be collected from a fresh developer shell.
  - The smoke ladder doc does not explicitly require a fresh shell.
  - The script resolves repo root from the script location, which helps reproducibility, but it does not record shell identity, OS, machine, PowerShell edition/version, PATH snapshot, working directory at invocation, or whether it was run from a fresh shell.

## Missing checks / blockers

- Missing required `tallow version` rung.
- Missing required direct `check` and `run` against `.\examples\hello_simple.tl`.
- `cargo check` is not a hard failure when `cargo` is absent, despite Phase 1 exit requiring `cargo check` to pass or be explicitly waived.
- Toolchain absence is generally downgraded to `warn`; BLK-002 treats missing Rust/Git/Node package tools on PATH as a P0 Phase 1 blocker until restored or explicitly documented.
- No direct validation that the JSON produced by `tallow check ... --format json` is parseable JSON.
- No explicit blocker/remediation mapping for known failures:
  - BLK-001: Windows `0xC0000135` / VC++ runtime dependency.
  - BLK-002: toolchain/PATH absence.
  - BLK-005: browser runtime/path verification.
  - BLK-006: smoke ladder must pass before Phase 1 exit.
- Fresh-shell evidence is insufficient for release handoff expectations in `release-bootstrap-checklist.md`.
- Script/docs drift from Phase 1 minimum exit criteria:
  - Smoke ladder doc lists `tallow --help`, but blocker-register minimum exit criteria require `tallow version` and do not list `--help`.
  - Smoke ladder doc says it writes a minimal generated hello file, while exit criteria require `examples\hello_simple.tl`.

## Proposed edits

Do not apply these yet in this batch unless explicitly authorized; `scripts/` and shared docs were inspection-only for Agent 07.

1. Add a `tallow-version-subcommand` rung:
   - Command: `.\.tallow-bin\tallow.exe version`.
   - Mark failure as Phase 1 blocking.
2. Add canonical hello-example rungs:
   - `.\.tallow-bin\tallow.exe check .\examples\hello_simple.tl`.
   - `.\.tallow-bin\tallow.exe run .\examples\hello_simple.tl`.
   - Keep the generated smoke source only if it has a distinct purpose; otherwise prefer the canonical example from the exit criteria.
3. If keeping `--format json`, validate that `tallow check ... --format json` output parses as JSON and record a separate `tallow-check-json-parse` rung.
4. Make required Phase 1 gates fail, not warn, unless an explicit waiver parameter/file is provided:
   - Missing `cargo`.
   - Missing `rustc`.
   - Missing `git`.
   - Skipped `cargo check`.
5. Add blocker hints to failed rungs:
   - `0xC0000135` / `-1073741515` => BLK-001, VC++ runtime/static CRT decision.
   - Missing `cargo`/`rustc`/`git` => BLK-002, PATH/toolchain bootstrap.
   - Browser path failure => BLK-005.
   - Any failed required rung => BLK-006.
6. Strengthen artifact metadata for fresh-shell reproducibility:
   - Record invocation command, initial working directory, shell executable, PowerShell version/edition, OS, machine name, user, PATH, `PSModulePath`, and resolved tool paths.
   - Document that the script should be run with `powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\phase1_smoke_ladder.ps1` from a fresh developer shell.
7. Align `docs/operations/phase1-smoke-ladder.md` with the blocker register and release checklist:
   - Include `tallow version`.
   - Name `.\examples\hello_simple.tl` explicitly.
   - Clarify required versus optional rungs.
   - State exact top-level script exit behavior: `0` only when all required rungs pass; `1` when any required rung fails; optional warnings do not block unless promoted by Phase 1 policy.
8. Consider writing a concise `blockers` array in the JSON report with `{id, severity, reason, remediation}` objects for actionable handoff.

## Commands run and exact outputs

No shell commands were run. I used static file inspection only and intentionally did not run `scripts/phase1_smoke_ladder.ps1` to avoid invoking Windows binaries or producing broad environment noise from this Linux agent.

## Files changed

- Created: `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-07-smoke-ladder-report.md`
