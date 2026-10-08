# Phase 2 BLK-008 Request-Plan Runtime 10-Agent Sweep

Timestamp: 2026-06-12

## Scope

Report-only reconnaissance for the next BLK-008 slice: Linux-native request-plan launcher/runtime consumption after target-manifest normalization and request-plan generation.

## Rules for agents

- Write only your assigned report file under this directory.
- Do not edit source, schemas, docs outside your report, generated artifacts, tests, configs, or project memory.
- Do not reset/stash/revert/stage the dirty worktree.
- Active platform is Linux/CachyOS; Windows/PowerShell paths are evidence only, not the target gate.
- Do not run live external scraping or benchmark/full scrape scripts.
- Prefer static inspection and local/mock tests.
- Distinguish docs-present, source-present, test-present, runtime-verified.
- Include exact commands run and outputs, blockers, recommended next narrow slice, and confidence.

## Current boundary

Already done:

- `scripts/normalize_tallow_targets.py` emits validated v2 object-target manifests from legacy string-target manifests.
- `scripts/build_tallow_request_plan.py` emits `tallow.request_plan.v1` artifacts and guarded legacy TL only for safe downgrades.

Not yet done:

- Linux-native launcher/runtime direct consumption of request plans.
- Runtime proof for method/body/GraphQL/auth/browser fallback/artifact-policy semantics.

## Desired output

Each report should end with:

- `Recommended serial edits`
- `Validation/gate commands`
- `Blockers / risks`
- `Confidence`
