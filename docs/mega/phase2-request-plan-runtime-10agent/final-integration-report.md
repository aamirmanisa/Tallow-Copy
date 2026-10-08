# Phase 2 BLK-008 Request-Plan Runtime Slice Report

Timestamp: 2026-06-12 15:07 CDT

## Goal

Continue BLK-008 after request-plan generation by adding a Linux-native runner that consumes `tallow.request_plan.v1` JSON directly and proves local/mock execution of request-plan semantics without using the legacy TL downgrade path.

## 10-agent reconnaissance

Report-only sweep directory:

- `docs/mega/phase2-request-plan-runtime-10agent/`

Reports consumed:

- `agent-01-request-plan-contract-audit.md`
- `agent-02-launcher-script-audit.md`
- `agent-03-rust-cli-runtime-audit.md`
- `agent-04-runner-design.md`
- `agent-05-test-plan.md`
- `agent-06-http-graphql-semantics.md`
- `agent-07-policy-boundary.md`
- `agent-08-execution-report-artifacts.md`
- `agent-09-validation-gates.md`
- `agent-10-qa-status-boundary.md`

Key conclusion: do not add a Rust CLI subcommand yet. The narrow safe slice is a stdlib-only Python local/mock runner with test-local HTTP fixtures, direct request-plan JSON consumption, fail-closed unsupported semantics, execution reports, and artifact manifests.

## Test-first evidence

Added:

- `tests/test_phase2_request_plan_runner.py`

RED command:

```text
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Expected RED result before implementation:

```text
can't open file '/mnt/Personal/Nixe/scripts/run_tallow_request_plan.py': [Errno 2] No such file or directory
FAILED (failures=4, errors=1)
```

GREEN command after implementation:

```text
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Result:

```text
test_dry_run_writes_report_without_hitting_local_server ... ok
test_external_network_is_blocked_by_default_before_any_request ... ok
test_get_and_post_graphql_loopback_execution_records_semantics ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests ... ok

Ran 5 tests in 2.633s
OK
```

Covered behaviors:

- dry-run report writes without network I/O;
- direct loopback `GET` execution with per-target headers;
- direct loopback `POST` JSON GraphQL execution with body semantics preserved and raw query omitted from report JSON;
- retry on local HTTP 500 -> HTTP 200 and artifact-manifest emission;
- unsupported browser/auth/HAR semantics fail closed before requests;
- external network is blocked by default before any local request is attempted.

## Implementation

Added:

- `scripts/run_tallow_request_plan.py`
- `docs/operations/tallow-request-plan-runner.md`

Runner behavior:

- consumes `tallow.request_plan.v1` directly;
- local/mock-only by default;
- supports `--mock-base-url` path/query-preserving URL rewrite;
- executes supported `GET` and `POST body.kind=json` requests;
- records GraphQL query metadata without embedding raw query text in the report;
- supports simple retry for configured retryable kinds such as `http_5xx`;
- supports response body artifact capture for artifact policies with screenshot/HAR disabled;
- writes `tallow.request_plan_run_report.v1`;
- writes `tallow.artifact_manifest.v1`;
- validates the full plan before network I/O and exits `2` on unsupported semantics.

Fail-closed now:

- live/external URLs unless rewritten to loopback with `--mock-base-url`;
- methods other than GET/POST;
- non-JSON or unresolved body refs;
- GraphQL mutation/query_ref;
- `auth_ref`;
- browser fallback modes other than `never`;
- screenshot/HAR artifact capture;
- hop-by-hop or unresolved-secret-looking headers.

## Generated proof artifacts

Fixture:

- `artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json`
- `artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json`
- `artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan-report.json`

Runtime proof:

- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/request_plan.v1.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/`

Proof summary:

```text
runner_exit=0
request plan execution report written: artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
runner_passed=True executed=3 succeeded=3 attempts=4
server_requests=4 methods=['GET', 'POST', 'GET', 'GET']
artifact_manifest_schema=tallow.artifact_manifest.v1 files=12
raw_graphql_query_in_execution_report=False
raw_graphql_query_in_response_body_artifact=False
report_hash_in_manifest_matches=True
```

The proof executes three original external-looking targets against a loopback mock server through `--mock-base-url`:

- `local_status`: GET plus per-target header;
- `local_graphql`: POST JSON body and GraphQL query metadata;
- `local_retry`: first attempt HTTP 500, second attempt HTTP 200.

## Verification so far

```text
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Result: passed, 5 tests.

```text
python3 -m py_compile scripts/run_tallow_request_plan.py tests/test_phase2_request_plan_runner.py
```

Result: passed.

```text
python3 scripts/build_tallow_request_plan.py --manifest artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json --output artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json --write-report-default
```

Result: request plan written.

```text
python3 scripts/run_tallow_request_plan.py --plan artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json --mock-base-url <loopback> --report-path artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json --output-dir artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof
```

Result: runner exit 0, report passed, executed=3, succeeded=3, attempts=4.

## Gate decision

APPROVED for serial integration pending final QA re-review.

BLK-008 remains Partial, but the status advances from producer-only request-plan generation to local/mock runtime-verified request-plan consumption for the supported HTTP subset.

## Non-claims

This pass does not claim:

- live external network execution;
- robots/allowlist/rate-limit production policy enforcement;
- vault-backed auth execution;
- browser fallback execution;
- screenshot/HAR capture;
- full production compliance gates;
- Rust/Tallow-native request-plan CLI integration;
- benchmark or production scraper readiness;
- Windows/PowerShell support.
