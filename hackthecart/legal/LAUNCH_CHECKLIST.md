# HackTheCart Pre-Launch Legal & Compliance Checklist

**Version:** 0.1 (draft)
**Owner:** Legal / Compliance lead
**Target launch:** TBD

This checklist must be 100% complete before public launch. No exceptions for items marked **BLOCKER**.

## Brand & IP

- [ ] **BLOCKER** Trademark cleared by licensed attorney (see [TRADEMARK_SEARCH.md](TRADEMARK_SEARCH.md))
- [ ] Final product name selected
- [ ] USPTO ITU application filed in Class 42
- [ ] Domain registered (e.g., hackthecart.app or chosen alternative)
- [ ] Defensive domains registered (.com, .io, common typos)
- [ ] iOS and Google Play developer accounts created
- [ ] App store name reserved
- [ ] Logo and wordmark finalized
- [ ] Brand style guide published internally

## Legal Documents (Published)

- [ ] **BLOCKER** Terms of Service published at /terms (lawyer-reviewed)
- [ ] **BLOCKER** Privacy Policy published at /privacy (lawyer-reviewed)
- [ ] Cookie Policy published at /cookies
- [ ] Acceptable Use Policy published at /aup
- [ ] DMCA policy published at /dmca
- [ ] Open data attributions published at /about/data
- [ ] FTC affiliate disclosure published at /about/affiliates
- [ ] Privacy policy linked in footer of every page
- [ ] Terms of Service link visible on signup form
- [ ] Terms acceptance checkbox enforced at signup (logged with timestamp + IP)

## DMCA & IP Enforcement

- [ ] **BLOCKER** DMCA designated agent registered with U.S. Copyright Office ($6 fee)
- [ ] DMCA agent contact published at /dmca
- [ ] Internal DMCA response runbook documented
- [ ] DMCA SLA (48-hour acknowledgement) staffed

## Privacy & Data Protection

- [ ] **BLOCKER** All data processors identified and listed in Privacy Policy
- [ ] **BLOCKER** Data Processing Agreements (DPAs) signed with: Stripe, Cloudflare, Resend, Postgres host, B2, Plausible
- [ ] Data retention schedule documented per data category
- [ ] DSAR (Data Subject Access Request) process tested end-to-end
- [ ] User self-service data download implemented and tested
- [ ] User self-service account deletion implemented and tested
- [ ] Backup retention window matches Privacy Policy (30 days)
- [ ] EU representative appointed (if EU users expected)
- [ ] CCPA "Do Not Sell or Share" link present (even though we don't sell)
- [ ] GPC (Global Privacy Control) honored
- [ ] Cookie banner deployed (minimal, since cookies are minimal)
- [ ] Audit log retention configured (`tallow audit` enabled in production)

## Tallow Compile-Time Compliance

- [ ] **BLOCKER** All network functions carry `@legal` annotations
- [ ] **BLOCKER** All `private`/`secret` types compile cleanly (no warnings disabled)
- [ ] `tallow audit` produces clean report
- [ ] Audit reports archived to compliance bucket
- [ ] CI gate: `tallow audit` failure blocks deploy

## Scraping & Data Collection

- [ ] **BLOCKER** [SCRAPING_LEGAL_BASIS.md](SCRAPING_LEGAL_BASIS.md) reviewed by counsel
- [ ] User-Agent identifies HackTheCart with contact URL
- [ ] Robots.txt respected by every crawler
- [ ] Per-target rate limits enforced
- [ ] No login required by any crawler
- [ ] Cease-and-desist response runbook documented
- [ ] MAP takedown process documented and staffed

## Open Data Compliance

- [ ] Open Food Facts attribution on every OFF-sourced product
- [ ] OSM attribution on every map view
- [ ] Foursquare NOTICE published
- [ ] USDA / Wikidata / BLS courtesy credits in /about/data
- [ ] Derived ODbL database dumped at /data/dump (share-alike)

## FTC & Advertising

- [ ] Affiliate disclosure in footer (long form)
- [ ] Affiliate disclosure near every affiliate link (short form)
- [ ] Affiliate disclosure in price-drop emails
- [ ] Editorial independence statement published
- [ ] Affiliate program list published

## Payments & Billing

- [ ] **BLOCKER** Stripe account verified
- [ ] **BLOCKER** Stripe webhook signature verification implemented
- [ ] Refund policy published
- [ ] Tax handling configured (Stripe Tax)
- [ ] Sales tax registration in nexus states
- [ ] PCI compliance: SAQ A (Stripe Elements means we never see card data)
- [ ] Subscription cancellation flow tested

## Security

- [ ] TLS 1.3 with PQC hybrid enabled
- [ ] Argon2id password hashing live
- [ ] Rate limiting at edge (Cloudflare) and app layer
- [ ] Brute-force protection on login
- [ ] CAPTCHA or proof-of-work on signup
- [ ] Penetration test scheduled within 90 days of launch
- [ ] Vulnerability disclosure policy published at /security
- [ ] security.txt file at /.well-known/security.txt
- [ ] Incident response plan documented
- [ ] On-call rotation defined for sec incidents

## Operational

- [ ] Status page deployed
- [ ] Uptime monitoring active
- [ ] Backup restore tested
- [ ] Logging compliant with privacy requirements (no raw PII)
- [ ] Sentry / error tracker configured to redact PII
- [ ] Customer support inbox monitored
- [ ] privacy@, dmca@, legal@, security@, abuse@ aliases live and routed

## Insurance

- [ ] General liability insurance
- [ ] Cyber liability / data breach insurance
- [ ] E&O (errors and omissions)

## Final Sign-Off

- [ ] Legal counsel sign-off (written)
- [ ] CTO sign-off
- [ ] Founder sign-off
- [ ] Launch announcement reviewed for FTC compliance

---

*All BLOCKER items must be resolved before public launch. Non-blockers should be resolved within 30 days post-launch.*
