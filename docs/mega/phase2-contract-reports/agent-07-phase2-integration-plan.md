# Agent 07 Phase 2 Integration Report

Timestamp: 2026-06-12 08:02 CDT
Mode: serial integration after report-only reconnaissance

## Inputs integrated

Report-only reconnaissance files:

- `docs/mega/phase2-contract-reports/agent-01-target-manifest-contract.md`
- `docs/mega/phase2-contract-reports/agent-02-extraction-data-quality-contract.md`
- `docs/mega/phase2-contract-reports/agent-03-artifact-replay-contract.md`
- `docs/mega/phase2-contract-reports/agent-04-error-taxonomy-retry-contract.md`
- `docs/mega/phase2-contract-reports/agent-05-compliance-policy-contract.md`
- `docs/mega/phase2-contract-reports/agent-06-stdlib-surface-contract.md`

Implementation plan:

- `.hermes/plans/2026-06-12_080245-tallow-phase2-contract-consolidation.md`

## Key synthesis

Phase 2 is correctly scoped as contract consolidation, not producer/runtime migration yet.

Findings across agents:

- Target manifests: current schema only allows URL strings, while scripts accept object targets and then lose method/payload semantics.
- Extraction/data quality: current `full-run.schema.json` validates fetch/probe rows, not normalized schema-first extraction rows.
- Artifacts/replay: launch/artifact/replay contracts are mostly documented and PowerShell-backed; formal Linux-native schema coverage was missing.
- Error taxonomy: row schemas, retry budget, browser code, DLQ, benchmarks, and replay use incompatible failure category names.
- Compliance: current policy fields are allow/deny/robots/rate-limits only; legal metadata, vault refs, PII, redaction, retention, audit, approvals, and budgets are missing from the contract.
- Stdlib surface: `.tl` declarations, Rust modules, interpreter dispatch, codegen, docs, tests, and examples are materially out of sync.

## Contract spine added

Created initial Phase 2 contract-defined files:

- `schemas/tallow/error-taxonomy.schema.json`
- `schemas/tallow/error-taxonomy.v1.json`
- `schemas/tallow/extraction-schema.schema.json`
- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `schemas/tallow/contract-index.json`
- `configs/tallow/targets.v2.example.json`
- `schemas/tallow/examples/product-listing.extraction.schema.json`
- `scripts/validate_tallow_contracts.py`
- `docs/operations/tallow-contract-validation.md`
- `docs/architecture/tallow-phase2-contracts.md`

## Verification

Primary validation:

```bash
python3 -m json.tool schemas/tallow/error-taxonomy.schema.json >/dev/null
python3 -m json.tool schemas/tallow/error-taxonomy.v1.json >/dev/null
python3 -m json.tool schemas/tallow/extraction-schema.schema.json >/dev/null
python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
python3 -m json.tool schemas/tallow/artifact-manifest.schema.json >/dev/null
python3 -m json.tool schemas/tallow/contract-index.json >/dev/null
python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null
python3 -m json.tool schemas/tallow/examples/product-listing.extraction.schema.json >/dev/null
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 -m json.tool artifacts/phase2/contract_validation_report.json >/dev/null
```

Result:

```text
contract validation passed
phase2 contract spine validation: ok
```

Validator compile/report check:

```bash
python3 -m py_compile scripts/validate_tallow_contracts.py
```

Result: passed.

Validation report summary:

```text
passed=True violations=0
```

Independent review:

- Verdict: APPROVED.
- Critical issues: none.
- Important issues: none.
- Minor issue fixed: added per-contract status matrix to `docs/architecture/tallow-phase2-contracts.md`.

## Status semantics

This integration reaches **contract-defined** only.

It does not close BLK-008, BLK-009, BLK-010, or BLK-015 yet, because existing producers/validators/runtime paths have not been migrated to emit or consume the new contracts.

Next status levels:

1. Producer-migrated: launchers/scripts/runtime emit/consume v2 target manifests, extraction schemas, artifact manifests, and canonical error taxonomy.
2. Runtime-verified: Tallow runs produce artifacts matching the contracts from a Linux/CachyOS fresh shell.
3. Production-gated: policy, compliance, redaction, retention, replay, and data-quality gates fail closed where required.

## Next implementation target

Start with producer migration for BLK-008 because it is the upstream contract for all later phases:

- Add a Linux-native manifest migration/validation tool for legacy string-target manifests and v2 object-target manifests.
- Do not remove old `configs/tallow/targets.schema.json` yet.
- Make the migration produce a normalized v2 manifest artifact under `artifacts/phase2/` for verification.
- Only after that, wire extraction/error/artifact contracts into producers.
