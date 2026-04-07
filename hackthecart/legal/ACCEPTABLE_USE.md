# HackTheCart Acceptable Use Policy

**Effective Date:** TBD
**Version:** 0.1 (draft)

This Acceptable Use Policy ("AUP") supplements the [Terms of Service](TERMS_OF_SERVICE.md). By using HackTheCart, you agree to these rules.

## 1. No Scraping

You may not scrape, crawl, mirror, or programmatically extract data from hackthecart.app, the HackTheCart mobile apps, or any HackTheCart-operated endpoint, except via our official API under a valid API license.

Prohibited methods include but are not limited to:
- Headless browsers (Puppeteer, Playwright, Selenium)
- HTTP libraries (curl, requests, axios) iterating over pages
- Browser extensions that bulk-extract data
- AI agents that automate page reads at scale
- Mirroring or republishing HackTheCart's database

We use multiple detection layers including request fingerprinting, behavior analysis, and rate-limit telemetry. Detected scraping will result in immediate IP blocks and account termination, and may be pursued under the CFAA.

## 2. No Commercial Use Without API License

You may use HackTheCart for personal household price comparison, meal planning, and grocery management. You may **not** use HackTheCart output to:

- Power a competing product
- Resell HackTheCart data
- Feed HackTheCart data into a commercial pricing engine, ML model, or BI tool

If you need commercial access, contact **api@hackthecart.app** for licensing.

## 3. Rate Limits

Default per-user rate limits (subject to change):

| Endpoint | Free Tier | Paid Tier |
|----------|-----------|-----------|
| Product search | 60 / minute | 600 / minute |
| Watchlist updates | 30 / minute | 300 / minute |
| Receipt OCR | 5 / day | 100 / day |
| API (licensed) | per contract | per contract |

Hitting rate limits returns HTTP 429 with `Retry-After`. Sustained violations trigger temporary then permanent blocks.

## 4. Prohibited Conduct

- Bypassing or attempting to bypass authentication, authorization, or rate limiting
- Creating multiple accounts to evade limits
- Distributing malware, phishing content, or illegal material via household chat or shared lists
- Harassing other household members via shared features
- Using HackTheCart to violate any third-party rights or applicable law

## 5. Reporting Abuse

Email **abuse@hackthecart.app**. We respond within 48 hours.

## 6. Consequences

In order of escalation:

1. Warning email
2. Temporary rate-limit reduction
3. 24-hour suspension
4. Permanent account termination
5. IP/network ban
6. Civil action under CFAA, DMCA, or contract law

We reserve the right to skip steps for severe violations.

---

*Draft — pending legal review.*
