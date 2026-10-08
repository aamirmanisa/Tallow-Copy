# Phase 10 Final Independent QA Report

Verdict: **PASS**

Phase: `phase10-benchmarks-firecrawl` — benchmark protocol, quality metrics, and Firecrawl comparison.

Scope accepted here is strictly the Linux/CachyOS **local/mock/offline** closure slice. This QA does **not** accept live scraping/crawling, Firecrawl service/API execution, paid API usage, production scraper readiness, deploy/release readiness, Windows support, or performance/vendor-superiority claims.

## What I inspected

- `docs/benchmarks/fixtures/phase10-local-corpus.json`
- `scripts/benchmark_phase10_fixture.py`
- `scripts/compare_tallow_firecrawl_offline.py`
- `tests/test_phase10_benchmark_protocol.py`
- `docs/benchmarks/benchmark-protocol.md`
- `docs/benchmarks/phase10-local-fixture-benchmark.md`
- Proof artifacts under:
  - `artifacts/phase10/local-fixture-benchmark/tallow-local/`
  - `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/`
  - `artifacts/phase10/local-fixture-comparison/`
- Phase 10 metadata/report workspace under `docs/mega/phase10-benchmarks-firecrawl-10agent/`.

## Commands run

### Required validation commands

```bash
python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py tests/test_phase10_benchmark_protocol.py
```

Result: exit `0`; no compiler diagnostics.

```bash
python3 -B -m unittest tests.test_phase10_benchmark_protocol -v
```

Result: exit `0`; all 6 tests passed:

- `test_artifact_manifest_hashes_match_final_files` ... ok
- `test_cli_help_exists_for_phase10_tools` ... ok
- `test_fixture_generator_emits_required_protocol_artifacts` ... ok
- `test_fixture_generator_refuses_non_fixture_urls` ... ok
- `test_offline_comparator_writes_non_claims_and_refuses_mismatched_corpus` ... ok
- `test_raw_jsonl_rows_match_protocol_fields_and_quality_metrics` ... ok

Summary: `Ran 6 tests in 0.604s`, `OK`.

```bash
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json
python3 scripts/compare_tallow_firecrawl_offline.py --verify-manifest artifacts/phase10/local-fixture-comparison/artifact_manifest.json
```

Result: all exited `0`:

- `artifact manifest verified: artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json`
- `artifact manifest verified: artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json`
- `artifact manifest verified: artifacts/phase10/local-fixture-comparison/artifact_manifest.json`

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Result: exit `0`; smoke ladder summary:

- `Summary: pass=14 warn=0 fail=0`
- Report path emitted by the smoke script: `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`

### Additional safe validation command

```bash
./target/debug/tallow check scripts/benchmark_batch_http.tl
```

Result: exit `0`; `check passed: 1 items, 9 warning(s)`. The warnings are the known existing undefined-variable/CRA-class warnings reported by the orchestrator.

### Artifact integrity spot-check script

I also ran a local Python integrity check over the Phase 10 artifacts. Result summary:

- `artifacts/phase10/local-fixture-benchmark/tallow-local required_present=True missing=[]`
  - provider `tallow-local`
  - mode `local_fixture`
  - protocol `1.0-local-offline`
  - scope `local_fixture_only`
  - targets `3`
  - validation passed `2`, validation failures `1`
  - all raw URLs are `fixture://`
  - all required raw row fields present
  - `kpi.csv` has 8 metric rows
  - `errors.csv` has 2 error-class rows
- `artifacts/phase10/local-fixture-benchmark/firecrawl-mock required_present=True missing=[]`
  - provider `firecrawl-mock`
  - mode `local_fixture`
  - protocol `1.0-local-offline`
  - scope `local_fixture_only`
  - targets `3`
  - validation passed `2`, validation failures `1`
  - all raw URLs are `fixture://`
  - all required raw row fields present
  - `kpi.csv` has 8 metric rows
  - `errors.csv` has 2 error-class rows
- `artifacts/phase10/local-fixture-comparison required_present=True missing=[]`
  - status `PASS`
  - comparison mode `offline_fixture`
  - Firecrawl mode `mock_fixture_projection`
  - validation parity `3/3`
  - extracted-field parity `3/3`
  - error-class parity `3/3`
  - performance claim `not_claimed`
  - speed/cost claim `not_claimed`
- Manifest hash verification by independent script:
  - `tallow-local/artifact_manifest.json manifest_ok=True entries=7 problems=[]`
  - `firecrawl-mock/artifact_manifest.json manifest_ok=True entries=7 problems=[]`
  - `local-fixture-comparison/artifact_manifest.json manifest_ok=True entries=3 problems=[]`

## Artifact contract check

### Tallow-local benchmark run

Directory: `artifacts/phase10/local-fixture-benchmark/tallow-local/`

Required files present:

- `config.json`
- `summary.json`
- `kpi.csv`
- `errors.csv`
- `raw.jsonl`
- `system-metrics.json`
- `artifact_manifest.json`

Additional expected log artifact present:

- `command-log.txt`

The run records `provider: tallow-local`, `mode: local_fixture`, `measurement_scope: local_fixture_only`, `protocol_version: 1.0-local-offline`, and `window_id: A`. The summary records 3 fixture targets, 2 validation passes, and 1 validation failure.

### Firecrawl-mock benchmark run

Directory: `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/`

Required files present:

- `config.json`
- `summary.json`
- `kpi.csv`
- `errors.csv`
- `raw.jsonl`
- `system-metrics.json`
- `artifact_manifest.json`

Additional expected log artifact present:

- `command-log.txt`

The run records `provider: firecrawl-mock`, `mode: local_fixture`, `measurement_scope: local_fixture_only`, `protocol_version: 1.0-local-offline`, and `window_id: A`. The summary records 3 fixture targets, 2 validation passes, and 1 validation failure.

### Offline comparison artifacts

Directory: `artifacts/phase10/local-fixture-comparison/`

Required files present:

- `comparison.json`
- `comparison.csv`
- `comparison.md`
- `artifact_manifest.json`

The comparison records `comparison_mode: offline_fixture`, `firecrawl_mode: mock_fixture_projection`, `status: PASS`, and full parity across target coverage, validation outcomes, extracted fields, and error classes.

## Fixture and protocol checks

- The corpus uses only `fixture://` URLs.
- The corpus contains exactly the expected tiny offline fixture shape: two passing validation cases and one expected validation failure.
- The benchmark generator validates the corpus before writing artifacts and refuses non-`fixture://` URLs.
- The benchmark generator uses only Python stdlib imports and labels the output as local/offline fixture data.
- The comparator verifies input manifests, rejects non-fixture URLs in input rows, requires matching corpus and manifest IDs, requires matching target coverage, and labels Firecrawl as `mock_fixture_projection`.
- Unit tests cover required artifacts, raw protocol fields, non-fixture URL refusal, comparator non-claims, mismatched-corpus refusal, and manifest hash verification.

## Non-claims check

I checked the final Phase 10 docs/artifacts for prohibited claims. The accepted local/offline closure preserves these boundaries:

- No live external scraping/crawling claim.
- No Firecrawl service startup claim.
- No Firecrawl hosted/cloud API run claim.
- No paid API/proxy/secret use claim.
- No throughput, latency, cost, or performance superiority claim.
- No Tallow-vs-Firecrawl vendor-superiority claim.
- No production scraper readiness claim.
- No deploy/release readiness claim.
- No Windows support claim.

The docs and artifacts instead explicitly state local/offline fixture scope and non-claims, including `performance_claim: not_claimed`, `speed_cost_claim: not_claimed`, `firecrawl_started=false`, and non-claim booleans such as `no_live_external_scraping`, `no_firecrawl_service_startup`, `no_firecrawl_hosted_api`, `no_paid_api`, `no_performance_claim`, `no_production_readiness_claim`, and `no_windows_support_claim`.

## Notes

- The broader worktree was already dirty before this QA; I did not attempt to revert unrelated work.
- Running the required `phase1_smoke_ladder.py` command emits/updates its Phase 1 report as part of normal operation.
- Shared mega status files still contain pre-QA/open-blocker wording in places; the Phase 10 README says shared status updates are to happen only after gates and final independent QA pass. I did not edit those files because this agent was instructed to write only this QA report.

## Final verdict

**PASS** — the scoped Linux/CachyOS local/mock/offline Phase 10 benchmark protocol tooling and Firecrawl mock comparison satisfy the requested artifact contract, integrity checks, validation gates, and non-claim boundaries. Live/paid/production/Firecrawl-service/performance-superiority claims remain explicitly deferred and unaccepted.
