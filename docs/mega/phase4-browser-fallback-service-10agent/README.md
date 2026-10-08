# Phase 4 Browser Fallback Service 10-Agent Sweep

Phase: `phase4-browser-fallback-service` — Browser fallback service, reason-coded routing, and budgets

Run started: 2026-06-13T03:41:39Z

## Pre-flight

- Working directory confirmed by orchestrator: `/mnt/Personal/Nixe`.
- Dirty worktree snapshot captured at `docs/mega/phase4-browser-fallback-service-10agent/preflight-git-status-short.txt`.
- Dirty status count at pre-flight: 1435 `git status --short` rows.
- The worktree is intentionally very dirty. Do not revert unrelated work. All report-only agents must avoid shared source/docs edits.

## Objective

Promote the Phase 3 browser contract boundary into a safe local/non-live browser fallback service design and proof: reason-coded fallback decisions, explicit budgets, fail-closed CDP transport policy, and artifact policy hooks without live external scraping by default.

## Blockers in scope

- `BLK-008` — target/request-plan/browser fallback semantics continue from Phase 2 contract/runtime work.
- `BLK-011` — browser contract boundary from Phase 3 remains the source of truth.
- `BLK-012` — CDP pipe transport is unsupported/fail-closed unless a later explicit implementation proves otherwise.
- `BLK-015` — compliance/policy gates remain local/no-secret in this phase; production compliance is Phase 9.

## Allowed scope

- `src/browser/**`
- `src/stdlib/browser.rs`
- `stdlib/browser.tl`
- `scripts/*browser*`
- `scripts/*fallback*`
- `tests/browser_*.rs`
- `tests/**browser**`
- `tests/**fallback**`
- `docs/browser-*.md`
- `docs/operations/**browser**`
- `docs/operations/**fallback**`
- `docs/mega/**`
- `artifacts/phase4/**`
- `.hermes/project-memory.md`

Shared status files may be updated only after gates and final QA pass, except clearly labeled in-progress status/report files inside this report directory.

## Forbidden actions / hard stops

- No live browser launch.
- No live external website scraping/crawling.
- No HAR/screenshot/DOM capture against live targets.
- No session reuse or cookie handoff with real credentials.
- No production fallback budgets or legal/compliance policy decisions.
- No real secrets, vault configuration, deploys, package publication, remote service modification, destructive migrations/deletes/purges, paid benchmarks, or Windows support.
- Stop and write a blocker report if completing the phase requires work outside allowed scope.

## 10 agent roles and output files

Agents 01-09 are report-only. They may inspect files and run read-only or safe local tests. They must write only the assigned file under this directory and must not edit shared source/docs.

1. `agent-01` current-state-and-blocker-audit -> `agent-01-current-state.md`
2. `agent-02` contract-schema-api-surface-audit -> `agent-02-contract-surface.md`
3. `agent-03` runtime-implementation-audit -> `agent-03-runtime-implementation.md`
4. `agent-04` tdd-test-plan-and-regression-design -> `agent-04-test-plan.md`
5. `agent-05` compliance-security-privacy-audit -> `agent-05-compliance-security.md`
6. `agent-06` docs-status-consistency-audit -> `agent-06-docs-status.md`
7. `agent-07` artifacts-observability-reporting-audit -> `agent-07-artifacts-observability.md`
8. `agent-08` integration-design-smallest-closure-slice -> `agent-08-integration-design.md`
9. `agent-09` validation-matrix -> `agent-09-validation-matrix.md`
10. `agent-10` final-independent-qa-after-serial-integration -> `final-independent-qa-report.md`

## Required gates from manifest

- `cargo check`
- `cargo test --test browser_flow_runtime_integration -- --nocapture`
- `cargo test --test browser_contracts -- --nocapture`
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

## Completion boundary

Complete only for a local/non-live browser fallback planner/service boundary with reason codes, budgets, artifact policy hooks, and fail-closed live behavior. Production/live browser fallback readiness remains blocked behind explicit human approval and later compliance gates.
