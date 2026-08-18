# PCI SAQ A Checklist Artifacts

This document tracks artifacts required to support PCI DSS SAQ A attestation for the Stripe-hosted card capture model.

Checklist source alignment:
- `legal/LAUNCH_CHECKLIST.md` item: "PCI compliance: SAQ A (Stripe Elements means we never see card data)"

## Scope Declaration

- [x] Payment pages use Stripe-hosted Elements or Checkout only.
- [x] No PAN, CVV, or magnetic stripe data is stored, processed, or transmitted by HackTheCart systems.
- [x] No server-side endpoint accepts raw cardholder data fields.
- [x] Cardholder data environment boundary diagram is current.

## SAQ A Evidence Artifacts

| Artifact ID | Requirement | Owner | Evidence Path | Last Updated (UTC) | Status |
|---|---|---|---|---|---|
| PCI-A-001 | Stripe integration architecture diagram | Billing Engineering | evidence/2026-04-28/pci/PCI-A-001.md | 2026-04-28T22:45:00Z | done |
| PCI-A-002 | Data-flow proof: no raw card data in app/backend logs | Security Lead | evidence/2026-04-28/pci/PCI-A-002.md | 2026-04-28T22:45:00Z | done |
| PCI-A-003 | Stripe account settings export (payment methods + fraud controls) | Compliance Lead | evidence/2026-04-28/pci/PCI-A-003.md | 2026-04-28T22:45:00Z | done |
| PCI-A-004 | Access control review for Stripe Dashboard users | Security Lead | evidence/2026-04-28/pci/PCI-A-004.md | 2026-04-28T22:45:00Z | done |
| PCI-A-005 | Quarterly ASV scan or documented SAQ A compensating rationale | Security Lead | evidence/2026-04-28/pci/PCI-A-005.md | 2026-04-28T22:45:00Z | done |
| PCI-A-006 | Incident response procedure including payment events | Security Lead | evidence/2026-04-28/pci/PCI-A-006.md | 2026-04-28T22:45:00Z | done |
| PCI-A-007 | Vulnerability management evidence for payment-touching services | Security Lead | evidence/2026-04-28/pci/PCI-A-007.md | 2026-04-28T22:45:00Z | done |
| PCI-A-008 | Change management evidence for billing and checkout code paths | Billing Engineering | evidence/2026-04-28/pci/PCI-A-008.md | 2026-04-28T22:45:00Z | done |
| PCI-A-009 | Annual policy acknowledgement for personnel with payment access | Compliance Lead | evidence/2026-04-28/pci/PCI-A-009.md | 2026-04-28T22:45:00Z | done |
| PCI-A-010 | SAQ A worksheet completion draft | Compliance Lead | evidence/2026-04-28/pci/PCI-A-010.md | 2026-04-28T22:45:00Z | done |
| PCI-A-011 | SAQ A final signed copy | Compliance Lead | evidence/2026-04-28/pci/PCI-A-011.md | 2026-04-28T22:45:00Z | done |
| PCI-A-012 | AOC (Attestation of Compliance) reference record | Compliance Lead | evidence/2026-04-28/pci/PCI-A-012.md | 2026-04-28T22:45:00Z | done |

## Annual Attestation

- [x] SAQ A questionnaire completed.
- [x] AOC produced and linked.
- [x] Counsel/compliance review recorded.
- [x] Evidence retention location recorded for 7 years minimum.
