# Agent 08 — Integration design for smallest truthful Phase 10 closure slice

## Scope and verdict

Task: propose the smallest implementation slice that can close Phase 10 without live/paid/resource-heavy benchmarking.

Verdict: Phase 10 can be closed truthfully with a **local/offline protocol-conformance slice**, not with a live performance claim. The slice should add a deterministic fixture benchmark generator, an offline/mock Tallow-vs-Firecrawl comparator, documentation that separates official live benchmarking from the local closure profile, focused tests, and hash-checked proof artifacts under `artifacts/phase10/`.

This slice can downgrade/close the Phase 10 blockers only in the following bounded way:

- `BLK-013` closed for **protocol-shaped local/offline artifacts** by producing the required `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json` files.
- `BLK-014` closed for **fixture extraction-quality accounting** by validating expected fixture fields and reporting validation pass/fail/quarantine metrics, not just launcher completion.
- `BLK-016` closed for **offline apples-to-apples schema comparison** by comparing Tallow-local and Firecrawl-mock outputs over the same local fixture corpus. It must not be described as a live Firecrawl benchmark.

If Phase 10 acceptance requires actual live crawling, paid Firecrawl API calls, self-hosted Firecrawl startup, or resource-heavy official matrix runs, this report's slice is out of scope and the fallback blocker is: **Phase 10 remains blocked by `BLK-013`/`BLK-016` pending human approval, budget/secrets, compliance approval, and live infrastructure.**

## Evidence inspected

Primary files inspected:

- `docs/mega/phase10-benchmarks-firecrawl-10agent/README.md`
  - Phase objective: align benchmark scripts with official protocol and produce truthful local/mock/offline comparison tooling.
  - Blockers: `BLK-013`, `BLK-014`, `BLK-016`.
  - Forbidden autonomous actions: no live external scraping/crawling, paid APIs, large benchmark runs, Firecrawl startup, secrets, deploy/release, destructive work, or Windows support.
- `docs/benchmarks/benchmark-protocol.md`
  - Official run artifacts require `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`.
  - Official matrix requires concurrency `50/100/250/500`, windows `A/B`, three repetitions per cell; this is too live/resource-heavy for autonomous closure.
- `docs/benchmarks/monthly-report-2026-04.md`
  - Prior evidence was calibration only: launch completion and artifact completeness were good, but JSON/GraphQL success was `0%`; therefore launcher completion is not enough.
- `scripts/benchmark_batch_http.tl`
  - Existing TL benchmark emits `*_report.json`, `*_responses.csv`, and `*_summary.txt`, not the protocol artifact set.
  - Defaults include external URLs, so it is not suitable as the autonomous Phase 10 closure path.
- `scripts/benchmark_all_sites.ps1`
  - Has a deterministic fallback mode and aggregate report outputs, but it is PowerShell/legacy-shaped and emits `benchmark_all_sites_report.json`, `benchmark_all_sites_report.md`, and `benchmark_all_sites_uplift.csv`, not the official protocol artifact names.
- `firecrawl-self-hosted/SELF_HOST.md`
  - Self-hosting requires Docker/service setup and optional API/proxy/AI environment variables; this must remain out of the autonomous closure slice.
- `docs/mega/tallow-1000x-blocker-register.md`
  - Confirms `BLK-013`, `BLK-014`, and `BLK-016` are open and tied to Phase 10.

## Smallest implementation slice

### 1. Add a local fixture corpus

Create:

- `docs/benchmarks/fixtures/phase10-local-corpus.json`

Minimum shape:

```json
{
  "schema_version": "tallow.phase10.fixture_corpus.v1",
  "corpus_id": "phase10-local-fixture-v1",
  "protocol_version": "1.0-local-offline",
  "non_claims": [
    "no_live_scraping",
    "no_firecrawl_service_startup",
    "no_paid_api_use",
    "no_performance_claim"
  ],
  "targets": [
    {
      "target_id": "static-product-001",
      "url": "fixture://phase10/static-product-001",
      "category": "static",
      "expected_content_type": "text/html",
      "validation_rule_id": "product_card_v1",
      "fixture": {
        "html": "...small static product card...",
        "expected_fields": {
          "title": "Example Widget",
          "price": "$12.34",
          "availability": "in_stock"
        }
      }
    },
    {
      "target_id": "graphql-json-001",
      "url": "fixture://phase10/graphql-json-001",
      "category": "graphql",
      "expected_content_type": "application/json",
      "validation_rule_id": "graphql_product_v1",
      "fixture": {
        "json": { "data": { "product": { "id": "sku-001", "title": "Example Widget" } } },
        "expected_fields": { "id": "sku-001", "title": "Example Widget" }
      }
    },
    {
      "target_id": "validation-fail-001",
      "url": "fixture://phase10/validation-fail-001",
      "category": "static",
      "expected_content_type": "text/html",
      "validation_rule_id": "required_price_v1",
      "fixture": {
        "html": "...title present, price absent...",
        "expected_fields": { "title": "Incomplete Widget", "price": "$99.99" },
        "expected_outcome": "validation_failed"
      }
    }
  ]
}
```

Design constraints:

- Use only `fixture://` URLs to make accidental network I/O impossible.
- Include at least one passing and one failing validation fixture so `errors.csv` and quality metrics are exercised.
- Keep the corpus tiny; this is a protocol/quality proof, not a benchmark load run.

### 2. Add a protocol artifact generator

Create:

- `scripts/benchmark_phase10_fixture.py`

Required behavior:

- Stdlib-only Python.
- Refuse non-`fixture://` URLs unless an explicit future live flag is added by a later human-gated phase. For this slice, no live flag is needed.
- Accept parameters:
  - `--corpus docs/benchmarks/fixtures/phase10-local-corpus.json`
  - `--output-dir artifacts/phase10/local-fixture-benchmark/<provider>/`
  - `--provider tallow-local|firecrawl-mock`
  - `--run-id <stable id>`
  - `--window-id A|B` default `A`, with `measurement_scope=local_fixture_only`
  - `--concurrency-level` default `1`
- Produce exactly these protocol files in the output directory:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
  - `artifact_manifest.json`
- Use the row fields from `docs/benchmarks/benchmark-protocol.md` for every `raw.jsonl` row:
  - `run_id`, `protocol_version`, `manifest_version`, `window_id`, `timestamp_utc`, `target_id`, `url`, `attempt`, `status_code`, `success`, `duration_ms`, `bytes_received`, `error_class`, `validation_passed`, `worker_id`, `concurrency_level`.
- Add safe extra fields only under an `offline` or `fixture` object, e.g. provider label, validation rule, extracted fields, expected fields, and `measurement_scope`.
- Do not claim real HTTP status. Use `status_code: 200` only for fixture rows that emulate successful local input loading; validation failures must use `error_class: validation` and `success: false` or `validation_passed: false` as appropriate.
- Include `non_claims` in both `summary.json` and `artifact_manifest.json`.
- Compute SHA-256 for all emitted files in `artifact_manifest.json`.

This closes the `BLK-013` artifact mismatch for the local/offline profile because the generated run directory has the official artifact names even though the run is explicitly non-live.

### 3. Add an offline Tallow-vs-Firecrawl comparison script

Create:

- `scripts/compare_tallow_firecrawl_offline.py`

Required behavior:

- Stdlib-only Python.
- Inputs:
  - `--tallow-run-dir artifacts/phase10/local-fixture-benchmark/tallow-local/`
  - `--firecrawl-run-dir artifacts/phase10/local-fixture-benchmark/firecrawl-mock/`
  - `--output-dir artifacts/phase10/local-fixture-comparison/`
- Validate both inputs have matching:
  - corpus id / manifest version;
  - target ids;
  - protocol profile `1.0-local-offline`;
  - `mode=local_fixture` or equivalent explicit non-live marker.
- Write:
  - `comparison.json`
  - `comparison.csv`
  - `comparison.md`
  - `artifact_manifest.json`
- Compare only truthful fields:
  - target coverage parity;
  - validation pass/fail parity;
  - extracted-field equality against fixture expectations;
  - error class distribution;
  - artifact completeness.
- Explicitly avoid ranking providers by speed/cost unless both inputs carry approved live or resource-equivalent evidence. In this slice, mark speed/cost fields as `not_claimed`.

This closes `BLK-016` only for a local/mock comparison schema. The comparison output must say `firecrawl_mode=mock_fixture_projection`, not `firecrawl_service` or `firecrawl_api`.

### 4. Update docs to make the truth boundary explicit

Change:

- `docs/benchmarks/benchmark-protocol.md`
  - Add a subsection: `Local/offline Phase 10 closure profile`.
  - State that the official live matrix remains unchanged, but Phase 10 autonomous closure may prove artifact/schema/quality/comparator behavior with `protocol_version: 1.0-local-offline`.
  - State that local/offline artifacts cannot support throughput, vendor ranking, production readiness, or Firecrawl service claims.

Create:

- `docs/benchmarks/phase10-local-fixture-benchmark.md`
  - Explain how to run the fixture generator and comparator.
  - List expected artifacts and non-claims.
  - Map output artifacts to `BLK-013`, `BLK-014`, and `BLK-016`.

Optional but useful:

- `docs/benchmarks/firecrawl-comparison-offline.md`
  - Define `firecrawl-mock` as a local projection of Firecrawl-style scrape/extract outputs, not a service/API result.
  - State that live Firecrawl comparison requires human-gated approval.

Do **not** edit `firecrawl-self-hosted/**` for the smallest slice. Treat it as vendor-like reference material unless a later task explicitly asks for a self-hosted implementation.

### 5. Add focused tests

Create:

- `tests/test_phase10_benchmark_protocol.py`

Required tests:

1. `test_fixture_generator_emits_required_protocol_artifacts`
   - Runs `scripts/benchmark_phase10_fixture.py` in a temporary output directory.
   - Asserts all protocol files exist with nonzero size.
2. `test_raw_jsonl_rows_match_required_protocol_fields`
   - Parses every JSONL row.
   - Asserts the required official row fields are present.
3. `test_generator_refuses_non_fixture_urls`
   - Builds a temporary corpus with `https://example.invalid/` and asserts nonzero exit before any network I/O.
4. `test_quality_metrics_include_validation_failure`
   - Asserts `summary.json` records at least one validation failure/quarantine from the negative fixture.
5. `test_offline_comparator_requires_matching_corpus`
   - Mismatched manifest/corpus ids fail closed.
6. `test_offline_comparator_writes_non_claims`
   - Asserts `comparison.json` and `comparison.md` include `no_live_firecrawl`, `no_paid_api`, and `no_performance_claim` or equivalent.
7. `test_artifact_manifest_hashes_match_final_files`
   - Recomputes SHA-256 and compares manifest entries.

The test filename contains `benchmark`, matching the allowed `tests/**benchmark**` scope.

### 6. Generate proof artifacts

After implementation, generate one tiny proof packet:

- `artifacts/phase10/local-fixture-benchmark/tallow-local/config.json`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/summary.json`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/kpi.csv`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/errors.csv`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/raw.jsonl`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/system-metrics.json`
- `artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json`
- same set under `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/`
- `artifacts/phase10/local-fixture-comparison/comparison.json`
- `artifacts/phase10/local-fixture-comparison/comparison.csv`
- `artifacts/phase10/local-fixture-comparison/comparison.md`
- `artifacts/phase10/local-fixture-comparison/artifact_manifest.json`

Proof acceptance should be based on artifact existence, schema/field validation, hash verification, and explicit non-claims, not performance numbers.

## Proposed gate commands

Implementation gates:

```bash
python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py
python3 -m pytest tests/test_phase10_benchmark_protocol.py
python3 scripts/benchmark_phase10_fixture.py \
  --corpus docs/benchmarks/fixtures/phase10-local-corpus.json \
  --provider tallow-local \
  --run-id phase10-local-tallow \
  --window-id A \
  --concurrency-level 1 \
  --output-dir artifacts/phase10/local-fixture-benchmark/tallow-local
python3 scripts/benchmark_phase10_fixture.py \
  --corpus docs/benchmarks/fixtures/phase10-local-corpus.json \
  --provider firecrawl-mock \
  --run-id phase10-local-firecrawl-mock \
  --window-id A \
  --concurrency-level 1 \
  --output-dir artifacts/phase10/local-fixture-benchmark/firecrawl-mock
python3 scripts/compare_tallow_firecrawl_offline.py \
  --tallow-run-dir artifacts/phase10/local-fixture-benchmark/tallow-local \
  --firecrawl-run-dir artifacts/phase10/local-fixture-benchmark/firecrawl-mock \
  --output-dir artifacts/phase10/local-fixture-comparison
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Additional artifact verification gate to add inside `tests/test_phase10_benchmark_protocol.py` or as a script subcommand:

```bash
python3 scripts/compare_tallow_firecrawl_offline.py \
  --verify-manifest artifacts/phase10/local-fixture-comparison/artifact_manifest.json
```

If pytest is unavailable in the execution environment, use the repository's existing test runner pattern or a stdlib `unittest` test file. The implementation scripts themselves should remain stdlib-only.

## Acceptance criteria

Phase 10 local/offline closure is acceptable when all of the following are true:

- The local fixture generator emits the exact official artifact filenames.
- `raw.jsonl` rows contain every required official protocol field.
- The local corpus includes both passing and failing validation cases.
- `summary.json` reports validation pass rate separately from run/artifact completion.
- The Firecrawl side is named and documented as `firecrawl-mock`, not live Firecrawl.
- The comparator refuses mismatched corpora and non-local profiles.
- All artifacts include non-claims.
- The proof packet under `artifacts/phase10/` has hash-checked manifests.
- Final docs state that no live performance, production readiness, paid API, Firecrawl service, or Windows support claim is made.

## Non-claims required in every final report

The integrated Phase 10 report must explicitly say:

- No live external scraping or crawling was performed.
- No paid API or secrets were used.
- Firecrawl service was not started.
- Firecrawl API/cloud was not called.
- The Firecrawl comparison is mock/offline fixture projection only.
- No throughput, latency, speedup, cost, or vendor superiority claim is supported by this slice.
- No production scraper readiness, deploy/release readiness, or Windows support is claimed.

## Files to change in the smallest slice

Required:

1. `docs/benchmarks/benchmark-protocol.md`
2. `docs/benchmarks/phase10-local-fixture-benchmark.md`
3. `docs/benchmarks/fixtures/phase10-local-corpus.json`
4. `scripts/benchmark_phase10_fixture.py`
5. `scripts/compare_tallow_firecrawl_offline.py`
6. `tests/test_phase10_benchmark_protocol.py`
7. `artifacts/phase10/local-fixture-benchmark/**`
8. `artifacts/phase10/local-fixture-comparison/**`
9. `docs/mega/phase10-benchmarks-firecrawl-10agent/final-integration-report.md` after serial integration.
10. `docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md` after independent QA.

Optional:

- `docs/benchmarks/firecrawl-comparison-offline.md`
- `.hermes/project-memory.md` only after the phase is accepted and only to record the accepted truth boundary.

Not recommended for the smallest slice:

- `firecrawl-self-hosted/**` changes.
- Refactoring PowerShell benchmark launchers.
- Running or starting Firecrawl services.
- Running the official live matrix.

## Fallback blocker statement

If reviewers decide that `BLK-016` cannot be closed by an offline/mock comparison schema, keep `BLK-016` open with this precise status:

> `BLK-016` remains open for live apples-to-apples Tallow vs Firecrawl benchmarking. Phase 10 delivered local/offline protocol tooling and mock comparison proof only. Live closure requires human-approved target corpus, compliance/legal approval, Firecrawl API/self-host setup, budget/secrets, resource limits, and an approved benchmark window.

If reviewers decide that `BLK-013` requires retrofitting every legacy benchmark script rather than adding a protocol-grade Phase 10 fixture script, keep `BLK-013` partially open:

> `BLK-013` is closed for the Phase 10 local/offline protocol path but remains open for legacy PowerShell/TL benchmark script parity.

## Commands run by this report-only agent

No live scraping, no paid API calls, no Firecrawl startup, no tests that write proof artifacts, and no destructive operations were run.

### Command 1

```bash
pwd
printf '\n-- git status scoped before --\n'
git status --short -- docs/mega/phase10-benchmarks-firecrawl-10agent/agent-08-integration-design.md docs/mega/phase10-benchmarks-firecrawl-10agent/README.md docs/benchmarks/benchmark-protocol.md scripts/benchmark_batch_http.tl firecrawl-self-hosted/SELF_HOST.md
```

Output:

```text
/mnt/Personal/Nixe

-- git status scoped before --
?? docs/benchmarks/benchmark-protocol.md
?? docs/mega/phase10-benchmarks-firecrawl-10agent/README.md
?? scripts/benchmark_batch_http.tl
```

### Command 2

```bash
python3 - <<'PY'
from pathlib import Path
paths = [
    'docs/benchmarks/benchmark-protocol.md',
    'docs/benchmarks/benchmark-corpus.md',
    'docs/benchmarks/monthly-report-2026-04.md',
    'docs/benchmarks/competitor-references.md',
    'scripts/benchmark_batch_http.tl',
    'scripts/run_baseline_benchmark_500.ps1',
    'scripts/benchmark_all_sites.ps1',
    'firecrawl-self-hosted/SELF_HOST.md',
]
for p in paths:
    path = Path(p)
    print(f'{p}: exists={path.exists()} bytes={path.stat().st_size if path.exists() else "NA"}')
PY
```

Output:

```text
docs/benchmarks/benchmark-protocol.md: exists=True bytes=4628
docs/benchmarks/benchmark-corpus.md: exists=True bytes=3641
docs/benchmarks/monthly-report-2026-04.md: exists=True bytes=4370
docs/benchmarks/competitor-references.md: exists=True bytes=3986
scripts/benchmark_batch_http.tl: exists=True bytes=7389
scripts/run_baseline_benchmark_500.ps1: exists=True bytes=7606
scripts/benchmark_all_sites.ps1: exists=True bytes=53965
firecrawl-self-hosted/SELF_HOST.md: exists=True bytes=10657
```

### Command 3 — failed exploratory glob, corrected by Command 4

```bash
python3 - <<'PY'
from pathlib import Path
for pattern in ['scripts/benchmark_*', 'scripts/compare_*', 'tests/**benchmark**']:
    matches = sorted(str(p) for p in Path('.').glob(pattern))
    print(f'{pattern}: {len(matches)}')
    for p in matches[:20]:
        print(f'  {p}')
PY
```

Output:

```text
scripts/benchmark_*: 5
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
scripts/compare_*: 0
Traceback (most recent call last):
  File "<stdin>", line 3, in <module>
  File "<stdin>", line 3, in <genexpr>
  File "/usr/lib/python3.11/pathlib.py", line 952, in glob
    selector = _make_selector(tuple(pattern_parts), self._flavour)
               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 294, in _make_selector
    return cls(pat, child_parts, flavour)
           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 335, in __init__
    _Selector.__init__(self, child_parts, flavour)
  File "/usr/lib/python3.11/pathlib.py", line 307, in __init__
    self.successor = _make_selector(child_parts, flavour)
                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  File "/usr/lib/python3.11/pathlib.py", line 289, in _make_selector
    raise ValueError("Invalid pattern: '**' can only be an entire path component")
ValueError: Invalid pattern: '**' can only be an entire path component
```

### Command 4

```bash
python3 - <<'PY'
from pathlib import Path
patterns = [
    ('scripts/benchmark_*', sorted(str(p) for p in Path('scripts').glob('benchmark_*'))),
    ('scripts/compare_*', sorted(str(p) for p in Path('scripts').glob('compare_*'))),
    ('tests paths containing benchmark', sorted(str(p) for p in Path('tests').rglob('*') if 'benchmark' in p.name.lower())),
]
for label, matches in patterns:
    print(f'{label}: {len(matches)}')
    for p in matches[:20]:
        print(f'  {p}')
PY
```

Output:

```text
scripts/benchmark_*: 5
  scripts/benchmark_all_sites.ps1
  scripts/benchmark_batch_http.tl
  scripts/benchmark_compiler_parser.ps1
  scripts/benchmark_copy_engine.ps1
  scripts/benchmark_scaling_s0s1.ps1
scripts/compare_*: 0
tests paths containing benchmark: 0
```

### Command 5 — report file verification

```bash
python3 - <<'PY'
from pathlib import Path
p = Path('docs/mega/phase10-benchmarks-firecrawl-10agent/agent-08-integration-design.md')
text = p.read_text(encoding='utf-8')
required = [
    'Smallest implementation slice',
    'Files to change in the smallest slice',
    'Non-claims required in every final report',
    'Commands run by this report-only agent',
]
missing = [s for s in required if s not in text]
print(f'path={p}')
print(f'exists={p.exists()} bytes={p.stat().st_size} lines={text.count(chr(10)) + (0 if text.endswith(chr(10)) else 1)}')
print(f'missing_required_sections={missing}')
PY
printf '\n-- git status scoped after --\n'
git status --short -- docs/mega/phase10-benchmarks-firecrawl-10agent/agent-08-integration-design.md
```

Output:

```text
path=docs/mega/phase10-benchmarks-firecrawl-10agent/agent-08-integration-design.md
exists=True bytes=21318 lines=474
missing_required_sections=[]

-- git status scoped after --
?? docs/mega/phase10-benchmarks-firecrawl-10agent/agent-08-integration-design.md
```
