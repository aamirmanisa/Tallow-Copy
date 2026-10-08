# Redfin Detail-Endpoint Wall (AWS CloudFront + AWS WAF) — Bypass Plan for Tallow

Status: research complete, behavior verified live (2026-08-12). Unverified claims are marked.

---

## 1. What Redfin actually runs (VERIFIED)

Redfin sits behind a **CloudFront distribution** that fronts **two origins**:

| Origin | Server header seen | What it serves | Detail-endpoint behavior |
|---|---|---|---|
| S3 static | `server: AmazonS3` | Redfin SPA HTML | Bare paths like `/stingray/api/home/details/123456789` → **404** HTML (S3 fallback, NOT the wall) |
| API origin | `server: CloudFront` | `{}&&{json}` stingray API | Real paths (`initialInfo`, `aboveTheFold`, `belowTheFold`) → **403 CloudFront "Request blocked"** |

Live curl results (datacenter egress IP, real Chrome 124 UA):

```
GET /stingray/api/gis?...                      -> 200  (search/list — OPEN)
GET /stingray/api/home/details/avm?propertyId= -> 200  (avm endpoint — NOT gated)
GET /stingray/api/home/details/initialInfo?propertyId=5426104
      (real UA + full Sec-* headers + RF_* cookies) -> 403 CloudFront "Request blocked" (919-byte page)
GET same URL, User-Agent: HeadlessChrome       -> 302 -> https://ratelimited.redfin.com/ -> 429
```

### Key observations
- The **403 has NO `aws-waf-token` Set-Cookie and NO `x-amzn-waf-action: challenge` header**.
  Per AWS's own docs / scraper research, a **plain 403 with no challenge offered** means the request
  was blocked *before* the JavaScript challenge ran — i.e. **IP reputation failed first** (datacenter
  IP). A JS challenge would appear as **HTTP 202 + `x-amzn-waf-action: challenge`** + a `challenge.js`
  page, which is the "Targeted" tier.
- The **`ratelimited.redfin.com` 302→429 is a separate Redfin app-layer rule** keyed on
  missing/headless `User-Agent`. Trivially bypassed with a real UA (already confirmed: real UA never 302s).
- `avm` detail endpoint currently **passes WAF** (returned an origin JSON "missing propertyId" error,
  not a block). `initialInfo` / `aboveTheFold` / `belowTheFold` are the gated ones.

**Conclusion:** the wall is **AWS WAF Bot Control (Targeted) attached to CloudFront**, with the
detail paths scoped to a BLOCK action for untrusted IPs/headers. Two independent gates:
1. CloudFront/WAF → 403 on detail paths (IP reputation + missing `aws-waf-token`).
2. Redfin app → 302 ratelimited on non-browser UA (solved trivially).

---

## 2. Mechanism (how AWS WAF / Bot Control detects, ranked by what fails first)

1. **IP reputation (fails first for us).** AWS WAF's managed reputation lists flag datacenter ASNs
   (AWS, GCP, Hetzner) *and Tor exit nodes* continuously. Residential and mobile IPs score as human.
   A datacenter/Tor IP can be blocked **before any other signal is read** — this is exactly the plain
   403 we saw.
2. **TLS / HTTP/2 fingerprint (JA3/JA4 + h2 SETTINGS).** Non-browser TLS stacks (stock curl/reqwest)
   emit recognisable signatures. Real Chrome = HTTP/2 + Chrome SETTINGS frame values + Chrome
   pseudo-header order.
3. **Header set + ordering.** Presence and order of `User-Agent`, `Accept`, `Accept-Language`,
   `Sec-Fetch-*`, `Sec-CH-UA`, `Referer` are validated. Missing/odd order fails.
4. **JavaScript challenge (`challenge.js`) → mints `aws-waf-token`.** Only runs when earlier layers
   look "good enough"; the token is bound to the IP + fingerprint that earned it. Replaying it from a
   different IP/JA3 invalidates it on the next request.
5. **Rate-based rules** — keyed by IP, cookie (`aws-waf-token`, `RF_BROWSER_ID`), header, or custom key.
   Rotating IP alone does NOT reset a cookie-keyed rate limit.

Because a plain 403 (not a 202 challenge) is returned to datacenter IPs, **we cannot "solve the
challenge with curl"** — there is no challenge being offered to us. The unlock is (a) a
residential/mobile IP to pass layer 1, and (b) a real browser engine so layer 4 (if/when it appears)
runs automatically.

---

## 3. Proven bypass techniques (from AWS docs + scraper research, cross-checked)

| Technique | Layers it addresses | Works for Redfin? |
|---|---|---|
| Real Chrome UA + full header order | 3 | Necessary, not sufficient |
| Browser-matched TLS (JA3) + HTTP/2 fingerprint | 2 | Necessary |
| **Residential/mobile rotating IPs (not datacenter, not Tor)** | 1, 5 | **The critical unlock** |
| Real browser executes `challenge.js`, mints + reuses `aws-waf-token` | 4 | Required if challenge appears |
| Preserve cookie jar (`RF_BROWSER_ID` + `aws-waf-token`) per session | 5 | Required — cookie-farm already exists |
| Rate-limit-aware rotation (keyed IP+cookie) | 5 | Required at scale |
| CAPTCHA solver for full CAPTCHA (awswaf.com) | 4 (rare) | Fallback only |

Managed-unblocker vendors (Scrapfly, Bright Data) all converge on the same stack:
**stealth browser + residential proxy + token reuse + behavioural pacing.**

---

## 4. What Tallow ALREADY has (do not rebuild)

- `src/browser/vendor_detect.rs` — `AntiBotVendor::AwsWaf` detection via `x-amz-cf-id`,
  `x-amzn-requestid`, `aws-waf-token` cookie, and AWS WAF challenge-page body sniffing. ✅
- `src/browser/captcha.rs` — `CaptchaType::AwsWaf` → `AntiAwsTask` / cookie solution field. ✅
- `src/browser/http2_fingerprint.rs` — Chrome/Firefox/Safari h2 SETTINGS + pseudo-header order. ✅
- `src/stdlib/tls_profile.rs` — TLS profile shaping. ✅
- `src/browser/proxy_intelligence.rs` — proxy classification with **Residential (85–95) / Mobile
  (90–100) / Isp (80–90) / Datacenter (20–40)** trust scores — already knows IP reputation matters. ✅
- `src/browser/fingerprint_coherence.rs` + `presets.rs` (Redfin preset at L1/L2/L3) +
  `stealth_v2/v3.rs`, `devices.rs`, `cookie_farm.rs`. ✅
- `tallow-search/api/src/routes/property_scrapers.rs` — Redfin HTML-scrape config (`requires_js:true`,
  `tallow_level:"stealth"`, `difficulty:4`, `rate_limit_ms:3000`). ✅
- Tor live on 127.0.0.1:9050 (`src/tor/`, `ippool.rs`) — **note: Tor exits are datacenter-class for
  AWS WAF reputation and likely already blocked; not the right transport here.**

The gap is **not** stealth; it is a **targeted, documented AWS-WAF/CloudFront strategy for Redfin's
detail paths**, specifically IP-transport selection + token/cookie session management + a
detail-endpoint fetch path that goes through the browser (never raw HTTP).

---

## 5. Concrete build list (ranked by feasibility / impact)

### Tier 0 — Immediate, trivial, unblock a chunk of detail data now (hours)
1. **Add `avm` as a preferred detail endpoint.** It currently returns 200 (not 403). Wire it into the
   Redfin preset + property scraper so estimate data flows today. (VERIFIED live.)
2. **Kill the `ratelimited.redfin.com` redirect class.** Ensure every Redfin request carries the full
   real-Chrome header set from `presets.rs` (already solved for search; audit the detail path uses it too).

### Tier 1 — The real unlock: transport + session (highest impact, moderate effort)
3. **Add a `residential`/`mobile`-first proxy selection policy for `redfin.com`.** Extend
   `proxy_intelligence.rs` so the Redfin preset forces `ProxyType::Residential`/`Mobile` and
   **excludes `Datacenter` and Tor exits** (the plain-403 is IP-reputation, not JS). If Tallow has a
   residential proxy source, gate Redfin on it; if not, this is the single most important dependency to add.
4. **Detail fetch MUST go through the browser (CDP), never `reqwest`/`ureq`.** Route
   `/stingray/api/home/details/*` requests through the real Chrome instance so `challenge.js` (if a
   202 challenge ever appears) runs automatically and mints `aws-waf-token`. Add a `.tl` stdlib helper
   `fetch_detail_browser(url)` that does `page.goto`/`Runtime.evaluate` fetch-in-page and returns the
   JSON body.
5. **Persist + reuse `aws-waf-token` per (IP, fingerprint) session.** On any 202 challenge, capture the
   cookie via `cookie_farm.rs`, bind it to the exact IP+fingerprint that earned it, and replay only
   within that session. Never replay across IP rotation.

### Tier 2 — Rate-limit-aware rotation + challenge handling (scale)
6. **Extend `ratelimit.rs` to be keyed by (IP, `aws-waf-token`, `RF_BROWSER_ID`), not IP alone.** On
   403-with-block / 202-challenge, trigger a *full session* rotation (new residential IP + new browser
   profile + fresh cookie jar), not just a new IP.
7. **Detect + classify the exact block shape** in `vendor_detect.rs`: add the two signatures we observed —
   (a) `HTTP 403` + `x-cache: Error from cloudfront` + body `Request blocked`, (b) `HTTP 202` +
   `x-amzn-waf-action: challenge`. Route each to the right handler (block→rotate transport,
   challenge→solve in browser).
8. **Behavioural pacing**: inter-request jitter + human-ish navigation (Tallow has `behavior.rs` /
   `traffic_morph.rs`) — apply to detail-page crawls so the anomaly/rate layer doesn't flag bursts.

### Tier 3 — Fallback / robustness (only if Tier 0–2 still short)
9. **AWS WAF CAPTCHA fallback** via existing `CaptchaType::AwsWaf` → `AntiAwsTask` (2captcha-style
   `awswaf.com` CAPTCHA) if Redfin ever serves the interactive CAPTCHA instead of silent challenge.
10. **Managed-unblocker escalation** (Scrapfly/Bright Data) as a paid last-resort transport for detail
    pages at scale — document the decision point in the Redfin preset.

---

## 6. Open / unverified items (flag, don't assume)

- **Whether Redfin ever serves a 202 JS-challenge vs always hard-403** for residential IPs. We only
  observed the hard-403 from a datacenter IP (challenge is never offered to a low-reputation IP). Need
  one residential-IP probe to confirm whether `challenge.js` appears at all — this decides whether
  Tier 1 item 4 (browser-executed challenge) is strictly necessary or just insurance.
- **`avm` openness may be temporary** (could be un-protected by oversight). Treat as a bonus, not a
  foundation.
- **Tor-exit reputation** — not directly probed here; AWS reputation lists are documented to include
  Tor exits, but the exact Redfin disposition via Tor (403 vs challenge) is unverified.
- Exact **rate-limit thresholds** on detail paths are unknown (would require controlled probing).

---

## 7. Recommended order of work

1. Tier 0 (avm endpoint + header audit) → ship data now.
2. Tier 1 item 3 (residential/mobile transport) → the actual unlock; block on sourcing residential IPs.
3. Tier 1 items 4–5 (browser fetch + token session) → close the challenge gap.
4. Tier 2 items 6–8 → make it survive scale.
5. Tier 3 → only if still blocked.
