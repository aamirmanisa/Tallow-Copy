# Stripe Operational Readiness Check

This check validates the repo-tracked Stripe launch readiness artifacts:

- Stripe account verification prerequisites tracker
- Sales tax registration evidence tracker
- PCI SAQ A artifact checklist

## Structural Validation

Use this mode in CI to ensure the package is present and well-formed:

```powershell
powershell -File hackthecart/infra/compliance/verify_stripe_operational_readiness.ps1 `
  -OutputJsonPath hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_ci.json `
  -OutputTextPath hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_ci.txt
```

## Launch-Go Validation

Use strict mode when deciding launch readiness:

```powershell
powershell -File hackthecart/infra/compliance/verify_stripe_operational_readiness.ps1 `
  -PacketPath hackthecart/legal/payments-readiness/instances/<packet-id> `
  -RequireComplete `
  -OutputJsonPath hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_strict.json `
  -OutputTextPath hackthecart/legal/payments-readiness/checks/stripe_operational_readiness_strict.txt
```

Strict mode fails when required rows are not complete, evidence links are missing, or PCI SAQ A checklist items remain unchecked.
