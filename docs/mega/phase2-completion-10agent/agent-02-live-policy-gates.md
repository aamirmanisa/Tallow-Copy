# Agent 02 - BLK-008 live/external request-plan policy gate design

Timestamp: 2026-06-12
Workspace: `/mnt/Personal/Nixe`
Scope: audit and test-first design only. No live external scraping was run. No source edits were made by this agent.

## Files inspected

- `scripts/run_tallow_request_plan.py`
- `tests/test_phase2_request_plan_runner.py`
- `scripts/build_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.v2.example.json`
- `docs/operations/tallow-request-plan-runner.md`
- `docs/mega/phase2-request-plan-runtime-10agent/agent-01-request-plan-contract-audit.md`

## Verification run

Command:

```text
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_phase2_request_plan_runner -v
```

Output:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 5 tests in 2.654s

OK
```

## Current runner boundary

Current `scripts/run_tallow_request_plan.py` already has the right safety default:

- `--network-scope` has `choices=["local"]` only.
- non-loopback URLs are refused in `prepare_requests()` with `external_network_disabled`.
- `--mock-base-url` can rewrite original external-looking URLs to loopback while preserving path/query.
- unsupported semantics are collected before network I/O; if any unsupported records exist, the whole plan exits `2` and no request is sent.
- dry-run writes a report with `status=planned` and `executed=0`.

The existing test `test_external_network_is_blocked_by_default_before_any_request` proves default fail-closed external blocking and that a later loopback request is not attempted after an external URL appears.

Current missing pieces for live/external readiness:

1. The request plan does not embed source manifest `policy`; it only carries `source_manifest.path` and `source_manifest.sha256`.
2. The runner does not load or verify the source target manifest before execution.
3. The runner does not enforce target-manifest policy fields: `allowlist`, `denylist`, `robots`, `rate_limits`, `approval_mode`, or compliance approval fields.
4. There is no explicit live/external flag or report mode that distinguishes local execution from live preflight.
5. Robots handling and rate limits are not represented as a preflight gate result.

## Target manifest governance fields available today

From `schemas/tallow/target-manifest-v2.schema.json`:

Top-level required fields:

- `schema_version == "tallow.target_manifest.v2"`
- `manifest_id`
- `targets`
- `policy`

Target required fields:

- `id`
- `url`
- `method`
- `compliance`

Target compliance required fields:

- `source_authority`: `public_web`, `owned_system`, `licensed_api`, `user_provided`, or `unknown`
- `purpose`: non-empty string
- `legal_basis`: `legitimate_interest`, `contract`, `consent`, `public_task`, `research`, or `unknown`
- `pii_policy`: `no_pii_expected`, `redact`, `allow_with_approval`, or `block`
- `retention_days`: integer >= 1
- `robots_mode`: `strict`, `advisory`, or `off`

Target compliance optional fields:

- `requires_approval`: boolean
- `approval_ref`: string

Top-level policy required fields:

- `allowlist`: selector with `domains` and/or `url_patterns`
- `denylist`: selector with `domains` and/or `url_patterns`
- `robots`: object requiring `mode` in `strict`, `advisory`, `off`
- `rate_limits`: object

Top-level policy optional fields:

- `cost_budget`
- `approval_mode`: `none`, `required_for_sensitive`, or `always`

Example policy in `configs/tallow/targets.v2.example.json` uses:

- `allowlist.domains=["example.com"]`
- `allowlist.url_patterns=["https://example.com/*"]`
- `denylist.url_patterns=["https://example.com/admin/*", "https://example.com/private/*"]`
- `robots.mode="strict"`
- `rate_limits.per_domain.example.com.requests_per_minute=60`
- `rate_limits.per_domain.example.com.concurrent=4`
- `rate_limits.per_domain.example.com.cooldown_ms=250`
- `approval_mode="required_for_sensitive"`

## Smallest safe policy gate to implement next

Implement this as a preflight-only gate first. It can advance BLK-008 without live scraping because every new behavior is validated by static/local tests and dry-run reports.

### CLI contract

Keep the current default local/mock-only behavior unchanged.

Add exactly one explicit live-intent switch and one mode value:

```text
--network-scope {local,live}
--live-policy-preflight
```

Rules:

- Default remains `--network-scope local`; no external URL may execute.
- `--network-scope live` must require `--live-policy-preflight` in the first implementation.
- With `--network-scope live --live-policy-preflight`, the runner loads policies and writes a policy report but still executes zero requests.
- Do not add live HTTP execution in this slice. The preflight may classify requests as `live_preflight_passed`, `blocked`, or `planned`, but summary must keep `executed=0`.
- A later implementation can add a second explicit flag such as `--execute-live`; this audit does not recommend adding it now.

This gives the team a truthful BLK-008 advancement: live/external request-plan policy gates exist and are tested, but live scraping remains out of scope.

### Source manifest loading

Before `prepare_requests()` allows live preflight, load the source manifest from `plan["source_manifest"]`:

1. Resolve `source_manifest.path` relative to repo root unless absolute.
2. Require the file to exist.
3. Compute SHA-256 and require it to match `source_manifest.sha256`.
4. Require `schema_version == "tallow.target_manifest.v2"`.
5. Require `manifest_id` to match `plan["manifest_id"]`.
6. Require target ids/URLs/methods to match the request plan, or at minimum require every plan `target_id` to exist in the source manifest with the same URL.
7. Extract `policy` from the source manifest.

If any source-manifest check fails, fail closed before network I/O with a gate named `source_manifest_policy` or `source_manifest_integrity` and exit `2`.

### Policy evaluation order

Evaluate every request before any network I/O. Any fatal request blocks the whole plan in this slice.

Order:

1. Shape/source-manifest integrity.
2. Existing unsupported runtime semantics.
3. Live intent: `network_scope=live` requires `live_policy_preflight=True`.
4. Denylist.
5. Allowlist.
6. Compliance.
7. Robots.
8. Rate limits.
9. Final live preflight summary.

Rationale: denylist must override allowlist; compliance/robots/rate-limits are only meaningful after the target is confirmed in policy scope.

### Allowlist/denylist semantics

Inputs:

- top-level `policy.allowlist.domains`
- top-level `policy.allowlist.url_patterns`
- top-level `policy.denylist.domains`
- top-level `policy.denylist.url_patterns`

Minimum matching rules:

- Hostnames are case-insensitive.
- Exact domain `example.com` matches `example.com` only.
- Wildcard domain `*.example.com` matches subdomains such as `api.example.com`, not bare `example.com` unless the bare domain is also present.
- URL patterns use shell-style wildcard matching via stdlib `fnmatch.fnmatchcase()` against the full URL string.
- Query strings are included in URL-pattern matching because request URLs include query parameters.

Fatal block codes:

- `policy_denylist_match`: request matches any denylist selector.
- `policy_not_allowlisted`: request matches no allowlist selector.
- `policy_allowlist_empty`: allowlist has neither domains nor URL patterns.

Report evidence per request:

```json
{
  "name": "policy_allowlist_denylist",
  "status": "pass|fail",
  "details": "...",
  "matches": {
    "allowlist": ["domains:example.com"],
    "denylist": []
  }
}
```

### Compliance gate

Use request-level `compliance`, because that is copied into `tallow.request_plan.v1` and emitted into request artifacts today.

Fatal blocks:

- missing compliance object or required compliance key: `missing_compliance`
- `source_authority == "unknown"`: `unknown_source_authority`
- `legal_basis == "unknown"`: `unknown_legal_basis`
- `pii_policy == "block"`: `pii_policy_block`
- `pii_policy == "allow_with_approval"` without `requires_approval=true` and a non-empty `approval_ref`: `missing_pii_approval`
- `requires_approval == true` without a non-empty `approval_ref`: `missing_required_approval`
- top-level `policy.approval_mode == "always"` and request has no non-empty `approval_ref`: `missing_policy_approval`
- top-level `policy.approval_mode == "required_for_sensitive"` and request is sensitive (`pii_policy != "no_pii_expected"` or `auth_ref` present) without `approval_ref`: `missing_sensitive_approval`

Non-fatal warnings in preflight report:

- `robots_mode == "off"` should be reported as warning unless top-level `policy.robots.mode == "off"`; the smallest safe default can make this fatal for live preflight if the team wants strict-only.
- very long `retention_days` can be reported but should not be invented as a hard limit unless a repo policy defines a limit.

### Robots gate

Do not fetch live robots.txt in this slice. A network fetch would make this a live external request.

Smallest truthful implementation:

- Add no live robots fetch.
- Require strict robots intent for live preflight by checking metadata only.
- For `policy.robots.mode == "strict"`, require each request `compliance.robots_mode == "strict"`.
- For `policy.robots.mode == "advisory"`, allow `strict` or `advisory`, but record a warning for `advisory`.
- For `policy.robots.mode == "off"`, require approval for live preflight or block by default in this first implementation.

Fatal block codes:

- `robots_mode_mismatch`: target compliance robots mode is weaker than top-level policy.
- `robots_off_requires_approval`: robots off in live preflight without approval.
- `robots_not_checked`: if the implementation is tempted to claim robots allow/deny without a cached robots artifact. Do not claim robots allow until a future slice implements cached or live robots evaluation.

Report wording must be precise:

- Allowed wording: `robots intent preflight passed: strict mode required; no robots.txt fetched in this slice`.
- Forbidden wording: `robots.txt allowed this URL` unless a real robots evaluator has checked a fetched or cached robots file.

### Rate-limit gate

Do not sleep or schedule live requests in this slice. Validate that a policy budget exists for every host.

Inputs from current example shape:

- `policy.rate_limits.per_domain.<host>.requests_per_minute`
- `policy.rate_limits.per_domain.<host>.concurrent`
- `policy.rate_limits.per_domain.<host>.cooldown_ms`
- optionally `policy.rate_limits.per_domain.default`
- optionally `policy.rate_limits.per_ip_pool.default`

Minimum validation:

- Every live-preflight host must have either exact `per_domain[host]`, wildcard domain budget, or `per_domain.default`.
- `requests_per_minute`, if present, must be integer > 0.
- `concurrent`, if present, must be integer >= 1.
- `cooldown_ms`, if present, must be integer >= 0.
- If no budget fields are present for a host, block.
- If `concurrent > args.concurrency` is not a violation; the runner can cap execution later. If `args.concurrency > budget.concurrent`, preflight should record that live execution would be capped or block future execution until capped. In preflight-only mode, warning is enough.

Fatal block codes:

- `missing_rate_limit_budget`
- `invalid_rate_limit_budget`

Report evidence per host:

```json
{
  "host": "example.com",
  "budget_source": "per_domain.example.com",
  "requests_per_minute": 60,
  "concurrent": 4,
  "cooldown_ms": 250
}
```

### Report shape additions

Keep `tallow.request_plan_run_report.v1` stable if possible by adding fields under existing top-level `mode`, `gates`, `unsupported`, and request rows.

Recommended additions:

```json
"mode": {
  "network_scope": "live",
  "live_policy_preflight": true,
  "mock_base_url": null,
  "fail_on_unsupported": true
}
```

Top-level gate example:

```json
{
  "name": "live_policy_preflight",
  "status": "pass",
  "details": "2 live request(s) passed preflight; no external requests executed",
  "policy_source": {
    "path": "configs/tallow/targets.v2.example.json",
    "sha256_verified": true,
    "schema_version": "tallow.target_manifest.v2"
  }
}
```

Request row examples:

```json
{
  "status": "planned",
  "attempts": 0,
  "http_status": null,
  "error_kind": "none",
  "policy_preflight": {
    "status": "pass",
    "allowlist": ["domains:example.com"],
    "denylist": [],
    "robots": {"mode": "strict", "checked": false},
    "rate_limit": {"budget_source": "per_domain.example.com"},
    "compliance": {"approval_required": false}
  }
}
```

Blocked rows should keep existing `blocked_reasons[]` shape and use `status="blocked"`, `attempts=0`, `executed_url=null`.

### Exit codes

Use existing semantics where possible:

- `0`: local dry-run/local execution succeeded, or live policy preflight passed with zero executed requests.
- `1`: malformed invocation/input/output error.
- `2`: unsupported semantics or policy preflight failure, with zero executed requests.
- `3`: local execution attempted but request execution failed. This should not happen in live preflight because no requests are executed.

## Exact tests to add first

Add these to `tests/test_phase2_request_plan_runner.py` before implementation. All use temporary files and the existing `LoopbackServer`. None should require internet access or live scraping.

### 1. Live scope requires explicit preflight flag and sends no requests

Name:

```python
def test_live_scope_requires_explicit_preflight_and_sends_no_requests(self) -> None:
```

Fixture:

- request URL `https://example.com/status`
- source manifest has matching policy allowlist/rate-limit/robots.
- run with `--network-scope live` but without `--live-policy-preflight`.

Assertions:

- return code `2`
- report exists
- `summary.executed == 0`
- stderr/report contains `live_policy_preflight_required`
- loopback server request list remains empty if a loopback second request is included as a canary

### 2. Live preflight passes allowed external URL without executing it

Name:

```python
def test_live_policy_preflight_passes_allowlisted_url_without_network_io(self) -> None:
```

Fixture:

- source manifest path/sha matches the plan.
- policy allowlists `example.com` and `https://example.com/*`.
- denylist is empty.
- robots mode strict both top-level and per-request.
- rate limit has `per_domain.example.com` with `requests_per_minute`, `concurrent`, and `cooldown_ms`.
- request URL is `https://example.com/products`.
- run `--network-scope live --live-policy-preflight`.

Assertions:

- return code `0`
- `report["passed"] is True`
- `report["summary"]["executed"] == 0`
- request row `status == "planned"` or `"live_preflight_passed"` if a new status is chosen
- `report["gates"]` contains `live_policy_preflight` with `status == "pass"`
- `policy_source.sha256_verified is True`
- report text does not claim `robots.txt` was fetched or allowed

### 3. Denylist overrides allowlist

Name:

```python
def test_live_policy_preflight_blocks_denylisted_url_even_when_allowlisted(self) -> None:
```

Fixture:

- allowlist `domains=["example.com"]`
- denylist `url_patterns=["https://example.com/private/*"]`
- request URL `https://example.com/private/catalog`
- live preflight enabled.

Assertions:

- return code `2`
- `summary.executed == 0`
- request row `status == "blocked"`
- blocked reasons contain code `policy_denylist_match`
- no request artifact/response artifact indicates network execution

### 4. Non-allowlisted live host is blocked

Name:

```python
def test_live_policy_preflight_blocks_host_not_in_allowlist(self) -> None:
```

Fixture:

- allowlist only `example.com`
- request URL `https://not-example.test/status`

Assertions:

- return code `2`
- blocked reason code `policy_not_allowlisted`
- `summary.executed == 0`

### 5. Missing rate-limit budget blocks live preflight

Name:

```python
def test_live_policy_preflight_requires_rate_limit_for_each_host(self) -> None:
```

Fixture:

- allowlist permits `example.com`
- `policy.rate_limits.per_domain` is empty and no `default`

Assertions:

- return code `2`
- blocked reason code `missing_rate_limit_budget`
- no network I/O

### 6. Invalid rate-limit values block live preflight

Name:

```python
def test_live_policy_preflight_rejects_invalid_rate_limit_values(self) -> None:
```

Fixture:

- `requests_per_minute=0` or `concurrent=0`

Assertions:

- return code `2`
- blocked reason code `invalid_rate_limit_budget`

### 7. Strict robots metadata is required, but robots.txt is not fetched

Name:

```python
def test_live_policy_preflight_requires_strict_robots_metadata_without_fetching_robots(self) -> None:
```

Fixture:

- top-level `policy.robots.mode="strict"`
- request compliance `robots_mode="off"` or `"advisory"`

Assertions:

- return code `2`
- blocked reason code `robots_mode_mismatch`
- report has `robots.checked == False` or equivalent
- report does not contain wording `robots.txt allowed`

### 8. Compliance approval blocks sensitive targets without approval_ref

Name:

```python
def test_live_policy_preflight_blocks_sensitive_compliance_without_approval(self) -> None:
```

Fixture:

- `policy.approval_mode="required_for_sensitive"`
- request has `pii_policy="allow_with_approval"` or `auth_ref` present
- omit `approval_ref`

Assertions:

- return code `2`
- blocked reason code `missing_sensitive_approval` or `missing_pii_approval`
- no network I/O

### 9. Source manifest hash mismatch blocks before policy evaluation

Name:

```python
def test_live_policy_preflight_requires_source_manifest_sha_match(self) -> None:
```

Fixture:

- plan `source_manifest.path` points to a temp manifest.
- plan `source_manifest.sha256` is wrong.

Assertions:

- return code `2` or `1`; prefer `2` if report can be written.
- gate `source_manifest_integrity` fails.
- blocked/error contains `source_manifest_sha_mismatch`.
- no network I/O.

### 10. Default local mode continues blocking external URL

Name:

```python
def test_local_scope_still_blocks_external_url_even_with_policy_source(self) -> None:
```

Fixture:

- valid source policy for `example.com`
- request URL `https://example.com/status`
- run without `--network-scope live` and without live preflight.

Assertions:

- return code `2`
- blocked reason code remains `external_network_disabled`
- `summary.executed == 0`

This guards the most important non-regression: policy metadata alone must not enable external execution.

## Can this close a BLK-008 subpart?

Yes, but only a narrow subpart.

A test-first implementation of the above can truthfully close:

- `BLK-008 live/external policy preflight gate defined and locally tested`.
- `BLK-008 request-plan runner defaults remain local/mock-only`.
- `BLK-008 source-manifest policy is loaded and integrity-checked before any live intent`.
- `BLK-008 allowlist/denylist/rate-limit/compliance/robots-intent gates produce fail-closed reports without network I/O`.

It cannot close:

- live external scraping execution.
- real robots.txt fetching/parsing/enforcement.
- production scheduler rate limiting.
- vault-backed `auth_ref` resolution/redaction proof.
- browser fallback execution, screenshots, or HAR.
- full BLK-008 runtime migration.

Recommended status wording after implementation:

```text
BLK-008 advanced: live/external request-plan policy preflight is implemented and tested without live scraping. External execution remains disabled by default and requires a future explicit execution flag plus real robots/rate-limit runtime enforcement.
```

## Minimal implementation checklist

1. Add args:
   - `--network-scope`, choices `local,live`, default `local`.
   - `--live-policy-preflight`, action `store_true`.
2. Add source-manifest loader/verifier using `source_manifest.path` and `source_manifest.sha256`.
3. Add selector helpers for domain and URL-pattern matching.
4. Add `evaluate_live_policy(plan, prepared, source_manifest, args)` that returns `UnsupportedReason`-compatible records plus per-request policy evidence.
5. Call live policy evaluation after existing semantic preparation and before dry-run/execution.
6. In `network_scope=live`, never call `execute_request()` in this first slice; write planned/preflight rows only.
7. Extend report `mode` and request rows with policy preflight evidence.
8. Add the tests listed above, then implement until they pass.

## Risks and guardrails

- Do not treat legacy `legacy_http_batch.compatible` as a live readiness signal.
- Do not trust policy if source manifest hash does not match the plan.
- Do not claim robots.txt compliance without a robots artifact or a real fetch/evaluator.
- Do not permit policy metadata to override the default local/mock-only external block.
- Do not add live execution and policy preflight in the same slice; that would make test failure modes harder to audit and would risk accidental scraping.
