# Agent 08 — Integration Design / Smallest Closure Slice

Phase: `phase6-adaptive-scheduler` — Adaptive scheduler, durable queue, checkpoints, and resume  
Role: `integration-design-smallest-closure-slice`  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; this pass wrote only this assigned report file and did not edit shared source/docs/artifacts.

## Executive summary

The smallest truthful Phase 6 closure slice is **a Linux-native local/mock adaptive queue scheduler proof**, not a production/live queue rollout and not a rewrite of the existing PowerShell launcher stack.

Recommended serial integration decision:

1. Add one new Linux-native scheduler script, `scripts/queue_scheduler.py`.
2. Add one focused Python test module, `tests/test_phase6_queue_scheduler.py`.
3. Generate one deterministic local/mock artifact packet under `artifacts/phase6/adaptive-scheduler-local/`.
4. Update only the scoped queue/launcher docs and Phase 6 status docs after gates and independent QA pass.
5. Leave `scripts/queue_dispatcher.ps1` and `scripts/launch_tallow_parallel.ps1` as legacy/compatibility surfaces unless a gate proves a minimal doc/schema alignment fix is required.

The closure claim should be narrow:

> Phase 6 proves a Linux-native local scheduler can consume a request plan, create durable per-target/per-domain queue state, compute adaptive budgets, checkpoint every transition, resume idempotently, classify blocked/dead-letter targets, execute only local/mock work, and emit verifiable artifacts. It does not claim live external scraping, production queue rollout, distributed workers, destructive queue purge support, PowerShell/Windows support, benchmark performance, secrets/vault integration, or deployment readiness.

## Current inspected state

### Existing queue/launcher implementation

- `scripts/queue_dispatcher.ps1` exists and is a deterministic shard planner/serial executor around the PowerShell launcher.
  - It shards a manifest, writes `queue_state.json`, per-shard manifests/configs, generated `.tl` paths, and `launch_commands.ps1`.
  - It has checkpoint/resume basics: manifest hash and shard-size checks, completed shard skip, stop-file handling, and shard status transitions.
  - It is not an adaptive Linux scheduler: it is PowerShell, emits commands containing `powershell`, defaults to `.tallow-bin\tallow.exe`, uses `Invoke-Expression`, and runs shards serially through `scripts/launch_tallow_parallel.ps1`.
  - It has a simple fanout guard (`connections_per_worker <= 100`) but no per-domain adaptive concurrency/budget state, no durable task leases, no target-level retry/DLQ model, and no local/mock scheduler tests.

- `scripts/launch_tallow_parallel.ps1` exists and is a fixed worker launcher.
  - It creates `parallel<N>_<timestamp>` launch roots, starts N workers, waits until timeout, and writes `launch_report.json`.
  - Its report is useful but does not match the canonical shape documented in `docs/architecture/launch-report-schema.md`: the current script does not emit `schema_version`, `launch_id`, `started_at`, `finished_at`, `duration_ms`, `parallel_requested`, `runs_total`, `aggregate`, `artifact_manifest_exists`, `stdout_exists`, or `stderr_exists` as documented canonical fields.
  - Treat schema alignment as a later/optional compatibility fix, not the smallest Phase 6 path.

- `scripts/launcher_integration_test.ps1` exists but asserts the current legacy report fields and includes a live tiny run. It is PowerShell-oriented and is not the Linux-native Phase 6 gate.

### Existing docs/status

- `docs/operations/queue-dispatcher.md` accurately describes the existing PowerShell dispatcher: deterministic sharding, checkpoint file, stop marker, and unsafe fanout guard. It should be updated after integration to mark that script as legacy/compatibility and point Linux/CachyOS operators at the new scheduler proof.
- `docs/qa/launcher-integration-tests.md` documents PowerShell dry-run plus live tiny launcher checks. It should not become the Phase 6 acceptance gate because Phase 6 forbids live external scraping/crawling and targets Linux-native execution.
- `docs/architecture/launch-report-schema.md` documents a canonical launch schema that current `launch_tallow_parallel.ps1` does not emit. For Phase 6, avoid making scheduler acceptance depend on fixing all legacy launcher schema drift.
- `.hermes/project-memory.md`, `docs/mega/tallow-1000x-blocker-register.md`, and `docs/mega/phase-autopilot-runbook.md` all preserve the Phase 6 boundary: local durable scheduling proof; no production queue against real targets by default.

### Existing tests/artifacts gaps

- No `scripts/queue_*.py` files currently exist.
- No `tests/**queue**` or `tests/**scheduler**` files currently exist.
- The Phase 6 report directory currently contains only `README.md` and `preflight-git-status-short.txt` before this report.
- Useful prior local/mock substrate exists from Phase 2:
  - `scripts/run_tallow_request_plan.py` can run `tallow.request_plan.v1` with local loopback rewriting via `--mock-base-url`.
  - It is sequential today; its `--concurrency` flag is explicitly reserved for future parallel execution.
  - Existing local/mock artifacts under `artifacts/phase2/request-plan-runs/` prove GET, POST GraphQL metadata, retry, redaction, and artifact manifest behavior without live external I/O.

## Smallest serial integration design

### Files to add/change

Implement the smallest closure with these files only:

1. `scripts/queue_scheduler.py` — new Linux-native scheduler.
2. `tests/test_phase6_queue_scheduler.py` — new focused unit/local integration tests.
3. `artifacts/phase6/adaptive-scheduler-local/**` — generated proof artifacts.
4. `docs/operations/queue-dispatcher.md` — after gates, add Linux scheduler section and mark PowerShell dispatcher as legacy/compatibility.
5. `docs/qa/launcher-integration-tests.md` — after gates, clarify that PowerShell launcher tests are not Phase 6 acceptance gates.
6. `docs/architecture/launch-report-schema.md` — after gates, either add a short `queue_run_report` subsection or explicitly separate legacy launcher reports from scheduler reports.
7. `docs/mega/phase6-adaptive-scheduler-10agent/final-integration-report.md` — after implementation.
8. Shared status files only after final independent QA PASS: `.hermes/project-memory.md`, `docs/mega/tallow-1000x-blocker-register.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-phase-execution-log.md`.

Do **not** modify `scripts/run_tallow_request_plan.py` in this phase unless the allowed scope is explicitly expanded. The scheduler can call it as an existing black-box local runner.

### Scheduler contract

`queue_scheduler.py` should be stdlib-only Python and should expose a small CLI:

```bash
python3 scripts/queue_scheduler.py \
  --plan artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json \
  --state artifacts/phase6/adaptive-scheduler-local/queue_state.json \
  --output-dir artifacts/phase6/adaptive-scheduler-local \
  --network-scope local \
  --mock-base-url http://127.0.0.1:<port> \
  --max-attempts 2
```

Recommended options:

- `--plan`: input `tallow.request_plan.v1`.
- `--state`: durable scheduler state path.
- `--output-dir`: artifact root.
- `--network-scope`: initially `local` only for execution; `live` must fail closed unless a future phase adds a zero-I/O preflight mode.
- `--mock-base-url`: required for local execution of non-loopback plan URLs.
- `--dry-run`: classify, budget, and write reports without invoking the runner.
- `--resume`: reuse an existing state file and skip completed jobs.
- `--max-attempts`: bounded attempts before DLQ.
- `--global-concurrency`: deterministic scheduler budget input; for the first slice this may affect scheduling decisions/reporting even if local execution remains serial.
- `--default-domain-concurrency`: default per-domain cap.
- `--fail-on-blocked`: return non-zero if any job is blocked or DLQ.

State schema should be versioned, deterministic, and atomically written:

```json
{
  "schema_version": "tallow.queue.scheduler_state.v1",
  "scheduler_version": "phase6-adaptive-scheduler-v0",
  "plan": {
    "path": "...",
    "sha256": "...",
    "schema_version": "tallow.request_plan.v1",
    "manifest_id": "...",
    "request_count": 3
  },
  "status": "pending|running|completed|failed|blocked",
  "network_scope": "local",
  "budgets": {
    "global_concurrency": 2,
    "domains": {
      "example.com": {
        "cap": 1,
        "current": 1,
        "successes": 0,
        "throttles": 0,
        "failures": 0,
        "next_allowed_at_utc": null
      }
    }
  },
  "jobs": [
    {
      "job_id": "job_0000_<stable-hash>",
      "request_index": 0,
      "target_id": "local_status",
      "domain": "example.com",
      "status": "pending|running|completed|blocked|failed|dead_letter",
      "attempts": 0,
      "max_attempts": 2,
      "last_error_kind": null,
      "blocked_reasons": [],
      "job_plan_path": "...",
      "execution_report_path": null,
      "artifact_manifest_path": null
    }
  ],
  "checkpoints": [
    {
      "sequence": 1,
      "event": "state_initialized",
      "written_at_utc": "...",
      "sha256": "..."
    }
  ]
}
```

A separate run report should summarize final results:

```json
{
  "schema_version": "tallow.queue.scheduler_run_report.v1",
  "passed": true,
  "exit_code": 0,
  "summary": {
    "planned": 3,
    "completed": 3,
    "blocked": 0,
    "dead_letter": 0,
    "attempts": 4
  },
  "state_path": "artifacts/phase6/adaptive-scheduler-local/queue_state.json",
  "dead_letter_path": "artifacts/phase6/adaptive-scheduler-local/dead_letter.jsonl",
  "non_claims": {
    "live_external_scraping": false,
    "production_queue_ready": false,
    "distributed_workers": false,
    "destructive_purge_supported": false,
    "windows_support": false
  }
}
```

### Adaptive behavior for the first truthful slice

Keep the adaptive model simple and testable:

- Derive domain from each request URL.
- Initial per-domain cap = min(`--default-domain-concurrency`, policy/rate-limit cap if present, `--global-concurrency`).
- On local/mock success: increment success counter; optionally raise `current` by 1 up to cap after N successes.
- On HTTP 429 or retryable HTTP 5xx: increment throttle/failure counters and lower `current` to 1; set `next_allowed_at_utc` deterministically from configured backoff.
- On unsupported semantics from the runner (exit `2`, unsupported records, policy failure): mark job `blocked`, not retryable.
- On repeated execution failure through `--max-attempts`: mark `dead_letter` and append a redacted JSONL entry.
- Checkpoint after initialization, before each job attempt, after each job attempt, after every blocked/DLQ transition, and at final status.

This is enough to replace “fixed parallel waves” with a tested scheduler model locally without pretending to be a distributed production queue.

## TDD order

### 1. Red: no Linux scheduler exists

Add `tests/test_phase6_queue_scheduler.py` with a first test asserting the CLI exists and can print `--help` without importing non-stdlib dependencies.

Expected initial failure: `scripts/queue_scheduler.py` missing.

### 2. Green: CLI and plan classification

Implement plan loading/classification only:

- parse `tallow.request_plan.v1`;
- compute plan SHA-256;
- create stable job IDs from request index + target ID + URL hash;
- derive domains;
- reject `--network-scope live` for execution.

Gate:

```bash
python3 -B -m unittest tests.test_phase6_queue_scheduler.QueueSchedulerShapeTests -v
```

### 3. Red/green: durable state and atomic checkpoints

Tests:

- state initializes with schema version, plan hash, jobs, budgets, and checkpoint list;
- state write is atomic enough for local proof: write temp file then replace;
- `--resume` with same plan hash skips completed jobs;
- `--resume` with changed plan hash fails closed.

### 4. Red/green: adaptive per-domain budgets

Tests:

- multiple requests for one domain share a per-domain budget;
- successes update counters without exceeding cap;
- local 429/5xx outcomes reduce current budget and set backoff metadata;
- unrelated domains keep independent counters.

This can be tested without real network by feeding synthetic runner result rows into pure budget-update functions.

### 5. Red/green: local/mock execution through existing runner

Tests should start a loopback `ThreadingHTTPServer` inside the test process, then invoke the scheduler with `--mock-base-url` pointing at that server and the Phase 2 local request plan shape.

Expected proof:

- 3 jobs planned;
- GET succeeds once;
- GraphQL POST succeeds once and report redacts/hash-summarizes variables through the runner;
- retry case attempts 500 then 200;
- final scheduler summary has `completed=3`, `blocked=0`, `dead_letter=0`, `attempts=4`.

### 6. Red/green: blocked and DLQ classification

Tests:

- unsupported browser fallback/auth/HAR/screenshot plan row becomes `blocked` with runner unsupported reason and is not retried;
- a local server that always fails causes job attempts to reach `max_attempts` and then moves to `dead_letter`;
- `dead_letter.jsonl` is redacted and contains target ID, request index, error kind, attempts, and report path, not raw body/secrets.

### 7. Artifact packet generation

Create or update a local artifact-generation test/helper that writes:

- `artifacts/phase6/adaptive-scheduler-local/queue_state.json`
- `artifacts/phase6/adaptive-scheduler-local/queue_run_report.json`
- `artifacts/phase6/adaptive-scheduler-local/jobs/<job_id>/request_plan.v1.json`
- `artifacts/phase6/adaptive-scheduler-local/jobs/<job_id>/execution_report.json`
- `artifacts/phase6/adaptive-scheduler-local/jobs/<job_id>/artifact_manifest.json`
- `artifacts/phase6/adaptive-scheduler-local/dead_letter.jsonl` (empty or fixture-populated depending on final test packet)
- `artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json`

The artifact manifest must hash/check every final file and include Phase 6 non-claims.

### 8. Docs/status after gates and QA only

Update docs only after the focused gates pass. Shared status files should wait for final independent QA PASS.

## Exact gate recommendation

Minimum serial-integration gates:

```bash
python3 -B -m unittest tests.test_phase6_queue_scheduler -v
python3 scripts/queue_scheduler.py \
  --plan artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json \
  --state artifacts/phase6/adaptive-scheduler-local/queue_state.json \
  --output-dir artifacts/phase6/adaptive-scheduler-local \
  --dry-run
python3 -m json.tool artifacts/phase6/adaptive-scheduler-local/queue_state.json >/dev/null
python3 -m json.tool artifacts/phase6/adaptive-scheduler-local/queue_run_report.json >/dev/null
python3 -m json.tool artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json >/dev/null
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Artifact integrity gate:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
repo = Path('/mnt/Personal/Nixe')
manifest = json.loads((repo/'artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json').read_text())
items = manifest.get('files') or manifest.get('items') or []
for item in items:
    rel = item['path']
    path = repo / rel
    data = path.read_bytes()
    expected_size = item.get('size_bytes', item.get('bytes'))
    assert expected_size == len(data), rel
    assert item['sha256'] == hashlib.sha256(data).hexdigest(), rel
print('phase6 artifact manifest integrity ok')
PY
```

Optional, if the implementation exposes a self-contained local fixture mode or the test suite writes the proof artifact packet:

```bash
python3 -B -m unittest tests.test_phase6_queue_scheduler.QueueSchedulerLocalExecutionProof -v
```

Expected results:

- unit/local integration tests pass;
- scheduler dry-run writes deterministic state/report artifacts;
- local/mock execution proof passes without external network;
- resume proof skips completed jobs and rejects plan hash mismatch;
- unsupported semantics are blocked, not retried forever;
- repeated local failures move to DLQ after bounded attempts;
- artifact manifest hash-check passes;
- Phase 1 smoke ladder remains green;
- final independent QA confirms no live external scraping, no secrets, no destructive queue purge, no deploy, no Windows scope.

## Rollback plan

If the slice fails, rollback is small and should not touch unrelated dirty work:

1. Remove `scripts/queue_scheduler.py`.
2. Remove `tests/test_phase6_queue_scheduler.py`.
3. Remove only Phase 6-generated artifacts under `artifacts/phase6/adaptive-scheduler-local/` after confirming they are from the failed slice.
4. Revert only Phase 6 additions in `docs/operations/queue-dispatcher.md`, `docs/qa/launcher-integration-tests.md`, and `docs/architecture/launch-report-schema.md`.
5. Do not reset/clean the repository broadly.
6. Do not modify `.hermes/project-memory.md` or shared status docs unless final QA had already accepted the slice; if it had, add a follow-up blocker report instead of erasing history.

## Stop conditions / do-not-cross lines

Stop and write a blocker report instead of broadening if closure requires any of these:

- live external scraping/crawling;
- real target production queue execution;
- credentials, cookies, auth refs, vault config, or secret material;
- destructive queue purge/data rewrite commands;
- distributed worker leases, daemon/service installation, cron/systemd enablement, deploys, tags, package publishing, or remote service changes;
- paid benchmarks or performance claims;
- Windows/PowerShell support as the canonical path;
- editing outside the allowed scope;
- modifying `scripts/run_tallow_request_plan.py` or Rust runtime files without explicit scope expansion;
- claiming production compliance/legal approval.

## Non-claims for final Phase 6 wording

This slice must not claim:

- production/live adaptive scheduler rollout;
- execution against real external targets;
- replacement/removal of all fixed-wave scripts;
- distributed queue correctness across multiple processes/hosts;
- persistent daemon/service supervision;
- destructive queue purges or data migrations;
- vault-backed auth or credentialed sessions;
- browser fallback execution, screenshots, HAR, or live DOM capture;
- benchmark superiority or throughput claims;
- deploy/release readiness;
- Windows support.

## Commands run in this Agent 08 pass

Only safe local/read-only shell commands were run. File inspection was also performed with read/search tools.

### 1. Repo preflight/status

Command:

```bash
pwd && git status --short --branch
```

Key output:

```text
/mnt/Personal/Nixe
## master
... very large dirty worktree output, truncated by tool ...
```

Important observation: the repository is heavily dirty; do not use broad reset/checkout/clean commands.

### 2. Scoped status for allowed/relevant paths

Command:

```bash
git status --short -- scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 scripts/launcher_integration_test.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md docs/mega/phase6-adaptive-scheduler-10agent .hermes/project-memory.md tests
```

Output:

```text
M tests/browser_codegen_integration.rs
 M tests/compiler_bench.rs
 M tests/fixtures/copy_dir.tl
 M tests/fixtures/copy_single.tl
 M tests/fixtures/filter_test.tl
 M tests/fixtures/stdlib_codegen_test.tl
 M tests/fuzz_safety.rs
 M tests/perf_binary_startup.rs
 M tests/perf_install.rs
 M tests/pkg_archive.rs
 M tests/pkg_cache.rs
 M tests/pkg_cli.rs
 M tests/pkg_import.rs
 M tests/pkg_lockfile.rs
 M tests/pkg_manifest.rs
 M tests/pkg_registry.rs
 M tests/pkg_resolver.rs
 M tests/stdlib_dispatch.rs
 M tests/stdlib_fs.rs
 M tests/stdlib_json.rs
 M tests/stdlib_math_env.rs
 M tests/stdlib_rand.rs
 M tests/stdlib_time_log.rs
?? .hermes/project-memory.md
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase6-adaptive-scheduler-10agent/
?? docs/operations/queue-dispatcher.md
?? docs/qa/launcher-integration-tests.md
?? scripts/launch_tallow_parallel.ps1
?? scripts/launcher_integration_test.ps1
?? scripts/queue_dispatcher.ps1
?? tests/AGENTS.override.md
?? tests/__pycache__/
?? tests/browser_contracts.rs
?? tests/browser_fallback_service.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/copy_engine_basic.rs
?? tests/copy_engine_contract.rs
?? tests/extraction_rows.rs
?? tests/perf_copy_engine.rs
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase2_request_plan_runner.py
?? tests/test_phase2_stdlib_surface_manifest.py
?? tests/test_phase5_extraction_rows.py
```

### 3. PowerShell availability / Python version

Command:

```bash
command -v pwsh || true; command -v powershell || true; python3 --version
```

Output:

```text
Python 3.11.14
```

Observation: no `pwsh` or `powershell` path was printed, so PowerShell tests/scripts were not runnable in this Linux environment during this report-only pass.

### 4. Relevant file inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
patterns = ['scripts/queue_*.py','scripts/queue_*.ps1','scripts/launch_tallow_parallel.ps1','tests/**/test*queue*','tests/**/*queue*','tests/**/test*scheduler*','tests/**/*scheduler*','docs/mega/phase6-adaptive-scheduler-10agent/*']
for pat in patterns:
    matches = sorted(root.glob(pat))
    print(f'{pat}: {len(matches)}')
    for p in matches[:20]:
        print('  ' + str(p.relative_to(root)))
PY
```

Output:

```text
scripts/queue_*.py: 0
scripts/queue_*.ps1: 1
  scripts/queue_dispatcher.ps1
scripts/launch_tallow_parallel.ps1: 1
  scripts/launch_tallow_parallel.ps1
tests/**/test*queue*: 0
tests/**/*queue*: 0
tests/**/test*scheduler*: 0
tests/**/*scheduler*: 0
docs/mega/phase6-adaptive-scheduler-10agent/*: 2
  docs/mega/phase6-adaptive-scheduler-10agent/README.md
  docs/mega/phase6-adaptive-scheduler-10agent/preflight-git-status-short.txt
```

## Key inspected files

Read/search inspection covered:

- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `scripts/launcher_integration_test.ps1`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/README.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/preflight-git-status-short.txt`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/phase-autopilot-runbook.md`
- `scripts/run_tallow_request_plan.py`
- `tests/test_phase2_request_plan_runner.py`
- `artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`

No live external scraping/crawling, secrets access, destructive queue actions, deployments, paid benchmarks, or Windows support work were performed.
