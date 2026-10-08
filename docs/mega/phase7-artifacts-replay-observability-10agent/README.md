# Phase 7 Autopilot Report Directory

Created: 2026-06-13T07:56:51Z

## Phase

- ID: `phase7-artifacts-replay-observability`
- Title: Artifact bundles, replay, exports, dashboards, and observability
- Objective: Turn Phase 2 artifact manifests into replay/export/metrics/dashboard flows that are validated locally and compatible with later production phases.
- Current blockers: none listed in `.hermes/phase-autopilot.yaml`

## Pre-flight

- `pwd` confirmed `/mnt/Personal/Nixe`.
- `git status --short` was recorded at `preflight-git-status-short.txt`.
- Dirty state summary: 1,446 status lines at pre-flight. The worktree is intentionally very dirty across many unrelated paths. This phase must not revert unrelated work and may only touch the selected phase scope plus shared status files after QA PASS or clearly labeled in-progress status.

## Allowed scope

From `.hermes/phase-autopilot.yaml`:

- `scripts/replay_*`
- `scripts/extract_run_metrics.*`
- `scripts/build_domain_dashboard.*`
- `scripts/package_artifact_bundle.*`
- `docs/operations/**`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `tests/**artifact**`
- `tests/**replay**`
- `artifacts/phase7/**`
- `docs/mega/**`
- `.hermes/project-memory.md`

## Forbidden actions / human gates

Do not perform:

- live replay;
- live external scraping or crawling;
- data purge, retention deletion, destructive migration, or data rewrite;
- real secrets/vault/credential configuration;
- production compliance/legal approval choices;
- deploy, publish, release tagging, package upload, or remote service modification;
- large paid benchmark or external API cost-bearing work;
- Windows support work unless Aamir explicitly requests it in the initiating prompt.

Default platform: Linux/CachyOS only.

## 10-agent roles and output files

Agents 01-09 are report-only and may write only their assigned report file in this directory. Agent 10 runs only after serial integration and gates.

1. `agent-01-current-state.md` — current-state-and-blocker-audit
2. `agent-02-contract-surface.md` — contract-schema-api-surface-audit
3. `agent-03-runtime-implementation.md` — runtime-implementation-audit
4. `agent-04-test-plan.md` — tdd-test-plan-and-regression-design
5. `agent-05-compliance-security.md` — compliance-security-privacy-audit
6. `agent-06-docs-status.md` — docs-status-consistency-audit
7. `agent-07-artifacts-observability.md` — artifacts-observability-reporting-audit
8. `agent-08-integration-design.md` — integration-design-smallest-closure-slice
9. `agent-09-validation-matrix.md` — validation-matrix
10. `final-independent-qa-report.md` — final-independent-qa-after-serial-integration

## Completion boundary

Phase 7 can be accepted only for local artifact/replay/metrics proof. It must not claim production incident automation, live replay, destructive retention/purge, production compliance enforcement, live external scraping/crawling, benchmark/performance superiority, deploy/release readiness, or Windows support.

## Required gates

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`
- Common status docs presence gate.
- Focused local tests/probes added by the serial integration.
- Final independent QA PASS.
