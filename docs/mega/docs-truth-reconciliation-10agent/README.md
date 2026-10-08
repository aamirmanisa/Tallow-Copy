# docs-truth-continuous — Docs truth reconciliation and aspirational-claim cleanup

Run started: 2026-06-13T14:10:04Z
Platform scope: Linux/CachyOS only

## Phase objective

Keep authoritative docs aligned with verified capability and label research/aspirational docs so future agents do not resurrect stale claims.

## Pre-flight

- `pwd` -> `/mnt/Personal/Nixe`
- `git status --short` -> intentionally very dirty worktree; do not revert unrelated work.
- Dirty state summary captured with `python3` parser over `git status --short`:
  - `total_status_lines=1521`
  - `status_counts= D:302,  M:541, ??:678`
  - `scoped_docs_hermes_lines=27`
  - Relevant scoped examples included modified docs (`docs/TALLOW-CAPABILITIES.md`, `docs/browser-specs.md`, `docs/tallow-transfer-browser-guide.html`, `docs/transfer-reference.html`) and untracked docs/status trees (`.hermes/`, `docs/mega/`, `docs/operations/`, `docs/architecture/`, `docs/benchmarks/`, `docs/qa/`, etc.).

## Blockers

- Phase blocker: BLK-019 — Docs truth/drift remains open; contract map must be maintained.
- No human gate is required for the scoped report-only/docs reconciliation slice unless agents find required live external scraping, secrets, deploy/publish, destructive edits, paid APIs, Windows work, or dirty-worktree collisions.

## Allowed scope

- `docs/**`
- `.hermes/project-memory.md`

Shared status files may be updated after QA passes per autopilot state policy:

- `.hermes/phase-autopilot.yaml`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-system-map.md` only if durable architecture/status changes require it.

## Forbidden actions

- Do not run live external scraping or crawling.
- Do not touch secrets, real credentials, vault configuration, `.env`, or credential files.
- Do not make production compliance/legal approval choices.
- Do not perform destructive migrations, deletes, purges, or data rewrites.
- Do not deploy, publish, tag releases, upload packages, or modify remote services.
- Do not run large paid benchmarks or cost-bearing external APIs.
- Do not perform Windows support work; current target is Linux/CachyOS only.
- Do not edit shared source/docs from agents 01-09; each agent writes only its assigned report below.

## 10 agent roles and output files

Agents 01-09 are report-only and must write only their assigned file in this directory:

1. `agent-01-current-state.md` — current-state-and-blocker-audit
2. `agent-02-contract-surface.md` — contract-schema-api-surface-audit
3. `agent-03-runtime-implementation.md` — runtime-implementation-audit
4. `agent-04-test-plan.md` — tdd-test-plan-and-regression-design
5. `agent-05-compliance-security.md` — compliance-security-privacy-audit
6. `agent-06-docs-status.md` — docs-status-consistency-audit
7. `agent-07-artifacts-observability.md` — artifacts-observability-reporting-audit
8. `agent-08-integration-design.md` — integration-design-smallest-closure-slice
9. `agent-09-validation-matrix.md` — validation-matrix
10. `final-independent-qa-report.md` — final-independent-qa-after-serial-integration, run only after serial integration and gates pass.

## Completion boundary

Complete when stale/aspirational claims are reconciled against current status docs and final QA approves. This phase may mark docs as authoritative/historical/research/aspirational and may add or update truth maps, but it does not claim new runtime, production/live scraper, benchmark, compliance, deploy, or Windows readiness.
