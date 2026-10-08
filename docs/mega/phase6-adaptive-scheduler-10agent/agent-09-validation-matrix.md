# Phase 6 Agent 09 — Validation Matrix

Phase: `phase6-adaptive-scheduler` — adaptive scheduler, durable queue, checkpoints, and resume  
Scope: report-only validation matrix.  
Repository: `/mnt/Personal/Nixe`  
Agent output: `docs/mega/phase6-adaptive-scheduler-10agent/agent-09-validation-matrix.md`

## Executive verdict

**BLK-007 remains open for the current repository state.** The inspected Phase 6 surface still has a PowerShell-only queue dispatcher (`scripts/queue_dispatcher.ps1`) and no Linux-native `scripts/queue_*.py`, no `tests/**queue**`, no `tests/**scheduler**`, and no `artifacts/phase6/**`. The existing dispatcher provides useful deterministic shard/checkpoint concepts, but it is not a Linux-native adaptive scheduler and does not close the Phase 6 completion boundary.

Required regression-gate feasibility:

- `python3 -m py_compile scripts/*.py`: **feasible and passed** when run with `PYTHONPYCACHEPREFIX` redirected to `/tmp` to avoid repo `__pycache__` writes. Canonical gate should be run normally by the integration/QA pass if repo writes are allowed.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`: **feasible, but not executed by this report-only agent** because the script writes `artifacts/phase1/phase1_smoke_ladder_report.json` and invokes `cargo check --locked`; both are outside a strict read-only/report-only run. Current prerequisite checks pass, and the existing Phase 1 report already records `passed=True`, `summary={'pass': 14, 'warn': 0, 'fail': 0}`, `active_blockers=[]`.

## Commands run and key outputs

All commands were local-only. No live scraping/crawling, secrets, vault config, destructive queue rewrites, deploy/publish, or remote changes were performed.

| # | Command | Key output / result |
|---:|---|---|
| 1 | `git status --short -- docs/mega/phase6-adaptive-scheduler-10agent scripts tests docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md artifacts/phase6 .hermes/project-memory.md \| head -200` | Worktree is intentionally dirty. Relevant excerpts: `?? docs/mega/phase6-adaptive-scheduler-10agent/`, `?? docs/operations/queue-dispatcher.md`, `?? docs/qa/launcher-integration-tests.md`, `?? docs/architecture/launch-report-schema.md`, `?? scripts/queue_dispatcher.ps1`, `?? scripts/__pycache__/`, `?? tests/__pycache__/`; many unrelated dirty/untracked entries also exist. |
| 2 | `tmpdir=$(mktemp -d); printf 'x=1\n' > "$tmpdir/a.py"; PYTHONDONTWRITEBYTECODE=1 python3 -m py_compile "$tmpdir"/*.py; test ! -d "$tmpdir/__pycache__"; rc=$?; rm -rf "$tmpdir"; exit $rc` | Exit `1`. Confirms `PYTHONDONTWRITEBYTECODE=1` is **not sufficient** to keep `py_compile` from writing `__pycache__`; use `PYTHONPYCACHEPREFIX` for report-only-safe compile checks. |
| 3 | `command -v pwsh || command -v powershell || true` | Empty output, exit `0`: neither `pwsh` nor `powershell` is available on this Linux host. |
| 4 | `python3 --version && cargo --version && rustc --version && if [ -x target/debug/tallow ]; then target/debug/tallow --version; else printf 'target/debug/tallow missing or not executable\n'; exit 3; fi` | `Python 3.11.14`; `cargo 1.96.0 (30a34c682 2026-05-25)`; `rustc 1.96.0 (ac68faa20 2026-05-25)`; `tallow 0.4.0`. |
| 5 | `tmp_pycache=$(mktemp -d /tmp/phase6-agent09-pycache.XXXXXX); PYTHONPYCACHEPREFIX="$tmp_pycache" python3 -m py_compile scripts/*.py; rc=$?; printf 'py_compile_exit=%s\npycache_prefix=%s\n' "$rc" "$tmp_pycache"; rm -rf "$tmp_pycache"; exit "$rc"` | `py_compile_exit=0`; pycache prefix under `/tmp/phase6-agent09-pycache.*`; temp cache removed. |
| 6 | `python3 - <<'PY' ... root.glob(...) ... PY` | Discovery counts: `queue_py: 0`; `queue_ps1: 1` (`scripts/queue_dispatcher.ps1`); `scheduler_tests: 0`; `queue_tests: 0`; `phase6_artifacts: 0`. |
| 7 | `python3 scripts/phase1_smoke_ladder.py --help \| sed -n '1,40p'` | Help confirms flags: `--report-path`, `--skip-build`, `--skip-targeted-tests`. The canonical command without `--report-path` writes the default report under `artifacts/phase1`. |
| 8 | `python3 - <<'PY' ... json.loads(Path('artifacts/phase1/phase1_smoke_ladder_report.json').read_text()) ... PY` | Existing report: `existing_phase1_report_passed=True`; `existing_phase1_report_summary={'pass': 14, 'warn': 0, 'fail': 0}`; `existing_phase1_report_active_blockers=[]`; `finished_at=2026-06-13T04:05:19.839456+00:00`. |

Additional inspection was performed with read-only file/search tools over:

- `docs/mega/phase6-adaptive-scheduler-10agent/README.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `scripts/phase1_smoke_ladder.py`
- `artifacts/phase1/phase1_smoke_ladder_report.json`
- `.hermes/project-memory.md`

## Current surface inventory

| Surface | Current evidence | Validation implication |
|---|---|---|
| Linux-native queue scheduler scripts | `scripts/queue_*.py`: **0 files** | Missing canonical Linux-native implementation for Phase 6. |
| Legacy/PowerShell queue dispatcher | `scripts/queue_dispatcher.ps1`: present | Useful shard/checkpoint seed design, but not Linux-native and not runnable here without PowerShell. |
| Launcher | `scripts/launch_tallow_parallel.ps1`: present | Still fixed-worker/fixed-preset PowerShell launcher; not the canonical adaptive production path. |
| Queue/scheduler tests | `tests/**/*queue*`: **0**; `tests/**/*scheduler*`: **0** | No local regression suite exists for queue, adaptive scheduling, checkpoint/resume, or DLQ behavior. |
| Phase 6 artifacts | `artifacts/phase6/**/*`: **0** | No Phase 6 proof artifacts yet. |
| Queue docs | `docs/operations/queue-dispatcher.md`: present | Documents PowerShell dispatcher, shard state, STOP file, resume by manifest SHA and shard size. Needs Linux-native scheduler docs after integration. |
| Launch report schema docs | `docs/architecture/launch-report-schema.md`: present | Defines canonical `v1.0.0` shape, but current launcher output does not fully match it. |
| Phase 1 regression substrate | `scripts/phase1_smoke_ladder.py`: present | Feasible after integration; report-only pass should avoid executing its write/cargo side effects. |

## Validation matrix

| ID | Phase 6 requirement / acceptance target | Evidence to inspect or command to run | Expected output after Phase 6 integration | Current observed output | Acceptance criteria | Current status / blockers |
|---|---|---|---|---|---|---|
| V-01 | Replace fixed parallel waves with canonical Linux-native scheduler | `python3 - <<'PY' ... glob('scripts/queue_*.py') ... PY`; inspect `scripts/launch_tallow_parallel.ps1` | At least one Linux-native scheduler entrypoint such as `scripts/queue_scheduler.py` / `scripts/queue_dispatcher.py`; docs identify it as canonical local production path; PowerShell fixed waves are legacy/demo only. | `queue_py: 0`; only `scripts/queue_dispatcher.ps1` exists; `pwsh`/`powershell` absent. | Linux command runs on CachyOS with `python3`, no PowerShell dependency for Phase 6 proof. | **Fail / BLK-007 open**. |
| V-02 | Durable queue state model | Proposed: `python3 scripts/queue_scheduler.py --request-plan <local fixture> --queue-root artifacts/phase6/<run> --dry-run`; inspect `queue_state.json` | `tallow.queue.state.v1` or newer with queue id, target/job ids, leases, attempts, status, priority/defer reason, domain budget, checkpoint metadata, immutable input hash, and resume fingerprint. | PowerShell state has `tallow.queue.state.v1`, shard statuses, manifest SHA, shard size, worker/connection fields. No Linux artifact generated. | State is produced by Linux scheduler, schema/versioned, deterministic, and validated by tests. | **Partial seed only**; missing Linux proof/tests. |
| V-03 | Checkpoint/resume proof | Proposed tests: `python3 -m unittest tests.test_queue_scheduler_resume -v`; proposed commands: run local fixture, interrupt/STOP, resume | Resume skips completed work, requeues leased/stale/incomplete work, rejects incompatible input/config changes, emits proof artifact. | PS1 resume checks only manifest SHA and shard size; docs say completed shards skipped; no queue tests. | Resume fingerprint includes execution-affecting inputs: request plan/source hash, scheduler version, workers/budgets, binary/script paths if applicable, artifact policy, mock/live scope, and schema version. | **Fail for Phase 6 closure**; PS1 behavior is under-specified. |
| V-04 | Adaptive per-domain budget calculation | Proposed: `python3 scripts/queue_scheduler.py --plan-only --request-plan <fixture> --report artifacts/phase6/.../scheduler_plan.json`; tests cover mixed domains | Plan groups jobs by domain/origin and assigns/adapts concurrency/rate budgets based on policy, observed failures, 429/5xx, latency blowout, robots/policy blocks, and budget caps. | Current PS1 has fixed `Workers`, `Connections`, and `connections_per_worker`; safety cap only blocks >100 connections/worker. | Deterministic local/mock proof shows per-domain budgets differ and change according to simulated signals without external I/O. | **Missing**. |
| V-05 | Durable workers / lease-ack-visibility semantics | Proposed unit test: lease N jobs, ack some, expire lease, resume | Queue supports `pending`, `leased/running`, `succeeded`, `failed`, `deferred`, `blocked`, `dlq`; lease expiry/reclaim is deterministic. | PS1 is serial shard command execution; no lease/ack/visibility timeout model. | Tests prove no duplicate completion for same job id and stale leases return to queue or DLQ according to policy. | **Missing**. |
| V-06 | DLQ and blocked-target classification | Proposed unit tests over local/mock failures: DNS, timeout, 429, 403/robots, validation, unsupported browser/auth | Failed/blocked jobs emit `dlq.jsonl` or state section with canonical error taxonomy, retryable/replayable flags, attempts, next action, and safe redaction. | No Phase 6 DLQ artifact; PS1 marks shard `failed` but does not classify per-target failures. | DLQ entries are local, deterministic, non-secret, and compatible with Phase 2/5 taxonomy and artifacts. | **Missing**. |
| V-07 | Local execution model only; no live scraping | Commands should use local/mock fixtures and `--network-scope mock/local`; no external URLs unless blocked at preflight | Scheduler proof executes zero live external network I/O. Any live scope requires explicit policy preflight and remains unclaimed. | This report did not run external I/O. Existing queue docs/examples use `configs/tallow/targets.example.json`; Phase 6 local fixtures absent. | Tests fail closed on live/external scope by default. | **Acceptance target clear; implementation missing**. |
| V-08 | Artifact bundle and observability | Proposed: inspect `artifacts/phase6/<proof>/artifact_manifest.json`, `queue_state.json`, `scheduler_report.json`, `dlq.jsonl`, `metrics.json` | Phase 6 artifact manifest hash-checks all emitted local proof files; report summarizes queue totals, retries, budget decisions, DLQ counts, resume events, and non-claims. | `phase6_artifacts: 0`. | Artifact manifest uses stable schema and SHA-256s; report can be independently verified. | **Missing**. |
| V-09 | Launch report schema compatibility | Inspect `docs/architecture/launch-report-schema.md`; inspect `scripts/launch_tallow_parallel.ps1` | New scheduler either emits canonical launch/scheduler report schema or explicitly maps legacy launcher reports into canonical fields. | Docs require `schema_version`, `launch_id`, `parallel_requested`, `runs_total`, `aggregate`, and per-run `run_id/status/artifact_manifest_exists`; current launcher writes a simpler report with `launched_at_utc`, `workers`, `connections`, `runs`, and no canonical `schema_version`/`aggregate`. | Phase 6 local proof validates canonical report shape or documents a migration shim. | **Partial / schema drift**. |
| V-10 | Queue dispatcher docs reflect canonical path | Inspect `docs/operations/queue-dispatcher.md` after integration | Docs describe Linux-native commands first, PowerShell as legacy/non-canonical if retained, resume/DLQ/local proof commands, and no Windows claims. | Current docs are PowerShell-only and discuss `powershell -NoProfile ... queue_dispatcher.ps1`. | Operator can reproduce local proof on Linux/CachyOS with `python3` only. | **Fail for target platform**. |
| V-11 | Test coverage gate for queue/scheduler | `python3 -m unittest discover -s tests -p '*queue*.py' -v`; `python3 -m unittest discover -s tests -p '*scheduler*.py' -v` | Meaningful tests run and pass; include dry-run, planning determinism, budget adaptation, lease/resume, DLQ, artifact manifest, fail-closed live scope. | Discovery found no queue/scheduler tests. | Tests must exist and pass before BLK-007 can close. | **Missing**. |
| V-12 | Python compile gate | Canonical: `python3 -m py_compile scripts/*.py`; report-only-safe run used `PYTHONPYCACHEPREFIX=/tmp/... python3 -m py_compile scripts/*.py` | Exit `0`, no syntax errors. | Exit `0` in safe redirected-cache run. | Required gate should be rerun canonically by integration/QA if repo writes are acceptable. | **Feasible / passed safely**. |
| V-13 | Phase 1 smoke regression gate | Canonical: `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Exit `0`; summary expected `pass=14 warn=0 fail=0`; no active blockers. | Not executed by this report-only agent due write/cargo side effects. Existing report has `passed=True`, `pass=14 warn=0 fail=0`, `active_blockers=[]`; prerequisites present. | Must be executed by serial integration or final QA after Phase 6 changes. | **Feasible, pending rerun in non-report-only gate**. |
| V-14 | No forbidden side effects | Audit commands and output paths | No live external scraping, secrets, destructive purges, remote changes, Windows work, paid benchmarks. | This agent used only local reads plus temp `/tmp` pycache; wrote this report only. | Final Phase 6 proof must preserve this boundary by default. | **Pass for this report**. |

## Recommended acceptance gate sequence after serial integration

The following sequence should be run by the integrator/final QA when repo writes and local artifacts are allowed. Replace fixture paths with the actual Phase 6 local/mock fixtures created by integration.

1. Python syntax gate:

   ```bash
   python3 -m py_compile scripts/*.py
   ```

   Expected: exit `0`, no output.

2. Queue/scheduler unit tests:

   ```bash
   python3 -m unittest discover -s tests -p '*queue*.py' -v
   python3 -m unittest discover -s tests -p '*scheduler*.py' -v
   ```

   Expected: all tests pass; coverage includes deterministic plan, per-domain adaptive budget, lease/ack/visibility timeout, resume incompatibility rejection, DLQ classification, local-only fail-closed behavior, and artifact manifest hash checks.

3. Local scheduler proof, dry run / plan only:

   ```bash
   python3 scripts/queue_scheduler.py \
     --request-plan artifacts/phase6/fixtures/local-mixed-domain.request-plan.v1.json \
     --queue-root artifacts/phase6/local-scheduler-proof \
     --plan-only
   ```

   Expected artifacts: `scheduler_plan.json`, initial `queue_state.json`, `artifact_manifest.json`; no live network I/O.

4. Local scheduler proof, execute mock/local jobs:

   ```bash
   python3 scripts/queue_scheduler.py \
     --request-plan artifacts/phase6/fixtures/local-mixed-domain.request-plan.v1.json \
     --queue-root artifacts/phase6/local-scheduler-proof \
     --network-scope local \
     --execute
   ```

   Expected: `scheduler_report.json` with completed local jobs, adaptive budget decisions, retry attempts, blocked/DLQ classifications, and non-claims.

5. Checkpoint/resume proof:

   ```bash
   python3 scripts/queue_scheduler.py \
     --request-plan artifacts/phase6/fixtures/local-resume.request-plan.v1.json \
     --queue-root artifacts/phase6/resume-proof \
     --network-scope local \
     --execute \
     --stop-after 1

   python3 scripts/queue_scheduler.py \
     --request-plan artifacts/phase6/fixtures/local-resume.request-plan.v1.json \
     --queue-root artifacts/phase6/resume-proof \
     --network-scope local \
     --resume \
     --execute
   ```

   Expected: first command exits with documented stopped/deferred status; second command exits `0`, skips completed work, requeues/retries incomplete work, and emits resume event proof.

6. Resume incompatibility negative test:

   ```bash
   python3 scripts/queue_scheduler.py \
     --request-plan artifacts/phase6/fixtures/local-resume-mutated.request-plan.v1.json \
     --queue-root artifacts/phase6/resume-proof \
     --network-scope local \
     --resume \
     --execute
   ```

   Expected: non-zero exit, no queue purge/rewrite, explicit incompatible fingerprint error.

7. Phase 1 regression smoke:

   ```bash
   python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
   ```

   Expected: exit `0`; `Summary: pass=14 warn=0 fail=0`; `active_blockers=[]`.

## Blockers and closure criteria

| Blocker | Current state | Minimum closure evidence |
|---|---|---|
| BLK-007 | Open. Current repo has only PowerShell queue dispatcher plus fixed-wave launcher; no Linux-native adaptive scheduler/test/artifact proof. | Linux-native scheduler implementation, durable state, adaptive per-domain budgets, lease/resume/DLQ local proof, queue/scheduler tests, phase6 artifact bundle, docs/status update, py_compile gate pass, Phase 1 smoke rerun pass. |
| Launch report/schema drift | Current docs define canonical `v1.0.0`, current launcher writes legacy/simpler fields. | Scheduler emits canonical report or a validated migration artifact; docs state canonical producer/consumer contract. |
| Report-only gate side effects | Phase 1 smoke and canonical py_compile write repo/build artifacts by default. | Final QA should run them in normal gate context; report-only agents should either redirect caches/reports to `/tmp` or record feasibility only. |

## Non-claims preserved

This matrix does **not** claim:

- live external scraping/crawling readiness;
- production queue execution against real external targets;
- destructive queue purge/rewrite support;
- secrets/vault/auth readiness;
- production compliance/legal approval;
- performance benchmark/uplift claims;
- Windows/PowerShell support as a Phase 6 target.

