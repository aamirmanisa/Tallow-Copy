# Agent 03 — Phase 1 smoke ladder safety and coverage review

Reviewed at: 2026-06-12T13:40:15Z

Scope: report-only review of `scripts/phase1_smoke_ladder.py`, `docs/operations/phase1-smoke-ladder.md`, and the Phase 1 exit criteria in `docs/mega/tallow-1000x-blocker-register.md`. I did **not** run the full smoke ladder.

## Commands run

```bash
cd /mnt/Personal/Nixe && python3 -m py_compile scripts/phase1_smoke_ladder.py
```

Exit code: `0`

Output: *(empty)*

```bash
cd /mnt/Personal/Nixe && git status --short -- scripts/__pycache__ docs/mega/phase1-finalization-10agent/agent-03-smoke-ladder-safety.md scripts/phase1_smoke_ladder.py docs/operations/phase1-smoke-ladder.md docs/mega/tallow-1000x-blocker-register.md
```

Output before this report file was written:

```text
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/operations/phase1-smoke-ladder.md
?? scripts/phase1_smoke_ladder.py
```

Cleanup note: `python3 -m py_compile` created `scripts/__pycache__/phase1_smoke_ladder.cpython-311.pyc`; I removed that generated pyc and verified no matching `phase1_smoke_ladder*.pyc` remained. The only intended file modification from this agent is this report.

## Coverage findings

- **Locked cargo commands: OK.** The active ladder uses `--locked` for every cargo gate command:
  - `cargo check --locked`
  - `cargo build --locked --bin tallow`
  - `cargo test --locked --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture`
  - `cargo test --locked --test browser_flow_runtime_integration -- --nocapture --test-threads=1`
- **Required Phase 1 rungs: covered.** The script covers the Phase 1 minimum exit criteria listed in the blocker register:
  - platform/toolchain: `uname -a`, `cargo --version`, `rustc --version`, `git --version`
  - advisory tools matching `|| true` criteria: `node --version`, `npm --version` as non-required warnings
  - build/check: `cargo check --locked`, `cargo build --locked --bin tallow`
  - targeted browser/codegen tests: both listed targeted cargo tests
  - binary checks: binary present/executable, `--version`, `version`, `doctor`, `check examples/hello_simple.tl`, `run examples/hello_simple.tl`, `browser path`
- **Docs alignment: OK.** `docs/operations/phase1-smoke-ladder.md` lists the same default rungs and the fresh-shell gate command. `docs/mega/tallow-1000x-blocker-register.md` Phase 1 minimum exit criteria are aligned with the script's default ladder.

## Browser/live safety findings

- **Default targeted tests are forced non-live: OK.** When targeted tests are not skipped, the script copies the environment and forcibly sets `TALLOW_RUN_BROWSER_LIVE_TESTS=0` before both targeted cargo test invocations. This overrides a caller shell that exported the live flag.
- **Docs state the same safety contract: OK.** `docs/operations/phase1-smoke-ladder.md` explicitly says the default ladder is non-live and verifies resolver/path behavior only.
- **Binary browser rung is path-only: OK.** The binary browser rung is `tallow browser path`, not a live launch command.

## Report schema and failure behavior

- **Report schema: adequate for Phase 1.** The JSON report includes `schema_version`, ladder name/target, start/finish timestamps, repo/binary/report paths, fresh-shell metadata, `passed`, pass/warn/fail summary, `active_blockers`, and per-rung results with command, exit code, duration, trimmed output, and blocker IDs.
- **Active blockers: implemented.** `active_blockers` is computed from failed or warning rungs. Required failures automatically add `BLK-006` unless already present, while each rung also carries its more specific blocker IDs.
- **Exit status: correct.** The script exits `0` only when there are no failed required rungs; optional warnings do not make `passed` false.
- **Continue-after-failure: mostly OK.** `SmokeLadder.run()` records failures/timeouts/startup errors and returns without raising, so later independent rungs continue. If the binary is missing/non-executable, the script records that required failure and skips binary subcommands.

## Gaps and risks

- **Stale binary caveat after failed build.** If `cargo build --locked --bin tallow` fails but an older executable still exists at `target/debug/tallow` or the supplied `--tallow-binary`, the script will still run the binary rungs against that existing binary. The overall report still fails because the build rung failed, so this does not falsely pass the gate, but it can make binary-rung evidence look healthier than the failed build warrants. A future hardening could mark binary rungs dependent on a successful build or record binary mtime/hash.
- **Traceability gap.** The report records platform/PATH metadata but not `git rev-parse HEAD`, dirty state, or source file hashes. In this dirty/untracked worktree, that limits provenance of Phase 1 evidence.
- **Mutation risk is low for source, but not zero for workspace/cache.** `--locked` prevents Cargo.lock updates, and I did not see source-mutating commands in the ladder. However, running the full ladder will still write/update `target/`, the smoke report under `artifacts/phase1/`, likely doctor artifacts under `artifacts/doctor/`, and potentially Cargo cache/index state outside the repo if dependencies are missing. The docs call the ladder "non-destructive" but do not spell out these expected write locations.
- **User-supplied binary path risk.** `--tallow-binary` may point outside the repo. The report captures the path, but the ladder does not enforce that the smoked binary was produced by the current workspace.

## Overall assessment

- Coverage confidence: **high** for the stated Phase 1 exit criteria.
- Safety confidence: **high** for non-live browser-test behavior; **medium-high** for accidental mutation safety because normal cargo/doctor/report artifact writes are expected but under-documented.
- Gate correctness confidence: **high** that any required rung failure makes the ladder exit non-zero; **medium-high** that binary evidence always represents the just-built workspace due to the stale-binary caveat.

No blocking issue found for using `scripts/phase1_smoke_ladder.py` as the Linux/CachyOS Phase 1 regression gate, with the caveats above documented for future hardening.
