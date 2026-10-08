# Phase 7 Agent 06 — Docs/Status Consistency Audit

Repo: `/mnt/Personal/Nixe`  
Phase: `phase7-artifacts-replay-observability`  
Audit timestamp: `2026-06-13T02:59:20-05:00`  
Mode: report-only; no shared source/docs edited.

## Scope and guardrails

Audited the requested docs/status surfaces for Phase 7 wording consistency:

- `docs/operations/failure-replay.md`
- `docs/operations/run-metrics.md`
- `docs/operations/domain-dashboard.md`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`
- `docs/mega/phase-autopilot-runbook.md`
- `docs/mega/phase7-artifacts-replay-observability-10agent/README.md`
- `.hermes/project-memory.md`
- `.hermes/phase-autopilot.yaml`

No live replay, live scraping/crawling, secret/vault access, destructive purge/delete, deploy/publish, paid API/benchmark, or Windows support work was run. I only wrote this assigned report file.

## Exact commands run and outputs

### 1. Repository/worktree boundary check

```bash
pwd
git status --short -- docs/operations/failure-replay.md docs/operations/run-metrics.md docs/operations/domain-dashboard.md docs/architecture/artifact-bundle.md docs/architecture/launch-report-schema.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/phase7-artifacts-replay-observability-10agent .hermes/project-memory.md .hermes/phase-autopilot.yaml
```

Output:

```text
/mnt/Personal/Nixe
?? .hermes/phase-autopilot.yaml
?? .hermes/project-memory.md
?? docs/architecture/artifact-bundle.md
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase7-artifacts-replay-observability-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/operations/domain-dashboard.md
?? docs/operations/failure-replay.md
?? docs/operations/run-metrics.md
```

Interpretation: the audited docs/status paths are already untracked/dirty in this worktree. This report does not normalize or revert unrelated state.

### 2. Requested doc/status hit scan

```bash
python3 - <<'PY'
from pathlib import Path
files = [
 'docs/operations/failure-replay.md',
 'docs/operations/run-metrics.md',
 'docs/operations/domain-dashboard.md',
 'docs/architecture/artifact-bundle.md',
 'docs/architecture/launch-report-schema.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-phase-execution-log.md',
 'docs/mega/tallow-1000x-docs-contract-map.md',
 'docs/mega/phase-autopilot-runbook.md',
 'docs/mega/phase7-artifacts-replay-observability-10agent/README.md',
 '.hermes/project-memory.md',
]
terms = ['Phase 7','phase7','artifact bundle','Artifact Bundle','failure replay','Failure replay','run metrics','Run Metrics','domain dashboard','Domain Dashboard','replay','observability','artifact_manifest','launch_report','Status:','accepted','Current handoff','Phase 6']
for f in files:
    p=Path(f)
    print(f'FILE {f} exists={p.exists()} lines={len(p.read_text(errors="replace").splitlines()) if p.exists() else "NA"} bytes={p.stat().st_size if p.exists() else "NA"}')
    if not p.exists():
        continue
    for i,line in enumerate(p.read_text(errors='replace').splitlines(),1):
        low=line.lower()
        if any(t.lower() in low for t in terms):
            print(f'  {i}: {line[:220]}')
PY
```

Key output was:

```text
FILE docs/operations/failure-replay.md exists=True lines=96 bytes=3225
  1: # Failure Replay Tool
  3: `TSK-1105` operator tool for replaying failed requests from saved run metadata.
  5: Script: `scripts/replay_failed_requests.ps1`
  9: 1. Reads run artifacts from a launch directory, run directory, `launch_report.json`, `*_full.json`, or `*.csv`.
  11: 3. Replays those requests with saved request metadata when available:
  16: 4. Writes `failure_replay_report.json` with per-request replay outcomes and aggregate counters.
  31: Dry-run candidate selection only (no network replay):
  55: - `DryRun`: build candidate list and report without replaying network calls.
FILE docs/operations/run-metrics.md exists=True lines=89 bytes=2707
  1: # Run Metrics Extraction
  18: - Launch directory path containing `launch_report.json`, or
  19: - Direct path to `launch_report.json`
FILE docs/operations/domain-dashboard.md exists=True lines=115 bytes=2530
  1: # Domain Dashboard
  23: - Launch directory containing `launch_report.json`, or
  24: - Direct path to `launch_report.json`
  86: - `launch_report_path`
FILE docs/architecture/artifact-bundle.md exists=True lines=151 bytes=5132
  1: # Artifact Bundle Specification
  3: Status: Canonical bundle packaging spec for `TSK-1001` and `TSK-1006`.
  7: `scripts/package_artifact_bundle.ps1` packages one launch directory into a portable artifact bundle that includes:
  9: - Manifest artifacts (`launch_report.json`, per-run `artifact_manifest.json`, plus generated `bundle_manifest.json`)
FILE docs/architecture/launch-report-schema.md exists=True lines=227 bytes=7387
  3: Status: Canonical launch report schema (`v1.0.0`).
  5: ## Phase 6 scheduler report relationship
  7: The fixed launcher schema in this document remains the canonical target for `launch_report.json`
  8: producer/consumer migration. Phase 6 does not claim that the legacy PowerShell launcher already emits
  11: The Linux/CachyOS Phase 6 scheduler proof emits separate queue-native contracts:
  15: - `tallow.artifact_manifest.v1` at `artifacts/phase6/*/artifact_manifest.json`
FILE docs/mega/tallow-1000x-capability-matrix.md exists=True lines=67 bytes=23022
  4: Status: Phase 0/1 report-only batch integrated baseline
  49: | Launch/report/artifact schemas | Manifests/schemas | Partial | `docs/architecture/launch-report-schema.md`; `docs/architecture/full-json-schema.md`; `docs/architecture/artifact-bundle.md`; `schemas/tallow/artifact-mani
  53: | Failure replay | Operations | Partial | `scripts/replay_failed_requests.ps1`; `docs/operations/failure-replay.md`; Agent 04 report | Replay tool exists and supports dry-run, but live external replay is default unless `
  54: | Observability metrics and dashboards | Observability | Partial | `scripts/extract_run_metrics.ps1`; `scripts/build_domain_dashboard.ps1`; `docs/operations/run-metrics.md`; `docs/operations/domain-dashboard.md`; `src/br
FILE docs/mega/tallow-1000x-blocker-register.md exists=True lines=94 bytes=18839
  4: Status: Phase 0/1 report-only batch integrated baseline
  20: Phase 3 browser contracts are accepted for the scoped contract/facade and fail-closed boundary. Acceptance packet: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-co
  24: Phase 4 browser fallback service is accepted for the scoped local/non-live planner boundary. Acceptance packet: `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md` and `docs/mega/phase4-browse
  28: Phase 5 extraction rows are accepted for the scoped local/mock schema-defined row path. Acceptance packet: `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`
FILE docs/mega/tallow-1000x-phase-execution-log.md exists=True lines=450 bytes=35301
  150:   - `agent-03-artifact-replay-contract.md`
  353:   - Generated Phase 3 artifacts under `artifacts/phase3/` including `browser_surface_manifest.json`, `browser_pipe_fallback_boundary_report.json`, `stdlib_surface_manifest.json`, `contract_validation_report.json`, and `a
  392:   - Generated `artifacts/phase4/browser-fallback-service-local/` including `decision-report.json`, `metrics.json`, `hash-checks.json`, `command-log.txt`, `README.txt`, and `artifact_manifest.json`.
  443: - Gate result: Phase 5 is accepted for local/mock schema-defined row production, validation, quarantine, and artifact proof. BLK-009 is complete for the local/mock gate and remains production/live deferred. This does not
FILE docs/mega/tallow-1000x-docs-contract-map.md exists=True lines=115 bytes=12506
  4: Status: Phase 0 integrated baseline
  29: | `docs/architecture/artifact-bundle.md` | Contract | Defines portable artifact bundle expectations. | Needs CI validation and compatibility policy. |
  50: | `docs/operations/domain-dashboard.md` | Implemented helper | Documents domain dashboard generation. | Needs live SLO integration. |
  51: | `docs/operations/failure-replay.md` | Implemented helper | Documents replay flow. | Should become artifact-bundle-native. |
FILE docs/mega/phase-autopilot-runbook.md exists=True lines=261 bytes=8868
  197: ### phase7-artifacts-replay-observability
  199: Goal: artifact bundles, replay dry-run, exports, metrics, dashboards.
  201: Acceptance is local replay/metrics/dashboard proof. No live replay or purge by default.
FILE docs/mega/phase7-artifacts-replay-observability-10agent/README.md exists=True lines=74 bytes=3275
  1: # Phase 7 Autopilot Report Directory
  7: - ID: `phase7-artifacts-replay-observability`
  8: - Title: Artifact bundles, replay, exports, dashboards, and observability
  9: - Objective: Turn Phase 2 artifact manifests into replay/export/metrics/dashboard flows that are validated locally and compatible with later production phases.
  39: - live replay;
  67: Phase 7 can be accepted only for local artifact/replay/metrics proof. It must not claim production incident automation, live replay, destructive retention/purge, production compliance enforcement, live external scraping/
FILE .hermes/project-memory.md exists=True lines=466 bytes=29506
  23: - Replayable failures instead of manual debugging.
  25: - Artifact bundles, metrics, dashboards, and compliance reports generated automatically.
  453: ## Current handoff
  462: - The next autopilot tick should process exactly one pending phase from `.hermes/phase-autopilot.yaml`; as of this checkpoint that is `phase6-adaptive-scheduler` unless the manifest is changed again before the next run.
```

### 3. Phase 6/Phase 7 state consistency scan

```bash
python3 - <<'PY'
from pathlib import Path
files = [
 'docs/mega/phase6-adaptive-scheduler-10agent/final-independent-qa-report.md',
 'docs/mega/phase6-adaptive-scheduler-10agent/final-integration-report.md',
 'docs/mega/phase7-artifacts-replay-observability-10agent/README.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-phase-execution-log.md',
 'docs/mega/tallow-1000x-docs-contract-map.md',
 '.hermes/project-memory.md',
]
needles = ['Verdict:', 'BLOCKED', 'Phase 6', 'phase6', 'Phase 7', 'phase7', 'Current handoff', 'next pending phase', 'Failure replay', 'Observability metrics', 'Launch/report/artifact schemas', 'BLK-007', 'BLK-015', 'Acceptance is local']
for f in files:
    p=Path(f)
    print(f'FILE {f} exists={p.exists()}')
    if not p.exists():
        continue
    for i,line in enumerate(p.read_text(errors='replace').splitlines(),1):
        if any(n.lower() in line.lower() for n in needles):
            print(f'  {i}: {line[:260]}')
PY

date --iso-8601=seconds
```

Output:

```text
FILE docs/mega/phase6-adaptive-scheduler-10agent/final-independent-qa-report.md exists=True
  1: # Phase 6 Final Independent QA Report
  3: Verdict: FAIL / BLOCKED_QA_FAILURE
  21: python3 -B -m unittest tests.test_phase6_queue_scheduler -v
  30: python3 -B -m unittest tests.test_phase6_queue_scheduler -v && \
  37: Phase 6 proof artifact generation results:
  44: blocked-proof: expected exit=2 blocked=4 executed=0
  50: ok artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json files=12
  51: ok artifacts/phase6/resume-proof/artifact_manifest.json files=10
  52: ok artifacts/phase6/dlq-proof/artifact_manifest.json files=8
  53: ok artifacts/phase6/blocked-proof/artifact_manifest.json files=6
  66: The implementation appears scoped to local/mock Phase 6 proof files, but this has not been independently approved. Acceptance is withheld.
  80: Retry final independent QA when provider capacity is available. If QA returns PASS, rerun required gates as needed, then update acceptance state. Until then, `phase6-adaptive-scheduler` must remain blocked rather than accepted.
FILE docs/mega/phase6-adaptive-scheduler-10agent/final-integration-report.md exists=False
FILE docs/mega/phase7-artifacts-replay-observability-10agent/README.md exists=True
  1: # Phase 7 Autopilot Report Directory
  7: - ID: `phase7-artifacts-replay-observability`
  31: - `artifacts/phase7/**`
  67: Phase 7 can be accepted only for local artifact/replay/metrics proof. It must not claim production incident automation, live replay, destructive retention/purge, production compliance enforcement, live external scraping/crawling, benchmark/performance superior
FILE docs/mega/tallow-1000x-capability-matrix.md exists=True
  49: | Launch/report/artifact schemas | Manifests/schemas | Partial | `docs/architecture/launch-report-schema.md`; `docs/architecture/full-json-schema.md`; `docs/architecture/artifact-bundle.md`; `schemas/tallow/artifact-manifest.schema.json`; `scripts/run_tallow_r
  53: | Failure replay | Operations | Partial | `scripts/replay_failed_requests.ps1`; `docs/operations/failure-replay.md`; Agent 04 report | Replay tool exists and supports dry-run, but live external replay is default unless `-DryRun` is set; no live command was run
  54: | Observability metrics and dashboards | Observability | `scripts/extract_run_metrics.ps1`; `scripts/build_domain_dashboard.ps1`; `docs/operations/run-metrics.md`; `docs/operations/domain-dashboard.md`
FILE docs/mega/tallow-1000x-blocker-register.md exists=True
  49: | BLK-007 | P1 | Architecture / scheduling | Fixed parallel launch presets are not a production scheduler for large mixed target sets. | Current launcher stack exists, but task/docs indicate queue/adaptive concurrency is still needed; `scripts/queue_dispatcher
  57: | BLK-015 | P1 | Compliance | Production scraper runs do not yet have enforced legal metadata, credential vault, redaction, retention, and compliance report gates. | Phase 2 contracts define compliance/redaction/retention/replay concepts. The request-plan runn
FILE docs/mega/tallow-1000x-phase-execution-log.md exists=True
  82: - BLK-007: P1 production scheduler/adaptive queue not yet canonical.
  90: - BLK-015: P1 production scraper compliance gates not complete.
  442: - Final independent QA verdict: PASS for scoped Phase 5 local/mock extraction-row packet; the agent-10 QA run at `2026-06-13T03:33:43Z` rechecked tests, contract validation, `cargo check`, Phase 1 smoke, artifact byte sizes/SHA-256 hashes, and local/mock non-c
  449: 3. Move to exactly one pending Phase Autopilot phase from `.hermes/phase-autopilot.yaml` on the next tick. As of this checkpoint the next pending phase is `phase6-adaptive-scheduler` unless the manifest changes before the next run.
FILE docs/mega/tallow-1000x-docs-contract-map.md exists=True
FILE .hermes/project-memory.md exists=True
  453: ## Current handoff
  462: - The next autopilot tick should process exactly one pending phase from `.hermes/phase-autopilot.yaml`; as of this checkpoint that is `phase6-adaptive-scheduler` unless the manifest is changed again before the next run.
2026-06-13T02:59:20-05:00
```

Note: the command output above is exact except for long-line terminal display already truncated by the shell output capture on some matching lines.

### 4. Script/document marker scan for Phase 7 helpers

```bash
python3 - <<'PY'
from pathlib import Path
files = ['scripts/replay_failed_requests.ps1','scripts/extract_run_metrics.ps1','scripts/build_domain_dashboard.ps1','scripts/package_artifact_bundle.ps1']
for f in files:
    p=Path(f)
    lines=p.read_text(errors='replace').splitlines()
    print(f'FILE {f} lines={len(lines)} bytes={p.stat().st_size}')
    for i,line in enumerate(lines[:35],1):
        if line.strip() or i <= 16:
            print(f'{i}: {line}')
    print('--- schema/network/destructive markers ---')
    for i,line in enumerate(lines,1):
        if any(t in line for t in ['schema_version','generated_at_utc','Invoke-WebRequest','Remove-Item','Remove-DirectorySafe','DryRun','Force','bundle_manifest','run-metrics.v1','tallow.domain.dashboard.v1','tallow.artifact.bundle.v1']):
            print(f'{i}: {line[:220]}')
    print('')
PY
```

Key output:

```text
FILE scripts/replay_failed_requests.ps1 lines=750 bytes=22735
1: [CmdletBinding()]
2: param(
3:     [Parameter(Mandatory = $true)]
4:     [string]$InputPath,
5:     [string]$ReportPath = "",
6:     [ValidateRange(1, 600)]
7:     [int]$TimeoutSec = 30,
8:     [ValidateRange(0, 50)]
9:     [int]$MaximumRedirection = 5,
10:     [ValidateRange(1, 1000000)]
11:     [int]$MaxReplay = 1000000,
12:     [ValidateRange(32, 8192)]
13:     [int]$BodySnippetChars = 512,
14:     [switch]$DryRun
15: )
--- schema/network/destructive markers ---
14:     [switch]$DryRun
554:     if ($DryRun) {
589:             $response = Invoke-WebRequest @invokeParams
712:     schema_version = "tallow.failure_replay.v1"
713:     generated_at_utc = (Get-Date).ToUniversalTime().ToString("o")
715:     dry_run = [bool]$DryRun

FILE scripts/extract_run_metrics.ps1 lines=890 bytes=32391
1: [CmdletBinding()]
2: param(
3:     [Parameter(Mandatory = $true)]
4:     [Alias("InputPath")]
5:     [string]$LaunchPath,
6:     [string]$OutputJsonPath = "",
7:     [string]$OutputMarkdownPath = "",
8:     [ValidateRange(0, 10)]
9:     [int]$RoundDigits = 6
10: )
--- schema/network/destructive markers ---
786: $result["schema_version"] = "run-metrics.v1"

FILE scripts/build_domain_dashboard.ps1 lines=527 bytes=15408
1: [CmdletBinding()]
2: param(
3:     [Parameter(Mandatory = $true)]
4:     [Alias("InputPath")]
5:     [string]$LaunchPath,
6:     [string]$OutputDirectory = "",
7:     [string]$OutputJsonPath = "",
8:     [string]$OutputCsvPath = "",
9:     [switch]$DryRun
10: )
--- schema/network/destructive markers ---
9:     [switch]$DryRun
476: $summary.schema_version = 'tallow.domain.dashboard.v1'
477: $summary.generated_at_utc = (Get-Date).ToUniversalTime().ToString('o')
504: if ($DryRun) {

FILE scripts/package_artifact_bundle.ps1 lines=319 bytes=10705
1: [CmdletBinding()]
2: param(
3:     [Parameter(Mandatory = $true)]
4:     [string]$LaunchDir,
6:     [string]$OutputRoot = "artifacts\\artifact_bundles",
8:     [string]$BundleName,
10:     [switch]$Compress,
12:     [string]$ZipPath,
14:     [switch]$Force
15: )
--- schema/network/destructive markers ---
14:     [switch]$Force
85: function Remove-DirectorySafe {
98:     Remove-Item -LiteralPath $resolvedTarget -Recurse -Force
108:     if ($FileName -ieq "bundle_manifest.json") { return "manifest" }
174:     if (-not $Force) {
175:         Fail "Bundle directory already exists: $bundleDir. Pass -Force to overwrite."
177:     Remove-DirectorySafe -PathValue $bundleDir -SafeRoot $resolvedOutputRoot
188: $manifestPath = Join-Path -Path $bundleDir -ChildPath "bundle_manifest.json"
251:     schema_version = "tallow.artifact.bundle.v1"
252:     generated_at_utc = $generatedAtUtc
296:         if (-not $Force) {
297:             Fail "Zip output already exists: $zipOutPath. Pass -Force to overwrite."
299:         Remove-Item -LiteralPath $zipOutPath -Force
302:     Compress-Archive -Path $bundleDir -DestinationPath $zipOutPath -CompressionLevel Optimal -Force
```

## Consistency findings

### Finding 1 — Phase 7 README acceptance boundary is correct and should be preserved

`docs/mega/phase7-artifacts-replay-observability-10agent/README.md` line 67 is the best current acceptance wording: Phase 7 can be accepted only for local artifact/replay/metrics proof and must not claim production incident automation, live replay, destructive retention/purge, production compliance enforcement, live external scraping/crawling, benchmark/performance superiority, deploy/release readiness, or Windows support.

Verdict: keep this language as the controlling boundary. Post-integration shared docs should not broaden it.

### Finding 2 — `failure-replay.md` documents both live replay and dry-run, but the default example over-promotes live network replay for Phase 7

Relevant current wording:

- Lines 3-16 describe replaying failed requests and writing `failure_replay_report.json`.
- Lines 22-29 show the default usage without `-DryRun`.
- Lines 31-37 document dry-run candidate selection.
- Line 55 says `DryRun` builds candidates and report without replaying network calls.
- The script marker scan shows real network I/O via `Invoke-WebRequest` when `-DryRun` is not set.

This is accurate as an operator tool, but stale/unsafe for Phase 7 acceptance if the docs lead with live replay. Phase 7 explicitly forbids live replay. After integration, `failure-replay.md` should put the dry-run/no-network path first for Phase 7 and state that any live replay remains human-gated and outside the accepted Phase 7 claim.

Suggested safe wording after integration:

> Phase 7 validates failure replay only in local/dry-run mode against saved artifacts. Running replay without `-DryRun` performs network requests and is not part of Phase 7 acceptance; live replay requires explicit human approval.

Also update examples from `E:\Nixe`/Windows-only phrasing to Linux/CachyOS repo-root examples or clearly label the PowerShell snippets as legacy/cross-platform PowerShell examples.

### Finding 3 — Metrics/dashboard docs are mostly conservative, but need Phase 7 fixture/proof anchoring

`run-metrics.md` and `domain-dashboard.md` accurately describe helper scripts and local output files. The script marker scan confirms:

- metrics schema marker: `run-metrics.v1`;
- dashboard schema marker: `tallow.domain.dashboard.v1`;
- dashboard supports `-DryRun`;
- both consume local launch/report artifacts rather than requiring live I/O.

Docs needing update after integration:

- Add the Phase 7 local fixture/proof artifact paths and exact commands used by serial integration.
- Clarify whether generated timestamps are expected in each output. `run-metrics.md` already says it does not inject runtime `now` timestamps; `domain-dashboard.ps1` does emit `generated_at_utc`, so dashboard outputs are not byte-deterministic across runs unless timestamp normalization is added.
- Avoid implying live SLO/alerting/dashboard operations are accepted. Current docs contract map already says domain dashboard “Needs live SLO integration,” which is a correct deferred status.

### Finding 4 — `artifact-bundle.md` is useful but overstates “canonical” production status until Phase 7 proves local bundle compatibility

Current wording says `Status: Canonical bundle packaging spec for TSK-1001 and TSK-1006` and documents a bundle containing `launch_report.json`, per-run `artifact_manifest.json`, raw responses, normalized rows, metrics, logs, optional zip, and `bundle_manifest.json`.

Consistency issues to fix after integration:

- Most examples use `E:\Nixe` paths; Phase 7 target platform is Linux/CachyOS.
- `-Force` can remove an existing bundle directory under the configured output root and remove an existing zip file. This is safe-bounded in the script, but Phase 7 docs should explicitly say destructive overwrite is not part of acceptance unless using a temporary/local Phase 7 artifact path.
- The spec should cite the Phase 7 local bundle proof and hash verification once it exists.
- Do not upgrade broader production launcher/artifact output claims unless final QA proves production producers emit/consume the bundle contract.

Suggested safe wording:

> Phase 7 accepts `tallow.artifact.bundle.v1` only for local packaging of approved proof artifacts with hash-checked `bundle_manifest.json`. Broader production launchers remain transitional until they emit canonical `launch_report.json`/`artifact_manifest.json` shapes consistently.

### Finding 5 — `launch-report-schema.md` has a Phase 6 overclaim/staleness risk

Lines 5-23 state that the Linux/CachyOS Phase 6 scheduler proof emits queue-native contracts and preserves boundaries. However, `docs/mega/phase6-adaptive-scheduler-10agent/final-independent-qa-report.md` says:

- verdict is `FAIL / BLOCKED_QA_FAILURE`;
- final independent QA could not run due provider HTTP 429;
- acceptance is withheld;
- `phase6-adaptive-scheduler` must remain blocked rather than accepted.

This makes the Phase 6 section in `launch-report-schema.md` risky unless it is explicitly framed as “implementation evidence exists but acceptance withheld pending independent QA.” Phase 7 status updates must not treat Phase 6 as accepted and must not close BLK-007 via Phase 7 artifact/observability work.

Suggested safe wording until Phase 6 QA is retried:

> Phase 6 generated local scheduler proof artifacts, but final independent QA was blocked by provider 429 and acceptance is withheld. These queue-native artifacts may be used as local inputs only if explicitly identified as unaccepted/blocked evidence; they do not close BLK-007 or establish production scheduler readiness.

### Finding 6 — Shared status docs are stale at headers/current-handoff level and need post-Phase 7 updates

Observed status staleness:

- `tallow-1000x-capability-matrix.md` header still says `Date: 2026-06-11` and `Status: Phase 0/1 report-only batch integrated baseline`, even though rows have Phase 2-5 updates.
- `tallow-1000x-blocker-register.md` header is similarly stale and has Phase 1-5 status sections but no Phase 6 blocked status or Phase 7 status section.
- `tallow-1000x-phase-execution-log.md` ends by saying next pending phase is `phase6-adaptive-scheduler`, while `.hermes/phase-autopilot.yaml` now records Phase 6 as `blocked_qa_failure` and Phase 7 as `pending`.
- `.hermes/project-memory.md` current handoff also says next pending phase is Phase 6.
- `tallow-1000x-docs-contract-map.md` header says `Phase 0 integrated baseline`, though rows reference later phases.

This is acceptable during report-only Phase 7 reconnaissance. After serial integration and final independent QA, shared status docs should be updated in one pass to avoid contradicting `.hermes/phase-autopilot.yaml`.

### Finding 7 — Capability matrix Phase 7 rows are correctly Partial before integration

Rows to update only after final QA PASS:

- `Launch/report/artifact schemas` — currently `Partial`. Keep partial unless Phase 7 proves only a local artifact bundle slice; do not mark production implemented.
- `Failure replay` — currently `Partial` and explicitly notes live external replay is default unless `-DryRun`. This is accurate and should remain cautious unless serial integration changes the default/gate.
- `Observability metrics and dashboards` — currently `Partial`. After Phase 7, likely update to “Implemented for Phase 7 local metrics/dashboard proof / production SLOs deferred,” not broad “Implemented.”

### Finding 8 — Blocker register updates should not close BLK-015 or BLK-007 from Phase 7

Phase 7 can improve artifacts, replay dry-run, metrics, dashboards, and reports. It should not close:

- `BLK-007` production scheduler/adaptive queue: Phase 6 is blocked pending independent QA, and Phase 7 is not scheduler acceptance.
- `BLK-015` production compliance: Phase 7 may generate local artifact/reporting proof, but production compliance/legal enforcement, vault auth, retention purge, and audit gates are Phase 9/human-gated.

Post-QA safe blocker wording could add a Phase 7 status paragraph without closing these blockers:

> Phase 7 artifact/replay/observability proof is accepted for local bundle packaging, replay dry-run/candidate reporting, metrics extraction, and dashboard/report generation from local artifacts only. It does not close production scheduler BLK-007 or production compliance BLK-015.

## Docs needing update after Phase 7 serial integration

Update these only after implementation gates and final independent QA PASS:

1. `docs/operations/failure-replay.md`
   - Put `-DryRun`/no-network usage first.
   - Explicitly label non-dry-run replay as live network replay and human-gated.
   - Add Phase 7 local proof command/report path.
   - Replace or qualify Windows `E:\Nixe` examples for Linux/CachyOS.

2. `docs/operations/run-metrics.md`
   - Add Phase 7 local fixture/proof command and output paths.
   - Document the exact schema marker (`run-metrics.v1`) and any accepted fixture limitations.
   - Keep p95/latency “unavailable when samples absent” language.

3. `docs/operations/domain-dashboard.md`
   - Add Phase 7 local proof command/output paths.
   - Clarify `generated_at_utc` means dashboard output is timestamped unless integration normalizes it.
   - Keep live SLO/alerting as deferred.

4. `docs/architecture/artifact-bundle.md`
   - Add Phase 7 proof bundle path and hash-check evidence.
   - Add Linux/CachyOS examples.
   - Clarify `-Force` overwrite behavior is outside default acceptance and should be limited to temporary/local artifact paths.
   - Avoid production bundle claims unless all producers/consumers are proven.

5. `docs/architecture/launch-report-schema.md`
   - Qualify Phase 6 scheduler text as blocked/unaccepted until independent QA passes.
   - If Phase 7 consumes/adapts legacy or queue-native reports, document the accepted adapter boundary.

6. `docs/mega/tallow-1000x-capability-matrix.md`
   - Refresh header/date/status.
   - Update only the rows actually proven by Phase 7.
   - Use “local Phase 7 proof / production deferred” wording.

7. `docs/mega/tallow-1000x-blocker-register.md`
   - Add Phase 6 blocked status if not already integrated elsewhere.
   - Add Phase 7 local artifact/replay/observability status after QA PASS.
   - Do not close BLK-007 or BLK-015 from Phase 7.

8. `docs/mega/tallow-1000x-phase-execution-log.md`
   - Append Phase 6 blocked state and Phase 7 report/implementation/gate evidence.
   - Replace “next pending phase is phase6” current-step language.

9. `docs/mega/tallow-1000x-docs-contract-map.md`
   - Refresh status header.
   - Update artifact-bundle/failure-replay/run-metrics/domain-dashboard rows with Phase 7 local proof and deferred production notes.

10. `.hermes/project-memory.md`
    - Add Phase 6 blocked QA checkpoint.
    - Add Phase 7 accepted checkpoint only after final QA PASS.
    - Update current handoff to the next actual pending phase.

11. `.hermes/phase-autopilot.yaml`
    - After Phase 7 final QA PASS, mark Phase 7 accepted with acceptance packet and boundary.
    - Preserve Phase 6 as blocked unless independent QA is retried and passes.

## Explicit accepted-status language for Phase 7

Use this exact style of status language if and only if Phase 7 serial integration and final independent QA pass:

> Phase 7 is accepted for Linux/CachyOS local artifact/replay/observability proof only. The accepted scope is local artifact bundle packaging with hash-checked manifests, replay dry-run/candidate reporting without live network requests, metrics extraction from local proof artifacts, and local dashboard/report generation. Phase 7 does not claim production incident automation, live replay, live external scraping/crawling, destructive retention/purge, production compliance enforcement, vault/secret handling, deploy/release readiness, benchmark/performance superiority, Windows support, or acceptance/closure of the blocked Phase 6 scheduler/BLK-007 work.

Shorter blocker-register wording:

> Phase 7 Local Artifact/Replay/Observability Proof Complete / Production Incident Automation Deferred.

Shorter capability-matrix wording:

> Implemented for Phase 7 local proof; production/live/SLO automation deferred.

## Report-only verdict

Docs are broadly conservative for Phase 7, but shared status files are stale around Phase 6/next-phase handoff and the replay docs currently lead with a live replay command. The highest-priority cleanup after integration is to keep Phase 7 local/dry-run wording explicit, qualify Phase 6 as blocked unless QA is retried, and update status docs without closing production scheduler or compliance blockers.
