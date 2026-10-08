# Phase 6 Autopilot Report Directory

Phase: `phase6-adaptive-scheduler` — Adaptive scheduler, durable queue, checkpoints, and resume
Started: 2026-06-13T04:12:37Z
Target platform: Linux/CachyOS only

## Pre-flight

- `pwd` confirmed `/mnt/Personal/Nixe`.
- `git status --short` recorded 1442 dirty entries in `preflight-git-status-short.txt`.
- The worktree is intentionally very dirty; do not revert unrelated work and do not edit outside the allowed scope.

## Objective

Replace fixed parallel waves as the canonical production path with a Linux-native/adaptive scheduler design and tested local execution model.

## Blockers

- BLK-007: Fixed parallel launch presets are not a production scheduler for large mixed target sets.

## Allowed scope

- `scripts/queue_*.py`
- `scripts/queue_*.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `tests/**queue**`
- `tests/**scheduler**`
- `artifacts/phase6/**`
- `docs/mega/**`
- `.hermes/project-memory.md`

Shared status files may be updated only after scoped gates and final independent QA pass, or for clearly labeled in-progress/blocker reporting.

## Forbidden actions / hard gates

- No live external scraping or crawling.
- No real credentials, vault configuration, or secret material.
- No production compliance/legal approval decisions.
- No destructive migrations, deletes, purges, queue state purges, or data rewrites.
- No deploys, publishes, release tags, package uploads, or remote service modifications.
- No paid/large external benchmarks or cost-bearing API use.
- No Windows support work unless explicitly requested in the initiating prompt.
- No edits outside the allowed scope without stopping and writing a blocker report.

## 10 agent roles and output files

Agents 01-09 are report-only. They may inspect files and run safe local/read-only commands, but must write only their assigned report file in this directory.

1. `agent-01-current-state.md` — current-state and blocker audit
2. `agent-02-contract-surface.md` — contract/schema/API surface audit
3. `agent-03-runtime-implementation.md` — runtime implementation audit
4. `agent-04-test-plan.md` — TDD test plan and regression design
5. `agent-05-compliance-security.md` — compliance/security/privacy audit
6. `agent-06-docs-status.md` — docs/status consistency audit
7. `agent-07-artifacts-observability.md` — artifacts/observability/reporting audit
8. `agent-08-integration-design.md` — smallest serial integration closure slice
9. `agent-09-validation-matrix.md` — validation matrix
10. `final-independent-qa-report.md` — final independent QA after serial integration and gates

## Completion boundary

Complete only for a local durable scheduler proof: queue state model, adaptive per-domain budget calculation, checkpoint/resume proof, DLQ/blocked-target classification, and local artifacts/tests. Production queue execution against real external targets and destructive queue purges remain human-gated and unclaimed.
