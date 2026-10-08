# Agent 03 - Auth/ref and secret redaction audit

Date: 2026-06-12
Scope: Phase 2 target-manifest/request-plan auth handling, runner fail-closed behavior, and report/artifact/log redaction. This is report-only; no code changes were made.

## Executive status

Auth is not ready to close as an executed capability.

Current code does have a useful fail-closed guard for `auth_ref`: the local/mock runner refuses plans containing `auth_ref` before network I/O and records the unsupported field with value `<redacted>`. However, the current fail-closed story is incomplete for the stronger requirement that secrets never leak into reports, artifacts, or logs:

- `auth_ref` is rejected by the runner, but the runner copies the input request plan verbatim into the output artifact directory before semantic rejection. That snapshot can contain raw `auth_ref` strings and any literal secret headers present in the plan.
- Literal `Authorization`, `Cookie`, `X-Api-Key`, and similar credential headers are not rejected by the builder or runner unless the value looks like an unresolved template/`vault://`/`secret://` reference.
- The builder can emit a legacy TL file for GET/global-header-compatible plans, and global headers are rendered verbatim. A GET plan with a literal `Authorization` header could therefore write a secret-bearing TL artifact.
- There is no standalone request-plan JSON Schema in `schemas/tallow/`; request-plan validation is implicit in `scripts/build_tallow_request_plan.py` and `scripts/run_tallow_request_plan.py`.

Recommended Phase 2 close posture: close only the fail-closed/no-auth subpart after adding redaction gates and tests. Keep vault-backed auth execution as a future capability until a real vault resolver, in-memory secret handling, and artifact redaction proof exist.

## Audited behavior

### Target/auth contracts

Relevant files:

- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.schema.json`
- `scripts/normalize_tallow_targets.py`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `docs/operations/tallow-target-normalization.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/operations/tallow-request-plan-runner.md`

Findings:

1. Legacy target config still models inline auth.
   - `configs/tallow/targets.schema.json` supports `auth.mode` values `bearer`, `basic`, `api_key`, and `custom_headers` with fields such as `bearer_token`, `password`, and `api_key_value`.
   - `configs/tallow/README.md` shows `${APOLLO_BEARER_TOKEN}` in an advanced example. That is a placeholder, not a literal secret, but the legacy contract shape still normalizes from an inline-auth world.

2. The v2 target-manifest schema removes inline auth and permits only a target-level `auth_ref` string.
   - `schemas/tallow/target-manifest-v2.schema.json` defines `targets[*].auth_ref` as a string with description: reference to a vault/secret entry; inline secrets are forbidden in v2 examples.
   - The v2 `headers` definition is still a generic `object<string,string>` with no sensitive-header-name denylist.

3. The normalizer correctly avoids copying legacy inline auth by default.
   - `scripts/normalize_tallow_targets.py` warns/errors that legacy inline auth is not copied into v2 and instructs operators to pass `--auth-ref` instead.
   - Strict/production mode treats inline auth as an error for global and target-level auth. Domain-level inline auth currently warns in the inspected code path; Phase 2 should make this strict/production fatal too if it is used as a close gate.

4. The request-plan builder preserves `auth_ref` and headers.
   - `request_from_target()` copies `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, and `tags` into request-plan requests.
   - Legacy TL compatibility blocks `auth_ref`, per-target headers, body, GraphQL, retry, and artifact policy.
   - Global default headers can still be rendered into legacy TL verbatim when the plan is otherwise GET/global-header-compatible.

### Runner fail-closed behavior

Current positive controls:

- The runner validates the whole plan before network I/O.
- `requests[*].auth_ref` creates an unsupported semantic record with `value: "<redacted>"`, code `unsupported_auth_ref`, and exit code 2.
- Hop-by-hop/transport-controlled headers are refused.
- Header values containing `{{`, `}}`, `vault://`, or `secret://` are refused as unresolved secret/template-looking values.
- Execution reports and request artifacts store header names, not header values.
- Response body artifacts under `capture_body=redacted` now hash-redact exact JSON keys including `authorization`, `cookie`, `set-cookie`, `token`, `access_token`, `refresh_token`, `password`, `secret`, `api_key`, `apikey`, and `query`.

Current gaps:

- The runner does not reject credential-shaped header names with literal values. A literal sensitive header such as `Authorization` or `X-Api-Key` with a secret value can pass dry-run validation and would be sent during execution if the target is otherwise allowed.
- The runner copies `request_plan.v1.json` verbatim into the output artifact directory before unsupported semantic checks. That snapshot can leak raw request bodies, raw `auth_ref` values, or literal secret header values.
- `write_artifact_manifest()` marks the copied request-plan snapshot as `redaction_status: "unknown"`, not redacted or blocked. That avoids overclaiming redaction for the snapshot, but it still leaves potential secrets in an artifact bundle.
- CLI stderr for unsupported `auth_ref` is currently safe because it prints only target id, field, and reason, but exception messages and future resolver errors must remain scrubbed.
- Response redaction uses exact key matching; common variants such as `x-api-key`, `api-key`, `x-auth-token`, `authorization-token`, `session`, and `csrf` are not covered unless a higher-level key is matched.


## Evidence run during this audit

### Existing targeted tests

Command:

```text
python3 -B -m unittest tests.test_phase2_request_plan_builder tests.test_phase2_request_plan_runner -v
```

Output:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl ... ok
test_dry_run_writes_report_without_hitting_local_server ... ok
test_external_network_is_blocked_by_default_before_any_request ... ok
test_get_and_post_graphql_loopback_execution_records_semantics ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests ... ok

Ran 9 tests in 2.828s

OK
```

Interpretation: current tests prove local/mock request-plan behavior and `auth_ref` fail-closed before network I/O, but they do not prove that literal secret headers are refused or that all artifacts are secret-free.

### Probe: literal credential headers are accepted in dry-run and leaked by the copied plan snapshot

Command summary:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan /tmp/tallow-auth-header-plan.json \
  --report-path /tmp/tallow-auth-header-run/report.json \
  --output-dir /tmp/tallow-auth-header-run \
  --dry-run
```

Probe output:

```text
request plan dry-run report written: /tmp/tallow-auth-header-run/report.json
exit=0
report.json exists True contains_audit_secret False
request_plan.v1.json exists True contains_audit_secret True
requests.jsonl exists True contains_audit_secret False
request.redacted.json exists False contains_audit_secret False
```

Interpretation: report and JSONL stayed safe, but the output artifact snapshot `request_plan.v1.json` retained the literal credential probe. This is the highest-priority redaction gap.

### Probe: `auth_ref` fails closed before requests, but copied plan snapshot retains raw ref

Command summary:

```text
python3 scripts/run_tallow_request_plan.py \
  --plan /tmp/tallow-auth-ref-plan.json \
  --report-path /tmp/tallow-auth-ref-run/report.json \
  --output-dir /tmp/tallow-auth-ref-run
```

Probe output:

```text
request plan refused: unsupported runtime fields
- needs_auth: auth_ref: auth_ref resolution is not implemented in phase2 runner
exit=2
executed 0
blocked 1
unsupported_fields ['auth_ref']
report.json contains_auth_ref_value False
request_plan.v1.json contains_auth_ref_value True
requests.jsonl contains_auth_ref_value False
```

Interpretation: the runtime gate is fail-closed for `auth_ref` execution, but artifact copying is not redaction-safe.

### Existing proof artifact spot check

Search under `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof` for GraphQL query/auth-like markers found only the copied `request_plan.v1.json` snapshot containing the raw GraphQL query. The current response body artifact is redacted:

```text
{"attempt":1,"json":{"query":"<redacted:sha256:...>","variables":{"limit":2}},"method":"POST","ok":true,"path":"/graphql"}
```

Interpretation: the earlier response-body redaction issue appears fixed for the local GraphQL proof, but the copied request-plan snapshot remains a raw-input artifact.

## Minimal Phase 2 fail-closed implementation

Goal: make Phase 2 truthfully closable for "auth not supported, no secret leakage" without claiming vault-backed auth execution.

### 1. Define a single redaction policy used by builder and runner

Create one shared internal policy module or duplicated constants if avoiding refactor is preferred for the small slice:

Sensitive header names should include at least:

- `authorization`
- `proxy-authorization`
- `cookie`
- `set-cookie`
- `x-api-key`
- `api-key`
- `apikey`
- `x-auth-token`
- `x-access-token`
- `x-csrf-token`
- `csrf-token`
- `session`
- `x-session-id`

Sensitive field-name substrings should include at least:

- `token`
- `secret`
- `password`
- `passwd`
- `api_key`
- `apikey`
- `credential`
- `session`
- `cookie`
- `authorization`

URLs with userinfo (`https://user:pass@example.com`) should be rejected before any artifact write.

Redaction marker format should remain deterministic and non-reversible, for example:

```text
<redacted:sha256:<sha256-of-utf8-or-canonical-json-value>>
```

### 2. Builder gates

Before writing request-plan JSON, report JSON, or legacy TL:

- Reject any target/default/per-target header whose name is sensitive and value is not an explicitly safe non-secret value. Minimal fail-closed rule: reject all sensitive header names in manifests/request plans for Phase 2 unless they are produced by a future vault resolver.
- Reject URL userinfo.
- Keep blocking legacy TL when `auth_ref` is present.
- Also block legacy TL when global headers contain any sensitive header name, even if all targets are GET-compatible.
- Ensure builder stderr/report never includes secret values; use field path and redaction marker only.

Suggested error codes:

- `secret.inline_header_refused`
- `secret.url_userinfo_refused`
- `secret.legacy_tl_header_refused`
- `auth.auth_ref_legacy_tl_refused`

### 3. Runner gates

Change runner ordering and artifact policy:

- Do not copy the input plan verbatim into output artifacts before semantic checks.
- Replace `copy_plan_snapshot()` with `write_redacted_plan_snapshot()` that writes a sanitized snapshot only.
- Sanitize `requests[*].headers` values in the snapshot. Keep header names only or replace values with redaction markers for all headers; never preserve values for sensitive header names.
- Sanitize `requests[*].auth_ref` in the snapshot to either `auth_ref_present: true` plus `auth_ref_sha256`, or `auth_ref: "<redacted:sha256:...>"`.
- For `body.redaction == "omit"`, omit `body.value` in the snapshot and request artifacts.
- For `body.redaction == "hash"`, replace `body.value` with a hash marker in the snapshot and never write raw request bodies to request artifacts.
- For missing/invalid `body.redaction` on POST JSON, fail closed before network execution.
- Reject literal sensitive headers with code `inline_secret_header` before any request, even in `--dry-run`.
- Keep `auth_ref` unsupported until vault resolution is implemented, with exit 2 and zero requests.
- Keep stderr free of values: print only target id, field, reason, and code.

### 4. Response/artifact redaction hardening

- Expand response redaction to detect sensitive key variants by normalized key (`lowercase`, remove `-`, `_`, and spaces) and by substring for `token`, `secret`, `password`, `cookie`, `session`, and `authorization`.
- If redaction cannot parse or safely scrub a captured body, either omit the body artifact or mark it `raw` and make the run fail the redaction gate. For Phase 2 fail-closed, prefer omit/fail over raw.
- Top-level artifact manifest `redaction.status` should be `passed` only if every included file is known redacted/not-applicable and a post-write scanner finds no configured canary secrets.
- Mark sanitized request-plan snapshots as `redacted`, not `unknown`, only after the scanner passes.

### 5. Required post-write scanner

Add a local post-write scanner to runner tests and optionally the runner itself:

- Inputs: output directory, report path, configured canary strings from tests.
- Fail if any canary or known secret probe appears in any artifact/log/report file.
- Fail if a sensitive header value appears in `execution_report.json`, `requests.jsonl`, request artifacts, response artifacts, `artifact_manifest.json`, copied/sanitized request-plan snapshot, stdout, or stderr.

For production use, this scanner should be pattern-based plus canary-based. For tests, deterministic canaries are enough.

## Future vault-backed implementation

Vault-backed auth should be a separate capability, not implied by the current local/mock runner.

### Contract shape

Keep request plans declarative:

```json
{
  "auth_ref": "vault://tallow/profiles/example-api/read-only",
  "auth_policy": {
    "inject": "headers",
    "allowed_header_names": ["Authorization"],
    "target_hosts": ["api.example.test"],
    "ttl_seconds_max": 3600
  }
}
```

Recommended additions before execution support:

- Constrain `auth_ref` format in schema: `vault://...` or another approved provider prefix; no inline JSON credentials.
- Add optional non-secret metadata: `auth_kind` (`bearer`, `basic`, `api_key`, `cookie`, `custom_headers`) and `auth_scope`/`target_hosts` for policy checks.
- Never put resolved values in target manifests, request plans, reports, logs, or artifact manifests.

### Runtime design

1. Preflight validates all `auth_ref` entries before network I/O.
2. Resolver loads secrets from a real configured vault provider only after policy approval.
3. Missing, expired, unauthorized, malformed, wrong-host, or wrong-kind refs fail closed before any request.
4. Resolved secrets are wrapped in an internal secret type/value object that cannot be serialized by normal JSON report writers.
5. Header injection happens immediately before `urllib.request.Request` construction or equivalent runtime send.
6. Reports record only:
   - `auth_ref_present: true`
   - `auth_ref_sha256` or stable non-secret id hash
   - `auth_kind`
   - `injected_header_names`
   - `vault_provider`
   - resolver status code, not resolver error text containing values
7. Artifact snapshots use sanitized plan data only.
8. Resolver errors and exceptions are scrubbed through the same redaction policy before stdout/stderr/report writes.
9. No HAR/screenshot/browser session capture may be enabled with auth until separate browser-secret redaction and cookie-jar isolation tests pass.

### Vault acceptance proof

A future vault-backed proof can be local/mock, but the vault resolver itself must be real for a production-readiness claim. A safe proof shape:

- Use a local ephemeral vault/test provider configured for the test run.
- Store a canary token in that provider.
- Run one loopback request requiring the token.
- The loopback server confirms the received header value in memory and returns a response that deliberately echoes secret-shaped keys.
- The final report/artifacts/logs must not contain the canary token, raw `Authorization` value, raw `auth_ref`, or raw echoed secret fields.
- The run must fail if the vault provider is absent, if the ref is wrong, or if the target host is outside `auth_policy.target_hosts`.

## Tests needed to close the fail-closed auth subpart

Add or extend tests in `tests/test_phase2_request_plan_runner.py`, `tests/test_phase2_request_plan_builder.py`, and normalizer tests if present.

Minimum runner tests:

1. `test_auth_ref_fails_closed_without_leaking_ref_or_request`
   - Plan contains `auth_ref: vault://phase2/test-secret-canary`.
   - Expected exit 2, zero server requests.
   - Assert stdout/stderr/report/requests.jsonl/artifact_manifest/sanitized plan snapshot do not contain raw auth_ref.

2. `test_literal_sensitive_headers_are_refused_and_not_snapshotted`
   - Plan contains `Authorization: Bearer CANARY_SECRET` and `X-Api-Key: CANARY_SECRET`.
   - Expected exit 2 even in dry-run, zero requests.
   - Assert no output file contains `CANARY_SECRET`.

3. `test_request_body_redaction_hash_or_omit_controls_plan_snapshot`
   - POST JSON body contains `query`, `password`, and `token` canaries.
   - For `redaction: hash`, snapshot has hash markers only.
   - For `redaction: omit`, snapshot omits value.
   - No raw canary appears in report/artifacts.

4. `test_response_redaction_handles_header_and_token_key_variants`
   - Local server echoes JSON keys `Authorization`, `x-api-key`, `api-key`, `sessionId`, `csrfToken`, and nested `token`.
   - `capture_body=redacted` output hashes all sensitive values.

5. `test_stderr_does_not_print_secret_values_on_rejection`
   - Rejected plan contains canary values.
   - Assert captured stdout/stderr exclude canaries.

Minimum builder tests:

1. `test_builder_refuses_sensitive_default_headers_for_legacy_tl`
   - GET/global-header manifest with `Authorization` default header.
   - Expected no TL emitted and no canary in report/stderr.

2. `test_builder_preserves_auth_ref_only_in_redacted_report_fields`
   - If request-plan output still preserves raw `auth_ref` by design, report output must not. If adopting sanitized request-plan output, assert raw ref is absent there too.

3. `test_builder_rejects_url_userinfo`
   - Target URL contains `https://user:pass@example.test/`.
   - Expected fail closed before output artifacts.

Minimum normalizer tests:

1. `test_strict_inline_global_target_and_domain_auth_are_errors`
   - Legacy `auth`, target `auth`, and `per_domain.*.auth` all fail in strict/production unless converted to `auth_ref`.

2. `test_auth_ref_is_accepted_but_never_logged_with_secret_values`
   - `--auth-ref vault://phase2/test` sets refs without copying inline auth values.

## Acceptance criteria

### To close Phase 2 fail-closed auth/redaction subpart

All of the following must be true:

- No Phase 2 runner path executes requests with `auth_ref`; unsupported auth exits 2 before network I/O.
- No literal sensitive headers are accepted from target manifests or request plans.
- No legacy TL output can contain sensitive headers or auth-derived values.
- Normalizer strict/production mode refuses all inline legacy auth locations unless converted to an `auth_ref`.
- Runner writes only sanitized request-plan snapshots; no raw request plan is copied into artifact bundles.
- Report JSON, requests JSONL, request artifacts, response artifacts, artifact manifest, sanitized plan snapshot, stdout, and stderr are all canary-scanned in tests.
- Artifact manifest redaction status is `passed` only when all emitted files pass the scanner.
- Targeted tests pass with exact no-leak assertions.
- Docs state clearly: auth execution is not implemented; Phase 2 only fails closed for auth.

Suggested verification command after implementation:

```text
python3 -B -m unittest \
  tests.test_phase2_request_plan_builder \
  tests.test_phase2_request_plan_runner \
  tests.test_phase2_target_normalization -v
```

If there is no normalizer test module yet, create one or include equivalent coverage in the existing contract-validation test suite.

### To close future vault-backed auth execution

All fail-closed criteria above plus:

- `auth_ref` schema/provider format is constrained and documented.
- A real configured vault/test provider resolves secrets at runtime.
- Missing/invalid/unauthorized/wrong-host refs fail closed before network I/O.
- Resolved secrets are never serialized to any report/artifact/log path.
- Local loopback e2e proves the server receives the resolved credential while all output files and process output omit the raw credential and raw ref.
- Browser fallback, HAR, screenshots, and cookie/session capture remain disabled for authenticated runs until separately redaction-proven.
- Rotation/TTL/audit metadata is recorded without secret values.

## Bottom line

The current implementation can truthfully say: `auth_ref` execution is unsupported and fails closed before network I/O in the local/mock runner.

It should not yet say: Phase 2 prevents all secret leakage. The copied raw request-plan snapshot and accepted literal credential headers are enough to keep the auth/redaction subpart open until the minimal fail-closed redaction gates and no-leak tests above are implemented.
