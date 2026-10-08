# Phase 5 Agent 04 — TDD Test Plan and Regression Design

## Scope and status

Phase: `phase5-extraction-rows` — schema-defined extraction rows and data-quality gates.

Objective for this report: design the smallest local/mock TDD and regression sequence that proves schema-defined rows, validation/reporting, and quarantine behavior without live scraping, production datasets, secrets, deploys, paid APIs, or destructive actions.

Current inspection found that Phase 5 already has an initial local/mock proof surface:

- Row schemas:
  - `schemas/tallow/extraction-row.schema.json`
  - `schemas/tallow/extraction-row-validation-report.schema.json`
  - indexed by `schemas/tallow/contract-index.json`
- Example extraction schema:
  - `schemas/tallow/examples/product-listing.extraction.schema.json`
- Validator:
  - `scripts/validate_extraction_rows.py`
- Focused tests:
  - Python: `tests/test_phase5_extraction_rows.py`
  - Rust integration: `tests/extraction_rows.rs`
- Existing proof artifacts:
  - `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`
  - `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`
  - `artifacts/phase5/extraction_rows/validation_report.json`
  - `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`
  - `artifacts/phase5/extraction_rows/artifact_manifest.json`

BLK-009 should remain gated on reproducible local/mock commands that regenerate or validate these artifacts and assert the non-claims: no live scraping, no external dataset, and not production-ready.

## Existing coverage inspected

### Python tests — `tests/test_phase5_extraction_rows.py`

Discovered tests:

1. `test_row_contracts_are_indexed`
   - Asserts row/report schemas exist, use draft 2020-12, expose expected `schema_version` constants, and are present in `contract-index.json`.
2. `test_valid_local_mock_rows_pass_and_write_report`
   - Creates a valid local/mock row in a temporary directory.
   - Runs `scripts/validate_extraction_rows.py` with `--fail-on-invalid`.
   - Asserts exit `0`, report `passed: true`, `rows_total: 1`, `rows_valid: 1`, `rows_quarantined: 0`, and `non_claims.live_scraping: false`.
3. `test_missing_required_field_is_quarantined_and_fails_when_requested`
   - Creates a row with required `name` null, `status: quarantined`, low confidence, and quarantine reasons.
   - Asserts validator exits non-zero under `--fail-on-invalid`, report `passed: false`, `rows_quarantined: 1`, and `error_counts.required_field_null` is present.
4. `test_malformed_row_missing_confidence_fails_closed`
   - Deletes a required field-cell `confidence` key.
   - Asserts validator exits non-zero and reports `field_confidence_missing`.

### Rust integration tests — `tests/extraction_rows.rs`

Discovered tests:

1. `local_mock_jsonld_product_emits_accepted_schema_row`
   - Calls `SmartExtractor::extract_product_listing_row_from_html` on inline Product JSON-LD.
   - Asserts `schema_version`, schema IDs, `mode: local_mock`, accepted status, required-null count `0`, no drift, confidence, field provenance, literal URL field, and no raw `<script` HTML in serialized row.
2. `missing_required_product_name_is_quarantined`
   - Calls the same helper with Product JSON-LD missing required `name`.
   - Asserts quarantined status, required-null count `1`, drift detected, reasons `required_field_null:name` and `row_confidence_below_min`, and `name.null_reason == missing`.
3. `writes_phase5_local_mock_artifacts_without_live_io`
   - Writes accepted and quarantined local/mock rows to `artifacts/phase5/extraction_rows/`.
   - Asserts rows and quarantine files exist.

### Validator behavior — `scripts/validate_extraction_rows.py`

The validator is stdlib-only and local/mock-oriented. Important hard gates and reason codes currently visible in source:

- Top-level required row keys: `schema_version`, `row_id`, `run_id`, `target_id`, `source_url`, `extraction_schema_id`, `extraction_schema_version`, `entity`, `row_index`, `extracted_at_utc`, `mode`, `status`, `row_confidence`, `fields`, `quality`, `non_claims`.
- Enforced local mode: `mode == local_mock`; otherwise `row_mode_not_local_mock`.
- Enforced non-claims: `live_scraping`, `external_dataset`, and `production_ready` must all be `false`.
- Field cell required keys: `value`, `type`, `required`, `confidence`, `null_reason`, `selector_kind`, `selector`, `degraded`, `source_evidence`.
- Unknown fields fail closed via `field_unknown`.
- Required-null rows emit `required_field_null` and must be quarantined when above schema threshold.
- Low row confidence emits `row_confidence_below_min` and requires `row_confidence_below_min` in quarantine reasons.
- Quarantine consistency is checked: quarantined row IDs must appear in the quarantine JSONL; accepted rows must not.
- `--fail-on-invalid` converts quarantined/invalid semantic rows into a non-zero exit.

### Schemas and example fixture

`schemas/tallow/examples/product-listing.extraction.schema.json` defines a compact product-listing fixture:

- `schema_version: tallow.extraction_schema.v1`
- `schema_id: example.product_listing.v1`
- `entity: product_listing`
- fields:
  - required `name: string`, `min_confidence: 0.8`
  - optional `price: money`, `min_confidence: 0.75`
  - optional `url: url`, `min_confidence: 0.7`
- quality:
  - `min_row_confidence: 0.75`
  - `quarantine_below_confidence: 0.55`
  - `max_null_required_fields: 0`
- drift:
  - `selector_health_min: 0.8`

`schemas/tallow/extraction-row.schema.json` and `schemas/tallow/extraction-row-validation-report.schema.json` define the row/report contracts, including `non_claims` constants set to false.

## Smallest recommended RED/GREEN sequence

Because an initial Phase 5 proof already exists, the smallest useful sequence is to lock current behavior first, then add only missing regression guards that would catch BLK-009 regressions.

### RED 1 — report schema self-consistency and optional `violations` contract

Add/keep a Python test that loads the validator output and asserts the report conforms to the intended contract.

Minimum RED assertions:

- report has `schema_version == tallow.extraction_row_validation_report.v1`;
- required summary keys exist;
- `rows_total == rows_valid + rows_quarantined` for the current accepted/quarantined-only policy;
- every `violations[].code` appears in `error_counts` with count >= observed occurrences;
- `checked_paths` includes schema, row schema, rows, and quarantine;
- `non_claims.*` are all false.

GREEN implementation, if needed:

- add a `test_report_summary_is_self_consistent` case to `tests/test_phase5_extraction_rows.py` using a temp report generated by the validator;
- if schema enforcement is desired without third-party dependencies, add stdlib structural checks rather than introducing a new package.

### RED 2 — validator rejects live/external/production claims

Current source enforces this, but focused regression coverage should pin it.

Minimum RED fixture:

- one otherwise-valid row with one of:
  - `mode: live`
  - `non_claims.live_scraping: true`
  - `non_claims.external_dataset: true`
  - `non_claims.production_ready: true`

Expected GREEN assertions:

- validator exits non-zero;
- `hard_error_count > 0`;
- `error_counts` includes `row_mode_not_local_mock` or the corresponding `row_non_claim_*` code;
- no quarantine/report claim implies production readiness.

### RED 3 — accepted row must not appear in quarantine

Current source enforces this, but focused regression coverage should make it non-optional.

Minimum RED fixture:

- one accepted valid row in `rows.jsonl`;
- the same accepted row incorrectly copied into `quarantine.jsonl`.

Expected GREEN assertions:

- validator exits non-zero;
- `error_counts.quarantine_accepted_row_present == 1`;
- `hard_error_count >= 1`.

### RED 4 — quarantine row missing from quarantine file fails closed

Current source enforces this; add a test to prevent silent quarantine loss.

Minimum RED fixture:

- one row with `status: quarantined`, `required_null_count: 1`, and valid quarantine reasons;
- empty quarantine JSONL.

Expected GREEN assertions:

- validator exits non-zero;
- `error_counts.quarantine_row_missing == 1`;
- report still records `rows_quarantined` according to valid quarantined row semantics only if no hard error policy changes; otherwise pin the chosen behavior.

### RED 5 — type/coercion boundary for money and URL fields

Current validator checks semantic types, while Rust row emission represents `money` as a string. Pin the intended accepted shape.

Minimum fixtures:

- accepted `price.value: "4.99"` for `money`;
- accepted `price.value: {"amount": 4.99, "currency": "USD", "cents": 499}` for `money` if that shape remains supported;
- rejected `price.value: "call for price"` with `field_value_type`;
- rejected `url.value: "not-a-url"` with `field_value_type`.

Expected GREEN assertions:

- valid money forms pass;
- invalid money/URL forms fail hard;
- field-level reason codes are counted.

### RED 6 — extraction-row producer must not persist raw HTML

Rust already checks serialized accepted row does not contain `<script`; extend/keep this as a regression for quarantine artifacts.

Minimum RED assertions:

- generated row JSONL and quarantine JSONL do not contain `<script`, `</html>`, `Cookie:`, `Authorization`, or obvious token-like fixture strings;
- artifact manifest redaction status remains `not_applicable` or explicitly safe for local/mock normalized rows.

Expected GREEN implementation:

- keep source evidence as bounded method/selector provenance, not raw HTML.

### RED 7 — selector-health/drift semantics are visible in report

Existing row quality includes `selector_health` and `drift_detected`; current validator summarizes selector health and counts rows with drift. A minimal regression should pin that behavior before adding more detailed selector-chain telemetry.

Minimum RED fixture:

- two rows: one accepted with `selector_health: 1.0`, one quarantined with `selector_health: 0.5` and `drift_detected: true`.

Expected GREEN assertions:

- `selector_health_summary.min == 0.5`;
- `selector_health_summary.max == 1.0`;
- `drift_summary.rows_with_drift == 1`;
- quarantined row has `required_field_null:name` and `row_confidence_below_min` reasons.

### RED 8 — artifact manifest references all generated proof files

Existing `artifact_manifest.json` references row, quarantine, metrics, and fail-on-invalid metrics artifacts. Add/keep a lightweight regression that validates the manifest against actual paths.

Expected GREEN assertions:

- manifest `schema_version == tallow.artifact_manifest.v1`;
- `phase5_non_claims.*` are false;
- every `files[].path` exists;
- each file entry has `artifact_class`, `exists: true`, `sha256`, and `size_bytes > 0`;
- request method is `LOCAL_MOCK` and response body capture is `none`.

## Exact focused commands for developers/CI

These are the smallest commands to run once implementation changes are in scope. They are local-only and do not require live scraping.

### Python unit/regression tests

```bash
python3 -B -m unittest tests.test_phase5_extraction_rows -v
```

Acceptance:

- all `Phase5ExtractionRowsTests` pass;
- no network/browser/live scraping is invoked;
- temporary rows/reports are generated under temp directories only.

### Python syntax gate

```bash
python3 -m py_compile scripts/validate_extraction_rows.py tests/test_phase5_extraction_rows.py
```

Acceptance:

- exit `0`;
- no syntax errors.

### Rust extraction-row integration tests

```bash
cargo test --test extraction_rows -- --nocapture
```

Acceptance:

- `local_mock_jsonld_product_emits_accepted_schema_row` passes;
- `missing_required_product_name_is_quarantined` passes;
- `writes_phase5_local_mock_artifacts_without_live_io` passes;
- generated artifacts are local/mock only.

### Validate current local/mock proof artifacts without fail-on-invalid

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path artifacts/phase5/extraction_rows/validation_report.json
```

Expected output pattern:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
```

Expected report assertions:

- `passed: true`;
- `rows_total: 2`;
- `rows_valid: 1`;
- `rows_quarantined: 1`;
- `hard_error_count: 0`;
- `error_counts.required_field_null == 1`;
- `error_counts.row_confidence_below_min == 1`;
- `null_reason_counts.missing == 1`;
- `drift_summary.rows_with_drift == 1`;
- `non_claims.* == false`.

### Validate current local/mock proof artifacts with fail-on-invalid

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json \
  --fail-on-invalid
```

Expected output pattern and exit:

```text
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
```

Expected exit code: non-zero, because `--fail-on-invalid` intentionally treats quarantined rows as a failing gate.

For shell CI, wrap this as an expected-failure assertion rather than a normal pass command.

## Fixtures/artifacts to generate or preserve

Minimum fixture set:

1. Accepted local/mock Product JSON-LD row
   - `status: accepted`
   - `mode: local_mock`
   - `row_confidence: 0.95`
   - `name.value: Local Mock Granola`
   - `price.value: 4.99` or equivalent supported money representation
   - `url.value: https://mock.local/products/granola`
   - `quality.required_null_count: 0`
   - `quality.selector_health: 1.0`
   - `quality.drift_detected: false`
   - no quarantine reasons

2. Quarantined local/mock Product JSON-LD row with missing required name
   - `status: quarantined`
   - `row_confidence: 0.4`
   - `fields.name.value: null`
   - `fields.name.null_reason: missing`
   - `quality.required_null_count: 1`
   - `quality.selector_health: 0.5`
   - `quality.drift_detected: true`
   - quarantine reasons include:
     - `required_field_null:name`
     - `row_confidence_below_min`

3. Malformed validator-only row
   - missing `fields.name.confidence`
   - used only in temp tests;
   - should not be accepted into proof artifacts.

Proof artifacts to preserve/regenerate:

- `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`
  - contains accepted and quarantined rows.
- `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`
  - contains only quarantined row(s).
- `artifacts/phase5/extraction_rows/validation_report.json`
  - non-fail-on-invalid summary can pass while recording quarantine/warning counts.
- `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`
  - fail-on-invalid summary must fail when quarantined rows are present.
- `artifacts/phase5/extraction_rows/artifact_manifest.json`
  - references all proof files, hashes, local/mock request metadata, retention, replay safety, and redaction notes.

## Acceptance assertions

A Phase 5 BLK-009 local/mock row proof should be accepted only if all of the following are true.

### Row contract

- Every row has `schema_version == tallow.extraction_row.v1`.
- Every row has `extraction_schema_id == example.product_listing.v1` for the example fixture.
- Every row has `extraction_schema_version == tallow.extraction_schema.v1`.
- Every row has `entity == product_listing`.
- Every row has `mode == local_mock`.
- Every row has `non_claims.live_scraping == false`.
- Every row has `non_claims.external_dataset == false`.
- Every row has `non_claims.production_ready == false`.
- Accepted rows are not present in quarantine JSONL.
- Quarantined rows are present in quarantine JSONL.

### Field contract

- Every declared schema field appears as a field cell in every row.
- No undeclared field appears in `fields`.
- Field-cell required keys are present.
- `value` type matches field type or is null with an allowed `null_reason`.
- Non-null `value` never has non-null `null_reason`.
- Null required fields increment `quality.required_null_count`.
- Field confidence and row confidence are finite numbers in `[0, 1]`.
- Selector kind is one of `css`, `xpath`, `json_path`, `regex`, `meta`, `ld_json`, or `literal` when present.

### Quality/quarantine contract

- If `required_null_count > max_null_required_fields`, row status is `quarantined`.
- If row confidence is below schema minimum, row status is `quarantined` or the report records the exact pinned low-confidence policy.
- Quarantined required-null rows include a `required_field_null:<field>` reason.
- Low-confidence rows include `row_confidence_below_min`.
- `quality.required_null_count` matches the validator-computed required-null count.
- `quality.selector_health` is in `[0, 1]`.
- `quality.drift_detected` is boolean.

### Report contract

- Report has `schema_version == tallow.extraction_row_validation_report.v1`.
- `rows_total`, `rows_valid`, and `rows_quarantined` match input rows and quarantine file.
- `hard_error_count == 0` for the committed mixed proof artifact under non-fail-on-invalid mode.
- `passed == true` without `--fail-on-invalid` for the mixed accepted/quarantined proof if all hard checks pass.
- `passed == false` with `--fail-on-invalid` for the same mixed proof.
- `error_counts` includes semantic quarantine counts.
- `null_reason_counts` includes missing required fields.
- `confidence_summary`, `selector_health_summary`, and `drift_summary` are internally consistent.
- `checked_paths` points to the schema, row schema, rows file, and quarantine file.
- Report non-claims are all false.

### Safety contract

- No test or proof command fetches websites or launches live scraping.
- No production datasets are read.
- No secrets are required or persisted.
- Raw HTML is not persisted in normalized rows or quarantine artifacts.
- Artifact manifest request method remains `LOCAL_MOCK`; response body capture remains `none`.

## Commands executed during this report

Only safe local inspection/help commands were executed; no live scraping, deploys, destructive actions, or production datasets were used.

### Static discovery of scoped files/tests/schemas

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import ast, re, json
root = Path('/mnt/Personal/Nixe')
paths = [
    root/'tests/test_phase5_extraction_rows.py',
    root/'tests/extraction_rows.rs',
    root/'scripts/validate_extraction_rows.py',
    root/'schemas/tallow/examples/product-listing.extraction.schema.json',
    root/'schemas/tallow/extraction-row.schema.json',
    root/'schemas/tallow/extraction-row-validation-report.schema.json',
]
print('RELEVANT_PATHS')
for p in paths:
    print(f'- {p.relative_to(root)} exists={p.exists()} bytes={p.stat().st_size if p.exists() else 0}')
print('\nPYTHON_TESTS')
module = ast.parse((root/'tests/test_phase5_extraction_rows.py').read_text())
for node in ast.walk(module):
    if isinstance(node, ast.FunctionDef) and node.name.startswith('test_'):
        print(f'- {node.name}:{node.lineno}')
print('\nRUST_TESTS')
text = (root/'tests/extraction_rows.rs').read_text()
for m in re.finditer(r'#\[test\]\s*fn\s+([A-Za-z0-9_]+)', text):
    line = text[:m.start()].count('\n') + 1
    print(f'- {m.group(1)}:{line}')
print('\nSCHEMA_SUMMARY')
for rel in ['schemas/tallow/examples/product-listing.extraction.schema.json','schemas/tallow/extraction-row.schema.json','schemas/tallow/extraction-row-validation-report.schema.json']:
    data = json.loads((root/rel).read_text())
    print(f'- {rel}: schema_version={data.get("schema_version") or data.get("properties",{}).get("schema_version",{}).get("const")} required_count={len(data.get("required", []))} fields={len(data.get("fields", []))}')
PY
```

Output:

```text
RELEVANT_PATHS
- tests/test_phase5_extraction_rows.py exists=True bytes=9933
- tests/extraction_rows.rs exists=True bytes=4930
- scripts/validate_extraction_rows.py exists=True bytes=19765
- schemas/tallow/examples/product-listing.extraction.schema.json exists=True bytes=2402
- schemas/tallow/extraction-row.schema.json exists=True bytes=3867
- schemas/tallow/extraction-row-validation-report.schema.json exists=True bytes=2877

PYTHON_TESTS
- test_row_contracts_are_indexed:95
- test_valid_local_mock_rows_pass_and_write_report:114
- test_missing_required_field_is_quarantined_and_fails_when_requested:152
- test_malformed_row_missing_confidence_fails_closed:213

RUST_TESTS
- local_mock_jsonld_product_emits_accepted_schema_row:57
- missing_required_product_name_is_quarantined:94
- writes_phase5_local_mock_artifacts_without_live_io:121

SCHEMA_SUMMARY
- schemas/tallow/examples/product-listing.extraction.schema.json: schema_version=tallow.extraction_schema.v1 required_count=0 fields=3
- schemas/tallow/extraction-row.schema.json: schema_version=tallow.extraction_row.v1 required_count=16 fields=0
- schemas/tallow/extraction-row-validation-report.schema.json: schema_version=tallow.extraction_row_validation_report.v1 required_count=14 fields=0
```

### Validator help/CLI surface

Command:

```bash
python3 scripts/validate_extraction_rows.py --help
```

Output:

```text
usage: validate_extraction_rows.py [-h] --schema SCHEMA
                                   [--row-schema ROW_SCHEMA] --rows ROWS
                                   --quarantine-path QUARANTINE_PATH
                                   --report-path REPORT_PATH
                                   [--fail-on-invalid]

Validate Phase 5 Tallow extraction rows

options:
  -h, --help            show this help message and exit
  --schema SCHEMA       Extraction schema JSON, e.g.
                        schemas/tallow/examples/product-
                        listing.extraction.schema.json
  --row-schema ROW_SCHEMA
                        Extraction row schema JSON
  --rows ROWS           Rows JSONL file
  --quarantine-path QUARANTINE_PATH
                        Quarantine JSONL file
  --report-path REPORT_PATH
                        Validation report JSON path
  --fail-on-invalid     Exit non-zero when any row is quarantined/invalid
```

### Existing Phase 5 artifact listing

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
base = root/'artifacts/phase5/extraction_rows'
print('PHASE5_ARTIFACTS')
if not base.exists():
    print('missing artifacts/phase5/extraction_rows')
else:
    for p in sorted(base.iterdir()):
        if p.is_file():
            print(f'- {p.relative_to(root)} bytes={p.stat().st_size}')
PY
```

Output:

```text
PHASE5_ARTIFACTS
- artifacts/phase5/extraction_rows/artifact_manifest.json bytes=2634
- artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl bytes=2770
- artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl bytes=1406
- artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json bytes=1505
- artifacts/phase5/extraction_rows/validation_report.json bytes=1504
```

## Notes and issues

- I did not run full Python/Rust tests because the assignment limited command execution to safe local read-only/listing/test-discovery commands. The commands above are inspection/help only.
- The assigned report file existed but described an older state where Phase 5 files were absent; this report updates it to match the current repository state.
- No source files, validators, schemas, tests, or artifacts were modified by this task.
