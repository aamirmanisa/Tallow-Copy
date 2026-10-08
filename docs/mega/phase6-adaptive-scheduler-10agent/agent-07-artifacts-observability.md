# Agent 07 — Phase 6 Artifacts / Observability / Reporting Audit

Phase: `phase6-adaptive-scheduler`  
Role: artifacts, observability, reporting, manifest/hash, queue metrics, command logs, replay/resume traceability, and compatibility audit  
Workspace: `/mnt/Personal/Nixe`  
Report timestamp (UTC): `2026-06-13T04:15:18Z`

## Scope and safety

- Report-only audit. I inspected local files and ran read-only local commands only.
- I did not run live external scraping/crawling.
- I did not touch secrets, vault config, queue data, deployment state, or remote services.
- I wrote exactly this report file: `docs/mega/phase6-adaptive-scheduler-10agent/agent-07-artifacts-observability.md`.

## Files inspected

Primary Phase 6 surface:

- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/README.md`
- `.hermes/project-memory.md`

Compatibility/reference surface:

- `schemas/tallow/artifact-manifest.schema.json`
- `docs/architecture/artifact-bundle.md`
- `docs/operations/run-metrics.md`
- `docs/operations/domain-dashboard.md`
- `docs/operations/failure-replay.md`
- Existing local artifact examples under `artifacts/phase1`, `artifacts/phase2`, and `artifacts/phase5`.

## Commands run and key outputs

### 1. Preflight workspace/status/tool availability

Exact command:

```bash
pwd
printf '\n-- utc --\n'
date -u +%Y-%m-%dT%H:%M:%SZ
printf '\n-- git status scoped --\n'
git status --short -- scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md tests artifacts/phase6 docs/mega/phase6-adaptive-scheduler-10agent
printf '\n-- powershell availability --\n'
command -v pwsh || true
command -v powershell || true
```

Key output:

```text
/mnt/Personal/Nixe

-- utc --
2026-06-13T04:15:18Z

-- git status scoped --
 M tests/browser_codegen_integration.rs
 M tests/compiler_bench.rs
 ...
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase6-adaptive-scheduler-10agent/
?? docs/operations/queue-dispatcher.md
?? docs/qa/launcher-integration-tests.md
?? scripts/launch_tallow_parallel.ps1
?? scripts/queue_dispatcher.ps1
?? tests/AGENTS.override.md
?? tests/browser_contracts.rs
?? tests/browser_fallback_service.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/extraction_rows.rs
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase2_request_plan_runner.py
?? tests/test_phase2_stdlib_surface_manifest.py
?? tests/test_phase5_extraction_rows.py

-- powershell availability --
```

Observations:

- Worktree is very dirty, consistent with the phase README warning.
- `scripts/queue_dispatcher.ps1`, `scripts/launch_tallow_parallel.ps1`, and the key docs are currently untracked in this workspace.
- No `pwsh` or `powershell` executable was found on this Linux host, so PowerShell launcher/dispatcher dry-runs are not locally executable here without installing a shell.

### 2. Static field/contract summary

Exact command:

```bash
python3 - <<'PY'
from pathlib import Path
import json, re
root = Path('/mnt/Personal/Nixe')
files = [
    'scripts/queue_dispatcher.ps1',
    'scripts/launch_tallow_parallel.ps1',
    'docs/operations/queue-dispatcher.md',
    'docs/qa/launcher-integration-tests.md',
    'docs/architecture/launch-report-schema.md',
    'schemas/tallow/artifact-manifest.schema.json',
    'artifacts/phase1/launcher-metadata-smoke/parallel1_20260531-201458/launch_report.json',
]
print('files_checked:')
for rel in files:
    p = root / rel
    print(f'  {rel}: exists={p.exists()} size={p.stat().st_size if p.exists() else None}')
print(f'artifacts/phase6 exists={(root/"artifacts/phase6").exists()}')
queue_tests = sorted([str(p.relative_to(root)) for p in (root/'tests').glob('*queue*')])
scheduler_tests = sorted([str(p.relative_to(root)) for p in (root/'tests').glob('*scheduler*')])
print(f'queue_test_files={queue_tests}')
print(f'scheduler_test_files={scheduler_tests}')

launcher_text = (root/'scripts/launch_tallow_parallel.ps1').read_text(errors='replace')
report_match = re.search(r'\$report = \[ordered\]@\{(?P<body>.*?)\n\s*\}', launcher_text, re.S)
script_report_keys = re.findall(r'^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=', report_match.group('body'), re.M) if report_match else []
run_match = re.search(r'\$reportRuns \+= \[ordered\]@\{(?P<body>.*?)\n\s*\}', launcher_text, re.S)
script_run_keys = re.findall(r'^\s*([A-Za-z_][A-Za-z0-9_]*)\s*=', run_match.group('body'), re.M) if run_match else []
expected_report = ['schema_version','launch_id','script_path','script_sha256','tallow_bin_path','binary_sha256','binary_version','config_sha256','launcher_working_directory','command','workspace_root','started_at','finished_at','duration_ms','parallel_requested','runs_total','runs','aggregate']
expected_run = ['run','run_id','pid','has_exited','exit_code','run_dir','started_at','finished_at','duration_ms','status','summary_exists','csv_exists','full_exists','stdout_exists','stderr_exists','artifact_manifest_exists']
print('launch_tallow_parallel.ps1 report_keys=', script_report_keys)
print('launch_tallow_parallel.ps1 missing_canonical_report_keys=', [k for k in expected_report if k not in script_report_keys])
print('launch_tallow_parallel.ps1 run_keys=', script_run_keys)
print('launch_tallow_parallel.ps1 missing_canonical_run_keys=', [k for k in expected_run if k not in script_run_keys])

qtext = (root/'scripts/queue_dispatcher.ps1').read_text(errors='replace')
for token in ['schema_version = "tallow.queue.state.v1"','commands_path = $commandsPath','manifest_sha256 = $manifestHash','launch_report_path = $latestReport','connections_per_worker = $connectionsPerWorker']:
    print(f'queue_dispatcher token {token!r}:', token in qtext)
for token in ['queue_metrics','started_at','finished_at','duration_ms','attempts','throughput','artifact_manifest','stdout','stderr','scheduler_decision','domain']:
    print(f'queue_dispatcher observability token {token!r}:', token in qtext.lower())

schema = json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
print('artifact_manifest_schema_version_const=', schema['properties']['schema_version']['const'])
print('artifact_manifest_required=', schema['required'])
example = json.loads((root/'artifacts/phase1/launcher-metadata-smoke/parallel1_20260531-201458/launch_report.json').read_text())
print('example_launch_report_keys=', sorted(example.keys()))
print('example_launch_report_run_keys=', sorted(example['runs'][0].keys()) if example.get('runs') else [])
PY
```

Key output before the command failed on the BOM-encoded legacy launch report:

```text
files_checked:
  scripts/queue_dispatcher.ps1: exists=True size=26628
  scripts/launch_tallow_parallel.ps1: exists=True size=13622
  docs/operations/queue-dispatcher.md: exists=True size=4624
  docs/qa/launcher-integration-tests.md: exists=True size=1202
  docs/architecture/launch-report-schema.md: exists=True size=6210
  schemas/tallow/artifact-manifest.schema.json: exists=True size=4631
  artifacts/phase1/launcher-metadata-smoke/parallel1_20260531-201458/launch_report.json: exists=True size=1714
artifacts/phase6 exists=True
queue_test_files=[]
scheduler_test_files=[]
launch_tallow_parallel.ps1 report_keys= ['launched_at_utc', 'config_path', 'config_sha256', 'binary_path', 'binary_sha256', 'binary_version', 'script_path', 'script_sha256', 'git_commit', 'config_hash', 'launcher_working_directory', 'workers', 'connections', 'preset', 'timeout_minutes', 'dry_run', 'timed_out', 'launch_root', 'runs']
launch_tallow_parallel.ps1 missing_canonical_report_keys= ['schema_version', 'launch_id', 'tallow_bin_path', 'command', 'workspace_root', 'started_at', 'finished_at', 'duration_ms', 'parallel_requested', 'runs_total', 'aggregate']
launch_tallow_parallel.ps1 run_keys= ['run', 'pid', 'has_exited', 'exit_code', 'run_dir', 'summary_exists', 'csv_exists', 'full_exists']
launch_tallow_parallel.ps1 missing_canonical_run_keys= ['run_id', 'started_at', 'finished_at', 'duration_ms', 'status', 'stdout_exists', 'stderr_exists', 'artifact_manifest_exists']
queue_dispatcher token 'schema_version = "tallow.queue.state.v1"': True
queue_dispatcher token 'commands_path = $commandsPath': True
queue_dispatcher token 'manifest_sha256 = $manifestHash': True
queue_dispatcher token 'launch_report_path = $latestReport': True
queue_dispatcher token 'connections_per_worker = $connectionsPerWorker': True
queue_dispatcher observability token 'queue_metrics': False
queue_dispatcher observability token 'started_at': False
queue_dispatcher observability token 'finished_at': False
queue_dispatcher observability token 'duration_ms': False
queue_dispatcher observability token 'attempts': False
queue_dispatcher observability token 'throughput': True
queue_dispatcher observability token 'artifact_manifest': False
queue_dispatcher observability token 'stdout': False
queue_dispatcher observability token 'stderr': False
queue_dispatcher observability token 'scheduler_decision': False
queue_dispatcher observability token 'domain': False
artifact_manifest_schema_version_const= tallow.artifact_manifest.v1
artifact_manifest_required= ['schema_version', 'artifact_id', 'launch_id', 'run_id', 'generated_at_utc', 'files', 'redaction', 'retention', 'replay']
Traceback ... JSONDecodeError: Unexpected UTF-8 BOM (decode using utf-8-sig)
```

The BOM failure is not a Phase 6 blocker by itself; it is evidence that compatibility readers should handle legacy UTF-8 BOM launch reports.

### 3. Rerun BOM-safe launch-report summary

Exact command:

```bash
python3 - <<'PY'
from pathlib import Path
import json
root = Path('/mnt/Personal/Nixe')
phase6 = root/'artifacts/phase6'
print('artifacts/phase6 exists=', phase6.exists())
print('artifacts/phase6 file_count=', sum(1 for p in phase6.rglob('*') if p.is_file()) if phase6.exists() else 0)
example = json.loads((root/'artifacts/phase1/launcher-metadata-smoke/parallel1_20260531-201458/launch_report.json').read_text(encoding='utf-8-sig'))
print('example_launch_report_keys=', sorted(example.keys()))
print('example_launch_report_run_keys=', sorted(example['runs'][0].keys()) if example.get('runs') else [])
print('example_has_schema_version=', 'schema_version' in example)
print('example_has_artifact_manifest_exists=', bool(example.get('runs')) and 'artifact_manifest_exists' in example['runs'][0])
PY
```

Key output:

```text
artifacts/phase6 exists= True
artifacts/phase6 file_count= 0
example_launch_report_keys= ['binary_path', 'binary_sha256', 'binary_version', 'config_hash', 'config_path', 'config_sha256', 'connections', 'dry_run', 'git_commit', 'launch_root', 'launched_at_utc', 'launcher_working_directory', 'preset', 'runs', 'script_path', 'script_sha256', 'timed_out', 'timeout_minutes', 'workers']
example_launch_report_run_keys= ['csv_exists', 'exit_code', 'full_exists', 'has_exited', 'pid', 'run', 'run_dir', 'summary_exists']
example_has_schema_version= False
example_has_artifact_manifest_exists= False
```

## Current artifact/observability state

### Positive signals

1. **Queue checkpoint exists conceptually.**  
   `scripts/queue_dispatcher.ps1` emits `queue_state.json` with schema version `tallow.queue.state.v1`, queue identity, source manifest path/hash, shard size/count, target count, worker/connection settings, command path, and per-shard records.

2. **Shard-level resume has a minimal deterministic anchor.**  
   Resume checks current manifest SHA-256 and `ShardSize` against existing state before continuing. Completed shards are skipped. Completion can be inferred from `launch_report.json` if all runs exited `0` and expected summary/CSV/full artifacts exist.

3. **Generated shard configs include source manifest hash.**  
   Per-shard config generation writes `manifest.source_path`, `manifest.source_sha256`, `target_count`, and `header_count`.

4. **The existing artifact manifest schema is stronger than the older launch-report prose.**  
   `schemas/tallow/artifact-manifest.schema.json` requires `schema_version = tallow.artifact_manifest.v1`, `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`, `files`, `redaction`, `retention`, and `replay`. Phase 2/5 local proof artifacts follow this stronger pattern with file paths, SHA-256 hashes, redaction status, retention, and replay policy.

### Major gaps

#### G1 — No Phase 6 proof artifacts yet

`artifacts/phase6/` exists but contains zero files. There is currently no Phase 6-local proof packet for scheduler/queue behavior, no hash manifest, no scheduler report, and no replay/resume trace artifact.

Impact: Phase 6 cannot be accepted on artifacts/observability grounds until a local proof packet exists under `artifacts/phase6/**` and is hash-checkable.

#### G2 — Current launcher report producer is not compatible with canonical launch-report schema

`docs/architecture/launch-report-schema.md` defines canonical `launch_report.json` fields including:

- `schema_version`
- `launch_id`
- `tallow_bin_path`
- `command`
- `workspace_root`
- `started_at`
- `finished_at`
- `duration_ms`
- `parallel_requested`
- `runs_total`
- `aggregate`

`launch_tallow_parallel.ps1` currently emits:

- `launched_at_utc`
- `binary_path`
- `workers`
- `connections`
- `preset`
- `timeout_minutes`
- `dry_run`
- `timed_out`
- `launch_root`
- `runs`

The producer is missing the canonical fields listed in the command output above. Per-run entries also lack canonical `run_id`, timestamps, duration, status, stdout/stderr existence, and `artifact_manifest_exists`.

Impact: Any Phase 6 queue/scheduler proof that depends on launcher reports will either inherit schema drift or need a compatibility wrapper. For acceptance, new Phase 6 reports should emit canonical fields directly or explicitly version a compatibility adapter.

#### G3 — Artifact manifest contract conflict in documentation

`docs/architecture/launch-report-schema.md` describes a per-run `artifact_manifest.json` shape with `schema_version: "1.0.0"` and an `artifacts` object. The actual checked schema at `schemas/tallow/artifact-manifest.schema.json` uses `schema_version: "tallow.artifact_manifest.v1"`, a `files[]` array, and required redaction/retention/replay sections.

Impact: Phase 6 must choose one canonical artifact manifest contract. Based on current schema and Phase 2/5 artifacts, the safer contract is `tallow.artifact_manifest.v1`. The launch-report schema doc should eventually be reconciled, but this report does not edit it.

#### G4 — Queue state is a checkpoint, not an observability report

`queue_state.json` captures current shard status and commands, but it lacks:

- queue-level `started_at`, `finished_at`, `duration_ms`
- per-shard `started_at`, `finished_at`, `duration_ms`
- attempt count / retry count
- failure kind, failure stage, and failure message
- DLQ or blocked-target classification
- per-domain metrics and adaptive budget decisions
- scheduler decision trace
- stdout/stderr log paths and hashes
- launch report file hashes
- shard config/TL file hashes in state
- artifact manifest reference/hash for the queue proof packet

Impact: It can resume simple shard execution, but it is not sufficient for post-run audit, replay planning, or adaptive scheduler debugging.

#### G5 — Command log is not durable enough for replay/audit

`launch_commands.ps1` records generated commands as shell text. This is useful but insufficient as a durable command log because it does not capture:

- structured argv list
- command ID / shard ID / attempt number
- working directory
- whitelisted environment metadata
- start/end timestamps
- exit code
- stdout/stderr log paths
- stdout/stderr SHA-256/size
- injected/generated script/config hashes

Impact: A human can inspect commands, but a verifier cannot reliably reconstruct or compare runs across resume attempts.

#### G6 — Resume traceability is lossy

Resume retains a single `launch_report_path` and `exit_code` per shard. It does not retain attempt history. If a shard fails then succeeds on resume, previous failure evidence can be overwritten or become hard to discover.

Impact: Phase 6 needs append-only resume/checkpoint events to prove durable queue behavior and explain why a shard was skipped, retried, deferred, failed, moved to DLQ, or completed.

#### G7 — Queue metrics are under-specified for adaptive scheduling

The current dispatcher result reports only:

- `shard_count`
- `target_count`
- `completed`
- `pending`
- `deferred`
- `failed`

No explicit metrics exist for:

- per-domain target counts and budget decisions
- adaptive concurrency changes
- blocked/dead-letter classifications
- retryable vs terminal failures
- attempts per target/shard
- throughput and duration by shard/domain
- HTTP status/error-kind distributions
- scheduler queue depth over time

Impact: This does not yet support the Phase 6 objective of replacing fixed parallel waves with an adaptive scheduler design.

#### G8 — Linux-native proof path is blocked by PowerShell dependency on this host

The phase target platform is Linux/CachyOS only. This host currently has no `pwsh` or `powershell` in `PATH`, and both the dispatcher and launcher are PowerShell scripts. Generated queue commands also hard-code `powershell`.

Impact: Even dry-run execution of the current queue dispatcher cannot be verified locally here without adding PowerShell. For a Linux-native Phase 6 proof, a Python/Rust path or an explicit checked `pwsh` prerequisite is needed.

## Recommended Phase 6 proof artifact design

A minimal local/non-live Phase 6 proof packet should be written under a deterministic directory such as:

```text
artifacts/phase6/adaptive-scheduler-local-proof/
  scheduler_run_report.json
  queue_state.initial.json
  queue_state.final.json
  queue_metrics.json
  scheduler_decisions.jsonl
  checkpoint_events.jsonl
  command_log.jsonl
  hash_manifest.json
  artifact_manifest.json
  shards/
    shard_0001_of_000N.manifest.json
    shard_0001_of_000N.config.json
    ...
```

### Required manifest/hash fields

Every proof-level report should include:

- `schema_version`
- `proof_id` or `launch_id`
- `queue_id`
- `generated_at_utc`
- `workspace_root`
- `source_manifest.path`
- `source_manifest.sha256`
- `target_count`
- `shard_count`
- `scheduler_config.path`
- `scheduler_config.sha256`
- `hash_manifest_path`
- `hash_manifest_sha256`
- `artifact_manifest_path`
- `artifact_manifest_sha256`

`hash_manifest.json` should include one entry per file:

```json
{
  "path": "queue_state.final.json",
  "artifact_class": "metrics",
  "exists": true,
  "size_bytes": 1234,
  "sha256": "..."
}
```

The Phase 6 `artifact_manifest.json` should use `schema_version: "tallow.artifact_manifest.v1"` and include redaction, retention, and replay policy. For local mock proof artifacts, replay can be safe only if no live I/O is needed; otherwise set `safe_to_replay: false` and `requires_approval: true`.

### Required scheduler/queue metrics

`queue_metrics.json` should include at minimum:

- queue status: `planned`, `running`, `completed`, `failed`, `stopped`, `partial`
- `targets_total`, `targets_completed`, `targets_failed`, `targets_blocked`, `targets_dlq`
- `shards_total`, `shards_completed`, `shards_failed`, `shards_deferred`
- attempts: `attempts_total`, `retry_attempts`, `max_attempts_exhausted`
- durations: queue/shard `started_at`, `finished_at`, `duration_ms`
- per-domain rollup: `domain`, `targets_total`, `success`, `failed`, `blocked`, `dlq`, `budget_initial`, `budget_final`
- scheduler rollup: queue depth samples, adaptive budget changes, reason-code counts
- artifact rollup: launch reports found/missing, artifact manifests found/missing, hash-check pass/fail counts

### Required command log fields

`command_log.jsonl` should be append-only and one JSON object per command attempt:

```json
{
  "schema_version": "tallow.scheduler_command.v1",
  "queue_id": "...",
  "shard_id": "shard_0001_of_0003",
  "attempt": 1,
  "command_id": "...",
  "argv": ["..."],
  "cwd": "/mnt/Personal/Nixe",
  "env_whitelist": {"TALLOW_CONNECTIONS": "50"},
  "started_at": "...Z",
  "finished_at": "...Z",
  "duration_ms": 0,
  "exit_code": 0,
  "stdout_log": {"path": "...", "size_bytes": 0, "sha256": "..."},
  "stderr_log": {"path": "...", "size_bytes": 0, "sha256": "..."}
}
```

For report-only/local mock tests, commands can be synthetic no-op/local commands, but they should still be structured and hashable.

### Required replay/resume trace fields

`checkpoint_events.jsonl` should be append-only and preserve history:

```json
{
  "schema_version": "tallow.queue_checkpoint_event.v1",
  "queue_id": "...",
  "event_id": "...",
  "event_type": "planned|started|checkpoint_written|stopped|resumed|retry_scheduled|completed|failed|dlq",
  "shard_id": "...",
  "target_id": "...",
  "attempt": 1,
  "previous_status": "pending",
  "new_status": "running",
  "reason_code": "operator_resume",
  "timestamp_utc": "...Z",
  "state_sha256": "..."
}
```

This is the missing evidence for durable resume. A final state file alone cannot prove what happened during interruption/resume.

## Compatibility recommendations

1. **Make `tallow.artifact_manifest.v1` the Phase 6 proof manifest contract.**  
   It is already backed by `schemas/tallow/artifact-manifest.schema.json` and prior accepted artifacts.

2. **Either update the launcher to canonical `launch_report.json` or wrap legacy reports.**  
   Phase 6 should not depend directly on legacy fields like `launched_at_utc`, `binary_path`, and `workers` unless a compatibility adapter normalizes them to `started_at`, `tallow_bin_path`, and `parallel_requested`.

3. **Support legacy BOM launch reports in readers.**  
   The existing Phase 1 launch report required `utf-8-sig` parsing in Python.

4. **Hash all generated queue files.**  
   Current queue state records source manifest SHA-256 but not all generated shard/config/TL/report files. Phase 6 proof should hash every file it claims.

5. **Do not overwrite attempt history on resume.**  
   Store append-only attempts and checkpoint events, then derive `queue_state.final.json` from the event stream.

6. **Keep local proof non-live.**  
   Use local/mock target manifests and scheduler events. Do not replay against external URLs during Phase 6 proof generation.

## Suggested acceptance gates for Agent 10 / final QA

Before Phase 6 is accepted, final QA should be able to verify locally:

1. `artifacts/phase6/**/artifact_manifest.json` parses and uses `schema_version = tallow.artifact_manifest.v1`.
2. Every `files[]` entry in the artifact manifest exists and its `sha256` matches final bytes.
3. `hash_manifest.json` exists and covers all proof files.
4. `scheduler_run_report.json` includes queue ID, manifest hash, scheduler config hash, start/end/duration, status, and queue metrics reference.
5. `queue_metrics.json` contains target/shard/domain/adaptive-decision/DLQ-blocked counts.
6. `checkpoint_events.jsonl` contains at least plan/start/checkpoint/resume/complete or fail-closed events for the local proof.
7. `command_log.jsonl` is structured, append-only, and includes argv/cwd/exit/timing/log hash fields.
8. Canonical launch-report compatibility is tested: either direct canonical reports are produced or legacy reports are normalized with explicit schema/version metadata.
9. No proof artifact claims live external scraping, production readiness, Windows support, or deploy/release readiness.

## Bottom-line verdict

Phase 6 currently has the beginning of a checkpoint model, but it does **not yet have sufficient proof artifacts, observability, reporting, or manifest/hash traceability** for acceptance.

The most important blockers for this audit area are:

1. Empty `artifacts/phase6` proof directory.
2. Launcher report schema drift from `docs/architecture/launch-report-schema.md`.
3. Artifact manifest contract conflict between launch-report prose and `schemas/tallow/artifact-manifest.schema.json`.
4. Queue state lacks timing, attempt history, hashes for generated artifacts, command logs, and adaptive scheduler metrics.
5. Resume trace is lossy and not append-only.
6. Current PowerShell-only dispatcher/launcher path is not executable on this Linux host without additional tooling.

Recommended integration priority: first define and generate the local Phase 6 proof packet (`scheduler_run_report.json`, `queue_metrics.json`, `checkpoint_events.jsonl`, `command_log.jsonl`, `hash_manifest.json`, and `artifact_manifest.json`) using local/mock inputs, then reconcile launcher/report schemas and add tests that hash-check the entire packet.
