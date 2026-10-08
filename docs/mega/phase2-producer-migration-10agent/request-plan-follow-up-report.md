# Phase 2 BLK-008 Request-Plan Follow-Up Report

Timestamp: 2026-06-12 12:39 CDT

## Goal

Continue BLK-008 after v1->v2 target normalization by adding a Linux-native launcher/injection adapter boundary that preserves v2 object-target metadata before any legacy TL downgrade.

## Implemented

- Added `tests/test_phase2_request_plan_builder.py` using stdlib `unittest`.
- Added `scripts/build_tallow_request_plan.py`.
  - Consumes `tallow.target_manifest.v2` manifests.
  - Emits `tallow.request_plan.v1` JSON.
  - Preserves full target metadata: target id, method, merged headers, body, GraphQL metadata, auth refs, extraction schema refs, browser fallback, artifact policy, retry, tags, and compliance.
  - Computes legacy `http.batch` compatibility.
  - Emits legacy TL only when safe.
  - Writes request-plan JSON even when legacy TL emission is refused.
  - Exits `2` for lossy legacy TL downgrades.

## Test-first evidence

RED:

```text
python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Failed because `scripts/build_tallow_request_plan.py` did not exist.

GREEN:

```text
python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Result:

```text
Ran 4 tests in 0.149s
OK
```

Covered behaviors:

- GET-only/global-header v2 manifest writes request plan and legacy TL.
- POST/body/GraphQL manifest writes request plan but refuses legacy TL.
- Per-target headers are preserved in the request plan but refuse legacy TL.
- Inherited/default retry policy is preserved in the request plan but refuses legacy TL.

QA follow-up:

- Independent QA initially found a downgrade-guard hole for inherited/default retry.
- Added the retry regression test above; RED reproduced the issue with return code `0` and emitted legacy TL.
- Fixed compatibility checks to reject any request-level retry policy and artifact policy before legacy TL emission.

## Generated artifacts

Safe downgrade fixture and proof:

- `artifacts/phase2/request-plans/get-only-legacy-safe.target-manifest.v2.json`
- `artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json`
- `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`

Normalized Apollo request plan:

- `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`
- `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json`

Canonical v2 example request plan:

- `artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json`
- `artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json`

## Verification

```text
python3 -m py_compile scripts/build_tallow_request_plan.py
```

Result: passed.

```text
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Result:

```text
check passed: 1 items, 0 warning(s)
```

Lossy downgrade checks:

```text
normalized_plan_legacy_tl_exit=2
- target_app_apollo_io_graphql_0f7d8072: per-target headers cannot be represented in legacy http.batch TL
- target_app_apollo_io_graphql_0f7d8072: retry policy cannot be represented in legacy http.batch TL
- target_app_apollo_io_graphql_0f7d8072: artifact_policy cannot be represented in legacy http.batch TL
- target_app_apollo_io_api_graphql_2ce5fcde: per-target headers cannot be represented in legacy http.batch TL
- target_app_apollo_io_api_graphql_2ce5fcde: retry policy cannot be represented in legacy http.batch TL
- target_app_apollo_io_api_graphql_2ce5fcde: artifact_policy cannot be represented in legacy http.batch TL
- target_api_apollo_io_graphql_433f268f: retry policy cannot be represented in legacy http.batch TL
- target_api_apollo_io_graphql_433f268f: artifact_policy cannot be represented in legacy http.batch TL
- target_www_apollo_io_target_4c4653b7: retry policy cannot be represented in legacy http.batch TL
- target_www_apollo_io_target_4c4653b7: artifact_policy cannot be represented in legacy http.batch TL
- target_www_apollo_io_robots.txt_de58b430: retry policy cannot be represented in legacy http.batch TL
- target_www_apollo_io_robots.txt_de58b430: artifact_policy cannot be represented in legacy http.batch TL
legacy TL not emitted: manifest contains fields preserved in the request plan that cannot be represented in legacy http.batch TL
```

```text
v2_example_legacy_tl_exit=2
- defaults.browser_fallback mode reasoned cannot be represented in legacy http.batch TL
- example_products_html: retry policy cannot be represented in legacy http.batch TL
- example_products_html: artifact_policy cannot be represented in legacy http.batch TL
- example_products_graphql: method POST cannot be represented in legacy http.batch TL
- example_products_graphql: body cannot be represented in legacy http.batch TL
- example_products_graphql: graphql metadata cannot be represented in legacy http.batch TL
- example_products_graphql: retry policy cannot be represented in legacy http.batch TL
- example_products_graphql: artifact_policy cannot be represented in legacy http.batch TL
legacy TL not emitted: manifest contains fields preserved in the request plan that cannot be represented in legacy http.batch TL
```

## Gate decision

APPROVED for the request-plan and guarded legacy TL adapter slice.

BLK-008 remains Partial, not closed.

Done now:

- v1/string-target -> v2 object-target normalization;
- generated target-manifest validation;
- request-plan generation preserving object-target metadata;
- safe legacy TL emission for GET/global-header-only plans;
- fail-fast protection for lossy legacy downgrades.

Still pending before BLK-008 can close:

- Linux-native launcher/runtime consumption of request plans;
- actual execution of method/body/GraphQL/auth/browser-fallback/artifact semantics;
- runtime artifacts proving those semantics.

## Non-claims

This pass does not claim live browser proof, POST/body/GraphQL runtime execution, extraction row validation, artifact-manifest emission by launchers, production compliance gates, benchmark readiness, or Windows/PowerShell support.
