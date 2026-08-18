# Stripe Operational Readiness Package

This package tracks launch-critical evidence for the Payments and Billing section of `legal/LAUNCH_CHECKLIST.md` without editing that checklist directly.

Scope covered:
- Stripe account verification prerequisites
- Sales tax registration evidence by nexus jurisdiction
- PCI DSS SAQ A checklist artifacts

## Files

- `STRIPE_ACCOUNT_VERIFICATION_PREREQUISITES.csv`
- `SALES_TAX_REGISTRATION_EVIDENCE.csv`
- `PCI_SAQ_A_CHECKLIST_ARTIFACTS.md`
- `scripts/bootstrap_payments_readiness_packet.ps1`
- `scripts/validate_payments_readiness_packet.ps1`

## Workflow

1. Create a dated execution packet:

```powershell
powershell -File hackthecart/legal/payments-readiness/scripts/bootstrap_payments_readiness_packet.ps1
```

2. Update tracker rows with owners, evidence paths, and next actions.
3. Attach evidence artifacts under the packet folder.
4. Run structural validation:

```powershell
powershell -File hackthecart/legal/payments-readiness/scripts/validate_payments_readiness_packet.ps1
```

5. Run strict readiness validation before launch sign-off:

```powershell
powershell -File hackthecart/legal/payments-readiness/scripts/validate_payments_readiness_packet.ps1 -RequireComplete
```

Strict mode launch gate expectations:
- Stripe verification rows (`STR-001..STR-008`) must be `done`.
- Sales-tax rows marked `registration_required=yes` must be `done`; `conditional` rows must be resolved (`done`/`waived`).
- PCI SAQ A artifact rows (`PCI-A-001..PCI-A-012`) must be `done`.
- All strict-gated rows above must include `evidence_path` values that resolve to existing files.

## Status Conventions

- `open`: not started
- `in_progress`: actively worked
- `blocked`: waiting on external party
- `done`: complete with evidence linked
- `waived`: exception approved with notes

## Evidence Path Conventions

Use repo-relative paths whenever possible, for example:

- `hackthecart/legal/payments-readiness/instances/20260428-210100/stripe-account-verification/stripe-dashboard-verification.png`
- `hackthecart/legal/payments-readiness/instances/20260428-210100/sales-tax-registration/tx-sales-tax-permit.pdf`
- `hackthecart/legal/payments-readiness/instances/20260428-210100/pci-saq-a/saq-a-submission.pdf`
