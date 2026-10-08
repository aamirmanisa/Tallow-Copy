# Agent 02 — P1-009 Python runner/compliance vault-provider fail-closed spike

## Summary

Agent 02 worked in isolated copy `/home/aamir/nixe-agent02-p1-009` and did not modify or commit main repo source files. The implementation patch was written to:

- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent02-p1-009-python.patch`

## Scope

Focused files in the patch:

- `scripts/run_tallow_request_plan.py`
- `tests/test_phase2_request_plan_runner.py`
- `scripts/compliance_gate.py`
- `tests/test_phase9_compliance_gate.py`
- `schemas/tallow/compliance-gate-report.schema.json`
- `scripts/validate_tallow_contracts.py`

## Findings

- Existing Python runner already failed closed on literal sensitive headers and redacted request-plan snapshots.
- Existing compliance gate already produced a local vault report but lacked a richer provider/report shape.
- Real vault refs were classified as human-gated rather than explicit unsupported-provider fail-closed.
- Existing runner rejected any `auth_ref` but did not emit a redacted vault-resolution report/report shape.

## Patch behavior

The patch adds vault/provider classification to the Python request-plan runner:

- Accepts only fake/local references as local-proof metadata.
- Fails closed for real/unsupported providers such as `vault://aws-sm/...`.
- Rejects inline/non-reference `auth_ref`.
- Emits redacted `vault_resolution_report.json`.
- Adds report fields:
  - `provider_id`
  - `reference_hash`
  - `resolution_status`
  - `secret_material_resolved=false`
  - `secret_material_serialized=false`
  - `auth_ref_serialized=false`
  - `real_vault_contacted=false`
- Avoids serializing raw `auth_ref` in run report, request rows, vault report, and snapshot.

The patch also updates compliance-gate provider classification:

- `vault://local/...`, `vault://fake/...`, `local://...`, and `fake://...` remain local/fake only.
- Unsupported real provider refs fail closed with `unsupported_vault_provider`.
- Vault report includes provider id and serialization/contact booleans.

## Tests added by patch

- Runner: real vault ref fails closed before network and raw auth ref does not leak.
- Runner: fake/local vault dry-run emits only redacted metadata and makes no network requests.
- Compliance gate: unsupported real vault ref fails closed with no raw auth ref in audit/vault reports.

## Verification run in isolated copy

```text
python3 -B -m unittest tests.test_phase2_request_plan_runner tests.test_phase9_compliance_gate -v
Ran 24 tests in 10.105s — OK

python3 scripts/validate_tallow_contracts.py
contract validation passed
```

## Patch status

- Patch exists.
- Patch apply check in main repo passed after agent completion.
- `git diff --check` and secret scan still need to be run after integration in the main repo.
- Patch has not been committed.
