# Agent 06 Docs/Status Consistency Audit — Phase 5 Extraction Rows

Timestamp: 2026-06-13 local run context  
Workspace: `/mnt/Personal/Nixe`  
Scope: report-only docs/status audit for `phase5-extraction-rows`; no live scraping, no external datasets, no secrets, no deploys, no destructive actions, no Windows work. Wrote only this assigned report.

## Executive Summary

Current repo state has moved beyond the early report-only snapshot: Phase 5 local/mock extraction-row artifacts and validator paths now exist.

Confirmed current evidence:

- `schemas/tallow/extraction-row.schema.json` defines `tallow.extraction_row.v1`.
- `schemas/tallow/extraction-row-validation-report.schema.json` defines `tallow.extraction_row_validation_report.v1`.
- `schemas/tallow/contract-index.json` indexes both new Phase 5 schemas.
- `scripts/validate_extraction_rows.py` validates local/mock extraction rows against the product-listing extraction schema and existing quarantine JSONL.
- `tests/test_phase5_extraction_rows.py` passed locally: 4 tests OK.
- `artifacts/phase5/extraction_rows/` contains rows, quarantine, normal validation report, fail-on-invalid validation report, and artifact manifest.
- No `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md` exists yet, so shared status docs should **not** be switched to accepted until final QA passes.

Docs consistency verdict:

- `docs/qa/row-validation.md`, `docs/qa/output-schema-validation.md`, and `docs/operations/tallow-contract-validation.md` are already mostly consistent with the new Phase 5 local/mock row path.
- `docs/operations/tallow-request-plan-runner.md` correctly says request-plan-runner extraction execution is still fail-closed; Phase 5 proves a separate local/mock row adapter/validator path, not request-plan-runner extraction execution.
- Shared status docs and state files remain stale relative to current Phase 5 implementation evidence: blocker register, capability matrix, docs contract map, execution log, system map, project memory, and phase autopilot manifest still describe Phase 5 as pending/open or omit the new row contract.
- Several Phase 5 report-only agent files (`agent-01`, `agent-03`, `agent-04`, `agent-08`, `agent-09`) contain pre-integration observations like “no validator/artifacts/tests exist.” Treat them as historical pre-serial-integration evidence; do not edit them unless a final integration report explicitly supersedes them.

## Current Docs/Status Findings

### Docs already aligned enough for Phase 5 local/mock scope

1. `docs/qa/row-validation.md`
   - Correctly separates old fetch/probe rows from Phase 5 schema-defined extraction rows.
   - Names the row schema, validation report schema, Linux-native validator, local/mock artifacts, verification commands, and non-claims.
   - Good boundary language: Phase 5 does not fetch websites, use external production datasets, launch browsers, resolve secrets, or claim production extraction readiness.

2. `docs/qa/output-schema-validation.md`
   - Correctly says the PowerShell structural validator remains for older `full.json` fetch/probe rows only.
   - Correctly points Phase 5 rows to `schemas/tallow/extraction-row.schema.json` and `scripts/validate_extraction_rows.py`.

3. `docs/operations/tallow-contract-validation.md`
   - Correctly states the Phase 2 contract validator has been extended for Phase 5 extraction-row contracts.
   - Correctly distinguishes contract coherence from the local/mock row validation proof, and avoids production/live claims.

4. `docs/operations/tallow-request-plan-runner.md`
   - Correctly keeps `extraction_schema_ref` unsupported in the request-plan runner.
   - Important nuance: current Phase 5 does **not** make request-plan-runner extraction execution supported. It proves a separate local/mock row adapter/validator path.

5. `docs/operations/troubleshooting.md`
   - Browser fallback wording has already been gated: JS challenge and 403 cases route through later live/human-approved browser-fallback gates instead of recommending default live fallback.

### Shared status docs still stale pending QA

1. `docs/mega/tallow-1000x-blocker-register.md`
   - Current `BLK-009` row still says real extraction row producers are not wired and full-run rows remain fetch/probe rows.
   - After QA PASS, this should be updated to reflect a **Phase 5 local/mock schema-defined extraction-row path accepted / production-live deferred** state, not production closure.

2. `docs/mega/tallow-1000x-capability-matrix.md`
   - Current extraction rows are stale:
     - `Extraction schema contract` still says request-plan runtime refuses `extraction_schema_ref` until producers are wired and does not cite Phase 5 row schemas/artifacts.
     - `Output row validation` still says validation is mostly structural and needs typed coercion/quarantine/quality scoring.
     - `Schema-first extraction and parser registry` still says registry/manifest/row-validation linkage is future work.
   - After QA PASS, update only the extraction/data-quality rows. Do not alter live scraping/browser fallback/compliance/benchmark/Windows rows.

3. `docs/mega/tallow-1000x-docs-contract-map.md`
   - `schemas/tallow/extraction-schema.schema.json` caution still says “Contract-defined only; validators/extractors are not wired yet.”
   - There is no row for `schemas/tallow/extraction-row.schema.json` or `schemas/tallow/extraction-row-validation-report.schema.json`.
   - After QA PASS, add the Phase 5 row schemas as Contract docs and update the extraction-schema caution to distinguish extraction schema from local/mock row-output validation.

4. `docs/mega/tallow-1000x-phase-execution-log.md`
   - Current “Next integration steps” still says to move to `phase5-extraction-rows`.
   - No Phase 5 section records implementation, artifacts, commands, or QA verdict.

5. `docs/mega/tallow-1000x-system-map.md`
   - Still frames schema-first extraction as an upgrade target, not as a locally proven Phase 5 artifact path.
   - After QA PASS, update scraper/data-quality sections to say Phase 5 has a local/mock row schema + validator + artifacts only.

6. `.hermes/project-memory.md`
   - Current handoff still says next pending phase is `phase5-extraction-rows`.
   - After QA PASS, add a compact Phase 5 checkpoint and move the handoff to the next phase.

7. `.hermes/phase-autopilot.yaml`
   - Phase 5 status remains `pending`.
   - Header rule says status docs update only after independent QA passes; keep pending until QA exists and passes.

8. `docs/mega/phase5-extraction-rows-10agent/README.md`
   - Pre-flight evidence is now historical. It lists Phase 5 implementation paths as untracked, but not the final state.
   - No urgent correction needed if a final integration report supersedes it; if updated, label the pre-flight section explicitly as pre-integration.

9. Phase 5 agent reports
   - `agent-01-current-state.md`, `agent-03-runtime-implementation.md`, `agent-04-test-plan.md`, `agent-08-integration-design.md`, and `agent-09-validation-matrix.md` contain pre-implementation statements such as “no validator/tests/artifacts exist.”
   - Do not treat those as current status after serial implementation. A final integration report should explicitly supersede the pre-integration report-only findings.

## Exact Status-Doc Updates Needed After QA PASS

Make these updates only after final independent QA passes for Phase 5.

### 1. `.hermes/phase-autopilot.yaml`

Update the phase entry:

- Change `phase5-extraction-rows` from `status: pending` to `status: accepted`.
- Add `completed_at: <QA timestamp>`.
- Add `acceptance_packet` entries, expected minimum:
  - `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md`
  - `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`
  - `artifacts/phase5/extraction_rows/artifact_manifest.json`
- Add a boundary string such as:
  - `Local/mock schema-defined extraction row contract, validator, quarantine/report artifacts only; no live website extraction, external production datasets, production crawler readiness, vault auth, browser fallback readiness, benchmarks, compliance enforcement, or Windows support.`
- Add Phase 5 to `completed_phases` if this manifest's state model requires accepted phases to be duplicated there.
- Update `last_updated`.

### 2. `.hermes/project-memory.md`

Add a `Phase 5 extraction rows checkpoint` section with:

- schemas:
  - `schemas/tallow/extraction-row.schema.json`
  - `schemas/tallow/extraction-row-validation-report.schema.json`
- validator/test paths:
  - `scripts/validate_extraction_rows.py`
  - `tests/test_phase5_extraction_rows.py`
  - `tests/extraction_rows.rs`
- artifacts:
  - `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`
  - `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`
  - `artifacts/phase5/extraction_rows/validation_report.json`
  - `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`
  - `artifacts/phase5/extraction_rows/artifact_manifest.json`
- QA verdict and exact gate summaries.
- Status boundary:
  - BLK-009 advanced/accepted for the local/mock schema-row slice only.
  - Production/live extraction remains deferred.

Update current handoff from Phase 5 to the next pending phase only after QA PASS.

### 3. `docs/mega/tallow-1000x-phase-execution-log.md`

Add a new section `## Phase 5 — Schema-defined extraction rows and data-quality gates` with:

- timestamp;
- reports/artifacts produced;
- implementation summary:
  - row schema and validation-report schema;
  - contract-index/validator extension;
  - local/mock product-listing row path;
  - quarantine and fail-on-invalid proof;
  - artifact manifest;
- exact gate commands and outputs from final integration/QA;
- final independent QA verdict;
- gate result:
  - Phase 5 accepted only for local/mock schema-defined row production/validation/reporting/quarantine.
  - BLK-009 remains production-live deferred unless the blocker register uses a split status like `Phase 5 Local/Mock Complete / Production Deferred`.

Update `Next integration steps` to point to the next pending phase after Phase 5, not to Phase 5 itself.

### 4. `docs/mega/tallow-1000x-blocker-register.md`

Add a `Phase 5 Status` section after Phase 3 status.

Update `BLK-009` row:

- Evidence should cite:
  - `schemas/tallow/extraction-row.schema.json`
  - `schemas/tallow/extraction-row-validation-report.schema.json`
  - `schemas/tallow/contract-index.json`
  - `scripts/validate_extraction_rows.py`
  - `tests/test_phase5_extraction_rows.py`
  - `tests/extraction_rows.rs`
  - `artifacts/phase5/extraction_rows/artifact_manifest.json`
  - final QA report
- Status should be one of:
  - `Phase 5 Local/Mock Complete / Production Deferred`, or
  - `Local/Mock Schema Rows Accepted / Live Production Open`.
- Do **not** set `Closed` as a production blocker unless live production extraction is later explicitly approved and proved.
- Next action should point to later production/live integration: request-plan-runner extraction execution, approved live policy gates, broader parser registry, production compliance, external proving grounds.

### 5. `docs/mega/tallow-1000x-capability-matrix.md`

Update these rows only:

1. `Extraction schema contract`
   - Status: likely `Implemented for Phase 5 local/mock row contract` or `Partial / local-mock accepted`.
   - Evidence: add Phase 5 row schemas, contract index, validator, tests, artifacts, QA report.
   - Verification: local/mock row schema + report contract validates; do not claim request-plan-runner extraction execution or production readiness.

2. `Output row validation`
   - Status: update from old “mostly structural” to local/mock schema-defined validation implemented.
   - Evidence: `scripts/validate_extraction_rows.py`, `docs/qa/row-validation.md`, Phase 5 reports/artifacts.
   - Verification: normal command exits `0` with `rows_total=2 rows_valid=1 rows_quarantined=1`; `--fail-on-invalid` exits non-zero for quarantined row proof.

3. `Schema-first extraction and parser registry`
   - Status: `Partial / local mock product-listing path`.
   - Evidence: Rust local/mock test path (`tests/extraction_rows.rs`) and Phase 5 artifacts.
   - Upgrade need: broaden parser registry, request-plan integration, live/human-gated production paths, selector-health/drift reporting depth.

Keep browser fallback, compliance, benchmarks, Windows, and live scraping rows unchanged.

### 6. `docs/mega/tallow-1000x-docs-contract-map.md`

Update Contract Docs:

- Change `schemas/tallow/extraction-schema.schema.json` caution from “validators/extractors are not wired yet” to:
  - `Phase 5 local/mock row validation now consumes the product-listing extraction schema; request-plan-runner/live producer integration remains deferred.`
- Add rows for:
  - `schemas/tallow/extraction-row.schema.json` — Contract; normalized local/mock extracted row envelope; caution: local/mock Phase 5 only, not production/live row guarantee.
  - `schemas/tallow/extraction-row-validation-report.schema.json` — Contract; validation report shape; caution: local/mock validator report, not full JSON Schema engine or production compliance proof.
- Update `docs/qa/row-validation.md` helper caution to say it now documents two row validators: old fetch/probe rows and Phase 5 schema-defined local/mock rows.

### 7. `docs/mega/tallow-1000x-system-map.md`

Update:

- Executive baseline / current problem section: note Phase 5 local/mock extraction rows reduce BLK-009 for the scoped row contract, while production/live extraction remains unproven.
- Browser/scraper upgrade target: replace “Turn extraction into schema-first output...” with “Phase 5 proves the first local/mock schema-first output path; broader parser registry/request-plan/live production extraction remains future work.”
- Current integration model: annotate extraction schema registry → row validation/quarantine as local/mock Phase 5 evidence only.

### 8. `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md`

If not already created by the phase lead, create a final integration report that supersedes report-only agent pre-implementation findings. Include:

- serial implementation summary;
- file list;
- exact commands/gates;
- artifacts/hashes or manifest reference;
- non-claims;
- issues fixed after QA if any.

### 9. `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`

Create only after independent QA. It should explicitly verify:

- no live website extraction or external production dataset use;
- row schema and validation report contract paths exist and are indexed;
- local/mock rows/quarantine/report/artifact manifest exist and are internally consistent;
- normal validator command passes;
- fail-on-invalid command fails as intended;
- Python tests pass;
- Rust artifact-producing test either passed during integration or artifacts were byte-verified if re-running would mutate artifacts;
- status docs are updated only after QA PASS.

## Remaining Stale/Gap Risks

- There is no final QA report yet, so shared status should not be accepted yet.
- `docs/mega/tallow-1000x-blocker-register.md` and capability matrix still understate current Phase 5 implementation evidence.
- `docs/mega/tallow-1000x-docs-contract-map.md` has no rows for the new extraction-row schemas.
- `docs/mega/tallow-1000x-phase-execution-log.md` still points to Phase 5 as the next pending phase.
- `.hermes/project-memory.md` and `.hermes/phase-autopilot.yaml` still mark Phase 5 as pending.
- Phase 5's validator requires the quarantine JSONL to already contain quarantined rows for quarantined row IDs. Running it with a new empty quarantine path produces `quarantine_row_missing`; docs should keep showing the existing Phase 5 quarantine artifact for the proof command or clarify that the command validates an existing rows+quarantine pair.
- Do not conflate:
  - old fetch/probe `full.json` rows (`wave`, `url`, `status`, `body`, ...),
  - extraction schemas (`tallow.extraction_schema.v1`), and
  - normalized extraction rows (`tallow.extraction_row.v1`).
- Do not claim request-plan-runner extraction execution. `docs/operations/tallow-request-plan-runner.md` correctly keeps `extraction_schema_ref` fail-closed in that runner.
- Do not claim live browser extraction, live website crawling, external production datasets, vault-backed auth, production compliance enforcement, benchmark readiness, or Windows support from this Phase 5 slice.

## Commands Run and Outputs

### 1. Phase 5 file/artifact inventory

```bash
python3 - <<'PY'
from pathlib import Path
import json
root=Path('/mnt/Personal/Nixe')
checks=[
 'schemas/tallow/extraction-row.schema.json',
 'schemas/tallow/extraction-row-validation-report.schema.json',
 'scripts/validate_extraction_rows.py',
 'tests/test_phase5_extraction_rows.py',
 'tests/extraction_rows.rs',
 'artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl',
 'artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl',
 'artifacts/phase5/extraction_rows/validation_report.json',
 'artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json',
 'artifacts/phase5/extraction_rows/artifact_manifest.json',
 'docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md',
]
for rel in checks:
    p=root/rel
    print(f'{rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else 0}')
report=root/'artifacts/phase5/extraction_rows/validation_report.json'
if report.exists():
    data=json.loads(report.read_text())
    print('validation_report:', {k:data.get(k) for k in ['schema_version','passed','rows_total','rows_valid','rows_quarantined','hard_error_count']})
fail=root/'artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json'
if fail.exists():
    data=json.loads(fail.read_text())
    print('fail_on_invalid_report:', {k:data.get(k) for k in ['passed','rows_total','rows_valid','rows_quarantined','hard_error_count']})
PY
```

Output:

```text
schemas/tallow/extraction-row.schema.json: exists=True size=3867
schemas/tallow/extraction-row-validation-report.schema.json: exists=True size=2877
scripts/validate_extraction_rows.py: exists=True size=19765
tests/test_phase5_extraction_rows.py: exists=True size=9933
tests/extraction_rows.rs: exists=True size=4930
artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl: exists=True size=2770
artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl: exists=True size=1406
artifacts/phase5/extraction_rows/validation_report.json: exists=True size=1504
artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json: exists=True size=1505
artifacts/phase5/extraction_rows/artifact_manifest.json: exists=True size=2634
docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md: exists=False size=0
validation_report: {'schema_version': 'tallow.extraction_row_validation_report.v1', 'passed': True, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0}
fail_on_invalid_report: {'passed': False, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0}
```

### 2. Phase 5 validator proof using existing quarantine artifact, report written to `/tmp`

```bash
set +e
PYTHONDONTWRITEBYTECODE=1 python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/agent06_phase5_validation_report.repo_quarantine.json
code1=$?
PYTHONDONTWRITEBYTECODE=1 python3 scripts/validate_extraction_rows.py \
  --schema schemas/tallow/examples/product-listing.extraction.schema.json \
  --row-schema schemas/tallow/extraction-row.schema.json \
  --rows artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl \
  --quarantine-path artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl \
  --report-path /tmp/agent06_phase5_validation_report.repo_quarantine.fail_on_invalid.json \
  --fail-on-invalid
code2=$?
python3 - <<'PY'
import json
for path in ['/tmp/agent06_phase5_validation_report.repo_quarantine.json','/tmp/agent06_phase5_validation_report.repo_quarantine.fail_on_invalid.json']:
    data=json.load(open(path, encoding='utf-8'))
    print(path, {k:data.get(k) for k in ['passed','rows_total','rows_valid','rows_quarantined','hard_error_count']}, 'errors=', data.get('error_counts'))
PY
printf 'exit_codes: normal=%s fail_on_invalid=%s\n' "$code1" "$code2"
```

Output:

```text
extraction row validation passed: rows=2 valid=1 quarantined=1
extraction row validation failed: rows=2 valid=1 quarantined=1 hard_errors=0
- required_field_null: 1
- row_confidence_below_min: 1
/tmp/agent06_phase5_validation_report.repo_quarantine.json {'passed': True, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0} errors= {'required_field_null': 1, 'row_confidence_below_min': 1}
/tmp/agent06_phase5_validation_report.repo_quarantine.fail_on_invalid.json {'passed': False, 'rows_total': 2, 'rows_valid': 1, 'rows_quarantined': 1, 'hard_error_count': 0} errors= {'required_field_null': 1, 'row_confidence_below_min': 1}
exit_codes: normal=0 fail_on_invalid=1
```

### 3. Python Phase 5 unit tests

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase5_extraction_rows -v
```

Output:

```text
test_malformed_row_missing_confidence_fails_closed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_malformed_row_missing_confidence_fails_closed) ... ok
test_missing_required_field_is_quarantined_and_fails_when_requested (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_missing_required_field_is_quarantined_and_fails_when_requested) ... ok
test_row_contracts_are_indexed (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_row_contracts_are_indexed) ... ok
test_valid_local_mock_rows_pass_and_write_report (tests.test_phase5_extraction_rows.Phase5ExtractionRowsTests.test_valid_local_mock_rows_pass_and_write_report) ... ok

----------------------------------------------------------------------
Ran 4 tests in 1.099s

OK
```

### 4. Status-doc stale-line extraction

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
targets={
 'blocker BLK-009': ('docs/mega/tallow-1000x-blocker-register.md','BLK-009'),
 'cap extraction schema': ('docs/mega/tallow-1000x-capability-matrix.md','Extraction schema contract'),
 'cap row validation': ('docs/mega/tallow-1000x-capability-matrix.md','Output row validation'),
 'cap schema-first': ('docs/mega/tallow-1000x-capability-matrix.md','Schema-first extraction'),
 'contract map extraction-schema': ('docs/mega/tallow-1000x-docs-contract-map.md','extraction-schema.schema.json'),
 'contract map extraction-row': ('docs/mega/tallow-1000x-docs-contract-map.md','extraction-row.schema.json'),
 'phase log next step phase5': ('docs/mega/tallow-1000x-phase-execution-log.md','phase5-extraction-rows'),
 'project memory current handoff': ('.hermes/project-memory.md','phase5-extraction-rows'),
 'phase autopilot status': ('.hermes/phase-autopilot.yaml','status: pending'),
}
for label,(rel,needle) in targets.items():
    p=root/rel
    found=[]
    if p.exists():
        for i,line in enumerate(p.read_text(errors='replace').splitlines(),1):
            if needle.lower() in line.lower():
                found.append((i,line.strip()))
    print(f'## {label} ({rel})')
    if found:
        for i,line in found[:3]:
            print(f'{i}: {line[:260]}')
    else:
        print('NO MATCH')
PY
```

Output:

```text
## blocker BLK-009 (docs/mega/tallow-1000x-blocker-register.md)
43: | BLK-009 | P1 | Extraction | Schema-first extraction and extraction-contract validation are not yet a production contract. | Phase 2 defined `schemas/tallow/extraction-schema.schema.json` and `schemas/tallow/examples/product-listing.extraction.schema.json`, a
## cap extraction schema (docs/mega/tallow-1000x-capability-matrix.md)
50: | Extraction schema contract | Extraction | Partial | `schemas/tallow/full-run.schema.json`; `schemas/tallow/extraction-schema.schema.json`; `schemas/tallow/examples/product-listing.extraction.schema.json`; `scripts/run_tallow_request_plan.py`; `tests/test_pha
## cap row validation (docs/mega/tallow-1000x-capability-matrix.md)
51: | Output row validation | Extraction/data quality | Partial | `docs/qa/output-schema-validation.md`; `scripts/validate_output_schema.ps1`; `docs/qa/row-validation.md`; `scripts/validate_rows_strict.ps1` | Validators exist; row validation is mostly structural |
## cap schema-first (docs/mega/tallow-1000x-capability-matrix.md)
52: | Schema-first extraction and parser registry | Extraction | Partial | `src/browser/smart_extract.rs`; `structured_data.rs`; `selector_chain.rs`; `schema_drift.rs`; `docs/tallow-scraper-full-task-list.md` | Task list leaves parser registry/schema extraction/he
## contract map extraction-schema (docs/mega/tallow-1000x-docs-contract-map.md)
35: | `schemas/tallow/extraction-schema.schema.json` | Contract | Phase 2 schema-first extraction/data-quality contract. | Contract-defined only; validators/extractors are not wired yet. |
## contract map extraction-row (docs/mega/tallow-1000x-docs-contract-map.md)
NO MATCH
## phase log next step phase5 (docs/mega/tallow-1000x-phase-execution-log.md)
370: 3. Move to the next pending Phase Autopilot phase, `phase5-extraction-rows`, without reopening accepted Phase 2 or Phase 3 gates; keep live website extraction and production datasets human-gated.
## project memory current handoff (.hermes/project-memory.md)
383: - Next pending Phase Autopilot phase is `phase5-extraction-rows`; it should stay local/mock and schema-defined, with live website extraction and external production datasets human-gated.
## phase autopilot status (.hermes/phase-autopilot.yaml)
173: status: pending
217: status: pending
256: status: pending
```

### 5. Scoped git status before writing this report

```bash
git status --short -- docs/mega/phase5-extraction-rows-10agent/agent-06-docs-status.md docs/mega/phase5-extraction-rows-10agent/README.md docs/qa/row-validation.md docs/qa/output-schema-validation.md docs/operations/tallow-contract-validation.md docs/operations/tallow-request-plan-runner.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-system-map.md .hermes/project-memory.md .hermes/phase-autopilot.yaml artifacts/phase5/extraction_rows scripts/validate_extraction_rows.py schemas/tallow/extraction-row.schema.json schemas/tallow/extraction-row-validation-report.schema.json tests/test_phase5_extraction_rows.py tests/extraction_rows.rs
```

Output:

```text
?? .hermes/phase-autopilot.yaml
?? .hermes/project-memory.md
?? docs/mega/phase5-extraction-rows-10agent/README.md
?? docs/mega/phase5-extraction-rows-10agent/agent-06-docs-status.md
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/tallow-contract-validation.md
?? docs/operations/tallow-request-plan-runner.md
?? docs/qa/output-schema-validation.md
?? docs/qa/row-validation.md
?? schemas/tallow/extraction-row-validation-report.schema.json
?? schemas/tallow/extraction-row.schema.json
?? scripts/validate_extraction_rows.py
?? tests/extraction_rows.rs
?? tests/test_phase5_extraction_rows.py
```
