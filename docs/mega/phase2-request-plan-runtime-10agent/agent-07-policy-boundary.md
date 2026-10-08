# Agent 07 - Request-plan policy boundary audit

Date: 2026-06-12
Mode: report-only audit
Workspace: `/mnt/Personal/Nixe`
Assigned output: `docs/mega/phase2-request-plan-runtime-10agent/agent-07-policy-boundary.md`

## Summary

The current Phase 2 request-plan path is producer/adapter-ready, not runtime-policy-ready.

What can run now:

- `scripts/build_tallow_request_plan.py` can consume a `tallow.target_manifest.v2` artifact and emit a `tallow.request_plan.v1` JSON plan that preserves target compliance, `auth_ref`, browser fallback, artifact policy, headers, retry, body, GraphQL, and extraction references when present.
- The builder can optionally emit legacy `http.batch` TL only for downgrade-safe plans.
- A local Tallow binary exists at `./target/debug/tallow` and can check the existing safe generated fixture `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`.
- The unit test suite for the request-plan builder passes on this Linux/CachyOS host.

What must fail closed now:

- Direct request-plan runtime execution must fail closed because no Linux-native runtime consumer for `tallow.request_plan.v1` is present in this slice.
- Legacy TL downgrade must fail closed whenever target semantics include compliance-sensitive policy that `http.batch(urls, concurrency, headers)` cannot enforce: `auth_ref`, non-GET method, request body, GraphQL metadata, per-target headers, retry policy, target/default browser fallback other than `never`, target-level browser fallback, or artifact policy.
- Production-like compliance execution must fail closed when compliance metadata still says `legal_basis: "unknown"`, `requires_approval: true` without a resolved approval state, `pii_policy: "block"`, `robots_mode: "off"`, or when artifact redaction/retention/replay proof is not emitted.
- Browser fallback must fail closed as an execution path unless the future runner proves fallback reason evaluation, per-domain fallback budgets, screenshot/HAR artifact controls, redaction, and artifact manifest emission.
- Artifact policy must fail closed for runtime claims until a runner emits `tallow.artifact_manifest.v1` with file inventory, redaction, retention, and replay decisions tied back to the source request plan.

Exact status wording to use:

> Request-plan JSON generation is producer-migrated and test-present. Legacy TL downgrade is guarded and test-present for safe GET/global-header cases. Full request-plan runtime consumption, auth execution, browser fallback execution, artifact policy execution, and production compliance gates are not runtime-verified and must remain fail-closed.

Do not use wording that implies BLK-008, BLK-015, browser fallback, auth, artifact policy, or production compliance closure.

## Evidence inspected

Primary files:

- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `scripts/normalize_tallow_targets.py`
- `scripts/build_tallow_request_plan.py`
- `scripts/validate_tallow_contracts.py`
- `tests/test_phase2_request_plan_builder.py`
- `docs/architecture/tallow-phase2-contracts.md`
- `docs/operations/tallow-contract-validation.md`
- `docs/operations/tallow-target-normalization.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/mega/phase2-producer-migration-10agent/agent-05-launcher-injection-wiring.md`
- `docs/mega/phase2-producer-migration-10agent/agent-06-compliance-policy-migration.md`
- `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`
- `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json`
- `configs/tallow/targets.v2.example.json`

## Current contract boundary

### Target manifest v2

`schemas/tallow/target-manifest-v2.schema.json` defines the upstream fields the request-plan runtime must eventually enforce.

Important required shape:

- Manifest requires `schema_version`, `manifest_id`, `targets`, and `policy`.
- Each target requires `id`, `url`, `method`, and `compliance`.
- Target compliance requires `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, and `robots_mode`.
- Optional target fields include `headers`, `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `retry`, and `tags`.
- Defaults can supply `headers`, `retry`, `browser_fallback`, and `artifact_policy`.

Policy-sensitive enums:

- Browser fallback mode: `never`, `reasoned`, `always`.
- Browser fallback reasons: `requires_javascript`, `http_failed`, `blocked_by_policy`, `extraction_failed`, `manual`.
- Artifact body capture: `none`, `redacted`, `full`.
- Artifact screenshots/HAR: `never`, `on_fallback_failure`, `always`.
- Compliance source authority includes `unknown`.
- Compliance legal basis includes `unknown`.
- PII policy includes `no_pii_expected`, `redact`, `allow_with_approval`, `block`.
- Robots mode includes `strict`, `advisory`, `off`.

Audit interpretation: the schema is a contract surface, not an execution gate. It permits sentinel values such as `unknown`, approval-required values, and artifact capture modes that require runtime policy enforcement before production use.

### Artifact manifest v1

`schemas/tallow/artifact-manifest.schema.json` defines the proof a runtime must emit after execution.

Required top-level fields:

- `schema_version`
- `artifact_id`
- `launch_id`
- `run_id`
- `generated_at_utc`
- `files`
- `redaction`
- `retention`
- `replay`

Important runtime-proof fields:

- File entries carry `artifact_class`, `exists`, optional `size_bytes`, optional `sha256`, and `redaction_status`.
- Response body capture can be `none`, `snippet`, `redacted`, or `full`.
- Redaction status can be `not_required`, `passed`, `failed`, or `unknown`.
- Retention requires `retention_days` and can include `delete_after_utc`.
- Replay requires `safe_to_replay` and can include `requires_approval`.

Audit interpretation: this schema is contract-defined only. Because no request-plan runtime currently emits this artifact manifest for a run, artifact-policy execution is not runtime-verified. The presence of `unknown` redaction status also means schema-valid output would not automatically be production-safe without a stricter gate.

## Current builder behavior

`scripts/build_tallow_request_plan.py` performs a producer-side transformation:

- Validates targeted v2 basics: manifest version, manifest id, non-empty object targets, policy required keys, target id/url/method, and required compliance keys.
- Merges default headers and per-target headers into each request.
- Preserves `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, and `tags` when present.
- Copies inherited or target-level `browser_fallback`, `artifact_policy`, and `retry` into each request.
- Emits `schema_version: "tallow.request_plan.v1"`.
- Emits `legacy_http_batch.compatible` and `legacy_http_batch.blocked_reasons`.
- Emits this explicit status boundary:

```text
Request plan preserves v2 target metadata. Legacy TL output, when emitted, is a downgrade transport only and not runtime proof for full v2 semantics.
```

The compatibility function intentionally rejects legacy TL when the downgrade would lose semantics:

- Default browser fallback mode other than absent/`never` blocks legacy TL.
- Non-GET method blocks legacy TL.
- Body blocks legacy TL.
- GraphQL metadata blocks legacy TL.
- Per-target headers block legacy TL.
- `auth_ref` blocks legacy TL.
- Retry policy blocks legacy TL.
- Per-target browser fallback blocks legacy TL.
- Artifact policy blocks legacy TL.

Important nuance: compatibility is a legacy downgrade decision, not full runtime authorization. A plan can be schema-valid and preserved in JSON while still being non-executable by the current runtime path.

## Compliance/auth/browser-fallback/artifact-policy boundary

### Compliance

Source-present:

- Target compliance metadata exists in v2 schema and is preserved in request-plan requests.
- Normalizer can synthesize conservative metadata and marks synthesized compliance approval-required.
- Production normalization rejects some unsafe values, including unknown legal basis, approval-required targets, and synthesized compliance.

Test-present:

- Request-plan tests verify required compliance exists indirectly through valid fixtures.

Not runtime-verified:

- No request-plan runner reconciles target compliance with robots fetch decisions, source authority, approvals, retention, PII redaction, or final artifact evidence.
- The request-plan builder checks required compliance keys but does not enforce production policy decisions.

Fail-closed boundary:

- Treat missing compliance, unknown source authority, unknown legal basis, `requires_approval: true` without a resolved approval record, `pii_policy: "block"`, `robots_mode: "off"`, or absent run compliance report as hard blockers for production-like execution.
- Treat `requires_approval: false` in a manifest as declaration only until a compliance gate validates the surrounding source authority, policy, artifact, and approval context.

Recommended status wording:

> Compliance metadata is preserved in request plans, but production compliance enforcement is not runtime-verified.

### Auth

Source-present:

- V2 target schema supports `auth_ref` only, not inline secret fields.
- Normalizer does not silently migrate legacy inline auth; it warns/errors and requires `--auth-ref` for vault/secret references.
- Request-plan builder preserves `auth_ref` into request-plan requests.
- Legacy TL compatibility blocks `auth_ref` because `http.batch` cannot represent credential resolution or scoped secret access.

Test/probe-present:

- The ad hoc local probe in this audit confirmed a plan with `auth_ref` is written for inspection, but legacy TL emission exits `2` and no TL file is produced.

Not runtime-verified:

- No request-plan runtime resolves `auth_ref` through a vault, checks credential scope/audience, records secret access, or redacts credential-bearing logs/artifacts.

Fail-closed boundary:

- Any request-plan target containing `auth_ref` must not be downgraded to legacy TL.
- Any runtime execution path must fail closed unless it can resolve `auth_ref` through an approved secret/vault interface, prove the credential is scoped to the target/domain, redact all credential-bearing output, and emit an audit artifact.
- Inline auth in legacy manifests remains a migration warning/error surface, not an executable secret path.

Recommended status wording:

> Auth references are preserved and legacy downgrade is blocked; credential resolution and secret-access audit are not runtime-verified.

### Browser fallback

Source-present:

- V2 schema supports default and target-level `browser_fallback`.
- Normalizer can default `browser_fallback.mode` to `never` and validates known modes/reasons.
- Request-plan builder inherits default fallback policy into each request and preserves target-level fallback policy.
- Legacy compatibility blocks non-`never` default fallback and all target-level fallback declarations.
- Existing browser runtime plumbing and Chromium availability were reported by prior launcher audit; this audit also found `/usr/bin/chromium` present.

Test-present:

- Existing request-plan tests cover `browser_fallback: {"mode": "never"}` in the legacy-safe fixture.
- This audit's ad hoc probe confirmed `defaults.browser_fallback.mode: "reasoned"` blocks legacy TL while preserving the policy in request-plan JSON.

Not runtime-verified:

- No request-plan runner evaluates fallback reasons, enforces max fallbacks per domain, launches browser based on request-plan policy, or connects fallback failures to screenshots/HAR artifact policy.

Fail-closed boundary:

- `browser_fallback.mode: "always"` and `"reasoned"` must not execute through legacy TL.
- Target-level `browser_fallback` must not execute through legacy TL even if mode is `never`, because the current downgrade cannot represent per-target fallback decisions.
- Browser fallback runtime should remain disabled/fail-closed until a Linux-native request-plan runner can prove reason evaluation, domain budgets, policy denial handling, artifact capture, redaction, and emitted artifact manifests.

Recommended status wording:

> Browser fallback policy is contract-defined and preserved in request plans; manifest-driven browser fallback execution is not runtime-verified.

### Artifact policy

Source-present:

- V2 target/default artifact policy supports body capture, screenshots, HAR, and snippet byte limits.
- Request-plan builder preserves inherited or target-level artifact policy.
- Legacy compatibility blocks any request artifact policy because `http.batch` cannot enforce capture/redaction/screenshot/HAR semantics.
- Artifact manifest schema defines the intended per-run proof contract.

Test/probe-present:

- Existing tests verify retry/artifact-policy inheritance participates in legacy downgrade blocking.
- The current generated normalized Apollo plan has `artifact_policy` on each request and `legacy_http_batch.compatible: false`.
- This audit's ad hoc probe confirmed artifact policy is preserved while legacy TL is not emitted.

Not runtime-verified:

- No request-plan runner emits `tallow.artifact_manifest.v1` for actual request execution.
- No gate ties `artifact_policy.capture_body` to response body capture, file redaction status, retention schedule, screenshot/HAR capture, or replay safety.

Fail-closed boundary:

- Any non-empty artifact policy must block legacy TL downgrade.
- Runtime execution must fail closed for production-like runs unless artifact manifest emission is implemented and validates expected file classes, body capture policy, redaction status, retention, and replay safety.
- Schema-valid artifact manifests with `redaction.status: "unknown"` or unexpected raw file redaction must fail production gates.

Recommended status wording:

> Artifact policy is preserved in request plans and blocks legacy downgrade; artifact-policy execution and artifact-manifest proof are not runtime-verified.

## What the runner can execute now

Current executable path is narrow:

1. Request-plan builder execution:
   - Linux-native Python command can build request-plan JSON from v2 manifests.
   - This is producer execution, not scraping/runtime execution.

2. Guarded legacy TL emission:
   - Works only when `legacy_http_batch.compatible` is true.
   - Safe shape: GET requests only, no body, no GraphQL metadata, no `auth_ref`, no per-target headers, no retry policy, no target/default artifact policy, and no browser fallback beyond absent/`never` defaults.
   - The emitted TL is a legacy transport script that calls `http.batch(target_urls, l1_concurrency, headers)`.

3. Local Tallow syntax/type check:
   - `./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl` passes.
   - This checks the safe generated TL fixture; it does not prove request-plan JSON runtime consumption or live scraping.

Do not claim that current runner executes:

- `tallow.request_plan.v1` JSON directly.
- Per-target compliance decisions.
- `auth_ref` credential resolution.
- POST/body/GraphQL request execution from request plans.
- Browser fallback from request plans.
- Artifact policy or artifact manifest emission from request plans.
- Production compliance gates.

## Exact command outputs

Command 1:

```bash
python3 -m py_compile scripts/build_tallow_request_plan.py scripts/normalize_tallow_targets.py scripts/validate_tallow_contracts.py
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
plan=json.loads((root/'artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json').read_text())
schema=json.loads((root/'schemas/tallow/target-manifest-v2.schema.json').read_text())
artifact=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
print('plan.schema_version=' + plan.get('schema_version',''))
print('plan.status_boundary=' + plan.get('status_boundary',''))
print('plan.legacy_compatible=' + str(plan['legacy_http_batch']['compatible']))
print('plan.blocked_reason_count=' + str(len(plan['legacy_http_batch']['blocked_reasons'])))
print('plan.request_keys=' + ','.join(sorted(plan['requests'][0].keys())))
print('v2.target.required=' + ','.join(schema['$defs']['target']['required']))
print('v2.compliance.required=' + ','.join(schema['$defs']['compliance']['required']))
print('v2.browser.mode.enum=' + ','.join(schema['$defs']['browserFallback']['properties']['mode']['enum']))
print('v2.artifact.capture_body.enum=' + ','.join(schema['$defs']['artifactPolicy']['properties']['capture_body']['enum']))
print('artifact.required=' + ','.join(artifact['required']))
print('artifact.redaction.status.enum=' + ','.join(artifact['$defs']['redaction']['properties']['status']['enum']))
print('artifact.response.body_capture.enum=' + ','.join(artifact['$defs']['response']['properties']['body_capture']['enum']))
PY
printf 'pwsh='; if command -v pwsh >/dev/null 2>&1; then command -v pwsh; else echo 'not found'; fi
printf 'chromium='; if command -v chromium >/dev/null 2>&1; then command -v chromium; else echo 'not found'; fi
```

Exact output:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.165s

OK
contract validation passed
plan.schema_version=tallow.request_plan.v1
plan.status_boundary=Request plan preserves v2 target metadata. Legacy TL output, when emitted, is a downgrade transport only and not runtime proof for full v2 semantics.
plan.legacy_compatible=False
plan.blocked_reason_count=12
plan.request_keys=artifact_policy,browser_fallback,compliance,headers,index,method,retry,target_id,url
v2.target.required=id,url,method,compliance
v2.compliance.required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
v2.browser.mode.enum=never,reasoned,always
v2.artifact.capture_body.enum=none,redacted,full
artifact.required=schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact.redaction.status.enum=not_required,passed,failed,unknown
artifact.response.body_capture.enum=none,snippet,redacted,full
pwsh=not found
chromium=/usr/bin/chromium
```

Command 2:

```bash
python3 - <<'PY'
import json, subprocess, sys, tempfile
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
base={
  'schema_version':'tallow.target_manifest.v2',
  'manifest_id':'policy-boundary-probe',
  'defaults': {
    'headers': {'Accept':'application/json'},
    'browser_fallback': {'mode':'reasoned', 'reasons':['requires_javascript'], 'max_fallbacks_per_domain':1},
    'artifact_policy': {'capture_body':'redacted','screenshots':'on_fallback_failure','har':'on_fallback_failure','response_snippet_bytes':128}
  },
  'targets':[{
    'id':'auth_probe',
    'url':'https://example.com/private',
    'method':'GET',
    'auth_ref':'vault://example/api-key',
    'compliance': {
      'source_authority':'licensed_api',
      'purpose':'policy_boundary_probe',
      'legal_basis':'contract',
      'pii_policy':'redact',
      'retention_days':7,
      'robots_mode':'strict',
      'requires_approval': True,
      'approval_ref':'approval://probe'
    }
  }],
  'policy': {
    'allowlist': {'domains':['example.com']},
    'denylist': {},
    'robots': {'mode':'strict'},
    'rate_limits': {'per_domain': {'example.com': {'concurrent':1}}, 'per_ip_pool': {'default': {'concurrent':1}}},
    'approval_mode':'required_for_sensitive'
  }
}
with tempfile.TemporaryDirectory() as td:
    td=Path(td)
    manifest=td/'manifest.json'
    plan=td/'plan.json'
    tl=td/'legacy.tl'
    manifest.write_text(json.dumps(base, indent=2), encoding='utf-8')
    res=subprocess.run([sys.executable, str(root/'scripts/build_tallow_request_plan.py'), '--manifest', str(manifest), '--output', str(plan), '--legacy-tl-output', str(tl)], cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    print('returncode=' + str(res.returncode))
    print('stdout=' + res.stdout.strip().replace('\n',' | '))
    print('stderr=' + res.stderr.strip().replace('\n',' | '))
    data=json.loads(plan.read_text(encoding='utf-8'))
    print('legacy_compatible=' + str(data['legacy_http_batch']['compatible']))
    print('blocked_reasons=' + json.dumps(data['legacy_http_batch']['blocked_reasons'], sort_keys=True))
    print('request_preserved_auth_ref=' + str(data['requests'][0].get('auth_ref')))
    print('request_preserved_requires_approval=' + str(data['requests'][0]['compliance'].get('requires_approval')))
    print('request_preserved_browser_mode=' + data['requests'][0]['browser_fallback']['mode'])
    print('request_preserved_artifact_capture=' + data['requests'][0]['artifact_policy']['capture_body'])
    print('tl_exists=' + str(tl.exists()))
PY
```

Exact output:

```text
returncode=2
stdout=request plan written: /tmp/tmpvvdhst2r/plan.json
stderr=- defaults.browser_fallback mode reasoned cannot be represented in legacy http.batch TL | - auth_probe: auth_ref cannot be represented in legacy http.batch TL | - auth_probe: artifact_policy cannot be represented in legacy http.batch TL | legacy TL not emitted: manifest contains fields preserved in the request plan that cannot be represented in legacy http.batch TL
legacy_compatible=False
blocked_reasons=["defaults.browser_fallback mode reasoned cannot be represented in legacy http.batch TL", "auth_probe: auth_ref cannot be represented in legacy http.batch TL", "auth_probe: artifact_policy cannot be represented in legacy http.batch TL"]
request_preserved_auth_ref=vault://example/api-key
request_preserved_requires_approval=True
request_preserved_browser_mode=reasoned
request_preserved_artifact_capture=redacted
tl_exists=False
```

Command 3:

```bash
printf 'tallow_in_path='; if command -v tallow >/dev/null 2>&1; then command -v tallow; else echo 'not found'; fi
printf 'target_debug_tallow='; if [ -x ./target/debug/tallow ]; then echo './target/debug/tallow'; else echo 'not executable'; fi
if [ -x ./target/debug/tallow ]; then ./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl; fi
```

Exact output:

```text
tallow_in_path=not found
target_debug_tallow=./target/debug/tallow
check passed: 1 items, 0 warning(s)
```

## Recommended serial edits

1. Add an explicit request-plan schema or validator for `tallow.request_plan.v1`.
   - Validate top-level `schema_version`, `manifest_id`, `source_manifest`, `request_count`, `requests`, `legacy_http_batch`, and `status_boundary`.
   - Validate each request's policy-sensitive fields, not just target-manifest input.
   - Add a `runtime_status` or equivalent field that can only be `not_runtime_verified` until a runner consumes the plan.

2. Add a Linux-native request-plan dry-run runner before live network execution.
   - Input: `tallow.request_plan.v1`.
   - Output: per-target execution plan decisions, no network.
   - Hard-fail unknown/unsupported fields rather than silently dropping them.
   - Emit a decision report covering compliance, auth, browser fallback, artifact policy, retry, method/body/GraphQL, and rate/robots policy.

3. Add policy gate preflight before any runtime network request.
   - Reject unresolved `requires_approval`.
   - Reject unknown legal basis/source authority for production-like profiles.
   - Reject auth refs without vault resolution and scope check.
   - Reject browser fallback modes unless browser budget/artifact/redaction support is active.
   - Reject artifact policies unless artifact-manifest emission is active.

4. Add runtime artifact-manifest emission as a required gate.
   - Emit `tallow.artifact_manifest.v1` for every run.
   - Tie artifact policy to actual response body capture, screenshots, HAR, file redaction status, retention, and replay safety.
   - Fail production gates on `redaction.status: "unknown"`, `redaction.status: "failed"`, unexpected raw file redaction, missing retention, or unsafe replay claims.

5. Split legacy TL compatibility from request-plan runtime readiness.
   - Keep `legacy_http_batch.compatible` as downgrade-only metadata.
   - Add a separate request-plan runner readiness decision so callers cannot confuse safe TL emission with full v2 runtime support.

6. Add focused tests for fail-closed boundary fields.
   - `auth_ref` present -> request plan preserves it; legacy TL not emitted; runtime dry-run blocks until vault proof exists.
   - `browser_fallback.mode: reasoned/always` -> legacy TL not emitted; runtime dry-run blocks until browser fallback execution is enabled.
   - `artifact_policy` present -> legacy TL not emitted; runtime dry-run blocks until artifact manifest emission is enabled.
   - `requires_approval: true` without valid approval -> production dry-run blocks.
   - Artifact manifest with `redaction.status: unknown` -> production completion gate blocks.

## Validation/gate commands

Current safe local checks:

```bash
python3 -m py_compile scripts/build_tallow_request_plan.py scripts/normalize_tallow_targets.py scripts/validate_tallow_contracts.py
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Recommended future gates after serial edits:

```bash
python3 scripts/validate_tallow_request_plan.py \
  --request-plan artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json \
  --enforce-policy-boundary

python3 scripts/request_plan_dry_run.py \
  --request-plan artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json \
  --profile production \
  --fail-closed \
  --report-path artifacts/phase2/request-plans/policy-boundary-dry-run-report.json

python3 scripts/validate_tallow_artifact_manifest.py \
  --manifest artifacts/phase2/latest-artifact-manifest.json \
  --request-plan artifacts/phase2/request-plans/latest.request-plan.v1.json \
  --enforce-redaction \
  --enforce-retention \
  --enforce-replay-safety
```

Expected current behavior for the existing normalized Apollo plan if legacy TL is requested:

```text
legacy TL not emitted: manifest contains fields preserved in the request plan that cannot be represented in legacy http.batch TL
```

## Blockers / risks

- No `tallow.request_plan.v1` schema file was found; the builder emits the shape, but contract validation does not validate request-plan artifacts directly.
- No Linux-native runner consumes request-plan JSON directly.
- `pwsh` is not installed, so older PowerShell policy/launcher paths are not usable as Linux/CachyOS runtime gates.
- Local `tallow` is not in `PATH`; only `./target/debug/tallow` was found executable.
- Current safe TL proof is a syntax/check proof for a legacy GET/global-header fixture, not live request execution.
- Compliance metadata preservation can be mistaken for enforcement. It is not enforcement until preflight and run reports prove decisions.
- `auth_ref` preservation can be mistaken for credential support. It is not support until vault resolution, scope checks, secret-access audit, and redaction are implemented.
- Browser fallback contract fields can be mistaken for browser execution. They are not execution until a runner evaluates reasons/budgets and emits browser artifacts safely.
- Artifact policy can be mistaken for artifact proof. It is not proof until `tallow.artifact_manifest.v1` is emitted and gated.
- Artifact manifest schema permits `redaction.status: "unknown"`; a future gate must reject that for production-like completion.

## Confidence

High for the current builder and schema boundary: the audit used direct source inspection plus local unit tests, contract validation, a targeted fail-closed probe, and local Tallow check of the safe legacy TL fixture.

Medium for future runner recommendations: they follow directly from the current contracts and fail-closed gaps, but the exact implementation shape should be reconciled with the serial runtime owner.

No runtime-verified claim is made for direct request-plan JSON execution, auth execution, browser fallback execution, artifact policy execution, or production compliance closure.
