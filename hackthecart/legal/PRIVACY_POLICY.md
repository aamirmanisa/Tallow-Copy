# HackTheCart Privacy Policy

**Effective Date:** TBD
**Last Updated:** 2026-04-06
**Version:** 0.1 (draft — pending legal review)

HackTheCart is built privacy-first. This policy explains what we collect, why, and the rights you have. We aim to write this in plain English.

## 1. Who We Are

HackTheCart, Inc. ("we") operates hackthecart.app. For privacy questions, contact **privacy@hackthecart.app**.

## 2. What We Collect

| Category | Examples | Why |
|----------|----------|-----|
| Account data | Email, hashed password | Authentication |
| Location | ZIP code | Find nearby stores and regional pricing |
| Preferences | Dietary filters, favorite stores | Personalization |
| Activity | Search history, watchlists, price alerts | Provide the Service |
| Optional uploads | Receipt images (OCR'd then deleted) | Pantry tracking |
| Household | Names of shared members, shared lists | Household features |
| Payment | Stripe customer ID (we never see your card) | Billing |
| Technical | IP address, browser type, request timestamps | Security, abuse prevention |

We do **not** collect: precise GPS, contacts, microphone, camera (except when you upload a receipt), social media data.

## 3. How We Use Data

- Provide and improve the Service
- Send transactional emails (price alerts, account notices)
- Detect fraud and abuse
- Comply with legal obligations
- Aggregate analytics (anonymized)

We do **not** sell your data. We do **not** use your data to train third-party AI models. We do **not** show ads.

## 4. Tallow's Compile-Time Guarantees

HackTheCart is written in [Tallow](https://tallow-lang.org), a programming language where privacy is enforced by the compiler. Personal data fields like email and ZIP code carry the `private` type qualifier; passwords and tokens carry `secret`. The compiler refuses to build code that:

- Logs personal data without redaction
- Serializes secrets to disk or network
- Makes a network call without a documented `@legal` basis (GDPR Art. 6)
- Stores personal data without an explicit retention period

This is a structural guarantee, not a checklist. We believe HackTheCart is the first consumer service with mechanically enforced GDPR compliance.

## 5. Data Processors (Subprocessors)

We use the following vendors to operate HackTheCart. Each has signed (or will sign) a Data Processing Agreement.

| Processor | Purpose | Region |
|-----------|---------|--------|
| Cloudflare | CDN, DDoS, edge caching | Global |
| Stripe | Payment processing | US/EU |
| Resend | Transactional email | US/EU |
| Postgres host (TBD) | Primary database | US |
| Backblaze B2 | Backups, receipt blob storage | US |
| Plausible | Cookieless analytics | EU |
| Sentry (self-hosted) | Error tracking | US |

## 6. Your Rights

Depending on your jurisdiction, you have the following rights:

**GDPR (EU/UK):** Access (Art. 15), rectification (16), erasure (17), restriction (18), portability (20), objection (21), and rights regarding automated decisions (22).

**CCPA/CPRA (California):** Know, delete, correct, opt out of sale/sharing (we do neither), limit use of sensitive data, non-discrimination.

**Other:** PIPEDA (Canada), LGPD (Brazil), APPI (Japan), Privacy Act (Australia) — equivalent rights.

## 7. How to Exercise Your Rights (DSAR)

Email **privacy@hackthecart.app** with the subject "DSAR: [request type]". We will:

1. Verify your identity (typically via the email on file).
2. Respond within **30 days** (extendable to 60 for complex requests).
3. Provide data in machine-readable JSON for portability requests.

You may also use in-app self-service: Settings → Privacy → Download My Data / Delete My Account.

## 8. Data Retention

| Data | Retention |
|------|-----------|
| Account data | Until deletion + 30 days backup window |
| Search history | 90 days rolling |
| Watchlists | Until you delete them |
| Receipt images | Deleted within 24 hours of OCR |
| Receipt OCR text | Until you delete it |
| Logs (anonymized) | 30 days |
| Audit logs (`tallow audit`) | 7 years (legal obligation) |
| Stripe records | 7 years (tax law) |

## 9. Cookies and Tracking

See [COOKIE_POLICY.md](COOKIE_POLICY.md). Short version: session cookie + preferences only. Analytics is Plausible (cookieless).

## 10. Children Under 13

HackTheCart is not directed at children under 13 (or 16 in the EU/UK). We do not knowingly collect data from them. If you believe a child has created an account, contact privacy@hackthecart.app and we will delete it.

## 11. International Data Transfers

If you are in the EU/UK, your data may be transferred to the US. We rely on Standard Contractual Clauses (SCCs) and the EU-US Data Privacy Framework where applicable. Cloudflare and Stripe both maintain DPF certification.

## 12. Security

- TLS 1.3 with post-quantum hybrid key exchange (ML-KEM-768) for all connections
- Argon2id password hashing
- Encrypted database backups
- Principle of least privilege for staff access
- Annual penetration testing (post-launch)

In the unlikely event of a breach, we will notify affected users within 72 hours as required by GDPR Art. 33.

## 13. Changes to This Policy

We will notify users of material changes by email and in-app banner at least 14 days in advance.

## 14. Contact

privacy@hackthecart.app
Data Protection Officer (DPO): dpo@hackthecart.app (EU representative TBD)
Mailing: [Placeholder], Austin, TX

---

*This Privacy Policy is a draft and has not been reviewed by counsel.*
