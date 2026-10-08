# Nixe/Tallow Phase Autopilot Runbook

Generated: 2026-06-12 18:39 CDT
Last reconciled: 2026-06-13 UTC by `docs-truth-continuous`

## Purpose

This runbook describes how to process every remaining Nixe/Tallow 1000x phase with the established 10-agent configuration until all non-deferred phases are accepted or blocked by an explicit human gate.

The control files are:

- `.hermes/phase-autopilot.yaml` — phase queue, safety policy, gates, allowed scopes, and state.
- `.hermes/prompts/nixe-phase-autopilot.md` — self-contained prompt for one autonomous phase run.

The authoritative status files remain:

- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-system-map.md`

## Current accepted baseline (2026-06-13)

Accepted non-deferred phases in `.hermes/phase-autopilot.yaml`:

- Phase 1 Linux/CachyOS substrate.
- Phase 2 contract/local-native completion.
- Phase 3 browser contract/facade plus CDP pipe/fallback fail-closed boundary.
- Phase 4 local/non-live browser fallback service.
- Phase 5 local/mock extraction rows and validation.
- Phase 6 local durable adaptive scheduler.
- Phase 7 local artifact/replay/observability proof.
- Phase 9 local/no-secret compliance/vault/retention gate.
- Phase 10 local/mock/offline benchmark protocol and Firecrawl fixture comparison.
- Phase 11 controlled local Tallow Search/HackTheCart proving-ground contracts.

The next pending phase in the autopilot manifest is `docs-truth-continuous` until this docs reconciliation packet is accepted. Do not use this runbook to infer live scraping, production browser fallback, real credentials/vaults, destructive retention, paid/live benchmark superiority, deploy/release readiness, or Windows support.

## Core operating model

The autopilot processes exactly one phase per run.

For each phase:

1. Pre-flight gate.
2. Create isolated report directory.
3. Run 10 agents with owned report files.
4. Integrate serially in the orchestrator.
5. Run phase gates and Phase 1 regression smoke.
6. Run independent final QA.
7. Update state/status docs only after QA PASS.
8. Stop.

This keeps the system safe, reviewable, and restartable.

## Why not run all phases at once?

Running all phases at once would create collision and false progress:

- Phase 5 extraction depends on Phase 3 browser/fallback truth in some paths.
- Phase 9 compliance depends on Phase 2 contracts and later runtime semantics.
- Phase 10 benchmarks are untrustworthy until contracts/runtimes are stable.
- Phase 11 product proving should not start from unstable artifact contracts.

The correct automation is sequential phase acceptance, not concurrent phase chaos.

## Manual run mode

To run the next phase manually in a Hermes chat, tell the agent:

```text
Load .hermes/prompts/nixe-phase-autopilot.md and execute exactly one pending phase.
```

Expected behavior:

- It selects the first `status: pending` phase in `.hermes/phase-autopilot.yaml`.
- It runs the 10-agent sweep.
- It integrates serially.
- It runs gates and QA.
- It marks the phase accepted or blocked.
- It stops.

## Suggested cron mode

A recurring Hermes cron job has been created:

```text
name: Nixe/Tallow Phase Autopilot
job_id: 4453b1d5af88
schedule: every 30m
next run: 2026-06-12T18:45:11.518490-05:00
delivery: local
workdir: /mnt/Personal/Nixe
toolsets: terminal,file,delegation
skill: subagent-driven-development
```

The job processes exactly one pending phase per tick and stops on gate failure or human-gated work.

Cron prompt:

```text
Load and follow /mnt/Personal/Nixe/.hermes/prompts/nixe-phase-autopilot.md. Process exactly one pending phase from /mnt/Personal/Nixe/.hermes/phase-autopilot.yaml, then stop. Never create or update cron jobs from inside this run. Deliver the final Phase Autopilot Run Complete report to the origin conversation.
```

Recommended enabled toolsets:

```text
terminal,file,delegation
```

The active Hermes cron job uses the cron settings above. If it ever needs to be recreated, use:

- schedule: `every 6h`
- workdir: `/mnt/Personal/Nixe`
- skills: `subagent-driven-development`
- enabled_toolsets: `terminal,file,delegation`
- deliver: origin/default

Do not use `no_agent=True`; the job needs reasoning and delegation.

## Hard stop / human gates

The autopilot must stop and mark a phase `blocked_human_gate` if any step requires:

- live external scraping/crawling;
- real secrets or vault credentials;
- production compliance/legal policy choices;
- destructive deletes, migrations, purges, or data rewrites;
- deployment, publishing, release tagging, package upload, or remote service modification;
- paid or large external benchmark runs;
- Windows support unless Aamir explicitly requests it.

## Gate failure handling

If a test/validation command fails:

1. Write `<report_dir>/gate-failure-report.md`.
2. Record exact command, exit code, and output.
3. Do not mark the phase complete.
4. Mark phase `blocked_gate_failure` in `.hermes/phase-autopilot.yaml` if safe.
5. Stop.

If the failure is narrow and clearly inside scope, the orchestrator may fix it once using TDD and rerun gates. Do not loop indefinitely.

## QA failure handling

If final independent QA returns FAIL:

1. Do not mark accepted.
2. If the fix is narrow, reproduce with a regression test/probe and fix.
3. Rerun gates.
4. Rerun independent QA.
5. If still failing or scope expands, mark `blocked_qa_failure` and stop.

## Dirty worktree rules

The Nixe workspace is often intentionally dirty.

The autopilot must:

- record `git status --short` at phase start;
- avoid reverting unrelated edits;
- use narrow path-scoped status when reporting changes;
- stop if an unrelated dirty file collides with a required edit.

## Phase list and acceptance boundaries

### phase3-browser-contracts

Status: accepted on 2026-06-12 for non-live contract/facade and fail-closed boundary only. Acceptance packet: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md`, `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md`, and `artifacts/phase3/artifact_manifest.json`.

Goal: browser contracts, stdlib facade, CDP pipe/fallback boundary.

Acceptance is scoped to explicit, tested browser contract/facade behavior. Do not claim live browser fallback production readiness unless separately approved and verified.

### phase4-browser-fallback-service

Status: pending/backfilled after Aamir asked what happened to Phase 4. This is the explicit browser fallback service phase that was previously partially folded into Phase 3.

Goal: local/non-live browser fallback planner/service boundary with reason-coded routing, budgets, artifact policy hooks, and fail-closed live behavior.

Acceptance is scoped to local/non-live fallback planning and policy enforcement. Live browser launch, live external scraping, HAR/screenshot/DOM capture against live targets, session/cookie handoff with real credentials, and production fallback readiness remain human-gated.

### phase5-extraction-rows

Goal: schema-defined extraction row production and validation.

Acceptance requires local/mock row production, validation, reporting, and QA. No live website extraction by default.

### phase6-adaptive-scheduler

Goal: durable adaptive scheduler/queue/checkpoint/resume proof.

Acceptance is local durable scheduling proof. No production queue against real targets by default.

### phase7-artifacts-replay-observability

Goal: artifact bundles, replay dry-run, exports, metrics, dashboards.

Acceptance is local replay/metrics/dashboard proof. No live replay or purge by default.

### phase9-compliance-vault-retention

Goal: compliance gates, vault references, redaction, retention dry-run, audit reports.

Acceptance is local/no-secret compliance proof unless Aamir explicitly approves real vault work.

### phase10-benchmarks-firecrawl

Goal: benchmark protocol alignment and Firecrawl comparison harness.

Acceptance is reproducible benchmark tooling and local/approved data. No performance claims without actual approved benchmark results.

### phase11-proving-grounds

Goal: Tallow Search and HackTheCart controlled integration proofs.

Acceptance is tiny local controlled proof. No all-sites rollout or production data writes by default.

### docs-truth-continuous

Goal: reconcile stale/aspirational docs against verified status.

Acceptance is docs/status alignment with QA approval.

## State transitions

Allowed phase statuses:

- `pending`
- `in_progress`
- `accepted`
- `blocked_human_gate`
- `blocked_gate_failure`
- `blocked_qa_failure`
- `deferred_non_target`

Only mark `accepted` after:

- serial integration complete;
- required gates pass;
- independent final QA passes;
- status docs are reconciled;
- project memory is updated.

## Recovery

If the autopilot stops:

- Read the phase report directory.
- Inspect `gate-failure-report.md` or `autopilot-blocker-report.md`.
- Resolve the human/gate blocker.
- Set the phase back to `pending` or `in_progress` in `.hermes/phase-autopilot.yaml` only after the blocker is resolved.
- Rerun the autopilot prompt.

## Recommended immediate next action

Let cron run `phase3-browser-contracts` at the next scheduled tick, or manually run job `4453b1d5af88` if you want Phase 3 to start immediately.

The job should process one phase per run, report accepted/blocked status, then stop.
