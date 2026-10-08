# Phase 2 Producer Migration 10-Agent Sweep

Created: 2026-06-12 11:54 CDT

## Scope

This sweep continues Phase 2 after the initial contract spine was defined. Active platform is Linux/CachyOS.

Primary target:

- BLK-008: v1 string-target manifests -> v2 object-target normalization and launcher/injection wiring.

Secondary mapping targets for future serial integration:

- BLK-009 extraction schema producer/validator wiring.
- BLK-010 stdlib surface manifest generator/conformance gate.
- BLK-015 compliance/artifact/error-taxonomy producer gates.

## Agent rules

The workspace is intentionally dirty. Do not reset, stash, revert, or broad-stage anything.

Parallel agents must be report-only:

- Write only the assigned report file in this directory.
- Do not edit shared source, schemas, configs, docs, tests, or project memory.
- Record exact commands, exit codes, evidence paths, blockers, and confidence.
- Distinguish source-present, contract-defined, producer-migrated, runtime-verified, and production-gated.
- Treat Windows/PowerShell-only tooling as legacy/non-target for the active Linux/CachyOS gate, while preserving it as evidence of existing producers.

Serial integration happens only after all reports return.

## Required report format

```text
Summary
Evidence reviewed
Commands run and exact outputs
Recommended serial edits
Validation/gate commands
Blockers / risks
Confidence
```
