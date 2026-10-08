# Agent 05 - BLK-009 extraction schema producer/validator audit

Scope: Audit the BLK-009 extraction schema producer/validator migration and propose the smallest implementable Phase 2 closure slice. No code changes were made in this pass.

## Verdict

BLK-009 is still open.

Current state is contract-defined plus partial metadata preservation, not producer/validator migrated:

- `schemas/tallow/extraction-schema.schema.json` defines `tallow.extraction_schema.v1` with fields, selectors, coercion, null reasons, confidence, quality, drift, pagination, and quarantine.
- `schemas/tallow/examples/product-listing.extraction.schema.json` is a valid-looking example with `name`, `price`, and `url` fields.
- `configs/tallow/targets.v2.example.json` and generated request plans can carry `targets[*].extraction_schema_ref`.
- `scripts/build_tallow_request_plan.py` preserves `extraction_schema_ref` into request-plan requests.
- `scripts/run_tallow_request_plan.py` has an `extraction_schema_ref` field on `PreparedRequest`, but the runner does not resolve, validate, report, artifact-index, or consume it.
- Produced runtime rows are request/response rows, not schema-defined extracted entity rows.
- Existing row validators validate legacy fetch/probe rows, not extraction-schema-defined normalized rows.
- `src/browser/smart_extract.rs` contains useful product extraction logic and method-level confidence, but it is hard-coded Rust product logic, not a consumer of `schemas/tallow/extraction-schema.schema.json`.

The immediate risk is silent success: a target can declare `extraction_schema_ref`, the request plan can preserve it, and the local runner can pass without proving either extracted rows or a fail-closed extraction gate.

## Evidence inspected

Primary files:

- `schemas/tallow/extraction-schema.schema.json`
- `schemas/tallow/examples/product-listing.extraction.schema.json`
- `schemas/tallow/full-run.schema.json`
- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `configs/tallow/targets.v2.example.json`
- `scripts/validate_tallow_contracts.py`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `scripts/validate_rows_strict.ps1`
- `scripts/validate_output_schema.ps1`
- `tests/test_phase2_request_plan_builder.py`
- `tests/test_phase2_request_plan_runner.py`
- `src/browser/smart_extract.rs`
- `src/interp_hackthecart_dispatch.rs`
- relevant Phase 2 reports/docs under `docs/mega/`

Validation commands run:

```text
python3 scripts/validate_tallow_contracts.py && python3 -B -m unittest tests.test_phase2_request_plan_builder tests.test_phase2_request_plan_runner -v
```

Observed result:

```text
contract validation passed
Ran 9 tests in 2.811s
OK
```

Scoped worktree status showed relevant Phase 2 files are already untracked/modified in this workspace, so this audit treats them as current working-tree state, not necessarily committed baseline.

## Current contract and producer map

### Extraction schema contract

`schemas/tallow/extraction-schema.schema.json` is strict at the document level:

- top-level `additionalProperties: false`;
- required: `schema_version`, `schema_id`, `entity`, `fields`, `quality`;
- field specs include `name`, `type`, `required`, `selectors`, optional `coercion`, `null_reasons`, `min_confidence`, `source_evidence`, and examples;
- quality includes `min_row_confidence`, `quarantine_below_confidence`, and optional `max_null_required_fields`;
- quarantine includes `enabled`, `path_template`, and `include_source_snippet`.

Gap: there is no produced row schema/envelope that says how these field specs become actual output rows.

### Full-run schema

`schemas/tallow/full-run.schema.json` still models fetch/probe rows:

- required row fields: `wave`, `url`, `status`, `body`, `body_len`, `is_json`, `is_graphql`, `auth_blocked`, `rate_limited`, `retryable`, `error_kind`;
- no `target_id`, `extraction_schema_ref`, `schema_id`, `entity`, normalized fields, field confidence, null reasons, source evidence, extraction status, or quarantine linkage.

This schema is useful for transport compatibility, but it is not a BLK-009 normalized extraction row contract.

### Smart extractor

`src/browser/smart_extract.rs` implements hard-coded product extraction:

- tier order: JSON-LD `0.95`, Microdata `0.85`, OpenGraph `0.75`, CSS `0.55`, Failed `0.0`;
- output struct: `ExtractedProduct` with product fields plus `extraction_method` and method-level `confidence`;
- tests cover JSON-LD, microdata, OpenGraph, CSS fallback, failure, and price parsing.

Gaps:

- no loader for `extraction-schema.schema.json` documents;
- no per-field confidence/null reason/evidence object;
- no serialization into Phase 2 request-plan runner rows;
- no linkage to `targets[*].extraction_schema_ref`;
- no validator/quarantine bridge.

This Rust path should not be the smallest Phase 2 closure slice. It is a later producer migration path after the fail-closed contract handoff exists.

### Request-plan builder and runner

`build_tallow_request_plan.py` already copies `extraction_schema_ref` from target objects into plan requests. This is the strongest existing handoff point.

`run_tallow_request_plan.py` currently:

- stores `extraction_schema_ref` on `PreparedRequest`;
- does not validate or resolve the ref;
- does not include the ref in `request.redacted.json`, `execution_report.json` request rows, `requests.jsonl`, or `artifact_manifest.json`;
- does not fail when a ref is present but not consumed.

Existing artifact output proves the gap. `artifact_manifest.json` can list `requests.jsonl` as `normalized_rows`, but those rows are request execution summaries, not extraction rows, and they contain no extraction schema identifiers.

### Validators

`validate_tallow_contracts.py` is Linux-native and passed, but it is intentionally not a full JSON Schema validator. Its extraction checks are currently shallow and fixed to the example file.

`validate_rows_strict.ps1` validates legacy `*_full.json` rows with hard-coded required keys and legacy error kinds. It rejects unexpected fields and can quarantine invalid rows, but it has no schema-driven extraction mode.

`validate_output_schema.ps1` validates CSV header order and required full-json row keys. It is structural and legacy-row oriented.

## Smallest implementable Phase 2 closure slice

Implement a fail-closed extraction schema handoff in the Linux-native request-plan path.

Goal:

A run must not pass silently when any request has `extraction_schema_ref`. For every declared extraction schema ref, the runner must either:

1. resolve and validate the extraction schema and produce validated extracted rows, or
2. fail closed before network execution with a clear extraction gate failure.

For the smallest closure slice, choose option 2 first: fail closed when `extraction_schema_ref` is present but no extraction-row producer is enabled. This is enough to close the silent-success gap without prematurely wiring the Rust smart extractor or inventing a generic JSON/HTML extractor in the runner.

Recommended slice name:

`BLK-009-min: extraction_schema_ref resolution and fail-closed runtime gate`

### Files to modify in the implementation slice

1. `scripts/validate_tallow_contracts.py`

Add a real extraction-ref validation mode:

- CLI:
  - `--validate-extraction-refs`
  - applies to `configs/tallow/targets.v2.example.json` and every `--target-manifest` path.
- For each `targets[*].extraction_schema_ref`:
  - resolve relative paths against the manifest directory first, then repo root for existing repo-relative refs;
  - require file existence;
  - parse JSON;
  - validate core `tallow.extraction_schema.v1` invariants:
    - `schema_version == tallow.extraction_schema.v1`;
    - non-empty `schema_id` and `entity`;
    - non-empty unique `fields[*].name`;
    - `fields[*].type` is one of the schema enum values;
    - `fields[*].required` is boolean;
    - `fields[*].selectors` is non-empty;
    - every selector has valid `kind` and non-empty `value`;
    - `quality.min_row_confidence` and `quality.quarantine_below_confidence` are numbers in `[0,1]`;
    - if `quality.max_null_required_fields` exists, it is integer `>= 0`;
    - if `quarantine.enabled == true`, require non-empty `path_template`.
- Report violations with target id and ref path.

2. `scripts/build_tallow_request_plan.py`

Keep existing behavior but add tests proving it:

- no required producer logic change if current copy behavior remains;
- optional report summary: `extraction_schema_refs` unique list and count.

3. `scripts/run_tallow_request_plan.py`

Add a hard runtime gate:

- During plan validation/preparation, resolve every `request.extraction_schema_ref`.
- If a ref is missing/unreadable/invalid, append an unsupported/fatal reason with code such as `invalid_extraction_schema_ref`.
- If a ref is valid but extraction production is not implemented, append an unsupported/fatal reason with code such as `extraction_schema_not_consumed`.
- Existing unsupported handling already exits `2` before requests are executed. Reuse that path so the gate is fail-closed before any network call.
- Include extraction context in failure rows/report:
  - `extraction_schema_ref`
  - `extraction_schema_id` when parseable
  - gate name `extraction_schema_ref_resolution`
  - gate name `extraction_producer_available`
- Do not label `requests.jsonl` as BLK-009 extracted rows when extraction is blocked. It may remain an execution summary, but the report must make clear no extraction rows were produced.
- Add artifact-manifest propagation where unambiguous:
  - if all requests use the same validated extraction schema ref, set top-level `artifact_manifest.extraction_schema_ref`;
  - otherwise keep refs per request in execution report and do not set a misleading global artifact ref.

4. `tests/test_phase2_request_plan_builder.py`

Add:

- `test_extraction_schema_ref_is_preserved_in_request_plan`
  - input target has `extraction_schema_ref: schemas/tallow/examples/product-listing.extraction.schema.json`;
  - output plan request retains exactly that ref.

5. `tests/test_phase2_request_plan_runner.py`

Add fail-closed runtime tests:

- `test_extraction_schema_ref_fails_closed_until_producer_exists`
  - start loopback server;
  - create request plan with a GET request containing a valid `extraction_schema_ref`;
  - run `scripts/run_tallow_request_plan.py` without dry-run;
  - expect exit code `2`;
  - assert loopback server received zero requests;
  - assert report has `passed == false`, `summary.executed == 0`, and an unsupported reason code `extraction_schema_not_consumed`.

- `test_missing_extraction_schema_ref_fails_closed_before_requests`
  - request uses a missing ref;
  - expect exit code `2`;
  - assert zero network requests;
  - assert unsupported reason code `invalid_extraction_schema_ref` or `missing_extraction_schema_ref`.

6. `docs/operations/tallow-request-plan-runner.md` and `docs/qa/row-validation.md`

Document the new boundary:

- request execution rows are not extraction rows;
- `extraction_schema_ref` is a fail-closed declaration until a producer emits `extracted_rows.jsonl` plus validation/quarantine artifacts;
- no run with declared extraction schema may pass unless extraction is validated or explicitly refused before network.

Docs are not required for the implementation test to pass, but they should be updated in the same implementation PR to avoid status drift.

## Optional next slice after fail-closed handoff

After the fail-closed gate lands, the smallest positive producer slice can be limited to JSON responses only:

- add `scripts/validate_tallow_extracted_rows.py` or an internal runner function;
- support only `selector.kind == json_path` for JSON response bodies;
- produce:
  - `extracted_rows.jsonl`;
  - `extraction_validation_report.json`;
  - `quarantine/<target_id>.jsonl` when rows fail required fields/confidence/null-reason rules;
- artifact-manifest files:
  - `extracted_rows.jsonl` as `normalized_rows`;
  - validation report as `metrics`;
  - quarantine as `quarantine`;
- fail closed for unsupported selector kinds (`css`, `xpath`, `ld_json`, etc.) until the browser/Rust extractor is wired.

Do not use this optional positive producer as the first closure slice unless time allows. The fail-closed ref gate is smaller and directly prevents false Phase 2 completion claims.

## Acceptance criteria for the minimum slice

BLK-009 minimum closure can be claimed only when all of the following are true:

1. `validate_tallow_contracts.py --validate-extraction-refs` fails on missing/invalid extraction schema refs and passes on `configs/tallow/targets.v2.example.json`.
2. Request-plan builder tests prove `extraction_schema_ref` is preserved.
3. Request-plan runner refuses any request with `extraction_schema_ref` before network execution until an extraction-row producer is available.
4. Runner report contains explicit extraction gate failure details, not only generic unsupported semantics.
5. Existing request-plan runtime tests still pass for plans without extraction schema refs.
6. Artifact/report output cannot imply BLK-009 extracted rows were produced when only request execution rows exist.

Suggested gate commands after implementation:

```text
python3 scripts/validate_tallow_contracts.py \
  --validate-extraction-refs \
  --target-manifest configs/tallow/targets.v2.example.json \
  --report-path artifacts/phase2/contract_validation_report.json

python3 -B -m unittest \
  tests.test_phase2_request_plan_builder \
  tests.test_phase2_request_plan_runner \
  -v
```

Expected new proof points:

- valid target manifest with repo-relative extraction schema refs passes contract validation;
- missing extraction schema ref fails contract validation;
- valid extraction schema ref in a runtime plan fails closed with exit code `2` and zero network requests until extraction row production is implemented.

## Non-goals for the minimum slice

Do not include these in the minimum Phase 2 closure slice:

- full Rust `SmartExtractor` migration to load external schema docs;
- browser DOM/CSS/XPath extraction;
- LLM schema generation or self-healing;
- full JSON Schema draft 2020-12 validation dependency unless already available through a repo-approved tool;
- migration of legacy PowerShell row validators to extracted-row mode;
- changing `full-run.schema.json` into an extracted-row schema.

Those are legitimate later BLK-009/Phase 5 tasks, but they are not needed to close the immediate Phase 2 silent-success hole.

## Final recommendation

Implement the fail-closed extraction schema handoff in the Linux-native request-plan runner and validator first. This is the smallest safe closure slice because it uses the current BLK-008 request-plan path, requires no live browser, requires no PowerShell, avoids schema/producer overreach, and guarantees that `extraction_schema_ref` cannot be ignored while a run reports success.
