# Phase 2 Contract Report: Extraction + Data Quality

Scope: narrow report-only reconnaissance for BLK-009, extraction schemas, and row validation. Inspected only assigned core files plus one targeted search in `docs/tallow-scraper-full-task-list.md`.

## 1. What exists now

### Full-run artifact schema

- `schemas/tallow/full-run.schema.json` is valid JSON Schema draft 2020-12.
- It defines `Tallow Full Run Artifact` for `<pipeline>_full.json` with required top-level fields:
  - `schema_version` const `1.0.0`
  - `captured_at`, `target_urls`, `headers`
  - `l1_concurrency`, `l2_concurrency`, `l3_concurrency`
  - `rows`
- Top-level and row objects use `additionalProperties: false`.
- `rows[]` references `$defs.row`.

### Current row contract

Required row fields:

- `wave`: string matching `^L[1-9][0-9]*$`
- `url`: `http/https` URI
- `status`: integer `0..599`
- `body`: string
- `body_len`: integer `>= 0`
- `is_json`, `is_graphql`, `auth_blocked`, `rate_limited`, `retryable`: bit flags
- `error_kind`: `none|transport|server|rate_limited|auth|other`

Validators:

- `scripts/validate_output_schema.ps1`
  - validates CSV header order and required keys in `*_full.json` rows.
  - accepts top-level array or object with `rows`.
  - structural only; docs exclude typing/coercion, anomaly scoring, quarantine.
- `scripts/validate_rows_strict.ps1`
  - validates required keys, rejects unexpected keys, validates/coerces types, enforces `body_len == body.Length`, and writes quarantine.
  - emits `row_validation_report.json` and `row_quarantine.json`.
  - reports coercion counts and invalid error counts.

### Extraction implementation present

- `src/browser/smart_extract.rs`
  - `ExtractedProduct` fields: product values plus `extraction_method` and method-level `confidence`.
  - hard-coded tiers/confidence: JSON-LD `0.95`, Microdata `0.85`, OpenGraph `0.75`, CSS `0.55`, Failed `0.0`.
- `src/browser/structured_data.rs`
  - lower-level JSON-LD, microdata, and HTML-pattern product extraction.
- `src/browser/selector_chain.rs`
  - in-code selector chains with selector type, priority, base confidence, field name, and `contract_version` string.
  - tracks primary/fallback success, failures, parse success rate, degradation rate, and SLA snapshots.
- `src/browser/schema_drift.rs`
  - in-memory null/empty/valid drift detector with hourly buckets and alerts.

## 2. What is missing

No first-class schema-first extraction contract artifact exists for BLK-009-style extraction.

Missing:

- external extraction contract JSON/YAML under `schemas/` or target manifests;
- target/dataset-specific field contracts;
- machine-readable definitions for field types, requiredness, coercion, selectors, confidence, null reasons, evidence, pagination, drift, and quarantine behavior;
- generated link from extraction output fields to row validation rules;
- persisted selector-chain registry; current selector chains are Rust structs/tests;
- persisted drift baseline/report schema; current drift detector is in-memory;
- duplicate/canonical-key validation (`TSK-0903` unchecked);
- numeric anomaly/range validation (`TSK-0904` unchecked);
- quality score (`TSK-0905` unchecked).

Targeted search found extraction/data-quality task-list references but no explicit `BLK-009` marker in the searched file.

## 3. Current full-run row shape and weaknesses

Current `rows[]` is an HTTP/probe response row, not a normalized extracted data row.

Strengths:

- Stable and strict fetch-row surface.
- Captures transport/retry outcome fields.
- Validates row shape via JSON Schema and stricter PowerShell validation.
- Quarantine flow exists in `validate_rows_strict.ps1`.

Weaknesses for schema-first extraction:

- `body` is raw payload, not normalized extracted fields.
- No product/entity fields in `full-run.schema.json`.
- No field provenance: selector, method, source path/snippet, source URL, extraction timestamp.
- No per-field confidence; Rust currently has method-level confidence only.
- No null reason per field.
- No separation between fetch row validity and extraction row validity.
- No pagination context.
- No extraction-contract schema version distinct from artifact schema version.
- Minor mismatch: JSON Schema bit flags allow boolean or string `0/1`; strict row validator accepts broader boolean-compatible values.
- `validate_output_schema.ps1` allows legacy top-level arrays while `full-run.schema.json` defines an object with `rows`.

## 4. Proposed extraction schema contract

Create a first-class extraction contract separate from the fetch artifact contract.

Required sections:

- Metadata:
  - `contract_id`, `contract_version`, `dataset_id`, `target_domains[]`, `owner`, `created_at`, `updated_at`, `status`, linked artifact/row schema versions.
- Field specs:
  - `name`, `description`, `type`, `required`, `nullable`, `format`, `enum/allowed_values`, `canonical_key`, `quality_weight`.
- Selectors/strategies:
  - ordered strategies: `json_ld`, `microdata`, `open_graph`, `css`, `xpath`, `json_path`, `regex`, `js_variable`.
  - per selector: `selector`, `selector_type`, `priority`, `confidence_base`, `source_context`, `expected_cardinality`, `degradation_allowed`.
- Types/coercion:
  - source types, target type, transform name (`price_to_cents`, `trim`, `lowercase_enum`, etc.), failure mode, raw and normalized values.
- Required/optional/null reasons:
  - standard reasons: `not_present`, `selector_failed`, `parse_failed`, `blocked_or_empty_body`, `not_applicable`, `pagination_exhausted`, `coercion_failed`, `contract_mismatch`.
- Confidence:
  - record confidence plus per-field confidence based on method, selector priority, fallback/degradation, coercion penalties, and validation outcome.
- Source evidence:
  - method, selector type/value/index, source path, source URL, raw value preview, optional snippet hash/snippet, `extracted_at`.
- Pagination:
  - mode, next selector/cursor path, `page_index`, `item_index`, `page_url`, stop conditions.
- Drift:
  - null/empty/valid rates, selector degradation rate, parse success rate, thresholds, minimum sample counts, persisted snapshots.
- Quarantine:
  - contract id/version, row/source reference, field/extraction errors, raw/normalized previews, null reasons, coercions.

## 5. How row validation should connect to extraction schema

Recommended flow:

1. Keep fetch/probe row validation against `full-run.schema.json` and strict row validator.
2. Add an extraction contract that generates or references a normalized extracted-row schema.
3. Extractor emits normalized rows plus field-level metadata/evidence.
4. Row validation validates normalized extracted rows against that generated schema.
5. Add `-ContractPath` or `-SchemaPath` mode to strict validation for extracted rows.
6. Validation report should include contract id/version, valid/invalid counts, field error counts, null-reason counts, coercion counts, confidence distribution, and quarantine path.
7. Quarantine should include original fetch row reference plus normalized extraction attempt.

Key design point: keep fetch artifact validation and extraction data validation separate, then link by source URL, run id, row index, and contract version.

## 6. Proposed files to create/modify

Proposed new files:

- `schemas/tallow/extraction-contract.schema.json`
- `schemas/tallow/extracted-row.schema.json`
- `schemas/tallow/extraction-validation-report.schema.json`
- `schemas/tallow/extraction-quarantine.schema.json`
- `schemas/tallow/drift-snapshot.schema.json`
- `docs/qa/extraction-contract-validation.md`
- example contract, e.g. `schemas/tallow/examples/product.extraction-contract.json`

Proposed modifications:

- `src/browser/smart_extract.rs`: emit field evidence, null reasons, and per-field confidence.
- `src/browser/structured_data.rs`: return raw source paths/evidence, not values only.
- `src/browser/selector_chain.rs`: load chains from contracts and persist contract-versioned stats.
- `src/browser/schema_drift.rs`: serialize drift snapshots/reports.
- `scripts/validate_rows_strict.ps1`: add contract/schema-driven extracted-row mode.
- `docs/qa/row-validation.md`: document fetch rows vs extracted rows.
- `docs/tallow-scraper-full-task-list.md`: update BLK-009/TSK status only after implementation.

## 7. Validation commands and exact outputs

Command run:

```bash
python3 -m json.tool schemas/tallow/full-run.schema.json >/dev/null && echo full-run-schema-valid
```

Exact output:

```text
full-run-schema-valid
```

No heavyweight tests were run; this was report-only reconnaissance.

## 8. Blockers, risks, confidence

Blockers:

- No extraction contract file exists to validate or extend.
- Current full-run schema models fetch results, not normalized extraction results.
- Inspected Rust extraction structs are not persisted `serde` contract artifacts.

Risks:

- Rules may drift between JSON Schema, PowerShell validation, and Rust structs.
- Hard-coded confidence/selector behavior is not reproducible without persisted contract metadata.
- Missing evidence/null reasons will make extraction failures hard to debug at scale.
- In-memory drift stats are not enough for auditable QA reports.

Confidence:

- High for current schema/validator findings from inspected files.
- Medium-high for proposed contract shape because it aligns with existing extraction, selector-chain, row-validation, and drift components.
- Medium for BLK-009 mapping because no explicit `BLK-009` marker was found in the allowed targeted search.
