# HackTheCart Legal Documentation

This directory contains all legal, compliance, and policy documentation for HackTheCart, a privacy-first grocery and product price comparison service built on the Tallow programming language.

> **DISCLAIMER**: All documents in this directory are drafts. They have NOT been reviewed by a licensed attorney. Do not publish or rely on these as legal advice. All `legal@hackthecart.app` contacts and physical addresses are placeholders.

## Documents

| File | Purpose |
|------|---------|
| [TERMS_OF_SERVICE.md](TERMS_OF_SERVICE.md) | User agreement, billing, prohibited use |
| [PRIVACY_POLICY.md](PRIVACY_POLICY.md) | Data collection, processing, GDPR/CCPA rights |
| [COOKIE_POLICY.md](COOKIE_POLICY.md) | Cookie usage (minimal — Plausible analytics) |
| [ACCEPTABLE_USE.md](ACCEPTABLE_USE.md) | Rate limits, anti-scraping, abuse policy |
| [DMCA.md](DMCA.md) | Copyright takedown procedures |
| [MAP_POLICY.md](MAP_POLICY.md) | Minimum Advertised Price compliance |
| [SCRAPING_LEGAL_BASIS.md](SCRAPING_LEGAL_BASIS.md) | Per-retailer legal basis under hiQ v. LinkedIn |
| [DATA_SOURCES.md](DATA_SOURCES.md) | Open data licenses and attribution |
| [FTC_DISCLOSURE.md](FTC_DISCLOSURE.md) | Affiliate disclosure language |
| [TRADEMARK_SEARCH.md](TRADEMARK_SEARCH.md) | "HackTheCart" mark conflicts and alternatives |
| [LAUNCH_CHECKLIST.md](LAUNCH_CHECKLIST.md) | Pre-launch legal/compliance gate |

## Why Tallow Matters Here

HackTheCart is implemented in Tallow, which enforces GDPR compliance at compile time via `@legal` annotations and `private`/`secret` type qualifiers. This means many of the obligations in our Privacy Policy are mechanically guaranteed by the compiler — personal data cannot be logged raw, secrets cannot be serialized, and every network call has a documented legal basis.

## Contact

- Legal: legal@hackthecart.app (placeholder)
- DMCA Agent: dmca@hackthecart.app (placeholder)
- Privacy / DSAR: privacy@hackthecart.app (placeholder)

## Status

All documents are version 0.1 draft. Lawyer review required before launch — see [LAUNCH_CHECKLIST.md](LAUNCH_CHECKLIST.md).
