# Agent 09 — Phase 5 Validation Matrix

Generated: `2026-06-13T03:28:22Z`

## Summary

Phase: `phase5-extraction-rows` — schema-defined extraction rows and data-quality gates.

Blocker target: `BLK-009` — schema-first extraction and extraction-contract validation are not yet a production contract.

Report-only finding: the scoped local/mock Phase 5 validation surface is now present and has passing safe-local evidence for schema/row parsing, Python validator compilation, Python unit coverage, row validation reports, the manifest-required Rust compile baseline, and the Phase 1 smoke ladder. This report does **not** claim live scraping, production datasets, production readiness, paid APIs, secrets/vault use, deploys, destructive actions, Windows support, or final QA approval.

Because agents 01-09 are report-only and must write only their assigned report, manifest gates that normally write repo artifacts were run with safe `/tmp` report/target overrides where available. The exact manifest command strings remain the required final gates.

## Required Gate Matrix

| Manifest-required gate | Report-only execution used here | Result | Evidence / notes |
|---|---:|---:|---|
| `cargo check` | `CARGO_TARGET_DIR=/tmp/nixe-agent09-cargo-target cargo check` | PASS | Exit `0`; final line `Finished dev profile ... target(s) in 2.96s`. Warning-only diagnostics for existing unused imports/variables/cfgs. |
| `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json` | `python3 scripts/validate_tallow_contracts.py --report-path /tmp/nixe-agent09-gates/contract_validation_report.json` | PASS | Exit `0`; stdout `contract validation passed`; report summary `passed=true`, `violations_count=0`. Exact default path was not rewritten by this report-only pass. Existing repo report readback also shows `passed=true`, `violations_count=0`. |
| `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | `CARGO_TARGET_DIR=/tmp/nixe-agent09-cargo-target python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests --report-path /tmp/nixe-agent09-gates/phase1_smoke_ladder_report.json` | PASS | Exit `0`; summary `pass=14 warn=0 fail=0`. Exact default report path was not rewritten by this report-only pass. Existing repo report readback also shows `passed=true`, `pass=14 warn=0 fail=0`, `active_blockers=[]`. |

## Focused Phase 5 Gate Matrix

| Phase 5 requirement / blocker need | Scoped evidence | Gate command or check | Result | Acceptance note |
|---|---|---|---:|---|
| Row contract is versioned and indexed | `schemas/tallow/extraction-row.schema.json`; `schemas/tallow/contract-index.json` entries `extraction_row` and `extraction_row_validation_report` | JSON parse gate plus `tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_row_contracts_are_indexed` | PASS | Row schema declares `schema_version=tallow.extraction_row.v1`, required identity/source/schema fields, `fields`, `quality`, and `non_claims`. |
| Validation report contract exists | `schemas/tallow/extraction-row-validation-report.schema.json` | JSON parse gate and Python unit test indexing check | PASS | Report schema requires `passed`, row counts, hard errors, error/null counts, confidence, selector health, drift summary, checked paths, and non-claims. |
| Extraction schema still validates | `schemas/tallow/examples/product-listing.extraction.schema.json` | Contract validator safe `/tmp` report run | PASS | Contract validator includes extraction schema, row schema, report schema, index, target manifest, artifact manifest, and product-listing example. |
| Local/mock rows are parseable JSONL | `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl` | JSONL parse gate | PASS | Parsed `2` rows. |
| Quarantine rows are parseable JSONL | `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl` | JSONL parse gate | PASS | Parsed `1` quarantined row. |
| Validator script compiles under Python 3.11 | `scripts/validate_extraction_rows.py` | `PYTHONDONTWRITEBYTECODE=1 PYTHONPYCACHEPREFIX=/tmp/nixe-agent09-pycache python3 -m py_compile ...` | PASS | No py_compile output; exit `0`. |
| Python focused tests pass without live I/O | `tests/test_phase5_extraction_rows.py` | `PYTHONDONTWRITEBYTECODE=1 PYTHONPYCACHEPREFIX=/tmp/nixe-agent09-pycache python3 -m unittest tests.test_phase5_extraction_rows -v` | PASS | `Ran 4 tests in 2.487s` / `OK`. Tests use temp dirs and local/mock fixtures. |
| Positive row validation accepts mixed valid/quarantined local/mock artifact when not failing on quarantine | Existing Phase 5 artifact rows/quarantine | `python3 scripts/validate_extraction_rows.py ... --report-path /tmp/.../validation_report.no_fail.json` | PASS | Exit `0`; stdout `extraction row validation passed: rows=2 valid=1 quarantined=1`. Report `passed=true`, `hard_error_count=0`. |
| Fail-on-invalid gate fails closed when quarantine/required-null/low-confidence rows are present | Same rows with `--fail-on-invalid` | `python3 scripts/validate_extraction_rows.py ... --fail-on-invalid --report-path /tmp/.../validation_report.fail_on_invalid.json` | EXPECTED FAIL | Exit `1`; stdout `extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0`, with `required_field_null: 1` and `row_confidence_below_min: 1`. This is desired fail-closed behavior. |
| Artifact manifest is parseable and non-live | `artifacts/phase5/extraction_rows/artifact_manifest.json` | JSON parse gate and readback | PASS | Manifest uses `method=LOCAL_MOCK`, `url=https://mock.local/products/granola`, `phase5_non_claims.live_scraping=false`, `external_dataset=false`, `production_ready=false`. |
| Rust local/mock row producer test exists | `tests/extraction_rows.rs` | Not executed by agent-09 | BLOCKED FOR REPORT-ONLY | The test `writes_phase5_local_mock_artifacts_without_live_io` writes `artifacts/phase5/extraction_rows/*`. It should be part of final serial/QA gates, but agent-09 did not run it to preserve the write-only-report rule. |

## Row Validation Report Readback

Existing repo artifact readback from `artifacts/phase5/extraction_rows/validation_report.json`:

```json
{
  "passed": true,
  "rows_total": 2,
  "rows_valid": 1,
  "rows_quarantined": 1,
  "hard_error_count": 0,
  "error_counts": {
    "required_field_null": 1,
    "row_confidence_below_min": 1
  },
  "null_reason_counts": {
    "missing": 1
  },
  "confidence_summary": {
    "min": 0.4,
    "max": 0.95,
    "mean": 0.675
  },
  "selector_health_summary": {
    "min": 0.5,
    "max": 1.0,
    "mean": 0.75
  },
  "drift_summary": {
    "rows_with_drift": 1
  }
}
```

Existing repo artifact readback from `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`:

```json
{
  "passed": false,
  "rows_total": 2,
  "rows_valid": 1,
  "rows_quarantined": 1,
  "hard_error_count": 0,
  "error_counts": {
    "required_field_null": 1,
    "row_confidence_below_min": 1
  }
}
```

## Commands Run in This Report Pass

### JSON parse and py_compile gate

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPYCACHEPREFIX=/tmp/nixe-agent09-pycache \
  python3 -m py_compile \
  scripts/validate_extraction_rows.py \
  tests/test_phase5_extraction_rows.py \
  scripts/validate_tallow_contracts.py
python3 - <<'PY'
# parsed Phase 5 schemas, row/report artifacts, and JSONL rows/quarantine
PY
```

Output summary:

```text
json ok: schemas/tallow/extraction-row.schema.json top=dict
json ok: schemas/tallow/extraction-row-validation-report.schema.json top=dict
json ok: schemas/tallow/extraction-schema.schema.json top=dict
json ok: schemas/tallow/examples/product-listing.extraction.schema.json top=dict
jsonl ok: artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl lines=2
jsonl ok: artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl lines=1
json ok: artifacts/phase5/extraction_rows/validation_report.json top=dict
json ok: artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json top=dict
json ok: artifacts/phase5/extraction_rows/artifact_manifest.json top=dict
```

Exit: `0`.

### Phase 5 row validator, normal mode

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/nixe-agent09-validation/validation_report.no_fail.json
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
```

Exit: `0`.

### Phase 5 row validator, fail-on-invalid mode

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/nixe-agent09-validation/validation_report.fail_on_invalid.json \
  --fail-on-invalid
```

Output:

```text
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
```

Exit: `1` expected/desired for this negative gate.

### Python focused tests

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPYCACHEPREFIX=/tmp/nixe-agent09-pycache \
  python3 -m unittest tests.test_phase5_extraction_rows -v
```

Output:

```text
test_malformed_row_missing_confidence_fails_closed ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested ... ok
test_row_contracts_are_indexed ... ok
test_valid_local_mock_rows_pass_and_write_report ... ok

----------------------------------------------------------------------
Ran 4 tests in 2.487s

OK
```

Exit: `0`.

### Cargo check baseline

```bash
CARGO_TARGET_DIR=/tmp/nixe-agent09-cargo-target cargo check
```

Output tail:

```text
warning: `tallow` (bin "categorize") generated 2 warnings (run `cargo fix --bin "categorize" -p tallow` to apply 1 suggestion)
warning: `tallow` (bin "tallow") generated 9 warnings (run `cargo fix --bin "tallow" -p tallow` to apply 5 suggestions)
warning: `tallow` (bin "simd_scrape") generated 2 warnings (run `cargo fix --bin "simd_scrape" -p tallow` to apply 2 suggestions)
warning: `tallow` (bin "kroger_prices") generated 2 warnings (run `cargo fix --bin "kroger_prices" -p tallow` to apply 2 suggestions)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.96s
cargo_check_unlocked_exit=0
```

Exit: `0`.

### Contract validation baseline, safe report path

```bash
python3 scripts/validate_tallow_contracts.py \
  --report-path /tmp/nixe-agent09-gates/contract_validation_report.json
```

Output:

```text
contract validation passed
contract_summary={"checked_files": ["schemas/tallow/error-taxonomy.schema.json", "schemas/tallow/error-taxonomy.v1.json", "schemas/tallow/extraction-schema.schema.json", "schemas/tallow/extraction-row.schema.json", "schemas/tallow/extraction-row-validation-report.schema.json", "schemas/tallow/target-manifest-v2.schema.json", "schemas/tallow/artifact-manifest.schema.json", "schemas/tallow/contract-index.json", "configs/tallow/targets.v2.example.json", "schemas/tallow/examples/product-listing.extraction.schema.json"], "checked_stdlib_surface_manifests": [], "checked_target_manifests": [], "passed": true, "violations_count": 0}
contract_exit=0
```

Exit: `0`.

### Phase 1 smoke ladder baseline, safe report path

```bash
CARGO_TARGET_DIR=/tmp/nixe-agent09-cargo-target \
  python3 scripts/phase1_smoke_ladder.py \
  --skip-build \
  --skip-targeted-tests \
  --report-path /tmp/nixe-agent09-gates/phase1_smoke_ladder_report.json
```

Output:

```text
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
Binary: /mnt/Personal/Nixe/target/debug/tallow
[PASS] platform:uname: command completed
[PASS] tool:cargo: command completed
[PASS] tool:rustc: command completed
[PASS] tool:git: command completed
[PASS] tool:node: command completed
[PASS] tool:npm: command completed
[PASS] cargo-check: command completed
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=14 warn=0 fail=0
Report: /tmp/nixe-agent09-gates/phase1_smoke_ladder_report.json
```

Exit: `0`.

## Blockers / Unsafe or Out-of-Scope Gates

- `cargo test --test extraction_rows -- --nocapture` is a focused Phase 5 Rust gate candidate, but agent-09 did not run it because the test writes `artifacts/phase5/extraction_rows/*`; final serial integration/QA may run it when artifact writes are allowed.
- The exact manifest contract gate writes `artifacts/phase2/contract_validation_report.json`; the exact manifest smoke gate writes `artifacts/phase1/phase1_smoke_ladder_report.json`; this report-only pass used `/tmp` report overrides instead.
- Live website extraction and external production datasets remain human-gated and were not attempted.
- BLK-009 should not be closed as a production blocker from this report alone. The local/mock row path has validation evidence, but production extraction contract readiness still requires final QA signoff and explicit non-local gates in later phases.

## Recommended Final Acceptance Gate Set

Run these after serial integration permits artifact writes:

```bash
cargo check
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
python3 -m py_compile scripts/validate_extraction_rows.py tests/test_phase5_extraction_rows.py
python3 -m unittest tests.test_phase5_extraction_rows -v
cargo test --test extraction_rows -- --nocapture
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path artifacts/phase5/extraction_rows/validation_report.json
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json \
  --fail-on-invalid
```

Expected final behavior: all positive gates exit `0`; the final fail-on-invalid command exits non-zero because the fixture intentionally includes one quarantined row. Acceptance should record that non-zero result as a pass for the negative gate, not as a phase failure.
