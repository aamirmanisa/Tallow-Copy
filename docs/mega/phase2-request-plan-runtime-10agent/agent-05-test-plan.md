# Agent 05 - Request-plan runner TDD test plan and fixtures

Timestamp: 2026-06-12

## Scope

Report-only audit for the next BLK-008 slice: tests and fixtures for a Linux-native request-plan runner that directly consumes `tallow.request_plan.v1` artifacts.

I did not edit source, tests, scripts, configs, or artifacts. This report identifies the minimal RED tests that should be added before implementing the runner.

## Current state

Evidence classification:

- Docs-present: `docs/operations/tallow-request-plan-builder.md` documents the request-plan builder and explicitly says runtime request-plan execution is still pending.
- Source-present: `scripts/build_tallow_request_plan.py` exists and emits `tallow.request_plan.v1` plus optional guarded legacy TL output.
- Test-present: `tests/test_phase2_request_plan_builder.py` exists and uses stdlib `unittest`, `tempfile.TemporaryDirectory`, `subprocess.run`, and `sys.executable`.
- Runtime runner source-present: not found. Under `scripts/`, only `scripts/build_tallow_request_plan.py` and PowerShell `scripts/prepare_tallow_run_config.ps1` match request/plan/run naming. There is no Linux-native request-plan runner script yet.
- Runtime-verified for runner: not present. Existing tests verify producer-side plan building and legacy downgrade refusal only.

Important boundary already documented in the repo:

- Request plans preserve `target_id`, `url`, `method`, merged headers, `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, inherited/target `browser_fallback`, `artifact_policy`, `retry`, tags, and compliance.
- Legacy TL output is a downgrade transport only.
- Full request-plan runtime execution of method/body/GraphQL/auth/browser fallback/artifact policy is pending.

## Existing test style to follow

Use the existing Python stdlib unittest pattern from `tests/test_phase2_request_plan_builder.py`:

- Test file name: `tests/test_phase2_request_plan_runner.py`.
- `unittest.TestCase` class.
- `tempfile.TemporaryDirectory()` for all generated plans/reports.
- `subprocess.run([sys.executable, str(SCRIPT), ...], cwd=ROOT, text=True, stdout=PIPE, stderr=PIPE, check=False)`.
- JSON fixtures generated inside the test from Python dictionaries, not shared mutable repo artifacts.
- Assertions on exit code, report JSON, absence/presence of output files, and key stderr/stdout messages.

The current builder test gate passes:

```text
python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Output observed:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.159s

OK
```

## Fixture recommendation

### Preferred fixture: in-test loopback echo server

Add a small test-local `ThreadingHTTPServer` fixture inside `tests/test_phase2_request_plan_runner.py` instead of depending on an external daemon. It should:

- Bind to `127.0.0.1` on port `0` and expose the selected port to the test.
- Support `GET` and `POST`.
- Record every request in a thread-safe list with:
  - method;
  - path;
  - headers;
  - raw body bytes decoded as UTF-8;
  - parsed JSON body when possible.
- Reply with deterministic JSON, for example:
  - `{"ok": true, "method": "GET", "path": "/status"}` for GET;
  - `{"ok": true, "method": "POST", "path": "/graphql", "json": ...}` for POST.
- Suppress default HTTP server logging.
- Shut down and join its thread in `addCleanup`/context manager teardown.

Reason: the runner tests need to prove no request is made for dry-run, unsupported, and external-network-blocked cases. A test-local server with a request log makes that assertion easy and deterministic.

### Existing `scripts/line246_mock_server.py`

`line246_mock_server.py` is useful as evidence that the repo already has a lightweight stdlib local server pattern, but it is not sufficient as the primary runner fixture because it currently:

- supports only `GET`;
- does not echo request headers;
- does not support or inspect POST bodies;
- does not expose an in-process request log to assert zero network calls.

Do not extend it just for the first RED tests unless the implementation wants a reusable script fixture later. The minimal TDD path is a self-contained unittest fixture.

## Proposed runner CLI contract for tests

The tests need a concrete command contract before implementation. Recommended minimal CLI:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan <path-to-tallow.request_plan.v1.json> \
  --report-path <path-to-run-report.json> \
  [--dry-run] \
  [--allow-external-network]
```

Default safety policy for the first runtime slice:

- Allow only loopback URLs by default: `127.0.0.1`, `localhost`, and possibly `[::1]`.
- Refuse external hosts unless `--allow-external-network` is explicitly supplied. The initial tests should not use `--allow-external-network`.
- Support only:
  - `GET` without body;
  - `POST` with `body.kind == "json"` and `content_type == "application/json"`;
  - GraphQL metadata as report metadata only when represented by a normal JSON POST body.
- Fail closed before making any request if a plan contains unsupported runtime fields:
  - `auth_ref`;
  - `browser_fallback.mode` other than absent or `never`;
  - `artifact_policy` other than absent;
  - methods outside the first-slice support set;
  - non-loopback URL without explicit opt-in.

Recommended exit codes:

- `0`: all supported requests either executed successfully or dry-run report generated successfully.
- `1`: invalid input, malformed JSON, wrong schema, missing plan/report path, report write failure.
- `2`: valid request plan refused by safety/runtime policy before execution, such as unsupported auth/browser/artifact policy or external-network-disabled.

Recommended run report schema name:

```text
tallow.request_plan_run_report.v1
```

Minimal report fields tests should require:

```json
{
  "schema_version": "tallow.request_plan_run_report.v1",
  "passed": true,
  "dry_run": false,
  "plan": {
    "path": "...",
    "schema_version": "tallow.request_plan.v1",
    "request_count": 1
  },
  "summary": {
    "planned": 1,
    "executed": 1,
    "succeeded": 1,
    "failed": 0,
    "blocked": 0
  },
  "requests": [
    {
      "target_id": "local_status",
      "url": "http://127.0.0.1:<port>/status",
      "method": "GET",
      "status": "succeeded",
      "http_status": 200,
      "body_len": 42,
      "is_graphql": false,
      "blocked_reasons": []
    }
  ]
}
```

The exact field names can still change, but the tests should lock the safety semantics, not cosmetic report formatting.

## Minimal RED test plan

### 1. Dry-run report does not execute network

Future test name:

```text
test_dry_run_writes_report_without_hitting_local_server
```

Fixture:

- Start the in-test loopback echo server.
- Write a request plan with two supported loopback requests:
  - `GET http://127.0.0.1:<port>/status`;
  - `POST http://127.0.0.1:<port>/graphql` with JSON body and GraphQL metadata.

Command:

```text
python3 scripts/run_tallow_request_plan.py --plan <plan> --report-path <report> --dry-run
```

Expected initial RED before implementation:

- Script missing or command exits non-zero.

Expected GREEN behavior:

- Exit `0`.
- Report exists.
- `schema_version == "tallow.request_plan_run_report.v1"`.
- `dry_run is true`.
- `summary.planned == 2`.
- `summary.executed == 0`.
- Each request status is `planned` or `dry_run` and includes method/url/target_id.
- Server request log length is `0`.

Why this test matters:

- Establishes report shape before runtime implementation.
- Proves dry-run is truly non-executing, not just suppressing output persistence.

### 2. GET local execution

Future test name:

```text
test_get_loopback_request_executes_and_records_http_status
```

Fixture:

- Start the loopback echo server.
- Write a request plan with one request:
  - `target_id: local_status`;
  - `method: GET`;
  - `url: http://127.0.0.1:<port>/status?x=1`;
  - simple headers such as `Accept: application/json` and `User-Agent: TallowBot/phase2-runner-test`;
  - compliance metadata copied from builder tests.

Command:

```text
python3 scripts/run_tallow_request_plan.py --plan <plan> --report-path <report>
```

Expected GREEN behavior:

- Exit `0`.
- Server request log length is `1`.
- Recorded method is `GET`.
- Recorded path is `/status?x=1`.
- Report `summary.executed == 1`, `succeeded == 1`, `failed == 0`, `blocked == 0`.
- Request report row has:
  - `target_id == "local_status"`;
  - `method == "GET"`;
  - `http_status == 200`;
  - `body_len > 0`;
  - no blocked reasons.

Why this test matters:

- Proves the runner consumes the JSON request plan directly, not only the legacy TL URL downgrade.
- Gives the implementation a smallest working execution path.

### 3. POST JSON body and GraphQL local execution

Future test name:

```text
test_post_json_graphql_loopback_request_sends_body_and_reports_graphql
```

Fixture:

- Start the loopback echo server.
- Write a request plan with one request:

```json
{
  "target_id": "local_graphql",
  "url": "http://127.0.0.1:<port>/graphql",
  "method": "POST",
  "headers": {
    "Accept": "application/json"
  },
  "body": {
    "kind": "json",
    "value": {
      "query": "query Products($limit:Int!){ products(limit:$limit){ name } }",
      "variables": {"limit": 2}
    },
    "content_type": "application/json",
    "redaction": "hash"
  },
  "graphql": {
    "operation_type": "query",
    "operation_name": "Products",
    "variables": {"limit": 2}
  },
  "compliance": {"...": "..."}
}
```

Command:

```text
python3 scripts/run_tallow_request_plan.py --plan <plan> --report-path <report>
```

Expected GREEN behavior:

- Exit `0`.
- Server request log length is `1`.
- Recorded method is `POST`.
- Recorded path is `/graphql`.
- Recorded `Content-Type` includes `application/json`.
- Parsed body equals the JSON `body.value` from the request plan.
- Report request row has:
  - `target_id == "local_graphql"`;
  - `method == "POST"`;
  - `http_status == 200`;
  - `is_graphql is true`;
  - `graphql.operation_name == "Products"` or equivalent report metadata;
  - body is not stored in cleartext if redaction policy is represented. A hash or length is acceptable for first slice.

Why this test matters:

- This is the key runtime proof missing from the legacy `http.batch` path: method and body semantics must survive into execution.
- Confirms GraphQL remains ordinary JSON POST execution plus metadata, not a special external dependency.

### 4. Unsupported browser/auth/artifact fields fail closed before execution

Future test name:

```text
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests
```

Fixture:

- Start the loopback echo server.
- Write one request plan containing otherwise valid loopback targets, but with three unsupported cases. This can be one plan with three requests if the runner validates the whole plan before executing anything, or three subtests with one request each:
  - `browser_fallback: {"mode": "reasoned", "reasons": ["requires_javascript"]}`;
  - `auth_ref: "vault://phase2/test"`;
  - `artifact_policy: {"capture_body": "redacted", "screenshots": "on_fallback_failure", "har": "on_fallback_failure"}`.

Command:

```text
python3 scripts/run_tallow_request_plan.py --plan <plan> --report-path <report>
```

Expected GREEN behavior:

- Exit `2`.
- Report exists even on refusal.
- `passed is false`.
- `summary.executed == 0`.
- `summary.blocked >= 1`.
- Blocked reasons mention the exact unsupported fields:
  - `browser_fallback`;
  - `auth_ref`;
  - `artifact_policy`.
- Server request log length is `0`.
- Stderr includes a concise fail-closed message, for example: `request plan refused: unsupported runtime fields`.

Why this test matters:

- Prevents a dangerous partial implementation from silently ignoring policy/security fields and performing a raw fetch anyway.
- Preserves the existing builder's fail-fast downgrade philosophy at runtime.

### 5. No external network by default

Future test name:

```text
test_external_network_is_blocked_by_default_before_any_request
```

Fixture:

- No external server is started.
- Optional: start the local echo server and include a local request after the external request to prove all-or-nothing preflight validation prevents partial execution.
- Write a request plan with a non-loopback URL such as `https://example.com/` or reserved documentation address `http://198.51.100.10/should-not-connect`.

Command:

```text
python3 scripts/run_tallow_request_plan.py --plan <plan> --report-path <report>
```

Expected GREEN behavior:

- Exit `2`.
- Report exists.
- `summary.executed == 0`.
- Request status is `blocked`.
- Blocked reason includes `external_network_disabled` or equivalent.
- If a local server was started for a mixed plan, its request log length remains `0`.
- Test must set a subprocess timeout so a buggy implementation cannot hang on DNS/connect.

Why this test matters:

- Aligns the next slice with the sweep rule: prefer local/mock tests and do not run live external scraping.
- Makes default runtime behavior safe on developer machines and CI.

## Shared fixture builders

Recommended helpers inside `tests/test_phase2_request_plan_runner.py`:

```text
write_json(path: Path, data: dict) -> None
base_plan(requests: list[dict]) -> dict
compliance() -> dict
run_runner(*args: str, timeout: float = 5.0) -> subprocess.CompletedProcess[str]
loopback_url(server, path: str) -> str
```

`base_plan()` should write the runner input shape directly, not a target manifest. Minimal plan:

```json
{
  "schema_version": "tallow.request_plan.v1",
  "manifest_id": "runner-test",
  "request_count": 1,
  "requests": [
    {
      "index": 0,
      "target_id": "local_status",
      "url": "http://127.0.0.1:<port>/status",
      "method": "GET",
      "headers": {"Accept": "application/json"},
      "compliance": {
        "source_authority": "public_web",
        "purpose": "phase2_runner_test",
        "legal_basis": "legitimate_interest",
        "pii_policy": "no_pii_expected",
        "retention_days": 7,
        "robots_mode": "strict"
      }
    }
  ],
  "legacy_http_batch": {
    "compatible": false,
    "blocked_reasons": [],
    "headers": {},
    "target_urls": []
  },
  "status_boundary": "test fixture"
}
```

Do not build these tests by invoking `scripts/build_tallow_request_plan.py`; direct plan fixtures keep runner failures focused on runner behavior.

## Recommended serial edits

1. Add `tests/test_phase2_request_plan_runner.py` with the five RED tests above and an in-test loopback echo server fixture.
2. Run only the new test file and confirm RED because `scripts/run_tallow_request_plan.py` does not exist yet.
3. Implement the smallest stdlib runner in `scripts/run_tallow_request_plan.py`:
   - parse plan/report/dry-run args;
   - validate schema and preflight support policy across the full plan before any request;
   - default-deny external network;
   - support GET loopback;
   - support POST JSON loopback;
   - write a deterministic report for dry-run, success, and fail-closed refusal.
4. Re-run the new test file until GREEN.
5. Re-run the existing builder tests to guard producer behavior.
6. Add docs only after tests pass; avoid changing legacy PowerShell launchers in this slice.

## Validation/gate commands

Initial RED gate after adding tests:

```bash
cd /mnt/Personal/Nixe
python3 -m unittest tests.test_phase2_request_plan_runner -v
```

Expected initial failure reason:

```text
scripts/run_tallow_request_plan.py does not exist
```

GREEN gate after implementation:

```bash
cd /mnt/Personal/Nixe
python3 -m unittest tests.test_phase2_request_plan_runner -v
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 -m py_compile scripts/run_tallow_request_plan.py scripts/build_tallow_request_plan.py
```

Optional smoke after runner implementation, still local only:

```bash
cd /mnt/Personal/Nixe
python3 scripts/run_tallow_request_plan.py \
  --plan <temp-or-artifact-local-loopback-plan> \
  --report-path <temp-run-report.json> \
  --dry-run
```

Do not run live external scraping or benchmark/full scrape scripts for this slice.

## Commands run and outputs

Command:

```bash
printf '%s\n' '--- scoped git status ---'; git -C /mnt/Personal/Nixe status --short -- docs/mega/phase2-request-plan-runtime-10agent/agent-05-test-plan.md tests/test_phase2_request_plan_builder.py scripts/build_tallow_request_plan.py scripts/line246_mock_server.py docs/operations/tallow-request-plan-builder.md artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json; printf '%s\n' '--- existing request plan runner scripts ---'; python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for p in sorted(root.joinpath('scripts').glob('*request*plan*')):
    print(p.relative_to(root))
for p in sorted(root.joinpath('scripts').glob('*run*')):
    if 'request' in p.name or 'tallow' in p.name:
        print(p.relative_to(root))
PY
printf '%s\n' '--- existing unittest gate ---'; cd /mnt/Personal/Nixe && python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Output:

```text
--- scoped git status ---
?? docs/operations/tallow-request-plan-builder.md
?? scripts/build_tallow_request_plan.py
?? scripts/line246_mock_server.py
?? tests/test_phase2_request_plan_builder.py
--- existing request plan runner scripts ---
scripts/build_tallow_request_plan.py
scripts/prepare_tallow_run_config.ps1
--- existing unittest gate ---
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.159s

OK
```

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import json
root=Path('/mnt/Personal/Nixe')
files=[
 'artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json',
 'artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json',
 'artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json',
]
print('--- request-plan artifact probe ---')
for rel in files:
    p=root/rel
    data=json.loads(p.read_text())
    print(rel)
    print('  schema=', data.get('schema_version'))
    if 'requests' in data:
        print('  request_count=', data.get('request_count'))
        print('  methods=', [r.get('method') for r in data.get('requests', [])])
        print('  compatible=', data.get('legacy_http_batch',{}).get('compatible'))
        print('  blocked_count=', len(data.get('legacy_http_batch',{}).get('blocked_reasons', [])))
        print('  fields=', sorted({k for r in data.get('requests', []) for k in r}))
    if 'legacy_tl' in data:
        print('  report_passed=', data.get('passed'))
        print('  report_legacy_emitted=', data.get('legacy_tl',{}).get('emitted'))
PY
```

Output:

```text
--- request-plan artifact probe ---
artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json
  schema= tallow.request_plan.v1
  request_count= 2
  methods= ['GET', 'GET']
  compatible= True
  blocked_count= 0
  fields= ['browser_fallback', 'compliance', 'headers', 'index', 'method', 'target_id', 'url']
artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
  schema= tallow.request_plan.v1
  request_count= 2
  methods= ['GET', 'POST']
  compatible= False
  blocked_count= 8
  fields= ['artifact_policy', 'body', 'browser_fallback', 'compliance', 'extraction_schema_ref', 'graphql', 'headers', 'index', 'method', 'retry', 'tags', 'target_id', 'url']
artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json
  schema= tallow.request_plan_report.v1
  report_passed= False
  report_legacy_emitted= False
```

## Blockers / risks

- No request-plan runner exists yet; the first test run should intentionally fail RED.
- `scripts/line246_mock_server.py` is GET-only and has no request log, so it should not be the only fixture for the runner tests.
- Report schema for runner execution is not defined elsewhere; the first test slice should define only the minimal stable fields needed for safety and observability.
- All-or-nothing preflight is important. If the runner executes earlier supported requests before discovering a later unsupported/auth/browser/artifact/external target, the fail-closed tests should fail.
- External network blocking must happen before DNS/connect. Use loopback fixtures and subprocess timeouts to avoid accidental hangs.
- Current relevant files are untracked in the dirty worktree per scoped status; do not reset/stash/revert them.

## Confidence

High for the recommended test shape and fixtures. The existing builder tests and artifacts clearly show the missing runtime boundary. Medium on exact runner report field names because no runner/report schema exists yet; the proposed fields are intentionally minimal and can be refined during the RED test commit.
