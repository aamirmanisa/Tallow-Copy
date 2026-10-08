# Agent 04 report: minimal request-plan runner design

Timestamp: 2026-06-12
Workspace: `/mnt/Personal/Nixe`
Scope: report-only audit/design. No source, test, config, generated artifact, or existing documentation files were edited except this report.

## Executive summary

Recommendation: implement a stdlib-only Python runner at `scripts/run_tallow_request_plan.py`, with deterministic `unittest` coverage in `tests/test_phase2_request_plan_runner.py` and a test-embedded `ThreadingHTTPServer` mock. Do not use the legacy TL downgrade path for this runner.

The runner should be deliberately narrow:

- consume `tallow.request_plan.v1` JSON directly;
- default to local/mock-only execution;
- execute only supported request semantics: `GET`, `POST` with `body.kind` of `none` or `json`, inline JSON GraphQL POSTs, merged string headers, simple retry, and response artifact reporting;
- fail closed before any network I/O if the plan contains unsupported runtime semantics such as `auth_ref`, non-loopback live URLs without an explicit mock/base override, `browser_fallback.mode != never`, `body.kind` other than `none/json`, unsupported methods, or GraphQL `query_ref` without resolver support;
- emit a stable JSON run report with per-request status, policy gates, unsupported-semantic records, response hashes/snippets, and artifact paths.

A Python path is the better first slice than Rust because the current producer is Python stdlib, current tests are Python `unittest`, the existing local mock utility is Python stdlib, and the target for this phase is semantic proof rather than integrating with the full Rust runtime.

## Evidence inspected

Files inspected:

- `docs/mega/phase2-request-plan-runtime-10agent/README.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/mega/phase2-producer-migration-10agent/request-plan-follow-up-report.md`
- `docs/mega/phase2-producer-migration-10agent/request-plan-qa-report.md`
- `scripts/build_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `scripts/line246_mock_server.py`
- `scripts/line246_local_pilot_server.py`
- `schemas/tallow/target-manifest-v2.schema.json`
- request-plan artifacts under `artifacts/phase2/request-plans/`
- generated request-plan artifacts under `personal_database/search_extraction/outputs/mbs_distributor_pricing_20260612T174506Z/`

Relevant current state:

- Docs-present: yes. Existing docs correctly say direct Linux-native request-plan runtime consumption is not done.
- Source-present: request-plan producer exists at `scripts/build_tallow_request_plan.py`; direct request-plan runner does not exist.
- Test-present: producer tests exist at `tests/test_phase2_request_plan_builder.py`; direct runner tests do not exist.
- Runtime-verified: only producer behavior and a local mock GET probe are verified in this audit; no direct request-plan runner exists to verify.

## Commands run and outputs

Command:

```text
python3 -m unittest tests.test_phase2_request_plan_builder -v && python3 -m py_compile scripts/build_tallow_request_plan.py scripts/line246_mock_server.py scripts/line246_local_pilot_server.py && python3 - <<'PY'
import json
from pathlib import Path
for path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    p = json.loads(path.read_text())
    methods = sorted({r.get('method') for r in p.get('requests', [])})
    body = sum(1 for r in p.get('requests', []) if r.get('body'))
    gql = sum(1 for r in p.get('requests', []) if r.get('graphql'))
    auth = sum(1 for r in p.get('requests', []) if r.get('auth_ref'))
    retry = sum(1 for r in p.get('requests', []) if r.get('retry'))
    artifact = sum(1 for r in p.get('requests', []) if r.get('artifact_policy'))
    browser = sorted({(r.get('browser_fallback') or {}).get('mode') for r in p.get('requests', [])})
    print(f"{path}: count={p.get('request_count')} methods={methods} body={body} graphql={gql} auth={auth} retry={retry} artifact={artifact} browser_modes={browser} legacy_compatible={p['legacy_http_batch']['compatible']} blocked={len(p['legacy_http_batch']['blocked_reasons'])}")
PY
```

Output:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.157s

OK
artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json: count=2 methods=['GET'] body=0 graphql=0 auth=0 retry=0 artifact=0 browser_modes=['never'] legacy_compatible=True blocked=0
artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json: count=5 methods=['GET'] body=0 graphql=0 auth=0 retry=5 artifact=5 browser_modes=['never'] legacy_compatible=False blocked=12
artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json: count=2 methods=['GET', 'POST'] body=1 graphql=1 auth=0 retry=2 artifact=2 browser_modes=['reasoned'] legacy_compatible=False blocked=8
```

Command:

```text
python3 scripts/line246_mock_server.py --host 127.0.0.1 --port 18765 --delay-ms 0
```

Run mode: background process for the local GET probe, killed after probe.

Command:

```text
python3 - <<'PY'
import json, urllib.request
url='http://127.0.0.1:18765/phase2-runner-smoke?case=get'
req=urllib.request.Request(url, headers={'Accept':'application/json','User-Agent':'NixePhase2RunnerAudit/0'})
with urllib.request.urlopen(req, timeout=3) as resp:
    body=resp.read().decode('utf-8')
print('status=', resp.status, sep='')
print('content_type=', resp.headers.get('Content-Type'), sep='')
print(body)
print('json_ok=', json.loads(body).get('ok'), sep='')
PY
```

Output:

```text
status=200
content_type=application/json
{"ok":true,"path":"/phase2-runner-smoke?case=get","ts":1781293973.5678873}
json_ok=True
```

## Current artifact observations

`artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json`:

- 2 requests.
- GET only.
- no body, GraphQL, auth, retry, or artifact policy.
- `browser_fallback.mode` is `never`.
- legacy-compatible and suitable for initial local mock runner smoke after URL/base override.

`artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`:

- 5 GET requests.
- per-target headers on some requests.
- retry and artifact policy on all requests.
- browser fallback is `never`.
- no POST/body/GraphQL in the request-plan artifact despite GraphQL-looking URLs.
- not legacy-compatible because retry, artifact policy, and per-target headers cannot be represented by `http.batch` TL.

`artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json`:

- 2 requests.
- one GET and one POST.
- one JSON body and one GraphQL metadata object.
- retry and artifact policy on both requests.
- `browser_fallback.mode` is `reasoned` on both requests.
- not suitable for first direct-runner execution unless the runner intentionally fails closed on browser fallback before network I/O, because no browser fallback runtime is in scope for this minimal slice.

`personal_database/search_extraction/outputs/.../mbs_distributor_public_pricing.request-plan.v1.json`:

- 12 GET requests.
- retry and artifact policy on all requests.
- `browser_fallback.mode` is `never`.
- includes `pii_policy` value `business_contact_only`, which is not in the inspected `target-manifest-v2.schema.json` enum. This is an existing generated artifact/schema drift risk for future schema validation, but not a blocker for a local/mock request executor if compliance values are recorded rather than interpreted.

## Existing mock utility observations

`scripts/line246_mock_server.py` and `scripts/line246_local_pilot_server.py` are useful evidence that a Linux stdlib local HTTP harness already fits this workspace.

However, they are GET-only:

- `line246_mock_server.py` supports `GET` and returns JSON with `ok`, `path`, and `ts`.
- `line246_local_pilot_server.py` supports `GET` with query-controlled delay.
- Neither handles POST JSON, GraphQL echoing, retry sequencing, request-header/body echoing, or artifact-policy test assertions.

Recommendation: do not overload the line246 benchmark mock for request-plan semantics. Add a test-embedded mock server inside `tests/test_phase2_request_plan_runner.py` first. If an interactive smoke server is still wanted, add a separate optional helper later, e.g. `scripts/phase2_request_plan_mock_server.py`.

## Proposed runner file

Path for the next source slice:

```text
scripts/run_tallow_request_plan.py
```

Implementation constraints:

- Python 3.11 stdlib only.
- No `requests`, `aiohttp`, `pytest`, `jsonschema`, or third-party dependencies.
- Use:
  - `argparse`
  - `concurrent.futures.ThreadPoolExecutor`
  - `datetime`
  - `hashlib`
  - `ipaddress`
  - `json`
  - `os`
  - `pathlib`
  - `socket`
  - `time`
  - `urllib.error`
  - `urllib.parse`
  - `urllib.request`

## Exact recommended CLI

Validate/classify only, no network:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json \
  --report /tmp/tallow-request-plan-run-report.json \
  --output-dir /tmp/tallow-request-plan-run \
  --dry-run \
  --network-scope local \
  --fail-on-unsupported
```

Local mock execution with base override:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json \
  --mock-base-url http://127.0.0.1:18765 \
  --report /tmp/tallow-request-plan-run-report.json \
  --output-dir /tmp/tallow-request-plan-run \
  --network-scope local \
  --concurrency 4 \
  --timeout-seconds 5 \
  --max-response-bytes 1048576 \
  --fail-on-unsupported
```

Local mock POST/GraphQL test fixture execution:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan /tmp/tallow-runner-fixtures/get-post-graphql.request-plan.v1.json \
  --mock-base-url http://127.0.0.1:18765 \
  --report /tmp/tallow-request-plan-run-report.json \
  --output-dir /tmp/tallow-request-plan-run \
  --network-scope local \
  --concurrency 2 \
  --timeout-seconds 5 \
  --max-response-bytes 1048576 \
  --fail-on-unsupported
```

Recommended CLI help contract:

```text
usage: run_tallow_request_plan.py --plan PLAN --report REPORT --output-dir DIR
                                  [--mock-base-url URL]
                                  [--network-scope local]
                                  [--concurrency N]
                                  [--timeout-seconds N]
                                  [--max-response-bytes N]
                                  [--dry-run]
                                  [--fail-on-unsupported]
```

Initial slice should not expose `--network-scope live`. If live execution is added later, it should be a separate reviewed gate with robots enforcement, allowlist/denylist enforcement, rate limits, auth handling, and production artifact policy.

## Semantics support matrix

Supported in first runner slice:

| Request-plan field | Support | Behavior |
|---|---:|---|
| `schema_version` | yes | require exact `tallow.request_plan.v1` |
| `request_count` | yes | require it equals `len(requests)` |
| `requests[].target_id` | yes | require non-empty string |
| `requests[].url` | yes | require HTTP(S); rewrite to `--mock-base-url` when provided; otherwise require loopback host under `--network-scope local` |
| `requests[].method == GET` | yes | no request body |
| `requests[].method == POST` | yes | allowed only with `body.kind == json` or GraphQL JSON payload |
| `requests[].headers` | yes | require object with string keys and string values; send as-is except forbidden hop-by-hop headers |
| `requests[].body.kind == none` | yes | execute without body |
| `requests[].body.kind == json` | yes | `json.dumps(value, separators=(",", ":"), sort_keys=True).encode("utf-8")`; set `Content-Type` from `body.content_type` or `application/json` |
| `requests[].graphql` with inline JSON body | yes | require POST plus JSON body containing a string `query`; record operation metadata in report |
| `requests[].retry` | limited yes | support `max_attempts`, `backoff_ms`, and retry on transport/timeout/http_5xx/rate_limited using simple status/error classification |
| `requests[].artifact_policy.capture_body` | yes | `none` stores only hash/metadata; `redacted` stores bounded snippet; `full` allowed only for local/mock and bounded by `--max-response-bytes` |
| `requests[].artifact_policy.response_snippet_bytes` | yes | cap report/body snippet length |
| `requests[].browser_fallback.mode == never` | yes | record as satisfied by no browser fallback |
| `requests[].extraction_schema_ref` | metadata only | record in report; do not perform extraction; do not claim extraction validation |
| `requests[].compliance` | metadata only | record key policy gate result; local/mock runner does not prove robots/legal production behavior |

Fail closed in first runner slice:

| Field/condition | Fail reason |
|---|---|
| unsupported `schema_version` | unknown plan contract |
| `request_count` mismatch | artifact integrity failure |
| method not in `GET`, `POST` | unsupported method in minimal runner |
| `POST` without JSON body where a body is required | ambiguous semantics |
| `body.kind` in `form`, `text`, `bytes_ref`, or unknown | unsupported body encoding/reference resolution |
| `graphql.query_ref` | external query resolver not implemented |
| GraphQL with no inline `body.value.query` string | cannot construct request faithfully |
| `auth_ref` | vault/auth resolution not implemented; do not silently omit auth |
| `browser_fallback.mode` of `reasoned` or `always` | browser runtime not implemented |
| `artifact_policy.screenshots != never` or `har != never` | browser/HAR artifacts not implemented |
| non-loopback URL without `--mock-base-url` under `--network-scope local` | local-only safety gate |
| inline header values that look like unresolved template/secret refs | avoid accidental unauthenticated/secret-leaking semantics |
| response larger than `--max-response-bytes` | bounded artifact gate |

Important: fail-closed classification should complete before execution. If any request has unsupported semantics and `--fail-on-unsupported` is set, the runner must emit a report and exit `2` without making any network requests.

## URL rewrite semantics for mock mode

When `--mock-base-url http://127.0.0.1:18765` is supplied:

- Parse each original request URL.
- Replace scheme, netloc, and optional base path with the mock base.
- Preserve original path and query.
- Example:
  - original: `https://example.com/products?limit=10`
  - mock base: `http://127.0.0.1:18765`
  - executed: `http://127.0.0.1:18765/products?limit=10`
- Record both `original_url` and `executed_url` in the report.
- Run local-only host checks on the executed URL.

## Exit codes

Recommended exit-code contract:

```text
0  all supported requests executed successfully, or dry-run classification passed
1  fatal invocation/input/output error: bad JSON, missing file, unwritable report, invalid CLI
2  unsupported request-plan semantics; fail-closed before network I/O
3  one or more supported requests executed but failed HTTP/transport/status gates
4  local-only/network policy gate refused execution before network I/O
```

## JSON report shape

Recommended stable report schema:

```json
{
  "schema_version": "tallow.request_plan_run_report.v1",
  "passed": false,
  "exit_code": 2,
  "runner": {
    "name": "scripts/run_tallow_request_plan.py",
    "version": "phase2-runner-v0",
    "python": "3.11.x"
  },
  "plan": {
    "path": "artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json",
    "sha256": "...",
    "schema_version": "tallow.request_plan.v1",
    "manifest_id": "example-product-listing-demo",
    "request_count": 2,
    "source_manifest": {
      "path": "configs/tallow/targets.v2.example.json",
      "sha256": "...",
      "schema_version": "tallow.target_manifest.v2"
    }
  },
  "mode": {
    "dry_run": false,
    "network_scope": "local",
    "mock_base_url": "http://127.0.0.1:18765",
    "concurrency": 4,
    "timeout_seconds": 5,
    "max_response_bytes": 1048576,
    "fail_on_unsupported": true
  },
  "summary": {
    "total": 2,
    "succeeded": 0,
    "failed": 0,
    "skipped": 2,
    "unsupported": 2,
    "duration_ms": 0
  },
  "gates": [
    {
      "name": "plan_schema",
      "status": "pass",
      "details": "schema_version is tallow.request_plan.v1"
    },
    {
      "name": "request_count",
      "status": "pass",
      "details": "request_count matches requests length"
    },
    {
      "name": "unsupported_semantics",
      "status": "fail",
      "details": "2 unsupported semantic records"
    },
    {
      "name": "network_scope",
      "status": "not_run",
      "details": "not evaluated because unsupported semantics failed closed"
    }
  ],
  "unsupported": [
    {
      "target_id": "example_products_html",
      "index": 0,
      "field": "browser_fallback.mode",
      "value": "reasoned",
      "reason": "browser fallback runtime is not implemented in phase2-runner-v0",
      "severity": "fatal"
    },
    {
      "target_id": "example_products_graphql",
      "index": 1,
      "field": "browser_fallback.mode",
      "value": "reasoned",
      "reason": "browser fallback runtime is not implemented in phase2-runner-v0",
      "severity": "fatal"
    }
  ],
  "requests": [
    {
      "index": 0,
      "target_id": "example_products_html",
      "method": "GET",
      "original_url": "https://example.com/products",
      "executed_url": null,
      "status": "unsupported",
      "attempts": 0,
      "duration_ms": 0,
      "http_status": null,
      "content_type": null,
      "bytes_read": 0,
      "response_sha256": null,
      "json_valid": null,
      "graphql": null,
      "error_kind": "unsupported_semantics",
      "error_message": "browser_fallback.mode reasoned is unsupported",
      "artifacts": {
        "body_path": null,
        "snippet_path": null,
        "headers_path": null
      }
    }
  ],
  "artifacts": {
    "output_dir": "/tmp/tallow-request-plan-run",
    "report_path": "/tmp/tallow-request-plan-run-report.json",
    "events_ndjson_path": "/tmp/tallow-request-plan-run/events.ndjson"
  }
}
```

For successful request entries, required per-request fields should include:

```json
{
  "index": 0,
  "target_id": "example_status",
  "method": "GET",
  "original_url": "https://example.com/status",
  "executed_url": "http://127.0.0.1:18765/status",
  "status": "success",
  "attempts": 1,
  "duration_ms": 12,
  "http_status": 200,
  "content_type": "application/json",
  "bytes_read": 64,
  "response_sha256": "...",
  "response_snippet": "{\"ok\":true,...}",
  "json_valid": true,
  "graphql": null,
  "error_kind": null,
  "error_message": null,
  "artifacts": {
    "body_path": "/tmp/tallow-request-plan-run/responses/000-example_status.body.json",
    "snippet_path": "/tmp/tallow-request-plan-run/responses/000-example_status.snippet.txt",
    "headers_path": "/tmp/tallow-request-plan-run/responses/000-example_status.headers.json"
  }
}
```

## Implementation algorithm

1. Parse CLI.
2. Load request-plan JSON.
3. Build initial report object with plan path/hash and CLI mode.
4. Validate top-level plan:
   - object;
   - `schema_version == tallow.request_plan.v1`;
   - `requests` non-empty array;
   - `request_count == len(requests)`.
5. Classify every request before network:
   - validate required fields;
   - detect unsupported semantics;
   - compute `executed_url` if `--mock-base-url` is provided;
   - validate local-only host/scheme using `urllib.parse`, `socket.getaddrinfo`, and `ipaddress.ip_address(...).is_loopback`.
6. If any fatal unsupported records exist and `--fail-on-unsupported` is set:
   - mark every unsupported request as `unsupported`;
   - write report;
   - exit `2` with no network I/O.
7. If any local-only policy gate fails before execution:
   - write report;
   - exit `4` with no network I/O.
8. If `--dry-run`:
   - write report;
   - exit `0` if all gates passed, otherwise the matching non-zero code.
9. Execute supported requests with `ThreadPoolExecutor(max_workers=concurrency)`.
10. For each request attempt:
    - construct `urllib.request.Request`;
    - encode JSON body if present;
    - apply headers;
    - use `urllib.request.urlopen(..., timeout=timeout_seconds)`;
    - bound reads with `max_response_bytes + 1` and fail if exceeded;
    - classify HTTP 429/5xx as retryable only if retry policy says so;
    - sleep based on `backoff_ms` between attempts.
11. Write response artifacts according to `artifact_policy`.
12. Write `events.ndjson` as optional append-only per-request execution records.
13. Write final JSON report with sorted keys and trailing newline.
14. Exit `0` if all executed supported requests succeeded; otherwise `3`.

## Test design

Add `tests/test_phase2_request_plan_runner.py` using stdlib `unittest` only.

The test file should embed a local mock server using `ThreadingHTTPServer` with these endpoints:

- `GET /json`: returns JSON and echoes path/headers.
- `POST /echo-json`: returns parsed JSON body, content type, and selected headers.
- `POST /graphql`: returns `{ "data": { "ok": true }, "operationName": ... }` and records query/variables.
- `GET /retry-then-ok`: returns 500 on first hit and 200 on second hit.
- `GET /too-large`: returns a body larger than the configured max.
- any method/path increments a hit counter so fail-closed tests can assert no network I/O happened.

Minimum tests:

1. `test_dry_run_validates_get_only_plan_without_network`
   - uses safe GET fixture;
   - `--dry-run`;
   - asserts exit 0, no server hits, report schema and gates pass.

2. `test_executes_local_mock_get_with_base_override`
   - uses safe GET fixture;
   - `--mock-base-url` rewrites `https://example.com/status` to loopback;
   - asserts HTTP 200, `json_valid=true`, response hash/snippet, and original/executed URLs in report.

3. `test_executes_post_json_body`
   - temp request-plan with POST `body.kind=json`;
   - mock asserts body was received as JSON and `Content-Type: application/json`.

4. `test_executes_inline_graphql_post_json`
   - temp request-plan with POST JSON body containing `query` and `variables` plus `graphql.operation_name`;
   - mock asserts operation name/variables are preserved.

5. `test_per_target_headers_are_sent`
   - temp request-plan with header `X-Per-Target: 1`;
   - mock echoes header;
   - report captures request success.

6. `test_retry_http_5xx_then_success`
   - temp request-plan with retry policy allowing `http_5xx` and `max_attempts=2`;
   - mock returns 500 then 200;
   - assert attempts=2 and status success.

7. `test_unsupported_auth_ref_fails_closed_before_network`
   - temp request-plan includes `auth_ref`;
   - run with `--fail-on-unsupported`;
   - assert exit 2, no server hits, unsupported record for `auth_ref`.

8. `test_unsupported_browser_fallback_reasoned_fails_closed_before_network`
   - use `targets.v2.example.request-plan.v1.json` or temp minimal equivalent;
   - assert exit 2 and no network.

9. `test_unsupported_body_kind_form_fails_closed_before_network`
   - temp request-plan uses `body.kind=form`;
   - assert exit 2 and no network.

10. `test_local_scope_rejects_external_url_without_mock_base`
    - safe GET plan points to `https://example.com/status` with no `--mock-base-url`;
    - assert exit 4 and no network.

11. `test_response_too_large_fails_request`
    - mock returns body over `--max-response-bytes`;
    - assert exit 3, request status failure, error kind `response_too_large`.

12. `test_report_shape_is_stable_for_success_and_fail_closed`
    - assert required top-level keys and per-request keys exist for both success and unsupported reports.

## Validation/gate commands

After implementation, run these exact gates from `/mnt/Personal/Nixe`:

```text
python3 -m py_compile scripts/run_tallow_request_plan.py tests/test_phase2_request_plan_runner.py
```

```text
python3 -m unittest tests.test_phase2_request_plan_runner -v
```

```text
python3 -m unittest tests.test_phase2_request_plan_builder tests.test_phase2_request_plan_runner -v
```

Optional manual local GET smoke using the existing GET-only line246 server:

Terminal 1:

```text
python3 scripts/line246_mock_server.py --host 127.0.0.1 --port 18765 --delay-ms 0
```

Terminal 2:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json \
  --mock-base-url http://127.0.0.1:18765 \
  --report /tmp/tallow-request-plan-run-report.json \
  --output-dir /tmp/tallow-request-plan-run \
  --network-scope local \
  --concurrency 2 \
  --timeout-seconds 5 \
  --max-response-bytes 1048576 \
  --fail-on-unsupported
```

Report sanity check without `jq`:

```text
python3 - <<'PY'
import json
from pathlib import Path
report = json.loads(Path('/tmp/tallow-request-plan-run-report.json').read_text())
required = {'schema_version','passed','exit_code','runner','plan','mode','summary','gates','unsupported','requests','artifacts'}
missing = required - set(report)
assert not missing, missing
assert report['schema_version'] == 'tallow.request_plan_run_report.v1'
assert report['summary']['total'] == len(report['requests'])
print('report ok:', report['passed'], report['summary'])
PY
```

Fail-closed gate against the current v2 example with reasoned browser fallback:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json \
  --mock-base-url http://127.0.0.1:18765 \
  --report /tmp/tallow-request-plan-run-failclosed-report.json \
  --output-dir /tmp/tallow-request-plan-run-failclosed \
  --network-scope local \
  --fail-on-unsupported
```

Expected:

```text
exit 2
report contains unsupported records for browser_fallback.mode reasoned
mock server hit count remains 0
```

## Recommended serial edits

1. Add `scripts/run_tallow_request_plan.py` with CLI, validation/classification, local-only URL checks, fail-closed report emission, and GET execution only.
2. Add `tests/test_phase2_request_plan_runner.py` with dry-run, GET success, external URL refusal, and unsupported browser/auth fail-closed tests.
3. Extend the runner to POST JSON and inline GraphQL POST.
4. Extend tests to cover POST JSON, GraphQL, per-target headers, retry, response-size cap, and artifact policy.
5. Add docs in `docs/operations/tallow-request-plan-runner.md` only after tests pass.
6. Only after this local/mock slice is green, decide whether to add a separate Rust integration path or production/live runner. Do not conflate local/mock proof with live scraping readiness.

## Blockers / risks

- No direct request-plan runner exists today; current artifacts only prove producer and legacy downgrade behavior.
- Existing mock servers are GET-only, so POST/GraphQL verification needs a new test mock or test-embedded server.
- `targets.v2.example.request-plan.v1.json` contains `browser_fallback.mode=reasoned`; a minimal non-browser runner must fail closed and should not partially execute it.
- `auth_ref` has no local vault/auth contract in the inspected Phase 2 artifacts; must fail closed until an explicit auth map/vault adapter exists.
- `graphql.query_ref` is present in schema but not exercised by current artifacts; a stdlib runner can support inline GraphQL JSON first and reject query refs until resolver semantics are specified.
- Compliance/robots metadata can be recorded in local/mock mode but not production-proven. Do not claim BLK-008 production compliance from local mock runs.
- Generated personal_database request-plan artifact uses `pii_policy=business_contact_only`, which does not match the inspected v2 schema enum. Future schema gates may need either schema update or artifact normalization.

## Confidence

High for the recommended minimal stdlib Python runner shape and gates. The inspected producer artifacts are stable enough to drive local/mock execution, and a local GET mock probe succeeded. Confidence is lower for any broader live/runtime/browser claim because browser fallback, auth, robots enforcement, and production policy semantics remain intentionally out of scope for this minimal runner slice.
