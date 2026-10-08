# Phase 2 Producer Migration 10-Agent Final Integration Report

Timestamp: 2026-06-12 12:10 CDT

## Goal

Continue Phase 2 after the initial contract spine by using a 10-agent report-only sweep, then serially integrating the first BLK-008 producer-migration slice.

Active platform: Linux/CachyOS.

## Reports consumed

- `agent-01-target-manifest-contract-audit.md`
- `agent-02-producers-launchers-audit.md`
- `agent-03-rust-runtime-consumer-audit.md`
- `agent-04-normalizer-design.md`
- `agent-05-launcher-injection-wiring.md`
- `agent-06-compliance-policy-migration.md`
- `agent-07-extraction-error-artifact-dependencies.md`
- `agent-08-stdlib-surface-manifest.md`
- `agent-09-validation-gates.md`
- `agent-10-dirty-worktree-qa-boundary.md`

## Serial integration completed

Implemented the first BLK-008 producer-migration slice:

- Added `scripts/normalize_tallow_targets.py`.
  - Stdlib-only and Linux-native.
  - Converts legacy URL-string targets and transitional object targets into canonical `tallow.target_manifest.v2` object targets.
  - Preserves compatible v2 fields where present: `headers`, `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `compliance`, `retry`, `tags`.
  - Generates deterministic target IDs and deterministic JSON output.
  - Emits a machine-readable normalization report.
  - Provides `compat`, `strict`, and `production` modes.
  - Fails strict mode for synthesized compliance unless explicitly allowed.

- Extended `scripts/validate_tallow_contracts.py`.
  - Added repeatable `--target-manifest` validation.
  - Generated v2 artifacts are now checked for object targets, `id`, HTTP(S) `url`, valid `method`, target compliance keys, and top-level policy keys.
  - This prevents static-example-only validation from hiding producer-output drift.

- Generated the canonical migration proof artifact:
  - `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`
  - `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json`

- Added/updated docs:
  - `docs/operations/tallow-target-normalization.md`
  - `docs/operations/tallow-contract-validation.md`
  - `docs/architecture/tallow-phase2-contracts.md`
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-docs-contract-map.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`
  - `.hermes/project-memory.md`

## Verification run

```text
python3 -m py_compile scripts/validate_tallow_contracts.py scripts/normalize_tallow_targets.py
```

Result: passed.

```text
python3 scripts/normalize_tallow_targets.py --input configs/tallow/targets.example.json --write-report-default
```

Result:

```text
normalization warnings: 9
target manifest normalized: artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json
```

Warnings were expected and documented:

- legacy `wave_concurrency` is scheduler-only and dropped from target-manifest v2 retry;
- legacy targets lack target-level compliance, so compat mode synthesizes approval-required conservative compliance.

```text
python3 scripts/validate_tallow_contracts.py \
  --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json \
  --report-path artifacts/phase2/contract_validation_report.json
```

Result:

```text
contract validation passed
```

```text
python3 -m json.tool artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json >/dev/null
python3 -m json.tool artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json >/dev/null
python3 -m json.tool artifacts/phase2/contract_validation_report.json >/dev/null
```

Result: passed.

Fail-closed strict-mode probe:

```text
strict_exit=1
- compliance.missing targets[0].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[1].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[2].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[3].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
- compliance.missing targets[4].compliance: compliance is missing; pass --allow-synthesized-compliance to synthesize in strict/production mode
target normalization failed: normalization failed with 5 error(s)
```

## Gate decision

Post-integration QA report: `docs/mega/phase2-producer-migration-10agent/post-integration-qa-report.md`.

QA verdict: APPROVED.

APPROVED for the narrow Phase 2 BLK-008 normalization/validation slice.

Status now:

- Phase 2 initial contract spine: contract-defined.
- BLK-008: Partial.
  - Done: Linux-native v1/string-target to v2 object-target normalization and validation.
  - Not done: launcher/injection/runtime execution of full object-target semantics.
- BLK-009: Open.
- BLK-010: Open.
- BLK-015: Open.

## Explicit non-claims

This pass does not claim:

- live browser launch proof;
- POST/body/GraphQL runtime execution;
- extraction schema row validation;
- artifact manifest emission by launchers;
- production compliance gates;
- benchmark/performance readiness;
- Windows/PowerShell support.

## Next step

Continue BLK-008 with launcher/injection wiring. The next slice should consume the normalized v2 artifact and either preserve full object-target metadata in a request plan or fail fast for unsupported method/body/graphql cases instead of silently downgrading to URL-only GET.
