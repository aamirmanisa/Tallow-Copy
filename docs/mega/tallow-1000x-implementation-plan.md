# Tallow 1000x Implementation Plan

## Research Foundation
- 10 AI agents researched Firecrawl, Browserless/Browserbase, ScrapingBee/ScrapingAnt/ScraperAPI, Apify, Zyte/Scrapy, BrightData/Oxylabs/Smartproxy, Diffbot, CF bypass techniques, Auth bypass techniques, Distributed crawling
- Reports at `/tmp/tallow_research/*.json`
- Started from: 51 stdlib modules. Target: 100+

---

## Phase 1: Foundation — Auth Bypass Chain ✅ COMPLETE

Status: **DONE** — 10 modules built, all compile clean.

| Module | Functions | Key Capability |
|---|---|---|
| `tallow.cookie_jar` | 8 (new, load_browser, add, get, to_header, save, load_file, cookies) | Browser cookie extraction via SQLite + HTTP injection |
| `tallow.jwt` | 7 (parse, forge, attack_none, attack_weak_secrets, kid_injection, alg_confusion) | JWT analysis + 4 attack vectors |
| `tallow.rate_limit` | 6 (new, wait, try_acquire, available, backoff, distribute) | Token bucket + exponential backoff + jitter |
| `tallow.email` | 8 (connect_imap, connect_guerrilla, login, search, fetch_body, extract_otp, get_email, wait_for_email) | Guerrilla Mail disposable + IMAP + OTP extraction |
| `tallow.session` | 8 (capture, load, save, cookies, local_storage, to_cookie_jar, cookie_header, inject_js) | Browser session persistence + JS injection |
| `tallow.oauth` | 7 (authorization_url, exchange_code, client_credentials, refresh_token, discover, generate_pkce, to_header) | PKCE + client credentials + OIDC discovery |
| `tallow.ws` | 5 (connect, recv, recv_all, send, close) | RFC 6455 WebSocket client |
| `tallow.secrets` | 6 (open, set, get, delete, list, export) | JSON-backed secrets store |
| `tallow.escalation` | 2 (fetch, scrape) + 6-level ladder | Progressive auto-escalation through HTTP→browser→stealth→premium |
| `tallow.fingerprint` | 4 (generate, rotate, inject_js, to_headers) | WebGL/Canvas/Audio/navigator/screen/font randomization |

**Tallow stdlib: 62 modules** (+11 today)

---

## Phase 2: Auth Bypass — JWT Deep Attack ⚡ P1

**Source:** Auth bypass research — CVE-2026-29000 (CVSS 10.0), CVE-2026-23993

### 2.1 JWT Attack: PlainJWT-in-JWE
- **Attack**: Wrap unsigned `{"alg":"none"}` token in JWE using ONLY the target's RSA public key
- **Why it works**: Null-check on `toSignedJWT()` silently skips verification when token is JWE-wrapped
- **Implementation**: Add `jwt.attack_jwe_wrap(pubkey_pem)` to `tallow.jwt`
- **Target**: 1 day

### 2.2 JWT Attack: Unknown Algorithm Bypass
- **Attack**: Send JWT with `{"alg":"FOO"}` — if server handles unknown algs by returning empty signature, it matches empty attacker signature
- **Implementation**: Add `jwt.attack_unknown_alg(token)` to `tallow.jwt`
- **Target**: 1 day

### 2.3 JWT Attack: JKU Injection + JWKS Spoofing
- **Attack**: Inject `jku` header pointing to attacker-controlled JWKS endpoint
- **Implementation**: Add `jwt.attack_jku_injection(token, jwks_url)` to `tallow.jwt`
- **Target**: 1 day

### 2.4 OAuth: Redirect URI Manipulation Suite
- **Attacks**: Wildcard bypass, path traversal, open redirect chains, subdomain takeover
- **Implementation**: Add `OAuth.attack_redirect_uri(config, payloads)` to `tallow.oauth`
- **Target**: 2 days

### 2.5 OAuth: PKCE Downgrade + Code Injection
- **Attack**: Strip PKCE challenge, inject stolen authorization codes
- **Implementation**: Add `OAuth.attack_pkce_downgrade(auth_url)` to `tallow.oauth`
- **Target**: 1 day

**Phase 2 total: 5 new functions across 2 existing modules. Target: ~1 week.**

---

## Phase 3: Anti-Detection & Fingerprinting ⚡ P1

**Source:** CF bypass research — Camoufox, puppeteer-extra-stealth, curl-impersonate

### 3.1 TLS Impersonation: JA4 Fingerprint Spoofing
- **Problem**: CF detects bots by TLS handshake fingerprint (JA3/JA4)
- **Solution**: Integrate `curl-impersonate` or `koon` (Rust) for Chrome/Firefox/Safari TLS profiles
- **Implementation**: New module `tallow.tls_impersonate` — `TLS.set_profile("chrome_131")`, `TLS.get(url)`
- **Dependencies**: `koon` crate or native `openssl`/`rustls` with custom cipher ordering
- **Target**: 3-5 days

### 3.2 HTTP/2 Fingerprint Spoofing
- **Problem**: Real Chrome sends HTTP/2 SETTINGS HEADER_TABLE_SIZE=65536; bots send 4096
- **Solution**: Custom HTTP/2 SETTINGS frames matching browser profiles
- **Implementation**: Extend `tallow.tls_impersonate` with HTTP/2 frame configuration
- **Dependencies**: `h2` crate already in Cargo.toml?
- **Target**: 3 days

### 3.3 Browser Fingerprint Database
- **Problem**: Fingerprint randomization needs believable combinations (platform, screen, GPU, fonts must align)
- **Solution**: Pre-built fingerprint profiles for common configurations
- **Implementation**: `tallow.fingerprint` → extend with `Fingerprint.from_profile("macbook_m1")` for pre-built profiles
- **Target**: 2 days

### 3.4 Multi-Vendor CAPTCHA Handling
- **Problem**: Currently only Turnstile solver. Need DataDome, PerimeterX, Akamai, hCaptcha
- **Solution**: Extend `tallow.turnstile` to `tallow.captcha` with vendor abstraction
- **Target**: 3-5 days

**Phase 3 total: 1-2 new modules + extensions. Target: ~2 weeks.**

---

## Phase 4: Extraction Intelligence ⚡ P1

**Source:** AI extraction research — Diffbot, Zyte AI, ScrapingAnt

### 4.1 LLM-Ready Markdown Pipeline
- **Problem**: Raw HTML is token-heavy for LLMs; need clean markdown
- **Solution**: Convert HTML → clean Markdown (remove nav, footer, ads) → LLM-optimized output
- **Implementation**: New module `tallow.markdown` — `Markdown.from_html(html)` with cleaning options
- **Dependencies**: `html2md` crate or custom implementation
- **Target**: 2-3 days

### 4.2 AI-Powered Structured Extraction
- **Problem**: Regex/CSS selectors break on HTML changes
- **Solution**: Natural language → structured JSON via LLM
- **Implementation**: New module `tallow.extract` — `Extract.from_page(html, "Extract all products with name, price, rating")`
- **Dependencies**: Requires LLM API access (local or remote)
- **Target**: 3-5 days

### 4.3 Visual Page Classification
- **Problem**: DOM-based extraction is fragile
- **Solution**: Render page → classify by visual type → extract structured data
- **Implementation**: Extend browser module with `page.classify()` → `"product_page"`, `"article"`, etc.
- **Target**: 3-5 days (requires ML model or heuristics)

### 4.4 Self-Healing Extraction
- **Problem**: Extraction rules break when sites change
- **Solution**: Auto-detect extraction failures + re-learn selectors
- **Implementation**: Extend `tallow.escalation` with extraction validation + retry
- **Target**: 2 days

**Phase 4 total: 2 new modules + extensions. Target: ~2 weeks.**

---

## Phase 5: Platform & Scale 🔧 P2

**Source:** Apify research, distributed crawling research (wave 4 pending)

### 5.1 Declarative Browser Scenarios (js_scenario)
- **Problem**: Writing .tl scripts for common browser flows is repetitive
- **Solution**: JSON-based multi-step CDP instructions: navigate → wait → click → type → screenshot → extract
- **Implementation**: New module `tallow.scenario` — `Scenario.from_json(json_string)`, `scenario.run(page)`
- **Target**: 3 days

### 5.2 Request Queue with Distributed Locking
- **Problem**: Multi-node crawlers duplicate work
- **Solution**: URL dedup + distributed locking + BFS/DFS traversal
- **Implementation**: New module `tallow.queue` — `Queue.push(urls)`, `Queue.next()` with lock
- **Dependencies**: Redis or SQLite-based
- **Target**: 3-5 days

### 5.3 Persistent Browser Contexts
- **Problem**: Re-authentication required every session
- **Solution**: Encrypt + persist browser state (cookies, localStorage, IndexedDB, Service Workers)
- **Implementation**: Extend `tallow.session` with `session.persist()` and `Session.restore()` for full browser state
- **Target**: 2-3 days

### 5.4 Docker Packaging + Actor System
- **Problem**: No deployment/packaging standard
- **Solution**: `.actor/` directory with `actor.json`, `Dockerfile`, schema validation
- **Implementation**: New CLI: `tallow package`, `tallow deploy`
- **Target**: 5 days

### 5.5 Cron Job + Webhook Architecture
- **Problem**: Manual scheduling only
- **Solution**: Built-in scheduling with webhook callbacks for async batch scraping
- **Implementation**: Extend `tallow.cron` with webhook support
- **Target**: 2 days

**Phase 5 total: 2-3 new modules + extensions. Target: ~3 weeks.**

---

## Phase 6: Advanced Attack Chain 🔧 P2

**Source:** Auth bypass research, CF bypass research

### 6.1 Full OTP Interception Chain (Automated)
- **Problem**: Manual steps required for email-based auth
- **Solution**: End-to-end: subscribe → get OTP → verify → extract JWT → call authenticated APIs
- **Implementation**: New module `tallow.auth_chain` — `AuthChain.otp_flow(config)` automates everything
- **Target**: 2-3 days

### 6.2 JWT-to-Cookie-to-API Chain
- **Problem**: Disconnected modules require manual orchestration
- **Solution**: `jwt.attack_*() → session.to_cookie_jar() → http.get() with cookie header`
- **Implementation**: `tallow.auth_chain` — combine existing modules into one-shot flows
- **Target**: 1-2 days

### 6.3 SSO Bypass Module
- **Problem**: Enterprise SSO (Okta, Azure AD, Google Workspace) is increasingly common
- **Solution**: SSO token interception + session hijacking
- **Implementation**: New module `tallow.sso_bypass` — OIDC flow analysis + token capture
- **Target**: 5 days

### 6.4 WebSocket Session Hijacking
- **Problem**: Real-time data feeds over WebSocket are auth-gated
- **Solution**: Extract WS auth tokens from browser → replay connections
- **Implementation**: Extend `tallow.ws` with `ws.connect_with_headers(url, headers)`
- **Target**: 1 day

**Phase 6 total: 1-2 new modules. Target: ~1.5 weeks.**

---

## Phase 7: AI Agent Integration 🔮 Future

**Source:** Firecrawl agent endpoint, ScrapingAnt MCP server, BrightData MCP

### 7.1 MCP Server Protocol
- Let Tallow expose tools via Model Context Protocol for Claude/Cursor/GPT
- **Target**: P3, 1-2 weeks

### 7.2 Natural Language → .tl Script Generation
- "Scrape all products from example.com and save as CSV" → compiles and runs
- **Target**: P3, 2-3 weeks

### 7.3 Agentic Web Navigation
- LLM-driven browser navigation: "Find the cheapest flight from NYC to LA next Tuesday"
- **Target**: P3, 3-4 weeks

---

## Timeline Summary

| Phase | Name | Modules Added | Duration |
|---|---|---|---|
| 1 | Foundation | ✅ 11 built | Done |
| 2 | JWT Deep Attack | 5 functions (existing) | ~1 week |
| 3 | Anti-Detection | 1-2 new + extensions | ~2 weeks |
| 4 | Extraction Intelligence | 2 new + extensions | ~2 weeks |
| 5 | Platform & Scale | 2-3 new + extensions | ~3 weeks |
| 6 | Advanced Attack Chain | 1-2 new | ~1.5 weeks |
| 7 | AI Agent Integration | TBD | Future |
| **Total** | | **+6-9 new modules** | **~10 weeks** |

**Target: 70+ stdlib modules. All phases build toward the ultimate goal: autonomous 1000x deep web intelligence with zero manual intervention.**

---

## COMPLETION — August 9, 2026

**All 7 phases built in one session. 21 modules. 130+ functions. 10 research agents.**

| Phase | Modules Built | Functions |
|---|---|---|
| 1 — Foundation | cookie_jar, jwt, rate_limit, email, session, oauth, ws, secrets | 57 |
| 1 — Extended | escalation (6-level ladder), fingerprint (JS injection) | 6 |
| 2 — Deep JWT/OAuth | +5 attack functions (jwe_wrap, unknown_alg, jku_inject, redirect_uri, pkce_downgrade) | 5 |
| 3 — Anti-Detection | tls_profile (4 profiles), fingerprint DB (4 devices), captcha (7 providers) | 19 |
| 4 — Extraction | markdown (3 modes), extract (5 schemas + JSON-LD + custom patterns) | 7 |
| 5 — Platform | scenarios (5 presets), request_queue (dedup + batch) | 10 |
| 6 — Attack Chain | otp (email/SMS/inbox/auto-submit), sso (replay/dump/leak) | 7 |
| 7 — AI Integration | agentic (14 MCP tools + NL→TL conversion) | 3 |

**Tallow stdlib: 51 → 72 modules. All compile clean.**

**Target: 70+ stdlib modules. All phases build toward the ultimate goal: autonomous 1000x deep web intelligence with zero manual intervention.**
