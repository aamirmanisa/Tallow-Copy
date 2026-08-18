# Privacy Ops Readiness Package

This package tracks launch-critical privacy operations evidence for the following checklist items:

- DMCA designated agent registered with U.S. Copyright Office
- DPAs signed with Stripe, Cloudflare, Resend, Postgres host, Backblaze B2, Plausible
- EU representative appointed (when EU users are expected)

The package does not edit `legal/LAUNCH_CHECKLIST.md`. It provides machine-checkable readiness artifacts.

## Files

- `DPA_VENDOR_TRACKER.csv`
- `DMCA_DESIGNATED_AGENT_REGISTRATION_TRACKER.csv`
- `EU_REP_APPOINTMENT_TRACKER.csv`
- `templates/DPA_EXECUTION_PACKET_TEMPLATE.md`
- `templates/DMCA_REGISTRATION_PACKET_TEMPLATE.md`
- `templates/EU_REP_APPOINTMENT_PACKET_TEMPLATE.md`
- `scripts/bootstrap_privacy_ops_packet.ps1`
- `scripts/validate_privacy_ops_packet.ps1`

Optional wrapper:

- `infra/compliance/verify_privacy_ops_readiness.ps1`

## Workflow

1. Create a dated packet:

```powershell
powershell -File hackthecart/legal/privacy-ops/scripts/bootstrap_privacy_ops_packet.ps1
```

2. Fill tracker rows with owner, timeline, and evidence references.
3. Store evidence files in packet folders under `instances/<packet>/`.
4. Run structural validation:

```powershell
powershell -File hackthecart/legal/privacy-ops/scripts/validate_privacy_ops_packet.ps1
```

5. Run strict launch-readiness validation:

```powershell
powershell -File hackthecart/legal/privacy-ops/scripts/validate_privacy_ops_packet.ps1 -RequireComplete
```

## Status Conventions

- `open`: not started
- `in_progress`: actively worked
- `blocked`: waiting on vendor or counsel
- `done`: complete with evidence
- `waived`: exception approved with written rationale and evidence

## Strict Validation Rules

- DMCA tracker must have control `DMCA-001` and status `done`.
- DPA tracker must contain all required vendors and each must be `done`.
- EU rep tracker must have control `EUREP-001`.
- If `eu_users_expected=yes`, EU rep control must be `done`.
- If `eu_users_expected=no`, EU rep control must be `waived` with waiver notes and evidence.
- Any `done` control requires evidence reference and execution/effective dates where applicable.

