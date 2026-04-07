# Scraping Legal Basis

**Effective Date:** TBD
**Version:** 0.1 (draft)

This document records the legal basis under which HackTheCart collects publicly available product and price data from retailer sources. It exists for internal compliance, regulator review, and to satisfy Tallow's compile-time `@legal` annotations.

## Legal Framework

### United States

- **hiQ Labs v. LinkedIn (9th Cir. 2019; remanded 2022):** Scraping publicly accessible data does not violate the Computer Fraud and Abuse Act ("CFAA"). Authorization is required only for data behind authentication.
- **Van Buren v. United States (2021):** Narrowed CFAA "exceeds authorized access" to gating, not policy violations.
- **Meta v. Bright Data (2024):** Reaffirmed that scraping public, non-logged-in data is generally permissible.

### European Union

- **GDPR Art. 6(1)(f) "legitimate interest":** Permits processing of publicly available, non-personal commercial data for market research, with documented Legitimate Interest Assessment.
- **Database Directive (96/9/EC):** Restricts substantial extraction of structured databases. HackTheCart extracts product-level facts (name, price, SKU), not whole databases.

## HackTheCart's Operating Principles

1. **Public data only.** We never log in, never bypass paywalls, never circumvent technical access controls.
2. **Robots.txt respected.** Our crawler honors `Disallow` directives by default.
3. **Rate limited.** We crawl politely (see per-target table below). Burst defaults: 1 req/sec/host.
4. **Cache aggressively.** Repeat queries hit cache, not the origin.
5. **Identify ourselves.** User-Agent: `HackTheCartBot/1.0 (+https://hackthecart.app/bot)`.
6. **No personal data.** We extract product attributes, prices, and inventory state — not user reviews containing PII.
7. **Honor takedowns.** If a retailer requests removal in good faith, we negotiate.

## Per-Retailer Legal Basis

All entries use Tallow `@legal` basis values.

### Walmart
- **Source:** Public product pages (`walmart.com/ip/...`)
- **Auth:** None
- **Robots.txt:** Respected
- **Rate limit:** 0.5 req/sec
- **Tallow basis:** `.public_data`
- **Notes:** Public product catalog. No login. *hiQ* applies.

### Kroger
- **Source:** [Kroger Public API](https://developer.kroger.com/) + public store locator
- **Auth:** API key (free tier)
- **Robots.txt:** N/A (API)
- **Rate limit:** Per Kroger TOS (typically 10K calls/day)
- **Tallow basis:** `.api_terms` (sub-case of `.contract`)
- **Notes:** API has terms of service we accept. No scraping needed for products.

### Target
- **Source:** Public product pages + Redsky internal API (when available)
- **Auth:** None; Redsky uses public anon tokens
- **Robots.txt:** Respected
- **Rate limit:** 0.5 req/sec
- **Tallow basis:** `.public_data`
- **Degradation:** When Redsky tokens rotate, fall back to HTML scraping of public pages.
- **Notes:** Public-only. We do not use Target.com account features.

### Amazon
- **Source:** Public product pages only (`amazon.com/dp/...`)
- **Auth:** None — we never log in
- **Robots.txt:** Respected
- **Rate limit:** 0.2 req/sec (very conservative)
- **Tallow basis:** `.public_data`
- **Notes:** Amazon is litigious. We crawl slowly, do not bypass any controls, identify our bot, and honor any cease-and-desist immediately. We do not scrape reviews.

### Best Buy
- **Source:** [Best Buy Public API](https://developer.bestbuy.com/) + public product pages
- **Auth:** API key (free tier)
- **Robots.txt:** Respected
- **Rate limit:** Per API ToS
- **Tallow basis:** `.api_terms` + `.public_data`
- **Notes:** API is preferred path. Page scraping only as fallback.

### Costco / Sam's Club
- **Source:** Public catalog pages (`costco.com`, `samsclub.com`)
- **Auth:** None — we do not log in
- **Robots.txt:** Respected
- **Rate limit:** 0.3 req/sec
- **Tallow basis:** `.public_data`
- **Notes:** Many items require membership to purchase but are publicly listed. We collect public listing data only.

### HEB
- **Source:** Public product pages (`heb.com`)
- **Auth:** None
- **Robots.txt:** Respected
- **Rate limit:** 0.5 req/sec
- **Tallow basis:** `.public_data`
- **Notes:** Texas regional. No public API as of 2026; pages only.

## Tallow Enforcement

Each scraper module in the HackTheCart codebase carries a `@legal` annotation matching the table above. The Tallow compiler refuses to build a scraper that:

- Lacks a `@legal` annotation
- Uses an inappropriate basis for the target
- Stores `private` types without a retention period
- Sends requests without rate limiting on the IPPool

`tallow audit` produces a compliance report consumable by regulators.

## Cease-and-Desist Response

If a retailer sends a C&D:

1. Stop crawling that source within 24 hours.
2. Acknowledge receipt within 48 hours.
3. Negotiate API access or formal data partnership.
4. Update this document.

---

*Draft — pending legal review. Periodically revisit case law (hiQ, Meta v. Bright Data, etc.).*
