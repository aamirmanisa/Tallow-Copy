# Agent 08 — Integration Design / Smallest Closure Slice

Phase: `phase5-extraction-rows` — Schema-defined extraction rows and data-quality gates  
Role: `integration-design-smallest-closure-slice`  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; this pass wrote only this assigned report file.

## Executive summary

The smallest truthful closure slice for BLK-009 is **local/mock schema-defined extraction rows only**:

1. A versioned row contract exists: `schemas/tallow/extraction-row.schema.json` (`tallow.extraction_row.v1`).
2. A versioned validation-report contract exists: `schemas/tallow/extraction-row-validation-report.schema.json` (`tallow.extraction_row_validation_report.v1`).
3. Both are indexed in `schemas/tallow/contract-index.json` and the contract validator sees them.
4. A local/mock Rust row adapter exists in `src/browser/smart_extract.rs` for product-listing HTML fixtures.
5. A stdlib Python row validator exists: `scripts/validate_extraction_rows.py`.
6. Focused Python and Rust tests exist: `tests/test_phase5_extraction_rows.py` and `tests/extraction_rows.rs`.
7. Local/mock artifacts exist under `artifacts/phase5/extraction_rows/`, including accepted rows, quarantined rows, validation reports, and a Phase-2-compatible `tallow.artifact_manifest.v1` manifest.

Recommended serial-integration decision: **do not broaden the slice**. Freeze the current local/mock row path, run final gates, fix only issues those gates reveal, then let final QA decide whether BLK-009 can be marked closed only for the local/mock schema-row path. Production/live extraction remains deferred.

## Current inspected closure surface

### Contracts

Present and relevant:

- `schemas/tallow/extraction-schema.schema.json`
- `schemas/tallow/examples/product-listing.extraction.schema.json`
- `schemas/tallow/extraction-row.schema.json`
- `schemas/tallow/extraction-row-validation-report.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/contract-index.json`

The row schema requires: row identity, run/target/source metadata, `mode=local_mock`, `status=accepted|quarantined`, `row_confidence`, per-field cells, row quality, and explicit non-claims for live scraping/external datasets/production readiness.

### Runtime and validator

- `src/browser/smart_extract.rs` now contains `RowExtractionOptions`, `ExtractionRowStatus`, `ExtractionRowField`, `ExtractionRowQuality`, `ExtractionRowNonClaims`, `ExtractionRow`, and `SmartExtractor::extract_product_listing_row_from_html`.
- The Rust adapter consumes only in-memory HTML and uses existing local extraction helpers; it does not perform live I/O, browser fallback, screenshots, HAR capture, secret resolution, or production dataset access.
- `scripts/validate_extraction_rows.py` is stdlib-only and validates rows against the extraction schema semantics: schema id/version/entity, mode, non-claims, per-field required keys, confidence ranges, allowed null reasons, selector kinds, field types, required-null counts, confidence thresholds, accepted/quarantined separation, and quarantine membership.

### Tests

- `tests/test_phase5_extraction_rows.py` covers contract indexing, valid local/mock row acceptance, missing required field quarantine under `--fail-on-invalid`, and malformed field confidence fail-closed behavior.
- `tests/extraction_rows.rs` covers Rust local/mock row production, required-name quarantine, and an artifact-writing smoke test. In this report-only pass I ran only the two non-artifact-writing Rust test filters to avoid modifying artifact files.

### Artifacts

Existing generated paths:

- `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`
- `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`
- `artifacts/phase5/extraction_rows/validation_report.json`
- `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`
- `artifacts/phase5/extraction_rows/artifact_manifest.json`

The artifact manifest is `tallow.artifact_manifest.v1`, contains hashes/sizes for the row, quarantine, and report files, and records `phase5_non_claims.live_scraping=false`, `external_dataset=false`, `production_ready=false`.

## Smallest serial integration design

### Closure claim to target

Use this exact scope:

> Phase 5 closes BLK-009 for the local/mock schema-defined extraction-row path only: local fixtures can produce normalized extraction rows, accepted/quarantined rows are validated against row/data-quality invariants, quarantine behavior is reported, and artifacts are inventoried with non-claims. This does not claim live scraping, external production datasets, production extraction readiness, deployment, secrets/vault integration, benchmark readiness, or Windows support.

### What to keep unchanged

For the smallest truthful closure, do **not** add more runtime breadth unless a gate fails:

- Do not add live scraping or external target fetches.
- Do not wire browser/CDP/screenshot/HAR fallback.
- Do not consume production datasets.
- Do not add paid APIs or secret/vault paths.
- Do not rewrite `structured_data.rs`, `selector_chain.rs`, or `schema_drift.rs` unless focused tests reveal a required local/mock bug.
- Do not make `extraction_schema_ref` a general live request-plan feature in this phase.

### Code/schema/docs/artifacts to add or adjust

Current smallest closure appears materially present. Remaining serial-integration work should be limited to:

1. **Gate-driven fixes only**
   - If final gates fail, fix only the failing contract/validator/test/artifact issue inside allowed scope.
   - Prefer `scripts/validate_extraction_rows.py`, `tests/test_phase5_extraction_rows.py`, or `tests/extraction_rows.rs` fixes before touching broader browser internals.

2. **Status/docs after QA only**
   - `docs/qa/row-validation.md`: split legacy fetch/probe row validation from Phase 5 extraction-row validation.
   - `docs/qa/output-schema-validation.md`: clarify that old output-schema validation is not the extraction-row gate.
   - `docs/operations/tallow-contract-validation.md`: mention the new extraction-row and validation-report contracts if contract validation remains green.
   - `docs/operations/tallow-request-plan-runner.md`: keep unsupported live/external extraction fail-closed; document any local/mock-only extraction-row path only if final integration wires it into the runner.
   - `docs/mega/tallow-1000x-blocker-register.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-phase-execution-log.md`, `.hermes/project-memory.md`: update only after final QA, with local/mock-only wording.

3. **Artifact regeneration only under an explicit integration step**
   - If artifacts are regenerated, do so under `artifacts/phase5/extraction_rows/` or a timestamped Phase 5 run directory.
   - Recompute manifest sizes/hashes after every regeneration.
   - Avoid deleting artifact directories unless the integration owner confirms they contain generated Phase 5 artifacts only.

## Exact TDD / serial steps

If this slice had to be recreated from scratch, use this red/green sequence. Since much of it now exists, final integration can treat the existing files as the green implementation and re-run the gates.

1. **Red: row contracts required**
   - Test: require `schemas/tallow/extraction-row.schema.json` and `schemas/tallow/extraction-row-validation-report.schema.json` to exist and be indexed.
   - Command: `python3 -B -m unittest tests.test_phase5_extraction_rows -v`.

2. **Green: row/report schemas and contract index**
   - Add row and validation-report schemas.
   - Add `extraction_row` and `extraction_row_validation_report` to `contract-index.json`.
   - Gate: `python3 scripts/validate_tallow_contracts.py --report-path /tmp/contract-validation.json`.

3. **Red: validator rejects malformed rows**
   - Add a malformed row fixture missing a field confidence or null reason.
   - Expect non-zero validator exit and `field_confidence_missing` / equivalent error.

4. **Green: stdlib row validator**
   - Implement `scripts/validate_extraction_rows.py` with local/mock-only non-claims, field-level checks, threshold checks, and quarantine membership checks.
   - Gate: `python3 -B -m unittest tests.test_phase5_extraction_rows -v`.

5. **Red: runtime producer missing**
   - Add `tests/extraction_rows.rs` for an accepted JSON-LD local row and a missing-required-name quarantined row.
   - Run focused Rust tests.

6. **Green: minimal Rust adapter**
   - Add only a local/mock product-listing row adapter in `src/browser/smart_extract.rs`.
   - Keep row evidence minimized; no raw HTML snippets.
   - Keep non-claims embedded in each row.

7. **Artifact generation**
   - Produce one accepted row and one quarantined row.
   - Validate once without `--fail-on-invalid` to prove the mixed accepted/quarantined file is structurally valid.
   - Validate once with `--fail-on-invalid` to prove the quality gate exits non-zero when quarantine is present.
   - Generate `artifact_manifest.json` with size/SHA-256 and non-claims.

8. **Final QA gates**
   - Run the focused commands below plus baseline required gates.
   - Only then update shared status docs.

## Final gate recommendation

Minimum gates before final QA acceptance:

```bash
cargo check
python3 scripts/validate_tallow_contracts.py --report-path /tmp/phase5-contract-validation.json
python3 -B -m unittest tests.test_phase5_extraction_rows -v
cargo test --test extraction_rows -- --nocapture
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5-validation-report.json
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5-validation-report.fail_on_invalid.json \
  --fail-on-invalid
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected results:

- Contract validation passes with zero violations.
- Python unit tests pass.
- Rust extraction-row tests pass.
- Validator without `--fail-on-invalid` passes for the mixed local/mock file: one accepted row and one quarantined row are both validly represented.
- Validator with `--fail-on-invalid` exits `1` and writes a report with `passed=false`, proving the quarantine quality gate is active.
- Artifact manifest hash/size verification passes.
- Phase 1 smoke ladder remains green.

## Rollback and dirty-worktree cautions

- The worktree is heavily dirty, including many unrelated paths. Do **not** use broad reset/checkout/clean commands.
- `src/browser/schema_drift.rs`, `src/browser/selector_chain.rs`, `src/browser/smart_extract.rs`, and `src/browser/structured_data.rs` are already modified; inspect diffs before touching them.
- Many Phase 5 files are untracked in this checkout. Treat them as current project state, not disposable scratch.
- Avoid destructive artifact cleanup. If a clean artifact run is required, prefer a timestamped directory; otherwise ask the integration owner before deleting `artifacts/phase5/extraction_rows/`.
- The Rust test `writes_phase5_local_mock_artifacts_without_live_io` writes artifact files. Run it only during integration/artifact regeneration, not during report-only audits.
- Cargo may rebuild and update `target/`; that is not a source-scope change, but report-only agents should avoid artifact-writing tests unless explicitly needed.

## Non-claims

This Phase 5 slice does not claim:

- live website scraping or crawling;
- external production datasets;
- production extractor readiness;
- request-plan `extraction_schema_ref` support for live/external targets;
- browser fallback, CDP live DOM extraction, screenshots, or HAR capture;
- vault-backed auth or real secret handling;
- production compliance/privacy certification;
- benchmark/performance readiness;
- deployment/release readiness;
- Windows support.

## Commands run in this pass

### 1. Scoped dirty-worktree check

Command:

```bash
git status --short -- schemas/tallow src/browser/smart_extract.rs src/browser/structured_data.rs src/browser/selector_chain.rs src/browser/schema_drift.rs scripts/validate_extraction_rows.py scripts/validate_tallow_contracts.py tests/extraction_rows.rs tests/test_phase5_extraction_rows.py docs/qa docs/operations docs/mega/phase5-extraction-rows-10agent artifacts/phase5 .hermes/project-memory.md
```

Output:

```text
 M src/browser/schema_drift.rs
 M src/browser/selector_chain.rs
 M src/browser/smart_extract.rs
 M src/browser/structured_data.rs
?? .hermes/project-memory.md
?? docs/mega/phase5-extraction-rows-10agent/
?? docs/operations/
?? docs/qa/
?? schemas/tallow/
?? scripts/validate_extraction_rows.py
?? scripts/validate_tallow_contracts.py
?? tests/extraction_rows.rs
?? tests/test_phase5_extraction_rows.py
```

### 2. Python focused tests

Command:

```bash
python3 -B -m unittest tests.test_phase5_extraction_rows -v
```

Output:

```text
test_malformed_row_missing_confidence_fails_closed ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested ... ok
test_row_contracts_are_indexed ... ok
test_valid_local_mock_rows_pass_and_write_report ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.583s

OK
```

### 3. Validator without `--fail-on-invalid`

Command:

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/agent08-phase5-validation-report.json
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
{'passed': True, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0, 'error_counts': {'required_field_null': 1, 'row_confidence_below_min': 1}}
```

### 4. Validator with `--fail-on-invalid`

Command:

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/agent08-phase5-validation-report.fail_on_invalid.json \
  --fail-on-invalid
```

Output summary:

```text
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
exit_code=1
{'passed': False, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0, 'error_counts': {'required_field_null': 1, 'row_confidence_below_min': 1}}
```

### 5. Rust focused non-artifact-writing tests

Command:

```bash
cargo test --test extraction_rows local_mock_jsonld_product_emits_accepted_schema_row -- --nocapture && \
cargo test --test extraction_rows missing_required_product_name_is_quarantined -- --nocapture
```

Concise output:

```text
running 1 test
test local_mock_jsonld_product_emits_accepted_schema_row ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out

running 1 test
test missing_required_product_name_is_quarantined ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out
```

Cargo emitted existing warning-only diagnostics from unrelated modules; no focused Phase 5 Rust test failed.

### 6. Contract validation

Command:

```bash
python3 scripts/validate_tallow_contracts.py --report-path /tmp/agent08-contract-validation-report.json
```

Output:

```text
contract validation passed
{'passed': True, 'violations_count': 0, 'checked_files_count': 10, 'checked_files': ['schemas/tallow/error-taxonomy.schema.json', 'schemas/tallow/error-taxonomy.v1.json', 'schemas/tallow/extraction-schema.schema.json', 'schemas/tallow/extraction-row.schema.json', 'schemas/tallow/extraction-row-validation-report.schema.json', 'schemas/tallow/target-manifest-v2.schema.json', 'schemas/tallow/artifact-manifest.schema.json', 'schemas/tallow/contract-index.json', 'configs/tallow/targets.v2.example.json', 'schemas/tallow/examples/product-listing.extraction.schema.json']}
```

### 7. Artifact manifest integrity spot-check

Command:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifest=json.loads((root/'artifacts/phase5/extraction_rows/artifact_manifest.json').read_text())
print('schema_version=', manifest.get('schema_version'))
print('non_claims=', manifest.get('phase5_non_claims'))
for item in manifest.get('files', []):
    p=root/item['path']
    data=p.read_bytes()
    ok=(len(data)==item.get('size_bytes') and hashlib.sha256(data).hexdigest()==item.get('sha256'))
    print(f"{item['path']} class={item['artifact_class']} bytes={len(data)} sha256_ok={ok}")
PY
```

Output:

```text
schema_version= tallow.artifact_manifest.v1
non_claims= {'external_dataset': False, 'live_scraping': False, 'production_ready': False}
artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl class=normalized_rows bytes=2770 sha256_ok=True
artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl class=quarantine bytes=1406 sha256_ok=True
artifacts/phase5/extraction_rows/validation_report.json class=metrics bytes=1504 sha256_ok=True
artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json class=metrics bytes=1505 sha256_ok=True
```
