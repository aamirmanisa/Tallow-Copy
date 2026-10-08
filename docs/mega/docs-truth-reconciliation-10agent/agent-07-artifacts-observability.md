# Agent 07 — Artifacts / observability / reporting audit

Phase: `docs-truth-continuous` — docs truth reconciliation and aspirational-claim cleanup  
Role: `artifacts-observability-reporting-audit`  
Workspace: `/mnt/Personal/Nixe`  
Write scope used: this assigned report file only

## Scope guard

- I did **not** run live external scraping/crawling, live replay, deploy/publish/release, destructive purge/delete, paid API work, secrets/vault/credential work, or Windows support work.
- I did **not** edit shared source/docs. The only file created/modified by this audit is `docs/mega/docs-truth-reconciliation-10agent/agent-07-artifacts-observability.md`.
- I audited docs about artifact bundles/manifests, observability metrics/dashboards, benchmark outputs, replay, and status/reporting. I used only local read-only inspection plus safe Python probes over local docs/artifact manifests.

## Commands and exact outputs

### 1) Workspace and dirty-tree preflight

Command:

```bash
pwd && git status --short
```

Output began:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
 M .claude/settings.json
 M .claude/settings.local.json
 M .github/workflows/hackthecart-ci.yml
 M .github/workflows/release.yml
 M .gitignore
 D .playwright-mcp/page-2026-04-04T23-58-07-832Z.yml
 D .playwright-mcp/page-2026-04-05T17-31-10-670Z.yml
...
?? docs/mega/
?? docs/operations/
?? docs/architecture/
?? docs/benchmarks/
...
```

The tool truncated the very large status output, consistent with the phase README warning that the worktree is intentionally dirty. I treated this as a report-only dirty-tree guard and did not revert or normalize unrelated work.

### 2) Scope-term inventory over docs markdown

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe/docs')
terms=('artifact','manifest','observability','dashboard','benchmark','replay','status report','readiness report','reporting')
matches=[]
for p in sorted(root.rglob('*.md')):
    if 'docs-truth-reconciliation-10agent' in str(p):
        continue
    txt=p.read_text(errors='ignore').lower()
    hits=[t for t in terms if t in txt]
    if hits:
        matches.append((str(p.relative_to(root)), ','.join(hits)))
print(f'markdown_files_with_scope_terms={len(matches)}')
for rel,hits in matches[:80]:
    print(f'{rel}: {hits}')
PY
```

Output:

```text
markdown_files_with_scope_terms=279
MEGA_SCRAPER_ENGINE_RESEARCH.md: artifact,observability,dashboard
TALLOW-330-TOOLS.md: artifact,dashboard,benchmark,replay,reporting
TALLOW-CAPABILITIES.md: manifest,benchmark,replay,reporting
TALLOW_FULL_FEATURES_REPORT.md: artifact,manifest,observability,dashboard
architecture/artifact-bundle.md: artifact,manifest,observability,dashboard,benchmark,replay
architecture/full-json-schema.md: artifact
architecture/launch-report-schema.md: artifact,manifest,benchmark
architecture/ndjson-export.md: artifact
architecture/output-convention.md: artifact,manifest,benchmark
architecture/output-migration.md: artifact
architecture/parquet-export.md: artifact
architecture/tallow-copy-engine.md: manifest,benchmark
architecture/tallow-phase2-contracts.md: artifact,manifest,replay
benchmarks/benchmark-corpus.md: benchmark
benchmarks/benchmark-protocol.md: artifact,manifest,benchmark,reporting
benchmarks/competitor-references.md: benchmark
benchmarks/copy-benchmark-protocol.md: manifest,benchmark,reporting
benchmarks/monthly-report-2026-04.md: artifact,manifest,benchmark
benchmarks/monthly-report-template.md: artifact,manifest,dashboard,benchmark
benchmarks/no-regression-thresholds.md: artifact,benchmark
benchmarks/phase10-local-fixture-benchmark.md: artifact,manifest,benchmark
browser-specs.md: artifact,manifest,benchmark,replay
codex/cleanup-execution.md: artifact,dashboard
codex/cleanup-manifests/excluded-tracked-items.md: artifact,manifest
codex/cleanup-manifests/gitignore-validation.md: artifact
codex/cleanup-manifests/post-cleanup-checks.md: artifact,manifest
codex/cleanup-manifests/residual-risk.md: artifact
codex/cleanup-manifests/root-images.md: manifest,dashboard
codex/cleanup-manifests/root-probe-files.md: artifact,manifest
codex/cleanup-manifests/root-report-data.md: artifact,manifest,benchmark
codex/cleanup-manifests/root-tmp-files.md: manifest
codex/cleanup-manifests/target-layout.md: artifact,benchmark
codex/full-workspace-optimization-phase1-2026-05-10.md: artifact,manifest
codex/full-workspace-optimization-phase2-2026-05-10.md: artifact,manifest
codex/full-workspace-optimization-phase4-2026-05-10.md: artifact,manifest
codex/future-checklists.md: artifact,benchmark
codex/known-intentional-dirty-areas.md: artifact,manifest
codex/maintenance-cadence.md: artifact,manifest
codex/maintenance-commands.md: artifact,manifest
codex/next-full-checklist.md: artifact,manifest
codex/next-full-work/cargo-lock-scope.md: manifest
codex/next-full-work/hackthecart-override-gaps.md: artifact
codex/next-full-work/maintenance-cadence.md: artifact,manifest
codex/next-full-work/package-bootstrap-audit.md: manifest
codex/next-full-work/playwright-mcp-inventory.md: artifact
codex/next-full-work/root-artifact-classification.md: artifact,dashboard
codex/next-full-work/root-dirty-audit.md: artifact,manifest
codex/next-full-work/subproject-override-gaps.md: artifact,manifest,benchmark
codex/next-task-checklist.md: artifact
codex/noise-inventory.md: artifact,manifest
codex/playwright-mcp-policy.md: artifact
codex/review-checklists.md: artifact,benchmark
codex/root-artifact-manifest.md: artifact,manifest
codex/root-artifact-policy.md: artifact,dashboard
codex/smbdealhunter-scraper-spec.md: artifact
codex/workspace-optimization.md: artifact
compiler_parser_perf.md: artifact,benchmark
mega/MEGA_EXECUTION_BOARD.md: manifest,dashboard,benchmark,replay,reporting
mega/m1-m5-release-plan.md: artifact,manifest,observability,dashboard,benchmark
mega/phase-autopilot-runbook.md: artifact,manifest,observability,dashboard,benchmark,replay,reporting
mega/phase0-agent-reports/agent-01-compiler-runtime-truth.md: manifest,benchmark
mega/phase0-agent-reports/agent-02-stdlib-truth.md: manifest
mega/phase0-agent-reports/agent-03-browser-truth.md: observability,benchmark
mega/phase0-agent-reports/agent-04-scraper-ops-truth.md: artifact,manifest,dashboard,benchmark,replay
mega/phase0-agent-reports/agent-06-doctor-toolchain-report.md: artifact
mega/phase0-agent-reports/agent-07-smoke-ladder-report.md: artifact
mega/phase0-agent-reports/agent-08-capability-status-schema.md: artifact
mega/phase0-agent-reports/agent-09-execution-log-report.md: artifact
mega/phase0-agent-reports/agent-10-integration-report.md: artifact,manifest,benchmark,replay
mega/phase0-agent-reports/agent-11-final-qa-report.md: manifest,benchmark
mega/phase1-finalization-10agent/README.md: artifact
mega/phase1-finalization-10agent/agent-01-full-smoke-rerun.md: artifact
mega/phase1-finalization-10agent/agent-02-doctor-report-integrity.md: artifact
mega/phase1-finalization-10agent/agent-03-smoke-ladder-safety.md: artifact
mega/phase1-finalization-10agent/agent-04-blocker-register-consistency.md: artifact,benchmark
mega/phase1-finalization-10agent/agent-05-operator-docs-consistency.md: artifact
mega/phase1-finalization-10agent/agent-06-browser-discovery-live-safety.md: artifact
mega/phase1-finalization-10agent/agent-07-targeted-regression-evidence.md: artifact
mega/phase1-finalization-10agent/agent-08-report-json-and-artifacts.md: artifact
mega/phase1-finalization-10agent/agent-10-final-qa-gate.md: artifact,benchmark
```

### 3) Accepted artifact/benchmark evidence spot-check

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json',
 'artifacts/phase7/local-artifacts-replay-observability/run_metrics.json',
 'artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json',
 'artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json',
 'artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json',
 'artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json',
 'artifacts/phase10/local-fixture-comparison/artifact_manifest.json',
]
for rel in paths:
    p=root/rel
    print(f'{rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else "NA"}')
    if p.exists():
        doc=json.loads(p.read_text())
        print(f'  schema={doc.get("schema_version")} artifact_id={doc.get("artifact_id")} files={len(doc.get("files", []))}')
        for key in ('summary','counts','non_claims','replay','retention','redaction'):
            if key in doc:
                val=doc[key]
                if isinstance(val, dict):
                    print(f'  {key}=' + json.dumps(val, sort_keys=True))
                else:
                    print(f'  {key}={val!r}')
PY
```

Output:

```text
artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json: exists=True size=2980
  schema=tallow.artifact_manifest.v1 artifact_id=phase7-local-artifacts-replay-observability files=7
  replay={"replay_reason": "Phase 7 proof defaults to dry-run replay; live replay remains human-gated.", "requires_approval": true, "safe_to_replay": false}
  retention={"delete_after_utc": "2026-06-20T08:10:25Z", "retention_days": 7}
  redaction={"notes": "Phase 7 proof manifests only local/redacted reports and bundle manifests.", "pii_policy": "phase7_local_no_pii_expected_redacted_artifacts", "status": "passed"}
artifacts/phase7/local-artifacts-replay-observability/run_metrics.json: exists=True size=1066
  schema=tallow.run_metrics.v1 artifact_id=None files=0
  summary={"attempts": 4, "blocked": 0, "executed": 3, "failed": 0, "graphql_requests": 1, "planned": 3, "retry_attempts": 1, "succeeded": 3, "unsupported": 0}
  non_claims={"no_external_scraping_performed": true, "no_live_replay_performed": true, "not_a_benchmark_or_production_slo": true}
artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json: exists=True size=1160
  schema=tallow.domain_dashboard.v1 artifact_id=None files=0
  non_claims={"no_external_scraping_performed": true, "no_live_replay_performed": true, "not_a_production_dashboard": true}
artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json: exists=True size=785
  schema=tallow.failure_replay.v1 artifact_id=None files=0
  counts={"candidates_total": 0, "refused": 0, "replay_attempted": 0, "replay_resolved": 0, "replay_still_retryable": 0, "replay_success_status": 0, "replay_transport_error": 0}
  non_claims={"no_live_replay_performed": true, "no_network_io_performed": true, "not_production_incident_automation": true}
artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json: exists=True size=3491
  schema=tallow.artifact_manifest.v1 artifact_id=phase10-tallow-local-phase10-local-tallow files=7
  non_claims={"no_firecrawl_hosted_api": true, "no_firecrawl_service_startup": true, "no_live_external_scraping": true, "no_paid_api": true, "no_performance_claim": true, "no_production_readiness_claim": true, "no_real_secrets": true, "no_windows_support_claim": true}
  replay={"replay_reason": "Phase 10 proof is a local/offline fixture; live replay or benchmarking remains human-gated.", "requires_approval": true, "safe_to_replay": false}
  retention={"destructive_action_performed": false, "retention_days": 7}
  redaction={"notes": "Synthetic local fixture artifacts contain no secrets or personal data.", "pii_policy": "phase10_local_fixture_no_pii_expected", "status": "passed"}
artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json: exists=True size=3533
  schema=tallow.artifact_manifest.v1 artifact_id=phase10-firecrawl-mock-phase10-local-firecrawl-mock files=7
  non_claims={"no_firecrawl_hosted_api": true, "no_firecrawl_service_startup": true, "no_live_external_scraping": true, "no_paid_api": true, "no_performance_claim": true, "no_production_readiness_claim": true, "no_real_secrets": true, "no_windows_support_claim": true}
  replay={"replay_reason": "Phase 10 proof is a local/offline fixture; live replay or benchmarking remains human-gated.", "requires_approval": true, "safe_to_replay": false}
  retention={"destructive_action_performed": false, "retention_days": 7}
  redaction={"notes": "Synthetic local fixture artifacts contain no secrets or personal data.", "pii_policy": "phase10_local_fixture_no_pii_expected", "status": "passed"}
artifacts/phase10/local-fixture-comparison/artifact_manifest.json: exists=True size=2373
  schema=tallow.artifact_manifest.v1 artifact_id=phase10-offline-firecrawl-comparison files=3
  non_claims={"no_firecrawl_hosted_api": true, "no_firecrawl_service_startup": true, "no_live_external_scraping": true, "no_live_firecrawl": true, "no_paid_api": true, "no_performance_claim": true, "no_production_readiness_claim": true, "no_provider_superiority_claim": true, "no_real_secrets": true, "no_windows_support_claim": true}
  replay={"replay_reason": "Live Firecrawl or Tallow benchmarking remains human-gated.", "requires_approval": true, "safe_to_replay": false}
  retention={"destructive_action_performed": false, "retention_days": 7}
  redaction={"notes": "Offline fixture comparison contains only synthetic benchmark rows.", "pii_policy": "phase10_local_fixture_no_pii_expected", "status": "passed"}
```

### 4) Manifest hash/size verification for accepted Phase 7/10 artifacts

Command:

```bash
python3 - <<'PY'
import json, hashlib
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifest_rels=[
 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json',
 'artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json',
 'artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json',
 'artifacts/phase10/local-fixture-comparison/artifact_manifest.json',
]
for rel in manifest_rels:
    m=json.loads((root/rel).read_text())
    failures=[]
    for f in m.get('files',[]):
        p=root/f.get('path','')
        if not p.exists():
            failures.append(f"missing:{f.get('path')}"); continue
        data=p.read_bytes()
        if f.get('size_bytes') != len(data):
            failures.append(f"size:{f.get('path')}")
        if f.get('sha256') != hashlib.sha256(data).hexdigest():
            failures.append(f"sha:{f.get('path')}")
    print(f"{rel}: files={len(m.get('files', []))} failures={failures}")
PY
```

Output:

```text
artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json: files=7 failures=[]
artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json: files=7 failures=[]
artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json: files=7 failures=[]
artifacts/phase10/local-fixture-comparison/artifact_manifest.json: files=3 failures=[]
```

### 5) Exact lines from high-risk status/reporting docs

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
items={
 'docs/tallow-scraper-full-task-list.md':[85,86,87,88,90,91,93,94,95,96,97,98,99,101,102,103,104,105,106,107],
 'docs/benchmarks/monthly-report-2026-04.md':[10,11,12,13,14,56,57,58,59,69,70,71,72,73],
 'docs/operations/alerting-thresholds.md':[1,2,3,84,85,86,87,88,89,90,91,92,93],
 'docs/operations/operator-checklist.md':[1,2,3,20,21,22,23,24,25,42,43,44,45,50,51,52,53,54,55,75],
 'docs/operations/incident-runbook.md':[1,2,3,15,16,17,18,19,20,24,25,26,27,28,29,30,112,113,114,115,116,117,118],
 'docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md':[53,54,55,362,363,364,374,375,376,380,381,382,383,457,499,500,507,508,521,522,523,551,552,553,558,559],
}
for rel, nums in items.items():
    lines=(root/rel).read_text(errors='replace').splitlines()
    print(f'FILE {rel}')
    for n in nums:
        if 1 <= n <= len(lines):
            print(f'{n}|{lines[n-1]}')
PY
```

Output:

```text
FILE docs/tallow-scraper-full-task-list.md
85|## 10. Storage, Artifacts, and Formats
86|- [x] TSK-1001 Standardize artifact bundle: manifest, raw responses, normalized rows, metrics, logs.
87|- [x] TSK-1002 Add stable JSON schema for `full.json`.
88|- [x] TSK-1003 Add newline-delimited JSON export for large runs.
90|- [x] TSK-1005 Add deterministic CSV column ordering.
91|- [x] TSK-1006 Add compression option for large artifact sets.
93|## 11. Observability and Operations
94|- [ ] TSK-1101 Add structured logs with correlation ID per request.
95|- [x] TSK-1102 Add run-level metrics: throughput, success rate, retry rate, and p95 latency.
96|- [x] TSK-1103 Add domain-level dashboards.
97|- [x] TSK-1104 Add alerting for success-rate drops and spike in block/challenge codes.
98|- [x] TSK-1105 Add failure replay tool from saved request metadata.
99|- [x] TSK-1106 Add incident runbook for block events and provider outages.
101|## 12. Benchmarking Against Competitors
102|- [x] TSK-1201 Create benchmark corpus with representative easy, medium, and hard targets.
103|- [x] TSK-1202 Define controlled benchmark protocol: same target windows, same output schema, same retry budget.
104|- [x] TSK-1203 Run Tallow baseline benchmarks and save raw benchmark artifacts.
105|- [x] TSK-1204 Record benchmark references for Bright Data, Zyte, Oxylabs, Firecrawl, and ScrapingBee using public docs and trial runs where permitted.
106|- [x] TSK-1205 Produce monthly benchmark report with trend lines.
107|- [x] TSK-1206 Gate releases on no-regression thresholds.
FILE docs/benchmarks/monthly-report-2026-04.md
10|## Executive Summary
11|- Overall status: `CALIBRATION`
12|- Primary finding: 500-connection parallel launch completed reliably (artifacts generated for all runs), but JSON/GraphQL success remained `0%`.
13|- Biggest improvement: Launcher stability and artifact completeness at scale (`10/10` runs complete with summary/csv/full artifacts).
14|- Biggest regression: No functional extraction gain (`targets_success_json` still `0/50`).
56|## Risks
57|1. `Functional risk`: sustained `0%` JSON success means benchmark currently validates launcher mechanics more than extraction capability.
58|2. `Benchmark quality risk`: all runs use a narrow 5-URL Apollo-focused set, so month-over-month signal may be biased and low-diversity.
59|3. `Metric coverage risk`: protocol KPIs like throughput/p95/rss are not yet emitted in current artifacts, blocking full gate evaluation.
69|## Evidence Links
70|- Latest launch report: `artifacts/scraper_runs/parallel10_20260427-223635/launch_report.json`
71|- Prior compared launch report: `artifacts/scraper_runs/parallel10_20260427-223532/launch_report.json`
72|- Latest sample summary: `artifacts/scraper_runs/parallel10_20260427-223635/run_01/tallow_max_scraper_graphql_json_parallel_summary.txt`
73|- Latest sample CSV: `artifacts/scraper_runs/parallel10_20260427-223635/run_01/tallow_max_scraper_graphql_json_parallel.csv`
FILE docs/operations/alerting-thresholds.md
1|# Alerting Thresholds
2|
3|`TSK-1104` alerting is implemented in `scripts/alert_success_drop.ps1`.
84|## Suggested Starting Values
85|
86|For tighter production gating:
87|
88|- `MinCurrentSuccessRatePct = 90.0`
89|- `MaxSuccessRateDropPctPoints = 1.0`
90|- `MaxBlockChallengeRatePct = 5.0`
91|- `MaxBlockChallengeSpikePctPoints = 1.5`
92|
93|Tune by target class and provider mix after collecting at least 2-4 weeks of baseline data.
FILE docs/operations/operator-checklist.md
1|# Operator Checklist
2|
3|Use this checklist for every scraper batch run. Check each box as completed.
20|## Pre-Run Checklist
21|- [ ] Confirm Linux/CachyOS Phase 1 runtime substrate is green before high-parallel scraper work:
22|  - `./target/debug/tallow doctor` passes.
23|  - `python3 scripts/phase1_smoke_ladder.py` passes, or the latest accepted report is attached.
24|  - Reports exist under `artifacts/doctor/` and `artifacts/phase1/`.
25|- [ ] Confirm binary is the validated Linux runtime (`/mnt/Personal/Nixe/target/debug/tallow`) unless a newer runtime was explicitly certified.
42|## Post-Run Validation
43|- [ ] `launch_report.json` exists and is valid JSON.
44|- [ ] In `launch_report.json`, each run has `has_exited=true`.
45|- [ ] In `launch_report.json`, each run has `summary_exists=true`, `csv_exists=true`, and `full_exists=true`.
50|- [ ] Every `*_summary.txt` contains at minimum: `targets_total`, `targets_success_json`, `targets_unresolved`, `validation_status`.
51|- [ ] Every `*.csv` has expected header:
52|  - `wave,url,status,body_len,is_json,is_graphql,auth_blocked,rate_limited,retryable,error_kind`
53|- [ ] Every `*_full.json` contains at minimum: `captured_at`, `target_urls`, `rows`.
54|- [ ] Aggregate outcome is recorded (total targets, success_json, unresolved, dominant status codes).
55|- [ ] Run notes include final decision: pass / needs rerun / escalate.
75|## Quick Verification Commands (PowerShell)
FILE docs/operations/incident-runbook.md
1|﻿# Incident Runbook (TSK-1106)
2|
3|This runbook defines operational response for scraper block events and provider outages.
15|| Severity | Definition | Typical triggers | Response target |
16||---|---|---|---|
17|| `SEV-1` | Complete production outage or severe data loss risk | `>=80%` unresolved across active batch, all providers failing, run pipeline halted | Triage start in 5 min, status updates every 15 min |
18|| `SEV-2` | Major degradation with limited partial success | `40-79%` unresolved, primary provider failing, retries ineffective | Triage start in 15 min, status updates every 30 min |
19|| `SEV-3` | Localized degradation or recoverable instability | `20-39%` unresolved, one domain or one provider class impacted | Triage start in 30 min, status updates every 60 min |
20|| `SEV-4` | Minor issue with low operational risk | `<20%` unresolved, isolated transient failures | Handle in normal ops cycle |
24|Trigger an incident when one or more detection rules fire for `>=10` minutes:
25|
26|- `status_403_rate >= 30%` on targets expected to return data.
27|- `status_429_rate >= 25%` with increasing retry counts.
28|- `targets_unresolved >= 40%` at batch aggregate.
29|- Provider error bursts (`connect timeout`, `TLS failure`, `proxy auth failure`) on `>=30%` of attempts.
30|- `launch_report.json` indicates missing artifacts in `>=20%` of runs.
112|## Recovery and Resume Criteria
113|
114|Resume full-scale launch only when all are true:
115|- incident severity is downgraded to `SEV-3` or lower,
116|- unresolved rate remains below `20%` for two consecutive checks,
117|- no repeated runtime/provider hard failures for 30 minutes,
118|- canary and partial scale runs satisfy artifact contract.
FILE docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md
53|- The browser system has real CDP architecture, page/element APIs, device emulation, stealth modules, browser pool concepts, robots/rate-limit logic, trace/visual tooling, and extraction modules.
54|- The scraper roadmap already names many production requirements: target manifests, retry budgets, output schemas, artifact bundles, replay, dashboards, benchmarks, and compliance reports.
55|- The system has a plausible moat if it combines Tallow language safety, Rust performance, browser control, schema-first extraction, and legal/compliance enforcement.
362|
363|- Every run emits manifest, metrics, logs, rows, invalid rows, and replay metadata.
364|- CSV/NDJSON schemas are stable.
374|1. Add structured logs with correlation IDs per run, target, request, and extraction row.
375|2. Add run-level metrics: throughput, success rate, retry rate, p50, p95, p99, cost per 1k successful pages, and error classes.
376|3. Add domain-level dashboards.
380|7. Add retry budget reports.
381|8. Add queue depth and worker saturation metrics.
382|9. Add scrape latency and extraction latency split.
383|10. Build monthly benchmark report template.
457|- Performance claims are backed by benchmark data.
499|1. Build benchmark corpus: easy, medium, hard, API, JS-heavy, blocked/challenge, no-op, incremental, and mixed targets.
500|2. Add controlled mock target suite for deterministic tests.
507|9. Compare success rate and operator incident time.
508|10. Produce release-readiness report.
521|- Claims are separated by workload class.
522|- Release is blocked until two consecutive benchmark cycles pass.
523|- `v1.0` is not tagged until runtime stability, extraction quality, compliance gates, and benchmark gates pass.
551|
552|- Schema validation, quarantine, replay, metrics, and artifacts are mandatory.
553|- Golden files and mock targets exist.
558|- Secrets are redacted.
559|- Metrics, alerts, dashboards, and incident runbooks exist.
```

## Findings

### Accepted/local evidence that docs should cite directly

1. **Phase 7 artifact/replay/observability evidence is real but local-only.**  
   Evidence paths:
   - `docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md`
   - `docs/mega/phase7-artifacts-replay-observability-10agent/final-independent-qa-report.md`
   - `artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json`
   - `artifacts/phase7/local-artifacts-replay-observability/run_metrics.json`
   - `artifacts/phase7/local-artifacts-replay-observability/domain_dashboard.json`
   - `artifacts/phase7/local-artifacts-replay-observability/failure_replay_report.json`

   The manifest and hash probe above found `files=7 failures=[]`. The artifacts explicitly carry non-claims for no live replay, no external scraping, no benchmark/production SLO claim, and no production dashboard/incident automation.

2. **Phase 10 benchmark evidence is real but local/offline fixture-only.**  
   Evidence paths:
   - `docs/benchmarks/benchmark-protocol.md`
   - `docs/benchmarks/phase10-local-fixture-benchmark.md`
   - `docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md`
   - `artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json`
   - `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json`
   - `artifacts/phase10/local-fixture-comparison/artifact_manifest.json`

   The local probe found all three Phase 10 manifests present and hash-clean (`files=7/7/3`, `failures=[]`). The manifests explicitly say no live external scraping, no paid/API/secrets, no Firecrawl service/API, no performance or provider-superiority claim, no production readiness, and no Windows support.

3. **`docs/operations/run-metrics.md`, `docs/operations/domain-dashboard.md`, `docs/operations/failure-replay.md`, and `docs/architecture/artifact-bundle.md` are already mostly truth-aligned.**  
   They cite Phase 7 local proof commands and carry explicit local/non-claim language. Keep these as authoritative operational docs for the accepted local proof, not as evidence for production/live readiness.

4. **`docs/benchmarks/monthly-report-2026-04.md` is truth-labeled as `CALIBRATION`.**  
   It correctly says launcher artifacts completed but JSON/GraphQL success was `0%`, protocol KPIs like throughput/p95/RSS were not emitted, and the narrow Apollo target set blocks full gate evaluation. It should remain calibration evidence only, not a benchmark win.

### Docs that should be reconciled or labeled

1. **`docs/tallow-scraper-full-task-list.md` over-completes artifact, observability, replay, and benchmark tasks.**  
   Lines 86-91 mark artifact bundle/schema/NDJSON/CSV/compression tasks `[x]`; lines 95-99 mark run metrics, domain dashboards, alerting, failure replay, and incident runbook `[x]`; lines 102-107 mark benchmark corpus/protocol/baseline/comparison/monthly report/no-regression gates `[x]`. These checkboxes need evidence-qualified labels such as:
   - `implemented for Phase 7 local proof / production partial` for artifact bundle, run metrics, domain dashboard, and dry-run replay;
   - `legacy PowerShell helper / production alerting not proven` for alert thresholds;
   - `runbook/template only; production incident automation not proven` for incident response;
   - `Phase 10 local/offline fixture protocol accepted / official live matrix deferred` for benchmark protocol and comparison;
   - `April 2026 calibration report only` for baseline/monthly benchmark artifacts.

2. **`docs/operations/alerting-thresholds.md` should not say only that alerting is implemented.**  
   Line 3 says `TSK-1104 alerting is implemented in scripts/alert_success_drop.ps1`. The doc should add a status banner: legacy/PowerShell/local metrics evaluator only; no accepted Linux-native Phase 7/10 alert artifact, no production alert routing, no SLO baseline, and no live incident automation. Lines 86-93 suggested production thresholds are fine as guidance, but should be labeled aspirational until 2-4 weeks of baseline data exists.

3. **`docs/operations/operator-checklist.md` reads like a universal production checklist but is mostly legacy fixed-wave artifact validation.**  
   It says “Use this checklist for every scraper batch run” and still validates `launch_report.json`, `summary/csv/full`, and PowerShell commands. It should be labeled as legacy fixed-wave / local operator checklist unless updated to require accepted `tallow.artifact_manifest.v1` manifests, Phase 7 bundle evidence, Phase 9 compliance gate evidence, and Phase 10 benchmark profile evidence where relevant.

4. **`docs/operations/incident-runbook.md` uses production incident language without a local/proven boundary.**  
   The runbook is valuable as an operational template, but lines 17-20, 24-30, and 114-118 imply production outage response and full-scale resume criteria. It should explicitly cite Phase 7 `failure_replay_report.json` non-claims (`not_production_incident_automation=true`) and state that live replay, provider failover, production status updates, and full-scale resume remain human-gated/unproven.

5. **`docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md` is a roadmap/aspirational plan and should be labeled as such near the top.**  
   It contains future/desired outcomes like “Every run emits manifest, metrics, logs, rows, invalid rows, and replay metadata,” “Metrics, alerts, dashboards, and incident runbooks exist,” benchmark matrix/release-readiness requirements, and production claims about performance evidence. These are valid plan targets, but without a top-level historical/roadmap label future agents may treat them as current capability. If kept, it should link to the capability matrix for current truth and to Phase 7/10 acceptance packets for what is actually accepted.

6. **`docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` should remain research/inventory, not capability truth.**  
   Lines 696-701 describe observability SLIs, heatmap dashboard data, and Prometheus export; lines 703-713 describe schema drift/canary/snapshot sampler features. These need source/test/artifact evidence or a clear research/aspirational label. Current accepted observability evidence is only Phase 7 local metrics/domain dashboard, not Prometheus/live dashboards.

7. **`docs/TALLOW_FULL_FEATURES_REPORT.md` should be classified as inventory/research unless each row is tied to accepted evidence.**  
   It describes browser sentinel integrations, observability families, orchestration, trace/recording, and frontend dashboards broadly. For this audit scope, those statements should cite specific accepted artifacts (Phase 3/4/7/10/11 as appropriate) or be labeled partial/aspirational. Do not use this report alone as proof of production observability, dashboard, replay, or benchmark readiness.

8. **`docs/architecture/launch-report-schema.md` is a canonical target, not proof all producers comply.**  
   It already says Phase 6 does not claim legacy PowerShell emits the full shape. Preserve that boundary and ensure downstream docs cite it as a migration target/contract, not observed production output.

## Recommended reconciliation map for later integration

| Doc/path | Current risk | Suggested truth label/action |
| --- | --- | --- |
| `docs/tallow-scraper-full-task-list.md` | `[x]` checkboxes imply production completion | Split accepted-local, legacy, partial, and deferred; cite Phase 7/10 artifacts and monthly calibration report |
| `docs/operations/alerting-thresholds.md` | “implemented” without accepted artifact scope | Add status banner: legacy/local evaluator; production alerting/SLO routing unproven |
| `docs/operations/operator-checklist.md` | “every scraper batch run” + legacy artifacts | Label legacy fixed-wave checklist or update to canonical manifests/gates |
| `docs/operations/incident-runbook.md` | Production outage/resume language | Label runbook template; live incident automation/replay/provider failover human-gated |
| `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md` | Roadmap lines can be read as current state | Add top-level `Status: roadmap/aspirational/historical`; link current capability matrix |
| `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` | Observability/Prometheus/dashboard claims lack accepted artifact evidence | Add research label or per-feature evidence tags |
| `docs/TALLOW_FULL_FEATURES_REPORT.md` | Broad dashboard/observability/runtime claims | Add inventory/research label; cite capability matrix for current truth |
| `docs/benchmarks/monthly-report-2026-04.md` | Could be misused as performance proof despite calibration label | Keep `CALIBRATION`; ensure task list/capability matrix refer to it only as calibration |

## Bottom line

The strongest accepted evidence for this audit area is **Phase 7 local artifact/replay/observability proof** and **Phase 10 local/offline benchmark protocol proof**. Both are hash-checkable and explicitly non-production. The main docs-truth risk is not missing evidence; it is broad status/task docs that mark artifacts, dashboards, replay, alerting, and benchmark gates as complete without preserving the accepted local/mock/offline boundary.
