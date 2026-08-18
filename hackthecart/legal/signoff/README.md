# Final Sign-Off and FTC Launch Review Package

This package provides a structured evidence workflow for the final launch gate items in `legal/LAUNCH_CHECKLIST.md`:

- Legal counsel sign-off (written)
- CTO sign-off
- Founder sign-off
- Launch announcement reviewed for FTC compliance

## Package Contents

- `SIGNOFF_TRACKER.csv`: machine-readable status for the four required gates.
- `FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md`: FTC-specific review checklist for launch communications.
- `templates/`: role-specific sign-off templates.
- `scripts/bootstrap_signoff_packet.ps1`: creates a timestamped packet in `instances/`.
- `scripts/validate_signoff_packet.ps1`: validates structure and readiness.
- `checks/`: optional local or CI validator outputs.

## Quick Start

1. Bootstrap a packet:

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\legal\signoff\scripts\bootstrap_signoff_packet.ps1 -RootDir .
```

2. Fill required artifacts in the packet:
- `SIGNOFF_TRACKER.csv`
- `FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md`
- `artifacts/legal-counsel/LEGAL_COUNSEL_SIGNOFF.md`
- `artifacts/cto/CTO_SIGNOFF.md`
- `artifacts/founder/FOUNDER_SIGNOFF.md`
- `artifacts/ftc/FTC_LAUNCH_ANNOUNCEMENT_REVIEW.md`

3. Run validation (informational mode):

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_signoff_readiness.ps1 -RootDir .
```

4. Run strict gate (all four items must be complete):

```powershell
powershell -ExecutionPolicy Bypass -File .\hackthecart\infra\compliance\verify_signoff_readiness.ps1 -RootDir . -RequireComplete
```

## Validation Rules Summary

- Required tracker rows exist for `SIG-LEGAL`, `SIG-CTO`, `SIG-FOUNDER`, `SIG-FTC`.
- Required status, ownership, due date, and action fields are populated.
- `done` rows include evidence paths.
- FTC review document has required sections and checklist content.
- Strict mode requires:
  - all four rows in `SIGNOFF_TRACKER.csv` are `done`
  - all sign-off artifacts exist
  - no unchecked FTC checklist items
  - no unresolved placeholder tokens such as `<NAME>`

