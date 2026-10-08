# Agent 01 - Request-plan contract audit for Linux-native runtime consumption

Timestamp: 2026-06-12
Workspace: `/mnt/Personal/Nixe`
Scope: report-only static/local audit of current request-plan artifacts and builder contract. No live external scraping was run. Only this report file was written.

## Files inspected

- `scripts/build_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `artifacts/phase2/request-plans/*`
- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.schema.json`
- `docs/operations/tallow-request-plan-builder.md`
- Prior Phase 2 request-plan reports under `docs/mega/phase2-producer-migration-10agent/`

Note: there is no checked-in JSON Schema for `tallow.request_plan.v1` found by searching `*.schema.json` for request-plan/request_plan terms. Runtime work should not treat the current Python builder as a complete formal schema substitute.

## Commands run and exact outputs

### 1. Unit tests for current builder contract

Command:

```text
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_phase2_request_plan_builder -v
```

Output:

```text
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_default_retry_refuses_legacy_tl_without_losing_plan_metadata) ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_get_only_manifest_writes_request_plan_and_legacy_tl) ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata) ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl (tests.test_phase2_request_plan_builder.RequestPlanBuilderTests.test_post_body_manifest_writes_plan_but_refuses_legacy_tl) ... ok

----------------------------------------------------------------------
Ran 4 tests in 0.277s

OK
```

Exit code: 0.

### 2. Artifact shape summary

Command:

```text
python3 - <<'PY'
import json
from pathlib import Path
base = Path('artifacts/phase2/request-plans')
for path in sorted(base.glob('*.request-plan.v1.json')):
    data = json.loads(path.read_text(encoding='utf-8'))
    request_keys = sorted({k for req in data.get('requests', []) for k in req})
    methods = sorted({req.get('method') for req in data.get('requests', [])})
    optional = [k for k in request_keys if k not in {'index','target_id','url','method','headers','compliance'}]
    print(path.name)
    print(f"  top_keys={sorted(data.keys())}")
    print(f"  request_count={data.get('request_count')} len_requests={len(data.get('requests', []))} methods={methods}")
    print(f"  request_keys={request_keys}")
    print(f"  optional_request_keys={optional}")
    legacy = data.get('legacy_http_batch', {})
    print(f"  legacy_compatible={legacy.get('compatible')} blocked_count={len(legacy.get('blocked_reasons', []))} target_urls={len(legacy.get('target_urls', []))} headers={sorted((legacy.get('headers') or {}).keys())}")
    for reason in legacy.get('blocked_reasons', [])[:5]:
        print(f"    blocked: {reason}")
    if len(legacy.get('blocked_reasons', [])) > 5:
        print(f"    ... {len(legacy.get('blocked_reasons', [])) - 5} more")
PY
```

Output:

```text
get-only-legacy-safe.request-plan.v1.json
  top_keys=['legacy_http_batch', 'manifest_id', 'request_count', 'requests', 'schema_version', 'source_manifest', 'status_boundary']
  request_count=2 len_requests=2 methods=['GET']
  request_keys=['browser_fallback', 'compliance', 'headers', 'index', 'method', 'target_id', 'url']
  optional_request_keys=['browser_fallback']
  legacy_compatible=True blocked_count=0 target_urls=2 headers=['Accept', 'User-Agent']
targets.example.36b7ab6a20ea.request-plan.v1.json
  top_keys=['legacy_http_batch', 'manifest_id', 'request_count', 'requests', 'schema_version', 'source_manifest', 'status_boundary']
  request_count=5 len_requests=5 methods=['GET']
  request_keys=['artifact_policy', 'browser_fallback', 'compliance', 'headers', 'index', 'method', 'retry', 'target_id', 'url']
  optional_request_keys=['artifact_policy', 'browser_fallback', 'retry']
  legacy_compatible=False blocked_count=12 target_urls=5 headers=['Accept', 'Referer', 'User-Agent']
    blocked: target_app_apollo_io_graphql_0f7d8072: per-target headers cannot be represented in legacy http.batch TL
    blocked: target_app_apollo_io_graphql_0f7d8072: retry policy cannot be represented in legacy http.batch TL
    blocked: target_app_apollo_io_graphql_0f7d8072: artifact_policy cannot be represented in legacy http.batch TL
    blocked: target_app_apollo_io_api_graphql_2ce5fcde: per-target headers cannot be represented in legacy http.batch TL
    blocked: target_app_apollo_io_api_graphql_2ce5fcde: retry policy cannot be represented in legacy http.batch TL
    ... 7 more
targets.v2.example.request-plan.v1.json
  top_keys=['legacy_http_batch', 'manifest_id', 'request_count', 'requests', 'schema_version', 'source_manifest', 'status_boundary']
  request_count=2 len_requests=2 methods=['GET', 'POST']
  request_keys=['artifact_policy', 'body', 'browser_fallback', 'compliance', 'extraction_schema_ref', 'graphql', 'headers', 'index', 'method', 'retry', 'tags', 'target_id', 'url']
  optional_request_keys=['artifact_policy', 'body', 'browser_fallback', 'extraction_schema_ref', 'graphql', 'retry', 'tags']
  legacy_compatible=False blocked_count=8 target_urls=2 headers=['Accept', 'User-Agent']
    blocked: defaults.browser_fallback mode reasoned cannot be represented in legacy http.batch TL
    blocked: example_products_html: retry policy cannot be represented in legacy http.batch TL
    blocked: example_products_html: artifact_policy cannot be represented in legacy http.batch TL
    blocked: example_products_graphql: method POST cannot be represented in legacy http.batch TL
    blocked: example_products_graphql: body cannot be represented in legacy http.batch TL
    ... 3 more
```

Exit code: 0.

### 3. Per-request artifact details

Command:

```text
python3 - <<'PY'
import json
from pathlib import Path
for path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    data = json.loads(path.read_text(encoding='utf-8'))
    print(f"## {path.name}")
    for req in data['requests']:
        header_keys = ','.join(sorted(req.get('headers', {})))
        compat_flags = []
        for key in ('body','graphql','auth_ref','extraction_schema_ref','browser_fallback','artifact_policy','retry','tags'):
            if key in req:
                compat_flags.append(key)
        print(f"{req['index']} {req['target_id']} method={req['method']} url={req['url']} headers=[{header_keys}] extras=[{','.join(compat_flags)}]")
    print()
PY
```

Output:

```text
## get-only-legacy-safe.request-plan.v1.json
0 example_status method=GET url=https://example.com/status headers=[Accept,User-Agent] extras=[browser_fallback]
1 example_products method=GET url=https://example.com/products headers=[Accept,User-Agent] extras=[browser_fallback]

## targets.example.36b7ab6a20ea.request-plan.v1.json
0 target_app_apollo_io_graphql_0f7d8072 method=GET url=https://app.apollo.io/graphql headers=[Accept,Origin,Referer,User-Agent] extras=[browser_fallback,artifact_policy,retry]
1 target_app_apollo_io_api_graphql_2ce5fcde method=GET url=https://app.apollo.io/api/graphql headers=[Accept,Origin,Referer,User-Agent] extras=[browser_fallback,artifact_policy,retry]
2 target_api_apollo_io_graphql_433f268f method=GET url=https://api.apollo.io/graphql headers=[Accept,Referer,User-Agent] extras=[browser_fallback,artifact_policy,retry]
3 target_www_apollo_io_target_4c4653b7 method=GET url=https://www.apollo.io/ headers=[Accept,Referer,User-Agent] extras=[browser_fallback,artifact_policy,retry]
4 target_www_apollo_io_robots.txt_de58b430 method=GET url=https://www.apollo.io/robots.txt headers=[Accept,Referer,User-Agent] extras=[browser_fallback,artifact_policy,retry]

## targets.v2.example.request-plan.v1.json
0 example_products_html method=GET url=https://example.com/products headers=[Accept,User-Agent] extras=[extraction_schema_ref,browser_fallback,artifact_policy,retry,tags]
1 example_products_graphql method=POST url=https://example.com/graphql headers=[Accept,User-Agent] extras=[body,graphql,extraction_schema_ref,browser_fallback,artifact_policy,retry,tags]
```

Exit code: 0.

### 4. Source/report coherence

Command:

```text
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
for path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    plan = json.loads(path.read_text(encoding='utf-8'))
    source = root / plan['source_manifest']['path']
    print(path.name)
    print(f"  source_path={plan['source_manifest']['path']}")
    print(f"  source_schema={plan['source_manifest']['schema_version']}")
    print(f"  source_exists={source.exists()} source_sha_ok={source.exists() and hashlib.sha256(source.read_bytes()).hexdigest()==plan['source_manifest']['sha256']}")
    report = path.with_name(path.name.replace('.request-plan.v1.json','.request-plan-report.json'))
    if report.exists():
        rep = json.loads(report.read_text(encoding='utf-8'))
        print(f"  report={report.name} passed={rep.get('passed')} request_count={rep.get('request_count')} legacy_emitted={rep.get('legacy_tl',{}).get('emitted')} legacy_compatible={rep.get('legacy_tl',{}).get('compatible')}")
    else:
        print('  report=<missing>')
PY
```

Output:

```text
get-only-legacy-safe.request-plan.v1.json
  source_path=artifacts/phase2/request-plans/get-only-legacy-safe.target-manifest.v2.json
  source_schema=tallow.target_manifest.v2
  source_exists=True source_sha_ok=True
  report=get-only-legacy-safe.request-plan-report.json passed=True request_count=2 legacy_emitted=True legacy_compatible=True
targets.example.36b7ab6a20ea.request-plan.v1.json
  source_path=artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
  source_schema=tallow.target_manifest.v2
  source_exists=True source_sha_ok=True
  report=targets.example.36b7ab6a20ea.request-plan-report.json passed=False request_count=5 legacy_emitted=False legacy_compatible=False
targets.v2.example.request-plan.v1.json
  source_path=configs/tallow/targets.v2.example.json
  source_schema=tallow.target_manifest.v2
  source_exists=True source_sha_ok=True
  report=targets.v2.example.request-plan-report.json passed=False request_count=2 legacy_emitted=False legacy_compatible=False
```

Exit code: 0.

### 5. Source manifest/schema contract excerpts

Command:

```text
python3 - <<'PY'
import json
from pathlib import Path
schema = json.loads(Path('schemas/tallow/target-manifest-v2.schema.json').read_text())
print('target-manifest-v2 top required=' + ','.join(schema['required']))
print('target-manifest-v2 top optional=' + ','.join(k for k in schema['properties'] if k not in schema['required']))
target = schema['$defs']['target']
print('target required=' + ','.join(target['required']))
print('target optional=' + ','.join(k for k in target['properties'] if k not in target['required']))
defaults = schema['$defs']['defaults']
print('defaults fields=' + ','.join(defaults['properties']))
policy = schema['$defs']['policy']
print('policy required=' + ','.join(policy['required']))
print('methods=' + ','.join(schema['$defs']['method']['enum']))
print('body_kinds=' + ','.join(schema['$defs']['body']['properties']['kind']['enum']))
print('browser_modes=' + ','.join(schema['$defs']['browserFallback']['properties']['mode']['enum']))
print('artifact_capture_body=' + ','.join(schema['$defs']['artifactPolicy']['properties']['capture_body']['enum']))
legacy = json.loads(Path('configs/tallow/targets.schema.json').read_text())
print('legacy-config top required=' + ','.join(legacy['required']))
print('legacy-config top optional=' + ','.join(k for k in legacy['properties'] if k not in legacy['required']))
PY
```

Output:

```text
target-manifest-v2 top required=schema_version,manifest_id,targets,policy
target-manifest-v2 top optional=description,defaults,migration,schedule,tags
target required=id,url,method,compliance
target optional=headers,body,graphql,auth_ref,extraction_schema_ref,browser_fallback,artifact_policy,retry,tags
defaults fields=headers,retry,browser_fallback,artifact_policy
policy required=allowlist,denylist,robots,rate_limits
methods=GET,POST,PUT,PATCH,DELETE,HEAD
body_kinds=none,json,form,text,bytes_ref
browser_modes=never,reasoned,always
artifact_capture_body=none,redacted,full
legacy-config top required=targets
legacy-config top optional=headers,auth,retry,per_domain,policy
```

Exit code: 0.

### 6. Builder constants/status boundary

Command:

```text
PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
from scripts import build_tallow_request_plan as b
print('METHODS=' + ','.join(sorted(b.METHODS)))
print('REQUIRED_COMPLIANCE=' + ','.join(sorted(b.REQUIRED_COMPLIANCE)))
print('REQUIRED_POLICY=' + ','.join(sorted(b.REQUIRED_POLICY)))
print('DEFAULT_OUTPUT_DIR=' + b.display_path(b.DEFAULT_OUTPUT_DIR))
print('STATUS_BOUNDARY=' + b.build_request_plan({
  'schema_version':'tallow.target_manifest.v2',
  'manifest_id':'probe',
  'targets':[{'id':'t','url':'https://example.com/x','method':'GET','compliance':{
    'source_authority':'public_web','purpose':'p','legal_basis':'legitimate_interest','pii_policy':'no_pii_expected','retention_days':1,'robots_mode':'strict'}}],
  'policy':{'allowlist':{},'denylist':{},'robots':{},'rate_limits':{}}
}, b.ROOT / 'probe.json', '0'*64)['status_boundary'])
PY
```

Output:

```text
METHODS=DELETE,GET,HEAD,PATCH,POST,PUT
REQUIRED_COMPLIANCE=legal_basis,pii_policy,purpose,retention_days,robots_mode,source_authority
REQUIRED_POLICY=allowlist,denylist,rate_limits,robots
DEFAULT_OUTPUT_DIR=artifacts/phase2/request-plans
STATUS_BOUNDARY=Request plan preserves v2 target metadata. Legacy TL output, when emitted, is a downgrade transport only and not runtime proof for full v2 semantics.
```

Exit code: 0.

## Exact request-plan v1 shape emitted today

Observed/generated top-level object:

```text
{
  schema_version: "tallow.request_plan.v1",
  manifest_id: string,
  source_manifest: {
    path: string,
    sha256: string,
    schema_version: string
  },
  request_count: integer,
  requests: [request, ...],
  legacy_http_batch: {
    compatible: boolean,
    blocked_reasons: [string, ...],
    headers: object,
    target_urls: [string, ...]
  },
  status_boundary: string
}
```

Request object emitted by `request_from_target()`:

Required in every emitted request:

- `index`: zero-based source target index after builder filtering/validation.
- `target_id`: copied from source target `id`.
- `url`: copied from source target `url`.
- `method`: copied from source target `method`.
- `headers`: merged object from `defaults.headers` plus target `headers`; target values override default values; only string/string header entries are retained.
- `compliance`: copied from source target `compliance`.

Optional copied only when present on the target:

- `body`
- `graphql`
- `auth_ref`
- `extraction_schema_ref`
- `tags`

Optional inherited from source `defaults` unless present on target:

- `browser_fallback`
- `artifact_policy`
- `retry`

Top-level source manifest fields not copied into the request plan:

- `policy` is not embedded in the plan.
- `description`, `migration`, `schedule`, and top-level `tags` are not embedded.
- The only pointer back to those fields is `source_manifest.path` plus `source_manifest.sha256`.

Runtime implication: direct Linux-native consumption cannot rely on request-plan JSON alone for full governance unless the runner either loads/verifies the source manifest or the request-plan contract is expanded to embed policy/schedule/governance fields.

## Builder validation contract

The builder performs a lightweight manifest check before emitting a plan:

- Requires source `schema_version == "tallow.target_manifest.v2"`.
- Requires non-empty string `manifest_id`.
- Requires non-empty `targets` array.
- Requires `policy` object with keys `allowlist`, `denylist`, `robots`, `rate_limits`.
- Requires each target to be an object, not a legacy string.
- Requires target `id` to match `^[A-Za-z0-9_.:-]+$` and be unique.
- Requires target `url` to start with `http://` or `https://`.
- Requires target `method` in `DELETE, GET, HEAD, PATCH, POST, PUT`.
- Requires target `compliance` object with keys `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, `robots_mode`.

Important gap: this is not full JSON Schema validation. It does not enforce all enum values, nested object shapes, additionalProperties false, rate-limit schema, policy selector semantics, body/graphql/artifact-policy detailed schema, or compliance field types. A runner should either validate the request plan against a new request-plan schema and/or validate the referenced source manifest against `schemas/tallow/target-manifest-v2.schema.json` before execution.

## Legacy compatibility flags and downgrade behavior

`legacy_http_batch.compatible` is `true` only when `blocked_reasons` is empty. The builder still writes the request-plan JSON for incompatible plans. If `--legacy-tl-output` is requested and the plan is incompatible, the builder exits `2` and does not emit the TL file.

Current blockers for legacy `http.batch(urls, concurrency, headers)`:

- `defaults.browser_fallback.mode` exists and is not `never`.
- Any request `method` is not `GET`.
- `body` is present and is not a dict with `kind == "none"`; dict bodies with `kind != "none"` are blocked.
- `graphql` is present.
- Per-target source `headers` are truthy.
- `auth_ref` is present.
- `retry` is present, including inherited/default retry copied into each request.
- Per-target `browser_fallback` is present, even if its mode is `never`.
- `artifact_policy` is present, including inherited/default artifact policy copied into each request.

Fields not currently blocking legacy compatibility:

- `browser_fallback` inherited from defaults when mode is `never`.
- `extraction_schema_ref`.
- `tags`.
- A `body` object with `kind == "none"`.

Runtime implication: `legacy_http_batch` is a downgrade/projection for old TL only. It is not a complete execution contract. A Linux-native runner should consume `requests[]`, not `legacy_http_batch.target_urls`, except for legacy interop checks.

## Current artifact map

- `get-only-legacy-safe.request-plan.v1.json`
  - 2 GET requests.
  - Headers: global `Accept`, `User-Agent`.
  - Extra request metadata: inherited `browser_fallback` only.
  - `legacy_http_batch.compatible=True`.
  - Report says `passed=True`, legacy TL emitted.

- `targets.example.36b7ab6a20ea.request-plan.v1.json`
  - 5 GET requests for Apollo-related URLs.
  - Per-request merged headers include global and per-target/domain headers.
  - Extra request metadata: `browser_fallback`, `artifact_policy`, `retry`.
  - `legacy_http_batch.compatible=False` with 12 blocked reasons.
  - Report says `passed=False`, legacy TL not emitted.

- `targets.v2.example.request-plan.v1.json`
  - 2 requests: one GET HTML target and one POST GraphQL target.
  - Extra request metadata includes `body`, `graphql`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `retry`, `tags`.
  - `legacy_http_batch.compatible=False` with 8 blocked reasons.
  - Report says `passed=False`, legacy TL not emitted.

All three request plans have coherent source-manifest paths and matching SHA-256 values in the local workspace.

## Semantic gaps a Linux-native runner must honor

1. Source manifest policy is not in the plan.
   - Enforce allowlist, denylist, robots, rate limits, cost budget, and approval mode by loading the `source_manifest.path` artifact and verifying its SHA-256, or by expanding the request-plan schema to include a policy snapshot.

2. Request plan has no formal schema.
   - Add `schemas/tallow/request-plan-v1.schema.json` or equivalent before treating plans as a stable runtime interface.

3. Builder validation is weaker than target-manifest v2 schema.
   - Runtime should not assume nested `body`, `graphql`, `retry`, `browser_fallback`, `artifact_policy`, or `compliance` values are well typed merely because the builder emitted them.

4. Per-request headers are the runtime source of truth.
   - They are already merged from defaults and target overrides. Do not recompute from `legacy_http_batch.headers`, which only holds global defaults.

5. `method`, `body`, and `graphql` are preserved but not executed by existing legacy TL.
   - Linux-native runtime must implement non-GET methods, body serialization for `none/json/form/text/bytes_ref`, GraphQL metadata handling, content type/redaction rules, and response artifact handling.

6. `auth_ref` is a reference, not inline credentials.
   - Runtime must resolve it through the intended vault/secret mechanism and must not expect secrets in the plan.

7. Retry and artifact policy are copied per request.
   - Runtime should execute `retry` per request and honor `artifact_policy` for body capture, screenshots, HAR, and snippets. Current legacy downgrade refuses these semantics.

8. Browser fallback has two meanings.
   - Default `mode=never` may appear in a compatible safe plan and means no browser fallback required.
   - `reasoned`/`always`, or per-target browser fallback, indicates runtime/browser work that legacy TL cannot represent.

9. Compliance metadata is per target.
   - Runtime must preserve/enforce retention, robots mode, PII policy, approval fields when present, and legal/purpose metadata in generated run/artifact outputs.

10. `request_count` and `requests.length` should be checked.
    - Existing artifacts are coherent, but runtime should fail closed on mismatch.

11. `source_manifest.path` may be relative or absolute.
    - Builder emits repo-relative paths when the source is under repo root, otherwise absolute paths. Runner path resolution must be explicit and safe.

12. Reports are builder-run reports, not execution reports.
    - `tallow.request_plan_report.v1` records builder output path/hash and legacy TL emission status. It does not prove runtime execution.

## Recommended serial edits

1. Add a formal `tallow.request_plan.v1` JSON Schema covering top-level plan, requests, source manifest, legacy compatibility, and report linkage.
2. Add a Linux-native request-plan runner skeleton that only performs validation first:
   - parse plan;
   - assert `schema_version`;
   - verify `request_count == len(requests)`;
   - verify `source_manifest.sha256`;
   - load and validate source `tallow.target_manifest.v2` policy;
   - print a dry-run execution graph with methods, URLs, headers, body kinds, auth refs, retry, browser fallback, artifact policy, and compliance.
3. Add local/mock tests for runner validation using the three existing artifacts.
4. Add fail-closed policy checks before network execution: allowlist, denylist, robots mode, rate limits, approvals, and PII/retention policy.
5. Implement actual HTTP execution in the narrowest next slice using local/mock endpoints first; do not start with live scraping.
6. Add artifact/run output schema for runtime proof, separate from request-plan builder report.

## Validation/gate commands

Recommended local gates for the next slice:

```text
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 -m py_compile scripts/build_tallow_request_plan.py
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
for plan_path in sorted(Path('artifacts/phase2/request-plans').glob('*.request-plan.v1.json')):
    plan = json.loads(plan_path.read_text(encoding='utf-8'))
    assert plan['schema_version'] == 'tallow.request_plan.v1'
    assert plan['request_count'] == len(plan['requests'])
    source = root / plan['source_manifest']['path']
    assert source.exists(), source
    assert hashlib.sha256(source.read_bytes()).hexdigest() == plan['source_manifest']['sha256']
    print(f'ok {plan_path}')
PY
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

For the future Linux-native runner, add dry-run commands similar to:

```text
<tallow-request-runner> validate artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json
<tallow-request-runner> validate artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json
<tallow-request-runner> validate artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
<tallow-request-runner> dry-run --no-network artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json
```

## Blockers / risks

- No formal request-plan v1 schema exists yet.
- Request plan omits source `policy`, `schedule`, `migration`, and top-level governance metadata; runner must load source manifest or the plan must be expanded.
- Existing builder validation is intentionally lightweight and weaker than `schemas/tallow/target-manifest-v2.schema.json`.
- Legacy compatibility metadata can be misunderstood as runtime readiness; it only proves old TL downgrade safety for a small GET/global-header subset.
- Runtime proof is still absent for POST/body/GraphQL/auth/retry/browser fallback/artifact-policy semantics.
- No live/browser proof or production compliance gate is provided by the current request-plan builder slice.

## Confidence

High for the current emitted request-plan shape, builder compatibility behavior, and existing artifact map: verified by code inspection, artifact inspection, and passing unit tests.

Medium for downstream runtime recommendations: the gaps are clear, but exact implementation details depend on the upcoming Linux-native runner design and where policy snapshots should live.
