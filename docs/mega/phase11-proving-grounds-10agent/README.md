# Phase 11 Autopilot Report Directory

Phase: `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds

Run started: 2026-06-13T12:59:27Z

## Objective

Prove Tallow artifacts can feed controlled downstream products with strict contracts and no broad all-sites rollout.

## Blockers under review

- BLK-017: Tallow Search proving should start with a tiny controlled job and route-mix artifact proof.
- BLK-018: HackTheCart import/proving contract needs formal mapping before data-quality proof.

## Pre-flight state

- Working directory confirmed by `pwd`: `/mnt/Personal/Nixe`.
- Full dirty worktree snapshot captured in `preflight-git-status-short.txt`.
- Dirty snapshot line count: 1456.
- The worktree is intentionally dirty. Do not revert unrelated work and do not expand edits outside the allowed scope.

## Allowed scope

- `tallow-search/**`
- `hackthecart/**`
- `docs/mega/**`
- `docs/operations/**`
- `artifacts/phase11/**`
- `.hermes/project-memory.md`

Shared status files may be updated only after final QA passes, or with clearly labeled in-progress/blocker status if the phase blocks.

## Forbidden actions / human gates

Do not perform any of these without explicit Aamir approval in the current initiating prompt:

- live external scraping or crawling;
- credential/vault configuration with real secrets;
- production compliance/legal approval choices;
- destructive migrations, deletes, purges, or data rewrites;
- deploy, publish, release tagging, package upload, or remote service modification;
- large paid benchmarks or cost-bearing external API use;
- Windows support;
- database writes outside temporary/local fixtures;
- remote service credentials;
- all-sites rollout;
- unrelated dirty-worktree collisions that cannot be isolated safely.

Default platform: Linux/CachyOS only.

## Exact 10-agent roles and output files

Agents 01-09 are report-only and may write only their assigned report file here:

1. `agent-01-current-state.md` — current-state-and-blocker-audit
2. `agent-02-contract-surface.md` — contract-schema-api-surface-audit
3. `agent-03-runtime-implementation.md` — runtime-implementation-audit
4. `agent-04-test-plan.md` — tdd-test-plan-and-regression-design
5. `agent-05-compliance-security.md` — compliance-security-privacy-audit
6. `agent-06-docs-status.md` — docs-status-consistency-audit
7. `agent-07-artifacts-observability.md` — artifacts-observability-reporting-audit
8. `agent-08-integration-design.md` — integration-design-smallest-closure-slice
9. `agent-09-validation-matrix.md` — validation-matrix
10. `final-independent-qa-report.md` — final-independent-qa-after-serial-integration, after serial integration and gates pass

Each report must record exact commands run and outputs observed. Agents must not edit shared source/docs and must not run live external scraping or touch secrets.

## Required gates from manifest

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`
- `cargo test -p tallow-search-api`
- `cargo test -p hackthecart-api`

Common final gate:

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

## Completion boundary

Complete only for controlled local proving-ground contract proof:

- one tiny Tallow Search route-mix artifact proof;
- one HackTheCart artifact-to-product import contract fixture;
- no production data writes without approval;
- no broad all-sites rollout;
- no production/live readiness claim unless an approved production/live gate is actually exercised.
