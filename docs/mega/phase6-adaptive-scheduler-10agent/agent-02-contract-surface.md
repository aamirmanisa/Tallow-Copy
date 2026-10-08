# Phase 6 Agent 02 Contract / Schema / API Surface Audit

Scope: report-only audit for `phase6-adaptive-scheduler` focused on launch report schema, queue state/checkpoint/DLQ contract, scheduler inputs/outputs, Phase 2 request-plan/artifact-manifest compatibility, and missing contract fields needed for phase closure.

Safety boundary: I inspected local files only, ran read-only/local commands only, did not run live external scraping/crawling, did not touch secrets, and did not edit shared source/docs. This report is the only file written.

## Commands run and key outputs

1. `pwd && git rev-parse --show-toplevel && git status --short`
   - Key output: working directory and git root were both `/mnt/Personal/Nixe`.
   - Key output: repository already had many pre-existing modified/deleted/untracked files; the status output was large/truncated by the tool.

2. `python3 - <<'PY' ... list scoped queue/scheduler/contract files ... PY`
   - Key output:
     ```text
     scripts/queue_dispatcher.ps1
     scripts/launch_tallow_parallel.ps1
     docs/operations/queue-dispatcher.md
     docs/qa/launcher-integration-tests.md
     docs/architecture/launch-report-schema.md
     docs/operations/tallow-request-plan-builder.md
     docs/operations/tallow-request-plan-runner.md
     scripts/build_tallow_request_plan.py
     scripts/run_tallow_request_plan.py
     ```
   - Key output: no `scripts/queue_*.py`, no `tests/**queue**`, and no `tests/**scheduler**` files were found by this scoped discovery.

3. `python3 - <<'PY' ... presence scan for schema/report terms ... PY`
   - Key output:
     ```text
     ## scripts/launch_tallow_parallel.ps1
     schema_version: no
     launch_id: no
     launched_at_utc: yes
     ...
     ## scripts/queue_dispatcher.ps1
     schema_version: yes
     queue_id: yes
     status: yes
     shards: yes
     launch_report_path: yes
     tl_path: yes
     ```

4. `command -v pwsh || command -v powershell || true`
   - Key output: empty output; PowerShell was not available in this Linux environment, so I did not run PowerShell validation.

5. `git status --short -- scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md tests docs/mega/phase6-adaptive-scheduler-10agent/agent-02-contract-surface.md`
   - Key output: scoped queue/launcher docs and scripts are currently untracked in this checkout; many unrelated `tests/` files were already modified/untracked before this report.

6. `python3 - <<'PY' ... print observed launch report and queue_state keys with line numbers ... PY`
   - Key launch report output from `scripts/launch_tallow_parallel.ps1:397-417`: `launched_at_utc`, `config_path`, `config_sha256`, `binary_path`, `binary_sha256`, `binary_version`, `script_path`, `script_sha256`, `git_commit`, `config_hash`, `launcher_working_directory`, `workers`, `connections`, `preset`, `timeout_minutes`, `dry_run`, `timed_out`, `launch_root`, `runs`.
   - Key queue state output from `scripts/queue_dispatcher.ps1:730-754`: `schema_version`, `queue_id`, `status`, `dry_run`, `execute`, `resume`, `manifest_path`, `manifest_sha256`, `queue_root`, `state_path`, `stop_file`, `shard_size`, `shard_count`, `target_count`, `workers`, `connections`, `connections_per_worker`, `script_path`, `launcher_path`, `inject_script_path`, `binary_path`, `run_output_root`, `commands_path`, `shards`.
   - Key shard output from `scripts/queue_dispatcher.ps1:714-727`: `shard_id`, `shard_index`, `target_start_index`, `target_count`, `status`, `manifest_path`, `config_path`, `tl_path`, `run_output_root`, `launch_report_path`, `exit_code`, `command`.

7. `python3 - <<'PY' ... print Phase 2 request-plan/report/artifact keys ... PY`
   - Key request-plan output from `scripts/build_tallow_request_plan.py:218-235`: `schema_version=tallow.request_plan.v1`, `manifest_id`, `source_manifest`, `request_count`, `requests`, `legacy_http_batch`, `status_boundary`.
   - Key runner report output from `scripts/run_tallow_request_plan.py:854-900`: `schema_version=tallow.request_plan_run_report.v1`, `passed`, `exit_code`, `dry_run`, `generated_at_utc`, `runner`, `plan`, `mode`, `output`, `summary`, `gates`, `unsupported`, `requests`.
   - Key artifact manifest output from `scripts/run_tallow_request_plan.py:828-838`: `schema_version=tallow.artifact_manifest.v1`, `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`, `files`, `redaction`, `retention`, `replay`.

8. `python3 - <<'PY' ... search DLQ/dead/checkpoint/adaptive/scheduler terms in scoped files ... PY`
   - Key output:
     ```text
     DLQ: no hits
     dead_letter: no hits
     checkpoint: ['docs/operations/queue-dispatcher.md']
     adaptive: no hits
     scheduler: no hits
     ```

## Files inspected

- `docs/architecture/launch-report-schema.md`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/operations/tallow-request-plan-runner.md`
- `scripts/build_tallow_request_plan.py`
- `scripts/run_tallow_request_plan.py`
- `.hermes/project-memory.md` for Phase 2-5 acceptance/status context only

## Executive findings

Phase 6 has a useful starting point for deterministic queue sharding and a documented checkpoint file, but the current contract surface is not yet sufficient to close an adaptive Linux-native scheduler phase.

Highest-priority contract gaps:

1. **Launch report schema drift:** `docs/architecture/launch-report-schema.md` defines canonical `schema_version: "1.0.0"`, `launch_id`, `started_at`, `finished_at`, `duration_ms`, `parallel_requested`, `runs_total`, run `status`, and `aggregate`; the actual `scripts/launch_tallow_parallel.ps1` report writer does not emit those canonical fields.
2. **Queue contract is shard/checkpoint oriented, not scheduler oriented:** `queue_state.json` has planned/running/completed/failed/deferred shard status, but lacks lease, attempt, retry, adaptive concurrency, checkpoint generation, and event-stream semantics.
3. **No DLQ contract exists:** no `DLQ`, `dead_letter`, or equivalent file/schema/API was found in the inspected queue/launcher docs/scripts.
4. **No adaptive scheduler API surface exists yet:** no scheduler tests/files were found; inspected queue files contain no `adaptive` or `scheduler` terms. Current execution is sequential shard dispatch around fixed `Workers`/`Connections` values.
5. **Phase 2 request-plan compatibility is incomplete:** Phase 2 accepted `tallow.request_plan.v1` and `tallow.artifact_manifest.v1` as local/native contracts. Current queue dispatch still routes through TL injection + PowerShell launcher and its shard config only normalizes URL/method/payload/global headers, not full request-plan semantics.

## Launch report schema audit

### Documented contract

`docs/architecture/launch-report-schema.md` declares canonical `launch_report.json` status `v1.0.0` and requires top-level fields including:

- `schema_version`
- `launch_id`
- `script_path`, `script_sha256`
- `tallow_bin_path`, `binary_sha256`, `binary_version`
- `config_sha256`
- `launcher_working_directory`, `command`, `workspace_root`
- `started_at`, `finished_at`, `duration_ms`
- `parallel_requested`, `runs_total`
- `runs[]`
- `aggregate`

It also requires per-run fields including numeric `run`, `run_id`, `pid`, `has_exited`, `exit_code`, `run_dir`, `started_at`, `finished_at`, `duration_ms`, `status`, artifact booleans, and `artifact_manifest_exists`.

### Actual producer surface

`launch_tallow_parallel.ps1` currently writes a report with these observed top-level keys:

- `launched_at_utc`
- `config_path`
- `config_sha256`
- `binary_path`
- `binary_sha256`
- `binary_version`
- `script_path`
- `script_sha256`
- `git_commit`
- `config_hash`
- `launcher_working_directory`
- `workers`
- `connections`
- `preset`
- `timeout_minutes`
- `dry_run`
- `timed_out`
- `launch_root`
- `runs`

Observed per-run keys are `run`, `pid`, `has_exited`, `exit_code`, `run_dir`, `summary_exists`, `csv_exists`, and `full_exists`; `run` is the string run name (`run_01` style), not the documented integer.

### Contract mismatch

The producer is missing canonical required fields from the schema doc:

- `schema_version`
- `launch_id`
- `tallow_bin_path` alias/name alignment; actual uses `binary_path`
- `command`
- `workspace_root`
- `started_at`, `finished_at`, `duration_ms`
- `parallel_requested`, `runs_total`
- `aggregate`
- per-run `run_id`
- per-run timestamps/duration/status
- per-run `stdout_exists`, `stderr_exists`, `artifact_manifest_exists`

The queue dispatcher completion check accepts the actual legacy-like shape (`timed_out`, `runs[].has_exited`, `exit_code`, and summary/csv/full booleans) and does not enforce the canonical launch schema. This means the documented schema is not currently a reliable API contract for scheduler consumers.

### Phase 6 closure implication

Before Phase 6 can close, launch reports should either:

- be migrated to the documented canonical schema, preferably renamed/versioned as `tallow.launch_report.v1`; or
- the schema document should explicitly declare the current PowerShell format as legacy and define a compatibility adapter.

Scheduler code should consume one stable schema, not both implicitly.

## Queue state / checkpoint contract audit

### Documented contract

`docs/operations/queue-dispatcher.md` documents `queue_state.json` with schema version `tallow.queue.state.v1`. Required top-level fields include queue ID/status, manifest path/hash, queue root, state path, stop file, shard/target/worker/connection counts, script/launcher/binary paths, run output root, commands path, and `shards`.

Per-shard fields include `shard_id`, `shard_index`, `target_start_index`, `target_count`, `status`, `manifest_path`, `config_path`, `run_output_root`, `launch_report_path`, `exit_code`, and `command`.

Documented statuses are:

- `pending`
- `running`
- `completed`
- `failed`
- `deferred`

Resume verifies current manifest SHA-256 and shard size, skips completed shards, and can infer completion from a launch report if all runs exited with code 0 and required artifacts exist.

### Actual producer surface

The script produces the documented state plus two notable fields not listed in the docs:

- top-level `inject_script_path`
- per-shard `tl_path`

The state file is rewritten after state transitions and serves as a checkpoint. Completion is inferred from launcher exit code plus `Test-LaunchReportComplete`.

### Contract gaps

The current checkpoint state is deterministic but too thin for an adaptive durable scheduler:

- No `created_at_utc`, `updated_at_utc`, or per-transition timestamps.
- No monotonic `checkpoint_seq`, `state_generation`, or state-file checksum to detect torn/stale writes.
- No explicit atomic-write contract (`write temp -> fsync -> rename`) documented.
- No scheduler identity, host identity, process ID, or lock/lease owner.
- No item lease fields (`lease_owner`, `lease_acquired_at`, `lease_expires_at`, heartbeat).
- No `attempt_count`, `max_attempts`, retry policy, `next_eligible_at`, or backoff state.
- No reason-coded failure fields (`error_kind`, `error_code`, `last_error`, `failed_at_utc`).
- No DLQ link/path/count.
- No aggregate counters embedded in state beyond the final result object printed to stdout.
- No event log / NDJSON stream for durable observability.
- No policy provenance for adaptive decisions.

### Phase 6 closure implication

For Phase 6, `queue_state.json` should be treated as a preliminary checkpoint contract, not the final durable scheduler state contract.

A Phase 6 scheduler state contract should define at minimum:

- `schema_version` such as `tallow.scheduler.queue_state.v1`
- `scheduler_id`, `scheduler_version`, `queue_id`
- `created_at_utc`, `updated_at_utc`, `checkpoint_seq`
- input contract descriptor: `input.kind`, `input.path`, `input.sha256`, `input.schema_version`
- output roots and report paths
- policy block: worker/concurrency limits, adaptive strategy, retry budget, timeout budget, stop/drain behavior
- work item records with stable item IDs, target/request IDs, status, lease, attempt, timing, failure, and artifact links
- aggregate counters by status
- DLQ summary and DLQ path
- local/non-live/live mode and safety gates

## DLQ contract audit

No DLQ/dead-letter queue contract was found in the inspected Phase 6-relevant files. Failed shards currently become `failed` in `queue_state.json`, set overall state to `failed`, write state, and exit `1`. That is a fail-fast queue, not a durable retry/DLQ model.

A Phase 6 DLQ contract should define a file such as `dead_letter_queue.jsonl` or `dlq.json` with entries containing:

- `schema_version`
- `queue_id`, `scheduler_id`
- `item_id` / `shard_id` / `request_id` / `target_id`
- `source_input` path/hash/schema version
- `attempts`, `max_attempts`
- `first_failed_at_utc`, `last_failed_at_utc`
- `failure_kind`, `error_code`, `exit_code`, `timed_out`
- `retryable` / `terminal` classification
- `last_launch_report_path`, `execution_report_path`, `artifact_manifest_path`
- `stdout_path`, `stderr_path` when applicable
- redacted `message` / `details`
- `replay_command` or `replay_descriptor`
- compliance/redaction status

Without a DLQ, Phase 6 cannot claim durable failure isolation or resumable production operations.

## Scheduler input/output API audit

### Current input surface

`queue_dispatcher.ps1` accepts:

- `-ManifestPath`
- `-QueueRoot`
- `-ShardSize`
- `-ScriptPath`
- `-LauncherPath`
- `-InjectScriptPath`
- `-BinaryPath`
- `-RunOutputRoot`
- `-Connections`
- `-Workers`
- `-TimeoutMinutes`
- `-QueueId`
- `-StatePath`
- `-StopFile`
- `-Execute`
- `-Resume`
- `-Force`
- `-DryRun`

It validates a manifest with `targets[]`, computes deterministic shards, emits shard manifests/configs/TL paths, writes launch commands, and optionally executes shards sequentially.

### Current output surface

- `queue_state.json`
- `launch_commands.ps1`
- shard manifests
- shard configs
- generated shard TL paths
- shard launch report path discovered under the shard output root
- final stdout JSON object with `schema_version=tallow.queue.dispatcher.result.v1`

### Missing scheduler API surface

A Linux-native adaptive scheduler should expose an API contract independent of the PowerShell launcher. The current surface is missing:

- canonical scheduler command name/entry point for Linux (`queue_dispatcher.py` or `scheduler` subcommand)
- request-plan input support (`tallow.request_plan.v1`) as a first-class input
- artifact-manifest output support (`tallow.artifact_manifest.v1`) as a first-class output
- adaptive policy input: min/max concurrency, target latency/error windows, backpressure thresholds, per-host/domain limits, retry budgets, cost budgets
- durable resume semantics beyond manifest hash + shard size
- lease/heartbeat model for crashed workers
- explicit non-live/local/mock/live-preflight modes aligned with Phase 2 safety boundaries
- structured exit code contract
- structured events/metrics report
- scheduler final report schema

## Phase 2 request-plan and artifact-manifest compatibility

Phase 2 accepted the following relevant contracts:

- `tallow.request_plan.v1` with `manifest_id`, `source_manifest`, `request_count`, `requests`, `legacy_http_batch`, and `status_boundary`.
- `tallow.request_plan_run_report.v1` with runner metadata, plan hash/schema, mode, output, summary, gates, unsupported records, and requests.
- `tallow.artifact_manifest.v1` with artifact ID, launch/run IDs, generated timestamp, files, redaction, retention, and replay policy.

Current Phase 6 queue/launcher code is not compatible enough with that accepted surface:

1. It still takes a target manifest, not a request-plan artifact, as the canonical executable input.
2. It shards target manifests and creates `tallow.launch.config.v1`, but this launch config is not the Phase 2 request-plan schema.
3. `Normalize-Target` in `queue_dispatcher.ps1` only emits `url`, `method`, and optional `payload` into launcher config targets. Full Phase 2 object target/request semantics such as `target_id`, per-target headers, JSON `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `retry`, and `compliance` are not represented in the config input.
4. `New-ShardManifest` preserves full manifest properties in shard manifest files, but the execution path still injects into TL and launches `tallow run`, not `scripts/run_tallow_request_plan.py` or a native request-plan executor.
5. Launch reports do not link to Phase 2 `request_plan_run_report.v1` reports or `tallow.artifact_manifest.v1` paths/hashes.
6. Queue state records `launch_report_path`, but not `artifact_manifest_path`, `request_plan_path`, `execution_report_path`, or their SHA-256 hashes.

Phase 6 should therefore define request-plan compatibility as a hard contract requirement rather than a best-effort bridge through TL injection.

## Contract fields needed for Phase 6 closure

### Required launch/scheduler report fields

Recommended canonical final report: `tallow.scheduler_report.v1`.

Minimum fields:

- `schema_version`
- `scheduler_id`
- `queue_id`
- `started_at_utc`, `finished_at_utc`, `duration_ms`
- `status` (`completed`, `completed_with_dlq`, `failed`, `stopped`, `dry_run`, `unsupported_fail_closed`)
- `input` object: kind/path/sha256/schema_version/request_count
- `policy` object: concurrency, workers, adaptive strategy, retry, timeouts, network scope
- `checkpoint` object: state path, final checkpoint seq, queue state hash
- `dlq` object: path, count, hash
- `outputs` object: queue state path, events path, metrics path, artifact manifest path
- `summary` object: planned, completed, failed, dlq, deferred, attempts, retries, duration
- `gates` array matching Phase 2 gate style
- `non_claims` / `safety_boundary` for local/mock/live-preflight restrictions

### Required queue item fields

Each work item should include:

- `item_id`
- `item_type` (`request`, `shard`, etc.)
- `request_id` / `target_id` when applicable
- `source_index`
- `status`
- `priority`
- `lease_owner`, `lease_acquired_at_utc`, `lease_expires_at_utc`
- `attempt_count`, `max_attempts`, `next_eligible_at_utc`
- `started_at_utc`, `finished_at_utc`, `duration_ms`
- `last_exit_code`, `last_error_kind`, `last_error_code`
- `launch_report_path` / `execution_report_path`
- `artifact_manifest_path`
- `stdout_path`, `stderr_path` if process-backed
- `input_sha256` / `output_sha256` links where available

### Required adaptive policy fields

- `strategy` (`fixed`, `adaptive_local`, etc.)
- `min_workers`, `max_workers`
- `min_connections`, `max_connections`
- `initial_connections`
- `max_connections_per_worker`
- `target_success_rate` / `max_error_rate`
- `target_latency_ms` / `max_latency_ms`
- `backoff_multiplier`, `cooldown_seconds`
- `per_host_limits` / `domain_limits`
- `retry_budget`
- `stop_on_dlq_threshold`
- `network_scope` aligned with Phase 2 (`local`, `live` preflight-only unless later phases permit execution)

## Recommended closure gates for agent integration

Phase 6 should not close until these contract/API gates are satisfied locally:

1. **Schema drift gate:** actual launcher/scheduler report fields match documented schema, or docs mark old launcher report as legacy and tests validate both producer and adapter.
2. **Queue state schema gate:** queue state validates required durable fields including timestamps, attempts, leases, aggregate counters, input hashes, and artifact links.
3. **DLQ gate:** deterministic local failure fixture writes a DLQ record and final scheduler report references it.
4. **Resume gate:** interrupted local fixture resumes from checkpoint without redoing completed items and without losing failed/DLQ records.
5. **Request-plan compatibility gate:** scheduler accepts `tallow.request_plan.v1` directly or via a documented lossless adapter; no lossy TL downgrade is used for canonical Phase 6 execution.
6. **Artifact manifest gate:** final scheduler output includes `tallow.artifact_manifest.v1` with hashes for queue state, final report, events/metrics, and DLQ.
7. **Linux-native gate:** canonical path runs on Linux without requiring PowerShell or `.tallow-bin\tallow.exe` Windows defaults.
8. **No-live-I/O gate:** local/mock tests prove scheduler behavior without external scraping/crawling.

## Bottom line

Current queue dispatch work is useful but is best classified as a deterministic PowerShell shard dispatcher with a basic checkpoint. It is not yet the canonical Phase 6 adaptive scheduler contract. The most important next step is to define and implement Linux-native scheduler/report/queue/DLQ schemas that directly consume Phase 2 request plans and emit Phase 2-compatible artifact manifests, while treating the current PowerShell launch report as a legacy compatibility input until its schema drift is resolved.
