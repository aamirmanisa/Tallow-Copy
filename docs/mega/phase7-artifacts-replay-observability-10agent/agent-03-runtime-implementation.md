# Agent 03 — Runtime Implementation Audit

Phase: `phase7-artifacts-replay-observability`  
Focus: Phase 7 scripts and local replay/export flows  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; no shared source/docs edited; no live replay, scraping, secrets, destructive purge, deploy, publish, paid API, or Windows-support work performed.

## Executive summary

Runtime status is **mixed**:

- `scripts/run_tallow_request_plan.py` is the strongest runtime surface: Linux-native Python, stdlib-only, default `--network-scope local`, blocks external network by default, supports dry-run, produces redacted reports/artifacts/manifests, and has passing loopback/dry-run/fail-closed tests.
- Phase 2 request-plan run artifacts are internally consistent: all manifest-listed files exist, hashes/sizes match, and run manifests mark replay as not safe without approval.
- Phase 7 PowerShell scripts exist for replay, metrics, domain dashboard, and bundling, but **this Linux environment has no `pwsh` installed**, so they are not directly runnable here without adding a dependency or porting/wrapping them.
- `replay_failed_requests.ps1` has an unsafe runtime default for this phase: without `-DryRun`, it performs real `Invoke-WebRequest` calls to artifact URLs, with no local-only network scope, allowlist, approval gate, or live-policy preflight. I did not execute it.
- There are no tests named/matching artifact/replay in `tests/`; the only directly relevant runtime tests found are `tests/test_phase2_request_plan_runner.py`, and they pass.

## Implementation status by runtime surface

| Surface | Status | Local-safe behavior | Main gaps / risks |
|---|---:|---|---|
| `scripts/run_tallow_request_plan.py` | Implemented and verified | `--dry-run`, local loopback default, external network blocked before execution, live mode preflight-only | Still Phase 2 runner slice; no auth resolver/browser fallback/extraction execution; sequential only despite `--concurrency` argument |
| `scripts/replay_failed_requests.ps1` | Implemented but unsafe default and unverified on this Linux host | `-DryRun` exists, but still writes report | Default executes live network replay; no allowlist/local scope; no approval gate; no `pwsh` available here; report may include response snippets/headers |
| `scripts/extract_run_metrics.ps1` | Implemented but unverified on this Linux host | Read-only input; writes metrics outputs | No dry-run flag; default writes into launch root; no `pwsh` available here |
| `scripts/build_domain_dashboard.ps1` | Implemented but unverified on this Linux host | `-DryRun` exists and exits before writing | Default writes into launch root; no `pwsh` available here |
| `scripts/package_artifact_bundle.ps1` | Implemented but unverified on this Linux host | Copies launch artifacts and hashes copies | No dry-run; default writes bundle tree; optional `-Force` deletes bundle dir; path traversal/prefix-safety should be hardened; no `pwsh` available here |

## Unsafe defaults and Linux-native gaps

1. **Failure replay defaults live.** `replay_failed_requests.ps1` requires `-InputPath` but not `-DryRun`; the normal path reaches `Invoke-WebRequest` and defaults to up to `1,000,000` replay candidates. This is not acceptable as a local-safe default.
2. **No local-only network policy in failure replay.** Unlike the Python request-plan runner, the replay script has no `--network-scope local` equivalent, no loopback-only enforcement, no source-manifest policy preflight, and no explicit approval flag.
3. **PowerShell dependency is absent on this Linux machine.** `pwsh: not found`; therefore the `.ps1` scripts cannot be executed or syntax-checked in the current default environment.
4. **Windows-centric docs/examples remain.** Ops/spec docs use `E:\Nixe`, `.\scripts\...`, and backslash paths. Phase 7 README says default platform is Linux/CachyOS only, so Linux-native invocations or ports are still needed.
5. **Default output writes are broad.** Metrics/dashboard default into the launch root; bundle defaults under `artifacts\artifact_bundles`; replay defaults into the input directory. These are useful operator defaults but poor audit/test defaults unless output paths are always redirected to a temp directory.
6. **Bundle force-delete needs hardening.** `package_artifact_bundle.ps1` has a safe-root prefix check before recursive delete, but prefix matching without a path-boundary check plus unsanitized `BundleName` is risky if `-Force` is used with crafted paths. I did not execute destructive paths.
7. **Regression coverage gap.** No `tests/*artifact*` or `tests/*replay*` files exist. Existing runtime tests cover `run_tallow_request_plan.py` only.

## Exact commands and outputs

### 1. Environment / runtime availability

Command:

```bash
set -o pipefail
printf 'PWD=%s\n' "$PWD"
printf '--- powershell availability ---\n'
if command -v pwsh >/dev/null 2>&1; then
  pwsh -NoLogo -NoProfile -Command '$PSVersionTable.PSVersion.ToString(); $PSVersionTable.OS; $PSVersionTable.Platform'
else
  printf 'pwsh: not found\n'
fi
printf '--- python version ---\n'
python3 --version
```

Output:

```text
PWD=/mnt/Personal/Nixe
/usr/bin/bash: line 5: printf: --: invalid option
printf: usage: printf [-v var] format [arguments]
pwsh: not found
/usr/bin/bash: line 11: printf: --: invalid option
printf: usage: printf [-v var] format [arguments]
Python 3.11.14
```

Note: the `printf` errors are from my separator format strings beginning with `---`; the relevant probe result is still clear: `pwsh` is absent and Python is available.

### 2. Scoped git status before writing this report

Command:

```bash
printf '%s\n' '--- git scoped status before audit report ---'
git -C /mnt/Personal/Nixe status --short -- docs/mega/phase7-artifacts-replay-observability-10agent/agent-03-runtime-implementation.md scripts/replay_failed_requests.ps1 scripts/extract_run_metrics.ps1 scripts/build_domain_dashboard.ps1 scripts/package_artifact_bundle.ps1 scripts/run_tallow_request_plan.py tests/test_phase2_request_plan_runner.py artifacts/phase2/request-plan-runs
```

Output:

```text
--- git scoped status before audit report ---
?? scripts/build_domain_dashboard.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/replay_failed_requests.ps1
?? scripts/run_tallow_request_plan.py
?? tests/test_phase2_request_plan_runner.py
```

The focused script/test files appear untracked in the current dirty worktree. I did not modify them.

### 3. Request-plan runner test suite

Command:

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Output:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_extraction_schema_ref_fails_closed_until_extractor_is_wired (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_extraction_schema_ref_fails_closed_until_extractor_is_wired) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_live_policy_preflight_denylist_blocks_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_denylist_blocks_without_network_requests) ... ok
test_live_policy_preflight_passes_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_passes_without_network_requests) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 9 tests in 4.651s

OK
```

Coverage from these tests: dry-run writes report without requests, loopback GET/POST/GraphQL execution, retry and artifact manifest, fail-closed browser/auth/HAR/extraction/sensitive headers, live policy preflight without network, live preflight denylist, and external-network default blocking.

### 4. File inventory and Phase 2 artifact integrity probe

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import hashlib, json
root=Path('/mnt/Personal/Nixe')
paths=[
 'scripts/replay_failed_requests.ps1',
 'scripts/extract_run_metrics.ps1',
 'scripts/build_domain_dashboard.ps1',
 'scripts/package_artifact_bundle.ps1',
 'scripts/run_tallow_request_plan.py',
 'tests/test_phase2_request_plan_runner.py',
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json',
]
print('--- file inventory ---')
for rel in paths:
    p=root/rel
    b=p.read_bytes()
    print(f'{rel}: bytes={len(b)} sha256={hashlib.sha256(b).hexdigest()}')
print('--- phase2 request-plan run manifest integrity ---')
for rel in paths[-2:]:
    p=root/rel
    m=json.loads(p.read_text())
    base=p.parent
    print(f'{rel}: schema={m.get("schema_version")} files={len(m.get("files", []))} safe_to_replay={m.get("replay", {}).get("safe_to_replay")} requires_approval={m.get("replay", {}).get("requires_approval")}')
    for item in m.get('files', []):
        item_path=Path(item.get('path',''))
        actual=(root/item_path) if item_path.parts[:1]==('artifacts',) else (base/item_path)
        exists=actual.exists()
        sha_ok=None; size_ok=None
        if exists and actual.is_file():
            data=actual.read_bytes()
            sha_ok=(hashlib.sha256(data).hexdigest()==item.get('sha256'))
            size_ok=(len(data)==item.get('size_bytes'))
        print(f'  {item.get("path")}: exists={exists} size_ok={size_ok} sha_ok={sha_ok} class={item.get("artifact_class")} redaction={item.get("redaction_status")}')
print('--- runner proof summaries ---')
for rel in [
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
 'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json',
]:
    r=json.loads((root/rel).read_text())
    print(f'{rel}: schema={r.get("schema_version")} passed={r.get("passed")} exit_code={r.get("exit_code")} network_scope={r.get("mode",{}).get("network_scope")} mock_base_url={r.get("mode",{}).get("mock_base_url")} planned={r.get("summary",{}).get("planned")} executed={r.get("summary",{}).get("executed")} attempts={r.get("summary",{}).get("attempts")} statuses={[req.get("status") for req in r.get("requests", [])]}')
PY
```

Output:

```text
--- file inventory ---
scripts/replay_failed_requests.ps1: bytes=22735 sha256=c04ec4c68c64baafd51922a9ddffb3c15bdb27daeede3d69e2b15ea92627cc7a
scripts/extract_run_metrics.ps1: bytes=32391 sha256=b71d0246a10e7a32493b97e9590635a27bd3909a711c48f5395faafed6a45da0
scripts/build_domain_dashboard.ps1: bytes=15408 sha256=b26da3e17a0c26d42da4694abff68de1411cd835db68fb9e6423ed6ca49a8092
scripts/package_artifact_bundle.ps1: bytes=10705 sha256=c2abf2eda0c7c0c17997dd4bf45602f86842ab43af15663d7c3ef2c25b9b054b
scripts/run_tallow_request_plan.py: bytes=52259 sha256=0a1b9227182f10ce29e4820de2f77c8ae323965fdb7f946402b6badf299cf8e0
tests/test_phase2_request_plan_runner.py: bytes=24578 sha256=6437dd5c4bbb67a7f903705c8099dfd811c2e70e7628bfdbd5c8e2ff5b7d04f9
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: bytes=4127 sha256=4c21d740fdf5b1cdcab4d7db1ffbb7a25de033d854affcf4d412ef7d0fd2c234
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: bytes=1521 sha256=5a46b4a1c14fb5d9b1ed4d0118c131805fcb868d7a8a1cd4834373098ea49f59
--- phase2 request-plan run manifest integrity ---
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=12 safe_to_replay=False requires_approval=True
  artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json: exists=True size_ok=True sha_ok=True class=metrics redaction=redacted
  request_plan.v1.json: exists=True size_ok=True sha_ok=True class=manifest redaction=redacted
  requests.jsonl: exists=True size_ok=True sha_ok=True class=normalized_rows redaction=redacted
  requests/0000-local_status/request.redacted.json: exists=True size_ok=True sha_ok=True class=other redaction=redacted
  requests/0000-local_status/response.metadata.json: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
  requests/0000-local_status/response.body.redacted.txt: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
  requests/0001-local_graphql/request.redacted.json: exists=True size_ok=True sha_ok=True class=other redaction=redacted
  requests/0001-local_graphql/response.metadata.json: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
  requests/0001-local_graphql/response.body.redacted.txt: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
  requests/0002-local_retry/request.redacted.json: exists=True size_ok=True sha_ok=True class=other redaction=redacted
  requests/0002-local_retry/response.metadata.json: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
  requests/0002-local_retry/response.body.redacted.txt: exists=True size_ok=True sha_ok=True class=raw_response redaction=redacted
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files=3 safe_to_replay=False requires_approval=True
  artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json: exists=True size_ok=True sha_ok=True class=metrics redaction=redacted
  request_plan.v1.json: exists=True size_ok=True sha_ok=True class=manifest redaction=redacted
  requests.jsonl: exists=True size_ok=True sha_ok=True class=normalized_rows redaction=redacted
--- runner proof summaries ---
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json: schema=tallow.request_plan_run_report.v1 passed=True exit_code=0 network_scope=local mock_base_url=http://127.0.0.1:38491 planned=3 executed=3 attempts=4 statuses=['succeeded', 'succeeded', 'succeeded']
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json: schema=tallow.request_plan_run_report.v1 passed=True exit_code=0 network_scope=live mock_base_url=None planned=1 executed=0 attempts=0 statuses=['policy_preflight_passed']
```

### 5. Request-plan runner dry-run against existing Phase 2 plan

This was a dry-run with a loopback mock base URL and no live external network. Temporary files were under `/tmp` and not in the repository.

Command:

```bash
PYTHONDONTWRITEBYTECODE=1 python3 - <<'PY'
import json, subprocess, sys, tempfile
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
with tempfile.TemporaryDirectory(prefix='nixe-agent03-runner-dry-') as td:
    temp=Path(td)
    report=temp/'report.json'
    out=temp/'artifacts'
    cmd=[sys.executable,'-B',str(root/'scripts/run_tallow_request_plan.py'),
         '--plan',str(root/'artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json'),
         '--report-path',str(report),
         '--output-dir',str(out),
         '--mock-base-url','http://127.0.0.1:9',
         '--dry-run']
    print('COMMAND:', ' '.join(cmd))
    result=subprocess.run(cmd,cwd=root,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=False,timeout=20)
    print('RETURN_CODE:', result.returncode)
    print('STDOUT:', result.stdout.strip())
    print('STDERR:', result.stderr.strip())
    if report.exists():
        data=json.loads(report.read_text())
        print('REPORT_SUMMARY:', json.dumps({
            'schema_version': data.get('schema_version'),
            'passed': data.get('passed'),
            'dry_run': data.get('dry_run'),
            'network_scope': data.get('mode',{}).get('network_scope'),
            'planned': data.get('summary',{}).get('planned'),
            'executed': data.get('summary',{}).get('executed'),
            'statuses': [r.get('status') for r in data.get('requests', [])],
            'artifact_manifest_exists': (out/'artifact_manifest.json').exists(),
        }, sort_keys=True))
PY
```

Output:

```text
COMMAND: /home/aamir/.hermes/hermes-agent/venv/bin/python3 -B /mnt/Personal/Nixe/scripts/run_tallow_request_plan.py --plan /mnt/Personal/Nixe/artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json --report-path /tmp/nixe-agent03-runner-dry-t8w7oklm/report.json --output-dir /tmp/nixe-agent03-runner-dry-t8w7oklm/artifacts --mock-base-url http://127.0.0.1:9 --dry-run
RETURN_CODE: 0
STDOUT: request plan dry-run report written: /tmp/nixe-agent03-runner-dry-t8w7oklm/report.json
STDERR: 
REPORT_SUMMARY: {"artifact_manifest_exists": true, "dry_run": true, "executed": 0, "network_scope": "local", "passed": true, "planned": 3, "schema_version": "tallow.request_plan_run_report.v1", "statuses": ["planned", "planned", "planned"]}
```

### 6. Static scan for execution/write primitives

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
print('--- phase7 script implementation scan ---')
for rel in ['scripts/replay_failed_requests.ps1','scripts/extract_run_metrics.ps1','scripts/build_domain_dashboard.ps1','scripts/package_artifact_bundle.ps1','scripts/run_tallow_request_plan.py']:
    text=(root/rel).read_text(encoding='utf-8')
    print(f'[{rel}]')
    for needle in ['Invoke-WebRequest','DryRun','Set-Content','Export-Csv','Copy-Item','Compress-Archive','Remove-Item','--network-scope','live_execution_disabled','external_network_disabled','artifact_manifest.json','safe_to_replay']:
        print(f'  {needle}: {text.count(needle)}')
PY
```

Output:

```text
--- phase7 script implementation scan ---
[scripts/replay_failed_requests.ps1]
  Invoke-WebRequest: 1
  DryRun: 3
  Set-Content: 1
  Export-Csv: 0
  Copy-Item: 0
  Compress-Archive: 0
  Remove-Item: 0
  --network-scope: 0
  live_execution_disabled: 0
  external_network_disabled: 0
  artifact_manifest.json: 0
  safe_to_replay: 0
[scripts/extract_run_metrics.ps1]
  Invoke-WebRequest: 0
  DryRun: 0
  Set-Content: 2
  Export-Csv: 0
  Copy-Item: 0
  Compress-Archive: 0
  Remove-Item: 0
  --network-scope: 0
  live_execution_disabled: 0
  external_network_disabled: 0
  artifact_manifest.json: 0
  safe_to_replay: 0
[scripts/build_domain_dashboard.ps1]
  Invoke-WebRequest: 0
  DryRun: 2
  Set-Content: 1
  Export-Csv: 1
  Copy-Item: 0
  Compress-Archive: 0
  Remove-Item: 0
  --network-scope: 0
  live_execution_disabled: 0
  external_network_disabled: 0
  artifact_manifest.json: 0
  safe_to_replay: 0
[scripts/package_artifact_bundle.ps1]
  Invoke-WebRequest: 0
  DryRun: 0
  Set-Content: 2
  Export-Csv: 0
  Copy-Item: 1
  Compress-Archive: 1
  Remove-Item: 2
  --network-scope: 0
  live_execution_disabled: 0
  external_network_disabled: 0
  artifact_manifest.json: 1
  safe_to_replay: 0
[scripts/run_tallow_request_plan.py]
  Invoke-WebRequest: 0
  DryRun: 0
  Set-Content: 0
  Export-Csv: 0
  Copy-Item: 0
  Compress-Archive: 0
  Remove-Item: 0
  --network-scope: 1
  live_execution_disabled: 1
  external_network_disabled: 2
  artifact_manifest.json: 2
  safe_to_replay: 1
```

## Runtime behavior notes from source inspection

### `scripts/replay_failed_requests.ps1`

- Accepts launch dir, run dir, `launch_report.json`, `*_full.json`, or CSV.
- Extracts retryable candidates from CSV/full JSON and dedupes by run/wave/url/status/error.
- `-DryRun` avoids `Invoke-WebRequest`, but still emits `failure_replay_report.json`.
- Default path performs `Invoke-WebRequest` to saved URLs with saved method/body/headers and writes response snippets/headers.
- No local-only guard, allowlist, approval flag, source-manifest policy validation, or artifact-manifest `safe_to_replay` check.

### `scripts/extract_run_metrics.ps1`

- Reads launch reports and per-run summary/CSV/full JSON/log mtimes.
- Emits `run_metrics.json` and `run_metrics.md` by default in launch root.
- Provides useful unavailable-latency status when no latency samples exist.
- No dry-run mode; output paths must be overridden for safe tests.

### `scripts/build_domain_dashboard.ps1`

- Reads launch/run CSV and summary unresolved URLs.
- Produces per-domain JSON/CSV with success/failure/unresolved/status distribution.
- Has `-DryRun` that prints preview JSON and exits before writing.
- Default writes `domain_dashboard.json` and `.csv` into launch root.

### `scripts/package_artifact_bundle.ps1`

- Copies all files under a launch directory, computes source/destination SHA-256, emits `bundle_manifest.json`, optionally compresses.
- No dry-run; tests should direct `-OutputRoot` to temp.
- Uses `Remove-Item` on existing bundle dir with `-Force`; path safety should be strengthened before broader use.

### `scripts/run_tallow_request_plan.py`

- Directly consumes `tallow.request_plan.v1`; does not use legacy TL downgrade.
- Default network scope is `local`; external URLs are blocked before execution unless rewritten to loopback with `--mock-base-url`.
- `--network-scope live` does not execute live requests; without `--live-policy-preflight` it fails closed with `live_execution_disabled`; with preflight it validates source-manifest allowlist/denylist/robots/rate limits/compliance and records zero executed requests.
- Writes redacted request snapshots, `requests.jsonl`, response metadata/body artifacts, and `artifact_manifest.json`.
- Manifests encode `safe_to_replay: False` and `requires_approval: True`.

## Recommended local-safe proof for Phase 7 closure

1. **Do not use live replay as the proof path.** Make failure replay default to dry-run or require an explicit execution flag plus loopback/local-only scope.
2. **Add Linux-native execution path.** Either port the `.ps1` utilities to Python or add a tested Linux dependency/setup for `pwsh`. Given the phase says Linux/CachyOS only and forbids Windows support work, Python ports/wrappers are the cleaner closure path.
3. **Create a minimal immutable fixture launch tree** under test fixtures, not under live artifacts, with:
   - `launch_report.json`
   - `run_0000/*.csv`
   - `run_0000/*_summary.txt`
   - optional `run_0000/*_full.json`
   - one retryable row pointed at loopback-only fixture URL
4. **Regression tests to add:**
   - failure replay dry-run candidate extraction writes only to temp and executes zero HTTP requests;
   - metrics extraction writes JSON/MD to temp and reports unavailable latency explicitly when samples are absent;
   - domain dashboard dry-run writes nothing and normal mode writes temp JSON/CSV with stable domain rollup;
   - bundle packaging writes temp bundle, manifest hashes match, zip optional, no destructive behavior without temp `-Force` case;
   - request-plan runner tests remain green.
5. **Artifact/replay contract gates:** every generated manifest should include replay safety metadata (`safe_to_replay: false` unless an explicit reviewed local fixture) and redaction status; tests should hash-check manifest-listed files.
6. **Unsafe default fix recommendation:** add `-DryRun`-equivalent default or mandatory `-Execute` to `replay_failed_requests.ps1`; require `-NetworkScope Local` or explicit policy-preflight token for any non-loopback replay.

## Bottom line

The local request-plan replay/export foundation is credible through `run_tallow_request_plan.py` and its Phase 2 artifacts/tests. The broader Phase 7 PowerShell runtime scripts are present but not yet Linux-verifiable here and include unsafe/default-write/live-replay behaviors that should be gated before Phase 7 claims local-safe replay/export readiness.
