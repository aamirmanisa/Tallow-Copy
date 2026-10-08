# Phase 9 Autopilot Report Directory

Created: 2026-06-13T08:34:23Z

## Phase

- ID: `phase9-compliance-vault-retention`
- Title: Compliance, vault-backed auth, redaction, retention, and audit gates
- Objective: Implement production-grade compliance gates around manifests/runs without exposing secrets or running live targets by default.
- Blockers: `BLK-015`
- Completion boundary: Complete only for local/no-secret compliance gate proof unless Aamir explicitly supplies/approves real vault and production policy work.

## Pre-flight

- Working directory gate: `/mnt/Personal/Nixe` confirmed by `pwd`.
- Dirty worktree recorded at `docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt`.
- Dirty entries at preflight: 1451.
- The worktree is intentionally broad/dirty. Do not revert unrelated changes. Treat this directory as additive coordination/proof output for Phase 9 only.

## Allowed scope

- `schemas/tallow/**`
- `scripts/*policy*`
- `scripts/*compliance*`
- `scripts/*vault*`
- `scripts/*retention*`
- `src/browser/compliance.rs`
- `src/browser/privacy.rs`
- `docs/operations/target-policy.md`
- `docs/operations/**compliance**`
- `tests/**compliance**`
- `tests/**policy**`
- `artifacts/phase9/**`
- `docs/mega/**`
- `.hermes/project-memory.md`

## Forbidden actions / human gates

Stop or mark blocked before any of these:

- live external scraping or crawling;
- real secrets or real credential material;
- real credential vault configuration;
- destructive retention purge, delete, or data rewrite;
- legal/compliance policy choice requiring Aamir approval;
- deploy, publish, release tagging, package upload, or remote service modification;
- paid/cost-bearing external API use or large paid benchmarks;
- Windows support unless Aamir explicitly requests it in the current initiating prompt;
- unrelated dirty-worktree collisions that cannot be isolated safely.

Default target platform is Linux/CachyOS only. Do not claim production/live readiness unless a real approved production/live gate is exercised.

## 10-agent roles and output files

Agents 01-09 are report-only and may write only their assigned file in this directory:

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

Each report must record exact commands run and outputs. Agents must not edit shared source/docs and must not run live external scraping or touch secrets.

## Required gates from manifest

- `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json`
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

Common acceptance also requires final independent QA PASS and status-doc synchronization after QA passes.
