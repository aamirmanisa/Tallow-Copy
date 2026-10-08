Summary

BLK-008 target manifest migration is currently contract-defined but not producer-migrated. The legacy v1 contract at configs/tallow/targets.schema.json accepts a single object whose only required top-level key is targets: a non-empty, unique array of HTTP(S) URL strings. Optional top-level headers, auth, retry, per_domain, and policy are accepted, with policy internally strict if present.

The Phase 2 v2 contract at schemas/tallow/target-manifest-v2.schema.json requires schema_version, manifest_id, targets, and policy. Each target is now a first-class object requiring id, url, method, and compliance. The checked v2 example exists at configs/tallow/targets.v2.example.json, is indexed in schemas/tallow/contract-index.json, passes the repo validator, and also validates cleanly against the Draft 2020-12 JSON Schema with jsonschema 4.26.0.

Important nuance: scripts/validate_tallow_contracts.py is not a full JSON Schema validator. For target manifests it checks the canonical example only, and only a subset of the v2 schema invariants: schema_version, non-empty targets, unique target ids, HTTP(S) URL prefix, method enum, presence of compliance keys, and presence of policy keys. The architecture doc explicitly states the current status is contract-defined only; producer/runtime migration remains pending.

Evidence reviewed

1. configs/tallow/targets.schema.json
   - v1 top-level: object, additionalProperties=false, required=[targets].
   - Accepted top-level properties: targets, headers, auth, retry, per_domain, policy.
   - targets: array, minItems=1, uniqueItems=true, items are #/$defs/url.
   - url: string, format=uri, pattern=^https?://, minLength=10.
   - headers: object, minProperties=1, non-empty string property names, string values.
   - auth: object, additionalProperties=false, required mode; mode enum none|bearer|basic|api_key|custom_headers; conditional required fields per mode. It does not prohibit irrelevant but known auth fields when a different mode is selected.
   - retry: object, additionalProperties=false; optional max_attempts 1..10, wave_concurrency array length 1..6 with ints 1..5000, retry_on_status unique ints 100..599, retry_on_transport_errors boolean, backoff_ms array length 1..10 with ints 0..600000.
   - per_domain: object keyed by hostname pattern ^[a-zA-Z0-9.-]+$; each override may contain headers, auth, retry, extra_targets. extra_targets is a unique array of v1 URLs.
   - policy: optional top-level, but if present requires allowlist, denylist, robots, rate_limits. allowlist must contain at least one non-empty domains or url_patterns array. denylist selector may be empty. robots.mode enum strict|advisory|off. rate_limits requires non-empty per_domain and per_ip_pool objects with rateLimit entries.

2. schemas/tallow/target-manifest-v2.schema.json
   - v2 top-level: object, additionalProperties=false, required=[schema_version, manifest_id, targets, policy].
   - schema_version const=tallow.target_manifest.v2.
   - manifest_id string pattern ^[A-Za-z0-9_.:-]+$.
   - accepted top-level properties: schema_version, manifest_id, description, targets, defaults, policy, migration, schedule, tags.
   - targets: array, minItems=1, item target object. Schema does not set uniqueItems=true for target objects; uniqueness of target ids is enforced by the repo validator for the example, not by JSON Schema.
   - target required fields: id, url, method, compliance.
   - target additionalProperties=false.
   - target id pattern ^[A-Za-z0-9_.:-]+$.
   - method enum GET|POST|PUT|PATCH|DELETE|HEAD.
   - optional target properties: headers, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, retry, tags.
   - compliance required keys: source_authority, purpose, legal_basis, pii_policy, retention_days, robots_mode. Enums exist for source_authority, legal_basis, pii_policy, robots_mode; retention_days minimum=1.
   - policy required keys: allowlist, denylist, robots, rate_limits. v2 policy is looser than v1 in places: rate_limits is only type object, selector domains are plain strings, and allowlist is not schema-required to be non-empty.
   - migration metadata exists and can record from_schema_versions and string_targets_default_method.

3. configs/tallow/targets.v2.example.json
   - Canonical example has schema_version=tallow.target_manifest.v2 and manifest_id=example-product-listing-demo.
   - Contains defaults for headers, retry, browser_fallback, artifact_policy.
   - Contains two target objects: example_products_html and example_products_graphql.
   - Both targets include required id, url, method, compliance.
   - The GraphQL target demonstrates POST, body.kind=json, body.redaction=hash, and graphql.operation_type=query.
   - Policy includes allowlist, denylist, robots, rate_limits, cost_budget, approval_mode.
   - migration.from_schema_versions includes legacy-string-targets and configs/tallow/targets.schema.json; migration.string_targets_default_method=GET; notes state legacy URL strings map to object targets with generated ids, method GET, default retry/artifact/compliance policy, and no body/graphql.

4. schemas/tallow/contract-index.json
   - Index version is tallow.contract_index.v1.
   - Includes target_manifest_v2 as kind=schema, version=tallow.target_manifest.v2, path=schemas/tallow/target-manifest-v2.schema.json.
   - Includes target_manifest_v2_example as kind=example, version=tallow.target_manifest.v2, path=configs/tallow/targets.v2.example.json.

5. docs/architecture/tallow-phase2-contracts.md
   - Documents target manifest v2 as object-target manifest contract.
   - States validator status: contract-defined and checked by scripts/validate_tallow_contracts.py.
   - States producer status: pending; legacy PowerShell/TL launchers still use older URL/config paths.
   - States migration status: explicit legacy string-target mapping documented in the v2 example.
   - States Phase 2 spine reaches contract-defined only and BLK-008 remains open until producer/runtime migration and gates prove it.

6. scripts/validate_tallow_contracts.py
   - REQUIRED_JSON includes v2 schema, contract index, and v2 example.
   - validate_contract_index checks contract entries are objects, names are unique, paths exist, and JSON loads.
   - validate_target_example checks only configs/tallow/targets.v2.example.json, not arbitrary generated manifests.
   - validate_target_example enforces example schema_version, targets non-empty, target objects, target id presence and uniqueness, HTTP(S) URL prefix, method enum, compliance object and key presence, policy object and required key presence.
   - The script says it is stdlib-only and deliberately not a full JSON Schema validator.

Commands run and exact outputs

Command 1:
python3 - <<'PY'
import json
from pathlib import Path
files = [
    'configs/tallow/targets.schema.json',
    'schemas/tallow/target-manifest-v2.schema.json',
    'configs/tallow/targets.v2.example.json',
    'schemas/tallow/contract-index.json',
    'scripts/validate_tallow_contracts.py',
]
for rel in files:
    path = Path(rel)
    if rel.endswith('.json'):
        data = json.loads(path.read_text(encoding='utf-8'))
        print(f'{rel}: JSON OK; top-level keys={list(data.keys())}')
    else:
        text = path.read_text(encoding='utf-8')
        print(f'{rel}: TEXT OK; lines={text.count(chr(10)) + (0 if text.endswith(chr(10)) else 1)}')
md = Path('docs/architecture/tallow-phase2-contracts.md')
print(f'{md}: exists={md.exists()}; lines={md.read_text(encoding="utf-8").count(chr(10)) if md.exists() else 0}')
PY

Output:
configs/tallow/targets.schema.json: JSON OK; top-level keys=['$schema', '$id', 'title', 'type', 'additionalProperties', 'required', 'properties', '$defs']
schemas/tallow/target-manifest-v2.schema.json: JSON OK; top-level keys=['$schema', '$id', 'title', 'description', 'type', 'additionalProperties', 'required', 'properties', '$defs']
configs/tallow/targets.v2.example.json: JSON OK; top-level keys=['schema_version', 'manifest_id', 'description', 'defaults', 'targets', 'policy', 'migration', 'schedule', 'tags']
schemas/tallow/contract-index.json: JSON OK; top-level keys=['schema_version', 'generated_for_phase', 'contracts']
scripts/validate_tallow_contracts.py: TEXT OK; lines=213
docs/architecture/tallow-phase2-contracts.md: exists=True; lines=70

Command 2:
python3 scripts/validate_tallow_contracts.py

Output:
contract validation passed

Command 3:
python3 - <<'PY'
import json
from pathlib import Path
v1 = json.loads(Path('configs/tallow/targets.schema.json').read_text())
v2 = json.loads(Path('schemas/tallow/target-manifest-v2.schema.json').read_text())
ex = json.loads(Path('configs/tallow/targets.v2.example.json').read_text())
idx = json.loads(Path('schemas/tallow/contract-index.json').read_text())
print('v1.top.required=' + ','.join(v1.get('required', [])))
print('v1.top.additionalProperties=' + str(v1.get('additionalProperties')))
print('v1.top.properties=' + ','.join(v1.get('properties', {}).keys()))
print('v1.target.items.ref=' + v1['properties']['targets']['items']['$ref'])
print('v1.url.pattern=' + v1['$defs']['url']['pattern'])
print('v1.auth.modes=' + ','.join(v1['$defs']['auth']['properties']['mode']['enum']))
print('v1.policy.required=' + ','.join(v1['$defs']['policy']['required']))
print('v2.top.required=' + ','.join(v2.get('required', [])))
print('v2.top.additionalProperties=' + str(v2.get('additionalProperties')))
print('v2.top.properties=' + ','.join(v2.get('properties', {}).keys()))
print('v2.target.required=' + ','.join(v2['$defs']['target']['required']))
print('v2.target.properties=' + ','.join(v2['$defs']['target']['properties'].keys()))
print('v2.method.enum=' + ','.join(v2['$defs']['method']['enum']))
print('v2.compliance.required=' + ','.join(v2['$defs']['compliance']['required']))
print('v2.policy.required=' + ','.join(v2['$defs']['policy']['required']))
print('example.schema_version=' + ex['schema_version'])
print('example.targets.count=' + str(len(ex['targets'])))
print('example.target.ids=' + ','.join(t['id'] for t in ex['targets']))
print('contract_index.target_entries=' + ';'.join(f"{c['name']}|{c['kind']}|{c['version']}|{c['path']}" for c in idx['contracts'] if 'target_manifest' in c['name']))
PY

Output:
v1.top.required=targets
v1.top.additionalProperties=False
v1.top.properties=targets,headers,auth,retry,per_domain,policy
v1.target.items.ref=#/$defs/url
v1.url.pattern=^https?://
v1.auth.modes=none,bearer,basic,api_key,custom_headers
v1.policy.required=allowlist,denylist,robots,rate_limits
v2.top.required=schema_version,manifest_id,targets,policy
v2.top.additionalProperties=False
v2.top.properties=schema_version,manifest_id,description,targets,defaults,policy,migration,schedule,tags
v2.target.required=id,url,method,compliance
v2.target.properties=id,url,method,headers,body,graphql,auth_ref,extraction_schema_ref,browser_fallback,artifact_policy,compliance,retry,tags
v2.method.enum=GET,POST,PUT,PATCH,DELETE,HEAD
v2.compliance.required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
v2.policy.required=allowlist,denylist,robots,rate_limits
example.schema_version=tallow.target_manifest.v2
example.targets.count=2
example.target.ids=example_products_html,example_products_graphql
contract_index.target_entries=target_manifest_v2|schema|tallow.target_manifest.v2|schemas/tallow/target-manifest-v2.schema.json;target_manifest_v2_example|example|tallow.target_manifest.v2|configs/tallow/targets.v2.example.json

Command 4:
python3 - <<'PY'
try:
    import jsonschema
except Exception as exc:
    print('jsonschema import failed:', type(exc).__name__, str(exc))
else:
    print('jsonschema import OK:', getattr(jsonschema, '__version__', 'unknown'))
PY

Output:
<stdin>:6: DeprecationWarning: Accessing jsonschema.__version__ is deprecated and will be removed in a future release. Use importlib.metadata directly to query for jsonschema's version.
jsonschema import OK: 4.26.0

Command 5:
python3 - <<'PY'
import json
from pathlib import Path
from jsonschema import Draft202012Validator, FormatChecker
schema = json.loads(Path('schemas/tallow/target-manifest-v2.schema.json').read_text())
instance = json.loads(Path('configs/tallow/targets.v2.example.json').read_text())
validator = Draft202012Validator(schema, format_checker=FormatChecker())
errors = sorted(validator.iter_errors(instance), key=lambda e: list(e.path))
print(f'targets.v2.example.json validation errors: {len(errors)}')
for err in errors:
    path = '/'.join(str(p) for p in err.absolute_path) or '<root>'
    print(f'- {path}: {err.message}')
PY

Output:
targets.v2.example.json validation errors: 0

Command 6:
python3 - <<'PY'
import json
from pathlib import Path
from jsonschema import Draft202012Validator
for rel in ['configs/tallow/targets.schema.json', 'schemas/tallow/target-manifest-v2.schema.json']:
    schema = json.loads(Path(rel).read_text())
    try:
        Draft202012Validator.check_schema(schema)
    except Exception as exc:
        print(f'{rel}: schema check failed: {type(exc).__name__}: {exc}')
    else:
        print(f'{rel}: Draft202012 schema check OK')
PY

Output:
configs/tallow/targets.schema.json: Draft202012 schema check OK
schemas/tallow/target-manifest-v2.schema.json: Draft202012 schema check OK

Recommended serial edits

1. Implement a v1-to-v2 normalizer as a separate additive producer/migration path; do not mutate the existing v1 schema in place until downstream launchers have a verified v2 consumption path.

2. Normalizer input gate: validate the incoming v1 manifest against configs/tallow/targets.schema.json with a real Draft 2020-12 validator before conversion. The repo validator does not validate v1 manifests.

3. Normalizer output gate: validate generated v2 manifests against schemas/tallow/target-manifest-v2.schema.json with Draft 2020-12 validation plus explicit semantic checks not expressible in the current schema.

4. Required v1-to-v2 mapping invariants:
   - Emit top-level schema_version exactly tallow.target_manifest.v2.
   - Emit a manifest_id matching ^[A-Za-z0-9_.:-]+$; derive deterministically from source filename/config id or require caller input.
   - Convert every v1 targets string into a v2 target object.
   - Decide and document whether per_domain.*.extra_targets are also promoted into v2 targets. Recommendation: include them or fail loudly; do not silently drop them.
   - Generate stable, unique target ids matching ^[A-Za-z0-9_.:-]+$. Use URL-derived slugs with deterministic collision suffixes.
   - Set method=GET for legacy string targets, matching the v2 example migration metadata.
   - Preserve each URL exactly unless canonicalization is explicitly specified; at minimum enforce HTTP(S) and v2 url validity.
   - Add required per-target compliance. Because v1 has no per-target compliance, require a caller-supplied/default compliance template or fail; do not invent legal/compliance values silently.
   - Add required top-level policy. If v1 policy exists, preserve it where v2-compatible. If absent, require a policy template or fail; do not create an unsafe allow-all policy by default.
   - Map v1 top-level headers to v2 defaults.headers unless per-target overrides require target.headers.
   - Map v1 retry to v2 defaults.retry, translating retry_on_status/retry_on_transport_errors into v2 retry_on_error_kinds if policy is defined. This translation is not one-to-one in the schemas and needs an explicit mapping table.
   - Map v1 per_domain headers/retry into per-target overrides for targets whose hostname matches the override key. Domain override matching must be explicit and tested.
   - Do not inline v1 auth secrets into v2. v2 only has auth_ref, and the example notes inline secrets are forbidden. For v1 auth modes bearer/basic/api_key/custom_headers, require an external secret reference or fail; safe non-secret headers can be mapped only with redaction review.
   - Preserve v1 policy allowlist/denylist/robots/rate_limits at top level where shape-compatible. Be aware v2 schema is less strict than v1 for policy.rate_limits and selectors, so keep the stricter v1 semantics in normalizer checks.
   - Emit migration metadata: from_schema_versions should include configs/tallow/targets.schema.json or legacy-string-targets; string_targets_default_method should be GET; notes should document defaults/templates used.
   - Ensure no unknown properties are emitted at top level, target level, defaults, retry, body, graphql, browser_fallback, artifact_policy, compliance, migration, or schedule because v2 uses additionalProperties=false in most nested objects.

5. Extend scripts/validate_tallow_contracts.py or add a new gate so it validates arbitrary generated v2 manifests with the JSON Schema, not just configs/tallow/targets.v2.example.json. Keep the existing stdlib validator if dependency-free checks are desired, but do not treat it as sufficient for BLK-008 runtime migration.

6. Add normalizer fixture tests covering at least:
   - Minimal v1 manifest with only targets.
   - v1 with duplicate target URLs rejected by schema.
   - v1 headers and retry mapped to v2 defaults.
   - v1 per_domain overrides and extra_targets.
   - v1 policy present and absent.
   - v1 auth modes requiring auth_ref or failure.
   - URL/id collision cases for generated target ids.
   - Generated v2 rejected when compliance or policy templates are missing.

Validation/gate commands

Use these as BLK-008 gates after producer migration work:

1. Existing repo contract spine smoke gate:
python3 scripts/validate_tallow_contracts.py

2. Full schema and example validation gate:
python3 - <<'PY'
import json
from pathlib import Path
from jsonschema import Draft202012Validator, FormatChecker
for rel in ['configs/tallow/targets.schema.json', 'schemas/tallow/target-manifest-v2.schema.json']:
    Draft202012Validator.check_schema(json.loads(Path(rel).read_text(encoding='utf-8')))
schema = json.loads(Path('schemas/tallow/target-manifest-v2.schema.json').read_text(encoding='utf-8'))
instance = json.loads(Path('configs/tallow/targets.v2.example.json').read_text(encoding='utf-8'))
errors = sorted(Draft202012Validator(schema, format_checker=FormatChecker()).iter_errors(instance), key=lambda e: list(e.path))
if errors:
    for err in errors:
        print('/'.join(str(p) for p in err.absolute_path) or '<root>', err.message)
    raise SystemExit(1)
print('schemas and v2 example validated')
PY

3. Future generated-manifest gate, once the normalizer exists:
python3 <normalizer_path> --input <v1-manifest.json> --output <generated-v2-manifest.json>
python3 <jsonschema_validate_path_or_inline_snippet> schemas/tallow/target-manifest-v2.schema.json <generated-v2-manifest.json>
python3 scripts/validate_tallow_contracts.py

Blockers / risks

1. BLK-008 is not complete from these files alone. Docs state producer status is pending and runtime migration is not proven.

2. v1 has no schema_version, manifest_id, per-target id, method, compliance, extraction schema ref, browser fallback, artifact policy, or auth_ref. A normalizer must supply or require these values.

3. Compliance and policy defaults are governance-sensitive. Automatically inventing them could create a false compliance record. Prefer explicit templates/CLI args/config defaults and fail when absent.

4. v1 inline auth can include bearer_token, username/password, api_key_value, or custom headers. v2 schema has auth_ref and no inline auth object. Secret externalization is mandatory to avoid leaking credentials into v2 manifests.

5. v1 retry semantics do not directly match v2 retry semantics. v1 has retry_on_status and retry_on_transport_errors; v2 has retry_on_error_kinds. This needs a deliberate mapping to the error taxonomy, not a blind field rename.

6. v2 policy schema is looser than v1 for some policy details. A generated v2 manifest can pass the v2 schema while losing v1 policy strictness unless the normalizer/validator preserves stronger semantic checks.

7. Current repo validator checks only the example target manifest and only a subset of v2 constraints. It should not be the sole acceptance gate for generated manifests.

8. v2 schema does not enforce target id uniqueness across arbitrary manifests. The current validator enforces uniqueness only for the checked example. Generated v2 manifests need an explicit unique-id gate.

Confidence

High. I reviewed all requested files, parsed all JSON files successfully, ran the existing contract validator, checked both v1 and v2 schemas with Draft 2020-12 jsonschema validation, and validated the v2 example against the v2 schema with zero errors. The main uncertainty is outside this audit scope: which producer/launcher should own the normalizer and how compliance/auth templates should be supplied at runtime.
