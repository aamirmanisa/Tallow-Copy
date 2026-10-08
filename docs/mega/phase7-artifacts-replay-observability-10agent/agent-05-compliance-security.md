# Agent 05 — Compliance / Security / Privacy Audit

Phase: `phase7-artifacts-replay-observability`  
Mode: report-only; no live replay, no external scraping/crawling, no credentials/vault/secrets access, no destructive retention purge/delete, no deploy, no paid APIs, no Windows support work.  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md`

## Executive verdict

**Verdict: acceptable only as a local, non-production artifact/replay/metrics proof after fail-closed replay and redaction guards are tightened. Not production/live compliant.**

The Phase 7 README sets the right boundary: local artifact/replay/metrics proof only; no live replay, live scraping/crawling, destructive retention deletion, credentials/vault configuration, production compliance/legal choices, deploys, paid APIs, or Windows support claims. Current inspected artifacts also preserve useful earlier safety patterns, especially Phase 2 `safe_to_replay=false` with approval required, Phase 2 zero-I/O live policy preflight, and Phase 5 local/mock no-body-capture artifacts.

The main compliance/security/privacy risks for Phase 7 are:

1. `scripts/replay_failed_requests.ps1` is **live by default unless `-DryRun` is supplied**. It can replay saved URLs, headers, request bodies, and GraphQL payloads with `Invoke-WebRequest`, then persists response headers, body snippets, and exception text. For Phase 7 this must be treated as a manual/human-gated live-replay tool, not as an automatic local proof path.
2. `scripts/package_artifact_bundle.ps1` copies all launch files, including raw response files, logs, CSV/NDJSON rows, and `*_full.json`/`*_full.ndjson`, without redaction validation or secret scanning. It also records absolute source/bundled paths in `bundle_manifest.json`.
3. Retention metadata exists in manifests, but I found no Phase 7 retention purge implementation in scope. That is safer than destructive deletion, but Phase 7 must not claim retention enforcement or data lifecycle compliance from metadata alone.
4. Current Phase 7 tool scripts are PowerShell (`.ps1`) and `pwsh`/`powershell` is not installed on this Linux/CachyOS host, so I did not execute them. A Phase 7 local proof on this target either needs a Linux-native runner/probe or an explicitly installed and gated PowerShell environment.
5. `schemas/tallow/artifact-manifest.schema.json` requires `generated_at_utc`; the checked Phase 4 artifact manifest is missing it despite `schema_version=tallow.artifact_manifest.v1`. Phase 7 bundle/report validation should catch and report that kind of schema drift.
6. Shared status keeps BLK-015 / production compliance gates open and classifies failure replay and observability as partial. Phase 7 must preserve these non-claims.

## Scope inspected

Primary Phase 7/read-only surfaces inspected:

- `docs/mega/phase7-artifacts-replay-observability-10agent/README.md`
- `docs/mega/phase7-artifacts-replay-observability-10agent/preflight-git-status-short.txt`
- `scripts/replay_failed_requests.ps1`
- `scripts/package_artifact_bundle.ps1`
- `scripts/extract_run_metrics.ps1`
- `scripts/build_domain_dashboard.ps1`
- `docs/operations/failure-replay.md`
- `docs/operations/run-metrics.md`
- `docs/operations/domain-dashboard.md`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `schemas/tallow/artifact-manifest.schema.json`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- Phase 2/4/5 local artifacts listed in the command outputs below.

No live replay/scraping, no secret/vault reads, no purge/delete, and no Phase 7 source/shared-doc edits were performed.

## Findings

### 1. Phase 7 charter boundary is correct and should remain explicit

`README.md` defines Phase 7 as local artifact/replay/metrics proof only and forbids live replay, live external scraping/crawling, destructive retention deletion, credential/vault configuration, production legal/compliance choices, deploy/release, paid APIs, and Windows support work. It also says acceptance must not claim production incident automation, live replay, destructive retention/purge, production compliance enforcement, live external scraping/crawling, benchmark superiority, deploy/release readiness, or Windows support.

Required Phase 7 behavior:

- Every generated report/bundle/metrics artifact should include a `non_claims` or equivalent boundary block.
- Any replay-related output should say whether it is dry-run/local-only or human-approved live replay.
- Phase 7 final QA should reject wording such as “production compliance enforced”, “retention purge implemented”, “safe live replay”, “live scraping ready”, or “incident automation ready”.

### 2. Failure replay is the highest-risk Phase 7 surface

Observed in `scripts/replay_failed_requests.ps1`:

- `-DryRun` exists, but non-dry-run mode is the default.
- The script selects rows where `retryable` is truthy and can call `Invoke-WebRequest` for each candidate.
- It reuses saved headers from top-level `headers` in `*_full.json` where available.
- It can send saved request bodies / GraphQL payloads for methods including `POST`, `PUT`, `PATCH`, and `DELETE`.
- It persists `url`, `request_method`, `request_content_type`, replay status/error kind, `replay_body_snippet`, `replay_error`, and `response_headers` to `failure_replay_report.json`.

Compliance/privacy risks:

- Live I/O can happen accidentally if an operator omits `-DryRun`.
- Saved headers may include `Authorization`, cookies, API keys, CSRF tokens, or session/user-agent identifiers unless a producer already redacted them.
- URLs may contain query strings/fragments with tokens, emails, account IDs, tracking IDs, or OAuth artifacts.
- Body snippets and error messages can leak PII/secrets from retryable failures or server-side error pages.
- `DELETE` is included in the method-allowed body set; while the script only replays artifacts, Phase 7 should not permit destructive HTTP method replay by default.

Required fail-closed requirements:

- Default replay mode for Phase 7 proof must be dry-run / candidate selection only.
- Any live replay should require a separate explicit flag such as `-ExecuteLiveReplay` plus human approval, a local/loopback allowlist or approved target manifest, and `safe_to_replay=true` from a validated manifest.
- Refuse replay when artifact manifest says `safe_to_replay=false` or `requires_approval=true` unless an explicit approval reference is provided.
- Refuse or omit sensitive headers by default: `Authorization`, `Cookie`, `Set-Cookie`, `Proxy-Authorization`, `X-Api-Key`, `Api-Key`, `X-Auth-Token`, CSRF tokens, and secret/template-looking values.
- Strip URL query strings/fragments in reports unless a redacted/hash representation is required.
- Persist response body snippets only when `redaction.status=passed` and `body_capture` policy allows it; otherwise record length/hash only.
- Disable replay of `DELETE`, credentialed paths, auth-looking paths, and any request with raw body artifacts unless a later human-gated mode is explicitly approved.

### 3. Artifact bundling needs redaction and path-minimization gates

Observed in `scripts/package_artifact_bundle.ps1`:

- It copies every file under `LaunchDir` to the bundle directory.
- It classifies `*_full.json`, `*_full.ndjson`, and `*_full.combined.ndjson` as `raw_responses`.
- It classifies `*.csv`, `*.ndjson`, and `all_runs.ndjson` as `normalized_rows`.
- It includes logs and all fallback launch artifacts.
- It computes SHA-256 for source and bundled files and fails on copy hash mismatch.
- `-Force` can remove an existing bundle directory under `OutputRoot`; `-Compress -Force` can remove an existing zip path.
- `bundle_manifest.json` records absolute `source.path`, `bundled.path`, `bundle_dir`, `manifest_path`, `launch_dir`, and optional `zip_path`.

Good controls:

- Hash verification after copy is useful.
- Recursive delete of an existing bundle directory is protected by `Remove-DirectorySafe`, which checks the target starts with the output root.

Risks/gaps:

- No redaction-status gate before copying raw response/log/full artifacts.
- No secret/PII scan before bundle/zip creation.
- Absolute paths can leak local usernames, directory layouts, run IDs, or source/customer/project names.
- `ZipPath` is resolved independently; when `-Force` is used, the script removes an existing zip path without the same safe-root check used for bundle directories.
- Bundling raw `*_full.*`, logs, and snippets could create a portable secret-bearing archive.

Required fail-closed requirements:

- Refuse to package artifacts whose manifest has `redaction.status` of `failed`/`unknown` or file `redaction_status` of `raw`/`unknown`, unless a specific debug override is present and still local-only.
- Treat `raw_responses`, `logs`, HAR, screenshots, DOM, PDFs, full JSON, NDJSON, and body snippets as secret-bearing by default.
- Add a pre-bundle scanner for common secret/PII patterns and token-bearing URLs; fail closed on hits or emit only hashes/counts.
- Minimize manifest paths to repo-relative paths where possible; avoid absolute user/home paths in portable bundles.
- Constrain zip output deletion to the output root or require a separate explicit destructive-overwrite approval.

### 4. Metrics and dashboards are useful but not compliance reports

Observed in `scripts/extract_run_metrics.ps1`:

- Computes success/retry rates, throughput proxies, p95 latency when samples exist, and latency unavailable reasons.
- Copies launch metadata including fields such as command, binary path, script path/hash, config hash, working directory, and launch root.
- Emits `run_metrics.json` and `run_metrics.md` by default into the launch root.
- Does not inject a runtime `now` timestamp into output payloads, which helps determinism.

Observed in `scripts/build_domain_dashboard.ps1`:

- Produces per-domain JSON/CSV with attempts, success/failure/unresolved counts, status distribution, and success rate.
- Has `-DryRun` and writes only after dry-run check.
- Parses domains from URL host and rolls up to root domain.

Risks/gaps:

- Metrics and dashboards can reveal source domains, private hostnames, internal paths, launch/root paths, and operational failure patterns.
- Launch metadata/command fields may leak arguments if a prior launcher included secrets or credentials in command lines.
- These outputs are observability artifacts, not legal basis, DPIA, DSAR, retention purge, or compliance approval evidence.

Required Phase 7 handling:

- Label metrics as local operational summaries / throughput proxies only.
- Redact or hash command-line arguments and absolute paths before portable bundle inclusion.
- Do not include raw URLs in dashboards unless query/fragment stripped and target manifest policy permits it.
- Keep latency “unavailable” explicit when no samples exist; do not infer performance claims.

### 5. Retention metadata exists; retention enforcement does not

Observed:

- The artifact manifest schema requires `retention.retention_days`.
- Phase 2 manifests use `retention_days=7` and `delete_after_utc`.
- Phase 4/5 manifests use `retention_days=30` and `delete_after_utc`.
- I did not find or run any Phase 7 destructive purge/delete implementation.

Interpretation:

- This is acceptable for Phase 7’s forbidden-actions boundary because destructive retention purge is out of scope.
- It means Phase 7 must not claim retention enforcement, deletion compliance, DSAR deletion, GDPR/CCPA lifecycle automation, or destructive purge support.

Required destructive-operation guards for any later purge work:

- Human-gated and out of Phase 7 scope.
- Dry-run first with exact file list and manifest hash checks.
- Safe-root checks with canonical path containment.
- Refuse symlinks/path traversal and paths outside approved artifact roots.
- Require immutable input manifest, retention policy version, approval reference, and post-delete audit record.
- Never delete based solely on stale `delete_after_utc` text in an unvalidated artifact.

### 6. Earlier artifact evidence is useful but has limits

Phase 2 local/mock artifacts:

- `artifact_manifest.json` has required top-level fields, `redaction.status=passed`, `retention_days=7`, and `replay.safe_to_replay=false` / `requires_approval=true`.
- The live-policy-preflight proof has `network_scope=live` but `attempts=0`, `executed=0`, and gate text says no network requests executed.
- The local GraphQL response redacted body does not match common secret-token keywords in the performed static check.

Phase 4 local planner artifact:

- Contains strong non-claims: no credentialed sessions, no live browser readiness, no live scraping, no production fallback readiness, no screenshots/HAR/DOM capture, and no Windows support.
- `redaction.notes` says planner artifacts contain route metadata only, no response bodies, DOM, screenshots, HAR, or cookies.
- Gap: it declares `schema_version=tallow.artifact_manifest.v1` but is missing required `generated_at_utc` by the schema’s required-key set.
- Gap: it marks `safe_to_replay=true`. For Phase 7 bundling/replay semantics, this should be interpreted narrowly as “safe to replay local/non-live planner fixture,” not authorization for network replay.

Phase 5 local/mock extraction artifacts:

- `request.method=LOCAL_MOCK`, `response.body_capture=none`, headers redacted, `redaction.status=not_required` with no PII expected, and `retention_days=30`.
- `replay.safe_to_replay=true` is acceptable only because the manifest says local/mock fixture only with no live network or external dataset.

### 7. Shared blocker/matrix status requires non-claims

From `docs/mega/tallow-1000x-blocker-register.md` and `docs/mega/tallow-1000x-capability-matrix.md`:

- BLK-015 remains Phase 9/open for production legal metadata, credential vault, redaction, retention purge, PII scanning, approval workflows, and production compliance reports.
- Failure replay is classified as partial: tool exists and supports dry-run, but live external replay is default unless `-DryRun` is set.
- Observability metrics/dashboards are partial: scripts/docs exist, but correlation IDs, structured logs, browser pool metrics, domain SLOs, and automated alerts remain future work.

Phase 7 must not close BLK-015 or imply production compliance/legal approval.

## Commands and outputs

### 1. Scoped inventory / assigned report existence

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
print('cwd', Path.cwd())
print('root_exists', root.exists())
print('assigned_report_exists', (root/'docs/mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md').exists())
paths=[
 'docs/mega/phase7-artifacts-replay-observability-10agent/README.md',
 'scripts/replay_failed_requests.ps1',
 'scripts/package_artifact_bundle.ps1',
 'scripts/extract_run_metrics.ps1',
 'scripts/build_domain_dashboard.ps1',
 'docs/operations/failure-replay.md',
 'docs/operations/run-metrics.md',
 'docs/operations/domain-dashboard.md',
 'docs/architecture/artifact-bundle.md',
 'docs/architecture/launch-report-schema.md',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json',
 'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 'artifacts/phase5/extraction_rows/artifact_manifest.json',
]
for rel in paths:
    p=root/rel
    print(f'{rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else "NA"}')
PY
```

Output:

```text
cwd /mnt/Personal/Nixe
root_exists True
assigned_report_exists False
docs/mega/phase7-artifacts-replay-observability-10agent/README.md: exists=True size=3275
scripts/replay_failed_requests.ps1: exists=True size=22735
scripts/package_artifact_bundle.ps1: exists=True size=10705
scripts/extract_run_metrics.ps1: exists=True size=32391
scripts/build_domain_dashboard.ps1: exists=True size=15408
docs/operations/failure-replay.md: exists=True size=3225
docs/operations/run-metrics.md: exists=True size=2707
docs/operations/domain-dashboard.md: exists=True size=2530
docs/architecture/artifact-bundle.md: exists=True size=5132
docs/architecture/launch-report-schema.md: exists=True size=7387
docs/mega/tallow-1000x-blocker-register.md: exists=True size=18839
docs/mega/tallow-1000x-capability-matrix.md: exists=True size=23022
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: exists=True size=4127
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json: exists=True size=5251
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json: exists=True size=2588
artifacts/phase5/extraction_rows/artifact_manifest.json: exists=True size=2634
```

### 2. Tool availability and static keyword scan

Command:

```bash
command -v pwsh || command -v powershell || true
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=['scripts/replay_failed_requests.ps1','scripts/package_artifact_bundle.ps1','scripts/extract_run_metrics.ps1','scripts/build_domain_dashboard.ps1']
terms=['DryRun','Invoke-WebRequest','Remove-Item','Force','Authorization','Cookie','Bearer','token','secret','password','redact','retention','BodySnippet','response_headers','request_body','headers','Compress-Archive','Set-Content','Export-Csv']
for rel in files:
    text=(root/rel).read_text(errors='replace')
    print(f'## {rel}')
    for term in terms:
        count=text.lower().count(term.lower())
        if count:
            print(f'{term}: {count}')
PY
```

Output:

```text
## scripts/replay_failed_requests.ps1
DryRun: 3
Invoke-WebRequest: 1
Force: 1
BodySnippet: 11
response_headers: 1
request_body: 6
headers: 56
Set-Content: 1
## scripts/package_artifact_bundle.ps1
Remove-Item: 2
Force: 10
Compress-Archive: 1
Set-Content: 2
## scripts/extract_run_metrics.ps1
Force: 1
Set-Content: 2
## scripts/build_domain_dashboard.ps1
DryRun: 2
Force: 1
Set-Content: 1
Export-Csv: 1
```

Interpretation: no `pwsh`/`powershell` path was printed, so I did not run PowerShell scripts on this Linux host. The keyword scan highlights the replay, force/delete, body snippet/header, compression, and file-write surfaces that need fail-closed handling.

### 3. Selected artifact redaction/safety readback

Command:

```bash
python3 - <<'PY'
import json, hashlib, re
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks=[
 ('phase2_manifest','artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json'),
 ('phase2_report','artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json'),
 ('phase2_request_graphql','artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json'),
 ('phase2_body_graphql','artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt'),
 ('phase4_manifest','artifacts/phase4/browser-fallback-service-local/artifact_manifest.json'),
 ('phase5_manifest','artifacts/phase5/extraction_rows/artifact_manifest.json'),
]
secret_re=re.compile(r'(?i)(authorization|cookie|bearer|api[_-]?key|password|secret|token|set-cookie)')
for label, rel in checks:
    p=root/rel
    data=p.read_bytes()
    text=data.decode('utf-8', errors='replace')
    print(f'== {label} ==')
    print(f'path={rel}')
    print(f'bytes={len(data)} sha256={hashlib.sha256(data).hexdigest()}')
    print(f'secret_keyword_match={bool(secret_re.search(text))}')
    if rel.endswith('.json'):
        obj=json.loads(text)
        if label=='phase2_manifest':
            print(f"schema={obj.get('schema_version')} files={len(obj.get('files', []))}")
            print(f"redaction={obj.get('redaction')}")
        elif label=='phase2_report':
            print(f"schema={obj.get('schema_version')} passed={obj.get('passed')} summary={obj.get('summary')}")
            print(f"plan={obj.get('plan',{}).get('path')} source_manifest_sha={obj.get('plan',{}).get('source_manifest',{}).get('sha256')}")
        elif label=='phase4_manifest':
            print(f"schema={obj.get('schema_version')} phase={obj.get('phase')} live_launch={obj.get('runtime',{}).get('live_browser_launch')} network_io={obj.get('runtime',{}).get('network_io')}")
            print(f"capture={obj.get('artifact_policy',{}).get('capture')} secrets={obj.get('secrets')} non_claims={obj.get('non_claims')}")
        elif label=='phase5_manifest':
            print(f"schema={obj.get('schema_version')} method={obj.get('request',{}).get('method')} url={obj.get('request',{}).get('url')}")
            print(f"response={obj.get('response')} redaction={obj.get('redaction')} retention={obj.get('retention')}")
PY
```

Output:

```text
== phase2_manifest ==
path=artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json
bytes=4127 sha256=4c21d740fdf5b1cdcab4d7db1ffbb7a25de033d854affcf4d412ef7d0fd2c234
secret_keyword_match=False
schema=tallow.artifact_manifest.v1 files=12
redaction={'notes': 'raw request bodies are not embedded in execution_report.json', 'pii_policy': 'runner_local_mock_redacted', 'status': 'passed'}
== phase2_report ==
path=artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json
bytes=5251 sha256=e42cb16d298d234a6c7d54bfcc54d8aff80669610a0ea826372eb8d69bd77a66
secret_keyword_match=False
schema=tallow.request_plan_run_report.v1 passed=True summary={'attempts': 4, 'blocked': 0, 'duration_ms': 14, 'executed': 3, 'failed': 0, 'planned': 3, 'succeeded': 3, 'unsupported': 0}
plan=artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json source_manifest_sha=8322109f24b75cecc89d8660c36dcd14a0d76f440156258b99fc6e4098f85991
== phase2_request_graphql ==
path=artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/request.redacted.json
bytes=983 sha256=c796adb77ec937d42f088a8dcc55b51853f27b7577ab19548835abf92c904f60
secret_keyword_match=False
== phase2_body_graphql ==
path=artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/requests/0001-local_graphql/response.body.redacted.txt
bytes=183 sha256=7fb419350dd8792629b9eddc95aff782b217813fa9dbff2d1169173eebfe40b6
secret_keyword_match=False
== phase4_manifest ==
path=artifacts/phase4/browser-fallback-service-local/artifact_manifest.json
bytes=2588 sha256=e0bf850e3b7e9a7887c6ab304e98cb2531e741411475dbc8c5d31f64a0553d87
secret_keyword_match=True
schema=tallow.artifact_manifest.v1 phase=None live_launch=None network_io=None
capture=None secrets=None non_claims=None
== phase5_manifest ==
path=artifacts/phase5/extraction_rows/artifact_manifest.json
bytes=2634 sha256=5d6e4303a77b941c238fb0843e80a523987b7adabd1a11595b2ea78082c7ab99
secret_keyword_match=False
schema=tallow.artifact_manifest.v1 method=LOCAL_MOCK url=https://mock.local/products/granola
response={'body_capture': 'none', 'error_kind': 'none', 'headers_redacted': True, 'status': 0} redaction={'notes': 'Local/mock fixture rows contain normalized fields only; raw HTML is not persisted in artifacts.', 'pii_policy': 'no_pii_expected', 'status': 'not_required'} retention={'delete_after_utc': '2026-07-13T03:31:40.835760+00:00', 'retention_days': 30}
```

Interpretation: the Phase 4 `secret_keyword_match=True` is caused by the manifest’s non-claim wording (`credentialed_sessions`, cookies in notes), not an observed literal credential. It still demonstrates why Phase 7 should use context-aware redaction checks, not only keyword matches.

### 4. Required-key check against selected artifact manifests

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
required={'schema_version','artifact_id','launch_id','run_id','generated_at_utc','files','redaction','retention','replay'}
for rel in [
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json',
 'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 'artifacts/phase5/extraction_rows/artifact_manifest.json',
 'artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json',
 'artifacts/phase6/blocked-proof/artifact_manifest.json',
 'artifacts/phase6/resume-proof/artifact_manifest.json',
 'artifacts/phase6/dlq-proof/artifact_manifest.json',
]:
    p=root/rel
    if not p.exists():
        print(f'{rel}: missing')
        continue
    data=json.loads(p.read_text())
    missing=sorted(required-set(data))
    print(f'{rel}: schema={data.get("schema_version")} missing_required={missing} files={len(data.get("files", [])) if isinstance(data.get("files"), list) else "NA"} retention={data.get("retention")} replay={data.get("replay")}')
PY
```

Output:

```text
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=12 retention={'delete_after_utc': '2026-06-19T21:44:05Z', 'retention_days': 7} replay={'replay_reason': 'phase2 local/mock runner artifacts require request-level review before replay', 'requires_approval': True, 'safe_to_replay': False}
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=3 retention={'delete_after_utc': '2026-06-19T21:44:35Z', 'retention_days': 7} replay={'replay_reason': 'phase2 local/mock runner artifacts require request-level review before replay', 'requires_approval': True, 'safe_to_replay': False}
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=['generated_at_utc'] files=5 retention={'delete_after_utc': '2026-07-13T00:00:00Z', 'retention_days': 30} replay={'replay_reason': 'Local/non-live planner fixture only; no network or browser process.', 'requires_approval': False, 'safe_to_replay': True}
artifacts/phase5/extraction_rows/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=4 retention={'delete_after_utc': '2026-07-13T03:31:40.835760+00:00', 'retention_days': 30} replay={'replay_reason': 'Local/mock fixture only; no live network or external dataset.', 'requires_approval': False, 'safe_to_replay': True}
artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=12 retention={'retention_days': 7} replay={'replay_reason': 'local/mock proof; no live replay by default', 'requires_approval': True, 'safe_to_replay': False}
artifacts/phase6/blocked-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=6 retention={'retention_days': 7} replay={'replay_reason': 'local/mock proof; no live replay by default', 'requires_approval': True, 'safe_to_replay': False}
artifacts/phase6/resume-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=10 retention={'retention_days': 7} replay={'replay_reason': 'local/mock proof; no live replay by default', 'requires_approval': True, 'safe_to_replay': False}
artifacts/phase6/dlq-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 missing_required=[] files=8 retention={'retention_days': 7} replay={'replay_reason': 'local/mock proof; no live replay by default', 'requires_approval': True, 'safe_to_replay': False}
```

### 5. Focused git status

Command:

```bash
git status --short -- docs/mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md docs/mega/phase7-artifacts-replay-observability-10agent scripts/replay_failed_requests.ps1 scripts/package_artifact_bundle.ps1 scripts/extract_run_metrics.ps1 scripts/build_domain_dashboard.ps1 docs/operations/failure-replay.md docs/operations/run-metrics.md docs/operations/domain-dashboard.md docs/architecture/artifact-bundle.md docs/architecture/launch-report-schema.md schemas/tallow/artifact-manifest.schema.json artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json artifacts/phase4/browser-fallback-service-local/artifact_manifest.json artifacts/phase5/extraction_rows/artifact_manifest.json
```

Output before writing this report:

```text
?? docs/architecture/artifact-bundle.md
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase7-artifacts-replay-observability-10agent/README.md
?? docs/mega/phase7-artifacts-replay-observability-10agent/preflight-git-status-short.txt
?? docs/operations/domain-dashboard.md
?? docs/operations/failure-replay.md
?? docs/operations/run-metrics.md
?? schemas/tallow/artifact-manifest.schema.json
?? scripts/build_domain_dashboard.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/replay_failed_requests.ps1
```

## Recommended Phase 7 proof checks

These are recommended for the serial integrator/final QA when writes to Phase 7 artifacts are allowed. They should be run locally only, with no live replay/scraping.

1. **PowerShell availability or Linux-native alternative**

   ```bash
   command -v pwsh || command -v powershell || { echo 'PowerShell missing; use Linux-native proof or install pwsh explicitly'; exit 1; }
   ```

2. **Artifact manifest schema/required-key/hash check**

   - Parse every included `artifact_manifest.json`.
   - Require top-level keys: `schema_version`, `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`, `files`, `redaction`, `retention`, `replay`.
   - Verify every `files[]` path exists and SHA-256/size matches.
   - Fail closed on `redaction.status in {failed, unknown}` or file `redaction_status in {raw, unknown}` unless a local-only debug override is explicitly approved.

3. **Replay candidate check, dry-run only**

   ```powershell
   ./scripts/replay_failed_requests.ps1 -InputPath <local_fixture_or_launch_dir> -DryRun -ReportPath <phase7_proof>/failure_replay_report.dry_run.json
   ```

   Expected: no network calls; candidates counted; report marks `dry_run=true`; no response headers/body snippets from live I/O.

4. **Reject live replay by default**

   - Add or verify a negative test where omitting `-DryRun` fails unless an explicit human-gated live flag is supplied.
   - Reject external hosts unless an approved policy manifest and explicit live phase are present.

5. **Bundle safety preflight before packaging**

   - Scan candidate bundle files for sensitive header names, cookie/token patterns, private keys, OAuth fragments, query-string tokens, emails/phones where not expected, and unredacted raw body markers.
   - Refuse screenshots/HAR/DOM/PDF/raw full responses unless policy explicitly allows and redaction passed.

6. **Package bundle only from redacted/local artifacts**

   ```powershell
   ./scripts/package_artifact_bundle.ps1 -LaunchDir <local_redacted_launch_dir> -OutputRoot artifacts/phase7/artifact_bundles -BundleName <local_proof_name>
   ```

   Expected: hash-verified copy; manifest present; no absolute path leakage if path-minimization has been implemented.

7. **Metrics/dashboard local proof**

   ```powershell
   ./scripts/extract_run_metrics.ps1 -LaunchPath <local_launch_dir> -OutputJsonPath <phase7_proof>/run_metrics.json -OutputMarkdownPath <phase7_proof>/run_metrics.md
   ./scripts/build_domain_dashboard.ps1 -LaunchPath <local_launch_dir> -OutputDirectory <phase7_proof>/dashboards -DryRun
   ./scripts/build_domain_dashboard.ps1 -LaunchPath <local_launch_dir> -OutputDirectory <phase7_proof>/dashboards
   ```

   Expected: local-only summaries; no raw URL query/fragment leakage; latency unavailable when no samples exist; no performance/benchmark claim.

8. **Non-claim/status gate**

   Verify final reports say:

   - no live replay executed;
   - no live external scraping/crawling;
   - no credentials/vault/secrets;
   - no retention purge/delete;
   - no production legal/compliance approval;
   - no production incident automation;
   - no benchmark/uplift claim;
   - no deploy/release;
   - no Windows support.

## Required non-claims for Phase 7 output

Phase 7 output must explicitly not claim:

- production compliance/legal approval;
- GDPR/CCPA/SOC2/HIPAA/PCI compliance;
- retention purge/deletion enforcement;
- DSAR/delete automation;
- live replay safety or incident automation;
- live external scraping/crawling readiness;
- credential/vault/session handling;
- browser screenshot/HAR/DOM/PDF capture safety;
- benchmark/performance superiority;
- deploy/release readiness;
- Windows support.

## Issues to block or track

| Severity | Area | Issue | Recommendation |
|---|---|---|---|
| High | Replay | `replay_failed_requests.ps1` performs live replay by default without `-DryRun`. | Make Phase 7 proof dry-run/local-only by default; require explicit human-gated live flag and manifest `safe_to_replay=true` for any later live mode. |
| High | Replay privacy | Replay report persists response headers, body snippets, URLs, and errors. | Strip/redact headers, query/fragment, body snippets, and exception text; store hashes/counts unless redaction passed. |
| High | Bundling | Bundle script copies raw response/full/log artifacts without redaction gate. | Require manifest/redaction validation and secret scanning before copy/zip. |
| Medium | Destructive overwrite | `package_artifact_bundle.ps1 -Force` deletes existing bundle dirs under output root and existing zip path. | Keep no purge claim; constrain zip deletion to safe root or require explicit overwrite approval. |
| Medium | Schema drift | Phase 4 manifest claims `tallow.artifact_manifest.v1` but misses required `generated_at_utc`. | Add manifest validation gate before Phase 7 packaging/metrics/replay reports. |
| Medium | Observability privacy | Metrics/dashboard outputs can expose domains, private hosts, commands, and absolute paths. | Minimize paths, strip command args, avoid raw URLs, and label metrics as local operational summaries. |
| Medium | Retention | Retention fields exist, but no enforcement/purge proof. | Do not claim retention enforcement; keep destructive purge out of Phase 7. |
| Medium | Platform | Phase 7 scripts are PowerShell-only and no PowerShell is installed on this Linux host. | Provide Linux-native proof path or install/run `pwsh` explicitly in final QA; do not claim Linux-runnable proof until exercised. |

## Final report-only statement

This Agent 05 pass wrote only this assigned report file. It performed local read-only/static checks plus command outputs shown above. It did not run replay scripts, did not scrape/crawl, did not access secrets/vaults/credentials, did not delete/purge/overwrite artifacts, did not deploy or call paid APIs, and did not make production compliance/legal policy decisions.
