# Phase 10 Final Integration Report

Phase: `phase10-benchmarks-firecrawl` — Benchmark protocol, quality metrics, and Firecrawl comparison
Final verdict: `accepted` for the scoped local/offline proof only
Timestamp: 2026-06-13T09:27:26Z
Target platform: Linux/CachyOS

## Acceptance boundary

Phase 10 is accepted only for local/mock/offline benchmark protocol tooling, artifact validation, and fixture-based Firecrawl comparison scaffolding.

This acceptance does not claim live external scraping/crawling, Firecrawl service startup/readiness, hosted or paid API comparison, production scraper readiness, performance superiority, deploy/release readiness, or Windows support. Any live benchmark, paid API use, Firecrawl startup, proxy/secret use, or production target run requires explicit human approval and separate evidence.

## 10-agent sweep

Report-only agents 01-09 wrote:

- `agent-01-current-state.md`
- `agent-02-contract-surface.md`
- `agent-03-runtime-implementation.md`
- `agent-04-test-plan.md`
- `agent-05-compliance-security.md`
- `agent-06-docs-status.md`
- `agent-07-artifacts-observability.md`
- `agent-08-integration-design.md`
- `agent-09-validation-matrix.md`

Final independent QA wrote:

- `final-independent-qa-report.md`

QA verdict: PASS.

## Serial integration summary

Implemented the smallest truthful closure slice proposed by the reports:

- Added `docs/benchmarks/fixtures/phase10-local-corpus.json`, a tiny `fixture://`-only corpus with two passing validation fixtures and one expected validation failure.
- Added `scripts/benchmark_phase10_fixture.py`, a stdlib-only Linux-native fixture benchmark generator that refuses non-`fixture://` URLs and emits the official artifact names:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
  - `artifact_manifest.json`
- Added `scripts/compare_tallow_firecrawl_offline.py`, a fail-closed offline comparator for `tallow-local` and `firecrawl-mock` fixture outputs. It verifies input manifests, requires matching corpus/manifest/target IDs, writes `comparison.json`, `comparison.csv`, `comparison.md`, and `artifact_manifest.json`, and marks speed/cost/performance as `not_claimed`.
- Added `tests/test_phase10_benchmark_protocol.py` with unittest coverage for CLI help, required artifacts, raw JSONL protocol fields, non-fixture URL refusal, comparator non-claims and mismatch refusal, and manifest SHA-256/size integrity.
- Updated `docs/benchmarks/benchmark-protocol.md` with the `1.0-local-offline` Phase 10 closure profile.
- Added `docs/benchmarks/phase10-local-fixture-benchmark.md` with commands, blocker mapping, and non-claims.
- Generated proof artifacts under:
  - `artifacts/phase10/local-fixture-benchmark/tallow-local/`
  - `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/`
  - `artifacts/phase10/local-fixture-comparison/`

## TDD evidence

RED:

- `python3 -B -m unittest tests.test_phase10_benchmark_protocol -v`
- Result: failed before implementation because `scripts/benchmark_phase10_fixture.py`, `scripts/compare_tallow_firecrawl_offline.py`, and the fixture corpus were missing.

GREEN:

- `python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py tests/test_phase10_benchmark_protocol.py`
- Result: passed.
- `python3 -B -m unittest tests.test_phase10_benchmark_protocol -v`
- Result: 6 tests OK.

## Proof artifact evidence

Generation commands:

```bash
python3 scripts/benchmark_phase10_fixture.py --corpus docs/benchmarks/fixtures/phase10-local-corpus.json --provider tallow-local --run-id phase10-local-tallow --window-id A --concurrency-level 1 --output-dir artifacts/phase10/local-fixture-benchmark/tallow-local
python3 scripts/benchmark_phase10_fixture.py --corpus docs/benchmarks/fixtures/phase10-local-corpus.json --provider firecrawl-mock --run-id phase10-local-firecrawl-mock --window-id A --concurrency-level 1 --output-dir artifacts/phase10/local-fixture-benchmark/firecrawl-mock
python3 scripts/compare_tallow_firecrawl_offline.py --tallow-run-dir artifacts/phase10/local-fixture-benchmark/tallow-local --firecrawl-run-dir artifacts/phase10/local-fixture-benchmark/firecrawl-mock --output-dir artifacts/phase10/local-fixture-comparison
```

Observed result:

- Both benchmark fixture generators reported `network_io=none` and `performance_claim=not_claimed`.
- Comparator reported `comparison_mode=offline_fixture` and `performance_claim=not_claimed`.
- `artifacts/phase10/local-fixture-benchmark/tallow-local/summary.json` reports `targets_total=3`, `success_count=2`, `validation_failures=1`, `measurement_scope=local_fixture_only`, and `protocol_version=1.0-local-offline`.
- `artifacts/phase10/local-fixture-comparison/comparison.json` reports `status=PASS`, `comparison_mode=offline_fixture`, `firecrawl_mode=mock_fixture_projection`, and 3/3 validation, field, and error-class parity.

Manifest verification commands:

```bash
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-comparison/artifact_manifest.json
```

Observed result: all three artifact manifests verified.

## Gate bundle

Commands run and final results:

- `python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py tests/test_phase10_benchmark_protocol.py` -> passed.
- `python3 -B -m unittest tests.test_phase10_benchmark_protocol -v` -> 6 tests OK.
- `./target/debug/tallow check scripts/benchmark_batch_http.tl` -> passed with existing warnings: `check passed: 1 items, 9 warning(s)`.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` -> `Summary: pass=14 warn=0 fail=0`.
- Status-doc presence gate -> `status docs present`.
- Final independent QA reran py_compile, unittest, all three manifest verification commands, the Phase 1 smoke ladder, and the Tallow benchmark static check -> PASS.

## Blocker updates

- `BLK-013`: complete for the Phase 10 local/offline protocol path. The official live matrix and legacy script parity remain human-gated/follow-up work.
- `BLK-014`: complete for fixture validation-quality accounting. The proof records validation pass/failure and keeps April live-like evidence classified as calibration; it does not claim extraction/performance superiority.
- `BLK-016`: complete for offline/mock Firecrawl comparison scaffolding. Live Firecrawl service/API benchmarking remains human-gated.

## Non-claims / human gates retained

- No live external scraping/crawling was performed.
- Firecrawl service was not started.
- Firecrawl hosted/cloud API was not called.
- No paid API, proxy, credential, vault, or secret was used.
- No large benchmark run or official monthly matrix was executed.
- No throughput, latency, cost, 1000x/10000x, or provider superiority claim is made.
- No production scraper readiness, deploy/release readiness, or Windows support claim is made.

## Next pending phase

Next pending phase in `.hermes/phase-autopilot.yaml` after Phase 10 acceptance:

- `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds.
