Summary

Agent 06 audited the compliance/policy/artifact fields relevant to a v1 -> v2 target normalizer and BLK-015 follow-on. The current contracts are good enough for a producer-side normalizer to emit schema-valid v2 target objects with conservative compliance/artifact defaults and to run pre-launch policy checks against allowlist/denylist/robots/rate limits. They are not enough to claim production-gated BLK-015 closure: producer/runtime emission is still pending, PowerShell policy validation is unavailable on this Linux/CachyOS host, artifact manifests are contract-defined only, and the existing policy gate does not cover all v2 policy/compliance/artifact fields.

Practical now-enforceable gates for a v1 -> v2 normalizer:

- Generate object targets from legacy string targets with deterministic ids and `method: "GET"`.
- Require a top-level `policy` object for governed migrations; do not treat schema-only v2 validation as sufficient.
- Validate policy allowlist, denylist, robots mode, and rate limits using the stricter legacy policy shape / policy gate semantics.
- Fail closed when any target is not allowlisted, is denylisted, lacks matching per-domain rate limits, or policy selectors/rate limits are malformed.
- Mirror `policy.robots.mode` into each target `compliance.robots_mode`, or fail on mismatch.
- Inject target-level `compliance` because v2 requires it per target; use conservative defaults only as migration metadata, not as production authorization.
- Default artifact capture conservatively (`capture_body: "none"` or explicitly redacted, screenshots/HAR disabled unless approved) and require later run artifacts to report redaction, retention, and replay state.
- Treat `source_authority: "unknown"`, `legal_basis: "unknown"`, `pii_policy: "block"`, `requires_approval: true` without `approval_ref`, or `robots_mode: "off"` as launch blockers for production-like runs.

Do not close BLK-015 from this work. The architecture doc explicitly says Phase 2 is contract-defined only and BLK-015 remains open until producer/runtime migration and gates prove it.

Evidence reviewed

Primary scoped files:

- `configs/tallow/targets.schema.json`
  - Top-level `policy` is defined but not required by the base schema; when present it requires `allowlist`, `denylist`, `robots`, and `rate_limits`.
  - Legacy policy is strict: `additionalProperties: false`.
  - Allowlist requires at least one domain or URL pattern.
  - Robots mode is limited to `strict`, `advisory`, `off`.
  - Rate limits require `per_domain` and `per_ip_pool`; each rate limit must specify `requests_per_second`, `requests_per_minute`, or `concurrent`.

- `schemas/tallow/target-manifest-v2.schema.json`
  - V2 manifest requires `schema_version`, `manifest_id`, `targets`, and `policy`.
  - Each v2 target requires `id`, `url`, `method`, and `compliance`.
  - Target compliance requires `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, and `robots_mode`.
  - V2 compliance enums include safe schema-valid sentinel values (`source_authority: "unknown"`, `legal_basis: "unknown"`) and strict PII choices (`no_pii_expected`, `redact`, `allow_with_approval`, `block`).
  - V2 target/default artifact policy supports `capture_body`, `screenshots`, `har`, and `response_snippet_bytes`.
  - V2 top-level policy adds optional `cost_budget` and `approval_mode`, but leaves `rate_limits` as an unconstrained object and selectors looser than the legacy policy schema.

- `schemas/tallow/artifact-manifest.schema.json`
  - Artifact manifest requires identity (`artifact_id`, `launch_id`, `run_id`, `generated_at_utc`), `files`, `redaction`, `retention`, and `replay`.
  - Redaction requires only `status`; allowed status includes `unknown`.
  - Retention requires `retention_days` minimum 1 and optionally `delete_after_utc`.
  - Replay requires `safe_to_replay` and optionally `requires_approval`.
  - This is a contract basis for BLK-015 evidence, not an enforcement gate by itself.

- `scripts/policy_manifest_validate.ps1`
  - Accepts legacy string targets and object targets with `url`, so it is structurally reusable for a v1 -> v2 normalizer.
  - Enforces policy object presence for governed runs.
  - Enforces supported policy fields only: `allowlist`, `denylist`, `robots`, `rate_limits`.
  - Validates selector objects, domain/url pattern shapes, target allowlist coverage, denylist blocks, robots mode warnings, per-domain rate limit coverage, per-IP-pool rate limits, and positive capacity values.
  - It does not validate v2 target `compliance`, v2 `artifact_policy`, artifact manifest redaction/retention/replay, credential-vault references, or approval references.
  - It currently treats v2 policy extras `cost_budget` and `approval_mode` as unsupported unknown properties, while the v2 schema allows them.

- `docs/architecture/tallow-phase2-contracts.md`
  - Documents target manifest v2 as contract-defined, producer pending.
  - Documents artifact manifest as contract-defined, producer pending.
  - Defines status semantics: contract-defined, producer-migrated, runtime-verified.
  - States the initial Phase 2 spine reaches contract-defined only and BLK-015 remains open until producer/runtime migration and gates prove it.

- `docs/operations/tallow-contract-validation.md`
  - Confirms `scripts/validate_tallow_contracts.py` is targeted and not a full JSON Schema validator.
  - Confirms it checks v2 example target compliance metadata and top-level policy metadata.
  - Confirms passing the validator does not mean legacy PowerShell producers or Tallow runtime emit the new contracts yet.

Additional contextual evidence inspected:

- `configs/tallow/targets.v2.example.json`
  - Shows intended migration defaults: object targets, generated ids, `method: "GET"` for legacy strings, default artifact/compliance policy, and no body/graphql for migrated strings.
  - Uses compliance defaults of `public_web`, `legitimate_interest`, `no_pii_expected`, `retention_days: 30`, `robots_mode: "strict"`, `requires_approval: false` for the demo. These are example values, not safe universal defaults.

- `scripts/validate_tallow_contracts.py`
  - Confirms the Linux-native validator only checks targeted contract-spine invariants and validates the example has compliance keys; it does not fully validate JSON Schema or runtime producer outputs.

Commands run and exact outputs

Command 1:

```bash
python3 - <<'PY'
import json
from pathlib import Path
files = [
    'configs/tallow/targets.schema.json',
    'schemas/tallow/target-manifest-v2.schema.json',
    'schemas/tallow/artifact-manifest.schema.json',
]
for rel in files:
    path = Path(rel)
    json.loads(path.read_text(encoding='utf-8'))
    print(f'OK JSON {rel}')
PY
python3 scripts/validate_tallow_contracts.py
printf 'pwsh path: '
if command -v pwsh >/dev/null 2>&1; then command -v pwsh; else echo 'not found'; fi
```

Exact output:

```text
OK JSON configs/tallow/targets.schema.json
OK JSON schemas/tallow/target-manifest-v2.schema.json
OK JSON schemas/tallow/artifact-manifest.schema.json
contract validation passed
pwsh path: not found
```

Command 2:

```bash
python3 - <<'PY'
import json, re
from pathlib import Path

def req(obj):
    return ','.join(obj.get('required', []))

legacy = json.loads(Path('configs/tallow/targets.schema.json').read_text())
v2 = json.loads(Path('schemas/tallow/target-manifest-v2.schema.json').read_text())
artifact = json.loads(Path('schemas/tallow/artifact-manifest.schema.json').read_text())
ps = Path('scripts/policy_manifest_validate.ps1').read_text()
print('legacy.policy.required=' + req(legacy['$defs']['policy']))
print('legacy.policy.additionalProperties=' + str(legacy['$defs']['policy'].get('additionalProperties')))
print('legacy.robots.enum=' + ','.join(legacy['$defs']['robotsPolicy']['properties']['mode']['enum']))
print('legacy.rateLimit.required=' + req(legacy['$defs']['rateLimitPolicy']))
print('v2.manifest.required=' + req(v2))
print('v2.target.required=' + req(v2['$defs']['target']))
print('v2.compliance.required=' + req(v2['$defs']['compliance']))
for key in ['source_authority','legal_basis','pii_policy','robots_mode']:
    enum = v2['$defs']['compliance']['properties'][key].get('enum')
    if enum:
        print(f'v2.compliance.{key}.enum=' + ','.join(enum))
print('v2.compliance.retention_days.minimum=' + str(v2['$defs']['compliance']['properties']['retention_days'].get('minimum')))
print('v2.artifact_policy.capture_body.enum=' + ','.join(v2['$defs']['artifactPolicy']['properties']['capture_body']['enum']))
print('v2.artifact_policy.screenshots.enum=' + ','.join(v2['$defs']['artifactPolicy']['properties']['screenshots']['enum']))
print('v2.artifact_policy.har.enum=' + ','.join(v2['$defs']['artifactPolicy']['properties']['har']['enum']))
print('artifact.required=' + req(artifact))
print('artifact.redaction.required=' + req(artifact['$defs']['redaction']))
print('artifact.retention.required=' + req(artifact['$defs']['retention']))
print('artifact.replay.required=' + req(artifact['$defs']['replay']))
for name in ['allowedPolicyProperties', 'allowedProperties']:
    matches = re.findall(r'\$' + re.escape(name) + r' = @\(([^\)]*)\)', ps)
    for m in matches[:3]:
        clean = ','.join(x.strip().strip('"') for x in m.split(',') if x.strip())
        print(f'policy_validator.{name}=' + clean)
PY
```

Exact output:

```text
legacy.policy.required=allowlist,denylist,robots,rate_limits
legacy.policy.additionalProperties=False
legacy.robots.enum=strict,advisory,off
legacy.rateLimit.required=per_domain,per_ip_pool
v2.manifest.required=schema_version,manifest_id,targets,policy
v2.target.required=id,url,method,compliance
v2.compliance.required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
v2.compliance.source_authority.enum=public_web,owned_system,licensed_api,user_provided,unknown
v2.compliance.legal_basis.enum=legitimate_interest,contract,consent,public_task,research,unknown
v2.compliance.pii_policy.enum=no_pii_expected,redact,allow_with_approval,block
v2.compliance.robots_mode.enum=strict,advisory,off
v2.compliance.retention_days.minimum=1
v2.artifact_policy.capture_body.enum=none,redacted,full
v2.artifact_policy.screenshots.enum=never,on_fallback_failure,always
v2.artifact_policy.har.enum=never,on_fallback_failure,always
artifact.required=schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact.redaction.required=status
artifact.retention.required=retention_days
artifact.replay.required=safe_to_replay
policy_validator.allowedPolicyProperties=allowlist,denylist,robots,rate_limits
policy_validator.allowedProperties=domains,url_patterns
policy_validator.allowedProperties=requests_per_second,requests_per_minute,burst,concurrent,cooldown_ms
policy_validator.allowedProperties=per_domain,per_ip_pool
```

Recommended serial edits

1. Add a v1 -> v2 target normalizer stage before any launcher/runtime handoff.
   - Input: legacy `configs/tallow/targets.schema.json` shape with string targets and optional legacy policy.
   - Output: `tallow.target_manifest.v2` object-target manifest.
   - Deterministic target id suggestion: stable slug/hash from URL plus index to preserve uniqueness.
   - Default method: `GET`, matching the Phase 2 migration example.

2. Make governed migration policy fail-closed.
   - Require top-level `policy` for governed runs even though legacy base schema only requires `targets`.
   - Reuse stricter legacy policy shape for allowlist/denylist/robots/rate limits.
   - Reject a migrated v2 manifest if any target is not allowlisted, is denylisted, has no matching per-domain rate limit, or policy has malformed selectors/rate limits.

3. Define conservative normalizer compliance behavior.
   - Prefer explicit user/operator-supplied compliance metadata over defaults.
   - If defaults must be synthesized for migration, mark them as non-authorizing: for example `source_authority: "unknown"`, `legal_basis: "unknown"`, explicit migration purpose, `requires_approval: true`, and an approval blocker until reviewed.
   - Mirror top-level robots mode to target compliance, but block production-like runs on `robots_mode: "off"` unless an approval reference exists.
   - Require `retention_days >= 1`; for production, use a documented default/maximum from policy rather than relying on schema minimum alone.

4. Add producer-side compliance gates beyond schema validation.
   - Block `source_authority: "unknown"` and `legal_basis: "unknown"` for production profiles.
   - Block `pii_policy: "block"` launches outright.
   - Require `approval_ref` when `pii_policy: "allow_with_approval"`, `requires_approval: true`, `robots_mode: "off"`, or non-default artifact capture is requested.
   - Reject inline secrets; only allow `auth_ref` / vault references for v2 target auth.

5. Align policy validator with v2 policy before using it as a v2 gate.
   - Option A: allow and validate v2 `cost_budget` and `approval_mode` in `scripts/policy_manifest_validate.ps1`.
   - Option B: have the normalizer pass a policy-gate projection containing only `allowlist`, `denylist`, `robots`, and `rate_limits`, then validate v2 extras separately.
   - Without this, a canonical v2 policy containing `cost_budget` / `approval_mode` conflicts with the current PowerShell validator allowlist.

6. Add Linux-native policy validation or wire equivalent checks into `scripts/validate_tallow_contracts.py` / a new validator.
   - `pwsh` is not installed on this host, so `scripts/policy_manifest_validate.ps1` cannot be the only gate for the active Linux/CachyOS platform.
   - The Linux contract validator currently validates the example and contract spine, not arbitrary producer output or full JSON Schema constraints.

7. Connect artifact policy to emitted artifact manifests.
   - Normalizer default should be conservative: `capture_body: "none"` or explicitly redacted, screenshots/HAR `never` unless approved, and small/zero snippets unless a redaction path is proven.
   - Runtime producer should emit `tallow.artifact_manifest.v1` per run with redaction, retention, replay, and file redaction status.
   - Gate should fail production artifacts when redaction status is `failed`/`unknown`, file redaction is `raw` unexpectedly, retention is missing/mismatched, or replay is marked safe without policy support.

8. Tighten or complement `schemas/tallow/target-manifest-v2.schema.json` policy constraints.
   - Current v2 selectors are looser than legacy policy selectors.
   - Current v2 `rate_limits` is just `type: object`.
   - If full schema validation is intended to catch policy mistakes, v2 should reference stricter selector/rate-limit defs or the validator must enforce them.

Validation/gate commands

Use these after serial edits are made. These are recommended gate commands, not BLK-015 closure evidence by themselves.

```bash
python3 scripts/validate_tallow_contracts.py
```

Expected current output:

```text
contract validation passed
```

Parse targeted JSON contract files:

```bash
python3 - <<'PY'
import json
from pathlib import Path
for rel in [
    'configs/tallow/targets.schema.json',
    'schemas/tallow/target-manifest-v2.schema.json',
    'schemas/tallow/artifact-manifest.schema.json',
]:
    json.loads(Path(rel).read_text(encoding='utf-8'))
    print(f'OK JSON {rel}')
PY
```

Recommended normalizer gate sequence once implemented:

```bash
python3 scripts/normalize_tallow_targets_v1_to_v2.py \
  --input configs/tallow/targets.example.json \
  --output artifacts/phase2/targets.normalized.v2.json \
  --profile governed

python3 scripts/validate_tallow_contracts.py

python3 scripts/validate_tallow_target_manifest_v2.py \
  --manifest artifacts/phase2/targets.normalized.v2.json \
  --enforce-policy \
  --enforce-compliance \
  --enforce-artifact-policy
```

If PowerShell is available and the policy validator is updated or given a v2-compatible projection:

```bash
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/policy_manifest_validate.ps1 \
  -ManifestPath artifacts/phase2/targets.normalized.v2.json \
  -ReportPath artifacts/phase2/policy_validation_report.json
```

Artifact follow-on gate once producer emits artifacts:

```bash
python3 scripts/validate_tallow_artifact_manifest.py \
  --manifest artifacts/phase2/latest-artifact-manifest.json \
  --target-manifest artifacts/phase2/targets.normalized.v2.json \
  --enforce-redaction \
  --enforce-retention \
  --enforce-replay-safety
```

Blockers / risks

- `pwsh` is not installed on this Linux/CachyOS host, so the existing PowerShell policy validator was not executable here.
- `scripts/policy_manifest_validate.ps1` validates only top-level policy and URL coverage; it does not validate target compliance metadata, artifact policy, artifact manifests, credential-vault usage, or approval references.
- V2 schema allows policy `cost_budget` and `approval_mode`; the PowerShell policy validator currently marks any policy property outside `allowlist`, `denylist`, `robots`, and `rate_limits` as unsupported.
- V2 policy schema is weaker than the legacy policy schema for selectors and rate limits. A v2 schema pass alone can miss policy mistakes that the legacy policy validator would catch.
- Artifact manifest schema permits `redaction.status: "unknown"`; without an enforcement gate this can become a false sense of BLK-015 coverage.
- Contract docs explicitly keep Phase 2 at contract-defined only; producer-migrated and runtime-verified states remain pending.
- Example compliance values are not universal defaults. Automatically assigning `public_web`, `legitimate_interest`, or `no_pii_expected` would be risky unless an operator/profile explicitly chose them.

Confidence

High for contract-field inventory and current gate boundaries. Medium-high for recommended normalizer defaults/gates because they are policy design recommendations inferred from the existing contracts and BLK-015 constraints, not yet implemented producer behavior. No BLK-015 closure is claimed.
