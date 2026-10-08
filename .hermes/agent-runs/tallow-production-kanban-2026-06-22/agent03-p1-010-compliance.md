# Agent 03 — P1-010 production compliance gate contract/enforcement scaffold

## Scope

Task: inspect P1-010 readiness for production compliance gate contract/enforcement, focusing existing compliance schema/scripts/tests and request-plan live/preflight gates. No real secrets, live scraping, destructive retention, deploys, resets, stashes, or reverts were performed.

Repo inspected: `/mnt/Personal/Nixe`.

## Current state found

### Existing compliance gate

Files inspected:

- `scripts/compliance_gate.py`
- `tests/test_phase9_compliance_gate.py`
- `schemas/tallow/compliance-gate-report.schema.json`
- `scripts/validate_tallow_contracts.py`
- `docs/operations/compliance-gate.md`

Current behavior:

- `scripts/compliance_gate.py` is a Phase 9 local/no-secret proof gate.
- It validates target manifest policy/compliance keys, local/fake vault references, redaction scan, and retention dry-run.
- It intentionally fails closed for:
  - live `--network-scope live`
  - inline `auth_ref`
  - real/non-local vault refs
  - sensitive literal headers
  - redaction findings
  - retention purge requests
- It writes `tallow.compliance_gate_report.v1`, `vault_resolution_report.json`, `redaction_scan_report.json`, `retention_dry_run_report.json`, and an artifact manifest.
- It does **not yet** emit a production/live gate section with `approval_id`, per-target legal metadata rollup, or explicit `accepted_for_live_preflight`/`accepted_for_live_execution` status.

### Existing run-plan live/preflight gates

Files inspected:

- `scripts/run_tallow_request_plan.py`
- `src/request_plan.rs`
- `src/main.rs`
- `tests/test_phase2_request_plan_runner.py`
- `tests/request_plan_cli.rs`
- `docs/operations/tallow-request-plan-runner.md`

Current behavior:

- Python runner:
  - `--network-scope live-preflight` validates source manifest policy/compliance and performs no network I/O.
  - `--network-scope live` is disabled in Python compatibility runner.
  - No `--compliance-gate-report` input exists.
  - Live-preflight can pass without any compliance gate report.
- Native Rust CLI:
  - `tallow run-plan --network-scope live-preflight` validates source manifest policy/compliance and performs no network I/O.
  - `tallow run-plan --network-scope live --approve-live` can execute native GET after policy, live approval, isolated output dir, no auth refs/unresolved headers, no browser fallback/artifact capture, and GET-only method gates.
  - No `--compliance-gate-report` input exists.
  - Live-preflight can pass without any compliance gate report.

## Gap proven locally

I ran a local-only one-off Python runner proof with a loopback URL and valid source manifest but no compliance gate report. It passed live-preflight with zero network I/O:

```bash
python3 - <<'PY'
# generated a temp tallow.request_plan.v1 + source manifest and ran:
# python3 -B scripts/run_tallow_request_plan.py --network-scope live-preflight ...
PY
```

Observed output:

```text
returncode= 0
stdout= request plan live policy preflight report written: /tmp/tmp2lpre9oq/report.json
stderr=
passed= True executed= 0 last_gate= {'details': 'source manifest allowlist/denylist/robots/rate-limit/compliance gates passed; no network requests executed', 'name': 'live_policy_preflight', 'status': 'pass'}
```

This is the P1-010 production gap: source-manifest compliance metadata is checked, but the separate compliance gate report is not required.

## Verification already run

```bash
python3 -B -m unittest tests.test_phase9_compliance_gate -v
```

Result:

```text
Ran 4 tests in 0.230s
OK
```

```bash
python3 scripts/validate_tallow_contracts.py
```

Result:

```text
contract validation passed
```

```bash
cargo test --test request_plan_cli live_preflight -- --nocapture
```

Result:

```text
running 7 tests
...
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 13 filtered out
```

```bash
git apply --check .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent03-p1-010-compliance.patch
```

Result: exit `0`, no output.

## Patch proposal produced

Patch path:

```text
/mnt/Personal/Nixe/.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent03-p1-010-compliance.patch
```

Patch type: RED/local-proof scaffold only, not applied to the dirty worktree.

It proposes tests for:

1. `tests/test_phase9_compliance_gate.py`
   - Requires a future compliance report contract to carry:
     - `production_gate.approval_id`
     - `production_gate.legal_metadata_status`
     - `production_gate.redaction_status`
     - `production_gate.retention_status`
     - `network_io_performed=false`
     - `destructive_retention_performed=false`
     - per-target legal metadata rollup.

2. `tests/test_phase2_request_plan_runner.py`
   - `live-preflight` without compliance gate report must fail closed before network with `compliance_gate_report_required`.
   - incomplete attached compliance gate report missing legal metadata must fail closed before network with `compliance_gate_legal_metadata_missing`.

3. `tests/request_plan_cli.rs`
   - native `tallow run-plan --network-scope live-preflight` without compliance gate report must fail closed before network with `compliance_gate_report_required`.

The patch deliberately does not implement production behavior because P1-010 is `Ready after P1-009` and the P1-009 vault report shape is not present yet (`schemas/tallow/*vault*` search returned no schema files).

## Recommended P1-010 integration plan

### 1. Extend compliance report contract

Update `schemas/tallow/compliance-gate-report.schema.json` and `scripts/validate_tallow_contracts.py` to require/validate a production gate sub-contract, e.g.:

```json
{
  "production_gate": {
    "approval_id": "P1-010-...",
    "legal_metadata_status": "complete",
    "redaction_status": "passed",
    "retention_status": "dry_run_only",
    "accepted_for_live_preflight": true,
    "accepted_for_live_execution": false,
    "network_io_performed": false,
    "destructive_retention_performed": false
  },
  "legal": {
    "targets": [
      {
        "target_id": "...",
        "source_authority": "...",
        "purpose": "...",
        "legal_basis": "...",
        "pii_policy": "...",
        "retention_days": 7,
        "robots_mode": "strict"
      }
    ]
  }
}
```

Fail closed if any target is missing `source_authority`, `purpose`, `legal_basis`, `pii_policy`, positive `retention_days`, or valid `robots_mode`.

### 2. Teach `scripts/compliance_gate.py` to emit the new sections

- Reuse target manifest compliance data for `legal.targets`.
- Reuse existing redaction/vault/retention proof sections.
- Record approval id from a new explicit flag or the existing `--human-approval-ref`; do not treat it as permission for destructive purge.
- Keep `destructive_action_performed=false` always in this slice.
- Keep `real_vault_contacted=false` and no secret material in local proof.

### 3. Add run-plan compliance gate report input

Python runner:

```bash
scripts/run_tallow_request_plan.py \
  --network-scope live-preflight \
  --compliance-gate-report path/to/compliance_audit_report.json
```

Native CLI:

```bash
tallow run-plan \
  --network-scope live-preflight \
  --compliance-gate-report path/to/compliance_audit_report.json
```

### 4. Enforce before any network I/O

For both Python and native surfaces, before live-preflight pass or native live execution:

- If `network_scope in {live-preflight, live}` and report path missing: block with `compliance_gate_report_required`.
- If report unreadable/invalid schema: block with `compliance_gate_report_invalid`.
- If report `passed != true`: block with `compliance_gate_report_failed`.
- If report `target_manifest.sha256` does not match attached source manifest sha: block with `compliance_gate_manifest_mismatch`.
- If no `approval_id`: block with `compliance_gate_approval_missing`.
- If legal metadata missing: block with `compliance_gate_legal_metadata_missing`.
- If `redaction.raw_values_emitted != false` or findings exist: block with `compliance_gate_redaction_failed`.
- If `retention.destructive_action_performed != false`: block with `compliance_gate_retention_destructive`.
- If `vault.real_vault_contacted != false` or `secret_material_serialized != false` after P1-009: block with vault-specific code.

### 5. Update existing live-preflight success tests

After enforcement is implemented, existing live-preflight passing tests must generate/pass a valid local-proof compliance gate report. Otherwise the intended P1-010 failure will supersede their older assertions.

### 6. Docs update

Update:

- `docs/operations/compliance-gate.md`
- `docs/operations/tallow-request-plan-runner.md`

State clearly:

- local compliance proof does not equal legal approval;
- live/live-preflight requires a report path;
- destructive retention remains blocked;
- real vault/secret resolution remains blocked until P1-009 is completed and reviewed.

## Blockers / dependency on P1-009

P1-010 should not be completed until P1-009 defines the vault report shape. Current repo inspection found no `schemas/tallow/vault-resolution-report.schema.json` yet.

Needed from P1-009:

- canonical vault report section/schema names;
- fields for provider id, reference hash, resolution status;
- explicit `secret_material_serialized=false` / equivalent;
- `real_vault_contacted=false` for local proof;
- agreed reason codes for unresolved/unsupported providers.

P1-010 can proceed with RED tests now, but final enforcement should depend on those P1-009 names to avoid schema churn.

## Files created/modified by this agent

Created only coordination artifacts:

- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent03-p1-010-compliance.md`
- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent03-p1-010-compliance.patch`

No repo source/test/docs files were modified in the dirty worktree.
