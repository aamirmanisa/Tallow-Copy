# Phase 2 BLK-008 Local/Mock Request-Plan Runtime - Post-Integration QA Re-Review

Timestamp: 2026-06-12T16:32:05-05:00
Reviewer: independent QA subagent
Workspace: `/mnt/Personal/Nixe`
Scope: re-review after the response-body redaction fix; verify bytes for the existing local/mock proof artifacts and run focused runner tests only.

## Verdict

PASS for the BLK-008 local/mock request-plan runtime slice.

The prior QA failure is resolved in the checked proof artifacts: the raw GraphQL strings `query Products` and `products(limit` are absent from both `execution_report.json` and `requests/0001-local_graphql/response.body.redacted.txt`. The GraphQL response body artifact now contains a deterministic `<redacted:sha256:...>` marker for the echoed JSON `query` key, and the artifact manifest's recorded sizes/hashes match the actual bytes for all listed files.

BLK-008 remains Partial. This PASS is limited to the local/mock request-plan runtime slice: GET, POST JSON GraphQL metadata, retry, redacted response artifact capture, and artifact-manifest consistency. It does not close BLK-008 because live/external policy gates, vault-backed auth, browser fallback, and production compliance are still pending/unverified.

## Issue disposition

### QA-FAIL-001: GraphQL response body artifact labeled redacted but contained raw query text

Status: RESOLVED for the checked artifact bundle.

Current byte-level evidence:

- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`
  - size: 5251 bytes
  - sha256: `d42c9d1c8cb67c340d45e1ef942aafd5eca84627b3c7d77383e5eee4be24ab15`
  - contains `query Products`: False
  - contains `products(limit`: False
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt`
  - size: 183 bytes
  - sha256: `7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6`
  - contains `query Products`: False
  - contains `products(limit`: False
  - contains `<redacted:sha256:`: True

Current response-body bytes decode to:

```text
{"attempt":1,"json":{"query":"<redacted:sha256:bbaad8779e8a3356e80b50e809825846c25ca46c13571134a4a9287b35e6b6be>","variables":{"limit":2}},"method":"POST","ok":true,"path":"/graphql"}
```

## Non-claims preserved

This QA re-review does not approve or claim:

- live external request execution;
- robots/allowlist/rate-limit production policy gates;
- vault-backed `auth_ref` resolution or secret redaction;
- browser fallback execution;
- screenshot/HAR capture;
- full production compliance enforcement;
- Rust/Tallow-native request-plan CLI integration;
- benchmark/performance readiness;
- Windows/PowerShell support;
- BLK-008 closure.

## Verification commands and results

### Timestamp command

Command:

```text
date --iso-8601=seconds
```

Result:

```text
2026-06-12T16:32:05-05:00
```

### Focused runner tests

Command:

```text
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Result:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 5 tests in 2.700s

OK
```

### Direct proof artifact byte verification and manifest hash/size check

Command:

```text
python3 -B - <<'PY'
import hashlib, json
from pathlib import Path
root = Path('.')
run_dir = root/'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof'
report_path = run_dir/'execution_report.json'
manifest_path = run_dir/'artifact_manifest.json'
body_path = run_dir/'requests/0001-local_graphql/response.body.redacted.txt'
request_path = run_dir/'requests/0001-local_graphql/request.redacted.json'
metadata_path = run_dir/'requests/0001-local_graphql/response.metadata.json'
plan_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json'
target_manifest_path = root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json'
needles = [b'query Products', b'products(limit']
paths = [report_path, body_path, request_path, metadata_path]
for path in paths:
    data = path.read_bytes()
    print(f'{path}: size_bytes={len(data)} sha256={hashlib.sha256(data).hexdigest()} contains_query_products={needles[0] in data} contains_products_limit={needles[1] in data}')
body_bytes = body_path.read_bytes()
print('response_body_utf8', body_bytes.decode('utf-8'))
print('response_body_contains_redaction_marker', b'<redacted:sha256:' in body_bytes)
report = json.loads(report_path.read_text(encoding='utf-8'))
manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
plan_hash = hashlib.sha256(plan_path.read_bytes()).hexdigest()
target_hash = hashlib.sha256(target_manifest_path.read_bytes()).hexdigest()
print('report_passed', report['passed'], 'exit_code', report['exit_code'], 'summary', report['summary'])
print('graphql_report_fields', report['requests'][1]['graphql'])
print('report_plan_hash_matches', report['plan']['sha256'] == plan_hash)
print('report_source_manifest_hash_matches', report['plan']['source_manifest']['sha256'] == target_hash)
missing = []
mismatches = []
for entry in manifest['files']:
    entry_path = Path(entry['path'])
    resolved = root/entry_path if entry['path'].startswith('artifacts/') else run_dir/entry_path
    if not resolved.exists():
        missing.append(entry['path'])
        continue
    data = resolved.read_bytes()
    size_ok = entry.get('size_bytes') == len(data)
    sha_ok = entry.get('sha256') == hashlib.sha256(data).hexdigest()
    if not (size_ok and sha_ok and entry.get('exists') is True):
        mismatches.append({'path': entry['path'], 'exists': entry.get('exists'), 'size_ok': size_ok, 'sha_ok': sha_ok})
print('artifact_manifest_schema', manifest['schema_version'])
print('artifact_manifest_file_count', len(manifest['files']))
print('manifest_missing_files', missing)
print('manifest_hash_size_mismatches', mismatches)
for entry in manifest['files']:
    if entry['path'].endswith(('execution_report.json', 'response.body.redacted.txt', 'response.metadata.json', 'request.redacted.json')):
        print('manifest_entry', entry['path'], 'size_bytes', entry.get('size_bytes'), 'sha256', entry.get('sha256'), 'redaction_status', entry.get('redaction_status'))
print('manifest_redaction_status', manifest.get('redaction'))
PY
```

Result:

```text
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json: size_bytes=5251 sha256=d42c9d1c8cb67c340d45e1ef942aafd5eca84627b3c7d77383e5eee4be24ab15 contains_query_products=False contains_products_limit=False
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt: size_bytes=183 sha256=7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6 contains_query_products=False contains_products_limit=False
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json: size_bytes=983 sha256=bc0746a558b9683ee4681a8b95865e6056e6e741fba251e0a56b0af63951ac90 contains_query_products=False contains_products_limit=False
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.metadata.json: size_bytes=745 sha256=7128c4e49cd36a6343785d24216a40cc2161ce00f7d0ba87854a45a3a2a84968 contains_query_products=False contains_products_limit=False
response_body_utf8 {"attempt":1,"json":{"query":"<redacted:sha256:bbaad8779e8a3356e80b50e809825846c25ca46c13571134a4a9287b35e6b6be>","variables":{"limit":2}},"method":"POST","ok":true,"path":"/graphql"}
response_body_contains_redaction_marker True
report_passed True exit_code 0 summary {'attempts': 4, 'blocked': 0, 'duration_ms': 15, 'executed': 3, 'failed': 0, 'planned': 3, 'succeeded': 3, 'unsupported': 0}
graphql_report_fields {'operation_name': 'Products', 'operation_type': 'query', 'variables_sha256': '649c187d840a97ceebfecf4a5e8a1121655263c52487be7d5cd1970fe17e1bd3'}
report_plan_hash_matches True
report_source_manifest_hash_matches True
artifact_manifest_schema tallow.artifact_manifest.v1
artifact_manifest_file_count 12
manifest_missing_files []
manifest_hash_size_mismatches []
manifest_entry artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json size_bytes 5251 sha256 d42c9d1c8cb67c340d45e1ef942aafd5eca84627b3c7d77383e5eee4be24ab15 redaction_status redacted
manifest_entry requests/0000-local_status/request.redacted.json size_bytes 762 sha256 9be64c7a7123d202a35a7b5b1b3f48a68fe4c90b23bb4d612a05c98d4a0f133f redaction_status redacted
manifest_entry requests/0000-local_status/response.metadata.json size_bytes 750 sha256 7c65814624e438612bd1bbe9953e457e3bbc02096499cf4a0a9dfce118795c00 redaction_status redacted
manifest_entry requests/0000-local_status/response.body.redacted.txt size_bytes 76 sha256 327e2693a23d11b2f700e827ba11030a28904728fe7bb238bcfe2c2639f2f035 redaction_status redacted
manifest_entry requests/0001-local_graphql/request.redacted.json size_bytes 983 sha256 bc0746a558b9683ee4681a8b95865e6056e6e741fba251e0a56b0af63951ac90 redaction_status redacted
manifest_entry requests/0001-local_graphql/response.metadata.json size_bytes 745 sha256 7128c4e49cd36a6343785d24216a40cc2161ce00f7d0ba87854a45a3a2a84968 redaction_status redacted
manifest_entry requests/0001-local_graphql/response.body.redacted.txt size_bytes 183 sha256 7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6 redaction_status redacted
manifest_entry requests/0002-local_retry/request.redacted.json size_bytes 741 sha256 519cbdd0a1c22fdfd442411319dbd2544c3838c8e7ca733474aaa5b3b30f0e80 redaction_status redacted
manifest_entry requests/0002-local_retry/response.metadata.json size_bytes 738 sha256 35142c77927b0e8ecdf0481bd9448922a8628e6458d7b52d707d8c35cde92d2f redaction_status redacted
manifest_entry requests/0002-local_retry/response.body.redacted.txt size_bytes 66 sha256 938cc37441734e2ef4599d5aebe346e4a01f1a1cd70e773e7d3089f9b9314d8f redaction_status redacted
manifest_redaction_status {'notes': 'raw request bodies are not embedded in execution_report.json', 'pii_policy': 'runner_local_mock_redacted', 'status': 'passed'}
```

### BLK-008 status boundary check

Command:

```text
python3 -B - <<'PY'
from pathlib import Path
blocker = Path('docs/mega/tallow-1000x-blocker-register.md').read_text(encoding='utf-8')
cap = Path('docs/mega/tallow-1000x-capability-matrix.md').read_text(encoding='utf-8')
blk_row = next(line for line in blocker.splitlines() if line.startswith('| BLK-008 |'))
cap_row = next(line for line in cap.splitlines() if line.startswith('| Target manifest schema |'))
print('blk008_row_status_partial', blk_row.rstrip().endswith('| Partial |'))
print('blk008_phase2_boundary_mentions_partially_open', 'BLK-008 remains partially open until live/external policy gates, vault-backed auth, browser fallback, and production compliance are runtime-verified.' in blocker)
for needle in ['Live/external policy gates', 'vault-backed auth', 'browser fallback', 'production compliance']:
    print('blk008_pending_mentions_' + needle.lower().replace('/', '_').replace('-', '_').replace(' ', '_'), needle in blk_row)
print('capability_target_manifest_status_partial', '| Target manifest schema | Manifests/schemas | Partial |' in cap_row)
print('capability_pending_unverified', 'Live/external policy gates, auth refs, browser fallback, and production compliance remain unverified.' in cap_row)
PY
```

Result:

```text
blk008_row_status_partial True
blk008_phase2_boundary_mentions_partially_open True
blk008_pending_mentions_live_external_policy_gates True
blk008_pending_mentions_vault_backed_auth True
blk008_pending_mentions_browser_fallback True
blk008_pending_mentions_production_compliance True
capability_target_manifest_status_partial True
capability_pending_unverified True
```

### Focused git status for touched/relevant paths before this report rewrite

Command:

```text
git status --short -- scripts/run_tallow_request_plan.py tests/test_phase2_request_plan_runner.py artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt docs/mega/phase2-request-plan-runtime-10agent/post-integration-qa-report.md
```

Result:

```text
?? docs/mega/phase2-request-plan-runtime-10agent/post-integration-qa-report.md
?? scripts/run_tallow_request_plan.py
?? tests/test_phase2_request_plan_runner.py
```

Note: this QA pass updated only `docs/mega/phase2-request-plan-runtime-10agent/post-integration-qa-report.md`. It did not regenerate or edit the proof artifacts, runner, or tests.
