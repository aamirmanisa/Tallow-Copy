# Agent 08 — P2-005 Benchmark Scaffolding + P2-006 CI Gates

Date: 2026-06-22  
Repo: `/mnt/Personal/Nixe`  
Coordination dir: `.hermes/agent-runs/tallow-production-kanban-2026-06-22`

## Summary

Inspected the P2-005/P2-006 plan, benchmark docs/scripts/tests, and current GitHub Actions workflows. I did **not** run live benchmarks, did **not** start Firecrawl, did **not** use paid APIs/secrets, and did **not** deploy.

Because the main worktree is already very dirty and the relevant benchmark/CI files are mostly untracked, I did not apply CI changes directly. Instead I produced a validated proposed patch:

- Patch: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08-p2-005-p2-006-ci-gates-proposed.patch`
- Candidate script copy: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py`
- Candidate workflow copy: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow-production-ci-gates.yml`

## Dirty worktree observation

Relevant scoped status before applying any source patch:

```text
?? .github/workflows/production-gates.yml
?? .github/workflows/tallow-scraper-tools-ci.yml
?? docs/benchmarks/
?? scripts/benchmark_phase10_fixture.py
?? scripts/compare_tallow_firecrawl_offline.py
?? tests/test_phase10_benchmark_protocol.py
```

The repo also has many unrelated modified/untracked files outside this scope. I therefore kept implementation artifacts in the coordination directory and left the repo source tree unmodified by Agent 08.

## What I inspected

### Plan requirements

From `docs/plans/2026-06-22-tallow-production-kanban-workflow.md`:

- `P2-005` requires benchmark matrix scaffolding, local/offline runner, and live/paid/provider benchmark gates.
- `P2-006` minimum commands are:
  - `cargo check --locked`
  - `cargo test --locked --test browser_contracts`
  - `cargo test --locked --test request_plan_cli -- --nocapture`
  - `python3 -B -m unittest tests.test_phase2_request_plan_builder -v`
  - `python3 -B -m unittest tests.test_phase2_request_plan_runner -v`
  - `python3 -B -m unittest tests.test_phase5_extraction_rows -v`
  - `python3 -B -m unittest tests.test_phase9_compliance_gate -v`
  - `python3 scripts/phase1_smoke_ladder.py`
  - `python3 scripts/validate_tallow_contracts.py`

### P2-005 benchmark files

Inspected:

- `docs/benchmarks/benchmark-protocol.md`
- `docs/benchmarks/phase10-local-fixture-benchmark.md`
- `docs/benchmarks/fixtures/phase10-local-corpus.json`
- `scripts/benchmark_phase10_fixture.py`
- `scripts/compare_tallow_firecrawl_offline.py`
- `tests/test_phase10_benchmark_protocol.py`

Findings:

- Local/offline profile is explicit: `protocol_version: 1.0-local-offline`, `measurement_scope: local_fixture_only`.
- Corpus uses only `fixture://` URLs and includes a negative validation fixture.
- Fixture generator refuses non-`fixture://` URLs before writing run artifacts.
- Firecrawl path is `firecrawl-mock`, not service/API output.
- Artifacts include non-claims: no live external scraping, no Firecrawl service/API, no paid API, no secrets, no performance/superiority/production-readiness claim.
- Comparator verifies local fixture mode, protocol version, corpus/manifest match, fixture URLs only, and hash-checked manifests.

### Current CI config

Inspected:

- `.github/workflows/ci.yml`
- `.github/workflows/production-gates.yml`
- `.github/workflows/tallow-scraper-tools-ci.yml`

Findings:

- Existing tracked root `ci.yml` is generic Rust CI (`cargo check --all-targets`, `cargo test --lib`, fmt/clippy/audit/deny). It does **not** encode the P2-006 minimum gate list.
- `production-gates.yml` is untracked and scoped to `tallow-search/api` production gates, not root Tallow P2-006.
- `tallow-scraper-tools-ci.yml` is untracked and only runs PowerShell dry-run capable tools; it is not the P2-006 root gate matrix.

## Proposed CI gate patch

Patch path:

```text
.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08-p2-005-p2-006-ci-gates-proposed.patch
```

The proposed patch adds:

1. `scripts/tallow_production_ci_gates.py`
   - Defines required P2-006 gate matrix plus P2-005 benchmark scaffold checks.
   - Has `--list`, `--check-workflow`, and `--run` modes.
   - Refuses default CI execution if live/paid/Firecrawl env flags are set.
   - Forces non-live env defaults for command execution:
     - `TALLOW_RUN_BROWSER_LIVE_TESTS=0`
     - `TALLOW_RUN_LIVE_BENCHMARKS=0`
     - `FIRECRAWL_DISABLED=1`
   - Rejects known live/paid benchmark command fragments in the default matrix.

2. `.github/workflows/tallow-production-ci-gates.yml`
   - Offline/fail-closed Ubuntu CI workflow.
   - Runs workflow self-check, then runs the script matrix.
   - Does not configure secrets, Firecrawl, paid APIs, live benchmark approvals, or deploy steps.

## Proposed gate list

| Gate id | Card | Command |
| --- | --- | --- |
| `p2-006-cargo-check` | P2-006 | `cargo check --locked` |
| `p2-006-browser-contracts` | P2-006 | `cargo test --locked --test browser_contracts` |
| `p2-006-request-plan-cli` | P2-006 | `cargo test --locked --test request_plan_cli -- --nocapture` |
| `p2-006-request-plan-builder` | P2-006 | `python3 -B -m unittest tests.test_phase2_request_plan_builder -v` |
| `p2-006-request-plan-runner` | P2-006 | `python3 -B -m unittest tests.test_phase2_request_plan_runner -v` |
| `p2-006-extraction-rows` | P2-006 | `python3 -B -m unittest tests.test_phase5_extraction_rows -v` |
| `p2-006-compliance-gate` | P2-006 | `python3 -B -m unittest tests.test_phase9_compliance_gate -v` |
| `p2-006-phase1-smoke` | P2-006 | `python3 scripts/phase1_smoke_ladder.py` |
| `p2-006-contract-validation` | P2-006 | `python3 scripts/validate_tallow_contracts.py` |
| `p2-005-benchmark-protocol` | P2-005 | `python3 -B -m unittest tests.test_phase10_benchmark_protocol -v` |
| `p2-005-benchmark-help` | P2-005 | `python3 scripts/benchmark_phase10_fixture.py --help` |

## Commands run and observed results

### Benchmark scaffolding verification

```bash
python3 -B -m unittest tests.test_phase10_benchmark_protocol -v
```

Result: exit `0`; `Ran 6 tests in 0.671s`; `OK`.

```bash
python3 scripts/benchmark_phase10_fixture.py --help
```

Result: exit `0`; help printed. The help text states the script performs no network I/O and accepts local fixture corpus/output/provider/run parameters only.

```bash
python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py tests/test_phase10_benchmark_protocol.py
```

Result: exit `0`.

### P2-006 adjacent gate verification

```bash
python3 -B -m unittest tests.test_phase2_request_plan_builder tests.test_phase2_request_plan_runner tests.test_phase5_extraction_rows tests.test_phase9_compliance_gate -v
```

Result: exit `0`; `Ran 30 tests in 17.138s`; `OK`.

```bash
python3 scripts/validate_tallow_contracts.py
```

Result: exit `0`; `contract validation passed`.

```bash
cargo check --locked
```

Result: exit `0`; finished dev profile in `1m 19s`; warnings only.

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --locked --test browser_contracts
```

Result: exit `0`; `5 passed; 0 failed`.

```bash
cargo test --locked --test request_plan_cli -- --nocapture
```

Result: exit `0`; `20 passed; 0 failed`.

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Result: exit `0`; `Summary: pass=15 warn=0 fail=0`.

Note: I ran the reduced smoke ladder because `cargo check` and the targeted Rust tests were already run separately above. The proposed CI workflow uses the full P2-006 command text.

### Proposed patch/script validation

```bash
python3 -m py_compile .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py
```

Result: exit `0`.

```bash
python3 .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py --list
```

Result: exit `0`; printed 11 gates.

```bash
python3 .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py --check-workflow .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow-production-ci-gates.yml
```

Result: exit `0`; `CI workflow gate check passed`; `required_gate_count=11`.

```bash
TALLOW_RUN_BROWSER_LIVE_TESTS=1 FIRECRAWL_API_KEY=*** python3 .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py --run
```

Result: exit `2`; fail-closed before running any gates:

```text
TALLOW_RUN_BROWSER_LIVE_TESTS must be unset/false for CI gates
FIRECRAWL_API_KEY must not be set for default CI gates
```

```bash
git -C /mnt/Personal/Nixe apply --check .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08-p2-005-p2-006-ci-gates-proposed.patch
```

Result: exit `0`; patch applies cleanly if/when source-tree application is approved.

## Live benchmark / Firecrawl / paid API gate assessment

Current P2-005 scaffold is fail-closed/gated for live benchmarking because:

- Fixture generator accepts only `fixture://` URLs and refuses non-fixture URLs before artifact writes.
- Firecrawl comparison is mock-only (`firecrawl-mock`, `mock_fixture_projection`) and validates offline fixture mode.
- Docs explicitly preserve non-claims for live external scraping/crawling, Firecrawl service/API, paid API, secrets, performance, superiority, production readiness, and Windows support.
- Proposed CI gate runner additionally rejects live/paid/Firecrawl env flags by default and does not include any live benchmark command.

## Files created by Agent 08

All created under the coordination directory only:

- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08-p2-005-p2-006-ci-bench.md`
- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08-p2-005-p2-006-ci-gates-proposed.patch`
- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow_production_ci_gates.py`
- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent08_tallow-production-ci-gates.yml`

No repo source/workflow patch was applied directly because of the existing dirty worktree.

## Issues / follow-ups

- Worktree is heavily dirty with many unrelated changes; source patch should be applied only after coordination/ownership is clear.
- Existing root `.github/workflows/ci.yml` does not satisfy P2-006 by itself.
- Proposed CI gate patch is ready for review/application and was checked with `git apply --check`.
- Full P2-006 CI command `python3 scripts/phase1_smoke_ladder.py` was not run exactly; the reduced smoke plus explicit cargo/Rust/Python gates passed locally.
