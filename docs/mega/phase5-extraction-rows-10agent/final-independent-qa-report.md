# Phase 5 Final Independent QA Report — Schema-defined extraction rows

Timestamp (QA run): `2026-06-13T03:33:43Z`  
Workspace: `/mnt/Personal/Nixe`  
Phase: `phase5-extraction-rows`  
Blocker boundary: `BLK-009`

## Verdict

**PASS** for the scoped Phase 5 completion boundary: **local/mock schema-defined extraction rows and data-quality gates only**.

This PASS does **not** claim or prove live website extraction, production crawling, browser fallback readiness, secrets/vault integration, production legal/compliance approval, external production datasets, benchmarks/performance readiness, deploy/release readiness, or Windows support.

## QA scope and stance

I performed final independent QA after the serial integration/gate pass. I inspected the pre-QA report-only sweep (`README.md` and `agent-01` through `agent-09`), final integration report, row/report schemas, validator, focused tests, docs, runtime local/mock row adapter, and Phase 5 artifacts. I ran local-only validation commands and direct byte-integrity checks. No live external scraping/crawling, external production dataset, paid API, secret/vault, deployment, release, production compliance decision, destructive migration, purge, or Windows support work was performed.

Only this assigned QA report was intentionally written.

## Requirements verified

| Requirement | QA result |
| --- | --- |
| Versioned extraction row schema exists | PASS — `schemas/tallow/extraction-row.schema.json` declares `tallow.extraction_row.v1` with row identity, schema linkage, `mode=local_mock`, accepted/quarantined status, fields, quality, and non-claims. |
| Versioned validation-report schema exists | PASS — `schemas/tallow/extraction-row-validation-report.schema.json` declares `tallow.extraction_row_validation_report.v1` with counts, errors, confidence, selector health, drift, checked paths, and non-claims. |
| Contract index / contract validator recognizes Phase 5 contracts | PASS — Python contract validator exited 0 with `contract validation passed`. |
| Local/mock runtime row path exists | PASS — `src/browser/smart_extract.rs` has `SmartExtractor::extract_product_listing_row_from_html`; comments and tests confirm in-memory HTML only, no live I/O, no raw HTML snippets. |
| Python row validator exists and enforces local/mock boundary | PASS — `scripts/validate_extraction_rows.py` enforces `mode=local_mock`, non-claims false, field/cell semantics, quality counts, quarantine membership, and fail-on-invalid behavior. |
| Focused tests pass | PASS — Python 4/4 OK; Rust extraction-row integration 3/3 OK. |
| Local/mock artifacts exist | PASS — rows JSONL, quarantine JSONL, normal validation report, fail-on-invalid report, and artifact manifest are present. |
| Normal validator accepts mixed accepted/quarantined local/mock bundle | PASS — exit 0, `rows=2 valid=1 quarantined=1`. |
| `--fail-on-invalid` fails closed for quarantined/low-confidence fixture | PASS — expected exit 1, `required_field_null: 1`, `row_confidence_below_min: 1`. |
| Manifest listed paths exist and byte integrity matches | PASS — all listed files exist; sizes and SHA-256 match current bytes. |
| Row/quarantine artifacts contain no raw `<script` or `<html` markers | PASS — both scans false. |
| Non-claims are false | PASS — rows, quarantine rows, validation reports, and artifact manifest all have live/external/production non-claims false. |
| Broader baseline gates remain green | PASS — `cargo check` exit 0 with existing warnings only; Phase 1 smoke ladder `pass=14 warn=0 fail=0`. |

## Commands run and observed outputs/summaries

### 1. Timestamp, workspace, Python compile, Python unit tests

Command:

```bash
set -euo pipefail
printf 'timestamp_utc='; date -u +%Y-%m-%dT%H:%M:%SZ
printf 'pwd='; pwd
python3 -m py_compile scripts/validate_extraction_rows.py scripts/validate_tallow_contracts.py tests/test_phase5_extraction_rows.py
python3 -m unittest tests.test_phase5_extraction_rows -v
```

Output summary:

```text
timestamp_utc=2026-06-13T03:33:43Z
pwd=/mnt/Personal/Nixe
test_malformed_row_missing_confidence_fails_closed ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested ... ok
test_row_contracts_are_indexed ... ok
test_valid_local_mock_rows_pass_and_write_report ... ok
Ran 4 tests in 0.127s
OK
```

Exit: `0`.

### 2. Rust Phase 5 extraction-row integration tests

Command:

```bash
cargo test --test extraction_rows -- --nocapture
```

Output summary:

```text
running 3 tests
test missing_required_product_name_is_quarantined ... ok
test local_mock_jsonld_product_emits_accepted_schema_row ... ok
test writes_phase5_local_mock_artifacts_without_live_io ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Exit: `0`. Cargo emitted existing warnings only.

### 3. Phase 5 row validator — normal mode, temp report path

Command:

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5-agent10-qa/validation_report.json
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
```

Exit: `0`.

### 4. Phase 5 row validator — `--fail-on-invalid`, temp report path

Command:

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5-agent10-qa/validation_report.fail_on_invalid.json \
  --fail-on-invalid
```

Output:

```text
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
fail_on_invalid_exit=1
```

Exit: `1`, expected and treated as PASS for the negative quarantine gate.

### 5. Contract validation

Command:

```bash
python3 scripts/validate_tallow_contracts.py --report-path /tmp/phase5-agent10-qa/contract_validation_report.json
```

Output:

```text
contract validation passed
```

Exit: `0`.

### 6. Direct artifact byte-integrity and non-claim checks

Command summary:

```bash
python3 - <<'PY'
# Loaded artifacts/phase5/extraction_rows/artifact_manifest.json.
# For each manifest files[] entry: verified path exists, byte length equals size_bytes,
# and SHA-256 equals sha256.
# Parsed rows/quarantine JSONL, checked counts/statuses/quarantine membership.
# Scanned row/quarantine text for '<script' and '<html'.
# Checked rows, quarantine rows, validation reports, and manifest non-claims are all false.
PY
```

Output:

```text
manifest_schema=tallow.artifact_manifest.v1 artifact_id=phase5-local-mock-extraction-rows run_id=phase5-local-mock-proof
manifest_method=LOCAL_MOCK body_capture=none status=0
manifest_phase5_non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
manifest_file path=artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl exists=True size=2770 expected_size=2770 size_ok=True sha=24693c663a83f867a2ef3002b126b060cc75d71076d1ce672d8e228d0d235dbc expected_sha=24693c663a83f867a2ef3002b126b060cc75d71076d1ce672d8e228d0d235dbc sha_ok=True class=normalized_rows
manifest_file path=artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl exists=True size=1406 expected_size=1406 size_ok=True sha=b828998806d4309c374551ceaad9a1c19cad04bc5e34668a2f8378664431e2f8 expected_sha=b828998806d4309c374551ceaad9a1c19cad04bc5e34668a2f8378664431e2f8 sha_ok=True class=quarantine
manifest_file path=artifacts/phase5/extraction_rows/validation_report.json exists=True size=1504 expected_size=1504 size_ok=True sha=9150f6ca9d8a24e7929c384bff2ae33c29889facad108446439fbc13c7a8beba expected_sha=9150f6ca9d8a24e7929c384bff2ae33c29889facad108446439fbc13c7a8beba sha_ok=True class=metrics
manifest_file path=artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json exists=True size=1505 expected_size=1505 size_ok=True sha=1b119fe4d32cdc25d9238b79f889edbc2f6e28346ab7bd55b8e2c93bc1c87d98 expected_sha=1b119fe4d32cdc25d9238b79f889edbc2f6e28346ab7bd55b8e2c93bc1c87d98 sha_ok=True class=metrics
rows_count=2 statuses=['accepted', 'quarantined'] modes=['local_mock']
quarantine_count=1 statuses=['quarantined']
raw_marker_scan path=artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl contains_script=False contains_html=False
raw_marker_scan path=artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl contains_script=False contains_html=False
report_summary path=artifacts/phase5/extraction_rows/validation_report.json passed=True rows_total=2 rows_valid=1 rows_quarantined=1 hard_error_count=0 error_counts={"required_field_null": 1, "row_confidence_below_min": 1} non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
report_summary path=artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json passed=False rows_total=2 rows_valid=1 rows_quarantined=1 hard_error_count=0 error_counts={"required_field_null": 1, "row_confidence_below_min": 1} non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
report_summary path=/tmp/phase5-agent10-qa/validation_report.json passed=True rows_total=2 rows_valid=1 rows_quarantined=1 hard_error_count=0 error_counts={"required_field_null": 1, "row_confidence_below_min": 1} non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
report_summary path=/tmp/phase5-agent10-qa/validation_report.fail_on_invalid.json passed=False rows_total=2 rows_valid=1 rows_quarantined=1 hard_error_count=0 error_counts={"required_field_null": 1, "row_confidence_below_min": 1} non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
phase5_agent10_artifact_integrity=ok
```

Exit: `0`.

### 7. Cargo baseline check

Command:

```bash
cargo check
```

Output summary:

```text
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.22s
```

Exit: `0`. Existing warning-only diagnostics were emitted; no build failure.

### 8. Phase 1 smoke ladder baseline

Command:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests --report-path /tmp/phase5-agent10-qa/phase1_smoke_ladder_report.json
```

Output summary:

```text
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
[PASS] platform:uname
[PASS] tool:cargo
[PASS] tool:rustc
[PASS] tool:git
[PASS] tool:node
[PASS] tool:npm
[PASS] cargo-check
[PASS] tallow-binary-present
[PASS] tallow---version
[PASS] tallow-version
[PASS] tallow-doctor
[PASS] tallow-check-hello
[PASS] tallow-run-hello
[PASS] tallow-browser-path
Summary: pass=14 warn=0 fail=0
Report: /tmp/phase5-agent10-qa/phase1_smoke_ladder_report.json
```

Exit: `0`.

### 9. Shared status-doc presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
'.hermes/phase-autopilot.yaml',
'.hermes/project-memory.md',
'docs/mega/tallow-1000x-blocker-register.md',
'docs/mega/tallow-1000x-capability-matrix.md',
'docs/mega/tallow-1000x-phase-execution-log.md',
'docs/mega/tallow-1000x-system-map.md',
'docs/mega/phase5-extraction-rows-10agent/README.md',
'docs/mega/phase5-extraction-rows-10agent/final-integration-report.md',
]
for rel in paths:
    p=root/rel
    print(f'status_doc path={rel} exists={p.exists()} size={p.stat().st_size if p.exists() else 0}')
missing=[rel for rel in paths if not (root/rel).exists()]
print('status_docs_present=' + ('ok' if not missing else 'missing:'+','.join(missing)))
raise SystemExit(1 if missing else 0)
PY
```

Output summary:

```text
status_doc path=.hermes/phase-autopilot.yaml exists=True size=20413
status_doc path=.hermes/project-memory.md exists=True size=26653
status_doc path=docs/mega/tallow-1000x-blocker-register.md exists=True size=17380
status_doc path=docs/mega/tallow-1000x-capability-matrix.md exists=True size=22245
status_doc path=docs/mega/tallow-1000x-phase-execution-log.md exists=True size=32065
status_doc path=docs/mega/tallow-1000x-system-map.md exists=True size=25993
status_doc path=docs/mega/phase5-extraction-rows-10agent/README.md exists=True size=4646
status_doc path=docs/mega/phase5-extraction-rows-10agent/final-integration-report.md exists=True size=6304
status_docs_present=ok
```

Exit: `0`.

## Artifact integrity details

Manifest: `artifacts/phase5/extraction_rows/artifact_manifest.json`

| Manifest path | Class | Exists | Size check | SHA-256 check |
| --- | --- | ---: | ---: | ---: |
| `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl` | `normalized_rows` | yes | `2770 == 2770` | PASS (`24693c663a83f867a2ef3002b126b060cc75d71076d1ce672d8e228d0d235dbc`) |
| `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl` | `quarantine` | yes | `1406 == 1406` | PASS (`b828998806d4309c374551ceaad9a1c19cad04bc5e34668a2f8378664431e2f8`) |
| `artifacts/phase5/extraction_rows/validation_report.json` | `metrics` | yes | `1504 == 1504` | PASS (`9150f6ca9d8a24e7929c384bff2ae33c29889facad108446439fbc13c7a8beba`) |
| `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json` | `metrics` | yes | `1505 == 1505` | PASS (`1b119fe4d32cdc25d9238b79f889edbc2f6e28346ab7bd55b8e2c93bc1c87d98`) |

Additional artifact checks:

- `local_mock_product_rows.jsonl`: 2 rows; statuses `accepted`, `quarantined`; mode `local_mock`; no `<script`; no `<html`.
- `local_mock_quarantine.jsonl`: 1 row; status `quarantined`; mode `local_mock`; no `<script`; no `<html`.
- Quarantined row ID in `local_mock_product_rows.jsonl` matches the row ID in `local_mock_quarantine.jsonl`.
- Manifest request/response boundary: `method=LOCAL_MOCK`, `response.body_capture=none`, `response.status=0`.

## Validation report semantics

`artifacts/phase5/extraction_rows/validation_report.json`:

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
  "null_reason_counts": {"missing": 1},
  "drift_summary": {"rows_with_drift": 1},
  "non_claims": {
    "live_scraping": false,
    "external_dataset": false,
    "production_ready": false
  }
}
```

`artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`:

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
  },
  "non_claims": {
    "live_scraping": false,
    "external_dataset": false,
    "production_ready": false
  }
}
```

This is the intended Phase 5 pattern: default validation proves the mixed accepted/quarantined local/mock artifact is structurally and semantically consistent; `--fail-on-invalid` proves quarantine/low-confidence rows can fail a strict CI gate.

## Non-claims and boundary

Phase 5 acceptance is restricted to:

- local/mock schema-defined extraction row production from in-memory fixtures;
- validation of normalized `tallow.extraction_row.v1` rows against the product-listing extraction schema;
- quarantine behavior for missing required field / low row confidence;
- validation reports and artifact manifest integrity.

Phase 5 does **not** claim:

- live website extraction or crawling;
- external production dataset validation;
- production crawler/scraper/extractor readiness;
- request-plan-runner extraction execution for live/external targets;
- browser fallback/live DOM/CDP extraction readiness;
- screenshots, HAR, or raw response body capture;
- secrets, cookies, `auth_ref`, or vault-backed auth handling;
- production privacy/compliance/legal approval;
- benchmark/performance readiness;
- deploy/publish/release readiness;
- Windows support.

## Issues / caveats

- Cargo emitted existing warning-only diagnostics; no test/build/check failure was observed.
- The local/mock Rust adapter is product-listing-specific and not a generic arbitrary-schema parser registry. This is acceptable for the stated Phase 5 completion boundary but must not be promoted to production/live extraction readiness.
- Selector health and drift are present as row/report fields and local/mock indicators; they are not full production selector-chain/drift monitoring.
- Quarantine currently stores the normalized quarantined row itself; this is sufficient for the local/mock proof but is not a production privacy/compliance quarantine contract.

## Final QA conclusion

**PASS** — Phase 5 is accepted only for the local/mock schema-defined extraction-row path with validation, quarantine behavior, reports, artifact manifest integrity, and explicit non-claims. Production/live/external/browser/secrets/compliance/benchmark/Windows claims remain out of scope and unproven.
