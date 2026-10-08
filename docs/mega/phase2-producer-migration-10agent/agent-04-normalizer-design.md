Summary

Designed a Linux-native, stdlib-only v1 -> v2 target manifest normalizer for serial implementation as scripts/normalize_tallow_targets.py. The normalizer should accept legacy string-target manifests, transitional object targets used by existing PowerShell producers, and already-v2 manifests; emit a deterministic canonical tallow.target_manifest.v2 JSON manifest; and fail closed for unsafe or semantically lossy cases unless explicit compatibility flags are supplied.

The recommended default is compatibility-safe but production-conservative:
- legacy string targets become v2 objects with generated deterministic ids, method GET, conservative compliance fallback, and inherited defaults;
- legacy object targets preserve url/method/headers and map payload/body into v2 body;
- inline auth is not silently migrated because v2 only has auth_ref;
- missing compliance, artifact policy, browser fallback, and policy are synthesized only with warnings and explicit report entries;
- strict/production mode rejects synthesized compliance/policy, unknown legal basis, approval-required targets, inline auth without --auth-ref, and unsupported target keys.

Recommended generated output path when --output is omitted:
artifacts/phase2/normalized-targets/<input-stem>.<input-sha256-12>.target-manifest.v2.json

The output JSON must be deterministic: no timestamps, stable key ordering, two-space indentation, trailing newline, and deterministic id/hash generation.

Evidence reviewed

- docs/mega/phase2-producer-migration-10agent/README.md
  - Confirms this sweep targets BLK-008 v1 string-target manifests -> v2 object-target normalization and Linux/CachyOS producer migration.
  - Requires report-only behavior and exact command evidence.

- configs/tallow/targets.schema.json
  - Current v1-ish schema requires only top-level targets.
  - targets.items is #/$defs/url, so schema-valid targets are string-only HTTP(S) URLs.
  - Current top-level properties are targets, headers, auth, retry, per_domain, policy.
  - policy, when present, requires allowlist, denylist, robots, and rate_limits.

- configs/tallow/targets.example.json
  - Current example has five string targets, global headers, retry, per_domain overrides, and policy.
  - This is the primary legacy fixture source for string-target compatibility.

- schemas/tallow/target-manifest-v2.schema.json
  - Canonical v2 schema requires schema_version, manifest_id, targets, and policy.
  - Each target requires id, url, method, and compliance.
  - v2 target properties include headers, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, compliance, retry, and tags.
  - v2 defaults allow headers, retry, browser_fallback, and artifact_policy.
  - v2 migration metadata includes from_schema_versions, string_targets_default_method, and notes.

- configs/tallow/targets.v2.example.json
  - Canonical example uses schema_version tallow.target_manifest.v2, manifest_id, defaults, object targets, policy, migration, schedule, and tags.
  - Its migration note states legacy URL strings map to object targets with generated ids, method GET, default retry/artifact/compliance policy, and no body/graphql.

- scripts/validate_tallow_contracts.py
  - Existing Linux-native stdlib-only validator checks the Phase 2 contract spine but is intentionally not a full JSON Schema validator.
  - It checks the v2 target example for schema_version, target object type, id uniqueness, HTTP(S) URL, valid method, required compliance object/keys, and required policy keys.

- scripts/prepare_tallow_run_config.ps1
  - Existing legacy producer accepts string targets and objects with url.
  - String target normalization is url + method GET.
  - Object target normalization defaults missing/blank method to GET, uppercases method, and preserves payload.
  - This is evidence for v1 object compatibility, but PowerShell is legacy/non-target for Linux gates.

- scripts/inject_manifest_into_tl.ps1
  - Existing injector can read config.input.targets or manifest.targets, accepts strings/objects, counts non-GET and payload targets, but renders only a URL list and global headers for TL.
  - This proves the normalizer must not imply runtime verification of method/body until the Linux producer/runner consumes canonical objects.

- scripts/policy_manifest_validate.ps1
  - Existing policy validator accepts string targets or object targets with url and validates allowlist/denylist/robots/rate-limits structurally.
  - It is PowerShell-only and therefore evidence, not an active Linux gate.

Commands run and exact outputs

Command 1:

set -o pipefail
cd /mnt/Personal/Nixe
printf 'pwd: '; pwd
printf 'python3: '; python3 --version
python3 -m json.tool configs/tallow/targets.schema.json >/tmp/agent04_targets_schema.json
python3 -m json.tool configs/tallow/targets.example.json >/tmp/agent04_targets_example.json
python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/tmp/agent04_target_manifest_v2_schema.json
python3 -m json.tool configs/tallow/targets.v2.example.json >/tmp/agent04_targets_v2_example.json
wc -l /tmp/agent04_targets_schema.json /tmp/agent04_targets_example.json /tmp/agent04_target_manifest_v2_schema.json /tmp/agent04_targets_v2_example.json

Exact output:

pwd: /mnt/Personal/Nixe
python3: Python 3.11.14
  425 /tmp/agent04_targets_schema.json
  108 /tmp/agent04_targets_example.json
  477 /tmp/agent04_target_manifest_v2_schema.json
  155 /tmp/agent04_targets_v2_example.json
 1165 total

Command 2:

cd /mnt/Personal/Nixe && python3 - <<'PY'
import json
from pathlib import Path
for rel in [
    'configs/tallow/targets.schema.json',
    'schemas/tallow/target-manifest-v2.schema.json',
    'configs/tallow/targets.example.json',
    'configs/tallow/targets.v2.example.json',
]:
    data=json.loads(Path(rel).read_text())
    print(f'FILE {rel}')
    if rel.endswith('targets.schema.json'):
        print(' required=' + ','.join(data.get('required', [])))
        print(' targets_items=' + json.dumps(data['properties']['targets']['items'], sort_keys=True))
        print(' top_props=' + ','.join(data['properties'].keys()))
        print(' policy_required=' + ','.join(data['$defs']['policy']['required']))
    elif rel.endswith('target-manifest-v2.schema.json'):
        print(' required=' + ','.join(data.get('required', [])))
        print(' target_required=' + ','.join(data['$defs']['target']['required']))
        print(' target_props=' + ','.join(data['$defs']['target']['properties'].keys()))
        print(' defaults_props=' + ','.join(data['$defs']['defaults']['properties'].keys()))
        print(' compliance_required=' + ','.join(data['$defs']['compliance']['required']))
        print(' policy_required=' + ','.join(data['$defs']['policy']['required']))
        print(' migration_props=' + ','.join(data['$defs']['migration']['properties'].keys()))
    elif rel.endswith('targets.example.json'):
        print(' target_count=' + str(len(data['targets'])))
        print(' target_types=' + ','.join(sorted({type(t).__name__ for t in data['targets']})))
        print(' has_policy=' + str(isinstance(data.get('policy'), dict)).lower())
        print(' top_props=' + ','.join(data.keys()))
    else:
        print(' schema_version=' + data.get('schema_version',''))
        print(' target_count=' + str(len(data['targets'])))
        print(' target_ids=' + ','.join(t['id'] for t in data['targets']))
        print(' has_defaults=' + str(isinstance(data.get('defaults'), dict)).lower())
        print(' has_migration=' + str(isinstance(data.get('migration'), dict)).lower())
PY

Exact output:

FILE configs/tallow/targets.schema.json
 required=targets
 targets_items={"$ref": "#/$defs/url"}
 top_props=targets,headers,auth,retry,per_domain,policy
 policy_required=allowlist,denylist,robots,rate_limits
FILE schemas/tallow/target-manifest-v2.schema.json
 required=schema_version,manifest_id,targets,policy
 target_required=id,url,method,compliance
 target_props=id,url,method,headers,body,graphql,auth_ref,extraction_schema_ref,browser_fallback,artifact_policy,compliance,retry,tags
 defaults_props=headers,retry,browser_fallback,artifact_policy
 compliance_required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
 policy_required=allowlist,denylist,robots,rate_limits
 migration_props=from_schema_versions,string_targets_default_method,notes
FILE configs/tallow/targets.example.json
 target_count=5
 target_types=str
 has_policy=true
 top_props=targets,headers,retry,per_domain,policy
FILE configs/tallow/targets.v2.example.json
 schema_version=tallow.target_manifest.v2
 target_count=2
 target_ids=example_products_html,example_products_graphql
 has_defaults=true
 has_migration=true

Command 3:

cd /mnt/Personal/Nixe && python3 scripts/validate_tallow_contracts.py

Exact output:

contract validation passed

Command 4:

cd /mnt/Personal/Nixe && python3 - <<'PY'
from pathlib import Path
paths = sorted(str(p) for p in Path('scripts').glob('*normalize*tallow*')) + sorted(str(p) for p in Path('scripts').glob('*target*manifest*.py'))
print('candidate_normalizer_scripts=' + (','.join(paths) if paths else '<none>'))
report = Path('docs/mega/phase2-producer-migration-10agent/agent-04-normalizer-design.md')
print('report_exists_before=' + str(report.exists()).lower())
PY

Exact output:

candidate_normalizer_scripts=<none>
report_exists_before=false

Command 5:

cd /mnt/Personal/Nixe && git status --short -- docs/mega/phase2-producer-migration-10agent/agent-04-normalizer-design.md

Exact output:

?? docs/mega/phase2-producer-migration-10agent/agent-04-normalizer-design.md

Recommended serial edits

1. Add scripts/normalize_tallow_targets.py

Implementation requirements:
- Python 3 stdlib only: argparse, json, hashlib, re, sys, pathlib, urllib.parse, copy, typing.
- Linux-native: no PowerShell dependency, no external jsonschema dependency, no network calls.
- No timestamps or platform-specific path separators in generated JSON.
- Deterministic JSON writer: json.dumps(obj, indent=2, sort_keys=True, ensure_ascii=False) + "\n".
- Exit 0 only when output is valid under the script's built-in v2 semantic checks.
- Exit nonzero with compact stderr on parse/validation errors.
- Emit optional JSON report with warnings, errors, source hash, output hash, and normalization actions.

Recommended CLI:

python3 scripts/normalize_tallow_targets.py \
  --input configs/tallow/targets.example.json \
  [--output artifacts/phase2/normalized-targets/targets.example.<sha12>.target-manifest.v2.json] \
  [--report-path artifacts/phase2/normalized-targets/targets.example.<sha12>.normalization-report.json] \
  [--mode compat|strict|production] \
  [--check] \
  [--stdout] \
  [--force] \
  [--manifest-id <id>] \
  [--description <text>] \
  [--auth-ref <ref>] \
  [--default-purpose <purpose>] \
  [--default-retention-days <int>] \
  [--default-robots-mode strict|advisory|off] \
  [--default-browser-fallback never|reasoned|always] \
  [--default-capture-body none|redacted|full] \
  [--allow-synthesized-policy] \
  [--allow-synthesized-compliance] \
  [--allow-unknown-legacy-keys]

Flag semantics:
- --input: required path to JSON manifest; use - for stdin only if --output or --stdout is supplied.
- --output: optional. If omitted and --stdout is not set, write to artifacts/phase2/normalized-targets/<input-stem>.<input-sha256-12>.target-manifest.v2.json.
- --report-path: optional normalization report. If omitted, no report is written. If supplied, parent dirs are created.
- --stdout: print normalized v2 manifest to stdout and do not write --output.
- --check: validate and normalize in memory, print summary, write no manifest; report may still be written only if --report-path is supplied.
- --force: allow overwriting an existing --output file. Without --force, existing output is an error.
- --mode compat: default migration mode. Allows synthesized policy/compliance/artifact/browser defaults but records warnings.
- --mode strict: rejects missing policy, missing target compliance, inline auth without --auth-ref, unknown legacy object keys, duplicate target identity, and unsupported request semantics.
- --mode production: strict plus rejects compliance.source_authority=unknown, legal_basis=unknown, pii_policy=allow_with_approval/block without approval_ref, requires_approval=true without approval_ref, robots_mode=off, artifact_policy.capture_body=full unless an explicit approval_ref exists.
- --manifest-id: explicit v2 manifest_id. Must match ^[A-Za-z0-9_.:-]+$.
- --auth-ref: maps any legacy top-level/per-domain auth object to target.auth_ref. Without it, legacy auth mode other than none is an error in strict/production and a warning plus omitted auth in compat only if the user also supplies an explicit --allow-unsafe-auth-drop flag. Prefer not to add that unsafe flag unless serial integrators truly need it.
- --default-purpose: default legacy compliance purpose. Recommended default: legacy_manifest_migration.
- --default-retention-days: default 30; must be >= 1.
- --default-robots-mode: overrides fallback robots mode when no policy.robots.mode exists; default strict.
- --default-browser-fallback: default never, because browser execution is not yet Linux-runtime-verified.
- --default-capture-body: default redacted.
- --allow-synthesized-policy and --allow-synthesized-compliance: optional aliases if integrators want strict mode with only one fallback permitted. In compat mode these are effectively true but warnings are still emitted.
- --allow-unknown-legacy-keys: in compat mode, store warnings and ignore unknown legacy object keys. In strict/production unknown keys are errors.

Generated output path semantics:
- Resolve --input relative to repo root/current working directory exactly as pathlib.Path does.
- Compute input_sha256 from raw input bytes.
- If --output omitted and input is a file:
  artifacts/phase2/normalized-targets/<safe-stem>.<input_sha256[:12]>.target-manifest.v2.json
- safe-stem is the input filename stem with characters outside [A-Za-z0-9_.:-] replaced by underscore.
- If input is stdin, require --output or --stdout because a deterministic path cannot be chosen until bytes are consumed and stdin has no stable source name.

Input detection:
- If schema_version == tallow.target_manifest.v2: treat as v2 input. Validate, canonicalize key order, optionally fill top-level defaults only if absent and mode is compat. Do not rewrite explicit target ids.
- If schema_version is absent or not tallow.target_manifest.v2: treat as legacy v1/compat input.
- Legacy input must be a JSON object with non-empty targets array.
- Legacy targets entries may be strings or objects with at least url.
- Transitional object target supported keys should be: id, url, method, headers, payload, body, graphql, auth_ref, extraction_schema_ref, browser_fallback, artifact_policy, compliance, retry, tags. payload is accepted only as legacy alias for body.

Canonical v2 top-level output shape:

{
  "schema_version": "tallow.target_manifest.v2",
  "manifest_id": "...",
  "description": "... optional ...",
  "defaults": {
    "headers": { ... optional ... },
    "retry": { ... optional ... },
    "browser_fallback": { ... },
    "artifact_policy": { ... }
  },
  "targets": [ ... canonical target objects ... ],
  "policy": { ... },
  "migration": {
    "from_schema_versions": ["legacy-string-targets", "configs/tallow/targets.schema.json"],
    "string_targets_default_method": "GET",
    "notes": "Generated by scripts/normalize_tallow_targets.py from legacy-compatible input."
  },
  "schedule": { "mode": "manual" },
  "tags": ["normalized", "phase2"]
}

Manifest id semantics:
- If --manifest-id supplied, use it after pattern validation.
- Else if input has valid manifest_id, preserve it.
- Else if input has valid id/name-like value, do not guess; avoid undocumented aliases.
- Else generate: normalized:<sha256(canonical_identity_json)[:16]>.
- canonical_identity_json is a sorted-key compact JSON object containing normalized target identities and policy selector/rate-limit shape, not source path and not timestamps. This keeps the id stable across machines and output locations.

Target id semantics:
- If target.id exists, validate pattern ^[A-Za-z0-9_.:-]+$ and preserve.
- Else generate deterministic id:
  - request_identity = compact sorted JSON containing method, normalized_url_for_identity, body_digest, graphql operation_name/type if present.
  - normalized_url_for_identity lowercases scheme and host, strips default ports 80/443, uses / for an empty path, and preserves query order exactly.
  - digest = sha256(request_identity UTF-8).hexdigest()[:16].
  - slug_source = <host> + "_" + <path without leading slash or root>.
  - slug = lowercase slug_source with all characters outside [A-Za-z0-9_.:-] replaced by _, collapsed _, trimmed to 48 chars, fallback target.
  - id = tgt:<slug>:<digest>.
- Duplicate target ids are errors. Do not auto-suffix because suffixing hides duplicate identity and can be order-dependent.
- Duplicate legacy string URLs are errors even if the old schema already intended uniqueItems.

URL and method semantics:
- Trim surrounding whitespace on URL input.
- Require http:// or https://, non-empty host, and no fragment-only values.
- Preserve the trimmed URL string in output target.url; only use normalized URL for id/policy checks.
- String targets always become method GET.
- Object target method defaults to GET when missing or blank; otherwise uppercase and require one of GET, POST, PUT, PATCH, DELETE, HEAD.
- HEAD/GET should not have a non-none body unless --mode compat and the body came from legacy payload; in strict/production, body on GET/HEAD is an error.

Body/payload semantics:
- If target.body exists, validate it against the v2 body subset: object with kind in none/json/form/text/bytes_ref and optional value/content_type/redaction.
- If target.payload exists and body is absent:
  - dict/list -> body.kind=json, body.value=<payload>, content_type=application/json, redaction=hash.
  - string -> body.kind=text, body.value=<payload>, content_type=text/plain; charset=utf-8, redaction=hash.
  - null -> body.kind=none.
  - other scalar -> body.kind=json, body.value=<payload>, content_type=application/json, redaction=hash.
- If both body and payload exist, error unless they are semantically identical after normalization.
- If body.kind != none and method is missing, set method POST only for legacy object payloads if there was no explicit method; otherwise preserve explicit method and validate.

GraphQL semantics:
- Preserve explicit target.graphql if present and v2-valid.
- If body.value/payload is an object containing query and/or variables, infer graphql only when --mode compat and no explicit graphql exists:
  - operation_type=query unless the query string starts with mutation after whitespace/comments; mutation if it starts with mutation.
  - operation_name may be omitted; optionally parse the first operation name with a simple regex, but do not require it.
  - variables copied from body.value.variables when it is an object.
- In strict/production, do not infer GraphQL silently; require explicit graphql if GraphQL-specific execution matters.

Headers semantics:
- Top-level legacy headers -> output defaults.headers.
- Values must be strings; in compat mode scalar values may be stringified with warnings, strict/production require strings.
- Target-level headers -> output target.headers.
- Legacy per_domain.<host>.headers apply to every target whose normalized host exactly matches <host>; they become target.headers overlays. This encodes current intent without inventing a v2 per_domain field that the schema does not allow.
- Effective runtime merge should be defaults.headers overlaid by target.headers; document this in the normalizer report until a runtime planner owns it.

Retry semantics:
- v2 defaults.retry accepts max_attempts, retry_on_error_kinds, and backoff_ms.
- Map legacy retry.max_attempts -> defaults.retry.max_attempts.
- Map legacy retry.backoff_ms -> defaults.retry.backoff_ms.
- Map legacy retry.retry_on_transport_errors=true -> add transport, dns, tls, timeout to retry_on_error_kinds.
- Map legacy retry.retry_on_status:
  - 408 -> timeout
  - 429 -> rate_limited
  - 500-599 -> http_5xx
  - 400-499 other than 408/429 -> http_4xx
- Drop legacy wave_concurrency from the v2 manifest because the v2 schema has no field for it; record warning retry.wave_concurrency.unmapped. Future launcher config/planner should own concurrency.
- Apply per-domain retry only when it can be represented as target.retry. Unrepresentable wave_concurrency remains a warning.

Compliance fallback rules:
- If target.compliance exists, validate required v2 keys and enum values.
- Else if top-level compliance exists and is v2-shaped, copy it to every target lacking compliance.
- Else synthesize in compat mode:
  {
    "source_authority": "unknown",
    "purpose": "legacy_manifest_migration",
    "legal_basis": "unknown",
    "pii_policy": "redact",
    "retention_days": 30,
    "robots_mode": <legacy policy.robots.mode or default strict>,
    "requires_approval": true
  }
- In strict mode, synthesized compliance requires --allow-synthesized-compliance.
- In production mode, synthesized compliance is always an error unless an explicit approval_ref is supplied and policy.approval_mode allows it.
- If compliance.robots_mode conflicts with top-level policy.robots.mode, strict/production should error; compat should preserve target compliance and warn.

Artifact fallback rules:
- If target.artifact_policy exists, validate it.
- Else if defaults.artifact_policy exists, rely on defaults.
- Else synthesize defaults.artifact_policy:
  {
    "capture_body": "redacted",
    "screenshots": "on_fallback_failure",
    "har": "on_fallback_failure",
    "response_snippet_bytes": 4096
  }
- If pii_policy is block, production mode should require capture_body=none.
- If capture_body=full, production mode should require approval_ref or fail.
- Do not create artifact-manifest records; this script only normalizes target manifests.

Browser fallback rules:
- If target.browser_fallback exists, validate it.
- Else if defaults.browser_fallback exists, rely on defaults.
- Else synthesize defaults.browser_fallback:
  { "mode": "never" }
- Rationale: browser fallback is not proven as a Linux runtime gate in this migration path. Users can opt into reasoned/always explicitly.

Policy fallback rules:
- If legacy/v2 policy exists, preserve v2-compatible allowlist, denylist, robots, rate_limits, cost_budget, approval_mode after validation.
- If policy is missing and mode is compat or --allow-synthesized-policy is supplied, synthesize a conservative policy:
  - allowlist.domains = sorted unique target hosts.
  - allowlist.url_patterns = sorted unique scheme://host/* patterns.
  - denylist.url_patterns = [].
  - robots.mode = default strict or --default-robots-mode.
  - rate_limits.per_domain.<host> = { "requests_per_minute": 60, "concurrent": 4, "cooldown_ms": 250 }.
  - rate_limits.per_ip_pool.default = { "requests_per_minute": 120, "concurrent": 8, "cooldown_ms": 100 }.
  - approval_mode = required_for_sensitive.
- In strict/production, missing policy is an error unless explicit synthesis flag is used; in production, synthesized policy should still block robots.mode=off.
- Validate every target host is covered by allowlist and not matched by denylist. Implement simple wildcard matching with fnmatch, case-insensitive host checks, and URL-pattern checks compatible with existing policy docs.

Validation checks the normalizer should perform:
- JSON parse and root object type.
- targets exists, is array, and is non-empty.
- every target is string or object; no null/number/array target entries.
- URL is HTTP(S), host exists, no empty strings.
- method enum valid after normalization.
- id/manifest_id pattern valid.
- generated/preserved target ids unique.
- headers are object with non-empty string keys and string values; scalar stringification only in compat with warnings.
- body/graphql/browser_fallback/artifact_policy/compliance/retry/policy enums and required keys match v2 schema subset.
- auth_ref must be string if present; legacy inline auth must not be silently embedded.
- tags arrays must contain unique strings.
- policy allowlist/denylist/rate_limits/robots shape valid.
- every target has compliance, and every output target has id/url/method/compliance.
- no top-level keys outside v2 output schema.
- no target keys outside v2 output schema.
- output itself passes the same semantic validator before writing.

2. Add tests as stdlib unittest, not pytest

Recommended file:
tests/test_normalize_tallow_targets.py

Use subprocess.run against python3 scripts/normalize_tallow_targets.py so tests prove the CLI interface, not just helper functions. Use tempfile.TemporaryDirectory for outputs and compare JSON objects plus exact deterministic file bytes where appropriate.

3. Add fixtures under tests/fixtures/tallow-target-normalizer/

Recommended valid input fixtures:

- legacy_string_minimal.input.json
  {
    "targets": ["https://example.com/products"]
  }

Expected normalized properties:
  schema_version=tallow.target_manifest.v2
  one target
  target.url=https://example.com/products
  target.method=GET
  target.id starts with tgt:example.com_products:
  synthesized policy allowlists example.com
  compliance.requires_approval=true
  defaults.browser_fallback.mode=never
  defaults.artifact_policy.capture_body=redacted

- legacy_v1_apollo.input.json
  Copy of configs/tallow/targets.example.json or a reduced Apollo fixture.

Expected normalized properties:
  five targets
  all methods GET
  defaults.headers has Accept/User-Agent/Referer
  per-domain app.apollo.io Origin copied to matching target.headers
  policy preserved
  retry wave_concurrency warning exists in report

- legacy_object_post_payload.input.json
  {
    "targets": [
      {
        "url": "https://example.com/graphql",
        "method": "post",
        "payload": {
          "query": "query Products { products { name } }",
          "variables": {}
        }
      }
    ],
    "policy": {
      "allowlist": { "domains": ["example.com"] },
      "denylist": {},
      "robots": { "mode": "strict" },
      "rate_limits": {
        "per_domain": { "example.com": { "requests_per_minute": 60 } },
        "per_ip_pool": { "default": { "requests_per_minute": 120 } }
      }
    }
  }

Expected normalized properties:
  method=POST
  body.kind=json
  body.content_type=application/json
  body.redaction=hash
  graphql.operation_type=query may be inferred in compat, or a warning explains no strict inference.

- legacy_per_domain_extra.input.json
  {
    "targets": ["https://example.com/a"],
    "headers": {"Accept": "application/json"},
    "per_domain": {
      "example.com": {
        "headers": {"X-Test": "1"},
        "extra_targets": ["https://example.com/b"]
      }
    }
  }

Expected normalized properties:
  two targets
  defaults.headers.Accept preserved
  both targets have target.headers.X-Test=1

- v2_passthrough.input.json
  Reduced copy of configs/tallow/targets.v2.example.json.

Expected normalized properties:
  existing ids preserved
  no synthesized compliance warnings
  output is stable over repeated runs.

Recommended invalid fixtures:
- invalid_empty_targets.input.json: {"targets": []}
- invalid_bad_url.input.json: {"targets": ["ftp://example.com/a"]}
- invalid_object_missing_url.input.json: {"targets": [{"method": "GET"}]}
- invalid_duplicate_explicit_id.input.json: two object targets with id dup.
- invalid_inline_auth_strict.input.json: legacy auth mode bearer without --auth-ref.
- invalid_missing_policy_production.input.json: target only, run with --mode production.
- invalid_unknown_key_strict.input.json: object target with unexpected field, run with --mode strict.

4. Add golden expected outputs for a minimal subset

Recommended expected fixtures:
- legacy_string_minimal.expected.v2.json
- legacy_object_post_payload.expected.v2.json
- v2_passthrough.expected.v2.json

Keep golden outputs small and exact-byte deterministic. Larger Apollo/per-domain fixtures can be asserted structurally to reduce churn.

5. Integrate with existing contract validation

After the normalizer lands, update scripts/validate_tallow_contracts.py or add a sibling gate to run the normalizer over fixture inputs and validate the outputs. Keep the existing script stdlib-only.

Validation/gate commands

Recommended proof commands after implementation:

python3 -m py_compile scripts/normalize_tallow_targets.py tests/test_normalize_tallow_targets.py

Core fixture gates:

cd /mnt/Personal/Nixe
python3 scripts/normalize_tallow_targets.py \
  --input tests/fixtures/tallow-target-normalizer/legacy_string_minimal.input.json \
  --output /tmp/legacy_string_minimal.normalized.json \
  --report-path /tmp/legacy_string_minimal.normalization-report.json \
  --force
python3 -m json.tool /tmp/legacy_string_minimal.normalized.json >/dev/null
python3 -m json.tool /tmp/legacy_string_minimal.normalization-report.json >/dev/null

Determinism gate:

cd /mnt/Personal/Nixe
python3 scripts/normalize_tallow_targets.py --input tests/fixtures/tallow-target-normalizer/legacy_string_minimal.input.json --output /tmp/norm-a.json --force
python3 scripts/normalize_tallow_targets.py --input tests/fixtures/tallow-target-normalizer/legacy_string_minimal.input.json --output /tmp/norm-b.json --force
cmp /tmp/norm-a.json /tmp/norm-b.json
sha256sum /tmp/norm-a.json /tmp/norm-b.json

Golden comparison gates:

cd /mnt/Personal/Nixe
python3 scripts/normalize_tallow_targets.py --input tests/fixtures/tallow-target-normalizer/legacy_string_minimal.input.json --stdout > /tmp/legacy_string_minimal.stdout.json
cmp /tmp/legacy_string_minimal.stdout.json tests/fixtures/tallow-target-normalizer/legacy_string_minimal.expected.v2.json

Strict/production negative gates:

cd /mnt/Personal/Nixe
! python3 scripts/normalize_tallow_targets.py --mode strict --input tests/fixtures/tallow-target-normalizer/invalid_empty_targets.input.json --check
! python3 scripts/normalize_tallow_targets.py --mode strict --input tests/fixtures/tallow-target-normalizer/invalid_bad_url.input.json --check
! python3 scripts/normalize_tallow_targets.py --mode strict --input tests/fixtures/tallow-target-normalizer/invalid_object_missing_url.input.json --check
! python3 scripts/normalize_tallow_targets.py --mode strict --input tests/fixtures/tallow-target-normalizer/invalid_duplicate_explicit_id.input.json --check
! python3 scripts/normalize_tallow_targets.py --mode strict --input tests/fixtures/tallow-target-normalizer/invalid_inline_auth_strict.input.json --check
! python3 scripts/normalize_tallow_targets.py --mode production --input tests/fixtures/tallow-target-normalizer/invalid_missing_policy_production.input.json --check

Unit test gate:

cd /mnt/Personal/Nixe
python3 -m unittest tests.test_normalize_tallow_targets

Existing Phase 2 contract gate:

cd /mnt/Personal/Nixe
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json

Optional no-write check for current legacy example:

cd /mnt/Personal/Nixe
python3 scripts/normalize_tallow_targets.py \
  --input configs/tallow/targets.example.json \
  --check \
  --report-path /tmp/targets.example.normalization-report.json
python3 -m json.tool /tmp/targets.example.normalization-report.json >/dev/null

Blockers / risks

- No normalizer script exists yet; this report only designs it.
- v2 target schema has no per_domain field and no wave_concurrency field, so legacy per-domain headers/retry/concurrency cannot be represented perfectly. The recommended workaround is target.headers overlays and warning reports for unmapped concurrency.
- v2 has auth_ref but no inline auth object. Legacy inline auth cannot be migrated safely without an operator-provided auth_ref. Silent dropping would be dangerous.
- Synthesized compliance and policy are necessary for compatibility with minimal string-target manifests, but they are not production proof. Production mode must fail closed unless explicit approval/compliance data exists.
- Existing PowerShell scripts preserve method/payload in intermediate config but the TL injection path still renders URL-only batches. Normalized v2 output is contract-defined, not runtime-verified, until Linux runner/injection consumes target objects.
- JSON Schema full validation is not available in stdlib. The script should implement explicit semantic checks for the subset it emits and relies on, matching the existing contract validator style.
- GraphQL inference from legacy payload is heuristic. Strict/production modes should require explicit graphql metadata if runtime behavior depends on it.
- Generated ids must not use target array index; index-based ids would change when manifests are reordered. Duplicate identities should error rather than auto-suffix.
- Current policy wildcard semantics are PowerShell-based; Python fnmatch-compatible behavior should be documented and tested to avoid allow/deny drift.

Confidence

High for the proposed normalizer boundaries and required v1/v2 semantics because they are directly grounded in the current v1 schema, v2 schema, canonical v2 example, Linux contract validator, and legacy PowerShell producer behavior.

Medium-high for exact default values. The recommended defaults are conservative and schema-compatible, but serial integrators may choose stricter defaults if they prefer requiring explicit policy/compliance even in compatibility mode.

Medium for GraphQL inference and per-domain retry mapping because current contracts do not fully define those runtime semantics and the active Linux path is not yet producer-migrated.
