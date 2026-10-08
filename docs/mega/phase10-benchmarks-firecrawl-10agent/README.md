# Phase 10 Autopilot Workspace

Phase: `phase10-benchmarks-firecrawl` — Benchmark protocol, quality metrics, and Firecrawl comparison
Run started: 2026-06-13T09:06:36Z
Target platform: Linux/CachyOS only

## Pre-flight dirty state

`pwd` confirmed `/mnt/Personal/Nixe`.

The worktree was already intentionally dirty. `git status --short` was captured at:

- `docs/mega/phase10-benchmarks-firecrawl-10agent/preflight-git-status-short.txt`

Captured dirty entries: 1453.

Do not revert unrelated work. Treat this directory as the isolated Phase 10 report workspace.

## Objective

Align benchmark scripts with the official protocol and produce truthful local/mock or approved-live comparisons without inflated performance claims.

## Blockers

- `BLK-013`: official scraper benchmark protocol and current benchmark scripts do not yet match.
- `BLK-014`: prior benchmark evidence proves launcher completion more than extraction quality.
- `BLK-016`: no current apples-to-apples Tallow vs Firecrawl benchmark harness exists.

## Allowed scope

- `docs/benchmarks/**`
- `scripts/benchmark_*`
- `scripts/compare_*`
- `firecrawl-self-hosted/**`
- `tests/**benchmark**`
- `artifacts/phase10/**`
- `docs/mega/**`
- `.hermes/project-memory.md`

Shared status files may only be updated after gates and final independent QA pass, except clearly labeled in-progress/blocker reports.

## Forbidden actions / human gates

Autonomous work must not perform:

- live external scraping or crawling;
- paid API use or cost-bearing external services;
- large benchmark runs;
- starting Firecrawl services if resource-heavy or network-exposed;
- credential/vault configuration or secret access;
- destructive migrations, deletes, purges, or data rewrites;
- deploys, releases, package uploads, remote service modification, or release tagging;
- Windows support work unless Aamir explicitly requests it in the initiating prompt.

Default allowed benchmark proof is local/mock/offline only.

## Agent roles and assigned output files

Agents 01-09 are report-only and may write only their assigned file under this directory:

1. `agent-01-current-state.md` — current benchmark/doc/script state and blocker audit.
2. `agent-02-contract-surface.md` — benchmark protocol/schema/API surface audit.
3. `agent-03-runtime-implementation.md` — existing benchmark script/runtime implementation audit.
4. `agent-04-test-plan.md` — TDD test plan and regression design.
5. `agent-05-compliance-security.md` — compliance, safety, paid/live benchmark gate audit.
6. `agent-06-docs-status.md` — docs/status consistency audit.
7. `agent-07-artifacts-observability.md` — artifacts, metrics, observability audit.
8. `agent-08-integration-design.md` — smallest truthful closure slice design.
9. `agent-09-validation-matrix.md` — validation matrix and gate proposal.
10. `final-independent-qa-report.md` — final scoped QA after serial integration and gates.

## Required gates

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

Common final gate also includes status-doc presence if acceptance is attempted.

## Completion boundary

Phase 10 can be accepted only for reproducible benchmark protocol/tooling and local/mock/offline proof artifacts. Performance claims require actual approved benchmark data. This phase must not claim live benchmarking, Firecrawl service readiness, paid API comparison, production scraper readiness, deploy/release readiness, or Windows support.
