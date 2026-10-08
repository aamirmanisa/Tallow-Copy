# Agent 07 — Artifacts / Observability / Reporting Audit

Phase: `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds  
Role: report-only artifacts/observability/reporting audit  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md`  
Write scope used: this assigned report file only

## Scope guard

- No live external scraping/crawling was run.
- No real secrets, vaults, remote credentials, paid APIs, deploys, destructive migrations, production DB writes, Windows support, or all-sites rollout were used.
- I inspected existing artifacts, schemas, validators, and downstream artifact conventions only.
- I did not edit shared source/docs/artifacts outside this assigned output path.

## Executive summary

Phase 11 should reuse the existing `tallow.artifact_manifest.v1` spine, but keep the top-level manifest stricter than some recent artifacts: use only the v1 `artifact_class` enum, keep paths repo-relative, keep hash/size verification outside the self-referential manifest, and move Phase 11-specific non-claims into dedicated proof reports instead of adding custom top-level manifest keys.

Key findings:

1. **Phase 2 is the best runtime-artifact pattern** for route-mix proof: `request_plan.v1.json`, `execution_report.json`, `requests.jsonl`, redacted per-request artifacts, and `artifact_manifest.json` with `safe_to_replay=false` and `requires_approval=true`.
2. **Phase 5 is the best extraction-row/data-quality pattern**: normalized JSONL rows, quarantine JSONL, validation reports, confidence/null/selector summaries, explicit non-claims, and a manifest listing row/report artifacts.
3. **Phase 7 is the best observability/reporting pattern**: `run_metrics.json`, `domain_dashboard.json/.csv`, `failure_replay_report.json`, `command-log.txt`, bundle manifest, and top-level artifact manifest. Its top-level artifact manifest is v1 enum-clean.
4. **Phase 10 is the best local/offline proving-ground pattern**: local fixture `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`, comparison reports, and very explicit non-claims. However, Phase 10 `artifact_manifest.json` files use custom `artifact_class` values (`configuration`, `errors`, `system_metrics`, `comparison_*`) that are outside the current v1 enum, so Phase 11 should avoid copying that drift.
5. **Existing validators are useful but limited**: `scripts/validate_tallow_contracts.py` validates the contract spine and optional target/compliance/std manifests, not every `artifact_manifest.json` instance against full JSON Schema. Phase 11 should therefore include its own `manifest_hash_verification.json` plus JSON/JSONL/hash checks as proof artifacts.

## Existing conventions audited

### Artifact manifest contract

`schemas/tallow/artifact-manifest.schema.json` defines `tallow.artifact_manifest.v1` with required top-level fields:

- `schema_version`
- `artifact_id`
- `launch_id`
- `run_id`
- `generated_at_utc`
- `files`
- `redaction`
- `retention`
- `replay`

Current allowed `files[].artifact_class` values:

```text
manifest, raw_response, normalized_rows, metrics, logs, screenshot, har, quarantine, other
```

Phase 11 should map all proposed artifacts into those classes for compatibility. Avoid custom class names unless the schema is intentionally revised.

### Phase 2 artifact conventions

Observed pattern:

- Producer artifacts under `artifacts/phase2/request-plans/` and runtime proof under `artifacts/phase2/request-plan-runs/<proof>/`.
- Runtime proof contains:
  - `execution_report.json` with `schema_version: tallow.request_plan_run_report.v1`.
  - `requests.jsonl` with per-target execution rows.
  - `request_plan.v1.json` copied into the run root.
  - `requests/<target>/request.redacted.json`, `response.metadata.json`, and `response.body.redacted.txt`.
  - `artifact_manifest.json` using v1 classes only.
- Replay posture is conservative: `safe_to_replay=false`, `requires_approval=true`.

Phase 11 route-mix proof should reuse this shape for local fixture route categories, while explicitly recording `network_scope=local_fixture_only` and `all_sites_rollout=false`.

### Phase 5 artifact conventions

Observed pattern:

- `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`
- `artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl`
- `artifacts/phase5/extraction_rows/validation_report.json`
- `artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json`
- `artifacts/phase5/extraction_rows/artifact_manifest.json`

Useful report fields:

- Row schema/version linkage.
- `checked_paths`.
- `rows_total`, `rows_valid`, `rows_quarantined`.
- `error_counts`, `null_reason_counts`.
- `confidence_summary`, `selector_health_summary`, `drift_summary`.
- `non_claims` (`external_dataset`, `live_scraping`, `production_ready`).

Phase 11 should use this for Tallow extraction rows before the HackTheCart handoff. The row validator/report discipline is directly relevant to BLK-018 because downstream import should consume only validated rows or explicitly quarantined rejects.

### Phase 7 artifact conventions

Observed pattern:

- `run_metrics.json` / `run_metrics.md`
- `domain_dashboard.json` / `domain_dashboard.csv`
- `failure_replay_report.json`
- `command-log.txt`
- `bundles/<bundle>/bundle_manifest.json`
- `artifact_manifest.json`

Useful report fields:

- `run_metrics.json`: execution/attempt/retry/error/method/status counts, latency status/reason, quality summaries, non-claims.
- `domain_dashboard.json`: rolled-up dashboard output refs and non-claims.
- `failure_replay_report.json`: `dry_run=true`, `network_scope`, refusal/replay counts, and `no_network_io_performed` non-claim.
- `command-log.txt`: command bundle with commands and generated outputs.

Phase 11 should add product-handoff metrics beside route metrics: source rows consumed, mapped products, projected product-store rows, rejects/quarantines, field coverage, defaulted fields, manual-review counts, and DB-write status.

### Phase 10 artifact conventions

Observed pattern:

- Per-provider local fixture bundle:
  - `config.json`
  - `summary.json`
  - `kpi.csv`
  - `errors.csv`
  - `raw.jsonl`
  - `system-metrics.json`
  - `command-log.txt`
  - `artifact_manifest.json`
- Offline comparison bundle:
  - `comparison.json`
  - `comparison.csv`
  - `comparison.md`
  - `artifact_manifest.json`

Useful fields:

- `mode`, `measurement_scope`, `protocol_version`, `manifest_version`.
- `non_claims` for no live external scraping, no paid API, no real secrets, no production readiness, no Windows claim, and no performance/provider-superiority claim.
- `raw.jsonl` rows with fixed per-target execution fields.
- `kpi.csv` and `errors.csv` for compact tabular reporting.

Important gap to avoid: Phase 10 manifests are hash-clean in the local audit, but custom manifest classes are outside the v1 enum. Phase 11 should still use Phase 10’s local/offline proof style, but keep v1 manifest enum-clean.

## Downstream artifact/reporting implications

### Tallow Search

Relevant inspected conventions:

- Artifact capture route uses `data/artifacts`, per-capture `manifest.json`, and payload files named `har.json`, `screenshot.png`, and `page.html`.
- Export route writes under `data/exports` and inserts into the `exports` DB table.

Phase 11 implication: do **not** use DB-backed export routes as proof unless a temporary/local fixture DB is explicitly created and reported. The safer Phase 11 proof is an artifact-only projection under `artifacts/phase11/**`, with route categories such as `search_fixture`, `execute_fixture`, `artifact_projection`, `export_projection`, and `blocked_live_refusal`.

### HackTheCart

Relevant inspected conventions:

- Importers document `--dry-run` and assign `scraped` a trust score of `0.70`.
- `CanonicalProduct` includes identity/provenance fields such as `id`, `upc`, `brand`, `name`, `size_value`, `size_unit`, `category`, `image_url`, `source`, `trust_score`, and `extra`.
- Product/store quality config requires fields including `data_quality_score`; store requirements and validation metrics are configured under `default_product_store_config.toml`.
- Pipeline SQL tables (`raw_store_sku`, `canonical_match`, `canary_alert`, `legal_audit_log`) are DB-backed and out of scope for Phase 11 unless a temporary/local fixture DB is explicitly used.

Phase 11 implication: the HackTheCart side should be a dry-run artifact-to-product projection, not a production import. It must not invent nutrition, dietary, allergen, SNAP, cross-store, or live price freshness claims.

## Proposed Phase 11 artifact layout

Concrete proposed root:

```text
artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/
  command-log.txt
  scope_guard.json
  phase11_contract_index.json
  handoff_contract.json

  tallow-search/
    route_mix_plan.json
    route_mix_execution_report.json
    route_mix_requests.jsonl
    route_mix_dashboard.json
    route_mix_dashboard.csv
    extraction_rows.jsonl
    extraction_quarantine.jsonl
    extraction_validation_report.json
    export_projection.json
    export_projection.csv
    blocked_or_refused_targets.jsonl

  hackthecart/
    import_contract.json
    canonical_product_preview.jsonl
    product_store_projection.jsonl
    reject_log.jsonl
    mapping_report.json
    product_validation_report.json
    dry_run_import_report.json

  observability/
    run_metrics.json
    product_handoff_metrics.json
    non_claims.json
    redaction_scan_report.json
    retention_dry_run_report.json

  report.md
  manifest_hash_verification.json
  artifact_manifest.json
```

## Required manifest fields and class mapping

### `artifact_manifest.json`

Keep this compatible with `tallow.artifact_manifest.v1`:

```json
{
  "schema_version": "tallow.artifact_manifest.v1",
  "artifact_id": "phase11-controlled-local-proof-001",
  "launch_id": "phase11-controlled-local-proof-001",
  "run_id": "phase11-controlled-local-proof-001",
  "generated_at_utc": "<RFC3339 UTC>",
  "files": [],
  "redaction": {
    "status": "passed",
    "pii_policy": "phase11_local_fixture_redaction_scan_passed",
    "notes": "Final Phase 11 artifact root scanned; no raw secrets, auth material, or live production data permitted."
  },
  "retention": {
    "retention_days": 14,
    "delete_after_utc": "<RFC3339 UTC>"
  },
  "replay": {
    "safe_to_replay": false,
    "requires_approval": true,
    "replay_reason": "Controlled local fixture proof only; live replay, production DB writes, and all-sites rollout remain human-gated."
  }
}
```

Recommended `artifact_class` mapping:

| Phase 11 files | v1 class |
| --- | --- |
| `artifact_manifest.json`, `manifest_hash_verification.json`, `scope_guard.json`, `phase11_contract_index.json`, `handoff_contract.json`, `import_contract.json` | `manifest` |
| `route_mix_requests.jsonl`, `extraction_rows.jsonl`, `export_projection.*`, `canonical_product_preview.jsonl`, `product_store_projection.jsonl` | `normalized_rows` |
| `route_mix_execution_report.json`, `route_mix_dashboard.*`, `extraction_validation_report.json`, `mapping_report.json`, `product_validation_report.json`, `dry_run_import_report.json`, `run_metrics.json`, `product_handoff_metrics.json`, `redaction_scan_report.json`, `retention_dry_run_report.json`, `report.md` | `metrics` or `other` for human-only markdown |
| `command-log.txt` | `logs` |
| `extraction_quarantine.jsonl`, `blocked_or_refused_targets.jsonl`, `reject_log.jsonl` | `quarantine` |

Do not include `artifact_manifest.json` in its own `files[]` hash list. Hash it in `manifest_hash_verification.json` after finalizing the manifest.

### `manifest_hash_verification.json`

Minimum fields:

```json
{
  "schema_version": "tallow.phase11_manifest_hash_verification.v1",
  "generated_at_utc": "<RFC3339 UTC>",
  "manifest_path": "artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/artifact_manifest.json",
  "manifest_sha256": "<sha256>",
  "self_hash_excluded_from_artifact_manifest": true,
  "files_checked": 0,
  "missing_declared_files": [],
  "size_mismatches": [],
  "hash_mismatches": [],
  "schema_enum_violations": [],
  "absolute_path_violations": [],
  "paths_outside_run_root": [],
  "passed": true
}
```

### `command-log.txt`

Line-oriented template:

```text
# Phase 11 controlled local proof command log
cwd=/mnt/Personal/Nixe
run_id=phase11-controlled-local-proof-001
network_scope=local_fixture_only
remote_credentials_used=false
secret_material_loaded=false
db_write_performed=false
all_sites_rollout=false

## command 001
command=<exact command>
exit_code=<integer>
stdout=<redacted inline text or artifact path + sha256>
stderr=<redacted inline text or artifact path + sha256>
```

Record refused/blocked commands too. For example, a refused live-scrape attempt in a dry-run plan is useful proof if it records `blocked=true`, `network_io_performed=false`, and a reason code.

## Required Phase 11 report fields

Every major JSON proof report should include:

- `schema_version`
- `phase: "phase11-proving-grounds"`
- `run_id`
- `generated_at_utc`
- `mode: "controlled_local_fixture"`
- `network_scope: "local_fixture_only"`
- `inputs` with repo-relative paths and SHA-256 hashes
- `outputs` with repo-relative paths and SHA-256 hashes where stable
- `summary` counters
- `passed` or `status`
- `warnings[]`
- `violations[]`
- `non_claims`

### `scope_guard.json`

Required safety booleans:

```json
{
  "schema_version": "tallow.phase11.scope_guard.v1",
  "phase": "phase11-proving-grounds",
  "run_id": "phase11-controlled-local-proof-001",
  "mode": "controlled_local_fixture",
  "network_scope": "local_fixture_only",
  "live_external_scraping_performed": false,
  "remote_credentials_used": false,
  "secret_material_loaded": false,
  "db_write_performed": false,
  "all_sites_rollout": false,
  "paid_api_used": false,
  "windows_support_claimed": false
}
```

### Tallow Search proof reports

`route_mix_plan.json` should include:

- tiny controlled target count;
- route categories (`search_fixture`, `execute_fixture`, `artifact_projection`, `export_projection`, `blocked_live_refusal`);
- fixture/local inputs only;
- no broad target list;
- explicit all-sites refusal policy.

`route_mix_execution_report.json` should include:

- planned/executed/succeeded/failed/blocked/refused counts;
- per-route method/path/category/status/duration/error_kind;
- artifact output paths and hashes;
- route-mix coverage summary;
- non-claims for no live scrape, no production API proof, and no all-sites rollout.

`extraction_validation_report.json` should follow Phase 5 counters and include row/quarantine reconciliation.

### HackTheCart proof reports

`handoff_contract.json` should include:

- `source_artifacts` with paths and SHA-256 hashes;
- `field_mapping[]` with source field, target field, transform, required flag, null/default policy, and evidence path;
- provenance/trust policy (`source="tallow_phase11_fixture"`, fixture marker, no hidden live source);
- quality policy forbidding invented nutrition/diet/allergen/SNAP/cross-store/price-freshness claims;
- acceptance counts linking source rows, mapped products, rejects, and preview outputs.

`mapping_report.json` should include:

- input rows total;
- mapped canonical products total;
- product-store projections total;
- rejects/quarantine count;
- required field coverage;
- defaulted/null fields;
- provenance coverage;
- quality score distribution;
- `db_write_performed=false`.

`dry_run_import_report.json` should explicitly state that no HackTheCart DB tables were written.

## Non-claims to require

Use these booleans in `observability/non_claims.json` and repeat relevant subsets in each report:

```json
{
  "no_live_external_scraping": true,
  "no_remote_credentials": true,
  "no_real_secret_material": true,
  "no_production_db_writes": true,
  "no_all_sites_rollout": true,
  "no_deploy_or_publish": true,
  "no_paid_api_use": true,
  "no_windows_support_claim": true,
  "not_tallow_search_production_readiness": true,
  "not_hackthecart_product_quality_signoff": true,
  "not_real_price_nutrition_diet_allergen_validation": true,
  "not_cross_store_match_quality_proof": true,
  "not_legal_or_compliance_approval": true
}
```

## Compatibility checks recommended for serial integration

Minimum local checks before Phase 11 acceptance:

1. `python3 scripts/validate_tallow_contracts.py` passes.
2. Every JSON file under the Phase 11 run root parses.
3. Every JSONL file under the Phase 11 run root parses line by line.
4. `artifact_manifest.json` uses only v1 `artifact_class` enum values.
5. Manifest listed paths are repo-relative, exist, and stay under the Phase 11 run root unless explicitly justified.
6. `manifest_hash_verification.json.passed == true` and includes the finalized manifest hash.
7. `scope_guard.json` proves no live scrape, no remote credentials, no secret material, no production DB writes, and no all-sites rollout.
8. Route-mix plan/execution/blocked/refused counts reconcile.
9. Extraction rows and quarantines reconcile with the validation report.
10. Handoff source rows reconcile with HackTheCart preview rows and reject log.
11. HackTheCart dry-run import report proves `db_write_performed=false`.
12. Redaction scan passes on the final run root.
13. Retention report is dry-run only and records `destructive_action_performed=false`.
14. Command log records exact commands, exit codes, stdout/stderr or output artifact hashes.

## Commands and exact outputs

### 1) Workspace and assigned-path status

Command:

```bash
pwd
git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md artifacts/phase11 docs/mega/phase11-proving-grounds-10agent/README.md
```

Output:

```text
/mnt/Personal/Nixe
?? docs/mega/phase11-proving-grounds-10agent/README.md
?? docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md
```

### 2) Existing contract validator

Command:

```bash
python3 scripts/validate_tallow_contracts.py
```

Output:

```text
contract validation passed
```

### 3) Audit input inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
'artifacts/phase2','artifacts/phase5','artifacts/phase7','artifacts/phase10',
'schemas/tallow/artifact-manifest.schema.json',
'schemas/tallow/extraction-row.schema.json',
'schemas/tallow/extraction-row-validation-report.schema.json',
'docs/operations/tallow-request-plan-runner.md',
'docs/operations/tallow-contract-validation.md',
'docs/operations/run-metrics.md',
'docs/operations/domain-dashboard.md',
'docs/operations/failure-replay.md',
'docs/benchmarks/phase10-local-fixture-benchmark.md',
]
for rel in paths:
    p=root/rel
    if p.is_dir():
        files=[x for x in p.rglob('*') if x.is_file()]
        print(f'{rel}: exists=True type=dir files={len(files)}')
    elif p.exists():
        text=p.read_text(encoding='utf-8', errors='replace')
        print(f'{rel}: exists=True type=file bytes={p.stat().st_size} lines={text.count(chr(10))+1}')
    else:
        print(f'{rel}: exists=False')
PY
```

Output:

```text
artifacts/phase2: exists=True type=dir files=35
artifacts/phase5: exists=True type=dir files=5
artifacts/phase7: exists=True type=dir files=21
artifacts/phase10: exists=True type=dir files=20
schemas/tallow/artifact-manifest.schema.json: exists=True type=file bytes=4631 lines=226
schemas/tallow/extraction-row.schema.json: exists=True type=file bytes=3867 lines=112
schemas/tallow/extraction-row-validation-report.schema.json: exists=True type=file bytes=2877 lines=82
docs/operations/tallow-request-plan-runner.md: exists=True type=file bytes=6231 lines=141
docs/operations/tallow-contract-validation.md: exists=True type=file bytes=3386 lines=57
docs/operations/run-metrics.md: exists=True type=file bytes=3482 lines=103
docs/operations/domain-dashboard.md: exists=True type=file bytes=3425 lines=127
docs/operations/failure-replay.md: exists=True type=file bytes=4327 lines=116
docs/benchmarks/phase10-local-fixture-benchmark.md: exists=True type=file bytes=5230 lines=133
```

### 4) Manifest hash/size/enum audit for Phases 2/5/7/10

Command:

```bash
python3 - <<'PY'
import json, hashlib
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
allowed={'manifest','raw_response','normalized_rows','metrics','logs','screenshot','har','quarantine','other'}
manifest_paths=[]
for phase in ['phase2','phase5','phase7','phase10']:
    manifest_paths.extend(sorted((root/'artifacts'/phase).rglob('artifact_manifest.json')))
print(f'manifests_found={len(manifest_paths)}')
for mp in manifest_paths:
    doc=json.loads(mp.read_text())
    files=doc.get('files', [])
    class_counts={}
    missing=[]; size_bad=[]; hash_bad=[]; enum_bad=[]; abs_paths=[]
    for item in files:
        rel=str(item.get('path',''))
        cls=item.get('artifact_class')
        class_counts[cls]=class_counts.get(cls,0)+1
        if cls not in allowed:
            enum_bad.append(f'{rel}:{cls}')
        if rel.startswith('/'):
            abs_paths.append(rel)
        candidates=[root/rel, mp.parent/rel]
        p=next((c for c in candidates if c.exists()), None)
        if item.get('exists') and p is None:
            missing.append(rel)
            continue
        if p:
            if item.get('size_bytes') != p.stat().st_size:
                size_bad.append(rel)
            sha=hashlib.sha256(p.read_bytes()).hexdigest()
            if item.get('sha256') and item.get('sha256') != sha:
                hash_bad.append(rel)
    print(f'{mp.relative_to(root)} | schema={doc.get("schema_version")} | files={len(files)} | classes={dict(sorted(class_counts.items(), key=lambda kv: str(kv[0])))} | missing={len(missing)} size_bad={len(size_bad)} hash_bad={len(hash_bad)} enum_bad={len(enum_bad)} abs_paths={len(abs_paths)} | replay_safe={doc.get("replay",{}).get("safe_to_replay")} requires_approval={doc.get("replay",{}).get("requires_approval")}')
    for label, values in [('enum_bad',enum_bad),('missing',missing),('size_bad',size_bad),('hash_bad',hash_bad),('abs_paths',abs_paths)]:
        if values:
            print(f'  {label}_sample={values[:5]}')
PY
```

Output:

```text
manifests_found=8
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=3 | classes={'manifest': 1, 'metrics': 1, 'normalized_rows': 1} | missing=0 size_bad=0 hash_bad=0 enum_bad=0 abs_paths=0 | replay_safe=False requires_approval=True
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=12 | classes={'manifest': 1, 'metrics': 1, 'normalized_rows': 1, 'other': 3, 'raw_response': 6} | missing=0 size_bad=0 hash_bad=0 enum_bad=0 abs_paths=0 | replay_safe=False requires_approval=True
artifacts/phase5/extraction_rows/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=4 | classes={'metrics': 2, 'normalized_rows': 1, 'quarantine': 1} | missing=0 size_bad=0 hash_bad=0 enum_bad=0 abs_paths=0 | replay_safe=True requires_approval=False
artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=7 | classes={'logs': 1, 'manifest': 1, 'metrics': 5} | missing=0 size_bad=0 hash_bad=0 enum_bad=0 abs_paths=0 | replay_safe=False requires_approval=True
artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=12 | classes={'manifest': 1, 'metrics': 1, 'normalized_rows': 1, 'other': 3, 'raw_response': 6} | missing=0 size_bad=0 hash_bad=0 enum_bad=0 abs_paths=0 | replay_safe=False requires_approval=True
artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=7 | classes={'configuration': 1, 'errors': 1, 'logs': 1, 'metrics': 2, 'normalized_rows': 1, 'system_metrics': 1} | missing=0 size_bad=0 hash_bad=0 enum_bad=3 abs_paths=0 | replay_safe=False requires_approval=True
  enum_bad_sample=['artifacts/phase10/local-fixture-benchmark/firecrawl-mock/config.json:configuration', 'artifacts/phase10/local-fixture-benchmark/firecrawl-mock/errors.csv:errors', 'artifacts/phase10/local-fixture-benchmark/firecrawl-mock/system-metrics.json:system_metrics']
artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=7 | classes={'configuration': 1, 'errors': 1, 'logs': 1, 'metrics': 2, 'normalized_rows': 1, 'system_metrics': 1} | missing=0 size_bad=0 hash_bad=0 enum_bad=3 abs_paths=0 | replay_safe=False requires_approval=True
  enum_bad_sample=['artifacts/phase10/local-fixture-benchmark/tallow-local/config.json:configuration', 'artifacts/phase10/local-fixture-benchmark/tallow-local/errors.csv:errors', 'artifacts/phase10/local-fixture-benchmark/tallow-local/system-metrics.json:system_metrics']
artifacts/phase10/local-fixture-comparison/artifact_manifest.json | schema=tallow.artifact_manifest.v1 | files=3 | classes={'comparison_report': 1, 'comparison_rows': 1, 'comparison_summary': 1} | missing=0 size_bad=0 hash_bad=0 enum_bad=3 abs_paths=0 | replay_safe=False requires_approval=True
  enum_bad_sample=['artifacts/phase10/local-fixture-comparison/comparison.json:comparison_report', 'artifacts/phase10/local-fixture-comparison/comparison.csv:comparison_rows', 'artifacts/phase10/local-fixture-comparison/comparison.md:comparison_summary']
```

### 5) Report-field convention audit

Command:

```bash
python3 - <<'PY'
import json, csv
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=[
'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl',
'artifacts/phase5/extraction_rows/validation_report.json',
'artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json',
'artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl',
'artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl',
'artifacts/phase7/local-artifacts-replay-observability/run_metrics.json',
'artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json',
'artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json',
'artifacts/phase7/local-artifacts-replay-observability/command-log.txt',
'artifacts/phase10/local-fixture-benchmark/tallow-local/config.json',
'artifacts/phase10/local-fixture-benchmark/tallow-local/summary.json',
'artifacts/phase10/local-fixture-benchmark/tallow-local/kpi.csv',
'artifacts/phase10/local-fixture-benchmark/tallow-local/errors.csv',
'artifacts/phase10/local-fixture-benchmark/tallow-local/raw.jsonl',
'artifacts/phase10/local-fixture-benchmark/tallow-local/system-metrics.json',
'artifacts/phase10/local-fixture-comparison/comparison.json',
'artifacts/phase10/local-fixture-comparison/comparison.csv',
]
for rel in files:
    p=root/rel
    print(f'FILE {rel}')
    if not p.exists():
        print('  exists=False')
        continue
    print(f'  exists=True bytes={p.stat().st_size}')
    if p.suffix=='.json':
        doc=json.loads(p.read_text())
        print(f'  schema={doc.get("schema_version")} top_keys={list(doc.keys())}')
        for key in ['summary','quality','latency','non_claims','counts','inputs','target_coverage','validation_parity']:
            if isinstance(doc.get(key), dict):
                print(f'  {key}_keys={list(doc[key].keys())}')
    elif p.suffix=='.jsonl':
        lines=[json.loads(line) for line in p.read_text().splitlines() if line.strip()]
        print(f'  jsonl_rows={len(lines)} first_keys={list(lines[0].keys()) if lines else []}')
    elif p.suffix=='.csv':
        rows=list(csv.reader(p.open(newline='', encoding='utf-8')))
        print(f'  csv_rows={len(rows)} header={rows[0] if rows else []}')
    else:
        lines=p.read_text(encoding='utf-8', errors='replace').splitlines()
        print(f'  text_lines={len(lines)} first_line={lines[0] if lines else ""}')
PY
```

Output:

```text
FILE artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
  exists=True bytes=5251
  schema=tallow.request_plan_run_report.v1 top_keys=['dry_run', 'exit_code', 'gates', 'generated_at_utc', 'mode', 'output', 'passed', 'plan', 'requests', 'runner', 'schema_version', 'summary', 'unsupported']
  summary_keys=['attempts', 'blocked', 'duration_ms', 'executed', 'failed', 'planned', 'succeeded', 'unsupported']
FILE artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests.jsonl
  exists=True bytes=2520
  jsonl_rows=3 first_keys=['artifacts', 'attempt_records', 'attempts', 'blocked_reasons', 'body_len', 'content_type', 'error_kind', 'error_message', 'executed_url', 'graphql', 'http_status', 'index', 'is_graphql', 'method', 'original_url', 'response_sha256', 'retryable', 'status', 'target_id']
FILE artifacts/phase5/extraction_rows/validation_report.json
  exists=True bytes=1504
  schema=tallow.extraction_row_validation_report.v1 top_keys=['checked_paths', 'confidence_summary', 'drift_summary', 'error_counts', 'generated_at_utc', 'hard_error_count', 'non_claims', 'null_reason_counts', 'passed', 'rows_quarantined', 'rows_total', 'rows_valid', 'schema_version', 'selector_health_summary', 'violations']
  non_claims_keys=['external_dataset', 'live_scraping', 'production_ready']
FILE artifacts/phase5/extraction_rows/validation_report.fail_on_invalid.json
  exists=True bytes=1505
  schema=tallow.extraction_row_validation_report.v1 top_keys=['checked_paths', 'confidence_summary', 'drift_summary', 'error_counts', 'generated_at_utc', 'hard_error_count', 'non_claims', 'null_reason_counts', 'passed', 'rows_quarantined', 'rows_total', 'rows_valid', 'schema_version', 'selector_health_summary', 'violations']
  non_claims_keys=['external_dataset', 'live_scraping', 'production_ready']
FILE artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl
  exists=True bytes=2770
  jsonl_rows=2 first_keys=['schema_version', 'row_id', 'run_id', 'target_id', 'source_url', 'extraction_schema_id', 'extraction_schema_version', 'entity', 'row_index', 'extracted_at_utc', 'mode', 'status', 'row_confidence', 'fields', 'quality', 'non_claims']
FILE artifacts/phase5/extraction_rows/local_mock_quarantine.jsonl
  exists=True bytes=1406
  jsonl_rows=1 first_keys=['schema_version', 'row_id', 'run_id', 'target_id', 'source_url', 'extraction_schema_id', 'extraction_schema_version', 'entity', 'row_index', 'extracted_at_utc', 'mode', 'status', 'row_confidence', 'fields', 'quality', 'non_claims']
FILE artifacts/phase7/local-artifacts-replay-observability/run_metrics.json
  exists=True bytes=1066
  schema=tallow.run_metrics.v1 top_keys=['generated_at_utc', 'latency', 'non_claims', 'quality', 'schema_version', 'source', 'summary']
  summary_keys=['attempts', 'blocked', 'executed', 'failed', 'graphql_requests', 'planned', 'retry_attempts', 'succeeded', 'unsupported']
  quality_keys=['error_kind_counts', 'http_status_counts', 'method_counts', 'retry_rate', 'success_rate']
  latency_keys=['p95_ms', 'reason', 'sample_count', 'status']
  non_claims_keys=['no_external_scraping_performed', 'no_live_replay_performed', 'not_a_benchmark_or_production_slo']
FILE artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json
  exists=True bytes=1160
  schema=tallow.domain_dashboard.v1 top_keys=['domains', 'domains_total', 'generated_at_utc', 'non_claims', 'outputs', 'rows_total', 'runs_processed', 'runs_total', 'schema_version', 'source']
  non_claims_keys=['no_external_scraping_performed', 'no_live_replay_performed', 'not_a_production_dashboard']
FILE artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json
  exists=True bytes=785
  schema=tallow.failure_replay.v1 top_keys=['counts', 'dry_run', 'generated_at_utc', 'input', 'max_replay', 'network_scope', 'non_claims', 'refusal', 'replay_items', 'schema_version']
  non_claims_keys=['no_live_replay_performed', 'no_network_io_performed', 'not_production_incident_automation']
  counts_keys=['candidates_total', 'refused', 'replay_attempted', 'replay_resolved', 'replay_still_retryable', 'replay_success_status', 'replay_transport_error']
FILE artifacts/phase7/local-artifacts-replay-observability/command-log.txt
  exists=True bytes=2825
  text_lines=20 first_line=Phase 7 local artifact/replay/observability proof command log
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/config.json
  exists=True bytes=1261
  schema=tallow.phase10_benchmark_config.v1 top_keys=['concurrency_level', 'corpus_id', 'environment_lock', 'generated_at_utc', 'manifest_version', 'measurement_scope', 'mode', 'non_claims', 'protocol_version', 'provider', 'retry_budget', 'run_id', 'schema_version', 'source_corpus', 'window_id']
  non_claims_keys=['no_firecrawl_hosted_api', 'no_firecrawl_service_startup', 'no_live_external_scraping', 'no_paid_api', 'no_performance_claim', 'no_production_readiness_claim', 'no_real_secrets', 'no_windows_support_claim']
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/summary.json
  exists=True bytes=1688
  schema=tallow.phase10_benchmark_summary.v1 top_keys=['artifact_contract', 'baseline_policy', 'concurrency_level', 'corpus_id', 'generated_at_utc', 'manifest_version', 'measurement_scope', 'mode', 'non_claims', 'performance_claim', 'protocol_version', 'provider', 'quality_boundary', 'run_id', 'schema_version', 'status', 'summary', 'window_id']
  summary_keys=['bytes_received_total', 'error_counts', 'failure_count', 'p50_latency_ms', 'p95_latency_ms', 'success_count', 'success_rate', 'targets_total', 'terminal_attempts', 'validation_failures', 'validation_pass_rate', 'validation_passed']
  non_claims_keys=['no_firecrawl_hosted_api', 'no_firecrawl_service_startup', 'no_live_external_scraping', 'no_paid_api', 'no_performance_claim', 'no_production_readiness_claim', 'no_real_secrets', 'no_windows_support_claim']
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/kpi.csv
  exists=True bytes=467
  csv_rows=9 header=['metric', 'value', 'unit', 'claim_status']
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/errors.csv
  exists=True bytes=111
  csv_rows=3 header=['error_class', 'count', 'target_ids']
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/raw.jsonl
  exists=True bytes=2716
  jsonl_rows=3 first_keys=['attempt', 'bytes_received', 'concurrency_level', 'duration_ms', 'error_class', 'fixture', 'manifest_version', 'protocol_version', 'run_id', 'status_code', 'success', 'target_id', 'timestamp_utc', 'url', 'validation_passed', 'window_id', 'worker_id']
FILE artifacts/phase10/local-fixture-benchmark/tallow-local/system-metrics.json
  exists=True bytes=903
  schema=tallow.phase10_system_metrics.v1 top_keys=['cpu_seconds', 'cpu_seconds_per_1000_successes', 'generated_at_utc', 'measurement_scope', 'mode', 'network_bytes_external', 'network_policy', 'non_claims', 'platform', 'python_version', 'rss_p95_mb', 'rss_peak_mb', 'run_id', 'schema_version']
  non_claims_keys=['no_firecrawl_hosted_api', 'no_firecrawl_service_startup', 'no_live_external_scraping', 'no_paid_api', 'no_performance_claim', 'no_production_readiness_claim', 'no_real_secrets', 'no_windows_support_claim']
FILE artifacts/phase10/local-fixture-comparison/comparison.json
  exists=True bytes=2906
  schema=tallow.phase10_firecrawl_comparison.v1 top_keys=['comparison_mode', 'corpus_id', 'error_class_parity', 'field_parity', 'firecrawl_mode', 'generated_at_utc', 'inputs', 'manifest_version', 'non_claims', 'performance_claim', 'protocol_version', 'rows', 'schema_version', 'speed_cost_claim', 'status', 'tallow_mode', 'target_coverage', 'validation_parity']
  non_claims_keys=['no_firecrawl_hosted_api', 'no_firecrawl_service_startup', 'no_live_external_scraping', 'no_live_firecrawl', 'no_paid_api', 'no_performance_claim', 'no_production_readiness_claim', 'no_provider_superiority_claim', 'no_real_secrets', 'no_windows_support_claim']
  inputs_keys=['firecrawl_run_dir', 'firecrawl_run_id', 'tallow_run_dir', 'tallow_run_id']
  target_coverage_keys=['all_target_ids_match', 'target_count']
  validation_parity_keys=['all_match', 'matching_targets', 'target_count']
FILE artifacts/phase10/local-fixture-comparison/comparison.csv
  exists=True bytes=253
  csv_rows=4 header=['target_id', 'tallow_validation_passed', 'firecrawl_validation_passed', 'validation_parity', 'field_parity', 'error_class_parity']
```

### 6) Downstream convention audit

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
needles={
'tallow-search/api/src/routes/execute_artifacts.rs':['const ARTIFACTS_DIR','const MANIFEST_FILE','HAR_PAYLOAD_FILE','SCREENSHOT_PAYLOAD_FILE','FULL_HTML_PAYLOAD_FILE','"artifact_type"','"payload_file"','"source"'],
'tallow-search/api/src/routes/export.rs':['pub struct ExportResponse','file_path','data/exports','INSERT INTO exports','generate_export_file','matches!(fmt'],
'hackthecart/importers/README.md':['All sources are free','Pass `--dry-run`','Source            | Trust','`scraped`'],
'hackthecart/importers/src/lib.rs':['pub fn canonical_id','pub struct CanonicalProduct','pub fn merge_product','trust_score','source: String'],
'hackthecart/config/default_product_store_config.toml':['[product.required]','fields = [','data_quality_score','[store.required]','[ops]','emit_validation_metrics'],
'hackthecart/schema/postgres/25_pipeline_tables.sql':['CREATE TABLE IF NOT EXISTS raw_store_sku','CREATE TABLE IF NOT EXISTS canonical_match','CREATE TABLE IF NOT EXISTS canary_alert','CREATE TABLE IF NOT EXISTS legal_audit_log'],
}
for rel, terms in needles.items():
    p=root/rel
    print(f'FILE {rel} exists={p.exists()}')
    lines=p.read_text(encoding='utf-8', errors='replace').splitlines() if p.exists() else []
    for term in terms:
        hit=next(((i+1,line.strip()) for i,line in enumerate(lines) if term in line), None)
        print(f'  {term!r}: {hit[0] if hit else "NOHIT"}: {hit[1] if hit else ""}')
PY
```

Output:

```text
FILE tallow-search/api/src/routes/execute_artifacts.rs exists=True
  'const ARTIFACTS_DIR': 11: const ARTIFACTS_DIR: &str = "data/artifacts";
  'const MANIFEST_FILE': 12: const MANIFEST_FILE: &str = "manifest.json";
  'HAR_PAYLOAD_FILE': 13: const HAR_PAYLOAD_FILE: &str = "har.json";
  'SCREENSHOT_PAYLOAD_FILE': 14: const SCREENSHOT_PAYLOAD_FILE: &str = "screenshot.png";
  'FULL_HTML_PAYLOAD_FILE': 15: const FULL_HTML_PAYLOAD_FILE: &str = "page.html";
  '"artifact_type"': 328: "artifact_type": ArtifactKind::Har.label(),
  '"payload_file"': 332: "payload_file": HAR_PAYLOAD_FILE,
  '"source"': 334: "source": {
FILE tallow-search/api/src/routes/export.rs exists=True
  'pub struct ExportResponse': 31: pub struct ExportResponse {
  'file_path': 35: pub file_path: String,
  'data/exports': 326: std::fs::create_dir_all("data/exports").map_err(|e| {
  'INSERT INTO exports': 339: "INSERT INTO exports (job_id, user_id, format, file_path, file_size) VALUES ($1, $2, $3, $4, $5) RETURNING id, created_at"
  'generate_export_file': 314: let (file_bytes, extension) = generate_export_file(&records, &fmt).map_err(|e| {
  'matches!(fmt': 72: matches!(fmt, "csv" | "json" | "xlsx" | "pdf" | "docx" | "pptx")
FILE hackthecart/importers/README.md exists=True
  'All sources are free': 5: All sources are free / public domain / open license.
  'Pass `--dry-run`': 41: All importers expect a Postgres connection string via `--db`. Pass `--dry-run`
  'Source            | Trust': 22: | Source            | Trust | License      | Notes                                  |
  '`scraped`': 28: | `scraped`         | 0.70  | varies       | Browser-scraped pages                  |
FILE hackthecart/importers/src/lib.rs exists=True
  'pub fn canonical_id': 16: pub fn canonical_id(brand: &str, name: &str, size: f64, unit: &str) -> String {
  'pub struct CanonicalProduct': 107: pub struct CanonicalProduct {
  'pub fn merge_product': 126: pub fn merge_product(
  'trust_score': 117: pub trust_score: f64,
  'source: String': 116: pub source: String,
FILE hackthecart/config/default_product_store_config.toml exists=True
  '[product.required]': 11: [product.required]
  'fields = [': 13: fields = [
  'data_quality_score': 26: "data_quality_score"
  '[store.required]': 107: [store.required]
  '[ops]': 177: [ops]
  'emit_validation_metrics': 180: emit_validation_metrics = true
FILE hackthecart/schema/postgres/25_pipeline_tables.sql exists=True
  'CREATE TABLE IF NOT EXISTS raw_store_sku': 23: CREATE TABLE IF NOT EXISTS raw_store_sku (
  'CREATE TABLE IF NOT EXISTS canonical_match': 88: CREATE TABLE IF NOT EXISTS canonical_match (
  'CREATE TABLE IF NOT EXISTS canary_alert': 197: CREATE TABLE IF NOT EXISTS canary_alert (
  'CREATE TABLE IF NOT EXISTS legal_audit_log': 233: CREATE TABLE IF NOT EXISTS legal_audit_log (
```

### 7) Report write verification

Command:

```bash
python3 - <<'PY'
from pathlib import Path
p=Path('/mnt/Personal/Nixe/docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md')
text=p.read_text(encoding='utf-8')
print(f'exists={p.exists()}')
print(f'has_phase11_tree={"artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/" in text}')
print(f'has_commands_section={"## Commands and exact outputs" in text}')
print(f'has_phase2={"### Phase 2 artifact conventions" in text}')
print(f'has_phase5={"### Phase 5 artifact conventions" in text}')
print(f'has_phase7={"### Phase 7 artifact conventions" in text}')
print(f'has_phase10={"### Phase 10 artifact conventions" in text}')
print(f'has_manifest_hash={"manifest_hash_verification.json" in text}')
print(f'has_non_claims={"not_hackthecart_product_quality_signoff" in text}')
PY
git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md
```

Output:

```text
exists=True
has_phase11_tree=True
has_commands_section=True
has_phase2=True
has_phase5=True
has_phase7=True
has_phase10=True
has_manifest_hash=True
has_non_claims=True
?? docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md
```

## Issues and blockers surfaced

- BLK-017 remains artifact-relevant: Phase 11 still needs an actual tiny controlled Tallow Search route-mix proof under `artifacts/phase11/**`; this report only proposes the artifact contract.
- BLK-018 remains artifact-relevant: HackTheCart needs a formal local handoff/import contract and dry-run product projection before any downstream product-quality claim.
- Existing `validate_tallow_contracts.py` does not fully validate artifact manifest instances; Phase 11 should include a manifest hash/enum/path verification report.
- Phase 10 proves useful local/offline reporting style, but its `artifact_manifest.json` class names drift from the v1 enum; Phase 11 should be enum-clean.
- Tallow Search export behavior is DB-backed; avoid it for Phase 11 proof unless isolated to a temporary/local fixture DB and explicitly recorded.
- HackTheCart pipeline/import paths can write DB state; Phase 11 should restrict proof to dry-run fixture artifacts and record `db_write_performed=false`.
