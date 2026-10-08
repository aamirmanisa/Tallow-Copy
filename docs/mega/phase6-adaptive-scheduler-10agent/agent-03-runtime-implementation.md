# Agent 03 Runtime Implementation Audit — Phase 6 Adaptive Scheduler

Audit timestamp (UTC): 2026-06-13T04:15:38Z

Scope: runtime implementation audit for `scripts/queue_dispatcher.ps1`, `scripts/launch_tallow_parallel.ps1`, Linux-native queue presence, resume/checkpoint/DLQ/adaptive budget support, safe dry-run/local execution path, and implementation risks.

## Executive summary

Current runtime implementation does **not** yet satisfy the Phase 6 objective of replacing fixed parallel waves with a Linux-native/adaptive scheduler as the canonical production path.

What exists today is a PowerShell queue dispatcher that deterministically shards a manifest and persists shard-level queue state, then invokes the existing fixed-wave PowerShell launcher per shard. This provides a useful planning/checkpoint scaffold, but it is not a Linux-native durable/adaptive scheduler: there is no `scripts/queue_*.py`, no queue/scheduler tests, no DLQ, no visibility timeout/claim model, no per-domain adaptive budgeting, no retry/error classification, and no read-only launcher dry-run.

## Commands run and key outputs

All commands were local/read-only. I did not run live scraping/crawling, did not touch secrets, and did not modify shared source/docs.

### 1. Workspace and scoped git status

Command:

```bash
pwd; git -C /mnt/Personal/Nixe status --short -- scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md docs/mega/phase6-adaptive-scheduler-10agent tests
```

Key output:

```text
/mnt/Personal/Nixe
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase6-adaptive-scheduler-10agent/
?? docs/operations/queue-dispatcher.md
?? docs/qa/launcher-integration-tests.md
?? scripts/launch_tallow_parallel.ps1
?? scripts/queue_dispatcher.ps1
... many modified/untracked tests entries ...
```

Interpretation: the relevant Phase 6 scripts/docs are currently untracked in this dirty worktree; tests are also dirty/untracked generally, but there are no queue/scheduler-specific tests found below.

### 2. Queue/scheduler implementation and test file discovery

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
checks = {
    'scripts_queue_py': sorted(str(p.relative_to(root)) for p in (root/'scripts').glob('queue_*.py')),
    'scripts_queue_ps1': sorted(str(p.relative_to(root)) for p in (root/'scripts').glob('queue_*.ps1')),
    'tests_queue': sorted(str(p.relative_to(root)) for p in (root/'tests').rglob('*queue*')),
    'tests_scheduler': sorted(str(p.relative_to(root)) for p in (root/'tests').rglob('*scheduler*')),
    'phase6_artifacts': sorted(str(p.relative_to(root)) for p in (root/'artifacts'/'phase6').rglob('*')) if (root/'artifacts'/'phase6').exists() else [],
}
for name, paths in checks.items():
    print(f'{name}: {len(paths)}')
    for p in paths[:25]: print(f'  {p}')
PY
```

Key output:

```text
scripts_queue_py: 0
scripts_queue_ps1: 1
  scripts/queue_dispatcher.ps1
tests_queue: 0
tests_scheduler: 0
phase6_artifacts: 0
```

Interpretation: there is no Linux-native queue Python implementation and no queue/scheduler regression test corpus currently present.

### 3. PowerShell runtime availability on this Linux host

Command:

```bash
command -v pwsh || command -v powershell || true
pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()' 2>&1 || true
```

Key output:

```text
/usr/bin/bash: line 4: pwsh: command not found
```

Interpretation: I could not execute the PowerShell dispatcher/launcher locally on this Linux host because `pwsh`/`powershell` is not available. This also reinforces that the current runtime path is not Linux-native in this environment.

### 4. Feature-token scan of dispatcher/launcher scripts

Command:

```bash
python3 - <<'PY'
from pathlib import Path
for rel in ['scripts/queue_dispatcher.ps1','scripts/launch_tallow_parallel.ps1']:
    text = (Path('/mnt/Personal/Nixe')/rel).read_text(encoding='utf-8-sig')
    print(f'== {rel} ==')
    for token in ['[switch]$DryRun','[switch]$Execute','[switch]$Resume','[switch]$Force','schema_version = "tallow.queue.state.v1"','schema_version = "tallow.queue.dispatcher.dry_run.v1"','Unsafe fanout','Test-LaunchReportComplete','Start-Process','Invoke-Expression','New-Item','Set-Content']:
        print(f'{token}: {text.count(token)}')
    print('line_count:', text.count('\n') + 1)
PY
```

Key output:

```text
== scripts/queue_dispatcher.ps1 ==
[switch]$DryRun: 1
[switch]$Execute: 1
[switch]$Resume: 1
[switch]$Force: 1
schema_version = "tallow.queue.state.v1": 1
schema_version = "tallow.queue.dispatcher.dry_run.v1": 1
Unsafe fanout: 1
Test-LaunchReportComplete: 3
Start-Process: 0
Invoke-Expression: 1
New-Item: 3
Set-Content: 0
line_count: 878
== scripts/launch_tallow_parallel.ps1 ==
[switch]$DryRun: 1
[switch]$Execute: 0
[switch]$Resume: 0
[switch]$Force: 0
schema_version = "tallow.queue.state.v1": 0
schema_version = "tallow.queue.dispatcher.dry_run.v1": 0
Unsafe fanout: 0
Test-LaunchReportComplete: 0
Start-Process: 2
Invoke-Expression: 0
New-Item: 3
Set-Content: 1
line_count: 878/452 note: dispatcher has 878 counted lines, launcher has 452 counted lines
```

Interpretation: dispatcher includes dry-run/execute/resume/checkpoint scaffolding, but launcher remains a Start-Process fixed-worker fanout path and writes files even in dry-run.

### 5. Required runtime dependency presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for rel in ['configs/tallow/targets.example.json','scripts/tallow_max_scraper_graphql_json_parallel_v2.tl','scripts/inject_manifest_into_tl.ps1','.tallow-bin/tallow.exe','target/debug/tallow']:
    p=root/rel
    print(f'{rel}: exists={p.exists()} is_file={p.is_file() if p.exists() else False}')
PY
```

Key output:

```text
configs/tallow/targets.example.json: exists=True is_file=True
scripts/tallow_max_scraper_graphql_json_parallel_v2.tl: exists=True is_file=True
scripts/inject_manifest_into_tl.ps1: exists=True is_file=True
.tallow-bin/tallow.exe: exists=True is_file=True
target/debug/tallow: exists=True is_file=True
```

Interpretation: input files/binaries exist, but the default queue/launcher path points at `.tallow-bin\tallow.exe` and PowerShell scripts, not at a Linux-native Python scheduler or `target/debug/tallow` path.

### 6. Launcher report shape extracted from implementation

Command:

```bash
python3 - <<'PY'
from pathlib import Path
text = (Path('/mnt/Personal/Nixe')/'scripts/launch_tallow_parallel.ps1').read_text(encoding='utf-8-sig')
start = text.index('$report = [ordered]@{')
end = text.index('$reportJson', start)
print(text[start:end])
PY
```

Key output:

```powershell
$report = [ordered]@{
        launched_at_utc = $launchedAtUtc
        config_path = $resolvedConfigPath
        config_sha256 = $configFileHash
        binary_path = $resolvedBinaryPath
        binary_sha256 = $binaryHash
        binary_version = $binaryVersionProbe
        script_path = $resolvedScriptPath
        script_sha256 = $scriptHash
        git_commit = $gitCommit
        config_hash = $configHash
        launcher_working_directory = $launcherWorkingDirectory
        workers = $effectiveWorkers
        connections = $effectiveConnections
        preset = $Preset
        timeout_minutes = $TimeoutMinutes
        dry_run = [bool]$DryRun
        timed_out = $timedOut
        launch_root = $launchRoot
        runs = $reportRuns
    }
```

Interpretation: launcher report is not the canonical `docs/architecture/launch-report-schema.md` v1 shape.

### 7. Canonical launch-report key presence comparison

Command:

```bash
python3 - <<'PY'
from pathlib import Path
script = (Path('/mnt/Personal/Nixe')/'scripts/launch_tallow_parallel.ps1').read_text(encoding='utf-8-sig')
required_top = ['schema_version','launch_id','script_path','tallow_bin_path','binary_sha256','binary_version','script_sha256','config_sha256','launcher_working_directory','command','workspace_root','started_at','finished_at','duration_ms','parallel_requested','runs_total','runs','aggregate']
required_run = ['run','run_id','pid','has_exited','exit_code','run_dir','started_at','finished_at','duration_ms','status','summary_exists','csv_exists','full_exists','stdout_exists','stderr_exists','artifact_manifest_exists']
print('launch_report_top_level_presence')
for key in required_top:
    print(f'{key}: {key in script}')
print('launch_report_run_presence')
for key in required_run:
    print(f'{key}: {key in script}')
PY
```

Key output:

```text
launch_report_top_level_presence
schema_version: False
launch_id: False
script_path: True
tallow_bin_path: False
binary_sha256: True
binary_version: True
script_sha256: True
config_sha256: True
launcher_working_directory: True
command: False
workspace_root: False
started_at: False
finished_at: False
duration_ms: False
parallel_requested: False
runs_total: False
runs: True
aggregate: False
launch_report_run_presence
run: True
run_id: False
pid: True
has_exited: True
exit_code: True
run_dir: True
started_at: False
finished_at: False
duration_ms: False
status: False
summary_exists: True
csv_exists: True
full_exists: True
stdout_exists: False
stderr_exists: False
artifact_manifest_exists: False
```

Interpretation: the launcher currently omits many required canonical fields.

### 8. Final scoped status verification after writing this report

Command:

```bash
git -C /mnt/Personal/Nixe status --short -- docs/mega/phase6-adaptive-scheduler-10agent/agent-03-runtime-implementation.md scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md
```

Key output:

```text
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase6-adaptive-scheduler-10agent/agent-03-runtime-implementation.md
?? docs/operations/queue-dispatcher.md
?? docs/qa/launcher-integration-tests.md
?? scripts/launch_tallow_parallel.ps1
?? scripts/queue_dispatcher.ps1
```

Interpretation: my only created/modified file is the assigned report path; the other listed files were already untracked Phase 6 inputs inspected during the audit.

## Files inspected

- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/README.md`
- File discovery under `scripts/`, `tests/`, and `artifacts/phase6/`

## Runtime behavior findings

### `scripts/queue_dispatcher.ps1`

Implemented behavior:

- Accepts `-ManifestPath`, queue/shard/run paths, `-Connections`, `-Workers`, `-TimeoutMinutes`, `-QueueId`, `-StatePath`, `-StopFile`, `-Execute`, `-Resume`, `-Force`, and `-DryRun`.
- Validates fanout with a static guard: fails when `ceil(Connections / Workers) > 100`.
- Reads a JSON manifest with required `targets` array and optional `headers` object.
- Deterministically splits targets into shard manifests and shard configs.
- Writes `queue_state.json`, shard manifests/configs, and `launch_commands.ps1` when not `-DryRun`.
- Emits a JSON dry-run summary and exits before writing queue files when `-DryRun` is set.
- Sequentially executes shards only when `-Execute` is set.
- Uses a `STOP` marker to stop between shards and mark remaining pending shards `deferred`.
- Supports `-Resume` with manifest SHA-256 and shard-size validation.
- Treats a shard as complete only when launcher exit is zero and `launch_report.json` shows all runs exited, exit code zero, `summary_exists`, `csv_exists`, `full_exists`, and no timeout.

Main limitations/risks:

- Still delegates actual execution to `scripts/launch_tallow_parallel.ps1`; it does not replace fixed waves with a scheduler.
- Generated shard commands call `powershell`, not `pwsh`, and default to `.tallow-bin\tallow.exe`; this is not Linux-native.
- Executes generated command strings via `Invoke-Expression`, which is fragile and increases command-injection/path-quoting risk compared with structured invocation.
- Queue state is a single JSON file written with `WriteAllText`; there is no atomic rename, lock file, journal, or corruption recovery.
- No visibility timeout/claim model, no concurrent workers over a durable queue, no per-shard lease, and no in-flight stale recovery beyond rerunning non-completed shards on `-Resume`.
- Resume validates only manifest hash and shard size. It does not validate workers, connections, script path, launcher path, binary path, queue config schema, or command template compatibility.
- On first failed shard, dispatcher marks that shard failed, marks queue failed, writes state, and exits; there is no attempt budget, retry loop, DLQ, or classification.

### `scripts/launch_tallow_parallel.ps1`

Implemented behavior:

- Accepts config/script/binary/output path, preset `10x|50x|100x`, override workers/connections, timeout, and `-DryRun`.
- Derives workers from explicit `-Workers`, config limits, or fixed preset.
- Applies connection-count hints through environment variables for child processes.
- Creates a launch directory and per-run directories.
- Starts `N` fixed workers with `Start-Process` running `tallow run <script>` unless `-DryRun`.
- Waits until workers exit or timeout.
- Writes `launch_report.json` with run completion/artifact-existence booleans.

Main limitations/risks:

- This remains a fixed parallel wave launcher, not an adaptive scheduler.
- `-DryRun` still creates output directories and writes `launch_report.json`; it is not read-only.
- No per-domain concurrency, no adaptive backpressure, no latency/error feedback loop, no retry budget enforcement, and no DLQ.
- Timeout path sets `timed_out` and exits `2`, but does not terminate still-running processes; it reports them as not exited and leaves process lifecycle handling to the OS/operator.
- Launch reports do not match the documented canonical `v1.0.0` schema: missing `schema_version`, `launch_id`, `tallow_bin_path`, `command`, `workspace_root`, `started_at`, `finished_at`, `duration_ms`, `parallel_requested`, `runs_total`, `aggregate`, and several required per-run fields.
- Queue completion checks only `summary/csv/full` booleans, not canonical `status`, aggregate counters, stdout/stderr presence, or artifact manifests.

## Linux-native queue Python status

No `scripts/queue_*.py` files exist. The only queue-named implementation is `scripts/queue_dispatcher.ps1`.

The current scripts and docs are PowerShell-first:

- `docs/operations/queue-dispatcher.md` documents `powershell -NoProfile -ExecutionPolicy Bypass -File ...` commands.
- `queue_dispatcher.ps1` defaults to `.tallow-bin\tallow.exe` and generates `powershell ... launch_tallow_parallel.ps1 ...` commands.
- `launch_tallow_parallel.ps1` uses PowerShell `Start-Process` and `.tallow-bin\tallow.exe` by default.
- This Linux host did not have `pwsh` available, so the PowerShell runtime could not be locally exercised.

Conclusion: Linux-native scheduler implementation is absent.

## Resume/checkpoint support

Present but shallow:

- Queue state schema exists as `tallow.queue.state.v1`.
- Shard statuses include `pending`, `running`, `completed`, `failed`, and `deferred`.
- `-Resume` loads existing state and validates manifest hash plus shard size.
- Completed shards are skipped during execution.
- Completion can be inferred from a previous launch report if all runs exited successfully and expected output artifacts are present.

Gaps:

- No durable lease/visibility timeout.
- No attempt counters or retry history.
- No state journal/atomic update strategy.
- No recovery classification for stale `running` vs failed vs operator-stopped.
- No config compatibility validation beyond manifest hash and shard size.
- No scheduler-level checkpoint tests found.

## DLQ / blocked-target classification support

Not implemented.

Evidence:

- No queue/scheduler tests exist.
- No queue Python exists.
- Dispatcher failure behavior is immediate queue failure on first failed shard.
- No dead-letter queue file/model/schema, no error category mapping, no blocked-target classification, no retry exhaustion path, and no per-target failure persistence are present in the inspected queue runtime.

## Adaptive budget / scheduler support

Not implemented.

What exists:

- Static fanout guard: maximum 100 connections per worker.
- Static `max_retries = 2` in generated shard config defaults.
- Fixed worker count and fixed connection count passed to the launcher.
- Launcher exports connection hints through environment variables.

What is missing:

- No per-domain budget calculation.
- No host/domain grouping.
- No adaptive backpressure from latency, error rate, HTTP status, timeout rate, memory, or queue depth.
- No retry budget by error class.
- No dynamic worker/concurrency adjustment.
- No budget exhaustion behavior or DLQ handoff.

## Safe dry-run/local execution path

Partially present, but not sufficient:

- `queue_dispatcher.ps1 -DryRun` appears designed to avoid writing queue files: it emits JSON and exits before directory/file creation. However, I could not execute it because PowerShell is unavailable on this Linux host.
- `launch_tallow_parallel.ps1 -DryRun` is **not read-only**: it creates a launch directory, per-run directories, and writes `launch_report.json`.
- The documented launcher integration test includes a `Live tiny run` mode that launches a worker and verifies artifacts. That is outside this report-only audit and was not run.
- There is no Python/Linux dry-run command that can be locally exercised without PowerShell.

## Highest implementation risks

1. **Phase objective mismatch**: current queue dispatcher wraps the fixed-wave launcher instead of replacing it with an adaptive scheduler.
2. **Linux-native gap**: no `queue_*.py`; PowerShell runtime unavailable on this Linux host; generated commands use `powershell` and `.exe` defaults.
3. **No durable queue semantics**: single state file and sequential shard loop only; no leases, visibility timeout, atomic state updates, or concurrent queue workers.
4. **No DLQ/error classification**: first shard failure stops the queue; no retry exhaustion or dead-letter path.
5. **No adaptive budget**: static worker/connection values and static fanout guard only.
6. **Report schema drift**: launcher reports do not conform to `docs/architecture/launch-report-schema.md` canonical v1.0.0, weakening checkpoint/resume reliability and downstream observability.
7. **Dry-run side effects**: launcher `-DryRun` writes artifacts, so it is not safe as a read-only validation primitive.
8. **Command execution risk**: dispatcher uses generated string commands plus `Invoke-Expression` instead of structured process invocation.
9. **No tests**: no queue/scheduler tests found, and no `artifacts/phase6` proof artifacts exist.

## Suggested closure criteria for implementation agents

To close BLK-007 for a local durable scheduler proof, runtime implementation should add/verify at minimum:

- Linux-native `scripts/queue_*.py` scheduler/dispatcher entry point.
- Durable queue state model with atomic writes or an append/journal strategy.
- Claim/lease/visibility timeout semantics for in-flight work.
- Checkpoint/resume tests covering interrupted, running, completed, failed, and stopped queues.
- Per-domain adaptive budget calculation and update loop from local synthetic metrics.
- Retry budget by error class and explicit DLQ/blocked-target classification.
- Truly read-only dry-run/plan mode that writes nothing unless an explicit output path is provided.
- Local test suite under `tests/**queue**` and/or `tests/**scheduler**`.
- Launch/report schema alignment with `docs/architecture/launch-report-schema.md` or documented migration compatibility.

## Files created or modified by this agent

Created exactly one report file:

- `docs/mega/phase6-adaptive-scheduler-10agent/agent-03-runtime-implementation.md`
