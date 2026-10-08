Summary

Agent 07 reviewed the Phase 2 extraction schema, error taxonomy, artifact manifest contract, and the current PowerShell producers/consumers that touch replay, retry budgets, bundling, NDJSON export, and output-shape validation after BLK-008 target manifest normalization.

Current state by category:
- Source-present: yes. All requested schema and script files are present.
- Contract-defined: yes for extraction schema, error taxonomy, target manifest v2, artifact manifest, and examples.
- Producer-migrated: no. The inspected producers still emit/consume legacy run rows and/or bespoke bundle manifest shapes rather than the new extraction/error/artifact contracts.
- Runtime-verified on active Linux/CachyOS: partially. The stdlib Python contract spine validator passes. The requested producer scripts are PowerShell-only and pwsh is not installed in this environment.
- Production-gated: no. There is no Linux-native gate yet that validates artifact-manifest instances, extraction-schema refs from target manifests, canonical error taxonomy usage in rows/replay, or artifact manifest production.

Main dependency map after BLK-008:
1. Target manifest v2 is the upstream source for target ids, method/body/graphql metadata, extraction_schema_ref, compliance, retry defaults/overrides, browser fallback, and artifact_policy.
2. Extraction schema depends on targets[*].extraction_schema_ref and must be resolved before extraction validation/quarantine gates can run.
3. Error taxonomy depends on legacy row error_kind compatibility. Canonical taxonomy has 16 kinds, while current row/full-run tooling still uses the older 6-kind row enum: none, transport, server, rate_limited, auth, other.
4. Artifact manifest production depends on normalized target metadata, artifact policies, compliance retention/redaction policy, extraction schema refs, error taxonomy refs, and actual produced file hashes.
5. Replay/retry/export scripts must be serially migrated together because they currently share legacy row fields and legacy error_kind values.

Evidence reviewed

Schema/contracts:
- schemas/tallow/extraction-schema.schema.json: defines tallow.extraction_schema.v1, required schema_version/schema_id/entity/fields/quality, field selectors/coercion/null reasons/confidence/quarantine (lines 1-269).
- schemas/tallow/examples/product-listing.extraction.schema.json: example extraction schema with fields name, price, url; quarantine path template artifacts/quarantine/{run_id}/{target_id}.jsonl (lines 1-111).
- schemas/tallow/error-taxonomy.schema.json: canonical taxonomy schema for tallow.error_taxonomy.v1, allowed canonical kinds none, transport, dns, tls, timeout, http_4xx, auth, rate_limited, http_5xx, robots_policy, browser, extraction, validation, storage, internal, unknown; includes maps_to_row_error_kind_v1 enum (lines 1-95).
- schemas/tallow/error-taxonomy.v1.json: canonical instance with legacy aliases and row mappings; http_5xx maps to server, dns/tls/timeout map to transport, many granular kinds map to other (lines 1-176).
- schemas/tallow/artifact-manifest.schema.json: defines tallow.artifact_manifest.v1 with required artifact_id/launch_id/run_id/generated_at_utc/files/redaction/retention/replay; optional target_manifest_ref/extraction_schema_ref/error_taxonomy_ref; file artifact_class enum manifest, raw_response, normalized_rows, metrics, logs, screenshot, har, quarantine, other (lines 1-225).
- schemas/tallow/target-manifest-v2.schema.json: BLK-008 upstream dependency. Targets include id/url/method/compliance and optional extraction_schema_ref/body/graphql/retry/artifact_policy (not in original Agent 07 scope list, but required to map post-BLK-008 dependencies).
- configs/tallow/targets.v2.example.json: v2 example uses extraction_schema_ref and retry_on_error_kinds values transport/dns/timeout/rate_limited/http_5xx.
- schemas/tallow/contract-index.json: indexes error taxonomy, extraction schema, target manifest v2, artifact manifest, and examples.

Scripts:
- scripts/replay_failed_requests.ps1: scans launch/run CSV and *_full.json rows for retryable=true, uses url/status/error_kind/retryable; derives replay error kinds from status with legacy values transport/rate_limited/auth/server/none/other; writes tallow.failure_replay.v1 report. It does not consume artifact_manifest.replay, target_manifest_ref, extraction_schema_ref, or canonical http_5xx.
- scripts/retry_budget_engine.ps1: accepts a config/manifest with targets as URL strings or objects with url; supports legacy/global retry_on_status and retry_budget_by_error_class classes transport/timeout/rate_limited/server/auth/other. It does not consume target-manifest-v2 defaults.retry.retry_on_error_kinds, target-level retry, target ids, methods, bodies, GraphQL metadata, extraction_schema_ref, compliance, or artifact_policy.
- scripts/package_artifact_bundle.ps1: produces tallow.artifact.bundle.v1 bundle_manifest.json, not tallow.artifact_manifest.v1. It uses relative_path/source/bundled nested file shape and artifact classes raw_responses, other_run_artifact, other_launch_artifact that are not allowed by artifact-manifest.schema.json.
- scripts/export_run_ndjson.ps1: exports *_full.json rows to tallow.ndjson.row.v1 with launch/run metadata and legacy row fields. It does not include target_id, target_manifest_ref, extraction_schema_ref, error_taxonomy_ref, artifact_manifest_id, or canonical error taxonomy fields.
- scripts/validate_output_schema.ps1: hard-codes CSV headers and full JSON row keys. It validates only legacy row shape, not JSON Schema contracts, extraction schemas, canonical taxonomy, artifact manifests, or target refs.
- scripts/validate_tallow_contracts.py: Linux-native stdlib contract spine validator exists and passed; it checks the contract files and examples but is not a full JSON Schema validator and does not validate producer output instances.

Commands run and exact outputs

Command:
set -e
printf 'pwd: '; pwd
printf 'pwsh: '; command -v pwsh || true
python3 scripts/validate_tallow_contracts.py

Output:
pwd: /mnt/Personal/Nixe
pwsh: contract validation passed

Exit code: 0

Note: this first command showed that command -v pwsh produced no path and no newline, so the Python validator output appeared on the same line as the pwsh label. A clearer pwsh check was run next.

Command:
if command -v pwsh >/dev/null 2>&1; then echo "pwsh=$(command -v pwsh)"; else echo "pwsh=NOT_FOUND"; fi
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=[
'schemas/tallow/extraction-schema.schema.json',
'schemas/tallow/examples/product-listing.extraction.schema.json',
'schemas/tallow/error-taxonomy.schema.json',
'schemas/tallow/error-taxonomy.v1.json',
'schemas/tallow/artifact-manifest.schema.json',
'scripts/replay_failed_requests.ps1',
'scripts/retry_budget_engine.ps1',
'scripts/package_artifact_bundle.ps1',
'scripts/export_run_ndjson.ps1',
'scripts/validate_output_schema.ps1',
]
for rel in files:
    p=root/rel
    print(f'{rel}: present={p.exists()} lines={sum(1 for _ in p.open(encoding="utf-8", errors="replace")) if p.exists() else "NA"}')
# schema summary
extract=json.loads((root/'schemas/tallow/extraction-schema.schema.json').read_text())
example=json.loads((root/'schemas/tallow/examples/product-listing.extraction.schema.json').read_text())
tax_schema=json.loads((root/'schemas/tallow/error-taxonomy.schema.json').read_text())
tax=json.loads((root/'schemas/tallow/error-taxonomy.v1.json').read_text())
artifact=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
print('extraction_required=' + ','.join(extract['required']))
print('extraction_field_types=' + ','.join(extract['$defs']['fieldType']['enum']))
print('product_example_fields=' + ','.join(f['name'] for f in example['fields']))
print('error_taxonomy_kinds=' + ','.join(k['kind'] for k in tax['error_kinds']))
print('error_taxonomy_row_map=' + ','.join(f"{k['kind']}->{k.get('maps_to_row_error_kind_v1')}" for k in tax['error_kinds']))
print('artifact_required=' + ','.join(artifact['required']))
print('artifact_file_classes=' + ','.join(artifact['$defs']['file']['properties']['artifact_class']['enum']))
PY

Output:
pwsh=NOT_FOUND
schemas/tallow/extraction-schema.schema.json: present=True lines=269
schemas/tallow/examples/product-listing.extraction.schema.json: present=True lines=111
schemas/tallow/error-taxonomy.schema.json: present=True lines=95
schemas/tallow/error-taxonomy.v1.json: present=True lines=176
schemas/tallow/artifact-manifest.schema.json: present=True lines=225
scripts/replay_failed_requests.ps1: present=True lines=750
scripts/retry_budget_engine.ps1: present=True lines=850
scripts/package_artifact_bundle.ps1: present=True lines=319
scripts/export_run_ndjson.ps1: present=True lines=393
scripts/validate_output_schema.ps1: present=True lines=328
extraction_required=schema_version,schema_id,entity,fields,quality
extraction_field_types=string,number,integer,boolean,url,email,phone,date,datetime,money,array,object
product_example_fields=name,price,url
error_taxonomy_kinds=none,transport,dns,tls,timeout,http_4xx,auth,rate_limited,http_5xx,robots_policy,browser,extraction,validation,storage,internal,unknown
error_taxonomy_row_map=none->none,transport->transport,dns->transport,tls->transport,timeout->transport,http_4xx->other,auth->auth,rate_limited->rate_limited,http_5xx->server,robots_policy->other,browser->other,extraction->other,validation->other,storage->other,internal->other,unknown->other
artifact_required=schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact_file_classes=manifest,raw_response,normalized_rows,metrics,logs,screenshot,har,quarantine,other

Exit code: 0

Command:
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks=[
('retry_budget_engine.ps1','retry_on_error_kinds'),
('retry_budget_engine.ps1','retry_on_status'),
('retry_budget_engine.ps1','defaults'),
('retry_budget_engine.ps1','per_domain'),
('retry_budget_engine.ps1','extraction_schema_ref'),
('package_artifact_bundle.ps1','raw_responses'),
('package_artifact_bundle.ps1','raw_response'),
('package_artifact_bundle.ps1','other_run_artifact'),
('package_artifact_bundle.ps1','other_launch_artifact'),
('replay_failed_requests.ps1','http_5xx'),
('replay_failed_requests.ps1','server'),
('export_run_ndjson.ps1','target_id'),
('export_run_ndjson.ps1','error_taxonomy_ref'),
('validate_output_schema.ps1','artifact_manifest'),
]
for script, token in checks:
    text=(root/'scripts'/script).read_text(encoding='utf-8')
    print(f'{script}:{token}: {text.count(token)}')
PY

Output:
retry_budget_engine.ps1:retry_on_error_kinds: 0
retry_budget_engine.ps1:retry_on_status: 12
retry_budget_engine.ps1:defaults: 5
retry_budget_engine.ps1:per_domain: 2
retry_budget_engine.ps1:extraction_schema_ref: 0
package_artifact_bundle.ps1:raw_responses: 1
package_artifact_bundle.ps1:raw_response: 1
package_artifact_bundle.ps1:other_run_artifact: 1
package_artifact_bundle.ps1:other_launch_artifact: 1
replay_failed_requests.ps1:http_5xx: 0
replay_failed_requests.ps1:server: 1
export_run_ndjson.ps1:target_id: 0
export_run_ndjson.ps1:error_taxonomy_ref: 0
validate_output_schema.ps1:artifact_manifest: 0

Exit code: 0

Command:
git status --short -- docs/mega/phase2-producer-migration-10agent schemas/tallow scripts/replay_failed_requests.ps1 scripts/retry_budget_engine.ps1 scripts/package_artifact_bundle.ps1 scripts/export_run_ndjson.ps1 scripts/validate_output_schema.ps1 scripts/validate_tallow_contracts.py configs/tallow/targets.v2.example.json

Output:
?? configs/tallow/targets.v2.example.json
?? docs/mega/phase2-producer-migration-10agent/
?? schemas/tallow/
?? scripts/export_run_ndjson.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/replay_failed_requests.ps1
?? scripts/retry_budget_engine.ps1
?? scripts/validate_output_schema.ps1
?? scripts/validate_tallow_contracts.py

Exit code: 0

Additional note: an initial broad git status --short was also run before the scoped status. The worktree is very dirty and the tool truncated the broad output; the scoped status above is the exact relevant rerun.

Recommended serial edits

1. Finish BLK-008 with producer-visible normalized target identity.
   - Ensure the normalized target manifest output has stable manifest_id, source path/hash, target id, url, method, body/graphql metadata, compliance, artifact_policy, retry policy, and extraction_schema_ref.
   - Ensure launch/run/full-json rows can retain target_id and target_manifest_ref, not just url.

2. Add Linux-native validation for the full Phase 2 contract spine.
   - Extend scripts/validate_tallow_contracts.py or add a stdlib/uv-backed Python validator for target manifest v2 examples, extraction schema docs, error taxonomy instance, and artifact manifest instances.
   - Keep PowerShell gates as legacy evidence only unless pwsh becomes an explicit dependency for Linux/CachyOS.

3. Normalize error kind strategy before replay/retry/export changes.
   - Choose one serial migration path:
     a. Add canonical_error_kind plus row_error_kind_v1 compatibility field, or
     b. Move row error_kind fully to canonical taxonomy and update all validators/schemas together.
   - Update replay_failed_requests.ps1, export_run_ndjson.ps1, validate_output_schema.ps1, validate_rows_strict.ps1, and full-run schema in the same serial branch so http_5xx/server and other canonical/legacy mappings do not diverge.

4. Migrate retry_budget_engine.ps1 after target manifest normalization.
   - Consume tallow.target_manifest.v2 directly: targets[*].id/url/method/body/graphql, defaults.retry, targets[*].retry, policy.rate_limits/per-domain values, and retry_on_error_kinds.
   - Map retry_on_error_kinds through error-taxonomy.v1.json instead of hard-coded retry_on_status classes.
   - Preserve fallback support for legacy string targets only behind an explicit migration path.

5. Wire BLK-009 extraction schema producer/validator.
   - Resolve targets[*].extraction_schema_ref relative to repo/manifest path.
   - Validate extraction schema docs against extraction-schema.schema.json.
   - Validate extracted rows against fields/coercion/null reasons/confidence and produce quarantine records using quarantine.path_template.
   - Carry extraction_schema_ref into full JSON, NDJSON, and artifact manifest outputs.

6. Implement BLK-015 artifact manifest producer.
   - Produce per-run artifact_manifest.json matching schemas/tallow/artifact-manifest.schema.json, not the current bundle_manifest.json shape.
   - Populate target_manifest_ref, extraction_schema_ref, error_taxonomy_ref, request.target_id/method/url/redaction flags, response.status/body_capture/error_kind, redaction status, retention_days/delete_after_utc, replay.safe_to_replay/requires_approval, and files with path/artifact_class/exists/size_bytes/sha256/redaction_status.
   - Reconcile package_artifact_bundle.ps1 artifact class names with artifact-manifest enum: raw_responses -> raw_response, other_run_artifact/other_launch_artifact -> other or add enum values in a deliberate schema revision.

7. Migrate NDJSON exporter and output validator.
   - export_run_ndjson.ps1 should include target_id, target_manifest_ref, extraction_schema_ref, error_taxonomy_ref, artifact_manifest_id, canonical_error_kind/row_error_kind_v1, request method, and body capture/redaction status when available.
   - validate_output_schema.ps1 should stop hard-coding only legacy CSV/full-json keys and should validate against schema/contracts or defer to the Linux-native validator.

8. Make replay artifact-aware.
   - replay_failed_requests.ps1 should read artifact_manifest.replay.safe_to_replay/requires_approval and error taxonomy retryable/replayable flags.
   - It should not replay auth/robots/policy escalation cases without explicit approval.

Validation/gate commands

Current Linux-safe checks:
- python3 scripts/validate_tallow_contracts.py
- python3 -m json.tool schemas/tallow/extraction-schema.schema.json >/dev/null
- python3 -m json.tool schemas/tallow/examples/product-listing.extraction.schema.json >/dev/null
- python3 -m json.tool schemas/tallow/error-taxonomy.schema.json >/dev/null
- python3 -m json.tool schemas/tallow/error-taxonomy.v1.json >/dev/null
- python3 -m json.tool schemas/tallow/artifact-manifest.schema.json >/dev/null
- python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
- python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null

Recommended post-edit gates:
- python3 scripts/validate_tallow_contracts.py --report-path artifacts/contract_validation/phase2-contracts.json
- python3 <new_or_extended_validator>.py --target-manifest configs/tallow/targets.v2.example.json --validate-extraction-refs --validate-error-taxonomy --validate-artifact-manifests <launch_dir>
- python3 <new_or_extended_validator>.py --artifact-manifest <launch_dir>/run_*/artifact_manifest.json --schema schemas/tallow/artifact-manifest.schema.json
- python3 <new_or_extended_validator>.py --ndjson <launch_dir>/combined_runs.ndjson --taxonomy schemas/tallow/error-taxonomy.v1.json

Legacy PowerShell checks if pwsh is installed later:
- pwsh -NoProfile -File scripts/retry_budget_engine.ps1 -ConfigPath configs/tallow/targets.v2.example.json -OutputPlanPath artifacts/retry/targets.v2.retry_plan.json
- pwsh -NoProfile -File scripts/validate_output_schema.ps1 -InputPath <launch_dir> -ReportPath <launch_dir>/output_schema_validation_report.json
- pwsh -NoProfile -File scripts/export_run_ndjson.ps1 -InputPath <launch_dir> -Combined -Force
- pwsh -NoProfile -File scripts/package_artifact_bundle.ps1 -LaunchDir <launch_dir> -OutputRoot artifacts/artifact_bundles -Force
- pwsh -NoProfile -File scripts/replay_failed_requests.ps1 -InputPath <launch_dir> -DryRun -ReportPath <launch_dir>/failure_replay_report.json

Blockers / risks

- pwsh is not installed on the active Linux/CachyOS environment, so the inspected PowerShell producers cannot currently be runtime-verified here.
- The scoped files are untracked in the current dirty worktree, so their merge/base status is unclear.
- package_artifact_bundle.ps1 output is not compatible with artifact-manifest.schema.json. Treat it as a separate legacy bundle manifest until normalized.
- Error kind split is the highest-risk dependency: canonical taxonomy uses http_5xx and granular transport/extraction/validation/storage/internal values; existing row tooling uses server/other. Updating one consumer without the others will break gates.
- retry_budget_engine.ps1 does not consume target-manifest-v2 retry_on_error_kinds; v2 examples will silently fall back to status-based defaults unless migrated.
- Extraction schema is contract/example only; no inspected producer validates extracted rows, confidence, null reasons, source evidence, or quarantine paths.
- Artifact manifest schema has optional target/extraction/error refs, but the producer should treat them as required once BLK-008 normalization is available; otherwise downstream replay/redaction/retention gates lose provenance.

Confidence

High for static dependency mapping from the inspected files and Linux-native validator result. Medium for runtime behavior of the PowerShell scripts because pwsh is absent and no PowerShell execution was possible in the active environment.
