# Phase 3 Browser Contracts Autopilot Workspace

Run timestamp: 2026-06-12 18:39:13 CDT

## Phase

- ID: `phase3-browser-contracts`
- Title: Browser contracts, stdlib facade, and fallback boundary
- Objective: Make browser capabilities explicit and contract-tested without overclaiming live browser or production fallback readiness. Close or reclassify browser stdlib facade and CDP pipe transport gaps.

## Blockers

- `BLK-011`: Browser capabilities are split across declarations, interpreter wiring, and `src/browser`, with no `src/stdlib/browser.rs` facade.
- `BLK-012`: CDP pipe transport is documented/scaffolded but not implemented.

## Pre-flight

- `pwd` confirmed: `/mnt/Personal/Nixe`.
- `git status --short` was recorded to `preflight-git-status.txt`.
- Dirty worktree summary: 1415 status lines were present before this Phase 3 autopilot run. This repo is intentionally dirty; agents and integration must not revert or normalize unrelated work.
- Scoped dirty state already affects many allowed paths, including `docs/browser-specs.md`, broad `src/browser/**`, broad `src/stdlib/**`, `tests/browser_codegen_integration.rs`, several `tests/stdlib*.rs`, untracked `tests/browser_flow_runtime_integration.rs`, untracked `docs/mega/**`, and untracked `docs/operations/**`.
- This report directory already contained Phase 3 reports/artifacts from an earlier in-progress/autopilot attempt while `.hermes/phase-autopilot.yaml` still listed the phase as `pending`; this run treats the manifest as authoritative and revalidates before any acceptance update.

## Allowed scope

- `src/browser/**`
- `src/stdlib/**`
- `stdlib/browser.tl`
- `tests/browser_*.rs`
- `tests/stdlib*.rs`
- `docs/browser-*.md`
- `docs/operations/**`
- `docs/mega/**`
- `.hermes/project-memory.md`
- `artifacts/phase3/**`

Shared status files from manifest may be updated only after QA PASS or for clearly labeled in-progress/blocker status:

- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-system-map.md`

## Forbidden actions / human gates

Do not run or initiate:

- live browser launch beyond existing non-live/mock tests;
- live external website scraping or crawling;
- credential/vault configuration or secret material;
- production compliance/legal approval choices;
- destructive migrations, deletes, purges, or data rewrites;
- deploy, publish, release tagging, package upload, or remote service modification;
- large paid benchmarks or cost-bearing external API use;
- Windows support work unless Aamir explicitly requests it;
- unrelated dirty-worktree changes or reverts.

Default target platform is Linux/CachyOS only. Do not claim production/live browser fallback readiness unless explicitly approved and actually proven.

## 10-agent report-only roles and output files

Agents 01-09 are report-only. They may inspect files and run read-only/safe local tests. They must write only their assigned report file in this directory and must not edit shared source/docs.

1. `agent-01` — current-state-and-blocker-audit — `agent-01-current-state.md`
2. `agent-02` — contract-schema-api-surface-audit — `agent-02-contract-surface.md`
3. `agent-03` — runtime-implementation-audit — `agent-03-runtime-implementation.md`
4. `agent-04` — tdd-test-plan-and-regression-design — `agent-04-test-plan.md`
5. `agent-05` — compliance-security-privacy-audit — `agent-05-compliance-security.md`
6. `agent-06` — docs-status-consistency-audit — `agent-06-docs-status.md`
7. `agent-07` — artifacts-observability-reporting-audit — `agent-07-artifacts-observability.md`
8. `agent-08` — integration-design-smallest-closure-slice — `agent-08-integration-design.md`
9. `agent-09` — validation-matrix — `agent-09-validation-matrix.md`
10. `agent-10` — final-independent-qa-after-serial-integration — `final-independent-qa-report.md` (run only after serial integration and gates)

## Required phase gates

- `cargo check`
- `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture`
- `cargo test --test browser_flow_runtime_integration -- --nocapture`
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

## Completion boundary

Phase 3 can be accepted only for explicit browser contract/facade/pipe/fallback-boundary gates that are actually tested. Live browser launch, live external scraping, and production fallback readiness remain outside the claim unless a future human-approved live gate is run.
