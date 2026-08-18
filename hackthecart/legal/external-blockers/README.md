# External Blockers Scaffold

This directory is the working package for external launch blockers owned by legal/ops:

- trademark clearance
- USPTO filing
- domain portfolio registration
- app store account setup and name reservation
- final launch sign-off collection

Use this package as the source of truth for blocker execution evidence. It is intentionally separate from policy docs and launch checklists.

## Contents

- `EXTERNAL_BLOCKERS_TRACKER.csv`: action-level tracker (owner, due date, dependency, evidence, next action)
- `BRAND_IP_CHECKLIST_TRACKER.csv`: machine-readable checklist rows for Brand/IP launch blockers
- `BLOCKER_STATUS_BOARD.md`: human-readable status rollup for standups and legal syncs
- `templates/`: packet templates for each blocker track
- `templates/brand-ip-evidence/`: evidence file templates mapped to strict Brand/IP checklist items
- `evidence/README.md`: exact required evidence file paths for strict validation
- `scripts/bootstrap_external_blockers.ps1`: creates a dated execution packet under `instances/`
- `scripts/validate_external_blockers.ps1`: validates tracker completeness and open blocker risk
- `scripts/validate_brand_ip_evidence.ps1`: strict validator that fails until required Brand/IP evidence files exist and rejects placeholder/template content
- `scripts/sync_brand_ip_checklist.ps1`: fail-safe checklist sync that sets Brand/IP checkboxes to `[x]` only when strict validation passes

## Workflow

1. Clone the baseline tracker into a dated packet:

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/bootstrap_external_blockers.ps1
```

2. Work out of the new folder under `legal/external-blockers/instances/`.
3. Keep `EXTERNAL_BLOCKERS_TRACKER.csv` current with owner, next action, and evidence links.
4. Run validation before sign-off meetings:

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/validate_external_blockers.ps1
```

Strict go/no-go mode (fails when any `BLOCKER` remains open):

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/validate_external_blockers.ps1 -FailOnOpenBlockers
```

5. Run strict Brand/IP evidence validation (fails until required files exist):

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/validate_brand_ip_evidence.ps1
```

Optional: sync only Brand/IP lines in `legal/LAUNCH_CHECKLIST.md` from strict validator results.

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/sync_brand_ip_checklist.ps1 -RepoRoot .\hackthecart
```

Validator report output:
- `legal/launch-evidence/generated/brand-ip/latest_brand_ip_validation.json`

6. Copy approved sign-offs and filing receipts into the active instance packet.

## Status Conventions

- `open`: not started
- `in_progress`: actively worked
- `blocked`: waiting on external party
- `done`: completed with evidence linked
- `waived`: formally waived with approver/date in notes

## Evidence Conventions

Use repo-relative paths whenever possible, for example:

- `legal/external-blockers/instances/20260428-145500/uspto/teas-receipt.pdf`
- `legal/external-blockers/instances/20260428-145500/trademark/counsel-clearance-opinion.md`
