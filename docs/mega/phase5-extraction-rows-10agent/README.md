# Phase 5 Autopilot Report Workspace

Created: 2026-06-13T03:18:32Z / 2026-06-12 22:18 CDT

## Phase

- ID: `phase5-extraction-rows`
- Title: Schema-defined extraction rows and data-quality gates
- Objective: Wire extraction schema contracts to concrete row production/validation semantics with confidence/null reasons, selector health, drift signals, and quarantine behavior.
- Completion boundary: Complete when a local/mock schema-defined extraction row path is produced, validated, reported, and QA-approved. Production crawling remains later.

## Pre-flight evidence

- `pwd` returned `/mnt/Personal/Nixe`.
- `git status --short` is very large in this intentionally dirty worktree and was truncated by the CLI capture.
- Scoped dirty state for this phase's allowed/status paths before this README was written:
  - `M src/browser/schema_drift.rs`
  - `M src/browser/selector_chain.rs`
  - `M src/browser/smart_extract.rs`
  - `M src/browser/structured_data.rs`
  - `?? .hermes/phase-autopilot.yaml`
  - `?? .hermes/project-memory.md`
  - `?? docs/mega/`
  - `?? docs/operations/`
  - `?? docs/qa/`
  - `?? schemas/tallow/`
  - `?? scripts/validate_extraction_rows.py`
  - `?? scripts/validate_tallow_contracts.py`
  - `?? tests/extraction_rows.rs`
  - `?? tests/test_phase5_extraction_rows.py`
- Dirty-worktree rule: do not revert unrelated work; integrate only inside allowed scope and with additive report/status updates.

## Blockers

- Phase blocker: `BLK-009` — schema-first extraction and extraction-contract validation are not yet a production contract.
- Human gates:
  - live website extraction;
  - external production datasets.

## Allowed scope

- `schemas/tallow/**`
- `src/browser/smart_extract.rs`
- `src/browser/structured_data.rs`
- `src/browser/selector_chain.rs`
- `src/browser/schema_drift.rs`
- `scripts/validate_*rows*.py`
- `scripts/validate_*schema*.py`
- `tests/**extraction**`
- `tests/**schema**`
- `docs/qa/**`
- `docs/operations/**`
- `docs/mega/**`
- `artifacts/phase5/**`
- `.hermes/project-memory.md`

Shared status updates after QA may also touch state files from `.hermes/phase-autopilot.yaml`: `.hermes/phase-autopilot.yaml`, `docs/mega/tallow-1000x-blocker-register.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-phase-execution-log.md`, and, only if durable architecture/status changed, `docs/mega/tallow-1000x-system-map.md`.

## Forbidden actions

- No live external scraping or crawling.
- No external production datasets.
- No credential/vault configuration or real secrets.
- No production compliance/legal approval choices.
- No destructive migrations, deletes, purges, or data rewrites.
- No deploy, publish, release tagging, package upload, or remote service modification.
- No paid/cost-bearing external API use.
- No Windows support work in this Linux/CachyOS run.
- No edits outside allowed scope unless stopping with a blocker report.

## 10-agent report plan

Agents 01-09 are report-only. They may inspect files and run safe local/read-only commands, but must write only the assigned output file below and must not edit shared source/docs.

1. `agent-01-current-state.md` — current-state-and-blocker-audit
2. `agent-02-contract-surface.md` — contract-schema-api-surface-audit
3. `agent-03-runtime-implementation.md` — runtime-implementation-audit
4. `agent-04-test-plan.md` — tdd-test-plan-and-regression-design
5. `agent-05-compliance-security.md` — compliance-security-privacy-audit
6. `agent-06-docs-status.md` — docs-status-consistency-audit
7. `agent-07-artifacts-observability.md` — artifacts-observability-reporting-audit
8. `agent-08-integration-design.md` — integration-design-smallest-closure-slice
9. `agent-09-validation-matrix.md` — validation-matrix
10. `final-independent-qa-report.md` — final-independent-qa-after-serial-integration; run only after serial integration and gates pass.

## Required gates

- `cargo check`
- `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json`
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`

Common final gates also include:

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`
- status docs present check from `.hermes/phase-autopilot.yaml`

## Non-claims

This workspace may only support acceptance for the local/mock schema-defined extraction row path. It must not claim live browser extraction, live website crawling, external production datasets, production scraper readiness, benchmark performance, vault-backed auth, production compliance enforcement, or Windows support.
