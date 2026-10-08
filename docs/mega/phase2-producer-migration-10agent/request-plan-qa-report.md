Summary

Independent QA re-reviewed the Phase 2 BLK-008 request-plan builder slice after the default/inherited retry downgrade fix.

Reviewed scope:

- scripts/build_tallow_request_plan.py
- tests/test_phase2_request_plan_builder.py
- docs/operations/tallow-request-plan-builder.md
- docs/mega/phase2-producer-migration-10agent/request-plan-follow-up-report.md
- docs/mega/tallow-1000x-blocker-register.md BLK-008 status entry
- docs/mega/tallow-1000x-phase-execution-log.md request-plan follow-up entry
- artifacts/phase2/request-plans/

Result: the regression fix is verified. Default/inherited retry metadata is preserved in request-plan JSON, legacy `http.batch` TL emission is refused with exit 2, and no TL file is emitted. The request-plan slice remains correctly bounded as Partial BLK-008 progress, not full runtime/browser/production completion.

Commands run and exact outputs

1. Unit tests

Command:
```text
python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Output:
```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.154s

OK
```

Exit code: 0.

2. Python compile check

Command:
```text
python3 -m py_compile scripts/build_tallow_request_plan.py
```

Output:
```text

```

Exit code: 0.

3. Safe legacy TL syntax check

Command:
```text
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Output:
```text
check passed: 1 items, 0 warning(s)
```

Exit code: 0.

4. Independent default-retry lossy-downgrade probe

Command:
```text
python3 - <<'PY'
import json, shutil, subprocess, sys
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
td = Path('/tmp/nixe-qa-default-retry-probe')
shutil.rmtree(td, ignore_errors=True)
td.mkdir(parents=True)
manifest = {
  'schema_version': 'tallow.target_manifest.v2',
  'manifest_id': 'qa-default-retry-probe',
  'defaults': {
    'headers': {'Accept': 'application/json', 'User-Agent': 'NixeQA/phase2'},
    'browser_fallback': {'mode': 'never'},
    'retry': {'max_attempts': 3, 'retry_on_error_kinds': ['timeout'], 'backoff_ms': [100]}
  },
  'targets': [
    {
      'id': 'retry_get_a',
      'url': 'https://example.com/a',
      'method': 'GET',
      'compliance': {
        'source_authority': 'public_web',
        'purpose': 'qa_probe',
        'legal_basis': 'legitimate_interest',
        'pii_policy': 'no_pii_expected',
        'retention_days': 7,
        'robots_mode': 'strict'
      }
    }
  ],
  'policy': {
    'allowlist': {'domains': ['example.com']},
    'denylist': {},
    'robots': {'mode': 'strict'},
    'rate_limits': {'per_domain': {'example.com': {'concurrent': 1}}, 'per_ip_pool': {'default': {'concurrent': 1}}}
  }
}
manifest_path = td / 'manifest.json'
plan_path = td / 'request-plan.json'
tl_path = td / 'legacy.tl'
manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + '\n', encoding='utf-8')
result = subprocess.run([
  sys.executable, str(root / 'scripts/build_tallow_request_plan.py'),
  '--manifest', str(manifest_path),
  '--output', str(plan_path),
  '--legacy-tl-output', str(tl_path),
], cwd=root, text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
print(f'exit_code={result.returncode}')
print('stdout:')
print(result.stdout.rstrip() or '<empty>')
print('stderr:')
print(result.stderr.rstrip() or '<empty>')
print(f'plan_exists={plan_path.exists()}')
print(f'legacy_tl_exists={tl_path.exists()}')
plan = json.loads(plan_path.read_text(encoding='utf-8'))
print(f'compatible={plan["legacy_http_batch"]["compatible"]}')
print('blocked_reasons=' + json.dumps(plan['legacy_http_batch']['blocked_reasons'], sort_keys=True))
print('request_retry=' + json.dumps(plan['requests'][0].get('retry'), sort_keys=True))
PY
```

Output:
```text
exit_code=2
stdout:
request plan written: /tmp/nixe-qa-default-retry-probe/request-plan.json
stderr:
- retry_get_a: retry policy cannot be represented in legacy http.batch TL
legacy TL not emitted: manifest contains fields preserved in the request plan that cannot be represented in legacy http.batch TL
plan_exists=True
legacy_tl_exists=False
compatible=False
blocked_reasons=["retry_get_a: retry policy cannot be represented in legacy http.batch TL"]
request_retry={"backoff_ms": [100], "max_attempts": 3, "retry_on_error_kinds": ["timeout"]}
```

Exit code: 0 for the probe harness; builder exit code inside the probe: 2.

5. Request-plan artifact JSON validation

Command:
```text
python3 - <<'PY'
import json
from pathlib import Path
for path in sorted(Path('artifacts/phase2/request-plans').glob('*.json')):
    json.loads(path.read_text(encoding='utf-8'))
    print(f'json ok: {path}')
PY
```

Output:
```text
json ok: artifacts/phase2/request-plans/get-only-legacy-safe.request-plan-report.json
json ok: artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json
json ok: artifacts/phase2/request-plans/get-only-legacy-safe.target-manifest.v2.json
json ok: artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan-report.json
json ok: artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json
json ok: artifacts/phase2/request-plans/targets.v2.example.request-plan-report.json
json ok: artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
```

Exit code: 0.

6. Request-plan source hash/report coherence check

Command:
```text
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
for plan_path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    source_path = root / plan['source_manifest']['path']
    source_ok = source_path.exists() and hashlib.sha256(source_path.read_bytes()).hexdigest() == plan['source_manifest']['sha256']
    count_ok = plan['request_count'] == len(plan['requests'])
    report_path = plan_path.with_name(plan_path.name.replace('.request-plan.v1.json', '.request-plan-report.json'))
    if report_path.exists():
        report = json.loads(report_path.read_text(encoding='utf-8'))
        report_ok = report['request_count'] == plan['request_count'] and report['legacy_tl']['compatible'] == plan['legacy_http_batch']['compatible']
    else:
        report_ok = False
    print(f'{plan_path}: source_sha_ok={source_ok} request_count_ok={count_ok} report_ok={report_ok} legacy_compatible={plan["legacy_http_batch"]["compatible"]}')
PY
```

Output:
```text
artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=True
artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=False
artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json: source_sha_ok=True request_count_ok=True report_ok=True legacy_compatible=False
```

Exit code: 0.

Regression fix verification

Verified.

- `tests/test_phase2_request_plan_builder.py` now includes `test_default_retry_refuses_legacy_tl_without_losing_plan_metadata`.
- The unit suite passes with 4 tests, including the new retry regression test.
- Independent temp-manifest probe confirmed the fixed behavior for a GET/global-header manifest with only inherited `defaults.retry` as the lossy field:
  - builder writes request-plan JSON;
  - builder returns exit 2 when `--legacy-tl-output` is requested;
  - `legacy_http_batch.compatible` is false;
  - blocked reasons include retry policy;
  - inherited retry metadata remains present in `requests[0].retry`;
  - no legacy TL file is emitted.
- Code review confirms compatibility is now computed from request-level metadata for `retry` and `artifact_policy`, so inherited/default values copied into each request participate in downgrade blocking.
- Existing generated lossy artifacts also show `artifact_policy` and retry blocked in `legacy_http_batch.blocked_reasons`.

Spec/status findings

- The builder consumes `tallow.target_manifest.v2`, validates required v2 object-target basics, emits `tallow.request_plan.v1`, and preserves object-target request metadata in JSON before any legacy downgrade.
- Safe legacy TL emission is limited to the reviewed safe fixture shape: GET requests with global headers and no request-level method/body/graphql/auth/retry/artifact-policy/per-target-header/browser-fallback semantics that legacy `http.batch` would lose.
- Lossy downgrades write the request-plan JSON but refuse legacy TL emission with exit 2 when `--legacy-tl-output` is requested.
- The safe fixture remains coherent: request plan is compatible, generated TL contains URL/global-header `http.batch`, and `tallow check` passes.
- The lossy fixture artifacts remain coherent: normalized Apollo and canonical v2 example request plans are marked incompatible, their reports agree with the plans, and source-manifest hashes match existing source artifacts.
- Documentation and status entries keep the claim bounded:
  - BLK-008 is still Partial, not closed.
  - Linux-native request-plan generation and guarded legacy TL emission are claimed.
  - Direct launcher/runtime consumption of request plans remains pending.
  - Runtime execution of POST/body/GraphQL/auth/browser fallback/artifact semantics remains pending.
  - No live browser proof, production compliance gate, benchmark readiness, Windows support, or full scraper-runtime completion is claimed by this slice.

Issues requiring fixes

None found in this re-review.

Verdict: APPROVED
