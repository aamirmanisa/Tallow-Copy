# Agent 02 — Contract / Schema / API Surface Audit

Phase: `phase5-extraction-rows` — Schema-defined extraction rows and data-quality gates  
Blocker: `BLK-009`  
Scope: report-only audit of extraction schema/row contracts, validators, tests/docs, and scoped Rust API surface.  
Non-claims: no live external scraping/crawling, no external production datasets, no secrets, no deploys, no paid APIs, no Windows support.

## Executive summary

The repo now has a concrete Phase 5 normalized extraction row contract: `schemas/tallow/extraction-row.schema.json` with version `tallow.extraction_row.v1`, plus `schemas/tallow/extraction-row-validation-report.schema.json`, indexed in `schemas/tallow/contract-index.json` and checked by `scripts/validate_tallow_contracts.py`.

The smallest compatible normalized row v1 contract for Phase 5 is therefore the current row schema plus the semantic checks in `scripts/validate_extraction_rows.py`: row identity/schema linkage, per-field typed cells with confidence/null reasons/selector provenance, row quality with selector health/drift/quarantine reasons, and explicit local/mock non-claims.

The local/mock proof artifacts under `artifacts/phase5/extraction_rows/` validate successfully without `--fail-on-invalid` and intentionally fail with `--fail-on-invalid` because the fixture contains one quarantined row. This is the right acceptance pattern for proving quarantine behavior without claiming production readiness.

Primary compatibility gaps to keep visible:

1. `validate_extraction_rows.py` enforces global allowed `null_reason` values but does **not** restrict null reasons to each field's declared `null_reasons` list.
2. It reports `field_confidence_below_min`, but quarantine status is currently triggered only by required-null count or row confidence below `quality.min_row_confidence`; it does not directly quarantine on per-field `min_confidence` failure.
3. It ignores `quality.quarantine_below_confidence` as a distinct threshold and uses `quality.min_row_confidence` as the quarantine trigger.
4. It records/summarizes `selector_health` and `drift_detected`, but does not enforce `drift.selector_health_min` or quarantine based on selector-health/drift thresholds.
5. Rust production is still a hardcoded local/mock product-listing row path, not a generic schema-driven extractor. `selector_chain.rs` and `schema_drift.rs` provide related primitives but are not wired into the row producer/validator semantics.

## Audited files and current contract surface

### Extraction schema contract

`schemas/tallow/extraction-schema.schema.json` defines `tallow.extraction_schema.v1` with required top-level keys:

- `schema_version`
- `schema_id`
- `entity`
- `fields`
- `quality`

Key schema pieces relevant to Phase 5 row production:

- Field definitions require `name`, `type`, `required`, `selectors`.
- Field type enum: `string`, `number`, `integer`, `boolean`, `url`, `email`, `phone`, `date`, `datetime`, `money`, `array`, `object`.
- Selector kind enum: `css`, `xpath`, `json_path`, `regex`, `meta`, `ld_json`, `literal`.
- Field-level optional metadata includes `coercion`, `null_reasons`, `min_confidence`, `source_evidence`, `examples`.
- Drift policy includes `selector_health_min`, `sample_on_failure`, `alert_after_consecutive_failures`.
- Quality policy requires `min_row_confidence` and `quarantine_below_confidence`, with optional `max_null_required_fields`.
- Quarantine policy can specify `enabled`, `path_template`, and `include_source_snippet`.

`schemas/tallow/examples/product-listing.extraction.schema.json` is the active concrete example:

- `schema_id`: `example.product_listing.v1`
- `entity`: `product_listing`
- fields: `name` required string, `price` optional money, `url` optional URL
- `quality.min_row_confidence`: `0.75`
- `quality.quarantine_below_confidence`: `0.55`
- `quality.max_null_required_fields`: `0`
- `drift.selector_health_min`: `0.8`
- `quarantine.path_template`: `artifacts/quarantine/{run_id}/{target_id}.jsonl`

### Normalized extraction row v1 contract

`schemas/tallow/extraction-row.schema.json` defines `tallow.extraction_row.v1`. It is the smallest compatible row contract currently needed for Phase 5.

Required top-level row keys:

- `schema_version`
- `row_id`
- `run_id`
- `target_id`
- `source_url`
- `extraction_schema_id`
- `extraction_schema_version`
- `entity`
- `row_index`
- `extracted_at_utc`
- `mode`
- `status`
- `row_confidence`
- `fields`
- `quality`
- `non_claims`

Top-level constraints:

- `schema_version` must be `tallow.extraction_row.v1`.
- `extraction_schema_version` must be `tallow.extraction_schema.v1`.
- `mode` currently allows only `local_mock`.
- `status` is `accepted` or `quarantined`.
- `row_confidence` is a number in `[0,1]`.
- Top-level `additionalProperties` is false.

Required per-field cell keys:

- `value`
- `type`
- `required`
- `confidence`
- `null_reason`
- `selector_kind`
- `selector`
- `degraded`
- `source_evidence`

Field-cell semantics from schema plus validator:

- `value` may be string/number/integer/boolean/object/array/null.
- `type` must match the extraction schema field type.
- `required` must match the extraction schema field required flag.
- `confidence` must be numeric in `[0,1]`.
- `null_reason` must be one of `missing`, `not_applicable`, `blocked`, `parse_failed`, `policy_redacted`, `unknown`, or null.
- If `value` is null, `null_reason` is required by semantic validation.
- If `value` is not null, `null_reason` must be null by semantic validation.
- `selector_kind` must be one of `css`, `xpath`, `json_path`, `regex`, `meta`, `ld_json`, `literal`, or null.
- `selector` carries selected selector/provenance string or null.
- `degraded` is boolean.
- `source_evidence` is a string or null and is capped at 256 characters by the JSON schema.

Required row `quality` keys:

- `required_null_count`
- `selector_health`
- `drift_detected`
- `quarantine_reasons`

`non_claims` is required and must state:

```json
{
  "live_scraping": false,
  "external_dataset": false,
  "production_ready": false
}
```

### Validation-report contract

`schemas/tallow/extraction-row-validation-report.schema.json` defines `tallow.extraction_row_validation_report.v1` with required:

- `schema_version`
- `generated_at_utc`
- `passed`
- `rows_total`
- `rows_valid`
- `rows_quarantined`
- `hard_error_count`
- `error_counts`
- `null_reason_counts`
- `confidence_summary`
- `selector_health_summary`
- `drift_summary`
- `checked_paths`
- `non_claims`

This is sufficient for Phase 5 local/mock data-quality gates because it reports row totals, quarantine counts, hard errors, null reasons, confidence, selector health, drift, input paths, and non-claims.

### Artifact/report naming in current proof

Current Phase 5 artifact convention in docs/tests/artifacts:

- Directory: `artifacts/phase5/extraction_rows/`
- Rows JSONL: `local_mock_product_rows.jsonl`
- Quarantine JSONL: `local_mock_quarantine.jsonl`
- Normal validation report: `validation_report.json`
- Fail-on-invalid report: `validation_report.fail_on_invalid.json`
- Artifact manifest: `artifact_manifest.json`

The artifact manifest classifies files as:

- `normalized_rows` for rows JSONL
- `quarantine` for quarantine JSONL
- `metrics` for validation reports

Note: the product-listing extraction schema still carries a generic quarantine template `artifacts/quarantine/{run_id}/{target_id}.jsonl`; the Phase 5 local/mock proof uses the more specific `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`. This is compatible for the local proof but should be reconciled or documented before wider generic runtime use.

## Validator/API semantics

### `scripts/validate_tallow_contracts.py`

This is a stdlib-only contract-spine validator, not a full JSON Schema validator. Relevant checks:

- Required schema/example JSON files parse.
- `contract-index.json` points to existing JSON files.
- Product-listing extraction example has fields with names, types, required flags, and selectors.
- Row schema declares `tallow.extraction_row.v1` and required identity/schema/field/quality/non-claim keys.
- Field cells declare value/type/required/confidence/null_reason/selector/degraded/source_evidence.
- Validation-report schema declares `tallow.extraction_row_validation_report.v1` and report summary keys.

### `scripts/validate_extraction_rows.py`

This is the concrete Phase 5 row semantic gate.

It enforces:

- Required row top-level keys.
- Row/schema binding: `extraction_schema_id`, `extraction_schema_version`, and `entity` must match the extraction schema.
- Local/mock boundary: `mode` must be `local_mock`.
- Status enum: `accepted` or `quarantined`.
- Unit interval for `row_confidence`, field `confidence`, and `quality.selector_health`.
- Explicit non-claims all false.
- Row fields must be an object.
- No unknown row fields relative to extraction schema field definitions.
- Every extraction schema field must have a field cell.
- Field type and required flag must match the extraction schema.
- Null semantics: null values require a null reason; non-null values must not have one.
- Field value type must match field type; `money` accepts number/string parseable as money/object with `amount` or `cents`.
- Per-field confidence below `min_confidence` is reported as `field_confidence_below_min`.
- `quality.required_null_count` must match computed required-null count.
- Quarantine logic: row should be quarantined if required-null count exceeds `quality.max_null_required_fields` or row confidence is below `quality.min_row_confidence`.
- Quarantined rows must appear in quarantine JSONL; accepted rows must not.
- Quarantine JSONL may contain only rows with `status=quarantined`.
- `--fail-on-invalid` returns non-zero when quarantined rows or soft invalid conditions are present.

Gaps/risks:

- Uses the global null-reason enum, not each field's declared `null_reasons` allow-list.
- Does not use `quality.quarantine_below_confidence` separately from `quality.min_row_confidence`.
- Does not enforce `drift.selector_health_min`.
- Does not quarantine solely on `drift_detected=true` or selector-health threshold failure.
- Does not validate top-level `source_url` as HTTP(S), although the field-level `url` type is strict.
- Does not validate `extracted_at_utc` date-time format beyond schema declaration.

### Rust API surface

`src/browser/smart_extract.rs` currently provides the concrete local/mock producer surface:

- `RowExtractionOptions`
- `ExtractionRowStatus`
- `ExtractionRowField`
- `ExtractionRowQuality`
- `ExtractionRowNonClaims`
- `ExtractionRow`
- `SmartExtractor::extract_product_listing_row_from_html(html, options)`

Semantics:

- Takes in-memory HTML and emits no live I/O.
- Hardcodes product-listing row fields `name`, `price`, `url` matching `example.product_listing.v1`.
- Emits `mode=local_mock` and non-claims all false.
- Uses JSON-LD/microdata/OpenGraph/CSS fallback trust levels from `SmartExtractor::extract_from_html`.
- Source evidence is bounded to method/source markers such as `method:json_ld`; tests assert raw `<script` HTML is not persisted.
- Sets `selector_health` to `1.0` when required fields are present and `0.5` when required-null drift is detected.
- Sets `drift_detected` when required-null count is nonzero.
- Quarantines when there are quarantine reasons (`required_field_null:name`, `row_confidence_below_min`).

Compatibility limits:

- This is not yet a generic schema-driven row producer; it does not read arbitrary `schemas/tallow/*.extraction.schema.json` contracts at runtime.
- `price` is serialized as a string despite field type `money`; this is compatible because both row schema and validator accept parseable money strings.
- `selector_chain.rs` has chain stats/degradation/SLA primitives, but they are not wired into row field selector provenance or row `selector_health`.
- `schema_drift.rs` tracks null/empty/valid rates and produces drift alerts, but it is not wired into row `quality.drift_detected` or validation-report drift summaries.

## Tests and docs contract statements

`tests/test_phase5_extraction_rows.py` proves:

- Row/report schemas exist and are indexed.
- Valid local/mock rows pass and write a report.
- Missing required field rows are quarantined and fail under `--fail-on-invalid`.
- Missing field confidence fails closed.

`tests/extraction_rows.rs` proves:

- Local/mock JSON-LD product emits an accepted `tallow.extraction_row.v1` row.
- Missing product name is quarantined with `required_field_null:name` and `row_confidence_below_min` reasons.
- Local/mock artifacts can be written under `artifacts/phase5/extraction_rows/`.

`docs/qa/row-validation.md` now distinguishes old fetch/probe row validation from Phase 5 schema-defined extraction rows. It explicitly says Phase 5 is local/mock only and does not fetch websites, use external datasets, launch browsers, resolve secrets, or claim production extraction readiness.

`docs/operations/tallow-contract-validation.md` documents that contract validation proves schema/report contract coherence only; `scripts/validate_extraction_rows.py` plus Phase 5 artifacts are needed to prove local/mock row validation.

## Exact commands run and outputs

### 1. Repository/worktree discovery

Command:

```bash
pwd && git status --short && git rev-parse --show-toplevel
```

Output summary: command exited `0`; printed `/mnt/Personal/Nixe` for both `pwd` and git toplevel. `git status --short` output was extremely long and pre-existing dirty/untracked state was present across many files/directories. I did not modify or revert unrelated worktree state.

### 2. Contract-spine validation

Command:

```bash
python3 scripts/validate_tallow_contracts.py --report-path /tmp/agent02_contract_validation_report.json
```

Output:

```text
contract validation passed
```

Exit code: `0`.

### 3. Phase 5 row validation without fail-on-invalid

Command:

```bash
python3 scripts/validate_extraction_rows.py --schema schemas/tallow/examples/product-listing.extraction.schema.json --row-schema schemas/tallow/extraction-row.schema.json --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl --report-path /tmp/agent02_row_validation_report.json
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
```

Exit code: `0`.

### 4. Phase 5 row validation with fail-on-invalid

Command:

```bash
python3 scripts/validate_extraction_rows.py --schema schemas/tallow/examples/product-listing.extraction.schema.json --row-schema schemas/tallow/extraction-row.schema.json --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl --report-path /tmp/agent02_row_validation_report.fail_on_invalid.json --fail-on-invalid
```

Output:

```text
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
```

Exit code: `1` as expected for the negative/quarantine proof.

### 5. Python Phase 5 unit tests

Command:

```bash
python3 -m unittest tests.test_phase5_extraction_rows -v
```

Output:

```text
test_malformed_row_missing_confidence_fails_closed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_malformed_row_missing_confidence_fails_closed) ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_missing_required_field_is_quarantined_and_fails_when_requested) ... ok
test_row_contracts_are_indexed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_row_contracts_are_indexed) ... ok
test_valid_local_mock_rows_pass_and_write_report (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_valid_local_mock_rows_pass_and_write_report) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.789s

OK
```

Exit code: `0`.

### 6. Schema/contract summary extraction

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
row=json.loads(Path('schemas/tallow/extraction-row.schema.json').read_text())
report=json.loads(Path('schemas/tallow/extraction-row-validation-report.schema.json').read_text())
ex=json.loads(Path('schemas/tallow/examples/product-listing.extraction.schema.json').read_text())
print('row_required=' + ','.join(row['required']))
print('field_cell_required=' + ','.join(row['$defs']['field_cell']['required']))
print('quality_required=' + ','.join(row['$defs']['quality']['required']))
print('report_required=' + ','.join(report['required']))
print('example_fields=' + ','.join(f"{f['name']}:{f['type']}:required={str(f['required']).lower()}:min_conf={f.get('min_confidence')}" for f in ex['fields']))
print('example_quality=' + json.dumps(ex['quality'], sort_keys=True))
print('example_drift=' + json.dumps(ex['drift'], sort_keys=True))
print('example_quarantine=' + json.dumps(ex['quarantine'], sort_keys=True))
PY
```

Output:

```text
row_required=schema_version,row_id,run_id,target_id,source_url,extraction_schema_id,extraction_schema_version,entity,row_index,extracted_at_utc,mode,status,row_confidence,fields,quality,non_claims
field_cell_required=value,type,required,confidence,null_reason,selector_kind,selector,degraded,source_evidence
quality_required=required_null_count,selector_health,drift_detected,quarantine_reasons
report_required=schema_version,generated_at_utc,passed,rows_total,rows_valid,rows_quarantined,hard_error_count,error_counts,null_reason_counts,confidence_summary,selector_health_summary,drift_summary,checked_paths,non_claims
example_fields=name:string:required=true:min_conf=0.8,price:money:required=false:min_conf=0.75,url:url:required=false:min_conf=0.7
example_quality={"max_null_required_fields": 0, "min_row_confidence": 0.75, "quarantine_below_confidence": 0.55}
example_drift={"alert_after_consecutive_failures": 3, "sample_on_failure": true, "selector_health_min": 0.8}
example_quarantine={"enabled": true, "include_source_snippet": true, "path_template": "artifacts/quarantine/{run_id}/{target_id}.jsonl"}
```

Exit code: `0`.

### 7. Generated report summaries from `/tmp`

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
for path in ['/tmp/agent02_contract_validation_report.json','/tmp/agent02_row_validation_report.json','/tmp/agent02_row_validation_report.fail_on_invalid.json']:
    data=json.loads(Path(path).read_text())
    keys=['schema_version','passed','violations_count','rows_total','rows_valid','rows_quarantined','hard_error_count','error_counts','null_reason_counts','confidence_summary','selector_health_summary','drift_summary']
    summary={k:data[k] for k in keys if k in data}
    print(path + ': ' + json.dumps(summary, sort_keys=True))
PY
```

Output:

```text
/tmp/agent02_contract_validation_report.json: {"passed": true, "schema_version": "tallow.contract_validation.v1", "violations_count": 0}
/tmp/agent02_row_validation_report.json: {"confidence_summary": {"max": 0.95, "mean": 0.675, "min": 0.4}, "drift_summary": {"rows_with_drift": 1}, "error_counts": {"required_field_null": 1, "row_confidence_below_min": 1}, "hard_error_count": 0, "null_reason_counts": {"missing": 1}, "passed": true, "rows_quarantined": 1, "rows_total": 2, "rows_valid": 1, "schema_version": "tallow.extraction_row_validation_report.v1", "selector_health_summary": {"max": 1.0, "mean": 0.75, "min": 0.5}}
/tmp/agent02_row_validation_report.fail_on_invalid.json: {"confidence_summary": {"max": 0.95, "mean": 0.675, "min": 0.4}, "drift_summary": {"rows_with_drift": 1}, "error_counts": {"required_field_null": 1, "row_confidence_below_min": 1}, "hard_error_count": 0, "null_reason_counts": {"missing": 1}, "passed": false, "rows_quarantined": 1, "rows_total": 2, "rows_valid": 1, "schema_version": "tallow.extraction_row_validation_report.v1", "selector_health_summary": {"max": 1.0, "mean": 0.75, "min": 0.5}}
```

Exit code: `0`.

## Recommended smallest compatible row v1 acceptance contract

For Phase 5 acceptance, keep the row contract no larger than this:

1. Top-level identity/provenance: `row_id`, `run_id`, `target_id`, `source_url`, `row_index`, `extracted_at_utc`, `mode=local_mock`.
2. Schema binding: `extraction_schema_id`, `extraction_schema_version=tallow.extraction_schema.v1`, `entity`.
3. Status/confidence: `status`, `row_confidence` in `[0,1]`.
4. `fields` object with one cell per extraction schema field and no extras.
5. Every cell carries `value`, `type`, `required`, `confidence`, `null_reason`, `selector_kind`, `selector`, `degraded`, and bounded `source_evidence`.
6. Null semantics: null value requires allowed null reason; non-null value requires `null_reason=null`; required null fields increment row quality and quarantine reasons.
7. Confidence semantics: field confidence and row confidence are `[0,1]`; low confidence is reported, and row-level low confidence drives quarantine/fail-on-invalid.
8. Row quality: `required_null_count`, `selector_health`, `drift_detected`, `quarantine_reasons`.
9. Quarantine semantics: rows with required-null overflow or low row confidence must be `status=quarantined` and present in quarantine JSONL; accepted rows must not be in quarantine JSONL.
10. Report semantics: validation report has totals, valid/quarantined counts, hard errors, error/null-reason counts, confidence and selector-health summaries, drift summary, checked paths, and non-claims.
11. Non-claims: all rows and reports must explicitly state no live scraping, no external dataset, and not production ready.

This satisfies the Phase 5 objective while preserving the local/mock-only completion boundary and not expanding into production crawling or generic schema extraction prematurely.
