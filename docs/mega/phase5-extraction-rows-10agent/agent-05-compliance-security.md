# Agent 05 — Compliance / Security / Privacy Audit

## Summary

Phase 5 is scoped correctly as a **local/mock schema-defined extraction-row** proof. I did not perform live external scraping/crawling, access production datasets, inspect secrets/vault configuration, deploy, use paid APIs, or run destructive operations.

Verdict: the current Phase 5 row path has useful compliance-safety building blocks — `mode=local_mock`, explicit `non_claims`, field-level null reasons, confidence/quarantine signals, no raw HTML in the checked fixture artifacts, and a local validator. It is **not** a production privacy/compliance contract. BLK-009 remains open for production extraction-contract status, and any status/docs wording must avoid claims of live crawling readiness, external dataset validation, or production compliance enforcement.

## Audit Findings

### 1. Scope/non-claim controls are strong for local/mock Phase 5

- `schemas/tallow/extraction-row.schema.json` only allows `mode: "local_mock"` and requires `non_claims.live_scraping=false`, `external_dataset=false`, and `production_ready=false`.
- `schemas/tallow/extraction-row-validation-report.schema.json` requires the same report-level non-claims.
- `scripts/validate_extraction_rows.py` hard-fails rows whose `mode` is not `local_mock` or whose non-claims are not all false.
- `docs/mega/phase5-extraction-rows-10agent/README.md` and `docs/qa/row-validation.md` explicitly say production crawling remains later and that Phase 5 must not claim live website extraction, external production datasets, vault-backed auth, production compliance, benchmark readiness, or Windows support.

### 2. Current local fixture artifacts are relatively minimized

Checked artifacts under `artifacts/phase5/extraction_rows/`:

- `local_mock_product_rows.jsonl`: 2 rows, 1 accepted and 1 quarantined.
- `local_mock_quarantine.jsonl`: 1 quarantined row.
- `validation_report.json`: `passed=true`, `rows_total=2`, `rows_valid=1`, `rows_quarantined=1`, `hard_error_count=0`.
- `artifact_manifest.json`: declares `method=LOCAL_MOCK`, `response.body_capture=none`, `headers_redacted=true`, retention of 30 days, and redaction status `not_required` because no PII is expected.

The fixture row/quarantine files did **not** contain raw `<script>` HTML, cookie/auth/password/secret/token-looking strings in the checked text, screenshots, HAR, headers, cookies, or response bodies. This is acceptable for the current local/mock proof.

### 3. Sensitive-data risks remain in the schema shape before production use

The schemas and validator do not yet enforce production-grade PII/security policy:

- `extraction-schema.schema.json` permits field types `email` and `phone`, but extraction rows do not require a field-level PII classification, legal/purpose linkage, approval reference, retention class, or redaction decision.
- `policy_redacted` exists as a null reason, but there is no enforcement that sensitive fields are redacted, blocked, or approval-bound.
- `source_url` is only a string/minLength in the row schema; it can carry query-string identifiers or PII and is not constrained to loopback/local mock by schema. The current fixture uses `https://mock.local/products/granola`, which is mock-labeled, but future validators should reject non-local/live URLs for Phase 5 or require an explicit mock URL allowlist.
- `row_id`, `run_id`, `target_id`, selectors, and `source_evidence` can leak tenant/customer/source details if derived from production identifiers.
- `fields.*.value` is arbitrary normalized content; quarantine currently stores the full normalized row, including values. That is fine for the current no-PII mock product fixture, but unsafe as a default for real pages.
- `source_evidence` is bounded to 256 chars in the row schema, but is still arbitrary text. It must remain method/provenance metadata or hashes, not raw source snippets.

### 4. Null reason and quarantine semantics are sound for data quality, not compliance approval

Observed semantics:

- Allowed null reasons: `missing`, `not_applicable`, `blocked`, `parse_failed`, `policy_redacted`, `unknown`.
- Validator requires null fields to carry a null reason and rejects non-null values with a null reason.
- Required nulls increment `quality.required_null_count`; validator checks that count.
- Rows are quarantined when required-null count exceeds `max_null_required_fields` or row confidence is below schema `min_row_confidence`.
- Quarantined rows must appear in the quarantine file; accepted rows must not.
- `--fail-on-invalid` intentionally returns non-zero when quarantined/invalid rows are present.

Important limit: quarantine here is a **data-quality state**, not a legal/compliance approval. A row with `status=accepted` only means it passed the local/mock extraction-row quality gate; it must not be interpreted as production-safe, privacy-cleared, legally approved, or crawl-authorized.

One implementation nuance: `schemas/tallow/examples/product-listing.extraction.schema.json` defines both `min_row_confidence` and `quarantine_below_confidence`, but the current validator uses `min_row_confidence` for the low-confidence quarantine decision. That is acceptable for the local proof, but production docs should clarify threshold semantics before wider use.

### 5. Source evidence and snippets need stricter redaction defaults

- Row schema `fields.*.source_evidence` is bounded and the current code emits safe labels such as `method:json_ld` and `source_url`.
- `smart_extract.rs` explicitly says Phase 5 row extraction consumes an in-memory HTML string, attaches local/mock provenance, and emits no raw HTML snippets.
- However, `extraction-schema.schema.json` supports field-level `source_evidence` and the example product schema sets `quarantine.include_source_snippet: true`.

Required Phase 5 boundary: source evidence should default to method/selector IDs, hashes, byte counts, and schema references. Raw snippets, raw JSON-LD blocks, raw HTML, raw response bodies, screenshots, HAR, cookies, headers, and GraphQL bodies must stay disabled unless a future human-gated debug mode is approved and redacted.

### 6. Provenance is useful but not yet production-audit complete

Current row provenance includes:

- `row_id`, `run_id`, `target_id`, `source_url`, `extraction_schema_id`, `extraction_schema_version`, `entity`, `row_index`, `extracted_at_utc`.
- Field-level `selector_kind`, `selector`, `degraded`, `source_evidence`, confidence, and null reason.
- Row-level confidence, selector health, drift flag, and quarantine reasons.
- Artifact manifest file hashes and retention metadata.

Missing before production compliance claims:

- Target manifest hash/id and policy decision reference on every row/report.
- Source authority, purpose, legal basis, robots/allowlist decision, and rate-limit decision linkage.
- PII classification and redaction decision per field/row.
- Validator version/hash and extraction code version/hash.
- Retention class per artifact type, not just a manifest-level retention block.
- Explicit live/mock network scope verification; schema-level `mode=local_mock` is necessary but not sufficient for future live execution.

### 7. Docs/status wording should avoid overclaiming

Acceptable wording:

- “local/mock schema-defined extraction-row proof”
- “data-quality gate for local/mock rows”
- “quarantine semantics for missing required fields/low confidence”
- “no live scraping, no external datasets, no production readiness claim”

Avoid wording that implies:

- production compliance certification, GDPR/CCPA/SOC2/HIPAA/PCI readiness, or legal-basis approval;
- live website extraction/crawling readiness;
- external production dataset validation;
- vault-backed auth or credentialed browser support;
- browser fallback/CDP/screenshot/HAR readiness;
- production scraper readiness or benchmark readiness;
- BLK-009 closure.

Specific docs caveat: `docs/qa/launcher-integration-tests.md` documents a “Live tiny run” mode outside this Phase 5 boundary. Phase 5 status/docs should not inherit or invoke that mode.

## Required Safeguards Before Moving Beyond Local/Mock

1. Keep Phase 5 validators fail-closed for non-`local_mock` rows and non-false non-claims.
2. Add schema/validator checks for URL/query redaction or local/mock URL allowlisting.
3. Add field-level PII classification and redaction policy before allowing `email`, `phone`, free-text, or other likely personal-data fields.
4. Treat `policy_redacted` as a redaction outcome requiring a policy reference, not just another null label.
5. Keep quarantine minimized: validation errors, row id, field names, null reasons, confidence, hashes, and redacted values only.
6. Do not store raw HTML/body/JSON-LD/HAR/screenshots/headers/cookies by default.
7. Require target policy linkage for any future non-mock row: source authority, purpose, legal basis, robots mode, allowlist/rate-limit decision, retention, and approval reference where needed.
8. Keep `--fail-on-invalid` in CI-style gates when the intent is to reject any quarantined rows.

## Human Gates / Explicit Non-claims

Human approval remains required for:

- live external scraping/crawling;
- external or production datasets;
- real secrets, vault-backed auth, cookies, or credentialed sessions;
- live browser fallback, CDP snapshots, screenshots, HAR, or AI/vision fallback;
- raw source/body/snippet retention outside local/mock fixtures;
- production compliance/legal choices, DPIA/DSAR workflows, retention-policy approval, or public compliance claims;
- production performance/benchmark claims;
- Windows support.

This audit does **not** certify GDPR/CCPA/SOC2/HIPAA/PCI compliance, does **not** prove production-safe PII handling, does **not** approve raw content retention, and does **not** close BLK-009.

## Commands and Outputs Recorded

No live/external scraping, production dataset access, secrets/vault access, deploys, destructive operations, paid APIs, or Windows commands were run.

### 1. Scoped inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
from glob import glob
root=Path('/mnt/Personal/Nixe')
checks={
 'schemas/tallow/**': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'schemas/tallow/**/*'), recursive=True) if Path(p).is_file()),
 'selected_browser_sources': [p for p in ['src/browser/smart_extract.rs','src/browser/structured_data.rs','src/browser/selector_chain.rs','src/browser/schema_drift.rs'] if (root/p).is_file()],
 'scripts/validate_*rows*.py': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'scripts/validate_*rows*.py'))),
 'scripts/validate_*schema*.py': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'scripts/validate_*schema*.py'))),
 'tests/*extraction*': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'tests/**/*extraction*'), recursive=True) if Path(p).is_file()),
 'tests/*schema*': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'tests/**/*schema*'), recursive=True) if Path(p).is_file()),
 'artifacts/phase5/**': sorted(str(Path(p).relative_to(root)) for p in glob(str(root/'artifacts/phase5/**/*'), recursive=True) if Path(p).is_file()),
}
for k,v in checks.items():
    print(f'{k}: {len(v)}')
    for item in v[:20]: print(f'  - {item}')
    if len(v)>20: print(f'  ... {len(v)-20} more')
PY
```

Output:

```text
schemas/tallow/**: 11
  - schemas/tallow/artifact-manifest.schema.json
  - schemas/tallow/capability-status.schema.json
  - schemas/tallow/contract-index.json
  - schemas/tallow/error-taxonomy.schema.json
  - schemas/tallow/error-taxonomy.v1.json
  - schemas/tallow/examples/product-listing.extraction.schema.json
  - schemas/tallow/extraction-row-validation-report.schema.json
  - schemas/tallow/extraction-row.schema.json
  - schemas/tallow/extraction-schema.schema.json
  - schemas/tallow/full-run.schema.json
  - schemas/tallow/target-manifest-v2.schema.json
selected_browser_sources: 4
  - src/browser/smart_extract.rs
  - src/browser/structured_data.rs
  - src/browser/selector_chain.rs
  - src/browser/schema_drift.rs
scripts/validate_*rows*.py: 1
  - scripts/validate_extraction_rows.py
scripts/validate_*schema*.py: 0
tests/*extraction*: 3
  - tests/__pycache__/test_phase5_extraction_rows.cpython-311.pyc
  - tests/extraction_rows.rs
  - tests/test_phase5_extraction_rows.py
tests/*schema*: 0
artifacts/phase5/**: 5
  - artifacts/phase5/extraction_rows/artifact_manifest.json
  - artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl
  - artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl
  - artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json
  - artifacts/phase5/extraction_rows/validation_report.json
```

### 2. Contract and artifact safety summary

Command:

```bash
python3 - <<'PY'
import json, re
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'schemas/tallow/extraction-row.schema.json',
 'schemas/tallow/extraction-row-validation-report.schema.json',
 'schemas/tallow/extraction-schema.schema.json',
 'schemas/tallow/examples/product-listing.extraction.schema.json',
 'schemas/tallow/target-manifest-v2.schema.json',
 'artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl',
 'artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl',
 'artifacts/phase5/extraction_rows/validation_report.json',
 'artifacts/phase5/extraction_rows/artifact_manifest.json',
]
for rel in paths:
    p=root/rel
    print(f'== {rel} ==')
    if rel.endswith('.jsonl'):
        lines=[json.loads(x) for x in p.read_text().splitlines() if x.strip()]
        print(f'jsonl_rows={len(lines)} statuses={sorted({row.get("status") for row in lines})}')
        print(f'modes={sorted({row.get("mode") for row in lines})} non_claims={sorted({tuple(sorted(row.get("non_claims",{}).items())) for row in lines})}')
        text=p.read_text()
        print(f'contains_raw_html_script={"<script" in text.lower()} contains_cookie_header={bool(re.search(r"(?i)(cookie|authorization|bearer|password|secret|token)", text))}')
        print(f'source_urls={sorted({row.get("source_url") for row in lines})}')
    else:
        data=json.loads(p.read_text())
        if rel.endswith('extraction-row.schema.json'):
            print('mode_enum=' + ','.join(data['properties']['mode']['enum']))
            print('status_enum=' + ','.join(data['properties']['status']['enum']))
            print('cell_null_reasons=' + ','.join(str(x) for x in data['$defs']['field_cell']['properties']['null_reason']['enum']))
            print('non_claims_consts=' + ','.join(f'{k}={v["const"]}' for k,v in data['$defs']['non_claims']['properties'].items()))
        elif rel.endswith('extraction-row-validation-report.schema.json'):
            print('report_non_claims_required=' + ','.join(data['properties']['non_claims']['required']))
        elif rel.endswith('extraction-schema.schema.json'):
            print('field_types=' + ','.join(data['$defs']['fieldType']['enum']))
            print('field_null_reasons=' + ','.join(data['$defs']['field']['properties']['null_reasons']['items']['enum']))
            print('quarantine_keys=' + ','.join(data['$defs']['quarantine']['properties'].keys()))
        elif rel.endswith('product-listing.extraction.schema.json'):
            print('quarantine=' + json.dumps(data.get('quarantine'), sort_keys=True))
            print('quality=' + json.dumps(data.get('quality'), sort_keys=True))
        elif rel.endswith('target-manifest-v2.schema.json'):
            comp=data['$defs']['compliance']; art=data['$defs']['artifactPolicy']['properties']
            print('compliance_required=' + ','.join(comp['required']))
            print('pii_policy_enum=' + ','.join(comp['properties']['pii_policy']['enum']))
            print('artifact_capture_body_enum=' + ','.join(art['capture_body']['enum']))
            print('screenshot_enum=' + ','.join(art['screenshots']['enum']))
            print('har_enum=' + ','.join(art['har']['enum']))
        elif rel.endswith('validation_report.json'):
            print(f"passed={data['passed']} rows_total={data['rows_total']} rows_valid={data['rows_valid']} rows_quarantined={data['rows_quarantined']} hard_error_count={data['hard_error_count']}")
            print('error_counts=' + json.dumps(data['error_counts'], sort_keys=True))
            print('non_claims=' + json.dumps(data['non_claims'], sort_keys=True))
        elif rel.endswith('artifact_manifest.json'):
            print('request=' + json.dumps(data['request'], sort_keys=True))
            print('response=' + json.dumps(data['response'], sort_keys=True))
            print('redaction=' + json.dumps(data['redaction'], sort_keys=True))
            print('retention=' + json.dumps(data['retention'], sort_keys=True))
PY
```

Output:

```text
== schemas/tallow/extraction-row.schema.json ==
mode_enum=local_mock
status_enum=accepted,quarantined
cell_null_reasons=missing,not_applicable,blocked,parse_failed,policy_redacted,unknown,None
non_claims_consts=live_scraping=False,external_dataset=False,production_ready=False
== schemas/tallow/extraction-row-validation-report.schema.json ==
report_non_claims_required=live_scraping,external_dataset,production_ready
== schemas/tallow/extraction-schema.schema.json ==
field_types=string,number,integer,boolean,url,email,phone,date,datetime,money,array,object
field_null_reasons=missing,not_applicable,blocked,parse_failed,policy_redacted,unknown
quarantine_keys=enabled,path_template,include_source_snippet
== schemas/tallow/examples/product-listing.extraction.schema.json ==
quarantine={"enabled": true, "include_source_snippet": true, "path_template": "artifacts/quarantine/{run_id}/{target_id}.jsonl"}
quality={"max_null_required_fields": 0, "min_row_confidence": 0.75, "quarantine_below_confidence": 0.55}
== schemas/tallow/target-manifest-v2.schema.json ==
compliance_required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
pii_policy_enum=no_pii_expected,redact,allow_with_approval,block
artifact_capture_body_enum=none,redacted,full
screenshot_enum=never,on_fallback_failure,always
har_enum=never,on_fallback_failure,always
== artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl ==
jsonl_rows=2 statuses=['accepted', 'quarantined']
modes=['local_mock'] non_claims=[(('external_dataset', False), ('live_scraping', False), ('production_ready', False))]
contains_raw_html_script=False contains_cookie_header=False
source_urls=['https://mock.local/products/granola']
== artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl ==
jsonl_rows=1 statuses=['quarantined']
modes=['local_mock'] non_claims=[(('external_dataset', False), ('live_scraping', False), ('production_ready', False))]
contains_raw_html_script=False contains_cookie_header=False
source_urls=['https://mock.local/products/granola']
== artifacts/phase5/extraction_rows/validation_report.json ==
passed=True rows_total=2 rows_valid=1 rows_quarantined=1 hard_error_count=0
error_counts={"required_field_null": 1, "row_confidence_below_min": 1}
non_claims={"external_dataset": false, "live_scraping": false, "production_ready": false}
== artifacts/phase5/extraction_rows/artifact_manifest.json ==
request={"body_redacted": true, "headers_redacted": true, "method": "LOCAL_MOCK", "target_id": "local-mock-product", "url": "https://mock.local/products/granola"}
response={"body_capture": "none", "error_kind": "none", "headers_redacted": true, "status": 0}
redaction={"notes": "Local/mock fixture rows contain normalized fields only; raw HTML is not persisted in artifacts.", "pii_policy": "no_pii_expected", "status": "not_required"}
retention={"delete_after_utc": "2026-07-13T03:13:31.288888+00:00", "retention_days": 30}
```

### 3. Validator behavior, including fail-on-invalid

Command:

```bash
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5_agent05_validation_report.json && \
python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/phase5_agent05_validation_report.fail_on_invalid.json \
  --fail-on-invalid; code=$?; echo fail_on_invalid_exit=$code; exit 0
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
fail_on_invalid_exit=1
```

### 4. Local/mock Python tests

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
Ran 4 tests in 0.754s

OK
```
