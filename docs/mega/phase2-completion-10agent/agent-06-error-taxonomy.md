# Agent 06 - Phase 2 Error Taxonomy Integration Audit

Workspace: `/mnt/Personal/Nixe`  
Mode: report-only audit; no source edits  
Output file: `docs/mega/phase2-completion-10agent/agent-06-error-taxonomy.md`

## Scope inspected

Primary files inspected:

- `schemas/tallow/error-taxonomy.schema.json`
- `schemas/tallow/error-taxonomy.v1.json`
- `schemas/tallow/contract-index.json`
- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/full-run.schema.json`
- `scripts/validate_tallow_contracts.py`
- `scripts/normalize_tallow_targets.py`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `scripts/validate_rows_strict.ps1`
- `personal_database/search_extraction/scripts/validate_run.py`
- `personal_database/search_extraction/scripts/search_extract.py`
- `personal_database/search_extraction/extraction/router.py`
- `personal_database/search_extraction/extraction/static_html.py`
- `personal_database/search_extraction/extraction/json_ld.py`
- runner proof report under `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/`

## Executive result

The canonical Phase 2 taxonomy exists and is usable now as the source of truth, but integration is partial.

Ready now:

- The taxonomy document defines 16 canonical kinds:
  `none`, `transport`, `dns`, `tls`, `timeout`, `http_4xx`, `auth`, `rate_limited`, `http_5xx`, `robots_policy`, `browser`, `extraction`, `validation`, `storage`, `internal`, `unknown`.
- Each canonical kind in `error-taxonomy.v1.json` carries `retryable`, `replayable`, `policy_escalation`, optional `legacy_aliases`, and `maps_to_row_error_kind_v1`.
- `contract-index.json` indexes both the taxonomy schema and canonical instance.
- `validate_tallow_contracts.py` loads the taxonomy and verifies required kind presence, uniqueness, and boolean retry/replay/policy flags.
- `normalize_tallow_targets.py` already emits several canonical retry kinds (`transport`, `dns`, `tls`, `timeout`, `rate_limited`, `http_4xx`, `http_5xx`) from legacy retry settings.
- `run_tallow_request_plan.py` already emits canonical request/attempt `error_kind` values for normal HTTP/transport outcomes: `none`, `transport`, `timeout`, `rate_limited`, `http_5xx`, `http_4xx`, and `unknown`.

Not fully wired:

- Producers/validators do not load one shared taxonomy helper; each layer has local literals or string-only checks.
- `target-manifest-v2.schema.json` leaves `retry.retry_on_error_kinds[]` as unconstrained strings.
- `validate_tallow_contracts.py` does not reject taxonomy entries whose `kind` is outside the canonical required set, and does not validate generated target-manifest `retry_on_error_kinds` against the taxonomy.
- The request-plan runner still has two non-canonical emitted request-level kinds: `response_too_large` and `unsupported_semantics`.
- Search extraction errors are not taxonomy-shaped yet; extraction returns human-readable strings in `errors`, blocked targets use `{category, reason}`, and the row validator reports string validation messages rather than canonical `error_kind` records.
- Legacy row/full-run validation still constrains `error_kind` to `none|transport|server|rate_limited|auth|other`; the taxonomy contains `maps_to_row_error_kind_v1`, but the validators do not use that map yet.

Verdict: canonical taxonomy can be used immediately for Phase 2 request-plan retry/classification, but Phase 2 completion should not claim end-to-end taxonomy integration until validator and producer wiring rejects non-canonical strings and maps runner/extraction edge cases into canonical kinds.

## Current integration by layer

### 1. Canonical taxonomy contract

`schemas/tallow/error-taxonomy.schema.json` defines the intended canonical enum and required flags. `schemas/tallow/error-taxonomy.v1.json` has all 16 required kinds and legacy row mapping.

Important mapping examples:

- `dns`, `tls`, `timeout` map to legacy row `transport`.
- `http_5xx` maps to legacy row `server`.
- `http_4xx`, `robots_policy`, `browser`, `extraction`, `validation`, `storage`, `internal`, `unknown` map to legacy row `other`.
- `auth` maps to legacy row `auth`.
- `rate_limited` maps to legacy row `rate_limited`.

Audit note: the canonical schema itself is stricter than the stdlib validator. The schema enum disallows unknown `kind` values, but `validate_tallow_contracts.py` currently only checks non-empty unique strings plus required-kind coverage.

### 2. Contract validator

`validate_tallow_contracts.py` currently verifies:

- required JSON files parse;
- contract-index paths exist;
- taxonomy `schema_version` is `tallow.error_taxonomy.v1`;
- taxonomy `error_kinds` is non-empty;
- each taxonomy entry has a string `kind`;
- `kind` values are unique;
- `retryable`, `replayable`, and `policy_escalation` are booleans;
- all entries in `REQUIRED_ERROR_KINDS` are present.

Gaps:

- It does not reject extra taxonomy `kind` strings outside `REQUIRED_ERROR_KINDS`.
- It does not require `description` or `maps_to_row_error_kind_v1` despite the schema requiring/defining them.
- It does not validate `legacy_aliases` shape.
- It does not validate `target.retry.retry_on_error_kinds[]` values against canonical taxonomy.
- It does not validate runner report `requests[].error_kind`/`attempt_records[].error_kind` against canonical taxonomy.

Minimal validator wiring proposed below closes these without adding a third-party JSON Schema dependency.

### 3. Target normalization and request-plan producer

`normalize_tallow_targets.py` has useful partial canonical mapping already:

- `retry_on_transport_errors=true` -> `transport`, `dns`, `tls`, `timeout`
- `retry_on_status=408` -> `timeout`
- `retry_on_status=429` -> `rate_limited`
- `retry_on_status=4xx` -> `http_4xx`
- `retry_on_status=5xx` -> `http_5xx`

`build_tallow_request_plan.py` preserves `retry` blocks from target-manifest v2 into request-plan v1, but does not validate those strings against the taxonomy. If a manifest contains `retry_on_error_kinds: ["typo_kind"]`, the builder can preserve it and the runner will simply never match it unless the runtime emits the same typo.

Recommended producer tweak:

- Normalize/auth-special-case 401/403 retry status to `auth` rather than generic `http_4xx` when legacy status-based retry is used.
- Load canonical kinds once and reject/warn on non-canonical `retry_on_error_kinds` during normalization/build validation.

### 4. Request-plan runner reports

`run_tallow_request_plan.py` is close for HTTP-layer taxonomy:

Canonical now:

- success -> `none`
- `TimeoutError` -> `timeout`
- other `URLError`/`OSError` transport exceptions -> `transport`
- HTTP 429 -> `rate_limited`
- HTTP 5xx -> `http_5xx`
- HTTP 4xx -> `http_4xx`
- no status/no exception -> `unknown`

Non-canonical now:

- oversized response body -> `response_too_large`
- preflight unsupported/blocked semantics -> `unsupported_semantics`

The generated runtime proof report currently uses only canonical observed kinds (`http_5xx`, `none`), but static runner inspection found those two non-canonical literals still present.

Question: can runner errors use canonical taxonomy now?

Answer: yes for common HTTP/transport errors, no for all runner terminal errors. The minimal no-schema-change path is:

- map `response_too_large` to canonical `validation` or `storage` with a more specific `error_code: response_too_large`/`error_message` retained separately;
- map `unsupported_semantics` to canonical `validation` for malformed/unsupported request-plan semantics, or `robots_policy`/`auth`/`browser` for specific blocked reasons when obvious;
- keep the detailed unsupported reason `code` field (`unsupported_auth_ref`, `unsupported_browser_fallback`, `external_network_disabled`, etc.) as a subcode, not as `error_kind`.

Suggested exact mapping for runner edge cases:

| Current runner condition | Current kind | Proposed canonical `error_kind` | Preserve detail as |
| --- | --- | --- | --- |
| response exceeds `--max-response-bytes` | `response_too_large` | `validation` | `error_code=response_too_large` |
| unsupported method/body/graphql/artifact/retry shape | `unsupported_semantics` | `validation` | `blocked_reasons[].code` |
| external network disabled by local scope | `unsupported_semantics` | `robots_policy` or `validation`; prefer `robots_policy` only if treated as policy gate | `blocked_reasons[].code=external_network_disabled` |
| auth_ref unsupported | `unsupported_semantics` | `auth` if auth resolution is required; otherwise `validation` | `blocked_reasons[].code=unsupported_auth_ref` |
| browser fallback unsupported | `unsupported_semantics` | `browser` | `blocked_reasons[].code=unsupported_browser_fallback` |
| screenshot/HAR unsupported | `unsupported_semantics` | `browser` for browser-only capture, otherwise `validation` | `blocked_reasons[].code=unsupported_artifact_policy` |

The most conservative minimal implementation is to make blocked rows choose one canonical kind by priority over their `blocked_reasons`: `auth`, `browser`, `robots_policy`, then `validation`.

### 5. Artifact manifest/report schemas

`artifact-manifest.schema.json` has an optional `error_taxonomy_ref`, but the runner does not populate it. Its nested `response.error_kind` is only `type: string`, not canonical enum constrained.

Minimal artifact/report wiring:

- Add `error_taxonomy_ref: schemas/tallow/error-taxonomy.v1.json` to runner artifact manifests.
- Add/keep report-level taxonomy reference in execution reports if a report schema is later formalized.
- Validate emitted request/attempt/response metadata `error_kind` fields against loaded canonical kinds.

### 6. Legacy row validators

Legacy row validators remain on the old row enum:

- `schemas/tallow/full-run.schema.json` allows only `none`, `transport`, `server`, `rate_limited`, `auth`, `other`.
- `scripts/validate_rows_strict.ps1` uses the same `$AllowedErrorKinds` list.
- Existing CSV/NDJSON metrics scripts count whatever row `error_kind` strings are present, but strict validation enforces the legacy six-kind enum.

Question: can row validators use canonical taxonomy now?

Answer: not without a compatibility decision. The taxonomy already includes `maps_to_row_error_kind_v1`, so old row validators can stay legacy-compatible while new Phase 2 reports use canonical kinds. Minimal bridge:

- accept canonical kind fields in new Phase 2 request-plan reports;
- when exporting old CSV/full-run rows, map canonical -> legacy using `maps_to_row_error_kind_v1`;
- optionally add `canonical_error_kind` beside legacy `error_kind` in future row versions, not in current legacy strict rows.

### 7. Search extraction errors

Search extraction currently does not use canonical taxonomy:

- `extraction.router.ExtractionResult.errors` is `list[str]`.
- JSON parse failures become strings like `JSON parse error: ...`.
- JSON-LD failures become strings like `JSON-LD parse error: ...`.
- Future/stub rendered/browser extraction returns strings such as `Rendered HTML extraction is a future...` or `Browser extraction is a future...`.
- `search_extract.py` catches CLI exceptions and emits `{'status': 'error', 'error': str(exc)}` to stderr.
- Blocked targets use `category`/`reason`, e.g. `auth_required`, not taxonomy fields.
- `personal_database/search_extraction/scripts/validate_run.py` validates required entity fields and blocked target category/reason, but emits only validation strings.

Question: can extraction errors use canonical taxonomy now?

Answer: the extraction code can start producing canonical kinds now without changing the taxonomy, but it is not wired today. Minimal compatible shape:

```json
{
  "error_kind": "extraction",
  "error_code": "json_ld_parse_error",
  "message": "JSON-LD parse error: ..."
}
```

Recommended extraction mapping:

| Current condition | Proposed canonical `error_kind` | `error_code` examples |
| --- | --- | --- |
| JSON/API parse failure | `extraction` | `json_parse_error` |
| JSON-LD parse failure | `extraction` | `json_ld_parse_error` |
| no extractor/manual review route | `extraction` | `unsupported_content_type` or `manual_review_required` |
| rendered/browser stub not implemented | `browser` | `browser_not_implemented`, `rendered_html_not_implemented` |
| entity/blocked-target output validation failure | `validation` | existing validator message code |
| policy/auth blocked target | `auth` or `robots_policy` | existing blocked `category`/`reason` |
| storage/SQLite/JSONL write failure | `storage` | exception-derived subcode |
| unexpected CLI exception | `internal` if bug, `unknown` if unclassified | `cli_exception` |

## Minimal producer/validator wiring proposal

No source edits were made in this audit. This is the smallest practical follow-up slice.

### A. Add a stdlib taxonomy loader, or inline equivalent in existing scripts

Minimum helper behavior:

- load `schemas/tallow/error-taxonomy.v1.json`;
- return `canonical_kinds: set[str]`;
- return `kind_meta: dict[str, dict]` with retryable/replayable/policy flags;
- return `legacy_row_map: dict[str, str]` from `maps_to_row_error_kind_v1`;
- expose `canonicalize_legacy_alias(value)` from `legacy_aliases` and known old names (`server -> http_5xx`, `other -> unknown` when not row-exporting).

This can be implemented inside `scripts/validate_tallow_contracts.py` first to avoid a broad import refactor.

### B. Strengthen `validate_tallow_contracts.py`

Add checks:

1. Taxonomy instance:
   - `kind in REQUIRED_ERROR_KINDS` for every entry;
   - no extra unknown `kind` values;
   - every entry has non-empty `description`;
   - every entry has `maps_to_row_error_kind_v1` in legacy row enum;
   - no duplicate alias across different canonical kinds unless explicitly allowed.

2. Target manifests, including `--target-manifest`:
   - if `retry.retry_on_error_kinds` exists, it must be a list of canonical kinds;
   - if invalid, emit `target_manifest.retry_error_kind` with path like `targets[3].retry.retry_on_error_kinds[1]`.

3. Optional runner reports:
   - add repeatable `--runner-report` later or a separate validator to assert all `requests[].error_kind`, `attempt_records[].error_kind`, and response metadata `error_kind` values are canonical.

### C. Strengthen producer/runner wiring

Producer:

- In `normalize_tallow_targets.py`, canonicalize and validate any incoming `retry_on_error_kinds`.
- Map 401/403 legacy retry statuses to `auth`; keep 429 -> `rate_limited`; 408 -> `timeout`; 5xx -> `http_5xx`; other 4xx -> `http_4xx`.
- In `build_tallow_request_plan.py`, reject non-canonical retry kinds before writing request plans.

Runner:

- Replace `response_too_large` as an `error_kind` with canonical `validation` and an `error_code`/detail field.
- Replace `unsupported_semantics` as an `error_kind` with canonical priority mapping from blocked reason codes; preserve existing `blocked_reasons[].code` as subcodes.
- Compute `retryable` from taxonomy metadata instead of the local hard-coded set `{"http_5xx", "rate_limited", "timeout", "transport"}`.
- Before report write, assert all emitted request/attempt/response metadata kinds are canonical.

Extraction/row validators:

- Do not force legacy CSV/full-run row `error_kind` to the new enum in-place. Use taxonomy `maps_to_row_error_kind_v1` for legacy exports.
- Add optional `error_kind` + `error_code` objects to extraction result records while keeping old string `errors` during transition.
- Extend `validate_run.py` to accept structured error objects when present and verify `error_kind` is canonical.

## Exact tests run in this audit

Command:

```text
cd /mnt/Personal/Nixe
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_runner -v
cd personal_database/search_extraction
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_validate_run -v
```

Observed result:

```text
contract validation passed

RequestPlanBuilderTests:
Ran 4 tests in 0.160s
OK

RequestPlanRunnerTests:
Ran 5 tests in 2.637s
OK

ValidateRunTests:
Ran 2 tests in 0.003s
OK
```

Additional static/report taxonomy probe run:

```text
canonical_count= 16
runner_error_kind_literals= http_4xx,http_5xx,none,rate_limited,response_too_large,timeout,transport,unknown,unsupported_semantics
noncanonical_runner_literals= response_too_large,unsupported_semantics
proof_report_error_kinds= http_5xx,none
proof_report_noncanonical=
```

Interpretation:

- Current proof artifact is clean for observed canonical kinds.
- Runner source still contains two non-canonical error-kind literals that can appear in other scenarios.

## Follow-up test matrix to add with the minimal wiring

Add or extend Python unit tests only; no live network/browser required.

1. Contract validator taxonomy strictness
   - Add a temp taxonomy fixture or monkeypatchable helper test proving extra unknown taxonomy kind fails.
   - Expected violation: `error_taxonomy.kind_allowed`.

2. Target-manifest retry-kind validation
   - Valid manifest with `retry_on_error_kinds: ["timeout", "http_5xx"]` passes.
   - Invalid manifest with `retry_on_error_kinds: ["server", "typo"]` fails unless explicitly legacy-canonicalized in normalizer before validation.

3. Normalizer legacy retry mapping
   - `retry_on_transport_errors=true` yields `transport,dns,tls,timeout`.
   - `retry_on_status=[408,429,500,503,401,403,404]` yields `timeout,rate_limited,http_5xx,auth,http_4xx` with de-duping.

4. Request-plan builder rejects invalid canonical retry strings
   - Manifest containing invalid `retry_on_error_kinds` exits non-zero before writing a misleading plan, or writes a report with explicit failure depending current builder contract.

5. Runner canonical-only report test
   - Local oversized response should produce `error_kind=validation`, `error_code=response_too_large`.
   - Unsupported browser/auth/artifact policy should produce canonical `browser`/`auth`/`validation` request rows, not `unsupported_semantics`.
   - Assert every `requests[].error_kind` and every `attempt_records[].error_kind` is in taxonomy.

6. Runner retryability from taxonomy
   - Assert `http_5xx`, `rate_limited`, `timeout`, `transport` retryable flags match taxonomy metadata.
   - Assert `http_4xx`, `auth`, `validation`, `browser` do not retry unless the taxonomy says retryable and the request retry policy includes them.

7. Extraction structured errors
   - Bad JSON-LD fixture returns at least one structured error with `error_kind=extraction`, `error_code=json_ld_parse_error`.
   - Bad entity/blocked target validation emits `error_kind=validation` when structured errors are enabled.

## Final recommendation

For Phase 2 completion, accept the taxonomy contract as present but mark integration as partial until this minimal wiring lands. The narrowest completion gate should be:

```text
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_runner -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest personal_database/search_extraction/tests/test_validate_run.py -v
```

Then add the canonical-only assertions above before claiming that runner and extraction errors are taxonomy-integrated end to end.
