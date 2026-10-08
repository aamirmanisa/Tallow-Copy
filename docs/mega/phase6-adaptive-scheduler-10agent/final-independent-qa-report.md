# Phase 6 Final Independent QA Report

Verdict: PASS

## Scope

Independent QA rerun for `phase6-adaptive-scheduler` in `/mnt/Personal/Nixe`, scoped to the local durable scheduler proof only.

Included inspection:

- `.hermes/phase-autopilot.yaml` Phase 6 section.
- `docs/mega/phase6-adaptive-scheduler-10agent/README.md` and agent-01 through agent-09 reports.
- `scripts/queue_scheduler.py` and Phase 6 queue/scheduler tests.
- `artifacts/phase6/**`, including `adaptive-scheduler-local`, `resume-proof`, `dlq-proof`, and `blocked-proof`.
- `docs/operations/queue-dispatcher.md`.
- `docs/qa/launcher-integration-tests.md`.
- `docs/architecture/launch-report-schema.md`.

Excluded by scope and not run: live external scraping/crawling, real secrets/vault work, production queue execution, destructive purge, deploy/release activity, paid benchmarks, and Windows support.

## Commands run

All commands were run from `/mnt/Personal/Nixe`.

| # | Command | Exit code | Output summary |
|---:|---|---:|---|
| 1 | `python3 -m py_compile scripts/*.py` | 0 | No stdout/stderr; all Python scripts compiled successfully. |
| 2 | `python3 -B -m unittest tests.test_phase6_queue_scheduler -v` | 0 | Ran 7 tests in 2.432s; all `ok`; final `OK`. Tests covered CLI help, dry-run durable state/report/manifest, local adaptive retry/artifacts, external live URL refusal, unsupported/sensitive input blocking, resume/mutated-plan rejection, and DLQ retry exhaustion. |
| 3 | `python3 -B -m unittest discover -s tests -p '*queue*.py' -v` | 0 | Ran 7 tests in 2.412s; all `ok`; final `OK`. |
| 4 | `python3 -B -m unittest discover -s tests -p '*scheduler*.py' -v` | 0 | Ran 7 tests in 2.416s; all `ok`; final `OK`. |
| 5 | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | 0 | Phase 1 smoke ladder passed: `[PASS]` for 14 checks including platform/tooling/cargo-check/tallow binary/doctor/check/run/browser-path; `Summary: pass=14 warn=0 fail=0`; report written to `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`. |
| 6 | Artifact manifest verification script over `artifacts/phase6/**/artifact_manifest.json` | 0 | Found 10 manifests. Every listed file exists and every listed SHA-256 and `size_bytes` matches current bytes. Final line: `all_manifest_files_present_and_sha256_size_match=true`. |

Artifact manifest verification details:

```text
manifests_found=10
ok artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json files=12
ok artifacts/phase6/adaptive-scheduler-local/jobs/job_0000_local_status_dde5485177de/artifact_manifest.json files=2
ok artifacts/phase6/adaptive-scheduler-local/jobs/job_0001_local_graphql_a73f2242244c/artifact_manifest.json files=2
ok artifacts/phase6/adaptive-scheduler-local/jobs/job_0002_local_retry_644b9687eb42/artifact_manifest.json files=3
ok artifacts/phase6/blocked-proof/artifact_manifest.json files=6
ok artifacts/phase6/dlq-proof/artifact_manifest.json files=8
ok artifacts/phase6/dlq-proof/jobs/job_0000_always500_9495b3b59f60/artifact_manifest.json files=3
ok artifacts/phase6/resume-proof/artifact_manifest.json files=10
ok artifacts/phase6/resume-proof/jobs/job_0000_resume_one_07dbda735754/artifact_manifest.json files=2
ok artifacts/phase6/resume-proof/jobs/job_0001_resume_two_070467d74c33/artifact_manifest.json files=2
all_manifest_files_present_and_sha256_size_match=true
```

## Artifact integrity and proof results

`artifacts/phase6/adaptive-scheduler-local`:

- `queue_state.json` schema: `tallow.queue.scheduler_state.v1`.
- State: `completed`; network scope: `local`; backend: `local_mock`.
- Summary from `queue_run_report.json`: `attempts=4`, `executed=3`, `completed=3`, `blocked=0`, `dead_letter=0`, `deferred=0`, `planned=3`, `exit_code=0`, `passed=true`.
- Budget proof: domain `example.com` has `cap=1`, `current=1`, `successes=3`, `failures=1`, `throttles=0`, policy source `phase6_default_local_budget`.
- Job statuses: `local_status` completed in 1 attempt, `local_graphql` completed in 1 attempt, `local_retry` completed in 2 attempts.
- Checkpoints include initialization, job start/attempt/finish events, and final state recording.

`artifacts/phase6/resume-proof`:

- `queue_state.json` schema: `tallow.queue.scheduler_state.v1`.
- State: `completed`; network scope: `local`; backend: `local_mock`.
- Summary: `attempts=2`, `executed=2`, `completed=2`, `blocked=0`, `dead_letter=0`, `deferred=0`, `planned=2`, `exit_code=0`, `passed=true`.
- Checkpoints include `stop_after_reached`, `final_state_recorded`, `resume_loaded`, resumed job execution, and final state recording.
- Jobs `resume_one` and `resume_two` are completed once each.

`artifacts/phase6/dlq-proof`:

- State: `completed_with_dlq`; network scope: `local`; backend: `local_mock`.
- Summary: `attempts=2`, `executed=1`, `completed=0`, `dead_letter=1`, `blocked=0`, `planned=1`, `exit_code=1`, `passed=false` as expected for the DLQ proof scenario.
- `dead_letter.jsonl` has 1 row with schema `tallow.queue.dead_letter.v1`, target `always500`, `attempts=2`, `max_attempts=2`, `reason_code=retry_exhausted`, `last_error_code=500`, `retryable=false`, and links to the job execution report and job artifact manifest.

`artifacts/phase6/blocked-proof`:

- State: `blocked`; network scope: `local`; backend: `local_mock`.
- Summary: `attempts=0`, `executed=0`, `blocked=4`, `completed=0`, `dead_letter=0`, `planned=4`, `exit_code=2`, `passed=false` as expected for the blocked-target proof scenario.
- `blocked_targets.jsonl` has 4 rows with schema `tallow.queue.blocked_target.v1`.
- Blocked reason codes present: `unsupported_auth_ref`, `unsupported_browser_fallback`, `unsupported_har_capture`, and `sensitive_header`.

## Requirement checklist

| Requirement | Result | Evidence |
|---|---|---|
| Local durable queue state model | PASS | `scripts/queue_scheduler.py` writes `queue_state.json` with schema `tallow.queue.scheduler_state.v1`, queue id, status, plan hash, output paths, resume fingerprint, budgets, jobs, attempts, leases, blocked reasons, artifact paths, and checkpoints. Tests and artifacts validate state/report/manifest generation. |
| Adaptive/per-domain budget behavior locally | PASS | Scheduler state contains `budgets.global_concurrency` and `budgets.domains`. The local proof records per-domain cap/current/success/failure/throttle counters. The retry proof shows a failed first attempt followed by successful completion and recorded budget counters. This is a local proof only, not a production multi-domain throughput claim. |
| Resume/checkpoint behavior | PASS | Tests verify `--stop-after` then `--resume`, completed-work skipping, `resume_loaded` checkpoint, and mutated-plan rejection with `plan hash mismatch`. `resume-proof` artifacts contain `stop_after_reached` and `resume_loaded` checkpoints. |
| DLQ classification | PASS | Unit test `test_retry_exhaustion_moves_job_to_dead_letter_queue` passed. `dlq-proof` emits `dead_letter.jsonl` with `retry_exhausted`, `attempts=2`, linked execution report, linked artifact manifest, and matching manifest hashes. |
| Blocked-target classification | PASS | Unit test `test_unsupported_and_sensitive_inputs_block_without_requests_or_secret_leak` passed. `blocked-proof` emits 4 blocked rows with reason codes for auth refs, browser fallback, HAR capture, and sensitive headers; attempts/executed remain zero. |
| Fail-closed local-only boundary | PASS | Tests verify external URL refusal without mock base URL and unsupported/sensitive inputs block before requests. Scheduler non-claims and reports state local/mock only. No live external scraping/crawling was run in this QA. |
| Artifact manifests complete and byte-accurate | PASS | All 10 manifests under `artifacts/phase6` were checked. All listed files exist and SHA-256/size values match current bytes. |
| Phase 1 regression smoke | PASS | Exit 0 with `Summary: pass=14 warn=0 fail=0`. |

## Docs/status consistency

PASS for no overclaiming.

- `docs/mega/phase6-adaptive-scheduler-10agent/README.md` defines the correct completion boundary: local durable scheduler proof only, with production queue execution and destructive queue purges human-gated and unclaimed.
- `docs/operations/queue-dispatcher.md` now identifies `scripts/queue_scheduler.py` as the canonical Phase 6 Linux/CachyOS local/mock scheduler proof and labels the PowerShell queue dispatcher as legacy/non-canonical for Phase 6.
- `docs/qa/launcher-integration-tests.md` states that legacy PowerShell launcher tests are not the Phase 6 Linux/CachyOS acceptance gate and lists the local scheduler unittest gates and proof artifacts.
- `docs/architecture/launch-report-schema.md` distinguishes the legacy launch report schema from the Phase 6 queue-native contracts and preserves the no-live/no-production boundary.
- Shared status files inspected (`.hermes/phase-autopilot.yaml`, `.hermes/project-memory.md`, blocker register, capability matrix, and phase execution log) remain conservative because the previous independent QA attempt was blocked by provider HTTP 429. They do not overclaim production readiness. After this PASS report is accepted by the orchestrator, those status files should be updated as an administrative follow-up; that update is outside this report-only QA deliverable.

## Non-claims confirmed

The Phase 6 proof does not claim and this QA did not exercise:

- production queue execution/readiness against real external targets;
- live external scraping or crawling;
- real secrets, vault configuration, or vault-backed auth resolution;
- destructive purge/delete/retention operations;
- deploy, release, package publish, or remote service modification;
- paid benchmark, performance superiority, or large external benchmark result;
- Windows support.

The scheduler artifacts also record non-claim booleans as false for `live_external_scraping`, `production_queue_ready`, `destructive_purge_supported`, `vault_or_secret_resolution`, `benchmark_or_performance_claim`, and `windows_support`.

## Required fixes

None blocking for the Phase 6 local durable scheduler proof.

Administrative follow-up after accepting this report: update the Phase Autopilot/shared status docs to replace the previous provider-429 `blocked_qa_failure` state with this PASS result, while preserving the local-only boundary and the production/live non-claims.
