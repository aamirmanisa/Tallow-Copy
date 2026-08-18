# Insurance Readiness Package

This package tracks launch-critical evidence for insurance coverage items in `legal/LAUNCH_CHECKLIST.md` without editing that checklist directly.

Scope covered:
- General liability insurance
- Cyber liability / data breach insurance
- E&O (errors and omissions)

## Files

- `INSURANCE_COVERAGE_TRACKER.csv`
- `INSURANCE_LIMITS_REQUIREMENTS.csv`
- `CLAIMS_CONTACTS_AND_NOTICES.md`
- `templates/GENERAL_LIABILITY_EVIDENCE_TEMPLATE.md`
- `templates/CYBER_LIABILITY_EVIDENCE_TEMPLATE.md`
- `templates/ERRORS_AND_OMISSIONS_EVIDENCE_TEMPLATE.md`
- `scripts/bootstrap_insurance_readiness_packet.ps1`
- `scripts/validate_insurance_readiness_packet.ps1`

## Workflow

1. Create a dated execution packet:

```powershell
powershell -File hackthecart/legal/insurance/scripts/bootstrap_insurance_readiness_packet.ps1
```

2. Update tracker rows with owners, deadlines, and evidence paths.
3. Attach artifacts under the packet subfolders.
4. Run structural validation:

```powershell
powershell -File hackthecart/legal/insurance/scripts/validate_insurance_readiness_packet.ps1
```

5. Run strict launch validation:

```powershell
powershell -File hackthecart/legal/insurance/scripts/validate_insurance_readiness_packet.ps1 -RequireComplete
```

## Status Conventions

- `open`: not started
- `in_progress`: actively worked
- `blocked`: waiting on external party
- `done`: complete with evidence linked
- `waived`: exception approved with written rationale

## Evidence Path Conventions

Use repo-relative paths whenever possible, for example:

- `hackthecart/legal/insurance/instances/20260428-210100/general-liability/general-liability-policy.pdf`
- `hackthecart/legal/insurance/instances/20260428-210100/cyber-liability/cyber-policy-declaration.pdf`
- `hackthecart/legal/insurance/instances/20260428-210100/eo-liability/eo-policy-declaration.pdf`
