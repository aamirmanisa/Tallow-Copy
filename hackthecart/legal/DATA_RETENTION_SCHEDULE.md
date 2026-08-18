# Data Retention Schedule

## Policy Baseline
- Keep only data needed for product operation, safety, and compliance.
- Default retention aligns with 30-day operational log window where feasible.

## Categories

| Category | Purpose | Retention | Deletion Mode |
|---|---|---|---|
| Access logs | Reliability, abuse prevention | 30 days | Rolling purge |
| Error logs | Debugging and incident response | 30 days | Rolling purge |
| Consent records | Legal proof of consent/opt-out | 24 months | Scheduled archive + delete |
| DSAR records | Compliance workflow evidence | 24 months | Scheduled archive + delete |
| Session records | Auth continuity and security | Session TTL + 30 days | Expiry + purge |
| Billing webhook events | Reconciliation/audit | 24 months | Scheduled archive + delete |
| Scrape/job telemetry | Performance and QA | 90 days | Rolling purge |

## Controls
1. Retention windows are enforced via scheduled cleanup jobs.
2. High-risk datasets are minimized and pseudonymized where possible.
3. Production changes to retention windows require legal sign-off.

